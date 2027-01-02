//! The way in of a room nobody could get to: dug with it, from where dwarves walk. And what becomes of the rooms ordered.

use std::collections::BTreeSet;

use super::rooms::{RoomOrder, in_box};
use super::spiral::is_well;
use super::tasks::out_of_reach;
use super::trap::do_orders;
use super::trials::Trials;
use super::way_search::Search;
use super::{DigError, OrderId, OrderKind, RoomError, RoomPlan, RoomWish, Sim, walked};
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
    inside_until(world, starts, |p| walked(reaches, p))
}

/// The cells one gets to from `starts` in `world`, up to one that `stops`, and whether there is one.
pub(super) fn inside_until(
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
        trials: &mut Trials,
        (low, high): (Pos, Pos),
        wish: RoomWish,
        reaches: &[Reach],
        plan: RoomPlan,
    ) -> RoomPlan {
        let own: Vec<(Pos, OrderKind)> =
            (plan.steps.iter()).map(|&(p, kind, _)| (p, kind)).collect();
        let mut search = Search::new(self, trials, (low, high), wish, reaches, own);
        let plan = self.find_way_in(&mut search, plan, reaches);
        search.end();
        plan
    }

    /// `with_way_in`, by `search`.
    fn find_way_in(&self, search: &mut Search, mut plan: RoomPlan, reaches: &[Reach]) -> RoomPlan {
        let world = &self.world;
        let (low, high) = search.room();
        // Rock that would only be a pocket nobody gets into, shut in by its stairs, stays.
        for p in sealed(search.after(), low, high, reaches) {
            plan.steps
                .retain(|&(q, kind, _)| q != p || kind != OrderKind::Dig || !world.is_full(p));
        }
        let (room, reached) = search.entered();
        if reached {
            return plan;
        }
        search.start_from(&plan);
        let mut ways = search.ways(&plan, &room);
        ways.sort_by_key(|w| w.key);
        search.nearest_first(&mut ways);
        let found = (ways.into_iter()).find_map(|w| search.fits(&w).map(|digs| (w, digs)));
        match found {
            Some((found, digs)) => {
                if let Some((door, rise)) = search.no_landing(&found.way) {
                    plan.steps.retain(|s| s.0 != door);
                    plan.access.as_mut().expect("its stairs").rises.push(rise);
                }
                let digs = digs.into_iter().map(|(p, kind)| (p, kind, 0));
                plan.steps = digs.chain(plan.steps).collect();
                plan.way_in = Some(found.way);
            }
            None => plan.shut = true,
        }
        plan
    }

    /// From where to where the rooms ordered and not finished go, spirals' wells left out.
    pub fn rooms_at_work(&self) -> Vec<(Pos, Pos)> {
        (self.rooms.iter())
            .filter(|r| !is_well(r.low, r.high))
            .filter(|r| (self.tasks.iter()).any(|t| t.in_room(r.room)))
            .map(|r| (r.low, r.high))
            .collect()
    }

    /// The rooms ordered and not finished, wells too, and the blocks of each still to do, its way in included.
    pub fn rooms_left(&self) -> Vec<RoomLeft> {
        (self.rooms.iter())
            .map(|r| {
                let left: Vec<Pos> = (self.tasks.iter())
                    .filter(|t| t.in_room(r.room))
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
        (self.rooms.iter())
            .filter_map(|r| self.room_work(r, reaches))
            .collect()
    }

    /// The one of `rooms_ordered` that is `id`, without a look at how the others get on.
    pub fn room_ordered(&self, id: OrderId, reaches: &[Reach]) -> Option<RoomWork> {
        let room = self.rooms.iter().find(|r| r.room == id)?;
        self.room_work(room, reaches)
    }

    /// How `r` gets on, `None` once nothing is left of it to do.
    fn room_work(&self, r: &RoomOrder, reaches: &[Reach]) -> Option<RoomWork> {
        let of_it = || (self.tasks.iter()).filter(|t| t.in_room(r.room));
        let left = of_it().count() as u32;
        if left == 0 {
            return None;
        }
        let stones = self.any_stone();
        let done = self.room_done(r);
        let at_it = (self.dwarves.iter())
            .filter_map(|d| d.dig_job())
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
            done,
            begun: done > 0 || of_it().any(|t| self.is_struck(t)),
            state,
        })
    }

    /// How many orders of `room` are done.
    pub(super) fn room_done(&self, room: &RoomOrder) -> u32 {
        let left = (self.tasks.iter()).filter(|t| t.in_room(room.room)).count() as u32;
        room.done + room.total.saturating_sub(left)
    }

    /// Whether a hit has landed on what `task` digs.
    fn is_struck(&self, task: &super::Task) -> bool {
        task.progress.is_some()
            || (self.dwarves.iter()).filter_map(|d| d.dig_job()).any(|j| {
                j.order == task.id
                    && matches!(j.stage, super::DigStage::Digging { hits, .. } if hits > 0)
            })
    }

    /// The rooms begun that `cancel` would leave unfinished with `orders`. `reaches`: `self.reaches()` of this state.
    pub fn begun_with(&self, orders: &[OrderId], reaches: &[Reach]) -> Vec<RoomWork> {
        let gone: BTreeSet<OrderId> = self.cancelled_with(orders).into_iter().collect();
        let hit = |id: OrderId| (self.tasks.iter()).any(|t| t.in_room(id) && gone.contains(&t.id));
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
        let designated: BTreeSet<Pos> = without.designated_blocks().collect();
        let mut scratch = None;
        let (stones, after_a_step) = (self.any_stone(), self.waits_for_a_step());
        let (mut why, mut stone) = (None, false);
        for t in (self.tasks.iter()).filter(|t| t.in_room(room)) {
            if out_of_reach(&self.world, t.target, t.kind, reaches) || after_a_step(t) {
                continue;
            }
            if t.kind.builds() && !stones {
                stone = true;
                continue;
            }
            match without.check_order_among(&mut scratch, &designated, t.target, t.kind, reaches) {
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
        let none = RoomPlan::default();
        let plan = self.with_way_in(
            &mut Trials::new(self),
            (room.low, room.high),
            room.wish,
            &self.reaches(),
            none,
        );
        for &(target, kind, turn) in &plan.steps {
            let room = room.room;
            self.push_room_task(target, kind, super::RoomTurn { room, turn });
        }
        self.rooms[at].total += plan.steps.len() as u32;
        self.rooms[at].again += 1;
    }

    /// Whether orders other than its own open the way to it.
    fn will_be_reached(&self, room: &RoomOrder, reaches: &[Reach]) -> bool {
        let own = |t: &super::Task| t.in_room(room.room);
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
            .find(|r| in_box(r.low, r.high, cell) && self.tasks.iter().any(|t| t.in_room(r.room)))
            .map(|r| r.room)
            .or_else(on_its_way)
    }

    /// This state with what is left of the room `room` taken off the orders.
    pub fn without_room(&self, room: OrderId) -> Sim {
        let mut without = self.clone();
        let left: Vec<OrderId> = (self.tasks.iter())
            .filter(|t| t.in_room(room))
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
            ..RoomPlan::default()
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
