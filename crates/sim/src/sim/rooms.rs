//! Rooms: a box of blocks ordered whole, a floor's rectangle and a ceiling's height (the room tool).
//!
//! A dwarf digs no higher than his head: a room of up to `REACH` levels is dug from its floor, a taller
//! one needs a ladder in its wall, up to its top level, and is dug from the ceiling down. Its orders are
//! plain digs and ladder levels, each with its turn (`RoomTurn`): the floor's level and the ladder
//! first, then the top level, and down. `Sim::assign` keeps to the turns; `Sim::cancel` takes the whole room.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::tasks::out_of_reach;
use super::{DigError, OrderId, OrderKind, Sim, Task, check_blocks};
use crate::path::Reach;
use crate::world::{Dir, Pos};

/// The least and the most levels a room has, floor to ceiling: two, one free over a dwarf's head.
pub const ROOM_HEIGHTS: (i32, i32) = (2, 6);
/// The levels dug from a room's floor: the one he stands on and the one over his head.
const REACH: i32 = 2;

/// Which room an order is part of and when it is worked. Saved with the task, left out for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTurn {
    /// The room: the id of its first order.
    pub room: OrderId,
    /// 0 first.
    pub turn: u16,
}

/// What a room's order takes: its digs and its ladder, in the order they are given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPlan {
    pub steps: Vec<(Pos, OrderKind, u16)>,
    /// The foot of its ladder, in the wall beside the box, dug already or not; `None` for a low room.
    pub ladder: Option<Pos>,
}

/// Why a room is refused: nothing of it is ordered then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomError {
    /// Fewer or more levels than `ROOM_HEIGHTS`.
    Height,
    /// No whole level of ground over this block of its top level: open air, or another room.
    NoRoof(Pos),
    /// Nothing solid under this cell of its floor.
    NoFloor(Pos),
    /// All open already.
    Open,
    /// No wall beside it can hold the ladder up to its top level.
    NoLadderWall,
    /// This block of its top level, over open air, is out of a dwarf's reach: a room dug already made
    /// taller by one level. By two, he stands on the lower one to dig the higher.
    OutOfReach(Pos),
    /// This block cannot be dug.
    Block(Pos, DigError),
}

impl fmt::Display for RoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoomError::Height => {
                let (low, high) = ROOM_HEIGHTS;
                write!(f, "a room is {low} to {high} levels high")
            }
            RoomError::NoRoof(p) => {
                write!(f, "no solid level left over it, level {} is open", p.y + 1)
            }
            RoomError::NoFloor(p) => write!(f, "open air under its floor, at level {}", p.y - 1),
            RoomError::Open => f.write_str("it is all open already"),
            RoomError::NoLadderWall => f.write_str("no solid wall beside it for its ladder"),
            RoomError::OutOfReach(p) => write!(
                f,
                "nobody can stand high enough to dig level {} alone: make it one level taller",
                p.y
            ),
            RoomError::Block(p, e) => write!(f, "{e}, at level {}", p.y),
        }
    }
}

impl std::error::Error for RoomError {}

impl Sim {
    /// What a room from `low` to `high` (its lowest and highest corner blocks) would order, or why it
    /// cannot be: every solid block of the box must be one a dig takes and free of orders, with a whole
    /// level of ground over it and under it. Blocks open already are left as they are, so a room
    /// can be made larger or taller. It reads the world as the colony knows it.
    pub fn check_room(&self, low: Pos, high: Pos) -> Result<RoomPlan, RoomError> {
        self.check_room_with(low, high, &self.reaches())
    }

    /// Same answer as `check_room`, given `self.reaches()` of this same state: for a preview.
    pub fn check_room_with(
        &self,
        low: Pos,
        high: Pos,
        reaches: &[Reach],
    ) -> Result<RoomPlan, RoomError> {
        let height = high.y - low.y + 1;
        if !(ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1).contains(&height) {
            return Err(RoomError::Height);
        }
        let world = &self.world;
        let ordered: BTreeSet<Pos> = self.designated_blocks().collect();
        // Smoothing leaves its block where it is.
        let going: BTreeSet<Pos> = (self.tasks.iter())
            .filter(|t| t.kind != OrderKind::Smooth && t.kind != OrderKind::SmoothFloor)
            .flat_map(|t| super::order_blocks(world, t.target, t.kind))
            .collect();
        let level = |y: i32| {
            (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| Pos::new(x, y, z)))
        };
        let holds = |p: Pos| world.is_full(p) && !going.contains(&p);
        for p in level(low.y).chain(level(high.y)) {
            if !world.in_bounds(p) {
                return Err(RoomError::Block(p, DigError::OutOfBounds));
            }
        }
        let mut digs = Vec::new();
        for p in (low.y..=high.y).flat_map(level) {
            if ordered.contains(&p) {
                return Err(RoomError::Block(p, DigError::AlreadyOrdered));
            }
            match check_blocks(world, p, OrderKind::Dig) {
                Ok(()) => digs.push(p),
                Err(DigError::NotSolid) => {}
                Err(e) => return Err(RoomError::Block(p, e)),
            }
        }
        if let Some(p) = level(high.y).find(|p| !holds(p.up())) {
            return Err(RoomError::NoRoof(p));
        }
        if let Some(p) = level(low.y).find(|p| !holds(p.down())) {
            return Err(RoomError::NoFloor(p));
        }
        if digs.is_empty() {
            return Err(RoomError::Open);
        }
        let tall = height > REACH;
        let hangs = |p: &&Pos| p.y == high.y && !world.is_full(p.down());
        if let Some(&p) = digs.iter().find(hangs).filter(|_| tall) {
            return Err(RoomError::OutOfReach(p));
        }
        let ladder = if tall {
            Some(self.room_ladder(low, high, &ordered, reaches)?)
        } else {
            None
        };
        let foot = ladder.as_ref().map(|&(foot, _)| foot);
        // One turn per level from the top one, `across` apart. A level over open air (a room made
        // taller) is dug from itself alone: from its far end back to the ladder.
        let across = high.x - low.x + high.z - low.z + 2;
        let turn = |p: Pos| {
            let Some(foot) = foot.filter(|_| p.y > low.y) else {
                return 0;
            };
            let back = if p.y > low.y + 1 && !world.is_full(p.down()) {
                across - (p.x - foot.x).abs() - (p.z - foot.z).abs()
            } else {
                0
            };
            ((high.y - p.y) * across + 1 + back) as u16
        };
        // Given from the ceiling down as they are dug: between two as near, the older order goes first.
        digs.sort_by_key(|p| (turn(*p), p.z, p.x));
        let steps = (ladder.into_iter())
            .flat_map(|(_, steps)| steps)
            .map(|(p, kind)| (p, kind, 0))
            .chain(digs.into_iter().map(|p| (p, OrderKind::Dig, turn(p))))
            .collect();
        Ok(RoomPlan {
            steps,
            ladder: foot,
        })
    }

    /// The foot of the ladder and its levels to carve, for a room from `low` to `high`, foot to top: a column of the
    /// walls beside it, solid from the floor's level to the top one and under a roof, its ladder on
    /// the far side from the room. Among them one that has some of it already (a room made taller),
    /// then one that opens on the least else, then on a far side for the 3D view's starting camera
    /// (`LADDER_WALLS`), then nearest the middle of its side. Where dwarves get to the room only higher
    /// than they climb from its floor, first of all one they step onto from there: with the room dug,
    /// it is the way down. No level when it is there up to the top.
    fn room_ladder(
        &self,
        low: Pos,
        high: Pos,
        ordered: &BTreeSet<Pos>,
        reaches: &[Reach],
    ) -> Result<(Pos, Vec<(Pos, OrderKind)>), RoomError> {
        let world = &self.world;
        let near = |p: Pos| Dir::ALL.map(|d| d.step(p, 0));
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        // The cells round the box, one out, dwarves walk on.
        let ways_in: Vec<i32> = (low.y..=high.y)
            .filter(|&y| {
                (low.x..=high.x)
                    .flat_map(|x| [(x, low.z - 1), (x, high.z + 1)])
                    .chain((low.z..=high.z).flat_map(|z| [(low.x - 1, z), (high.x + 1, z)]))
                    .any(|(x, z)| walked(Pos::new(x, y, z)))
            })
            .collect();
        let high_up = ways_in.first().is_some_and(|&y| y >= low.y + REACH);
        let mut best = None;
        for (side, wall) in super::LADDER_WALLS.into_iter().enumerate() {
            let (xs, zs) = match wall {
                Dir::PlusX => (high.x + 1..=high.x + 1, low.z..=high.z),
                Dir::MinusX => (low.x - 1..=low.x - 1, low.z..=high.z),
                Dir::PlusZ => (low.x..=high.x, high.z + 1..=high.z + 1),
                Dir::MinusZ => (low.x..=high.x, low.z - 1..=low.z - 1),
            };
            for foot in zs.flat_map(|z| xs.clone().map(move |x| Pos::new(x, low.y, z))) {
                let column: Vec<Pos> = (0..=high.y - low.y).map(|k| foot.offset(0, k, 0)).collect();
                let there = column.iter().filter(|&&p| world.is_ladder(p)).count();
                let carved = |p: &Pos| {
                    world.is_ladder(*p)
                        || (world.is_full(*p)
                            && !ordered.contains(p)
                            && check_blocks(world, *p, OrderKind::Ladder(wall)).map_or_else(
                                // Its foot's cube, or the level under it, carved before it.
                                |e| e == DigError::NoSupport && world.is_ladder(p.down()),
                                |()| true,
                            ))
                };
                let stands = (world.is_full(foot.down()) || world.is_ladder(foot.down()))
                    && world.is_full(column[column.len() - 1].up())
                    && !ordered.contains(&foot.down());
                if !stands || !column.iter().all(carved) {
                    continue;
                }
                let open = (column.iter())
                    .flat_map(|&p| Dir::ALL.map(|d| (d, d.step(p, 0))))
                    .filter(|&(d, q)| d != wall.opposite() && !world.is_full(q))
                    .count();
                let off = (2 * foot.x - low.x - high.x)
                    .abs()
                    .min((2 * foot.z - low.z - high.z).abs());
                let joins = (column.iter()).any(|&p| {
                    near(p)
                        .into_iter()
                        .any(|q| walked(q) && !in_box(low, high, q))
                });
                let key = (std::cmp::Reverse(there), high_up && !joins, open, side, off);
                if best.as_ref().is_none_or(|(k, _, _)| key < *k) {
                    let joined = (column.iter()).find_map(|&p| world.ladder_wall(p));
                    best = Some((key, column, joined.unwrap_or(wall)));
                }
            }
        }
        let (_, column, wall) = best.ok_or(RoomError::NoLadderWall)?;
        let foot = column[0];
        let steps = (column.into_iter())
            .filter(|&p| !world.is_ladder(p))
            .map(|p| (p, OrderKind::Ladder(wall)))
            .collect();
        Ok((foot, steps))
    }

    /// Orders a room from `low` to `high`, whole, or says why it cannot be (`check_room`). One no dwarf
    /// can reach yet waits for a way in, as any order does.
    pub fn order_room(&mut self, low: Pos, high: Pos) -> Result<RoomPlan, RoomError> {
        let plan = self.check_room(low, high)?;
        let room = OrderId(self.next_order);
        for &(target, kind, turn) in &plan.steps {
            self.push_task(target, kind);
            let task = self.tasks.last_mut().expect("just pushed");
            task.room = Some(RoomTurn { room, turn });
        }
        Ok(plan)
    }

    /// Whether a refusal `reason` leaves `order` in the list, to be tried again: one of a room's that
    /// would cut someone off now, a block in the middle of a level others are still to dig. It can go once
    /// those round it have.
    pub(super) fn tried_again(&self, order: OrderId, reason: DigError) -> bool {
        reason == DigError::WouldTrap
            && (self.tasks.iter()).any(|t| t.id == order && t.room.is_some())
    }

    /// The first turn still to work of each room.
    fn first_turns(&self) -> BTreeMap<OrderId, u16> {
        turns(self.tasks.iter())
    }

    /// Whether `task` is one of a room's whose turn comes after others still to dig, so nobody takes its
    /// block away yet: one may stand on it.
    pub(super) fn later_turns(&self) -> impl Fn(&Task) -> bool + use<> {
        let first = self.first_turns();
        move |task| (task.room).is_some_and(|r| first.get(&r.room).is_some_and(|&t| t < r.turn))
    }

    /// Whether a room's `task` waits for its turn: a dwarf works on an order of an earlier one, or gets
    /// near it. When none does (the room is entered halfway up, say), it is dug as it comes.
    pub(super) fn waits_its_turn(
        &self,
        reserved: &BTreeSet<OrderId>,
        regions: &[Reach],
    ) -> impl Fn(&Task) -> bool + use<> {
        let first = turns((self.tasks.iter()).filter(|t| {
            t.room.is_some()
                && (reserved.contains(&t.id)
                    || !out_of_reach(&self.world, t.target, t.kind, regions))
        }));
        move |task| (task.room).is_some_and(|r| first.get(&r.room).is_some_and(|&t| t < r.turn))
    }
}

fn in_box(low: Pos, high: Pos, p: Pos) -> bool {
    (low.x..=high.x).contains(&p.x)
        && (low.y..=high.y).contains(&p.y)
        && (low.z..=high.z).contains(&p.z)
}

fn turns<'a>(tasks: impl Iterator<Item = &'a Task>) -> BTreeMap<OrderId, u16> {
    let mut first = BTreeMap::new();
    for r in tasks.filter_map(|t| t.room) {
        let turn = first.entry(r.room).or_insert(r.turn);
        *turn = r.turn.min(*turn);
    }
    first
}
