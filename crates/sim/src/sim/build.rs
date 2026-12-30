//! Building with stones (`OrderKind::builds`): a dwarf goes to a stone, loose or stacked, his from the start as a hauler's is,
//! carries it to a cell beside the one it goes in, and lays it there (`BUILD_HITS`). Whatever takes him off his task, he puts
//! the stone down. With no stone in reach the order waits.

use std::collections::{BTreeMap, VecDeque};

use super::tasks::manhattan;
use super::{
    BlockChange, DigError, DigJob, DigStage, Errand, ItemKind, Job, OrderId, Sim, Task, TickReport,
};
use crate::path::{Reach, move_between};
use crate::world::{Dir, Pos, Torch};

impl Sim {
    /// How many stones lie in `cell`, loose or stacked.
    pub(super) fn stones_at(&self, cell: Pos) -> u32 {
        let stacked = match self.items.stack(cell).flatten() {
            Some((ItemKind::Stone, n)) => n,
            _ => 0,
        };
        self.items.loose_count(cell, ItemKind::Stone) + stacked
    }

    /// How many `kind` in `cell` dwarves are on their way to pick up, to build with them.
    pub(super) fn fetching_to_build(&self, cell: Pos, kind: ItemKind) -> u32 {
        if kind != ItemKind::Stone {
            return 0;
        }
        (self.dwarves.iter())
            .filter_map(|d| d.job.as_ref().and_then(Job::dig))
            .filter(|j| matches!(j.stage, DigStage::Fetching { from, .. } if from == cell))
            .count() as u32
    }

    /// The cells with a stone nobody counts on.
    fn free_stones(&self) -> impl Iterator<Item = Pos> + '_ {
        (self.items_on_ground())
            .filter(|&(cell, kind, _)| {
                kind == ItemKind::Stone && self.stones_at(cell) > self.fetching(cell, kind)
            })
            .map(|(cell, _, _)| cell)
    }

    pub(super) fn any_stone(&self) -> bool {
        self.free_stones().next().is_some()
    }

    /// The stones the colony has to build with, lying or carried to the stockpile, but those on their way to be laid.
    pub fn stones(&self) -> u32 {
        (self.items_on_ground())
            .filter(|&(_, kind, _)| kind == ItemKind::Stone)
            .map(|(_, _, n)| n)
            .sum()
    }

    /// The stone dwarf `i` lays at `target`, and his way to it: the one that makes the shortest way round, as the crow flies.
    pub(super) fn stone_for(
        &mut self,
        i: usize,
        target: Pos,
        reaches: &[Reach],
    ) -> Option<(Pos, VecDeque<Pos>)> {
        let at = self.dwarves[i].pos;
        let region = reaches.iter().find(|r| r.contains(at))?;
        let from = (self.free_stones())
            .filter(|&c| region.contains(c))
            .min_by_key(|&c| (manhattan(at, c) + manhattan(c, target), c))?;
        Some((from, self.haul_walk(i, from)?))
    }

    /// One tick of dwarf `i` on his way to the stone he is to lay: the next move, or, there, he picks it up and goes to his
    /// work at once. `None` when he can no longer get to either.
    pub(super) fn fetch_stone(
        &mut self,
        i: usize,
        mut job: DigJob,
        report: &mut TickReport,
    ) -> Option<DigJob> {
        let DigStage::Fetching { from, path } = &mut job.stage else {
            unreachable!("a dwarf on his way to a stone");
        };
        let from = *from;
        let at = self.dwarves[i].pos;
        if self.stones_at(from) == 0 {
            self.release(i, &job, report);
            return None;
        }
        if at == from {
            let stone = ItemKind::Stone;
            // A loose one, unless a hauler comes for it.
            let (loose, hauled) = (self.items.loose_count(at, stone), self.hauling(at, stone));
            if loose > hauled || self.stones_at(at) == loose {
                self.items.take_loose(at, stone);
            } else {
                self.items.take_from_stack(at);
            }
            report.items_changed = true;
            job.stone = true;
            let path = self.plan_again(i, &job, false, report)?;
            job.stage = DigStage::Walking { path: path.into() };
            return self.walk_to_work(i, job, report);
        }
        let next = path.front().copied();
        if let Some((to, kind)) =
            next.and_then(|n| move_between(&self.world, at, n).map(|k| (n, k)))
        {
            path.pop_front();
            self.start_step(i, to, kind, Errand::Fetch);
            return Some(job);
        }
        match self.haul_walk(i, from) {
            Some(path) => {
                job.stage = DigStage::Fetching { from, path };
                self.fetch_stone(i, job, report)
            }
            None => {
                self.release(i, &job, report);
                None
            }
        }
    }

    /// Dwarf `i` leaves `job`: the stone he had for it lies where he is.
    pub(super) fn lay_down(&mut self, i: usize, job: Option<&DigJob>) {
        if job.is_some_and(|j| j.stone) {
            let at = self.dwarves[i].pos;
            self.items.drop_at(&self.world, at, ItemKind::Stone);
        }
    }

    /// `fail_task` for `job`, the task dwarf `i` is on, out of his record.
    pub(super) fn fail_job(
        &mut self,
        i: usize,
        job: &DigJob,
        reason: DigError,
        report: &mut TickReport,
    ) {
        report.items_changed |= job.stone;
        self.lay_down(i, Some(job));
        self.fail_task(job.order, reason, report);
    }

    /// A block now stands in `cell`, or its ladder is gone: what lay there goes to `feet`, or where it fits near them, and it is no
    /// stockpile cell any more. True when items moved or the stockpile changed.
    pub(super) fn clear_cell(&mut self, cell: Pos, feet: Pos) -> bool {
        if self.world.is_air(cell) {
            return false;
        }
        let left = self.items.unzone(cell);
        if left {
            self.left_stockpile(cell);
        }
        let moved = self.items.push_out(&self.world, cell, feet);
        for &(kind, landing) in &moved {
            self.items_fell(cell, kind, landing);
            if kind == ItemKind::Ration {
                self.rations_fell(cell);
            }
        }
        left || !moved.is_empty()
    }

    /// The torches that hung on walls over `cell`, a block now, are gone.
    pub(super) fn unhang_torches(&mut self, cell: Pos, report: &mut TickReport) {
        if !self.world.is_full(cell) {
            return;
        }
        for side in Dir::ALL {
            let wall = side.step(cell, 0);
            let from = self.world.block(wall);
            if from.torch() == Some(side.opposite()) {
                let to = from.with_smooth_sides(None);
                self.truth.set_block(wall, to);
                self.world.set_block(wall, to);
                report.changed_blocks.push(BlockChange {
                    pos: wall,
                    from,
                    to,
                });
            }
        }
    }

    /// Lights the torch on `wall`, or puts it out if it burns: what changed, `None` with no torch the colony knows of there.
    pub fn light_torch(&mut self, wall: Pos) -> Option<TickReport> {
        if !self.known.contains(wall) {
            return None;
        }
        let from = self.world.block(wall);
        let torch = from.hung_torch()?;
        let to = from.with_torch(Some(Torch {
            lit: !torch.lit,
            ..torch
        }));
        self.truth.set_block(wall, to);
        self.world.set_block(wall, to);
        let mut report = TickReport::default();
        report.changed_blocks.push(BlockChange {
            pos: wall,
            from,
            to,
        });
        report.changed_chunks = self.chunks_to_remesh(&report);
        Some(report)
    }

    /// Whether a room's `task` is one of its stairs' that stands on, or is laid from, stones still to lay.
    pub(super) fn waits_for_a_step(&self) -> impl Fn(&Task) -> bool + use<> {
        let mut first: BTreeMap<OrderId, u16> = BTreeMap::new();
        for r in (self.tasks.iter())
            .filter(|t| t.kind.builds())
            .filter_map(|t| t.room)
        {
            let turn = first.entry(r.room).or_insert(r.turn);
            *turn = r.turn.min(*turn);
        }
        move |task| {
            (task.kind.builds() || task.kind.is_step())
                && (task.room).is_some_and(|r| first.get(&r.room).is_some_and(|&t| t < r.turn))
        }
    }
}
