//! One stopped dwarf per cell. A dwarf holds the cell he stands in while he is stopped (not in
//! the middle of a move) and the cell his walk under way ends in (`Dwarf::stop`). Nobody chooses
//! to stop on a cell another dwarf holds: free-time walks, work spots, meals, beds, stepping off a
//! block to be dug and stepping off a held cell all skip them. Walking through one is allowed, so a one-cell
//! corridor never blocks.
//!
//! A dwarf with no job can still find himself stopped on a cell another dwarf stops in: his walk
//! was cut short there, or his task was released there. Or a worker took the cell he stands in
//! as the only spot left to work from (`Sim::plan`). He steps off it at once (`Sim::make_room`):
//! the dwarf who arrives makes room for the one who was there, a free dwarf for a worker, and a
//! worker never steps off his spot.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use super::free_time::{Doing, Taken};
use super::{DigJob, DigStage, Dwarf, Errand, Idle, Job, Sim};
use crate::path::{MoveKind, moves};
use crate::world::Pos;

/// How far, in moves, a dwarf stepping aside looks for a free cell when no neighbour is free.
/// His walk is kept as a wander (`go_to_room`), so it bounds a saved one too
/// (`free_time::LONGEST_WALK`).
pub(super) const ROOM_MOVES: u32 = 12;

/// The cells each dwarf holds, indexed by cell: a lookup costs a search in a sorted set, not a
/// scan of every dwarf. Derived from the dwarves: built on the first tick of a new or loaded
/// game, then kept up to date as each dwarf takes a task or moves on (`Sim::tick`). Not saved.
#[derive(Clone, Debug, Default)]
pub(super) struct Stops {
    /// Per dwarf, the cells he held when last synced.
    held: Vec<[Option<Pos>; 2]>,
    /// (cell, dwarf index) for every cell held.
    by_cell: BTreeSet<(Pos, usize)>,
}

/// Derived state: two sims that differ only in it are equal.
impl PartialEq for Stops {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Stops {
    pub(super) fn new(dwarves: &[Dwarf]) -> Self {
        let mut stops = Self {
            held: vec![[None; 2]; dwarves.len()],
            by_cell: BTreeSet::new(),
        };
        for (i, d) in dwarves.iter().enumerate() {
            stops.sync(i, d);
        }
        stops
    }

    /// True when it is built for `count` dwarves.
    pub(super) fn built_for(&self, count: usize) -> bool {
        self.held.len() == count
    }

    /// Records the cells dwarf `i`, `d`, holds now. Nothing to do while the index is not built (an
    /// order cancelled or a stockpile cell taken out before a loaded game's first tick).
    pub(super) fn sync(&mut self, i: usize, d: &Dwarf) {
        if self.held.is_empty() {
            return;
        }
        let now = d.held();
        if now == self.held[i] {
            return;
        }
        for p in self.held[i].into_iter().flatten() {
            self.by_cell.remove(&(p, i));
        }
        self.held[i] = now;
        for p in now.into_iter().flatten() {
            self.by_cell.insert((p, i));
        }
    }

    /// The dwarves holding `p`.
    pub(super) fn holders(&self, p: Pos) -> impl Iterator<Item = usize> + '_ {
        self.by_cell
            .range((p, 0)..=(p, usize::MAX))
            .map(|&(_, j)| j)
    }

    /// True when a dwarf other than `i` holds `p`.
    pub(super) fn held_by_other(&self, p: Pos, i: usize) -> bool {
        self.holders(p).any(|j| j != i)
    }
}

impl Dwarf {
    /// The cell he stops in next: where his walk under way ends (his work spot, the item or the
    /// stockpile cell of his haul, a free-time walk's last cell, or the cell his move goes to), or
    /// his own cell when he is not walking.
    pub fn stop(&self) -> Pos {
        self.walk_end().unwrap_or(self.pos)
    }

    fn walk_end(&self) -> Option<Pos> {
        let path = match (&self.job, &self.doing) {
            (
                Some(Job::Dig(DigJob {
                    stage: DigStage::Walking { path } | DigStage::Fetching { path, .. },
                    ..
                })),
                _,
            ) => Some(path),
            (Some(Job::Haul(haul)), _) => Some(haul.path()),
            (Some(Job::Need(need)), _) => Some(need.path()),
            (None, Some(Doing::Wander { path, .. } | Doing::Join { path, .. })) => Some(path),
            _ => None,
        };
        (path.and_then(VecDeque::back).copied()).or(self.step.as_ref().map(|s| s.to))
    }

    /// The cells he holds: his own while stopped, and the end of his walk. A dwarf given a walk
    /// this tick holds both until his first move starts.
    fn held(&self) -> [Option<Pos>; 2] {
        [self.step.is_none().then_some(self.pos), self.walk_end()]
    }
}

/// Where a dwarf stepping aside goes (`Sim::room_for`).
pub(super) enum Room {
    /// One move to a neighbouring cell.
    Step(Pos, MoveKind),
    /// A free-time walk to the nearest free flat cell, through held cells if need be
    /// (`walk_to_room`).
    Walk(VecDeque<Pos>),
}

impl Sim {
    /// Dwarf `i`, with no job and stopped on a cell where another dwarf is stopped too, or that
    /// a worker holds, steps aside (`room_for`). Checked as each dwarf's tick ends, so the one
    /// who arrives steps aside, not the one who was there. He stays when there is nowhere to go.
    /// The cell he goes to is free, so he never steps off twice for one arrival.
    pub(super) fn make_room(&mut self, i: usize) {
        let d = &self.dwarves[i];
        if d.job.is_some() || d.step.is_some() {
            return;
        }
        let at = d.pos;
        let yields = self.stops.holders(at).filter(|&j| j != i).any(|j| {
            let o = &self.dwarves[j];
            o.job.is_some() || (o.step.is_none() && o.pos == at)
        });
        if !yields {
            return;
        }
        if let Some(room) = self.room_for(i) {
            self.go_to_room(i, room);
        }
    }

    /// As the tick ends: a dwarf with no job who shares his cell with one stopped there after him
    /// this tick steps aside now, not on the next (`make_room` saw him before the other came to a
    /// stop: both put an item down there, say, and the hungry one starts to eat it). With free time
    /// off (a test switch) he waits for the next tick, as in the games recorded so.
    pub(super) fn leave_shared_cells(&mut self) {
        if !self.free.on() {
            return;
        }
        for i in 0..self.dwarves.len() {
            let d = &self.dwarves[i];
            if d.job.is_some() || d.step.is_some() {
                continue;
            }
            let shared = self.stops.holders(d.pos).any(|j| {
                let o = &self.dwarves[j];
                j != i && o.step.is_none() && o.pos == d.pos
            });
            if shared {
                self.make_room(i);
                self.stops.sync(i, &self.dwarves[i]);
            }
        }
    }

    /// Starts dwarf `i` towards `room`, ending his free time: he is stepping aside.
    pub(super) fn go_to_room(&mut self, i: usize, room: Room) {
        self.end_free_time(i);
        self.dwarves[i].idle = Idle::StepAside;
        match room {
            Room::Step(to, kind) => self.start_step(i, to, kind, Errand::Free),
            Room::Walk(mut path) => {
                if self.step_along(i, &mut path, Errand::Free) {
                    self.dwarves[i].doing = Some(Doing::Wander { path, pause: 1 });
                }
            }
        }
    }

    /// Where dwarf `i` steps aside to, off his cell: the neighbouring cell that is known, held
    /// by no other dwarf and on no block a task changes, one he need not climb a whole block to
    /// first, then a `standable` one; with none and free time on,
    /// the nearest cell where a free dwarf may stop (`walk_to_room`).
    pub(super) fn room_for(&self, i: usize) -> Option<Room> {
        let at = self.dwarves[i].pos;
        let taken = self.taken_cells();
        let fits = |q: Pos| {
            self.known.contains(q)
                && self.known.contains(q.down())
                && !taken.on_task(q)
                && !self.stops.held_by_other(q, i)
        };
        let next = moves(&self.world, at)
            .filter(|&(q, _)| fits(q))
            .min_by_key(|&(q, kind)| (kind.is_climb() && !self.plain_routes, !self.standable(q)));
        match next {
            Some((to, kind)) => Some(Room::Step(to, kind)),
            None if self.free.on() => self.walk_to_room(i, &taken).map(Room::Walk),
            None => None,
        }
    }

    /// Where dwarf `i`, on a block another dwarf digs, goes when all there is round him is ordered too (a ledge left of a room's
    /// level, say): past the others, to the nearest cell off the blocks being dug now.
    pub(super) fn off_the_dig(&self, i: usize) -> Option<Room> {
        let dug: BTreeSet<Pos> = (self.taken_blocks())
            .filter_map(|(b, j)| (j != i).then_some(b))
            .collect();
        let on_dug = |q: Pos| dug.contains(&q) || dug.contains(&q.down());
        if !self.free.on() || !on_dug(self.dwarves[i].pos) {
            return None;
        }
        let mut taken = self.taken_cells();
        taken.designated = Arc::new(dug);
        self.walk_to_room(i, &taken).map(Room::Walk)
    }

    /// The walk of fewest moves, at most `ROOM_MOVES`, from dwarf `i`'s cell to the nearest cell
    /// where a free dwarf may stop (`free_spot`), through cells others hold (passing is
    /// allowed). It crosses no block a task changes (its digger would hold his last hit), unless
    /// that is the only way out: a pocket walled by such blocks, whose only other cell is a
    /// digger's.
    /// With no other room he goes onto food or the stockpile: better there than two on a cell.
    fn walk_to_room(&self, i: usize, taken: &Taken) -> Option<VecDeque<Pos>> {
        [false, true].into_iter().find_map(|on_food| {
            self.room_walk(i, taken, on_food, |q| !taken.on_task(q))
                .or_else(|| self.room_walk(i, taken, on_food, |_| true))
        })
    }

    /// `walk_to_room`, off any task's blocks, never onto food or the stockpile.
    pub(super) fn walk_off_food(&self, i: usize) -> Option<VecDeque<Pos>> {
        let taken = self.taken_cells();
        self.room_walk(i, &taken, false, |q| !taken.on_task(q))
    }

    /// `walk_to_room` through the cells `pass` accepts.
    fn room_walk(
        &self,
        i: usize,
        taken: &Taken,
        on_food: bool,
        pass: impl Fn(Pos) -> bool,
    ) -> Option<VecDeque<Pos>> {
        let at = self.dwarves[i].pos;
        let mut came = BTreeMap::from([(at, at)]);
        let mut queue = VecDeque::from([(at, 0)]);
        while let Some((p, n)) = queue.pop_front() {
            if p != at && self.room_spot(p, taken, i) && (on_food || self.standable(p)) {
                let mut path = VecDeque::from([p]);
                while let Some(&back) = came.get(path.front().expect("a cell")) {
                    if back == at {
                        return Some(path);
                    }
                    path.push_front(back);
                }
            }
            if n < ROOM_MOVES {
                for (q, _) in moves(&self.world, p) {
                    if pass(q) && !came.contains_key(&q) {
                        came.insert(q, p);
                        queue.push_back((q, n + 1));
                    }
                }
            }
        }
        None
    }

    /// True when every dwarf other than `i` holding `spot` would make room for a worker there:
    /// none has a job, and each one stopped on it has somewhere to go. One walking to it steps
    /// off when he arrives.
    pub(super) fn would_make_room(&self, spot: Pos, i: usize) -> bool {
        self.stops.holders(spot).filter(|&j| j != i).all(|j| {
            let d = &self.dwarves[j];
            d.job.is_none() && (d.step.is_some() || d.pos != spot || self.room_for(j).is_some())
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::sim::OrderKind;
    use crate::world::{BlockKind, World};

    /// The stone a dwarf goes to fetch, to haul it or to build with it, falls with its floor: at the
    /// end of every tick the cells he holds are those a game loaded then would find (`Stops::new`).
    #[test]
    fn a_dwarf_whose_stone_falls_holds_its_old_cell_no_more() {
        let stone = Pos::new(8, 3, 12);
        for builds in [false, true] {
            let mut world = World::new(Pos::new(16, 12, 16));
            for (x, y, z) in (0..16 * 3 * 16).map(|i| (i % 16, i / 16 % 3, i / 48)) {
                world.set(Pos::new(x, y, z), BlockKind::Rock);
            }
            // The first is updated before the second, who digs: nothing else syncs him that tick.
            let sim = Sim::with_world(1, world, &[Pos::new(2, 3, 2), Pos::new(8, 3, 14)]);
            let mut save: Value = serde_json::from_str(&sim.save_json()).unwrap();
            save["sim"]["items"]["loose"] = json!([[[stone, "Stone"], 1]]);
            let mut sim = Sim::load_json(&save.to_string()).unwrap();
            sim.set_free_time(false);
            let place = Pos::new(2, 3, 4);
            if builds {
                sim.order(place, OrderKind::Fill).unwrap();
            } else {
                sim.designate_stockpile(place, place).unwrap();
            }
            sim.order(stone.down(), OrderKind::DigDown).unwrap();
            sim.tick();
            assert_eq!(sim.dwarves[0].stop(), stone, "on his way to it");
            while sim.world.is_full(stone.down()) {
                assert!(sim.tick < 200, "the floor is dug");
                sim.tick();
                let loaded = Stops::new(&sim.dwarves);
                assert_eq!(sim.stops.held, loaded.held, "builds: {builds}");
            }
            assert_ne!(sim.dwarves[0].pos, stone, "it fell while he walked");
        }
    }
}
