//! The search for a room's way in (`Sim::with_way_in`): every way there could be from its walls and from the door of its stairs, and the best
//! of them that leads out and cuts nobody off.

use std::cell::Cell;
use std::collections::BTreeSet;

use super::rooms::wall_cells;
use super::spiral::leaves_joined;
use super::tasks::manhattan;
use super::trap::{Was, do_orders, undo_orders};
use super::trials::{Trials, blocks_of};
use super::way_in::{floor_cells, inside_until};
use super::{
    Access, LADDER_WALLS, OrderKind, RoomPlan, RoomWish, Sim, WayIn, WayKind, check_blocks, walked,
};
use crate::path::Reach;
use crate::world::{Dir, Pos, World};

/// The longest gallery, and the most levels of a ladder or of stairs, a way in has.
const GALLERY: i32 = 24;
const CLIMB: i32 = 40;

/// A way in there could be.
pub(super) struct Candidate {
    /// The least first: the stairs' turn past the room's own door (`Search::turns`), 4 when they are none; its cost; how far from
    /// the middle of its wall.
    pub(super) key: (u8, i32, i32),
    pub(super) way: WayIn,
    /// What each of its blocks is ordered as.
    kind: OrderKind,
}

pub(super) struct Search<'a> {
    sim: &'a Sim,
    low: Pos,
    high: Pos,
    wish: RoomWish,
    reaches: &'a [Reach],
    /// With `Trials::after`, the world with every order done, those of the room too until `end`.
    trials: &'a mut Trials,
    /// The orders of the room, and what they changed there.
    own: Vec<(Pos, OrderKind)>,
    undo: Vec<(Pos, Was)>,
    /// Whether the way must lead to the open air, and not only to ground walked now: looked for when it matters (`settle_outdoors`).
    outdoors: Option<bool>,
    /// The blocks the room's orders take.
    going: BTreeSet<Pos>,
    /// The door of the room's own stairs, and the way they rise.
    door: Option<(Pos, Dir)>,
    /// The same when it can be a flight as the others: stairs that go on from it then have no landing.
    through: Option<(Pos, Dir)>,
}

/// Whether `p` is the ground under the open air.
pub(super) fn sky(world: &World, p: Pos) -> bool {
    world.surface_level(p.x, p.z) == Some(p.y)
}

impl<'a> Search<'a> {
    /// For the room from `low` to `high`, whose orders are `own`.
    pub(super) fn new(
        sim: &'a Sim,
        trials: &'a mut Trials,
        (low, high): (Pos, Pos),
        wish: RoomWish,
        reaches: &'a [Reach],
        own: Vec<(Pos, OrderKind)>,
    ) -> Self {
        let mut undo = Vec::new();
        do_orders(trials.after(sim), &own, &mut undo);
        Self {
            sim,
            low,
            high,
            wish,
            reaches,
            trials,
            going: blocks_of(sim, &own),
            own,
            undo,
            outdoors: None,
            door: None,
            through: None,
        }
    }

    /// Takes the room's orders back from `Trials::after`.
    pub(super) fn end(mut self) {
        undo_orders(self.trials.after(self.sim), &mut self.undo);
    }

    pub(super) fn room(&self) -> (Pos, Pos) {
        (self.low, self.high)
    }

    /// The world with every order done, those of the room too.
    pub(super) fn after(&mut self) -> &mut World {
        self.trials.after(self.sim)
    }

    /// Ground walked now is no way in when the room cuts it off from the open air: stairs of one given up, that it digs the foot of.
    fn settle_outdoors(&mut self) {
        let (sim, reaches) = (self.sim, self.reaches);
        let cuts_off = self.trials.under_the_sky(sim, reaches) && {
            undo_orders(self.trials.after(sim), &mut self.undo);
            self.trials.find_left(sim, reaches);
            do_orders(self.trials.after(sim), &self.own, &mut self.undo);
            !self.trials.leaves_joined(&self.undo, reaches)
        };
        self.outdoors = Some(cuts_off);
    }

    /// The cells one gets to from the room's floor once the orders are done, and whether a way in is among them.
    pub(super) fn entered(&mut self) -> (BTreeSet<Pos>, bool) {
        self.try_entering().unwrap_or_else(|| {
            self.settle_outdoors();
            self.try_entering().expect("settled")
        })
    }

    /// `entered`, or `None` when it takes to know whether the way must lead to the open air (`settle_outdoors`): it comes first to ground
    /// walked that is not.
    fn try_entering(&mut self) -> Option<(BTreeSet<Pos>, bool)> {
        let (low, high, reaches, outdoors) = (self.low, self.high, self.reaches, self.outdoors);
        let after = &*self.after();
        let unsure = Cell::new(false);
        let entered = inside_until(after, floor_cells(after, low, high), |p| {
            walked(reaches, p)
                && (outdoors == Some(false) || sky(after, p) || {
                    unsure.set(outdoors.is_none());
                    unsure.get()
                })
        });
        (!unsure.get()).then_some(entered)
    }

    /// Finds what the ways go round, and the door they may go on from.
    pub(super) fn start_from(&mut self, plan: &RoomPlan) {
        let sim = self.sim;
        let world = &sim.world;
        self.door = (plan.access.as_ref())
            .filter(|a| a.kind == Access::Stairs)
            .and_then(|a| Some((*a.blocks.last()?, *a.rises.last()?)));
        self.through = self.door.filter(|&(p, rise)| {
            self.wish.access == Some(Access::Stairs)
                && (plan.steps.iter()).any(|&(q, kind, _)| q == p && kind == OrderKind::Dig)
                && !self.going(p.up())
                && check_blocks(world, p, OrderKind::Step(rise)).is_ok()
        });
    }

    /// Whether an order takes `p`.
    fn going(&self, p: Pos) -> bool {
        self.going.contains(&p) || self.trials.ordered.contains(&p)
    }

    /// Whether `p` is rock no order takes, that can be dug.
    fn free(&self, p: Pos) -> bool {
        let world = &self.sim.world;
        world.is_full(p)
            && self.trials.is_full_after(p)
            && !self.going(p)
            && check_blocks(world, p, OrderKind::Dig).is_ok()
    }

    /// Every way in from the room, whose floor and what is open from it is `room`.
    pub(super) fn ways(&self, plan: &RoomPlan, room: &BTreeSet<Pos>) -> Vec<Candidate> {
        let mut ways: Vec<Candidate> = Vec::new();
        ways.extend(self.own_ladder_up(plan));
        // Better still, no landing at all: the door is a flight.
        if let Some((door, rise)) = self.through
            && let Some(way) = self.stairs_out(rise.step(door, 1), rise)
        {
            ways.push(Candidate {
                key: (0, way.blocks.len() as i32, 0),
                way,
                kind: OrderKind::Step(rise),
            });
        }
        for (p, out) in self.starts(room) {
            let aside = self.aside(p);
            if let Some(way) = self.gallery(p, out) {
                ways.push(Candidate {
                    key: (4, way.blocks.len() as i32, aside),
                    way,
                    kind: OrderKind::Dig,
                });
            }
            if self.wish.access == Some(Access::Stairs)
                && let Some(way) = self.stairs_out(p, out)
            {
                ways.push(Candidate {
                    key: (self.turns(p, out), way.blocks.len() as i32, aside),
                    way,
                    kind: OrderKind::Step(out),
                });
            }
            if let Some(way) = self.ladder_up(p) {
                ways.push(Candidate {
                    key: (4, 2 * way.blocks.len() as i32, aside),
                    way,
                    kind: OrderKind::Ladder(out),
                });
            }
        }
        ways
    }

    /// Where a way may begin, and which way it goes: from one of the room's walls, on its floor, or past the door of its stairs.
    fn starts(&self, room: &BTreeSet<Pos>) -> Vec<(Pos, Dir)> {
        let mut starts: Vec<(Pos, Dir)> = Vec::new();
        for wall in LADDER_WALLS {
            let cells = wall_cells(self.low, self.high, wall).into_iter();
            starts.extend(
                cells
                    .filter(|&p| room.contains(&wall.opposite().step(p, 0)))
                    .map(|p| (p, wall)),
            );
        }
        if let Some((door, rise)) = self.door {
            let on = Dir::ALL.into_iter().filter(|&d| d != rise.opposite());
            starts.extend(on.map(|d| (d.step(door, 0), d)));
        }
        starts
    }

    /// Stairs past the room's own door: 1 straight on, its stairs go on; 2 turning from it; 3 from elsewhere.
    fn turns(&self, p: Pos, out: Dir) -> u8 {
        match self.door {
            Some((door, rise)) if rise.step(door, 0) == p && out == rise => 1,
            Some((door, _)) if out.step(door, 0) == p => 2,
            _ => 3,
        }
    }

    /// How far `p` is from the middle of its wall, in half cells.
    fn aside(&self, p: Pos) -> i32 {
        let (low, high) = (self.low, self.high);
        let (x, z) = (2 * p.x - low.x - high.x, 2 * p.z - low.z - high.z);
        x.abs().min(z.abs())
    }

    /// The room's own ladder taken on up.
    fn own_ladder_up(&self, plan: &RoomPlan) -> Option<Candidate> {
        let own = (plan.access.as_ref()).filter(|a| a.kind == Access::Ladder)?;
        let top = *own.blocks.last().expect("one level at least");
        let wall = (plan.steps.iter())
            .find_map(|&(p, kind, _)| kind.ladder_wall().filter(|_| p == top))
            .or_else(|| self.sim.world.ladder_wall(top))?;
        let way = self.ladder_up(top.up())?;
        Some(Candidate {
            key: (4, 2 * way.blocks.len() as i32 - 1, 0),
            way,
            kind: OrderKind::Ladder(wall),
        })
    }

    /// A ladder straight up from `foot`, to ground dwarves walk.
    fn ladder_up(&self, foot: Pos) -> Option<WayIn> {
        let blocks: Vec<Pos> = (0..CLIMB)
            .map(|k| foot.offset(0, k, 0))
            .take_while(|&p| self.free(p))
            .collect();
        let top = blocks.last()?.up();
        (walked(self.reaches, top) && !self.sim.in_stockpile(top)).then_some(WayIn {
            kind: WayKind::Ladder,
            blocks,
            rise: None,
        })
    }

    /// A level gallery from `p` towards `out`, to ground dwarves walk.
    fn gallery(&self, p: Pos, out: Dir) -> Option<WayIn> {
        let (dx, dz) = out.delta();
        let step = |k: i32| p.offset(dx * k, 0, dz * k);
        let blocks: Vec<Pos> = (0..GALLERY)
            .map(step)
            .take_while(|&q| self.free(q))
            .collect();
        let end = step(blocks.len() as i32);
        (!blocks.is_empty() && walked(self.reaches, end)).then_some(WayIn {
            kind: WayKind::Gallery,
            blocks,
            rise: None,
        })
    }

    /// Flights from `p` that rise towards `out`, to the first cell walked they come to.
    fn stairs_out(&self, p: Pos, out: Dir) -> Option<WayIn> {
        let (dx, dz) = out.delta();
        let step = |k: i32| p.offset(dx * k, k, dz * k);
        let flights: Vec<Pos> = (0..CLIMB)
            .map(step)
            .take_while(|&q| {
                self.free(q)
                    && !self.going(q.up())
                    && check_blocks(&self.sim.world, q, OrderKind::Step(out)).is_ok()
            })
            .collect();
        let n = (1..=flights.len()).find(|&n| walked(self.reaches, step(n as i32)))?;
        Some(WayIn {
            kind: WayKind::Stairs,
            blocks: flights[..n].to_vec(),
            rise: Some(out),
        })
    }

    /// The room's door, and the way its stairs rise, when `way` is the one that goes on from it with no landing.
    pub(super) fn no_landing(&self, way: &WayIn) -> Option<(Pos, Dir)> {
        self.through.filter(|&(door, rise)| {
            way.kind == WayKind::Stairs && way.blocks[0] == rise.step(door, 1)
        })
    }

    /// The orders that dig it, from where dwarves walk, when it leads there and cuts nobody off.
    pub(super) fn fits(&mut self, found: &Candidate) -> Option<Vec<(Pos, OrderKind)>> {
        let door = self.no_landing(&found.way).map(|(door, _)| door);
        let digs: Vec<(Pos, OrderKind)> = (found.way.blocks.iter().rev().copied())
            .chain(door)
            .map(|p| (p, found.kind))
            .collect();
        let sim = self.sim;
        let world = &sim.world;
        let leads = |search: &mut Self| {
            let mut undo = Vec::new();
            let after = search.after();
            if let Some(door) = door {
                undo.push((door, Was::Block(after.block(door))));
                after.set_block(door, world.block(door));
            }
            do_orders(after, &digs, &mut undo);
            let entered = search.try_entering();
            undo_orders(search.after(), &mut undo);
            entered.map(|e| e.1)
        };
        // What is not known yet is asked of the world without this way.
        let leads = leads(self).unwrap_or_else(|| {
            self.settle_outdoors();
            leads(self).expect("settled")
        });
        (leads && leaves_joined(self.trials.now(sim), &digs, self.reaches)).then_some(digs)
    }

    /// Puts first, of `ways` from the best, those nearest to where the way in is asked. It stays what it is when not asked anywhere, if
    /// that wall takes it at all: dragged along, it does not turn from stairs to a ladder and back.
    /// Stairs that go on from the room's own go with them, wherever they are.
    pub(super) fn nearest_first(&mut self, ways: &mut [Candidate]) {
        let go_on = (ways.iter())
            .take_while(|w| w.key.0 < 3)
            .any(|w| self.door.is_some() && self.fits(w).is_some());
        let Some(at) = self.wish.entry.filter(|_| !go_on) else {
            return;
        };
        let Some(own) = (ways.iter())
            .find(|w| self.fits(w).is_some())
            .map(|w| w.way.kind)
        else {
            return;
        };
        let (low, high) = (self.low, self.high);
        let side = |p: Pos| {
            (
                p.x.clamp(low.x, high.x) - p.x,
                p.z.clamp(low.z, high.z) - p.z,
            )
        };
        ways.sort_by_key(|Candidate { key, way, .. }| {
            let foot = Pos::new(way.blocks[0].x, low.y, way.blocks[0].z);
            let kind = match way.kind {
                k if k == own => 0,
                WayKind::Stairs => 1,
                WayKind::Ladder => 2,
                WayKind::Gallery => 3,
            };
            // Stairs asked for stay stairs, on the wall that takes them: in another they would be a ladder, or cut in two.
            let turned = self.wish.access == Some(Access::Stairs) && kind != 0;
            (
                turned,
                side(foot) != side(at),
                kind,
                manhattan(at, foot),
                *key,
            )
        });
    }
}
