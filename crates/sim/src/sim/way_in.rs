//! The way in of a room nobody could get to: dug with it, from where dwarves walk. And what becomes of the rooms ordered.

use std::collections::BTreeSet;

use super::rooms::{RoomOrder, in_box, wall_cells};
use super::spiral::is_well;
use super::tasks::{manhattan, out_of_reach};
use super::trap::{do_orders, undo_orders};
use super::{
    Access, DigError, LADDER_WALLS, OrderId, OrderKind, RoomError, RoomPlan, RoomWish, Sim,
    check_blocks, order_blocks,
};
use crate::path::{Reach, moves};
use crate::world::{Dir, Pos, World};

/// A room ordered and what is left to do of it (`Sim::rooms_left`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomLeft {
    pub low: Pos,
    pub high: Pos,
    pub left: Vec<Pos>,
    /// How many orders it was given.
    pub total: u32,
}

/// The longest gallery, and the most levels of a ladder or of stairs, a way in has.
const GALLERY: i32 = 24;
const CLIMB: i32 = 40;

/// What a way in is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WayKind {
    /// Level, from its floor.
    Gallery,
    Ladder,
    Stairs,
}

/// A way in dug with a room: its blocks, from the room to where dwarves walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WayIn {
    pub kind: WayKind,
    pub blocks: Vec<Pos>,
    /// The way its stairs rise.
    pub rise: Option<Dir>,
}

/// How a room ordered is getting on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomState {
    /// So many dwarves are at it.
    Dug(u32),
    /// Dwarves can get to it, and will once they are free.
    Waits,
    /// It takes a stone, and the colony has none.
    NoStone,
    /// The way to it is ordered, apart from it.
    WayOrdered,
    /// Nobody can get to it.
    NoWayIn,
    /// Dwarves get to it, and can do none of what is left.
    Stuck(DigError),
}

/// A room ordered and not finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomWork {
    /// `RoomTurn::room` of its orders.
    pub id: OrderId,
    pub low: Pos,
    pub high: Pos,
    pub wish: RoomWish,
    /// Its orders not done, of so many given.
    pub left: u32,
    pub total: u32,
    /// Its orders done, those before it was changed or planned again too.
    pub done: u32,
    /// One of them is done, or a block of it is struck already.
    pub begun: bool,
    pub state: RoomState,
}

/// The cells one gets to from `starts` in `world`, and whether ground dwarves walk on is among them (it stops there).
pub(super) fn inside(world: &World, starts: Vec<Pos>, reaches: &[Reach]) -> (BTreeSet<Pos>, bool) {
    inside_until(world, starts, |p| reaches.iter().any(|r| r.contains(p)))
}

/// The cells one gets to from `starts` in `world`, up to one that `stops`, and whether there is one.
fn inside_until(
    world: &World,
    starts: Vec<Pos>,
    stops: impl Fn(Pos) -> bool,
) -> (BTreeSet<Pos>, bool) {
    let mut seen: BTreeSet<Pos> = starts.iter().copied().collect();
    let mut stack = starts;
    while let Some(p) = stack.pop() {
        if stops(p) {
            return (seen, true);
        }
        for (q, _) in moves(world, p) {
            if seen.insert(q) {
                stack.push(q);
            }
        }
    }
    (seen, false)
}

pub(super) fn floor_cells(world: &World, low: Pos, high: Pos) -> Vec<Pos> {
    (low.z..=high.z)
        .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)))
        .filter(|&p| world.is_standable(p))
        .collect()
}

/// The cells of the room's floor shut off from the largest part of it, and from where dwarves walk.
fn sealed(after: &World, low: Pos, high: Pos, reaches: &[Reach]) -> Vec<Pos> {
    let mut left: BTreeSet<Pos> = floor_cells(after, low, high).into_iter().collect();
    let mut parts: Vec<Vec<Pos>> = Vec::new();
    while let Some(p) = left.pop_first() {
        let mut part = vec![p];
        let mut next = 0;
        while next < part.len() {
            let at = part[next];
            next += 1;
            part.extend((Dir::ALL.iter().map(|d| d.step(at, 0))).filter(|q| left.remove(q)));
        }
        parts.push(part);
    }
    parts.sort_by_key(|part| std::cmp::Reverse(part.len()));
    let mut parts = parts.into_iter();
    let Some(main) = parts.next() else {
        return Vec::new();
    };
    parts
        .filter(|part| {
            let (seen, reached) = inside(after, vec![part[0]], reaches);
            !reached && !seen.contains(&main[0])
        })
        .flatten()
        .collect()
}

impl Sim {
    /// Gives `plan`, of a room from `low` to `high`, a way in when nobody could get to it with every order done. The shortest there is: a
    /// gallery, its own ladder or a new one taken on up, or stairs when the room asked for them. `plan.shut` when there is none.
    pub(super) fn with_way_in(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        reaches: &[Reach],
        mut plan: RoomPlan,
    ) -> RoomPlan {
        let world = &self.world;
        let orders: Vec<(Pos, OrderKind)> = (self.tasks.iter().map(|t| (t.target, t.kind)))
            .chain(plan.steps.iter().map(|&(p, kind, _)| (p, kind)))
            .collect();
        let mut after = world.clone();
        do_orders(&mut after, &orders, &mut Vec::new());
        // Rock that would only be a pocket nobody gets into, shut in by its stairs, stays.
        for p in sealed(&after, low, high, reaches) {
            plan.steps
                .retain(|&(q, kind, _)| q != p || kind != OrderKind::Dig || !world.is_full(p));
        }
        // Ground walked now is no way in when the room cuts it off from the open air: stairs of one given up, that it digs the foot of.
        let sky = |w: &World, p: Pos| w.surface_level(p.x, p.z) == Some(p.y);
        let outdoors = (reaches.iter()).any(|r| r.cells().any(|p| sky(world, p)))
            && !super::spiral::leaves_joined(&mut world.clone(), &orders, reaches);
        let entered = |after: &World| {
            inside_until(after, floor_cells(after, low, high), |p| {
                reaches.iter().any(|r| r.contains(p)) && (!outdoors || sky(after, p))
            })
        };
        let (room, reached) = entered(&after);
        if reached {
            return plan;
        }
        let going: BTreeSet<Pos> = (orders.iter())
            .flat_map(|&(p, kind)| order_blocks(world, p, kind))
            .collect();
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let free = |p: Pos| {
            world.is_full(p)
                && after.is_full(p)
                && !going.contains(&p)
                && check_blocks(world, p, OrderKind::Dig).is_ok()
        };
        // From one of its walls, on its floor, or past the door of its stairs.
        let mut starts: Vec<(Pos, Dir)> = Vec::new();
        for wall in LADDER_WALLS {
            let cells = wall_cells(low, high, wall).into_iter();
            starts.extend(
                cells
                    .filter(|&p| room.contains(&wall.opposite().step(p, 0)))
                    .map(|p| (p, wall)),
            );
        }
        let door = (plan.access.as_ref())
            .filter(|a| a.kind == Access::Stairs)
            .and_then(|a| Some((*a.blocks.last()?, *a.rises.last()?)));
        if let Some((door, rise)) = door {
            let on = Dir::ALL.into_iter().filter(|&d| d != rise.opposite());
            starts.extend(on.map(|d| (d.step(door, 0), d)));
        }
        // Past that door, straight on first: its stairs go on.
        let turns = |p: Pos, out: Dir| match door {
            Some((door, rise)) if rise.step(door, 0) == p && out == rise => 1,
            Some((door, _)) if out.step(door, 0) == p => 2,
            _ => 3,
        };
        // Better still, no landing at all: the door, still to be dug, is a flight as the others.
        let through = door.filter(|&(p, rise)| {
            wish.access == Some(Access::Stairs)
                && (plan.steps.iter()).any(|&(q, kind, _)| q == p && kind == OrderKind::Dig)
                && !going.contains(&p.up())
                && check_blocks(world, p, OrderKind::Step(rise)).is_ok()
        });
        let mut ways: Vec<((u8, i32, i32), WayIn, OrderKind)> = Vec::new();
        let off = |p: Pos| {
            let (x, z) = (2 * p.x - low.x - high.x, 2 * p.z - low.z - high.z);
            x.abs().min(z.abs())
        };
        let climbs = |foot: Pos| {
            let blocks: Vec<Pos> = (0..CLIMB)
                .map(|k| foot.offset(0, k, 0))
                .take_while(|&p| free(p))
                .collect();
            let top = blocks.last()?.up();
            (walked(top) && !self.in_stockpile(top)).then_some(blocks)
        };
        // Its own ladder taken on up.
        if let Some(own) = (plan.access.as_ref()).filter(|a| a.kind == Access::Ladder) {
            let top = *own.blocks.last().expect("one level at least");
            let wall = (plan.steps.iter())
                .find_map(|&(p, kind, _)| kind.ladder_wall().filter(|_| p == top))
                .or_else(|| world.ladder_wall(top));
            if let (Some(wall), Some(blocks)) = (wall, climbs(top.up())) {
                let cost = 2 * blocks.len() as i32 - 1;
                let kind = WayKind::Ladder;
                let way = WayIn {
                    kind,
                    blocks,
                    rise: None,
                };
                ways.push(((4, cost, 0), way, OrderKind::Ladder(wall)));
            }
        }
        let flights_out = |p: Pos, out: Dir| {
            let (dx, dz) = out.delta();
            let step = |k: i32| p.offset(dx * k, k, dz * k);
            let flights: Vec<Pos> = (0..CLIMB)
                .map(step)
                .take_while(|&q| {
                    free(q)
                        && !going.contains(&q.up())
                        && check_blocks(world, q, OrderKind::Step(out)).is_ok()
                })
                .collect();
            // They come out at the first cell walked they rise to.
            let n = (1..=flights.len()).find(|&n| walked(step(n as i32)))?;
            Some(WayIn {
                kind: WayKind::Stairs,
                blocks: flights[..n].to_vec(),
                rise: Some(out),
            })
        };
        if let Some((door, rise)) = through
            && let Some(way) = flights_out(rise.step(door, 1), rise)
        {
            let key = (0, way.blocks.len() as i32, 0);
            ways.push((key, way, OrderKind::Step(rise)));
        }
        // Whether `way` is the one with no landing.
        let whole = |way: &WayIn| {
            through.filter(|&(door, rise)| {
                way.kind == WayKind::Stairs && way.blocks[0] == rise.step(door, 1)
            })
        };
        for (p, out) in starts {
            let (dx, dz) = out.delta();
            let gallery: Vec<Pos> = (0..GALLERY)
                .map(|k| p.offset(dx * k, 0, dz * k))
                .take_while(|&q| free(q))
                .collect();
            let end = p.offset(dx * gallery.len() as i32, 0, dz * gallery.len() as i32);
            if !gallery.is_empty() && walked(end) {
                let cost = gallery.len() as i32;
                let way = WayIn {
                    kind: WayKind::Gallery,
                    blocks: gallery,
                    rise: None,
                };
                ways.push(((4, cost, off(p)), way, OrderKind::Dig));
            }
            if wish.access == Some(Access::Stairs)
                && let Some(way) = flights_out(p, out)
            {
                let key = (turns(p, out), way.blocks.len() as i32, off(p));
                ways.push((key, way, OrderKind::Step(out)));
            }
            if let Some(blocks) = climbs(p) {
                let cost = 2 * blocks.len() as i32;
                let way = WayIn {
                    kind: WayKind::Ladder,
                    blocks,
                    rise: None,
                };
                ways.push(((4, cost, off(p)), way, OrderKind::Ladder(out)));
            }
        }
        ways.sort_by_key(|w| w.0);
        // Dug from where dwarves walk; it must lead there, and cut nobody off.
        let digs = |way: &WayIn, kind: OrderKind| -> Vec<(Pos, OrderKind)> {
            (way.blocks.iter().rev().copied())
                .chain(whole(way).map(|(door, _)| door))
                .map(|p| (p, kind))
                .collect()
        };
        let mut now = world.clone();
        let mut fits = |way: &WayIn, kind: OrderKind| {
            let digs = digs(way, kind);
            let mut undo = Vec::new();
            if let Some((door, _)) = whole(way) {
                undo.push((door, after.block(door)));
                after.set_block(door, world.block(door));
            }
            do_orders(&mut after, &digs, &mut undo);
            let leads = entered(&after).1;
            undo_orders(&mut after, &mut undo);
            (leads && super::spiral::leaves_joined(&mut now, &digs, reaches)).then_some(digs)
        };
        // The nearest to where it is asked. It stays what it is when not asked anywhere, if that wall takes it at all:
        // dragged along, it does not turn from stairs to a ladder and back.
        // Stairs that go on from the room's own go with them, wherever they are.
        let go_on = (ways.iter())
            .take_while(|(key, ..)| key.0 < 3)
            .any(|(_, way, kind)| door.is_some() && fits(way, *kind).is_some());
        if let Some(at) = wish.entry.filter(|_| !go_on)
            && let Some(own) = (ways.iter())
                .find(|(_, way, kind)| fits(way, *kind).is_some())
                .map(|w| w.1.kind)
        {
            let side = |p: Pos| {
                (
                    p.x.clamp(low.x, high.x) - p.x,
                    p.z.clamp(low.z, high.z) - p.z,
                )
            };
            ways.sort_by_key(|(key, way, _)| {
                let foot = Pos::new(way.blocks[0].x, low.y, way.blocks[0].z);
                let kind = match way.kind {
                    k if k == own => 0,
                    WayKind::Stairs => 1,
                    WayKind::Ladder => 2,
                    WayKind::Gallery => 3,
                };
                // Stairs asked for stay stairs, on the wall that takes them: in another they would be a ladder, or cut in two.
                let turned = wish.access == Some(Access::Stairs) && kind != 0;
                (
                    turned,
                    side(foot) != side(at),
                    kind,
                    manhattan(at, foot),
                    *key,
                )
            });
        }
        let found =
            (ways.into_iter()).find_map(|(_, way, kind)| fits(&way, kind).map(|digs| (way, digs)));
        match found {
            Some((way, digs)) => {
                if let Some((door, rise)) = whole(&way) {
                    plan.steps.retain(|s| s.0 != door);
                    plan.access.as_mut().expect("its stairs").rises.push(rise);
                }
                let digs = digs.into_iter().map(|(p, kind)| (p, kind, 0));
                plan.steps = digs.chain(plan.steps).collect();
                plan.way_in = Some(way);
            }
            None => plan.shut = true,
        }
        plan
    }

    /// From where to where the rooms ordered and not finished go, spirals' wells left out.
    pub fn rooms_at_work(&self) -> Vec<(Pos, Pos)> {
        (self.rooms.iter())
            .filter(|r| !is_well(r.low, r.high))
            .filter(|r| (self.tasks.iter()).any(|t| t.room.is_some_and(|of| of.room == r.room)))
            .map(|r| (r.low, r.high))
            .collect()
    }

    /// The rooms ordered and not finished, wells too, and the blocks of each still to do, its way in included.
    pub fn rooms_left(&self) -> Vec<RoomLeft> {
        (self.rooms.iter())
            .map(|r| {
                let left: Vec<Pos> = (self.tasks.iter())
                    .filter(|t| t.room.is_some_and(|of| of.room == r.room))
                    .map(|t| t.target)
                    .collect();
                RoomLeft {
                    low: r.low,
                    high: r.high,
                    total: r.total.max(left.len() as u32),
                    left,
                }
            })
            .filter(|r| !r.left.is_empty())
            .collect()
    }

    /// The rooms ordered and not finished, and how each gets on. `reaches`: `self.reaches()` of this state.
    pub fn rooms_ordered(&self, reaches: &[Reach]) -> Vec<RoomWork> {
        let stones = self.any_stone();
        (self.rooms.iter())
            .filter_map(|r| {
                let of_it =
                    || (self.tasks.iter()).filter(|t| t.room.map(|t| t.room) == Some(r.room));
                let left = of_it().count() as u32;
                if left == 0 {
                    return None;
                }
                let at_it = (self.dwarves.iter())
                    .filter_map(|d| d.job.as_ref().and_then(super::Job::dig))
                    .filter(|j| of_it().any(|t| t.id == j.order))
                    .count() as u32;
                let near = |t: &&super::Task| !out_of_reach(&self.world, t.target, t.kind, reaches);
                let state = if at_it > 0 {
                    RoomState::Dug(at_it)
                } else if of_it().any(|t| near(&t) && (stones || !t.kind.builds())) {
                    self.held_up(r.room, reaches).unwrap_or(RoomState::Waits)
                } else if of_it().any(|t| near(&t)) {
                    RoomState::NoStone
                } else if self.will_be_reached(r, reaches) {
                    RoomState::WayOrdered
                } else {
                    RoomState::NoWayIn
                };
                Some(RoomWork {
                    id: r.room,
                    low: r.low,
                    high: r.high,
                    wish: r.wish,
                    left,
                    total: r.total.max(left),
                    done: self.room_done(r),
                    begun: self.room_done(r) > 0 || of_it().any(|t| self.is_struck(t)),
                    state,
                })
            })
            .collect()
    }

    /// How many orders of `room` are done.
    pub(super) fn room_done(&self, room: &RoomOrder) -> u32 {
        let left = (self.tasks.iter())
            .filter(|t| t.room.is_some_and(|r| r.room == room.room))
            .count() as u32;
        room.done + room.total.saturating_sub(left)
    }

    /// Whether a hit has landed on what `task` digs.
    fn is_struck(&self, task: &super::Task) -> bool {
        task.progress.is_some()
            || (self.dwarves.iter())
                .filter_map(|d| d.job.as_ref().and_then(super::Job::dig))
                .any(|j| {
                    j.order == task.id
                        && matches!(j.stage, super::DigStage::Digging { hits, .. } if hits > 0)
                })
    }

    /// The rooms begun that `cancel` would leave unfinished with `orders`. `reaches`: `self.reaches()` of this state.
    pub fn begun_with(&self, orders: &[OrderId], reaches: &[Reach]) -> Vec<RoomWork> {
        let gone = self.cancelled_with(orders);
        let hit = |id: OrderId| {
            (self.tasks.iter())
                .any(|t| t.room.is_some_and(|r| r.room == id) && gone.contains(&t.id))
        };
        let mut rooms = self.rooms_ordered(reaches);
        rooms.retain(|r| r.begun && hit(r.id));
        rooms
    }

    /// What keeps every order left of `room` from being done now, when that is so.
    fn held_up(&self, room: OrderId, reaches: &[Reach]) -> Option<RoomState> {
        // Its dwarves busy or at rest: it is only waiting.
        if !self.dwarves.iter().any(|d| d.job.is_none()) {
            return None;
        }
        let without = self.without_room(room);
        let (stones, after_a_step) = (self.any_stone(), self.waits_for_a_step());
        let (mut why, mut stone) = (None, false);
        for t in (self.tasks.iter()).filter(|t| t.room.is_some_and(|r| r.room == room)) {
            if out_of_reach(&self.world, t.target, t.kind, reaches) || after_a_step(t) {
                continue;
            }
            if t.kind.builds() && !stones {
                stone = true;
                continue;
            }
            match without.check_order_with(t.target, t.kind, reaches) {
                Ok(()) => return None,
                Err(e) => why = why.or(Some(e)),
            }
        }
        if stone {
            return Some(RoomState::NoStone);
        }
        // Nothing to try: what comes first is where nobody gets.
        Some(why.map_or(RoomState::NoWayIn, RoomState::Stuck))
    }

    /// Gives what is left of the room `self.rooms[at]`, which can no longer be planned whole, a new way in when it lost its own.
    pub(super) fn reopen(&mut self, at: usize) {
        let room = self.rooms[at];
        let none = RoomPlan {
            steps: Vec::new(),
            access: None,
            way_in: None,
            more: Vec::new(),
            shut: false,
        };
        let plan = self.with_way_in(room.low, room.high, room.wish, &self.reaches(), none);
        for &(target, kind, turn) in &plan.steps {
            self.push_task(target, kind);
            let task = self.tasks.last_mut().expect("just pushed");
            task.room = Some(super::RoomTurn {
                room: room.room,
                turn,
            });
        }
        self.rooms[at].total += plan.steps.len() as u32;
        self.rooms[at].again += 1;
    }

    /// Whether orders other than its own open the way to it.
    fn will_be_reached(&self, room: &RoomOrder, reaches: &[Reach]) -> bool {
        let own = |t: &super::Task| t.room.is_some_and(|r| r.room == room.room);
        if self.tasks.iter().all(own) {
            return false;
        }
        let orders: Vec<_> = self.tasks.iter().map(|t| (t.target, t.kind)).collect();
        let mut after = self.world.clone();
        do_orders(&mut after, &orders, &mut Vec::new());
        let floor = floor_cells(&after, room.low, room.high);
        inside(&after, floor, reaches).1
    }

    /// The room ordered, and not finished, that has `cell` in it or on its way.
    pub fn ordered_room_at(&self, cell: Pos) -> Option<OrderId> {
        let on_its_way = || {
            (self.tasks.iter())
                .find(|t| t.target == cell && t.room.is_some())
                .and_then(|t| Some(t.room?.room))
        };
        (self.rooms.iter())
            .find(|r| {
                in_box(r.low, r.high, cell)
                    && self
                        .tasks
                        .iter()
                        .any(|t| t.room.map(|t| t.room) == Some(r.room))
            })
            .map(|r| r.room)
            .or_else(on_its_way)
    }

    /// This state with what is left of the room `room` taken off the orders.
    pub fn without_room(&self, room: OrderId) -> Sim {
        let mut without = self.clone();
        let left: Vec<OrderId> = (self.tasks.iter())
            .filter(|t| t.room.is_some_and(|r| r.room == room))
            .map(|t| t.id)
            .collect();
        without.drop_tasks(&left);
        without
    }

    /// The orders left of `room` as a plan, when it is asked for again just as it was: that can be refused, begun as it is, by what is
    /// dug of it already.
    fn unchanged(&self, room: OrderId, low: Pos, high: Pos, wish: RoomWish) -> Option<RoomPlan> {
        (self.rooms.iter())
            .find(|r| r.room == room)
            .filter(|r| (r.low, r.high, r.wish) == (low, high, wish))?;
        let steps = (self.tasks.iter())
            .filter_map(|t| Some((t.target, t.kind, t.room.filter(|r| r.room == room)?.turn)))
            .collect();
        Some(RoomPlan {
            steps,
            access: self.room_access(low, high),
            way_in: None,
            more: Vec::new(),
            shut: false,
        })
    }

    /// As `check_room_with`, the room taking the place of `room`, ordered and not finished.
    pub fn check_room_change(
        &self,
        room: OrderId,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        reaches: &[Reach],
    ) -> Result<RoomPlan, RoomError> {
        (self.without_room(room))
            .check_room_with(low, high, wish, reaches)
            .or_else(|e| self.unchanged(room, low, high, wish).ok_or(e))
    }

    /// As `order_room`, in the place of `room`; it is left as it was when the new one cannot be.
    pub fn change_room(
        &mut self,
        room: OrderId,
        low: Pos,
        high: Pos,
        wish: RoomWish,
    ) -> Result<RoomPlan, RoomError> {
        let mut after = self.without_room(room);
        match after.order_room(low, high, wish) {
            Ok(plan) => {
                let old = self.rooms.iter().find(|r| r.room == room);
                let done = old.map_or(0, |r| self.room_done(r));
                if let Some(changed) = after.rooms.last_mut() {
                    changed.done = done;
                }
                *self = after;
                Ok(plan)
            }
            Err(e) => self.unchanged(room, low, high, wish).ok_or(e),
        }
    }
}
