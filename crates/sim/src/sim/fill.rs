//! Stones laid where the player asks (`Sim::order_fill`): a hole gets its floor back, a cell its block. One group of orders, cancelled
//! as one, in turns: over a hole from its edge inward, each stone laid from the last; on a floor from the far end back, so
//! nobody walls up what is still to fill.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::rooms::RoomTurn;
use super::spiral::leaves_joined;
use super::tasks::{check_blocks, dig_spots};
use super::{DigError, OrderId, OrderKind, Sim};
use crate::path::Reach;
use crate::world::{Dir, Pos, World};

/// Whether a stone laid in `cell` holds: on a block, or against one.
pub(super) fn is_held(world: &World, cell: Pos) -> bool {
    world.is_full(cell.down()) || Dir::ALL.iter().any(|d| world.is_full(d.step(cell, 0)))
}

impl Sim {
    /// What `order_fill` would answer for each of `cells`, ordering nothing. `reaches` is `self.reaches()` of this state.
    pub fn check_fill(&self, cells: &[Pos], reaches: &[Reach]) -> Vec<Result<(), DigError>> {
        let world = &self.world;
        let ordered: BTreeSet<Pos> = self.designated_blocks().collect();
        let mut results: Vec<_> = (cells.iter())
            .map(|&p| {
                check_blocks(world, p, OrderKind::Fill)?;
                if world.is_ladder(p) {
                    Err(DigError::OnLadder)
                } else if ordered.contains(&p) {
                    Err(DigError::AlreadyOrdered)
                } else {
                    Ok(())
                }
            })
            .collect();
        // Those against one that holds do too.
        let open: BTreeSet<Pos> = (cells.iter().zip(&results))
            .filter_map(|(&p, r)| r.is_ok().then_some(p))
            .collect();
        let held = spread(&open, |p| is_held(world, p));
        for (p, r) in cells.iter().zip(&mut results) {
            if r.is_ok() && !held.contains_key(p) {
                *r = Err(DigError::NothingHolds);
            }
        }
        let laid: Vec<_> = held.keys().map(|&p| (p, OrderKind::Fill)).collect();
        if !laid.is_empty() && !leaves_joined(&mut world.clone(), &laid, reaches) {
            for r in results.iter_mut().filter(|r| r.is_ok()) {
                *r = Err(DigError::WouldTrap);
            }
        }
        results
    }

    /// Orders a stone laid in each of `cells`, open, that can have one: none when all of them together would cut a dwarf off
    /// from ground he can reach.
    pub fn order_fill(&mut self, cells: &[Pos]) -> Vec<Result<(), DigError>> {
        let reaches = self.reaches();
        let results = self.check_fill(cells, &reaches);
        let laid: BTreeSet<Pos> = (cells.iter().zip(&results))
            .filter_map(|(&p, r)| r.is_ok().then_some(p))
            .collect();
        let world = &self.world;
        let far = spread(&laid, |p| {
            (dig_spots(world, p).into_iter())
                .any(|q| !laid.contains(&q) && reaches.iter().any(|r| r.contains(q)))
        });
        let last = far.values().max().copied().unwrap_or(0);
        let inward = laid.iter().any(|p| !world.is_full(p.down()));
        let mut orders: Vec<(u16, Pos)> = (laid.iter())
            .map(|p| match far.get(p) {
                Some(&n) if inward => (n, *p),
                Some(&n) => (last - n, *p),
                // Nobody gets near them yet.
                None => (last + 1, *p),
            })
            .collect();
        orders.sort();
        let room = OrderId(self.next_order);
        for (turn, p) in orders {
            self.push_task(p, OrderKind::Fill);
            let task = self.tasks.last_mut().expect("just pushed");
            task.room = Some(RoomTurn { room, turn });
        }
        results
    }
}

/// How many steps each of `cells` is, through the others, from the nearest that is a `start`; those that join none are left out.
fn spread(cells: &BTreeSet<Pos>, start: impl Fn(Pos) -> bool) -> BTreeMap<Pos, u16> {
    let mut far: BTreeMap<Pos, u16> = (cells.iter())
        .filter(|&&p| start(p))
        .map(|&p| (p, 0))
        .collect();
    let mut next: VecDeque<Pos> = far.keys().copied().collect();
    while let Some(p) = next.pop_front() {
        let n = far[&p] + 1;
        for q in Dir::ALL.map(|d| d.step(p, 0)) {
            if cells.contains(&q) && !far.contains_key(&q) {
                far.insert(q, n);
                next.push_back(q);
            }
        }
    }
    far
}
