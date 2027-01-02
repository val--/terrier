//! Who takes which task: each idle dwarf the best one he can reach, and that traps nobody.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::checks::{
    FROM_ABOVE_CELLS, FROM_ABOVE_COST, Roofs, beside, check_blocks, manhattan, order_blocks,
    order_spots, out_of_reach,
};
use super::orders::{DigError, OrderKind, Priority, Task};
use crate::path::{PathSearch, Reach};
use crate::sim::rooms::in_box;
use crate::sim::trap::{changes, do_orders, joined_after, stays_joined, undo_orders};
use crate::sim::{DigJob, DigStage, Event, Idle, Job, OrderId, Sim, TickReport};
use crate::world::{Block, Pos, World};

/// The cells an order can be worked from (`order_spots`), split by whether they stand on a
/// block a task changes.
struct Spots {
    free: Vec<Pos>,
    on_task: Vec<Pos>,
}

/// What `plan` reuses from one call to the next within one assignment pass (or one re-plan),
/// where neither the world, the dwarves' cells nor the task list change, except for tasks that
/// fail.
struct Planning {
    /// A copy of the world: orders are done on it for a check, then undone (`Sim::take_scratch_world`).
    scratch: World,
    /// The stamp of the world `scratch` copies.
    scratch_of: u64,
    /// By task target (no two tasks share one): why its blocks refuse it (`check_blocks`), or
    /// whether it has `order_spots`, those not on a block a task changes and those on one.
    /// Redone when a task fails.
    spots: BTreeMap<Pos, Result<Spots, DigError>>,
    /// `Sim::leaving_blocks`, for `spots`.
    designated: Arc<BTreeSet<Pos>>,
    /// The blocks the orders of the last trap check that passed change, and what they become
    /// (`changes`): the world with them done traps nobody.
    safe: Option<BTreeMap<Pos, Block>>,
    path: PathSearch,
}

impl Planning {
    /// With what `sim` keeps for it: give it back with `end`.
    fn new(sim: &mut Sim) -> Self {
        let (scratch_of, scratch) = sim.take_scratch_world();
        Self {
            designated: sim.leaving_set(),
            scratch,
            scratch_of,
            spots: BTreeMap::new(),
            safe: None,
            path: std::mem::take(&mut sim.scratch.path),
        }
    }

    fn end(self, sim: &mut Sim) {
        sim.keep_scratch_world((self.scratch_of, self.scratch));
        sim.scratch.path = self.path;
    }

    /// Why the order's blocks refuse it (`check_blocks`), or its `order_spots`: those free, not
    /// on a block a task changes nor on top of one (he would stand on it while it is dug), and
    /// those on one.
    fn spots(&mut self, world: &World, target: Pos, kind: OrderKind) -> Result<&Spots, DigError> {
        let Self {
            scratch,
            designated,
            ..
        } = self;
        let spots = self.spots.entry(target).or_insert_with(|| {
            check_blocks(world, target, kind)?;
            let mut undo = Vec::new();
            do_orders(scratch, &[(target, kind)], &mut undo);
            let spots = order_spots(world, scratch, target, kind);
            undo_orders(scratch, &mut undo);
            // A ladder's level is carved from on top of it: that spot stays ground.
            let carved_under =
                |q: &Pos| (kind.is_ladder() || world.is_ladder(target)) && q.down() == target;
            let (on_task, free) = (spots.into_iter()).partition(|q| {
                designated.contains(q) || (designated.contains(&q.down()) && !carved_under(q))
            });
            Ok(Spots { free, on_task })
        });
        spots.as_ref().map_err(|e| *e)
    }

    /// After a task failed: its blocks are free again.
    fn task_failed(&mut self, sim: &Sim) {
        self.designated = sim.leaving_set();
        self.spots.clear();
    }

    /// True when doing `others` (the other dwarves' jobs, in dwarf order), then the order, would
    /// trap a dwarf: the trap rule of `Sim::check_order` over `reaches`. When the world with
    /// `others` done is the last one found safe, as it is after each task taken, `joined_after`
    /// looks at the order's own blocks only; the whole check runs when that proves nothing.
    fn traps(
        &mut self,
        others: &[(Pos, OrderKind)],
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> bool {
        let scratch = &mut self.scratch;
        let mut undo = Vec::new();
        do_orders(scratch, others, &mut undo);
        let known_safe = (self.safe.as_ref()).is_some_and(|safe| *safe == changes(scratch, &undo));
        let own_blocks = match check_blocks(scratch, target, kind) {
            Ok(()) => order_blocks(scratch, target, kind),
            Err(_) => Vec::new(),
        };
        let touched: Vec<(Pos, bool)> = (own_blocks.iter())
            .flat_map(|&b| [b.down(), b, b.up()])
            .map(|t| (t, scratch.is_standable(t)))
            .collect();
        do_orders(scratch, &[(target, kind)], &mut undo);
        let joined = (known_safe && joined_after(scratch, &own_blocks, &touched, reaches)) || {
            let changed: Vec<Pos> = undo.iter().map(|&(p, _)| p).collect();
            reaches.iter().all(|r| stays_joined(scratch, &changed, r))
        };
        if joined {
            self.safe = Some(changes(scratch, &undo));
        }
        undo_orders(scratch, &mut undo);
        !joined
    }
}

impl Sim {
    /// The path dwarf `i` takes to do a task, or why he cannot. `Unreachable` is his alone (no
    /// free spot to work from where he can walk; another dwarf may have one); any other error
    /// means nobody can do it now. The task's blocks are checked again (the world may have
    /// changed since it was ordered). A spot on a block a task changes is not free: he would
    /// stand on it while it is dug. Nor is one another dwarf holds (`stops`): he takes the
    /// nearest of the others (to dig sideways, rather one level with the block than over it:
    /// `FROM_ABOVE_COST`), and only when there is none, one held by dwarves with no job who
    /// would make room for him (`would_make_room`) before he gets there (not the cell he stands
    /// in); a spot a worker holds, the task waits for or goes to another dwarf. With `stuck`
    /// (nobody works on any task: no free spot is left to dig from) and no free spot in his
    /// region, he may stand on the block of a task nobody has taken, else two tasks each worked
    /// only from the other's block (or from the block of one nobody can work) wait forever. That
    /// task's digger then holds its last hit until he is done and steps off (`someone_on`); a
    /// dwarf never stands on a taken task's block, so a digger only ever waits for one who took
    /// his task earlier: no two wait for each other. The trap rule (`check_order`) is checked for
    /// every dwarf with the other dwarves' jobs done too: they run at the same time, and two
    /// orders each harmless alone can trap together. `planning` is `Planning::new(self)`, or one
    /// kept from an earlier call on this same state.
    fn plan(
        &self,
        i: usize,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
        planning: &mut Planning,
        stuck: bool,
    ) -> Result<Vec<Pos>, DigError> {
        #[cfg(test)]
        PLANS.with(|n| n.set(n.get() + 1));
        let Spots { free, on_task } = planning.spots(&self.world, target, kind)?;
        let any_spot = !free.is_empty() || !on_task.is_empty();
        let at = self.dwarves[i].pos;
        let region = reaches
            .iter()
            .find(|r| r.contains(at))
            .expect("the regions hold every dwarf's cell");
        // Every spot is beside the target, one level up or down at most: a task he is nowhere near
        // is out of his reach, whatever its spots.
        if !beside(&self.world, target, kind).any(|q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        if !any_spot && kind.ramp().is_some() && !kind.is_step() {
            return Err(DigError::NoRampSide);
        }
        // Most tasks of an area just ordered: every spot is on another of its blocks. Asked of each for each idle dwarf.
        if !stuck && !free.iter().any(|&q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        // In his region, so a walk to each exists. Held spots are left out before the trap check
        // (long walks at worst): a task whose spots are all held waits, and idle dwarves ask
        // again every tick.
        // Nor on the block another digs, though its turn has not come (`leaving_blocks`): each on the other's, both would wait forever.
        let taken: Vec<Pos> = (self.taken_blocks())
            .filter_map(|(b, j)| (j != i && b != target).then_some(b))
            .collect();
        let (open, held): (Vec<Pos>, Vec<Pos>) = (free.iter().copied())
            .filter(|&q| region.contains(q))
            .filter(|q| !taken.contains(q) && !taken.contains(&q.down()))
            .partition(|&q| !self.stops.held_by_other(q, i));
        let none_free = open.is_empty() && held.is_empty();
        let mut spots: Vec<Pos> = if open.is_empty() {
            (held.into_iter())
                .filter(|&q| q != at && self.would_make_room(q, i))
                .collect()
        } else {
            open
        };
        // Nobody else works: who stands on it may have nowhere to go but where it would be dug from.
        if stuck && self.someone_on(target, i) {
            return Err(DigError::Unreachable);
        }
        if none_free && stuck {
            spots = (on_task.iter().copied())
                .filter(|&q| region.contains(q) && !self.stops.held_by_other(q, i))
                .filter(|q| !taken.contains(q) && !taken.contains(&q.down()))
                .collect();
        }
        if spots.is_empty() {
            return Err(DigError::Unreachable);
        }
        let others = self.orders_of_others(i);
        if planning.traps(&others, target, kind, reaches) {
            if stuck {
                spots.retain(|&q| self.cuts_off_leftovers(&others, target, kind, reaches, (i, q)));
            }
            if !stuck || spots.is_empty() {
                return Err(DigError::WouldTrap);
            }
        }
        // What each spot's height, and the food that lies there, add to its way, over the least: with no
        // choice, nothing.
        let through = self.through_food();
        let height = |q: &Pos| match kind {
            OrderKind::Dig if !self.plain_routes && q.y > target.y => FROM_ABOVE_COST,
            _ => 0,
        };
        let there = |q: &Pos| height(q) + through(*q);
        let least = spots.iter().map(there).min().unwrap_or(0);
        let spots: Vec<(Pos, u32)> = spots.iter().map(|q| (*q, there(q) - least)).collect();
        (planning
            .path
            .find_best(&self.world, at, &spots, self.work_move_cost(), through))
        .ok_or(DigError::Unreachable)
    }

    /// Whether a room's order cuts off ground only, no dwarf, `digger` counted where he would dig `from`. The room whole was found to cut
    /// nothing off when it was ordered (`plan_room`): what it does now was opened since, as the top of what is left of its ceiling,
    /// or the stairs of one given up.
    fn cuts_off_leftovers(
        &self,
        others: &[(Pos, OrderKind)],
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
        (digger, from): (usize, Pos),
    ) -> bool {
        let mut cells: Vec<Pos> = self.dwarves.iter().map(|d| d.pos).collect();
        cells[digger] = from;
        (self.tasks.iter()).any(|t| t.target == target && t.room.is_some())
            && self.holds_block_by_block(others, target, kind, reaches, &cells)
    }

    /// `plan` outside an assignment pass, for dwarf `i` with his job out of his record: `stuck`
    /// when no other dwarf works on a task.
    pub(in crate::sim) fn plan_alone(
        &mut self,
        i: usize,
        target: Pos,
        kind: OrderKind,
    ) -> Result<Vec<Pos>, DigError> {
        let reaches = self.take_reaches();
        let stuck = !self.anyone_digs();
        let mut planning = Planning::new(self);
        let planned = self.plan(i, target, kind, &reaches, &mut planning, stuck);
        planning.end(self);
        self.keep_reaches(reaches);
        planned
    }

    /// What the dwarves other than `i` work on, in dwarf order.
    fn orders_of_others(&self, i: usize) -> Vec<(Pos, OrderKind)> {
        (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .filter_map(|(_, d)| d.dig_job())
            .map(|job| (job.target, job.kind))
            .collect()
    }

    /// Gives idle dwarves free tasks. Every (idle dwarf, free task) pair is a candidate; they are
    /// taken in order of priority, then distance, then task and dwarf id (a total order, so the
    /// same state always gives the same choice), each dwarf and task once. A pair whose dwarf
    /// cannot reach the task is skipped, so it goes to the next nearest dwarf; a task nobody can
    /// do any more fails. A dwarf whose need is urgent is left out (`needs_first`). When that
    /// gives nobody a task and nobody works on one, the pairs are offered again, each task now
    /// allowed a spot on the block of a task nobody has taken (`plan`, `stuck`): the tasks with a
    /// free spot are done first, and those worked only from each other's blocks are not left
    /// waiting forever.
    ///
    /// Distance is the Manhattan distance in blocks from the dwarf's cell to the task's block:
    /// constant time per pair (50 dwarves by 100 tasks is 5 000 subtractions), where the walking
    /// cost would take a path search per pair. It never exceeds the walk in moves (a move changes
    /// x + z by one and y by at most one) and ignores detours; only the pair taken pays for a
    /// path.
    ///
    /// A block to dig sideways that can only be worked from the ground over it now (`faced`) counts as
    /// `FROM_ABOVE_CELLS` farther, so the digging starts from an area's open side; and while someone
    /// digs into its area, it waits for him to come to it, unless it is more urgent (`Roofs`).
    ///
    /// A dwarf on free time counts as idle, and taking a task ends it (and his partner's chat).
    /// A room's order waits for those of its earlier turns (`waits_its_turn`), until none of these can be worked.
    ///
    /// Those left idle once every task has been offered are offered a haul (`haul`): digging
    /// first, then hauling, then berries (`berries`), then free time.
    pub(in crate::sim) fn assign(&mut self, report: &mut TickReport) {
        let idle: Vec<usize> = (0..self.dwarves.len())
            .filter(|&i| self.dwarves[i].job.is_none() && self.dwarves[i].step.is_none())
            .collect();
        self.assign_among(idle, report);
    }

    /// `assign` over the dwarves `idle` only, all without a job or a move under way: a walk on
    /// free time asks between two cells.
    pub(in crate::sim) fn assign_among(&mut self, mut idle: Vec<usize>, report: &mut TickReport) {
        // An urgent need comes first (`needs`).
        idle.retain(|&i| !self.needs_first(i));
        // Then food, when it is low (`berries`).
        let gone = self.assign_berries(&idle, true);
        idle.retain(|i| !gone.contains(i));
        if idle.is_empty() {
            return;
        }
        let reserved: BTreeSet<OrderId> = (self.dwarves.iter())
            .filter_map(|d| d.dig_job().map(|j| j.order))
            .collect();
        let free: Vec<Task> = (self.tasks.iter())
            .filter(|t| !reserved.contains(&t.id))
            .copied()
            .collect();
        let mut reaches = (!free.is_empty()).then(|| self.take_reaches());
        let mut offered = Vec::new();
        for task in free {
            // Beside no region (an order waiting for the digging to reach it), a task whose
            // blocks still allow it is out of every dwarf's reach (`plan`): no pair for it. That
            // costs a dozen cell lookups per region and per waiting task, and only while a
            // dwarf is idle.
            let regions = reaches.as_deref().unwrap_or_default();
            if out_of_reach(&self.world, task.target, task.kind, regions)
                && check_blocks(&self.world, task.target, task.kind).is_ok()
            {
                continue;
            }
            offered.push(task);
        }
        self.bring_down(&reserved, reaches.as_deref().unwrap_or_default());
        let mut roofs = Roofs::new(self, &offered, reaches.as_deref().unwrap_or_default());
        let waits_its_turn = self.waits_its_turn(&reserved, reaches.as_deref().unwrap_or_default());
        // What decides the order, looked up once per task: a colony all idle before a day's orders is 80 000 pairs.
        let mut candidates: Vec<(Priority, u32, OrderId, usize, usize)> = Vec::new();
        let roofed: Vec<Option<u32>> = offered.iter().map(|t| roofs.roofed(t)).collect();
        for (k, task) in offered.iter().enumerate() {
            if roofs.waits(roofed[k], task.priority) {
                continue;
            }
            let bent = if roofs.above.contains(&task.id) {
                FROM_ABOVE_CELLS
            } else {
                0
            };
            candidates.extend(idle.iter().map(|&i| {
                let distance = manhattan(self.dwarves[i].pos, task.target);
                (task.priority, distance + bent, task.id, i, k)
            }));
        }
        candidates.sort_unstable();
        let waits_for_a_step = self.waits_for_a_step();
        let in_rooms: Vec<Pos> = (self.dwarves.iter().map(|d| d.pos))
            .filter(|&p| (self.rooms.iter()).any(|r| in_box(r.low, r.high.up(), p)))
            .collect();
        if self.trapping.in_rooms != in_rooms {
            self.trapping.orders.retain(|&(_, stuck)| !stuck);
            self.trapping.in_rooms = in_rooms;
        }
        let mut planning = None;
        let mut busy = vec![false; self.dwarves.len()];
        let mut left = idle.len();
        let mut settled = vec![false; offered.len()];
        // A room's levels in turn as long as one can be worked at all; then as they come.
        for (stuck, in_turn) in [(false, true), (true, true), (true, false)] {
            if stuck && self.anyone_digs() {
                break;
            }
            for &(.., i, k) in &candidates {
                if left == 0 {
                    break;
                }
                if busy[i] || settled[k] {
                    continue;
                }
                let task = offered[k];
                if roofs.waits(roofed[k], task.priority)
                    || (in_turn && waits_its_turn(&task))
                    || waits_for_a_step(&task)
                    || (task.kind.builds() && !self.any_stone())
                {
                    continue;
                }
                let order = (task.target, task.kind);
                if self.trapping.orders.contains(&(order, stuck))
                    && self.trapping.others == self.orders_of_others(i)
                {
                    continue;
                }
                let reaches = reaches.as_deref().expect("taken with the free tasks");
                let planning = planning.get_or_insert_with(|| Planning::new(self));
                match self.plan(i, task.target, task.kind, reaches, planning, stuck) {
                    Ok(path) => {
                        let stage = if task.kind.builds() {
                            match self.stone_for(i, task.target, reaches) {
                                Some((from, path)) => DigStage::Fetching { from, path },
                                None => continue,
                            }
                        } else {
                            DigStage::Walking { path: path.into() }
                        };
                        busy[i] = true;
                        left -= 1;
                        settled[k] = true;
                        roofs.dug_into(&task);
                        self.end_free_time(i);
                        let dwarf = &mut self.dwarves[i];
                        let distance = manhattan(dwarf.pos, task.target);
                        report.events.push(Event::OrderStarted {
                            order: task.id,
                            dwarf: dwarf.id,
                        });
                        dwarf.job = Some(Job::Dig(DigJob {
                            order: task.id,
                            target: task.target,
                            kind: task.kind,
                            priority: task.priority,
                            distance,
                            stage,
                            stone: false,
                        }));
                        self.stops.sync(i, &self.dwarves[i]);
                    }
                    Err(DigError::Unreachable) => {}
                    Err(reason) if self.tried_again(task.id, reason) => {
                        let others = self.orders_of_others(i);
                        if self.trapping.others != others {
                            self.trapping.orders.clear();
                            self.trapping.others = others;
                        }
                        self.trapping.orders.push((order, stuck));
                    }
                    Err(reason) => {
                        // With it, the rest of its ladder, if it is one's.
                        let gone = self.fail_task(task.id, reason, report);
                        for (settled, task) in settled.iter_mut().zip(&offered) {
                            *settled |= gone.contains(&task.id);
                        }
                        planning.task_failed(self);
                    }
                }
            }
        }
        if let Some(planning) = planning {
            planning.end(self);
        }
        // Then hauls, for those still idle, with a stockpile to haul to (`haul`).
        let still: Vec<usize> = idle.iter().copied().filter(|&i| !busy[i]).collect();
        if !still.is_empty() && self.stockpile().next().is_some() {
            let regions = reaches.take().unwrap_or_else(|| self.take_reaches());
            for i in self.assign_hauls(&still, &regions) {
                busy[i] = true;
            }
            reaches = Some(regions);
        }
        if let Some(reaches) = reaches {
            self.keep_reaches(reaches);
        }
        // Then berries.
        let still: Vec<usize> = idle.iter().copied().filter(|&i| !busy[i]).collect();
        for i in self.assign_berries(&still, false) {
            busy[i] = true;
        }
        let free_left = (self.tasks.iter()).any(|t| self.reserved_by(t.id).is_none());
        for i in idle.into_iter().filter(|&i| !busy[i]) {
            self.dwarves[i].idle = if free_left {
                Idle::NoneReachable
            } else {
                Idle::NoTask
            };
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many plans (`Sim::plan`: a trap check and a path search at worst) this thread made: a
    /// test's own count.
    pub(super) static PLANS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
