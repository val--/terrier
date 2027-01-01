//! What a room's order comes to, once its access is found: what was there before and goes, and the turn of each block.

use std::collections::BTreeSet;

use super::dug::{Scratch, in_turn};
use super::rooms::{OldStairs, REACH, cells_of, in_box};
use super::spiral::{leaves_joined, spiral_at};
use super::{Access, DigError, OrderKind, RoomAccess, RoomError, Sim};
use crate::path::Reach;
use crate::world::{Pos, World};

/// The orders of a room, as they are gathered (`Sim::plan_room`).
pub(super) struct Work<'a> {
    sim: &'a Sim,
    low: Pos,
    high: Pos,
    /// The blocks with an order already, or left to the room's other ways out.
    ordered: &'a BTreeSet<Pos>,
    reaches: &'a [Reach],
    /// What carves its access, from the foot up.
    pub(super) carved: Vec<(Pos, OrderKind)>,
    /// The blocks dug of it.
    pub(super) digs: Vec<Pos>,
    /// What takes away what was there, last of all.
    pub(super) gone: Vec<(Pos, OrderKind)>,
    scratch: Scratch,
}

impl<'a> Work<'a> {
    pub(super) fn new(
        sim: &'a Sim,
        (low, high): (Pos, Pos),
        ordered: &'a BTreeSet<Pos>,
        reaches: &'a [Reach],
    ) -> Self {
        Self {
            sim,
            low,
            high,
            ordered,
            reaches,
            carved: Vec::new(),
            digs: Vec::new(),
            gone: Vec::new(),
            scratch: None,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.digs.is_empty() && self.carved.is_empty() && self.gone.is_empty()
    }

    /// Whether nobody is cut off once `orders` are done.
    fn joined(&mut self, orders: &[(Pos, OrderKind)]) -> bool {
        let world = &self.sim.world;
        let scratch = self.scratch.get_or_insert_with(|| World::clone(world));
        leaves_joined(scratch, orders, self.reaches)
    }

    fn digging(&self) -> impl Iterator<Item = (Pos, OrderKind)> {
        self.digs.iter().map(|&p| (p, OrderKind::Dig))
    }

    /// Takes away the way up it had, `old`, for `new`: a spiral when the new access does as well, a ladder, walled up, when nobody goes
    /// elsewhere by it.
    pub(super) fn take_old_access(&mut self, old: &RoomAccess, new: Option<&RoomAccess>) {
        let (sim, low, high) = (self.sim, self.low, self.high);
        if old.blocks.iter().any(|p| self.ordered.contains(p)) {
            return;
        }
        match old.kind {
            Access::Spiral => {
                let unwound = sim.unwind(low, high, old, &self.carved, self.reaches);
                self.gone.extend(unwound.into_iter().flatten());
            }
            Access::Ladder => {
                let own = (sim.ladder_at(old.foot)).is_some_and(|c| c.len() == old.blocks.len());
                let moved = new.is_some_and(|a| a.kind != Access::Ladder || a.foot != old.foot);
                if !own || !moved {
                    return;
                }
                let walled = sim.wall_up(low, high, &old.blocks, &self.carved, self.reaches);
                self.gone = walled.into_iter().flatten().collect();
                let after: Vec<_> = self.carved.iter().chain(&self.gone).copied().collect();
                if !self.joined(&after) {
                    self.gone.clear();
                }
            }
            Access::Stairs | Access::OldSpiral => {}
        }
    }

    /// Takes away the treads that lead nowhere, of a spiral given up before it was done.
    pub(super) fn take_lost_treads(&mut self, access: Option<&RoomAccess>) {
        let lost: Vec<(Pos, OrderKind)> = lost_treads(&self.sim.world, self.low, self.high, access)
            .into_iter()
            .filter(|p| !self.ordered.contains(p) && self.gone.iter().all(|(q, _)| q != p))
            .map(|p| (p, OrderKind::Dig))
            .collect();
        if lost.is_empty() {
            return;
        }
        let after: Vec<_> = (self.carved.iter().copied().chain(self.digging()))
            .chain(self.gone.iter().chain(&lost).copied())
            .collect();
        if self.joined(&after) {
            self.gone.extend(lost);
        }
    }

    /// Takes away its old stairs, when nobody is cut off by it; refused when they stand on a block of the room that must go.
    pub(super) fn take_old_stairs(&mut self, old: &OldStairs) -> Result<(), RoomError> {
        if old.orders.is_empty() {
            return Ok(());
        }
        let new: Vec<_> = (self.carved.iter().copied().chain(self.digging()))
            .chain(self.gone.iter().copied())
            .collect();
        // Its door, a dead end without them, is walled up.
        let door = old.door.map(|p| (p, OrderKind::Fill));
        let gone = [None, door].into_iter().find_map(|door| {
            let gone: Vec<_> = door.into_iter().chain(old.orders.iter().copied()).collect();
            let after: Vec<_> = new.iter().chain(&gone).copied().collect();
            self.joined(&after).then_some(gone)
        });
        match (gone, old.landing.first()) {
            (Some(gone), _) => self.gone.extend(gone),
            (None, Some(&p)) => return Err(RoomError::Block(p, DigError::SupportsRamp)),
            (None, None) => {}
        }
        Ok(())
    }

    /// Every order with its turn: the stairs built first, then the digging, as when they are cut in the rock, then what goes.
    pub(super) fn in_order(self, access: Option<&RoomAccess>) -> Vec<(Pos, OrderKind, u16)> {
        let (world, low, high) = (&self.sim.world, self.low, self.high);
        let tall = high.y - low.y + 1 > REACH;
        let carved = in_turn(self.carved);
        let built = carved.iter().map(|s| s.2).max().unwrap_or(0);
        // One turn per level from the top one, `across` apart. A level over open air (a room made
        // taller) is dug from itself alone: from its far end back to the access.
        let across = high.x - low.x + high.z - low.z + 2;
        let turn = |p: Pos| {
            let Some(access) = access.filter(|_| tall && p.y > low.y) else {
                return 0;
            };
            let on = |q: &&Pos| q.y == p.y;
            let way = (access.blocks.iter().find(on)).unwrap_or(&access.foot);
            let back = if p.y > low.y + 1 && !world.is_full(p.down()) {
                (across - (p.x - way.x).abs() - (p.z - way.z).abs()).max(0)
            } else {
                0
            };
            built + ((high.y - p.y) * across + 1 + back) as u16
        };
        // Of a room dug already, a ceiling one level thick is brought down from the floor: over it nobody could stand.
        let hangs = |p: Pos| tall && p.y == high.y && !world.is_full(p.down());
        // Given from the ceiling down as they are dug: between two as near, the older order goes first.
        let mut digs = self.digs;
        digs.sort_by_key(|p| (turn(*p), p.z, p.x));
        let mut steps = carved;
        steps.extend(digs.into_iter().map(|p| {
            let kind = if hangs(p) {
                OrderKind::BringDown
            } else {
                OrderKind::Dig
            };
            (p, kind, turn(p))
        }));
        let last = steps.iter().map(|s| s.2).max().unwrap_or(0);
        let gone = self.gone.into_iter().enumerate();
        steps.extend(gone.map(|(k, (p, kind))| (p, kind, last + 1 + k as u16)));
        steps
    }
}

/// The treads in the room that are not of `access`, nor of a spiral that goes on through its ceiling, from their top.
fn lost_treads(world: &World, low: Pos, high: Pos, access: Option<&RoomAccess>) -> Vec<Pos> {
    let mut lost: Vec<Pos> = cells_of(low, high)
        .filter(|p| access.is_none_or(|a| !a.blocks.contains(p)))
        .filter(|&p| {
            let treads = spiral_at(world, p);
            treads.is_some_and(|t| t.iter().all(|&q| in_box(low, high, q)))
        })
        .collect();
    lost.sort_by_key(|p| std::cmp::Reverse(p.y));
    lost
}
