//! Hauling: a dwarf with no task carries loose items to the stockpile, one at a time, at walking
//! speed. A haul is a job of its own, not a task of the list: assignment offers one to a dwarf
//! still idle once every task has been offered (`Sim::assign_among`), so digging always comes
//! first and hauling before free time. A hauler finishes his haul before he takes a task.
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
//! stockpile cell, where he puts it on the stack as he arrives: he never stops with his job, so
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

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use super::tasks::manhattan;
use super::{Event, ItemKind, Job, STACK_MAX, Sim, Step, TickReport};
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

    /// How many `kind` in `cell` haulers are on their way to pick up.
    fn fetching(&self, cell: Pos, kind: ItemKind) -> u32 {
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
        let bound: Vec<ItemKind> = (self.hauls())
            .filter(|h| h.to == cell)
            .map(|h| h.kind)
            .collect();
        let held = stack.map(|(k, _)| k).or(bound.first().copied());
        if held.is_some_and(|k| k != kind) {
            return 0;
        }
        let n = stack.map_or(0, |(_, n)| n);
        STACK_MAX.saturating_sub(n + bound.len() as u32)
    }

    /// The stockpile cell in `region` with room for a `kind`: a stack begun (items of that kind
    /// on it, or on their way to it) nearest `near`, else the empty cell nearest it (Manhattan
    /// distance, then cell order). So stacks fill up before a new one starts.
    fn free_place(&self, kind: ItemKind, near: Pos, region: &Reach) -> Option<Pos> {
        let begun =
            |c: Pos| self.items.stack(c).flatten().is_some() || self.hauls().any(|h| h.to == c);
        (self.stockpile())
            .map(|(c, _)| c)
            .filter(|&c| region.contains(c) && self.room(c, kind) > 0)
            .min_by_key(|&c| (!begun(c), manhattan(near, c), c))
    }

    /// The walk from dwarf `i`'s cell to `goal`, `None` when there is none.
    fn haul_walk(&mut self, i: usize, goal: Pos) -> Option<VecDeque<Pos>> {
        let cost = self.work_move_cost();
        (self.haul_paths.0)
            .find_by(&self.world, self.dwarves[i].pos, &[goal], cost)
            .map(VecDeque::from)
    }

    /// Offers a haul to each dwarf of `idle` (none of them with a job or a move under way), the
    /// pairs (dwarf, loose item in his region) nearest first, then by cell, kind and dwarf, each
    /// dwarf and item once: a pair whose item has a free place in his region becomes his haul, to
    /// the place nearest the item. Nothing to do, and nothing computed, while the stockpile has no
    /// room for anything. The dwarves who took one.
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
        // Loose items no hauler is on his way to, by (cell, kind), with their region.
        let mut on_way: BTreeMap<(Pos, ItemKind), u32> = BTreeMap::new();
        for h in self.hauls().filter(|h| !h.carrying) {
            *on_way.entry((h.from, h.kind)).or_insert(0) += 1;
        }
        let region_of = |p: Pos| reaches.iter().position(|r| r.contains(p));
        let mut left: BTreeMap<(Pos, ItemKind), (u32, Option<usize>)> = (self.loose_items())
            .map(|(c, k, n)| ((c, k), n - on_way.get(&(c, k)).copied().unwrap_or(0)))
            .filter(|&(_, n)| n > 0)
            .map(|(key, n)| (key, (n, region_of(key.0))))
            .collect();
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
            if n == 0 || taken.contains(&i) {
                continue;
            }
            let region = &reaches[r.expect("paired in a region")];
            let Some(to) = self.free_place(kind, cell, region) else {
                continue;
            };
            let Some(path) = self.haul_walk(i, cell) else {
                continue;
            };
            left.insert((cell, kind), (n - 1, r));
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
        if !job.carrying
            && self.items.loose_count(job.from, job.kind) <= self.fetching(job.from, job.kind)
        {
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
                None => return self.give_up(i, job, report),
            }
        }
        let at = self.dwarves[i].pos;
        if at == job.goal() {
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
            self.dwarves[i].step = Some(Step {
                to,
                kind,
                elapsed: 0,
            });
            return Some(job);
        }
        // No walk yet, or the way changed under his feet: plan again from here.
        if let Some(path) = self.haul_walk(i, job.goal()) {
            job.path = path;
            return self.haul(i, job, report);
        }
        if !job.carrying {
            return None;
        }
        // The stockpile cell is out of his reach: another one, or down it goes.
        match self
            .place_again(i, job.kind)
            .and_then(|to| Some((to, self.haul_walk(i, to)?)))
        {
            Some((to, path)) => {
                job.to = to;
                job.path = path;
                self.haul(i, job, report)
            }
            None => self.give_up(i, job, report),
        }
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

    /// No place left for dwarf `i`'s haul: walking to the item, he lets it be; carrying it, he
    /// puts it down loose on his cell (the one he leaves, in the middle of a move).
    fn give_up(&mut self, i: usize, job: HaulJob, report: &mut TickReport) -> Option<HaulJob> {
        if job.carrying {
            self.items
                .drop_at(&self.world, self.dwarves[i].pos, job.kind);
            report.items_changed = true;
        }
        None
    }

    /// After dwarf `i` put an item on a stack: when that leaves the stockpile no room for any
    /// loose item, no other hauler on his way and loose items lying, `StockpileFull`.
    fn full_yet(&self, i: usize, report: &mut TickReport) {
        let loose: u32 = self.loose_items().map(|(_, _, n)| n).sum();
        let room = (self.loose_items())
            .any(|(_, k, _)| self.stockpile().any(|(c, _)| self.room(c, k) > 0));
        if loose > 0 && !room && self.hauls().next().is_none() {
            report.events.push(Event::StockpileFull {
                dwarf: self.dwarves[i].id,
                loose,
            });
        }
    }

    /// Stockpile cell `cell` left the stockpile: the haulers bound for it are sent to another
    /// free place at once (`place_again`), or give up as `give_up` does, so no haul counts on a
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
                None if job.carrying => {
                    self.items
                        .drop_at(&self.world, self.dwarves[i].pos, job.kind);
                }
                None => {}
            }
            self.stops.sync(i, &self.dwarves[i]);
        }
    }

    /// The loose `kind` of `cell` fell to `landing`: haulers on their way to pick them up go there.
    pub(super) fn items_fell(&mut self, cell: Pos, kind: ItemKind, landing: Pos) {
        for d in &mut self.dwarves {
            if let Some(Job::Haul(h)) = &mut d.job
                && !h.carrying
                && (h.from, h.kind) == (cell, kind)
            {
                h.from = landing;
                h.path.clear();
            }
        }
    }
}

/// What `load_json` checks of the hauls: each item and stack place counted on once, each haul
/// bound for a stockpile cell whose stack is of its kind.
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    for h in sim.hauls() {
        if !h.carrying && sim.items.loose_count(h.from, h.kind) < sim.fetching(h.from, h.kind) {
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
