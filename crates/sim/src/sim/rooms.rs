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

use super::dug::{Scratch, bears, in_turn};
use super::more::{MORE_WAYS, MoreWay};
use super::spiral::{climbs_into, is_pillar, is_well, leaves_joined, winds_through};
use super::tasks::{manhattan, out_of_reach};
use super::{
    DigError, Event, OrderId, OrderKind, Sim, Task, TickReport, WayIn, WayKind, check_blocks,
};
use crate::level::Level;
use crate::path::Reach;
use crate::world::{Dir, Pos, World};

/// The least and the most levels a room has, floor to ceiling: two, one free over a dwarf's head.
pub const ROOM_HEIGHTS: (i32, i32) = (2, 6);
/// The levels dug from a room's floor: the one he stands on and the one over his head.
const REACH: i32 = 2;

/// How far from where they are put a room's stairs may go to lead out in a straight line.
const ASIDE: u32 = 3;

/// Which room an order is part of and when it is worked. Saved with the task, left out for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTurn {
    /// The room: the id of its first order.
    pub room: OrderId,
    /// 0 first.
    pub turn: u16,
}

/// How a dwarf gets from a room's floor up to its top level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Access {
    /// In one of its walls.
    Ladder,
    /// One flight a level, straight towards one of its walls, on rock left under them, up to a door in it.
    Stairs,
    /// Winding round a post, through its ceiling to the floor over it; in a "room" of 2 by 2, a stairwell alone (`spiral.rs`).
    Spiral,
    /// Flights round a pillar of rock, as spirals were dug before. Never asked for.
    OldSpiral,
}

/// The access asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomWish {
    /// `None`: a ladder where the room needs one.
    pub access: Option<Access>,
    /// The cell round the box, on its floor's level, nearest which the ladder or the door is to be, or, for a spiral, the cell in it with the
    /// least x and z of its four;
    /// `None`: where it does best.
    pub at: Option<Pos>,
    /// How many levels over the room's top one its ladder goes on, or its spiral comes out; 0: no higher than it must, a spiral at the
    /// first floor it finds.
    #[serde(default)]
    pub up: i32,
    /// The cell round the box, on its floor's level, nearest which its way in is to start when it needs one; `None`: the shortest.
    #[serde(default)]
    pub entry: Option<Pos>,
    /// The ways out it has besides.
    #[serde(default)]
    pub more: [Option<MoreWay>; MORE_WAYS],
}

impl RoomWish {
    /// The same asked of the room `by` levels up.
    fn moved(mut self, by: i32) -> RoomWish {
        self.at = self.at.map(|at| at.offset(0, by, 0));
        self.entry = self.entry.map(|at| at.offset(0, by, 0));
        for way in self.more.iter_mut().flatten() {
            way.at = way.at.offset(0, by, 0);
        }
        self
    }
}

/// A room being dug, to plan it again when something comes in its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct RoomOrder {
    /// `RoomTurn::room` of its orders.
    pub(super) room: OrderId,
    pub(super) low: Pos,
    pub(super) high: Pos,
    pub(super) wish: RoomWish,
    /// How many orders it was given; 0 in an older save.
    #[serde(default)]
    pub(super) total: u32,
    /// How many of its orders were done before it was changed or planned again. Saved, left out when none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(super) done: u32,
    /// How many times it was planned again.
    pub(super) again: u8,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// How many times a room is planned again, at most.
const REPLANS: u8 = 12;

/// The access a room gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomAccess {
    pub kind: Access,
    /// The cell of its wall on the floor's level: the ladder's foot, or under the door; of a spiral's four, the one with the least x and z.
    pub foot: Pos,
    /// Foot to top: the ladder's levels, or the flights and then the door, or a spiral's treads, two a level, and its last landing; dug already
    /// or not.
    pub blocks: Vec<Pos>,
    /// The way each flight rises, or each tread of a spiral goes on. The door has one when it is a flight too: the stairs go on out straight
    /// through the wall, with no landing.
    pub rises: Vec<Dir>,
    /// A spiral's landings, one a level: where a way may open on it.
    pub landings: Vec<Pos>,
}

/// What a room's order takes: its digs and its access, in the order they are given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomPlan {
    pub steps: Vec<(Pos, OrderKind, u16)>,
    /// `None` for a low room that asked for none.
    pub access: Option<RoomAccess>,
    /// Dug with it when nobody could get to it otherwise.
    pub way_in: Option<super::WayIn>,
    /// The ways out asked for besides, as `RoomWish::more` has them, each as high as it can be.
    pub more: Vec<RoomAccess>,
    /// Nobody could get to it, and no way in was found: it waits for one.
    pub shut: bool,
}

impl RoomPlan {
    /// Whether the stairs of its way in go on from the door of its own: they are one staircase, and moved as one.
    pub fn stairs_go_on(&self) -> bool {
        let Some((access, way)) = self.access.as_ref().zip(self.way_in.as_ref()) else {
            return false;
        };
        access.kind == Access::Stairs
            && way.kind == WayKind::Stairs
            && (access.blocks.last().zip(way.rise)).is_some_and(|(&door, rise)| {
                let up = i32::from(access.rises.len() == access.blocks.len());
                rise.step(door, up) == way.blocks[0]
            })
    }

    /// Whether they do so straight on.
    pub fn stairs_joined(&self) -> bool {
        self.stairs_go_on()
            && (self.access.as_ref().zip(self.way_in.as_ref()))
                .is_some_and(|(access, way)| access.rises.last() == way.rise.as_ref())
    }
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
    /// No 2 by 2 for a spiral, open or rock in the room and rock over it.
    NoSpiral,
    /// Dwarves get to it only high in its walls, and no door of its stairs can be there: dug, it would cut them off.
    StairsCutOff,
    /// This block cannot be dug.
    Block(Pos, DigError),
    /// Nor this one, for a way out asked for besides its access.
    Way(Pos, DigError),
}

impl fmt::Display for RoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RoomError::Height => {
                let (low, high) = ROOM_HEIGHTS;
                write!(f, "a room is {low} to {high} levels high")
            }
            RoomError::NoRoof(p) => {
                write!(f, "no solid level left over it, level {} is open", Level(p.y + 1))
            }
            RoomError::NoFloor(p) => write!(f, "open air under its floor, at level {}", Level(p.y - 1)),
            RoomError::Open => f.write_str("it is all open already"),
            RoomError::NoLadderWall => f.write_str("no solid wall beside it for its ladder"),
            RoomError::NoStairs => f.write_str(
                "no place for stairs: rock as long as it is high, and a wall for their door",
            ),
            RoomError::NoSpiral => f.write_str(
                "no place for a spiral: 2 by 2 blocks from its floor up, rock over its ceiling, and a way to its foot",
            ),
            RoomError::StairsCutOff => {
                f.write_str("its way in is too high for stairs: a ladder there, or a way in lower")
            }
            RoomError::Block(p, e) => write!(f, "{e}, at level {}", Level(p.y)),
            RoomError::Way(p, e) => {
                write!(
                    f,
                    "one of its ladders or stairs has no place there: {e}, at level {}",
                    Level(p.y)
                )
            }
        }
    }
}

impl std::error::Error for RoomError {}

impl Sim {
    /// What a room from `low` to `high` (its lowest and highest corner blocks) would order, or why it
    /// cannot be: every solid block of the box must be one a dig takes and free of orders, with a whole
    /// level of ground over it and under it, but where a spiral goes through. Blocks open already are left as they are, so a room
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
        if wish.access != Some(Access::Stairs) {
            return self.plan_with_ways(low, high, wish, reaches);
        }
        // With other ways out it keeps the stairs it has without them, though dwarves could get to it by those.
        if wish.more.iter().any(Option::is_some) {
            let alone = RoomWish {
                more: [None; super::MORE_WAYS],
                ..wish
            };
            if let Ok(plan) = self.check_room_with(low, high, alone, reaches)
                && (plan.way_in.as_ref()).is_some_and(|w| w.kind == WayKind::Stairs)
            {
                let all = self.with_more_ways(low, high, wish, reaches, plan);
                if all.is_ok() || high.y - low.y < REACH {
                    return all;
                }
            }
        }
        // One staircase, not one in the room and another out of it. In a low room, dug from its floor, the stairs out start there.
        if high.y - low.y < REACH && self.room_access(low, high).is_none() {
            let bare = RoomWish {
                access: None,
                ..wish
            };
            if self.has_stairs_out(low, high) {
                return self.plan_with_ways(low, high, bare, reaches);
            }
            // Begun, all but their lowest flight.
            if let Some((foot, wall)) = self.last_flight_out(low, high) {
                let mut plan = self.plan_with_ways(low, high, bare, reaches)?;
                if plan.way_in.is_none() && !plan.steps.iter().any(|s| s.0 == foot) {
                    plan.steps.insert(0, (foot, OrderKind::Step(wall), 0));
                    plan.way_in = Some(WayIn {
                        kind: WayKind::Stairs,
                        blocks: vec![foot],
                        rise: Some(wall),
                    });
                }
                return Ok(plan);
            }
            let out = RoomWish {
                entry: wish.entry.or(wish.at),
                ..wish
            };
            if let Ok(plan) = self.plan_ways(low, high, bare, out, reaches)
                && (plan.way_in.as_ref()).is_some_and(|w| w.kind == WayKind::Stairs)
            {
                return Ok(plan);
            }
        }
        // In a higher one they go on out in line with those in it, along the wall where they can.
        let wish = RoomWish {
            at: wish.at.or(wish.entry),
            ..wish
        };
        let plan = self.plan_with_ways(low, high, wish, reaches)?;
        if plan.way_in.is_none() || plan.stairs_joined() {
            return Ok(plan);
        }
        // Along a side of the room, or, put somewhere, a few cells from there at most.
        let places: Vec<Pos> = match (wish.at, plan.access.as_ref()) {
            (Some(at), Some(access)) => {
                let near = |p: &Pos| manhattan(*p, at);
                let mut cells: Vec<Pos> = (super::LADDER_WALLS.into_iter())
                    .map(|wall| wall_cells(low, high, wall))
                    .find(|cells| cells.contains(&access.foot))
                    .unwrap_or_default();
                cells.retain(|p| near(p) <= ASIDE && *p != access.foot);
                cells.sort_by_key(near);
                cells
            }
            _ => (super::LADDER_WALLS.into_iter())
                .flat_map(|wall| {
                    let cells = wall_cells(low, high, wall);
                    [cells.first().copied(), cells.last().copied()]
                })
                .flatten()
                .collect(),
        };
        let joined = (places.into_iter()).find_map(|at| {
            let along = RoomWish {
                at: Some(at),
                ..wish
            };
            (self.plan_with_ways(low, high, along, reaches).ok()).filter(RoomPlan::stairs_joined)
        });
        if joined.is_some() || plan.stairs_go_on() {
            return Ok(joined.unwrap_or(plan));
        }
        // Its door gives on nothing, and other stairs go out: rather the nearest place where they are one staircase, straight or turning.
        let mut cells: Vec<Pos> = (super::LADDER_WALLS.into_iter())
            .flat_map(|wall| wall_cells(low, high, wall))
            .collect();
        if let Some(at) = wish.at {
            cells.sort_by_key(|p| manhattan(*p, at));
        }
        // Not at the cost of stones: the colony may have none.
        let stones = |p: &RoomPlan| p.steps.iter().filter(|s| s.1.builds()).count();
        let whole = (cells.into_iter()).find_map(|at| {
            let there = RoomWish {
                at: Some(at),
                ..wish
            };
            (self.plan_with_ways(low, high, there, reaches).ok())
                .filter(|p| p.stairs_go_on() && stones(p) <= stones(&plan))
        });
        Ok(whole.unwrap_or(plan))
    }

    /// Whether stairs go up out of the room from its floor, through one of its walls.
    fn has_stairs_out(&self, low: Pos, high: Pos) -> bool {
        super::LADDER_WALLS.into_iter().any(|wall| {
            (wall_cells(low, high, wall).into_iter())
                .any(|p| self.world.is_step(p) && self.world.ramp(p) == Some(wall))
        })
    }

    /// The flight still to be cut at the foot of stairs that come down to one of the room's walls, and the way it rises.
    fn last_flight_out(&self, low: Pos, high: Pos) -> Option<(Pos, Dir)> {
        let world = &self.world;
        super::LADDER_WALLS.into_iter().find_map(|wall| {
            let foot = (wall_cells(low, high, wall).into_iter()).find(|&p| {
                let next = wall.step(p, 1);
                world.is_step(next)
                    && world.ramp(next) == Some(wall)
                    && check_blocks(world, p, OrderKind::Step(wall)).is_ok()
            })?;
            Some((foot, wall))
        })
    }

    /// The room with the ways out `wish` asks for, and a way in when it needs one.
    fn plan_with_ways(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        reaches: &[Reach],
    ) -> Result<RoomPlan, RoomError> {
        self.plan_ways(low, high, wish, wish, reaches)
    }

    /// As `plan_with_ways`, its way in as `out` asks.
    fn plan_ways(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        out: RoomWish,
        reaches: &[Reach],
    ) -> Result<RoomPlan, RoomError> {
        let plan = match self.plan_room(low, high, wish, reaches) {
            // Dug already, to be given one more way out.
            Err(RoomError::Open) if wish.up > 0 || wish.more.iter().any(Option::is_some) => {
                RoomPlan {
                    access: self.room_access(low, high),
                    ..RoomPlan::default()
                }
            }
            plan => plan?,
        };
        let plan = self.with_more_ways(low, high, wish, reaches, plan)?;
        if plan.steps.is_empty() {
            return Err(RoomError::Open);
        }
        Ok(self.with_way_in(low, high, out, reaches, plan))
    }

    /// For a room refused by `RoomError::NoRoof`, the nearest to it that could be: how many levels down, and how high. As high as
    /// asked when that can be, else the highest where it is, else the highest lower down. One dug already (`stays`) is not moved.
    pub fn room_that_fits(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        stays: bool,
        reaches: &[Reach],
    ) -> Option<(i32, i32)> {
        let height = high.y - low.y + 1;
        let fits = |down: i32, height: i32| {
            let low = low.offset(0, -down, 0);
            let top = Pos::new(high.x, low.y + height - 1, high.z);
            let wish = wish.moved(-down);
            let roofed = (low.z..=high.z)
                .all(|z| (low.x..=high.x).all(|x| self.world.is_full(Pos::new(x, top.y + 1, z))));
            roofed && self.plan_room(low, top, wish, reaches).is_ok()
        };
        let lower = 1..=if stays { 0 } else { low.y };
        let shorter = (ROOM_HEIGHTS.0..height).rev();
        (lower.clone().map(|down| (down, height)))
            .chain(shorter.clone().map(|h| (0, h)))
            .chain(shorter.flat_map(|h| lower.clone().map(move |down| (down, h))))
            .find(|&(down, h)| fits(down, h))
    }

    /// The room and its access, wherever dwarves can get.
    fn plan_room(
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
        // Its access leaves their place to the other ways out.
        let others: BTreeSet<Pos> = (wish.more.iter().flatten())
            .flat_map(|w| (0..height).map(|k| w.at.offset(0, k, 0)))
            .filter(|&p| !in_box(low, high, p))
            .collect();
        let going: BTreeSet<Pos> = going.union(&others).copied().collect();
        let ordered: BTreeSet<Pos> = self.designated_blocks().chain(others).collect();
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
        // What stands on it, stairs of this room, keeps it, and so does the landing they come up to. Its own ladder, now in
        // the middle of it, goes last, from the top.
        let (mut ladders, mut own) = (Vec::new(), BTreeSet::new());
        for p in (low.y..=high.y).flat_map(level) {
            if world.is_ladder(p) && own.insert(p) {
                let column = self.ladder_at(p).unwrap_or_default();
                if column
                    .iter()
                    .all(|&q| world.is_ladder(q) && in_box(low, high, q))
                {
                    own.extend(column.iter().copied());
                    ladders.extend(column.iter().rev().map(|&q| (q, OrderKind::TakeLadder)));
                }
            }
        }
        let taken = |p: Pos| ladders.iter().any(|&(q, _)| q == p);
        // One that goes on up through its ceiling stays: it is the way up, and out.
        let through = |p: Pos| goes_through(world, p, high.y);
        // Said before what else is in its way: nothing else mends it.
        if let Some(p) = level(high.y)
            .find(|p| !holds(p.up()) && !winds_through(world, p.up()) && !through(p.up()))
        {
            return Err(RoomError::NoRoof(p));
        }
        let there = self.room_access(low, high);
        // Asked for as it is.
        let same = there.as_ref().is_some_and(|a| {
            (wish.access.is_none() && ladders.is_empty())
                || (wish.access == Some(a.kind) && wish.at.is_none_or(|at| at == a.foot))
        });
        // Its old stairs go last too, once there is another way up beside them: when one is asked for, or they no longer come up to a
        // wall. Else they stay.
        let stay = there
            .as_ref()
            .filter(|_| same)
            .map_or(&[][..], |a| &a.blocks);
        let mut old = old_stairs(world, low, high, stay);
        if (same || wish.access.is_none()) && old.landing.is_empty() {
            old.orders.clear();
        }
        let of_the_room = |p: &Pos| {
            old.landing.contains(p)
                || (!bears(world, *p, high.y)
                    && !through(*p)
                    && !world.is_step(*p)
                    && world.wind(*p).is_none()
                    && !(world.is_ladder(*p) && taken(*p)))
        };
        for p in (low.y..=high.y).flat_map(level).filter(of_the_room) {
            if ordered.contains(&p) {
                return Err(RoomError::Block(p, DigError::AlreadyOrdered));
            }
            match check_blocks(world, p, OrderKind::Dig) {
                Ok(()) => digs.push(p),
                Err(DigError::NotSolid) => {}
                Err(e) => return Err(RoomError::Block(p, e)),
            }
        }
        if let Some(p) = level(low.y).find(|p| !holds(p.down()) && !climbs_into(world, *p)) {
            return Err(RoomError::NoFloor(p));
        }
        if digs.is_empty() && ladders.is_empty() && (same || wish.access.is_none()) {
            return Err(RoomError::Open);
        }
        let tall = height > REACH;
        let mut scratch: Scratch = None;
        // Of a room dug already, a ceiling one level thick is brought down from the floor: over it nobody could stand.
        let hangs = |p: Pos| tall && p.y == high.y && !world.is_full(p.down());
        let (access, carved, kept) = match wish.access {
            _ if same => (there.clone(), Vec::new(), BTreeSet::new()),
            Some(Access::Stairs) => {
                self.room_stairs(low, high, wish.at, &going, &old.columns, reaches)?
            }
            Some(Access::Spiral) => {
                self.room_spiral(low, high, wish, &going, &old.columns, reaches)?
            }
            _ if tall => self.room_ladder(low, high, wish.at, &ordered, &old.columns, reaches)?,
            _ => (None, Vec::new(), BTreeSet::new()),
        };
        digs.retain(|p| !kept.contains(p));
        // Its old spiral is taken away, when the new access does as well.
        let spiral = there.as_ref().filter(|a| a.kind == Access::Spiral && !same);
        if let Some(old) = spiral.filter(|a| !a.blocks.iter().any(|p| ordered.contains(p))) {
            ladders.extend((self.unwind(low, high, old, &carved, reaches).into_iter()).flatten());
        }
        // Its old ladder is walled up, when nobody goes elsewhere by it.
        if let Some(old) = there.filter(|a| a.kind == Access::Ladder && !same) {
            let own = (self.ladder_at(old.foot)).is_some_and(|c| c.len() == old.blocks.len());
            let new =
                (access.as_ref()).is_some_and(|a| a.kind != Access::Ladder || a.foot != old.foot);
            if own && new && !old.blocks.iter().any(|p| ordered.contains(p)) {
                let walled = self.wall_up(low, high, &old.blocks, &carved, reaches);
                ladders = (walled.into_iter().flatten()).collect();
                let after: Vec<_> = carved.iter().chain(&ladders).copied().collect();
                if !leaves_joined(
                    scratch.get_or_insert_with(|| World::clone(world)),
                    &after,
                    reaches,
                ) {
                    ladders.clear();
                }
            }
        }
        // Treads that lead nowhere, of a spiral given up before it was done.
        let lost: Vec<(Pos, OrderKind)> = lost_treads(world, low, high, access.as_ref())
            .into_iter()
            .filter(|p| !ordered.contains(p) && ladders.iter().all(|(q, _)| q != p))
            .map(|p| (p, OrderKind::Dig))
            .collect();
        if !lost.is_empty() {
            let dug = digs.iter().map(|&p| (p, OrderKind::Dig));
            let after: Vec<_> = (carved.iter().copied().chain(dug))
                .chain(ladders.iter().chain(&lost).copied())
                .collect();
            if leaves_joined(
                scratch.get_or_insert_with(|| World::clone(world)),
                &after,
                reaches,
            ) {
                ladders.extend(lost);
            }
        }
        if !old.orders.is_empty() {
            let new = (carved.iter().copied()).chain(digs.iter().map(|&p| (p, OrderKind::Dig)));
            let new: Vec<_> = new.chain(ladders.iter().copied()).collect();
            // Its door, a dead end without them, is walled up.
            let door = (old.door).map(|p| (p, OrderKind::Fill));
            let gone = [None, door].into_iter().find_map(|door| {
                let gone: Vec<_> = door.into_iter().chain(old.orders.iter().copied()).collect();
                let after: Vec<_> = new.iter().chain(&gone).copied().collect();
                leaves_joined(
                    scratch.get_or_insert_with(|| World::clone(world)),
                    &after,
                    reaches,
                )
                .then_some(gone)
            });
            match (gone, old.landing.first()) {
                (Some(gone), _) => ladders.extend(gone),
                (None, Some(&p)) => return Err(RoomError::Block(p, DigError::SupportsRamp)),
                (None, None) => {}
            }
        }
        if digs.is_empty() && carved.is_empty() && ladders.is_empty() {
            return Err(RoomError::Open);
        }
        let carved = in_turn(carved);
        // The stairs built first, then the digging, as when they are cut in the rock.
        let built = carved.iter().map(|s| s.2).max().unwrap_or(0);
        // One turn per level from the top one, `across` apart. A level over open air (a room made
        // taller) is dug from itself alone: from its far end back to the access.
        let across = high.x - low.x + high.z - low.z + 2;
        let turn = |p: Pos| {
            let Some(access) = access.as_ref().filter(|_| tall && p.y > low.y) else {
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
        // Given from the ceiling down as they are dug: between two as near, the older order goes first.
        digs.sort_by_key(|p| (turn(*p), p.z, p.x));
        let mut steps: Vec<_> = (carved.into_iter())
            .chain(digs.into_iter().map(|p| {
                let kind = if hangs(p) {
                    OrderKind::BringDown
                } else {
                    OrderKind::Dig
                };
                (p, kind, turn(p))
            }))
            .collect();
        let last = steps.iter().map(|s| s.2).max().unwrap_or(0);
        steps.extend(
            (ladders.into_iter().enumerate()).map(|(k, (p, kind))| (p, kind, last + 1 + k as u16)),
        );
        Ok(RoomPlan {
            steps,
            access,
            ..RoomPlan::default()
        })
    }

    /// The stairs of a room from `low` to `high`, their orders from the foot up, and the blocks of the box that
    /// are no digs of its own then: the flights with their headroom, and the rock left under them. A straight line of
    /// flights across the box, one a level, towards a wall and a door in it on the top level, with a cell of floor
    /// before the first. The door is one more flight when all there is past it is the ground a level up, or stairs that go on. Among them the nearest to `at`, then one whose door gives on a way dwarves walk,
    /// then one that stands before no way in, then along a side of the room, then as the ladder's walls.
    fn room_stairs(
        &self,
        low: Pos,
        high: Pos,
        at: Option<Pos>,
        going: &BTreeSet<Pos>,
        old: &BTreeSet<(i32, i32)>,
        reaches: &[Reach],
    ) -> Result<Found, RoomError> {
        let world = &self.world;
        let flights = high.y - low.y;
        let holds = |p: Pos| world.is_full(p) && !going.contains(&p);
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let high_up = entered_high(low, high, reaches);
        let (mut places, mut cut_off, mut scratch) = (Vec::new(), false, None);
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
                // Its flights, and where one steps onto them.
                if (-1..flights).any(|i| old.contains(&(step(i).x, step(i).z))) {
                    continue;
                }
                let under: Vec<Pos> = (0..flights)
                    .flat_map(|i| (1..=i).map(move |k| step(i).offset(0, -k, 0)))
                    .collect();
                let opens =
                    check_blocks(world, door, OrderKind::Dig).is_ok() || world.is_standable(door);
                let joins = walked(door)
                    || Dir::ALL
                        .iter()
                        .any(|&d| walked(d.step(door, 0)) && d != wall.opposite());
                let cut = world.is_step(door) && world.ramp(door) == Some(wall);
                let through = !joins && world.is_full(door) && walked(wall.step(door, 1));
                if !opens
                    || going.contains(&door)
                    || !holds(door.down())
                    || !(holds(door.up()) || cut || through)
                {
                    continue;
                }
                let mass: BTreeSet<Pos> = under.into_iter().collect();
                let steps: Vec<(Pos, Dir)> = (0..flights + i32::from(through))
                    .map(|i| (step(i), wall))
                    .collect();
                let digs: Vec<Pos> = Some(door)
                    .filter(|&p| world.is_full(p) && !through)
                    .into_iter()
                    .collect();
                let Some(carved) = self.laid(&steps, &mass, &digs, going, &mut scratch) else {
                    continue;
                };
                let joins = joins || through;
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
                let blocks: Vec<Pos> = (0..flights).map(step).chain([door]).collect();
                let kept: BTreeSet<Pos> = (mass.into_iter())
                    .chain((0..flights).flat_map(|i| [step(i), step(i).up()]))
                    .collect();
                let rises = vec![wall; flights as usize + usize::from(cut || through)];
                places.push((key, (rises, foot, blocks, kept, carved)));
            }
        }
        places.sort_by_key(|(key, _)| *key);
        // Built in the room's open space, they must leave in one piece the ground dwarves walk on.
        let mut can_be = |carved: &[(Pos, OrderKind)]| {
            let sorted = self.laying_order(low, high, carved, reaches, &mut scratch)?;
            (carved.iter().all(|(_, kind)| !kind.builds())
                || leaves_joined(scratch.as_mut()?, &sorted, reaches))
            .then_some(sorted)
        };
        let ((rises, foot, blocks, kept), carved) = (places.into_iter())
            .find_map(|(_, (rises, foot, blocks, kept, carved))| {
                Some(((rises, foot, blocks, kept), can_be(&carved)?))
            })
            .ok_or(if cut_off {
                RoomError::StairsCutOff
            } else {
                RoomError::NoStairs
            })?;
        let access = RoomAccess {
            kind: Access::Stairs,
            foot,
            rises,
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
        old: &BTreeSet<(i32, i32)>,
        reaches: &[Reach],
    ) -> Result<Found, RoomError> {
        let world = &self.world;
        let near = |p: Pos| Dir::ALL.map(|d| d.step(p, 0));
        let inside = (low.z..=high.z)
            .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)))
            .find(|&foot| {
                goes_through(world, foot, high.y) && at.is_none_or(|at| manhattan(at, foot) <= 1)
            });
        if let Some(foot) = inside {
            let access = RoomAccess {
                kind: Access::Ladder,
                foot,
                blocks: (0..=high.y - low.y).map(|k| foot.offset(0, k, 0)).collect(),
                rises: Vec::new(),
                landings: Vec::new(),
            };
            return Ok((Some(access), Vec::new(), BTreeSet::new()));
        }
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
                let inner = wall.opposite().step(foot, 0);
                if !stands || old.contains(&(inner.x, inner.z)) || !column.iter().all(carved) {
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

    /// Orders a room from `low` to `high`, whole, or says why it cannot be (`check_room`). One no dwarf could reach gets a way in
    /// (`RoomPlan::way_in`), else waits for one, as any order does.
    pub fn order_room(
        &mut self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
    ) -> Result<RoomPlan, RoomError> {
        let plan = self.check_room(low, high, wish)?;
        self.give_room(
            &plan,
            RoomOrder {
                room: OrderId(self.next_order),
                low,
                high,
                wish,
                total: 0,
                done: 0,
                again: 0,
            },
        );
        Ok(plan)
    }

    fn give_room(&mut self, plan: &RoomPlan, order: RoomOrder) {
        let room = order.room;
        let left: BTreeSet<OrderId> = (self.tasks.iter())
            .filter_map(|t| Some(t.room?.room))
            .collect();
        self.rooms.retain(|r| left.contains(&r.room));
        let total = plan.steps.len() as u32;
        self.rooms.push(RoomOrder { total, ..order });
        for &(target, kind, turn) in &plan.steps {
            self.push_room_task(target, kind, RoomTurn { room, turn });
        }
    }

    /// Plans again, on what is known now, each room an order of which failed this tick: a cavern opened in it, say. With the access
    /// asked for, else with a ladder, else none; what is open already is left, stones make good what is missing. When it cannot be, what is
    /// left of it stays ordered.
    pub(super) fn replan_rooms(&mut self, report: &mut TickReport) {
        for room in std::mem::take(&mut self.upset) {
            let Some(at) = self.rooms.iter().position(|r| r.room == room) else {
                continue;
            };
            let order = self.rooms[at];
            let left: Vec<OrderId> = (self.tasks.iter())
                .filter(|t| t.in_room(room))
                .map(|t| t.id)
                .collect();
            if order.again >= REPLANS {
                continue;
            }
            let mut after = self.clone();
            after.drop_tasks(&left);
            let (low, high) = (order.low, order.high);
            let ladder = RoomWish {
                access: Some(Access::Ladder),
                ..RoomWish::default()
            };
            let alone = RoomWish {
                up: 0,
                more: Default::default(),
                ..order.wish
            };
            let tall = high.y - low.y >= REACH;
            let mut wishes = vec![order.wish, alone, RoomWish::default()];
            if order.wish.access == Some(Access::Spiral) && is_well(low, high) {
                wishes.truncate(1); // stairs, or nothing: no pit
            } else if tall {
                wishes.insert(2, ladder);
            }
            // With no stone, first one that takes none: what is to be built would keep the rest waiting for good.
            let stones = after.any_stone();
            let plan = |frugal: bool| {
                (wishes.iter()).find_map(|&wish| match after.check_room(low, high, wish) {
                    Ok(plan) if frugal && plan.steps.iter().any(|s| s.1.builds()) => None,
                    Ok(plan) => Some(Some((plan, wish))),
                    Err(RoomError::Open) => Some(None),
                    Err(_) => None,
                })
            };
            let found = plan(!stones).or_else(|| (!stones).then(|| plan(false)).flatten());
            let Some(found) = found else {
                self.reopen(at);
                continue;
            };
            let kind = found
                .as_ref()
                .and_then(|(plan, _)| Some(plan.access.as_ref()?.kind));
            if let Some((plan, wish)) = found {
                let room = OrderId(after.next_order);
                let again = order.again + 1;
                let done = self.room_done(&order);
                after.give_room(
                    &plan,
                    RoomOrder {
                        room,
                        wish,
                        done,
                        again,
                        ..order
                    },
                );
            }
            *self = after;
            // Told once, for all that failed.
            let of_it = |e: &Event| matches!(e, Event::OrderFailed { target, .. } if in_box(low.offset(-1, 0, -1), high.offset(1, 2, 1), *target));
            report.events.retain(|e| !of_it(e));
            report.items_changed = true;
            report.events.push(Event::RoomReplanned {
                low,
                high,
                access: kind,
            });
        }
    }

    /// Whether a refusal `reason` leaves `order` in the list, to be tried again: one of a room's that
    /// would cut someone off now, a block in the middle of a level others are still to dig, or that holds stairs still to be
    /// taken away. It can go once those round it, or over it, have.
    pub(super) fn tried_again(&self, order: OrderId, reason: DigError) -> bool {
        let Some(task) = (self.tasks.iter()).find(|t| t.id == order && t.room.is_some()) else {
            return false;
        };
        match reason {
            DigError::WouldTrap => true,
            // Its old stairs or ladder, to be taken away before what they stand on.
            DigError::SupportsRamp | DigError::SupportsLadder => (self.tasks.iter()).any(|t| {
                t.target == task.target.up() && t.room.map(|r| r.room) == task.room.map(|r| r.room)
            }),
            _ => false,
        }
    }

    /// What is left of a room where nobody gets any more, nor to the rest of it, though its floor is walked right under it: the last of a
    /// ceiling, cut off by what was open or dug before it. It is brought down from there.
    pub(super) fn bring_down(&mut self, reserved: &BTreeSet<OrderId>, regions: &[Reach]) {
        let world = &self.world;
        let busy: BTreeSet<OrderId> = (self.tasks.iter())
            .filter(|t| reserved.contains(&t.id) || !out_of_reach(world, t.target, t.kind, regions))
            .filter_map(|t| t.room.map(|r| r.room))
            .collect();
        let stranded = |t: &Task| {
            t.kind == OrderKind::Dig
                && t.room.is_some_and(|r| !busy.contains(&r.room))
                && !out_of_reach(world, t.target, OrderKind::BringDown, regions)
        };
        // Seldom any: the tasks are left alone then, and what is kept of them holds (`Kept`).
        let down: Vec<usize> = (0..self.tasks.len())
            .filter(|&k| stranded(&self.tasks[k]))
            .collect();
        for k in down {
            self.tasks[k].kind = OrderKind::BringDown;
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
        let stones = self.any_stone();
        let first = turns((self.tasks.iter()).filter(|t| {
            t.room.is_some()
                && (stones || !t.kind.builds() || reserved.contains(&t.id))
                && (reserved.contains(&t.id)
                    || !out_of_reach(&self.world, t.target, t.kind, regions))
        }));
        move |task| (task.room).is_some_and(|r| first.get(&r.room).is_some_and(|&t| t < r.turn))
    }
}

/// The straight stairs that stand in a room to be changed.
#[derive(Default)]
struct OldStairs {
    /// What takes them away, from their top, each with the blocks under it.
    orders: Vec<(Pos, OrderKind)>,
    columns: BTreeSet<(i32, i32)>,
    /// The blocks of the room under the landing they come up to, when it was a wall of theirs.
    landing: Vec<Pos>,
    /// The cell they come up to, when it is out of the room.
    door: Option<Pos>,
}

/// The treads in the room that are not of `access`, nor of a spiral that goes on through its ceiling, from their top.
fn lost_treads(world: &World, low: Pos, high: Pos, access: Option<&RoomAccess>) -> Vec<Pos> {
    let mut lost: Vec<Pos> = (low.y..=high.y)
        .flat_map(|y| (low.z..=high.z).map(move |z| (y, z)))
        .flat_map(|(y, z)| (low.x..=high.x).map(move |x| Pos::new(x, y, z)))
        .filter(|p| access.is_none_or(|a| !a.blocks.contains(p)))
        .filter(|&p| {
            let treads = super::spiral::spiral_at(world, p);
            treads.is_some_and(|t| t.iter().all(|&q| in_box(low, high, q)))
        })
        .collect();
    lost.sort_by_key(|p| std::cmp::Reverse(p.y));
    lost
}

fn old_stairs(world: &World, low: Pos, high: Pos, stay: &[Pos]) -> OldStairs {
    let mut old = OldStairs::default();
    let mut steps: Vec<(Pos, Dir)> = (low.y..=high.y)
        .flat_map(|y| (low.z..=high.z).map(move |z| (y, z)))
        .flat_map(|(y, z)| (low.x..=high.x).map(move |x| Pos::new(x, y, z)))
        .filter(|p| world.is_step(*p) && !stay.contains(p))
        // A spiral's wind round their pillar.
        .filter(|&p| !Dir::ALL.iter().any(|d| is_pillar(world, d.step(p, 0))))
        .filter_map(|p| Some((p, world.ramp(p)?)))
        .collect();
    steps.sort_by_key(|&(p, _)| (std::cmp::Reverse(p.y), p));
    for &(p, rise) in &steps {
        old.columns.insert((p.x, p.z));
        let under = (low.y..p.y).rev().map(|y| Pos::new(p.x, y, p.z));
        old.orders.push((p, OrderKind::Dig));
        old.orders.extend(
            under
                .filter(|&q| world.is_full(q))
                .map(|q| (q, OrderKind::Dig)),
        );
        let top = rise.step(p, 1);
        if world.ramp(top).is_some() {
            continue;
        }
        if in_box(low, high, Pos::new(top.x, low.y, top.z)) {
            let under = (low.y..top.y).map(|y| Pos::new(top.x, y, top.z));
            old.landing.extend(under.filter(|&q| world.is_full(q)));
        } else {
            old.door = Some(top);
        }
    }
    old
}

/// An access, the orders that carve it, and the blocks of the box that are no longer to dig.
pub(super) type Found = (Option<RoomAccess>, Vec<(Pos, OrderKind)>, BTreeSet<Pos>);

/// Whether a ladder goes from `p` on up through a ceiling over the level `top`.
pub(super) fn goes_through(world: &World, p: Pos, top: i32) -> bool {
    (p.y..=(top + 1).max(p.y)).all(|y| world.is_ladder(Pos::new(p.x, y, p.z)))
}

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
pub(super) fn wall_cells(low: Pos, high: Pos, wall: Dir) -> Vec<Pos> {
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

/// The lowest turn of each room among `tasks`.
pub(super) fn turns<'a>(tasks: impl Iterator<Item = &'a Task>) -> BTreeMap<OrderId, u16> {
    let mut first = BTreeMap::new();
    for r in tasks.filter_map(|t| t.room) {
        let turn = first.entry(r.room).or_insert(r.turn);
        *turn = r.turn.min(*turn);
    }
    first
}
