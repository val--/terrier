//! Hauling: a dwarf with no task carries loose items to the stockpile, one at a time: he hurries
//! to the item and walks with it (`pace`). A haul is a job of its own, not a task of the list:
//! assignment offers one to a dwarf still idle once every task has been offered
//! (`Sim::assign_among`), so digging always comes first and hauling before free time. A hauler
//! finishes his haul before he takes a task.
//!
//! A haul takes one loose item the hauler can walk to and one place in the stack of a stockpile
//! cell he can walk to, both his from the start: no other hauler counts on them (`fetching`,
//! `room`, derived from the haulers' jobs, never stored). A place is free in a stockpile cell
//! whose stack, with the items haulers are bringing, is under `STACK_MAX` and of the item's kind
//! (or empty) and with no loose item of another kind lying in it. The place is in a stack begun
//! (of that kind, or promised it) if one has room, the nearest, else in the nearest empty cell:
//! stacks fill up before new ones start. With no free place, nobody hauls. Items in the
//! stockpile are never hauled again; loose items lying on a stockpile cell are, like any others.
//!
//! The hauler walks to the item's cell, picks it up as he arrives and walks on at once to the
//! stockpile cell, where he puts it on the stack as he arrives; a ration he takes and puts down
//! from the cell beside, not to walk into the crate (`beside_crate`). He never stops with his job, so
//! the cells that matter are the two his walks end in, which he holds as any walker does
//! (`stops`). He counts as a worker there: a free dwarf stopped on his way steps aside.
//!
//! When the world changes under a haul, every tick checks it again: items that fell with their
//! floor are followed to where they landed (`items_fell`); a stockpile cell that left the
//! stockpile or has no more room for him (taken out, its floor dug) sends him to another free
//! place he can walk to, or, with none, he gives up: walking to the item, he lets it be;
//! carrying it, he puts it down loose on his own cell. An item he can no longer walk to, he lets
//! be too; a stockpile cell he can no longer walk to, he takes it to another, or puts it down.
//! Saves keep the haul; loading checks that no item or place is counted on twice.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::tasks::manhattan;
use super::{DigJob, DigStage, Errand, Event, ItemKind, Job, STACK_MAX, Sim, TickReport};
use crate::path::{Reach, move_between};
use crate::world::Pos;

/// Hauling one item to the stockpile: the walk to it, then, carrying it, the walk to the
/// stockpile cell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HaulJob {
    pub kind: ItemKind,
    /// The cell of the loose item he goes to pick up: one `kind` there is his until he does.
    pub from: Pos,
    /// The stockpile cell he takes it to: a place in its stack is his.
    pub to: Pos,
    /// He has picked it up and walks to `to`; before, to `from`.
    pub carrying: bool,
    /// The cells left to walk, to `from` then to `to`; replanned when the way changes.
    path: VecDeque<Pos>,
}

impl HaulJob {
    /// Where his walk goes now.
    fn goal(&self) -> Pos {
        if self.carrying { self.to } else { self.from }
    }

    /// The cells left to walk.
    pub(super) fn path(&self) -> &VecDeque<Pos> {
        &self.path
    }
}

impl Sim {
    /// The haul jobs of every dwarf (those being updated, whose job is out, excepted).
    fn hauls(&self) -> impl Iterator<Item = &HaulJob> + '_ {
        self.dwarves.iter().filter_map(|d| d.haul_job())
    }

    /// How many `kind` in `cell` dwarves are on their way to pick up, to haul them or to build with them.
    pub(super) fn fetching(&self, cell: Pos, kind: ItemKind) -> u32 {
        self.hauling(cell, kind) + self.fetching_to_build(cell, kind)
    }

    /// How many `kind` in `cell` haulers are on their way to pick up.
    pub(super) fn hauling(&self, cell: Pos, kind: ItemKind) -> u32 {
        (self.hauls())
            .filter(|h| !h.carrying && h.from == cell && h.kind == kind)
            .count() as u32
    }

    /// How many more `kind` the stack of `cell` has room for, counting the items haulers bring
    /// it: 0 when it is not a stockpile cell, or holds (or is promised) another kind, loose or
    /// stacked: a cell holds one kind of item.
    pub(super) fn room(&self, cell: Pos, kind: ItemKind) -> u32 {
        let Some(stack) = self.items.stack(cell) else {
            return 0;
        };
        if self.items.other_kind_at(cell, kind) {
            return 0;
        }
        let (mut bound, mut promised) = (0, None);
        for h in self.hauls().filter(|h| h.to == cell) {
            bound += 1;
            promised.get_or_insert(h.kind);
        }
        let berries = self.berries_to(cell);
        if berries > 0 {
            bound += berries;
            promised.get_or_insert(ItemKind::Ration);
        }
        let held = stack.map(|(k, _)| k).or(promised);
        if held.is_some_and(|k| k != kind) {
            return 0;
        }
        let n = stack.map_or(0, |(_, n)| n);
        STACK_MAX.saturating_sub(n + bound)
    }

    /// The stockpile cells in `region` with room for a `kind`, in cell order: every search for a
    /// place goes through here (counted in tests: `place_searches`).
    fn places<'a>(&'a self, kind: ItemKind, region: &'a Reach) -> impl Iterator<Item = Pos> + 'a {
        #[cfg(test)]
        PLACE_SEARCHES.with(|n| n.set(n.get() + 1));
        (self.stockpile())
            .map(|(c, _)| c)
            .filter(move |&c| region.contains(c) && self.room(c, kind) > 0)
    }

    /// The stockpile cell in `region` with room for a `kind`: a stack begun (items of that kind
    /// on it, or on their way to it) nearest `near`, else the empty cell nearest it (Manhattan
    /// distance, then cell order). So stacks fill up before a new one starts.
    pub(super) fn free_place(&self, kind: ItemKind, near: Pos, region: &Reach) -> Option<Pos> {
        let begun =
            |c: Pos| self.items.stack(c).flatten().is_some() || self.hauls().any(|h| h.to == c);
        (self.places(kind, region)).min_by_key(|&c| (!begun(c), manhattan(near, c), c))
    }

    /// The walk from dwarf `i`'s cell to `goal`, `None` when there is none.
    pub(super) fn walk_to_goal(&mut self, i: usize, goal: Pos) -> Option<VecDeque<Pos>> {
        let cost = self.work_move_cost();
        let through = self.through_food();
        let goals = [(goal, 0)];
        (self.walk_paths.0)
            .find_best(&self.world, self.dwarves[i].pos, &goals, cost, through)
            .map(VecDeque::from)
    }

    /// Offers a haul to each dwarf of `idle` (none of them with a job or a move under way), the
    /// pairs (dwarf, loose item in his region) nearest first, then by cell, kind and dwarf, each
    /// dwarf and item once: a pair whose item has a free place in his region becomes his haul, to
    /// the place nearest the item. Nothing to do, and nothing computed, while the stockpile has no
    /// room for anything. Whether a kind has a place in a region is decided once, before pairing,
    /// and once more only when a pair finds none: a haul taken only uses up places, so a (kind,
    /// region) without one stays without one for the rest of the call, and its items are never
    /// paired. The dwarves who took one.
    pub(super) fn assign_hauls(&mut self, idle: &[usize], reaches: &[Reach]) -> Vec<usize> {
        let mut taken = Vec::new();
        if idle.is_empty() || self.stockpile().next().is_none() {
            return taken;
        }
        let room_for = |k: &ItemKind| self.stockpile().any(|(c, _)| self.room(c, *k) > 0);
        let mut kinds: Vec<ItemKind> = self.loose_items().map(|(_, k, _)| k).collect();
        kinds.sort_unstable();
        kinds.dedup();
        if !kinds.iter().any(room_for) {
            return taken;
        }
        // Loose items nobody counts on (`haulable`), by (cell, kind), with their region.
        let region_of = |p: Pos| reaches.iter().position(|r| r.contains(p));
        let mut left: BTreeMap<(Pos, ItemKind), (u32, Option<usize>)> = (self.loose_items())
            .map(|(c, k, _)| ((c, k), self.haulable(c, k)))
            .filter(|&(_, n)| n > 0)
            .map(|(key, n)| (key, (n, region_of(key.0))))
            .collect();
        // (kind, region) pairs with no place: their items are left out of the pairing.
        let kinds_in: BTreeSet<(ItemKind, usize)> = (left.iter())
            .filter_map(|(&(_, kind), &(_, r))| Some((kind, r?)))
            .collect();
        let mut placeless: BTreeSet<(ItemKind, usize)> = (kinds_in.into_iter())
            .filter(|&(kind, r)| self.places(kind, &reaches[r]).next().is_none())
            .collect();
        left.retain(|&(_, kind), &mut (_, r)| r.is_some_and(|r| !placeless.contains(&(kind, r))));
        let mut pairs: Vec<(u32, Pos, ItemKind, usize)> = Vec::new();
        for &i in idle {
            let at = self.dwarves[i].pos;
            let region = region_of(at);
            for (&(cell, kind), &(_, r)) in &left {
                if region.is_some() && r == region {
                    pairs.push((manhattan(at, cell), cell, kind, i));
                }
            }
        }
        pairs.sort_unstable();
        for (_, cell, kind, i) in pairs {
            let (n, r) = left[&(cell, kind)];
            let r = r.expect("paired in a region");
            if n == 0 || taken.contains(&i) || placeless.contains(&(kind, r)) {
                continue;
            }
            let Some(to) = self.free_place(kind, cell, &reaches[r]) else {
                placeless.insert((kind, r));
                continue;
            };
            let Some(path) = self.walk_to_goal(i, cell) else {
                continue;
            };
            left.insert((cell, kind), (n - 1, Some(r)));
            taken.push(i);
            self.end_free_time(i);
            self.dwarves[i].job = Some(Job::Haul(HaulJob {
                kind,
                from: cell,
                to,
                carrying: false,
                path,
            }));
            self.stops.sync(i, &self.dwarves[i]);
        }
        taken
    }

    /// One tick of dwarf `i`'s haul, `job` (out of his record while it runs, so it counts on
    /// nothing): checked again, then the next move, or, at the end of a walk, the pick-up or the
    /// put-down. `None` once it is done or given up.
    pub(super) fn haul(
        &mut self,
        i: usize,
        mut job: HaulJob,
        report: &mut TickReport,
    ) -> Option<HaulJob> {
        if !job.carrying && self.haulable(job.from, job.kind) == 0 {
            // Nothing left there for him (never, while the reservations hold).
            return None;
        }
        if self.room(job.to, job.kind) == 0 {
            match self.place_again(i, job.kind) {
                Some(to) => {
                    job.to = to;
                    if job.carrying {
                        job.path.clear();
                    }
                }
                None => {
                    report.items_changed |= self.let_go(i, &Job::Haul(job));
                    return None;
                }
            }
        }
        let at = self.dwarves[i].pos;
        if at == job.goal() || self.beside_crate(i, &job) {
            if job.carrying {
                self.items.put_on_stack(job.to, job.kind);
                report.items_changed = true;
                self.full_yet(i, report);
                return None;
            }
            self.items.take_loose(job.from, job.kind);
            report.items_changed = true;
            job.carrying = true;
            job.path.clear();
            return self.haul(i, job, report);
        }
        let next = job.path.front().copied();
        if let Some((to, kind)) =
            next.and_then(|n| move_between(&self.world, at, n).map(|k| (n, k)))
        {
            job.path.pop_front();
            let errand = if job.carrying {
                Errand::Carry
            } else {
                Errand::Fetch
            };
            self.start_step(i, to, kind, errand);
            return Some(job);
        }
        // No walk yet, or the way changed under his feet: plan again from here.
        if let Some(path) = self.walk_to_goal(i, job.goal()) {
            job.path = path;
            return self.haul(i, job, report);
        }
        if !job.carrying {
            return None;
        }
        // The stockpile cell is out of his reach: another one, or down it goes.
        match self
            .place_again(i, job.kind)
            .and_then(|to| Some((to, self.walk_to_goal(i, to)?)))
        {
            Some((to, path)) => {
                job.to = to;
                job.path = path;
                self.haul(i, job, report)
            }
            None => {
                report.items_changed |= self.let_go(i, &Job::Haul(job));
                None
            }
        }
    }

    /// True when dwarf `i`, hauling a ration, is one flat step from the end of his walk, in a cell
    /// no other dwarf holds: he does the rest from there, as the crate fills its cell. Only when no
    /// cell is beside both ends of the haul: from one, he would move a whole pile without a step.
    fn beside_crate(&self, i: usize, job: &HaulJob) -> bool {
        job.kind == ItemKind::Ration
            && !self.plain_routes
            && manhattan(job.from, job.to) > 2
            && self.one_step_from(i, &job.path, job.goal())
    }

    /// True when `goal`, the end of dwarf `i`'s walk `path`, is one flat step away, and no other dwarf holds the cell he is in.
    pub(super) fn one_step_from(&self, i: usize, path: &VecDeque<Pos>, goal: Pos) -> bool {
        let at = self.dwarves[i].pos;
        path.len() == 1
            && path[0] == goal
            && goal.y == at.y
            && move_between(&self.world, at, goal).is_some()
            && !self.stops.held_by_other(at, i)
    }

    /// A free place for dwarf `i`'s `kind` in his region, nearest him.
    fn place_again(&mut self, i: usize, kind: ItemKind) -> Option<Pos> {
        let at = self.dwarves[i].pos;
        let reaches = self.take_reaches();
        let place = (reaches.iter().find(|r| r.contains(at)))
            .and_then(|region| self.free_place(kind, at, region));
        self.keep_reaches(reaches);
        place
    }

    /// After dwarf `i` put an item on a stack: when that leaves the stockpile no room for any
    /// loose item, no other hauler on his way and loose items lying, `StockpileFull`.
    fn full_yet(&self, i: usize, report: &mut TickReport) {
        if self.hauls().next().is_some() {
            return;
        }
        let loose: u32 = self.loose_items().map(|(_, _, n)| n).sum();
        let kinds: BTreeSet<ItemKind> = self.loose_items().map(|(_, k, _)| k).collect();
        let room = (kinds.into_iter()).any(|k| self.stockpile().any(|(c, _)| self.room(c, k) > 0));
        if loose > 0 && !room {
            report.events.push(Event::StockpileFull {
                dwarf: self.dwarves[i].id,
                loose,
            });
        }
    }

    /// Stockpile cell `cell` left the stockpile: the haulers bound for it are sent to another
    /// free place at once (`place_again`), or leave it (`let_go`), so no haul counts on a
    /// cell outside it, even mid-move.
    pub(super) fn left_stockpile(&mut self, cell: Pos) {
        for i in 0..self.dwarves.len() {
            if !self.dwarves[i].haul_job().is_some_and(|h| h.to == cell) {
                continue;
            }
            let Some(Job::Haul(mut job)) = self.dwarves[i].job.take() else {
                unreachable!("a haul job");
            };
            match self.place_again(i, job.kind) {
                Some(to) => {
                    job.to = to;
                    if job.carrying {
                        job.path.clear();
                    }
                    self.dwarves[i].job = Some(Job::Haul(job));
                }
                None => {
                    self.let_go(i, &Job::Haul(job));
                }
            }
            self.stops.sync(i, &self.dwarves[i]);
        }
    }

    /// The loose `kind` of `cell` fell to `landing`: haulers on their way to pick them up go there,
    /// and hold the end of their old walk no more.
    pub(super) fn items_fell(&mut self, cell: Pos, kind: ItemKind, landing: Pos) {
        for (i, d) in self.dwarves.iter_mut().enumerate() {
            if let Some(Job::Haul(h)) = &mut d.job
                && !h.carrying
                && (h.from, h.kind) == (cell, kind)
            {
                h.from = landing;
                h.path.clear();
            }
            if let Some(Job::Dig(DigJob {
                stage: DigStage::Fetching { from, path },
                ..
            })) = &mut d.job
                && (*from, ItemKind::Stone) == (cell, kind)
            {
                *from = landing;
                path.clear();
            }
            self.stops.sync(i, d);
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many searches for a place (`Sim::places`) this thread made: a test's own count.
    static PLACE_SEARCHES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What `load_json` checks of the hauls: each item and stack place counted on once, each haul
/// bound for a stockpile cell whose stack is of its kind.
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    for h in sim.hauls() {
        if !(h.path.iter()).all(|&p| sim.world.in_bounds(p)) || !sim.world.in_bounds(h.from) {
            return Err("a haul from or through a cell outside the world");
        }
        if !h.carrying && sim.items.loose_count(h.from, h.kind) < sim.hauling(h.from, h.kind) {
            return Err("haulers on their way to more items than lie there");
        }
        let Some(stack) = sim.items.stack(h.to) else {
            return Err("a haul to a cell outside the stockpile");
        };
        let bound: Vec<&HaulJob> = sim.hauls().filter(|o| o.to == h.to).collect();
        let n = stack.map_or(0, |(_, n)| n) + bound.len() as u32;
        let kinds_agree =
            stack.is_none_or(|(k, _)| k == h.kind) && bound.iter().all(|o| o.kind == h.kind);
        if n > STACK_MAX || !kinds_agree {
            return Err("a stack promised more than STACK_MAX items, or items of two kinds");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::world::{BlockKind, World};

    fn p(x: i32, y: i32, z: i32) -> Pos {
        Pos::new(x, y, z)
    }

    /// Audit 20 Dec 2026, C1: stones lie loose everywhere with no place for them (every stone
    /// stack full), logs have room but the only loose log lies where nobody walks. No pair can
    /// become a haul, so the place searches of a tick must not grow with idle dwarves x loose
    /// items: once per (kind, region) at most, not once per pair (10 x 40 here, before the fix).
    #[test]
    fn a_kind_with_no_place_costs_one_place_search_a_tick_not_one_per_pair() {
        let mut world = World::new(p(32, 8, 32));
        for z in 0..32 {
            for x in 0..32 {
                for y in 0..=2 {
                    world.set(p(x, y, z), BlockKind::Rock);
                }
            }
        }
        // A pit two deep: no move leads into it.
        world.set(p(30, 2, 30), BlockKind::Air);
        world.set(p(30, 1, 30), BlockKind::Air);
        let spawns: Vec<Pos> = (0..10).map(|i| p(2 + i, 3, 2)).collect();
        let sim = Sim::with_world(42, world, &spawns);
        let mut save: Value = serde_json::from_str(&sim.save_json()).unwrap();
        let mut zone: Vec<Value> = (0..10)
            .map(|i| json!([p(20 + i, 3, 20), ["Stone", STACK_MAX]]))
            .collect();
        zone.push(json!([p(20, 3, 22), ["Log", 1]]));
        let mut loose: Vec<Value> = (0..40)
            .map(|i| json!([[p(i % 20, 3, 6 + i / 20), "Stone"], 1]))
            .collect();
        loose.push(json!([[p(30, 1, 30), "Log"], 1]));
        save["sim"]["items"]["zone"] = json!(zone);
        save["sim"]["items"]["loose"] = json!(loose);
        let mut sim = Sim::load_json(&save.to_string()).unwrap();
        for _ in 0..20 {
            let before = PLACE_SEARCHES.with(|n| n.get());
            sim.tick();
            let searches = PLACE_SEARCHES.with(|n| n.get()) - before;
            assert!(
                searches <= 4,
                "tick {}: {searches} place searches for nothing",
                sim.tick_count()
            );
        }
        assert!(sim.dwarves().iter().all(|d| d.haul_job().is_none()));
    }
}
