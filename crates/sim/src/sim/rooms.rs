//! Rooms: a box of blocks ordered whole, a floor's rectangle and a ceiling's height (the room tool).
//!
//! A dwarf digs no higher than his head: a room of up to `REACH` levels is dug from its floor, a taller
//! one needs an access up to its top level (`Access`), and is dug from the ceiling down: a ladder in its wall, or
//! stairs left in its rock, up to a door in a wall. Its orders are
//! plain digs, ladder levels and flights of stairs, each with its turn (`RoomTurn`): the floor's level and the access
//! first, then the top level, and down. `Sim::assign` keeps to the turns; `Sim::cancel` takes the whole room.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::spiral::{is_landing, is_pillar, is_well, winds_through};
use super::tasks::{manhattan, out_of_reach};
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

/// How a dwarf gets from a room's floor up to its top level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// In one of its walls.
    Ladder,
    /// One flight a level, straight towards one of its walls, on rock left under them, up to a door in it.
    Stairs,
    /// Winding round a pillar, through its ceiling to the floor over it; in a "room" of 3 by 3, a stairwell alone (`spiral.rs`).
    Spiral,
}

/// The access asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomWish {
    /// `None`: a ladder where the room needs one.
    pub access: Option<Access>,
    /// The cell round the box, on its floor's level, nearest which the ladder or the door is to be, or the cell in it for a
    /// spiral's pillar;
    /// `None`: where it does best.
    pub at: Option<Pos>,
}

/// The access a room gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomAccess {
    pub kind: Access,
    /// The cell of its wall on the floor's level: the ladder's foot, or under the door; a spiral's pillar.
    pub foot: Pos,
    /// Foot to top: the ladder's levels, or the flights and then the door, or the last landing; dug already or not.
    pub blocks: Vec<Pos>,
    /// The way each flight rises.
    pub rises: Vec<Dir>,
    /// A spiral's landings, one a level: where a way may open on it.
    pub landings: Vec<Pos>,
}

/// What a room's order takes: its digs and its access, in the order they are given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPlan {
    pub steps: Vec<(Pos, OrderKind, u16)>,
    /// `None` for a low room that asked for none.
    pub access: Option<RoomAccess>,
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
    /// It is too short for the stairs each way, or open already where they would be.
    NoStairs,
    /// No 3 by 3 of rock for a spiral, from its floor to the level over its ceiling.
    NoSpiral,
    /// Dwarves get to it only high in its walls, and no door of its stairs can be there: dug, it would cut them off.
    StairsCutOff,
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
            RoomError::NoStairs => f.write_str(
                "no place for stairs: rock as long as it is high, and a wall for their door",
            ),
            RoomError::NoSpiral => f.write_str(
                "no place for a spiral: 3 by 3 of rock from its floor up through its ceiling, and a way to its foot",
            ),
            RoomError::StairsCutOff => {
                f.write_str("its way in is too high for stairs: a ladder there, or a way in lower")
            }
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
    /// can be made larger or taller, and so are stairs and what they stand on. It reads the world as the colony knows it.
    pub fn check_room(&self, low: Pos, high: Pos, wish: RoomWish) -> Result<RoomPlan, RoomError> {
        self.check_room_with(low, high, wish, &self.reaches())
    }

    /// Same answer as `check_room`, given `self.reaches()` of this same state: for a preview.
    pub fn check_room_with(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        reaches: &[Reach],
    ) -> Result<RoomPlan, RoomError> {
        let world = &self.world;
        // Smoothing leaves its block where it is.
        let going: BTreeSet<Pos> = (self.tasks.iter())
            .filter(|t| t.kind != OrderKind::Smooth && t.kind != OrderKind::SmoothFloor)
            .flat_map(|t| super::order_blocks(world, t.target, t.kind))
            .collect();
        if wish.access == Some(Access::Spiral) && is_well(low, high) {
            return self.check_well(low, high, &going, reaches);
        }
        let height = high.y - low.y + 1;
        if !(ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1).contains(&height) {
            return Err(RoomError::Height);
        }
        let ordered: BTreeSet<Pos> = self.designated_blocks().collect();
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
        // What stands on it, stairs of this room, keeps it, and so does the landing they come up to.
        let bears = |p: Pos| {
            (p.y..=high.y + 2)
                .map(|y| Pos::new(p.x, y, p.z))
                .find(|&q| !world.is_full(q))
                .is_some_and(|q| world.is_step(q) || is_landing(world, q))
                || is_pillar(world, p)
        };
        for p in (low.y..=high.y).flat_map(level).filter(|&p| !bears(p)) {
            if ordered.contains(&p) {
                return Err(RoomError::Block(p, DigError::AlreadyOrdered));
            }
            match check_blocks(world, p, OrderKind::Dig) {
                Ok(()) => digs.push(p),
                Err(DigError::NotSolid) => {}
                Err(e) => return Err(RoomError::Block(p, e)),
            }
        }
        if let Some(p) = level(high.y).find(|p| !holds(p.up()) && !winds_through(world, p.up())) {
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
        let (access, carved, kept) = match wish.access {
            Some(Access::Stairs) => self.room_stairs(low, high, wish.at, &going, reaches)?,
            Some(Access::Spiral) => self.room_spiral(low, high, wish.at, &going, reaches)?,
            _ if tall => self.room_ladder(low, high, wish.at, &ordered, reaches)?,
            _ => (None, Vec::new(), BTreeSet::new()),
        };
        digs.retain(|p| !kept.contains(p));
        // One turn per level from the top one, `across` apart. A level over open air (a room made
        // taller) is dug from itself alone: from its far end back to the access.
        let across = high.x - low.x + high.z - low.z + 2;
        let turn = |p: Pos| {
            let Some(access) = access.as_ref().filter(|_| tall && p.y > low.y) else {
                return 0;
            };
            let way = access.blocks[(p.y - low.y) as usize];
            let back = if p.y > low.y + 1 && !world.is_full(p.down()) {
                (across - (p.x - way.x).abs() - (p.z - way.z).abs()).max(0)
            } else {
                0
            };
            ((high.y - p.y) * across + 1 + back) as u16
        };
        // Given from the ceiling down as they are dug: between two as near, the older order goes first.
        digs.sort_by_key(|p| (turn(*p), p.z, p.x));
        let steps = (carved.into_iter().map(|(p, kind)| (p, kind, 0)))
            .chain(digs.into_iter().map(|p| (p, OrderKind::Dig, turn(p))))
            .collect();
        Ok(RoomPlan { steps, access })
    }

    /// The stairs of a room from `low` to `high`, their orders from the foot up, and the blocks of the box that
    /// are no digs of its own then: the flights with their headroom, and the rock left under them. A straight line of
    /// flights across the box, one a level, towards a wall and a door in it on the top level, with a cell of floor
    /// before the first. Among them the nearest to `at`, then one whose door gives on a way dwarves walk,
    /// then one that stands before no way in, then along a side of the room, then as the ladder's walls.
    fn room_stairs(
        &self,
        low: Pos,
        high: Pos,
        at: Option<Pos>,
        going: &BTreeSet<Pos>,
        reaches: &[Reach],
    ) -> Result<Found, RoomError> {
        let world = &self.world;
        let flights = high.y - low.y;
        let holds = |p: Pos| world.is_full(p) && !going.contains(&p);
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let high_up = entered_high(low, high, reaches);
        let (mut best, mut cut_off) = (None, false);
        for (side, wall) in super::LADDER_WALLS.into_iter().enumerate() {
            let (dx, dz) = wall.delta();
            let long = if dx != 0 {
                high.x - low.x
            } else {
                high.z - low.z
            } + 1;
            let wide = if dx != 0 {
                high.z - low.z
            } else {
                high.x - low.x
            } + 1;
            if long <= flights || wide < 2 {
                continue;
            }
            for foot in wall_cells(low, high, wall) {
                let step = |i: i32| foot.offset(dx * (i - flights), i, dz * (i - flights));
                let door = foot.offset(0, flights, 0);
                let under: Vec<Pos> = (0..flights)
                    .flat_map(|i| (1..=i).map(move |k| step(i).offset(0, -k, 0)))
                    .collect();
                let carved = |i: i32| {
                    let p = step(i);
                    holds(p)
                        && !going.contains(&p.up())
                        && check_blocks(world, p, OrderKind::Step(wall)).is_ok()
                };
                let opens =
                    check_blocks(world, door, OrderKind::Dig).is_ok() || world.is_standable(door);
                if !(0..flights).all(carved)
                    || !under.iter().all(|&p| holds(p))
                    || !opens
                    || going.contains(&door)
                    || !holds(door.down())
                    || !holds(door.up())
                {
                    continue;
                }
                let mass: BTreeSet<Pos> = (0..flights).map(step).chain(under).collect();
                let joins = walked(door)
                    || Dir::ALL
                        .iter()
                        .any(|&d| walked(d.step(door, 0)) && d != wall.opposite());
                if high_up && !joins {
                    cut_off = true;
                    continue;
                }
                // Nobody stands under a flight nor over it: a way in there would lead nowhere.
                let column =
                    |i: i32| (low.y..=high.y).map(move |y| Pos::new(step(i).x, y, step(i).z));
                let bars = ((0..flights).flat_map(column))
                    .flat_map(|p| Dir::ALL.map(|d| d.step(p, 0)))
                    .any(|q| q != door && !in_box(low, high, q) && walked(q));
                let inner = foot.offset(-dx, 0, -dz);
                let along_a_side = if dx != 0 {
                    inner.z == low.z || inner.z == high.z
                } else {
                    inner.x == low.x || inner.x == high.x
                };
                let far = at.map_or(0, |at| manhattan(at, foot));
                let key = (far, bars, !joins, !along_a_side, side, foot.z, foot.x);
                if best.as_ref().is_none_or(|(k, _)| key < *k) {
                    let blocks: Vec<Pos> = (0..flights).map(step).chain([door]).collect();
                    let kept = (mass.into_iter())
                        .chain((0..flights).map(|i| step(i).up()))
                        .collect();
                    best = Some((key, (wall, foot, blocks, kept)));
                }
            }
        }
        let (wall, foot, blocks, kept) = best
            .ok_or(if cut_off {
                RoomError::StairsCutOff
            } else {
                RoomError::NoStairs
            })?
            .1;
        let (door, flights) = blocks.split_last().expect("a door at least");
        let mut carved: Vec<_> = (flights.iter())
            .map(|&p| (p, OrderKind::Step(wall)))
            .collect();
        if world.is_full(*door) {
            carved.push((*door, OrderKind::Dig));
        }
        let access = RoomAccess {
            kind: Access::Stairs,
            foot,
            rises: vec![wall; flights.len()],
            landings: Vec::new(),
            blocks,
        };
        Ok((Some(access), carved, kept))
    }

    /// The ladder of a room from `low` to `high` and its levels to carve, foot to top: a column of the
    /// walls beside it, solid from the floor's level to the top one and under a roof, its ladder on
    /// the far side from the room. Among them the nearest to `at`, then one that has some of it already (a room made taller),
    /// then one that opens on the least else, then on a far side for the 3D view's starting camera
    /// (`LADDER_WALLS`), then nearest the middle of its side. Where dwarves get to the room only higher
    /// than they climb from its floor, first of all one they step onto from there: with the room dug,
    /// it is the way down. No level when it is there up to the top.
    fn room_ladder(
        &self,
        low: Pos,
        high: Pos,
        at: Option<Pos>,
        ordered: &BTreeSet<Pos>,
        reaches: &[Reach],
    ) -> Result<Found, RoomError> {
        let world = &self.world;
        let near = |p: Pos| Dir::ALL.map(|d| d.step(p, 0));
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let high_up = entered_high(low, high, reaches);
        let mut best = None;
        for (side, wall) in super::LADDER_WALLS.into_iter().enumerate() {
            for foot in wall_cells(low, high, wall) {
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
                let far = at.map_or(0, |at| manhattan(at, foot));
                let key = (
                    far,
                    std::cmp::Reverse(there),
                    high_up && !joins,
                    open,
                    side,
                    off,
                );
                if best.as_ref().is_none_or(|(k, _, _)| key < *k) {
                    let joined = (column.iter()).find_map(|&p| world.ladder_wall(p));
                    best = Some((key, column, joined.unwrap_or(wall)));
                }
            }
        }
        let (_, column, wall) = best.ok_or(RoomError::NoLadderWall)?;
        let carved = (column.iter())
            .filter(|&&p| !world.is_ladder(p))
            .map(|&p| (p, OrderKind::Ladder(wall)))
            .collect();
        let access = RoomAccess {
            kind: Access::Ladder,
            foot: column[0],
            blocks: column,
            rises: Vec::new(),
            landings: Vec::new(),
        };
        Ok((Some(access), carved, BTreeSet::new()))
    }

    /// Orders a room from `low` to `high`, whole, or says why it cannot be (`check_room`). One no dwarf
    /// can reach yet waits for a way in, as any order does.
    pub fn order_room(
        &mut self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
    ) -> Result<RoomPlan, RoomError> {
        let plan = self.check_room(low, high, wish)?;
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

    /// What is left of a room where nobody gets any more, nor to the rest of it, though its floor is walked right under it: the last of a
    /// ceiling, cut off by what was open or dug before it. It is brought down from there.
    pub(super) fn bring_down(&mut self, reserved: &BTreeSet<OrderId>, regions: &[Reach]) {
        let world = &self.world;
        let busy: BTreeSet<OrderId> = (self.tasks.iter())
            .filter(|t| reserved.contains(&t.id) || !out_of_reach(world, t.target, t.kind, regions))
            .filter_map(|t| t.room.map(|r| r.room))
            .collect();
        for t in &mut self.tasks {
            if t.kind == OrderKind::Dig
                && t.room.is_some_and(|r| !busy.contains(&r.room))
                && !out_of_reach(world, t.target, OrderKind::BringDown, regions)
            {
                t.kind = OrderKind::BringDown;
            }
        }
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

/// An access, the orders that carve it, and the blocks of the box that are no longer to dig.
pub(super) type Found = (Option<RoomAccess>, Vec<(Pos, OrderKind)>, BTreeSet<Pos>);

/// Whether dwarves get to the room, but only higher than they climb from its floor.
pub(super) fn entered_high(low: Pos, high: Pos, reaches: &[Reach]) -> bool {
    let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
    (0..=high.y - low.y)
        .find(|&up| {
            (Dir::ALL.iter())
                .flat_map(|&wall| wall_cells(low, high, wall))
                .any(|p| walked(p.offset(0, up, 0)))
        })
        .is_some_and(|up| up >= REACH)
}

/// The cells of the wall on the side `wall` of the box, on its lowest level.
fn wall_cells(low: Pos, high: Pos, wall: Dir) -> Vec<Pos> {
    let (xs, zs) = match wall {
        Dir::PlusX => (high.x + 1..=high.x + 1, low.z..=high.z),
        Dir::MinusX => (low.x - 1..=low.x - 1, low.z..=high.z),
        Dir::PlusZ => (low.x..=high.x, high.z + 1..=high.z + 1),
        Dir::MinusZ => (low.x..=high.x, low.z - 1..=low.z - 1),
    };
    zs.flat_map(|z| xs.clone().map(move |x| Pos::new(x, low.y, z)))
        .collect()
}

pub(super) fn in_box(low: Pos, high: Pos, p: Pos) -> bool {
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
