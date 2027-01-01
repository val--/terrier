//! Digging: a dwarf's swings at his block, the block that goes or changes, the tree that falls, what it opens.

use super::caches::{ReachCache, Trapping};
use super::dwarf::{DigJob, DigStage};
use super::items::ItemKind;
use super::report::{BlockChange, Event, TickReport};
use super::tasks::{DigError, OrderKind, block_after, check_blocks, order_blocks, torch_side};
use super::{BUILD_HITS, DwarfId, FELL_HITS, LOGS_PER_TREE, OrderId, SMOOTH_HITS, Sim};
use crate::world::{Block, BlockKind, Pos, World};

/// Hits to take `block`, one of an order's blocks (`order_blocks`): its material's, or
/// `FELL_HITS` for a tree. `None` for a block no pickaxe takes.
pub(super) fn hits_needed(world: &World, block: Pos, kind: OrderKind) -> Option<u32> {
    match kind {
        OrderKind::Fell => Some(FELL_HITS),
        OrderKind::Smooth | OrderKind::SmoothFloor => Some(SMOOTH_HITS),
        OrderKind::Fill | OrderKind::TakeLadder => Some(BUILD_HITS),
        OrderKind::Build(_) | OrderKind::BuildWind(_) if world.is_air(block) => Some(BUILD_HITS),
        _ => world.get(block).dig_hits(),
    }
}

impl Sim {
    /// One tick of dwarf `i` digging. Every `swing_ticks` the pickaxe swings: the order is
    /// checked again (`holds_at_swing`); the last hit of a block is held while a dwarf stands on
    /// it, and fails the task when it would trap one (`change_traps`); then the hit lands. A
    /// block's last hit digs or carves it; the target's completes the order. `None` once the
    /// task is done, released or failed.
    pub(super) fn dig(
        &mut self,
        i: usize,
        mut job: DigJob,
        report: &mut TickReport,
    ) -> Option<DigJob> {
        let DigStage::Digging {
            mut hits,
            mut until_next,
            mut waiting,
        } = job.stage
        else {
            unreachable!("a digging job");
        };
        until_next -= 1;
        if until_next == 0 {
            let block = job.worked_block(&self.world);
            if !self.holds_at_swing(i, &job, report) {
                return None;
            }
            let felling = job.kind == OrderKind::Fell;
            let hits_needed = hits_needed(&self.world, block, job.kind)
                .expect("an order's blocks were checked diggable just now");
            let last = hits + 1 >= hits_needed;
            // A block smoothed stays under who stands on it.
            let smoothing = job.kind.is_smoothing();
            waiting = last && !smoothing && self.someone_on(block, i);
            if waiting {
                // Blocks and dwarves do not fall: hold the last hit until he is off.
                until_next = 1;
            } else {
                let to =
                    match job.kind {
                        OrderKind::Smooth => (self.world.block(block))
                            .with_smooth_sides(torch_side(&self.world, block, self.dwarves[i].pos)),
                        kind => block_after(&self.world, block, job.target, kind),
                    };
                // Felling changes no block: it only adds ground, and traps nobody. Nor does smoothing.
                if last && !felling && !smoothing && self.change_traps(block, to) {
                    if self.tried_again(job.order, DigError::WouldTrap) {
                        self.release(i, &job, report);
                    } else {
                        self.fail_job(i, &job, DigError::WouldTrap, report);
                    }
                    return None;
                }
                let dwarf = self.dwarves[i].id;
                hits += 1;
                until_next = self.swing_ticks(i);
                report.events.push(Event::DigHit {
                    order: job.order,
                    dwarf,
                    target: block,
                    hit: hits,
                    hits_needed,
                });
                if hits >= hits_needed {
                    if felling {
                        self.fell_tree(block, report);
                    } else {
                        self.change_block(block, to, (dwarf, job.order), report);
                    }
                    if block == job.target {
                        self.tasks.retain(|t| t.id != job.order);
                        report.events.push(Event::OrderCompleted {
                            order: job.order,
                            dwarf,
                            target: job.target,
                        });
                        return None;
                    }
                    // The headroom is clear; the ramp is carved next, from hit 1.
                    hits = 0;
                }
            }
        }
        job.stage = DigStage::Digging {
            hits,
            until_next,
            waiting,
        };
        Some(job)
    }

    /// The checks at each swing of dwarf `i` at his job. The first swing makes the order's blocks
    /// and the blocks around them known, as a finished dig does (later swings find nothing new):
    /// orders are checked on the world as known, where the unknown is rock, and a cavern the
    /// swing opens onto may change the verdict, so the order is then planned again, every rule of
    /// `check_order`. Then its blocks' own rules, which another dwarf's work may have broken since
    /// it was taken. False once the task is released or failed: a block is only ever dug or
    /// carved when its order holds on the world as it is around it.
    fn holds_at_swing(&mut self, i: usize, job: &DigJob, report: &mut TickReport) -> bool {
        let cause = (self.dwarves[i].id, job.order);
        let hidden_below = !self.known.contains(job.target.down());
        let mut found = false;
        for b in order_blocks(&self.world, job.target, job.kind) {
            found |= self.reveal_around(b, cause, report);
        }
        if found && self.plan_again(i, job, hidden_below, report).is_none() {
            return false;
        }
        if let Err(reason) = check_blocks(&self.world, job.target, job.kind) {
            self.fail_job(i, job, reason, report);
            return false;
        }
        true
    }

    /// Plans dwarf `i`'s job again, the world having changed: the new path, or `None` once the
    /// task is released (he can no longer reach it; another dwarf may) or failed (nobody can do
    /// it). `hidden_below`: the block under the target was unknown before this swing, so a
    /// missing support is a cavern found below.
    pub(super) fn plan_again(
        &mut self,
        i: usize,
        job: &DigJob,
        hidden_below: bool,
        report: &mut TickReport,
    ) -> Option<Vec<Pos>> {
        let reason = match self.plan_alone(i, job.target, job.kind) {
            Ok(path) => return Some(path),
            Err(e) if e == DigError::Unreachable || self.tried_again(job.order, e) => {
                self.release(i, job, report);
                return None;
            }
            Err(DigError::NoSupport) if hidden_below => DigError::CavernBelow,
            Err(reason) => reason,
        };
        self.fail_job(i, job, reason, report);
        None
    }

    /// Dwarf `i` gives `job` up: his task stays in the list, for whoever can do it.
    pub(super) fn release(&mut self, i: usize, job: &DigJob, report: &mut TickReport) {
        self.keep_progress(job);
        report.items_changed |= job.stone;
        self.lay_down(i, Some(job));
        report.events.push(Event::TaskReleased {
            order: job.order,
            dwarf: self.dwarves[i].id,
        });
    }

    /// A dwarf leaves `job`, his task, undone: the hits he landed on its block stay with the task
    /// (`Task::progress`), for whoever takes it next.
    pub(super) fn keep_progress(&mut self, job: &DigJob) {
        let DigStage::Digging { hits, .. } = job.stage else {
            return;
        };
        if hits == 0 {
            return;
        }
        let block = job.worked_block(&self.world);
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == job.order) {
            task.progress = Some((block, hits));
        }
    }

    /// Digs or carves `pos` (the dwarf's work, `cause`), then applies the reveal rule around it
    /// (`reveal_around`). A stockpile cell on it leaves the stockpile and items lying on it fall
    /// (`items_after_change`: only the cell above it can lose its ground, a ramp's own cell keeps
    /// the cube under it; haulers on their way to them follow), and rock leaves a stone at the
    /// digger's feet, or the nearest cell where it fits (`Items::landing`).
    pub(super) fn change_block(
        &mut self,
        pos: Pos,
        to: Block,
        cause: (DwarfId, OrderId),
        report: &mut TickReport,
    ) {
        let from = self.truth.block(pos);
        if from == to {
            return;
        }
        debug_assert!(
            self.known.contains(pos),
            "a dwarf works on known blocks only"
        );
        self.truth.set_block(pos, to);
        self.change_world(|w| w.set_block(pos, to));
        report.changed_blocks.push(BlockChange { pos, from, to });
        let revealed = report.revealed.len();
        self.reveal_around(pos, cause, report);
        let changed: Vec<Pos> = [pos]
            .into_iter()
            .chain(report.revealed[revealed..].iter().copied())
            .collect();
        self.update_reaches(&changed);
        let feet = self.dwarves[cause.0.0 as usize].pos;
        if from.kind() == BlockKind::Air || from.is_ladder() {
            // Laid, or a ladder taken down or walled up: its stone came off when it was carved.
            report.items_changed |= self.clear_cell(pos, feet);
            self.unhang_torches(pos, report);
            return;
        }
        if to.is_full() {
            return; // the block stays: nothing falls, no stone comes off it
        }
        report.items_changed |= self.items_after_change(pos);
        if let Some(kind) = ItemKind::from_dug(from.kind()) {
            self.items.drop_at(&self.world, feet, kind);
            report.items_changed = true;
        }
    }

    /// Fells the tree in cell `pos`: it is gone from the world, its trunk and crown with it (they
    /// are derived from it; the cell is ordinary ground of what is under it, a dwarf may stand
    /// there now) and `LOGS_PER_TREE` logs lie in the cell (or where they fit, `Items::landing`).
    /// No block changes, so nothing is revealed and no item falls.
    pub(super) fn fell_tree(&mut self, pos: Pos, report: &mut TickReport) {
        self.truth.remove_object(pos);
        self.change_world(|w| w.remove_object(pos));
        self.update_reaches(&[pos]);
        report.felled.push(pos);
        for _ in 0..LOGS_PER_TREE {
            self.items.drop_at(&self.world, pos, ItemKind::Log);
        }
        report.items_changed = true;
    }

    /// The reveal rule around `pos`, worked by a dwarf (`cause`; `Known::look_around`): what the
    /// colony sees for the first time is copied into `world`, and each unseen space it opens onto
    /// is a `CavernFound`. True when it found one: the only blocks seen for the first time that
    /// can change an order's verdict are open ones (a cube of dirt is judged as the rock it
    /// looked like), and an unknown open block is always part of a cavern.
    fn reveal_around(
        &mut self,
        pos: Pos,
        (dwarf, order): (DwarfId, OrderId),
        report: &mut TickReport,
    ) -> bool {
        let mut newly = Vec::new();
        let found = self.known.look_around(&self.truth, pos, &mut newly);
        for p in newly {
            let block = self.truth.block(p);
            if self.world.block(p) != block {
                self.change_world(|w| w.set_block(p, block));
                report.revealed.push(p);
            }
        }
        if found.is_empty() {
            return false;
        }
        self.reach_cache = ReachCache::default();
        self.trapping = Trapping::default();
        report
            .events
            .extend(found.into_iter().map(|(at, blocks)| Event::CavernFound {
                at,
                blocks,
                dwarf,
                order,
            }));
        true
    }
}
