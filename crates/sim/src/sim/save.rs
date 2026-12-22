//! Saves: the sim as JSON, and the checks a loaded save must pass.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{
    DigJob, DigStage, DwarfId, Job, OrderId, Priority, SLOW_SWING_TICKS, Sim, free_time, haul,
    items, needs, order_blocks,
};
use crate::path::{Pace, move_between};
use crate::world::{Pos, World};

/// 2: blocks are numbers with a shape (ramps), steps have a move kind. 3: orders and jobs have a
/// kind (dig, dig down, ramp up, ramp down). 4: several dwarves with a name; orders are tasks
/// with a priority, reserved by a dwarf's job. 5: what the colony has seen (`known`, a bitset)
/// beside the true world (`truth`). 6: free time (`free`: its setting, random stream, the
/// colony's start and the chats per pair; each dwarf's `doing`, left out when he has none). 7:
/// items (`items`, saved last: the loose ones, as `[[cell, kind], count]`, and the stockpile's
/// cells, as `[cell, [kind, count] or null]`, left out when there is none; a dwarf's job is a
/// dig job as before or a haul, `{kind, from, to, carrying, path}`). 8: trees to fell (an order
/// kind, `Fell`) and logs (an item kind, `Log`); nothing else changed, so a format 7 save is read
/// as it is. 9: needs (a dwarf's `needs`, left out when full; a job may be a meal or a sleep,
/// `{"Eat": {food, path, left}}` or `{"Sleep": {path, asleep}}`) and rations (an item kind,
/// `Ration`); nothing else changed, so formats 7 and 8 are read as they are (`READS_FORMATS`):
/// their dwarves have full gauges. Format 9 later added a task's kept hits (`progress`,
/// `[block, hits]`, left out when none), with no new number: a save without them reads as before.
/// So did a step's pace (`pace`, written only for `Hurry`): a step without it is a walk, and a
/// ramp down saved past its new end (it took `PLAIN_RAMP_DOWN_TICKS`) ends on the next tick.
/// 10: spiral stairs (a block shape, code `kind + 20`; an order kind, `Spiral`; two move kinds,
/// `StairUp` and `StairDown`) and the stairs remembered as one (`stairs`, before `items`, left
/// out when there is none). Nothing else changed, so formats 7 to 9 are read as they are: they
/// hold no stair block and no stair record (a helix of ramps ordered with the old spiral tool is
/// plain ramps and digs).
pub const SAVE_FORMAT: u32 = 10;
/// The older formats `load_json` still reads: every format 9 save is a format 10 save with no
/// spiral stair and no stair record; every format 8 save, also with full gauges, no meal or sleep
/// and no ration; every format 7 save, also with no tree ordered and no log.
pub const READS_FORMATS: [u32; 3] = [7, 8, 9];

#[derive(Serialize, Deserialize)]
struct SaveFile {
    format: u32,
    sim: Sim,
}

#[derive(Debug)]
pub enum LoadError {
    Json(serde_json::Error),
    UnsupportedFormat(u32),
    Inconsistent(&'static str),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Json(e) => write!(f, "invalid save: {e}"),
            LoadError::UnsupportedFormat(v) => {
                write!(
                    f,
                    "save format {v} is not supported (expected {SAVE_FORMAT}, or one of \
                     {READS_FORMATS:?})"
                )
            }
            LoadError::Inconsistent(what) => write!(f, "inconsistent save: {what}"),
        }
    }
}

impl std::error::Error for LoadError {}

impl Sim {
    pub fn save_json(&self) -> String {
        serde_json::to_string(&SaveFile {
            format: SAVE_FORMAT,
            sim: self.clone(),
        })
        .expect("sim state always serializes")
    }

    pub fn load_json(json: &str) -> Result<Sim, LoadError> {
        let save: SaveFile = serde_json::from_str(json).map_err(LoadError::Json)?;
        if save.format != SAVE_FORMAT && !READS_FORMATS.contains(&save.format) {
            return Err(LoadError::UnsupportedFormat(save.format));
        }
        let mut sim = save.sim;
        if !sim.truth.is_consistent() {
            return Err(LoadError::Inconsistent(
                "world size and blocks disagree, a ramp or a stair is unsupported, or an object \
                 is not alone on flat ground",
            ));
        }
        if !sim.known.fits(&sim.truth) {
            return Err(LoadError::Inconsistent("known blocks do not fit the world"));
        }
        sim.world = sim.known.masked(&sim.truth);
        check_dwarves(&sim).map_err(LoadError::Inconsistent)?;
        check_tasks(&sim).map_err(LoadError::Inconsistent)?;
        check_stairs(&sim).map_err(LoadError::Inconsistent)?;
        free_time::check_save(&sim).map_err(LoadError::Inconsistent)?;
        items::check_save(&sim).map_err(LoadError::Inconsistent)?;
        haul::check_save(&sim).map_err(LoadError::Inconsistent)?;
        needs::check_save(&sim).map_err(LoadError::Inconsistent)?;
        Ok(sim)
    }
}

/// The dwarves of a loaded save: at least one, in id order, each on known ground he can stand
/// on, no two at work on one cell, moves the world allows, hits in range.
fn check_dwarves(sim: &Sim) -> Result<(), &'static str> {
    if sim.dwarves.is_empty() {
        return Err("a colony with no dwarf");
    }
    if !sim.dwarves.iter().all(|d| sim.world.in_bounds(d.pos)) {
        return Err("dwarf outside the world");
    }
    // The views find a dwarf by his id as an index.
    if !(sim.dwarves.iter().enumerate()).all(|(i, d)| d.id == DwarfId(i as u32)) {
        return Err("a dwarf's id is not his place in the list");
    }
    // Where a dwarf stands, as the sim keeps it: blocks do not fall, nor does he.
    let ground =
        |p: Pos| sim.world.is_standable(p) && sim.known.contains(p) && sim.known.contains(p.down());
    // One stopped dwarf per cell (`stops`): a dwarf with no job may stand where another stops
    // (he steps aside when he can), two with one never do.
    let mut at_work = BTreeSet::new();
    for d in &sim.dwarves {
        if !ground(d.pos) {
            return Err("a dwarf not on known ground he can stand on (in rock, in the air)");
        }
        if d.step.is_none() && d.job.is_some() && !at_work.insert(d.pos) {
            return Err("two dwarves at work, eating or asleep, stopped on one cell");
        }
        if let Some(step) = &d.step {
            // An older save's walk is at `Pace::Plain`'s ticks: its ramp down took longer.
            let pace = match step.pace {
                Pace::Walk => Pace::Plain,
                pace => pace,
            };
            let allowed = move_between(&sim.world, d.pos, step.to) == Some(step.kind);
            if !allowed || !ground(step.to) || step.elapsed >= step.kind.ticks(pace) {
                return Err("a move under way the world does not allow, or past its end");
            }
        }
        if let Some(Job::Dig(DigJob {
            stage: DigStage::Digging { until_next, .. },
            ..
        })) = &d.job
            && !(1..=SLOW_SWING_TICKS).contains(until_next)
        {
            return Err("ticks to the next hit outside 1 to SLOW_SWING_TICKS");
        }
    }
    Ok(())
}

/// The tasks of a loaded save and the dig jobs on them: unique ids already given, valid
/// priorities, targets inside the world, each reserved once by a job that has its target and
/// kind, hits short of the block's last, kept by the task only while nobody digs it.
fn check_tasks(sim: &Sim) -> Result<(), &'static str> {
    let task_ids: BTreeSet<OrderId> = sim.tasks.iter().map(|t| t.id).collect();
    if task_ids.len() != sim.tasks.len() {
        return Err("two tasks with one id");
    }
    if task_ids.last().is_some_and(|id| id.0 >= sim.next_order) {
        return Err("a task id not given yet (the next order would take it again)");
    }
    if !(sim.tasks.iter()).all(|t| Priority::new(t.priority.level()).is_some()) {
        return Err("task priority outside 1 to 7");
    }
    if !sim.tasks.iter().all(|t| sim.world.in_bounds(t.target)) {
        return Err("a task's target outside the world");
    }
    for t in &sim.tasks {
        if let Some((block, hits)) = t.progress {
            let needed = super::hits_needed(&sim.world, block, t.kind);
            if !order_blocks(&sim.world, t.target, t.kind).contains(&block)
                || !needed.is_some_and(|n| (1..n).contains(&hits))
            {
                return Err("a task's kept hits not on its block, or not between 1 and its last");
            }
        }
    }
    let mut reserved = BTreeSet::new();
    for job in (sim.dwarves.iter()).filter_map(|d| d.job.as_ref().and_then(Job::dig)) {
        let task = sim.tasks.iter().find(|t| t.id == job.order);
        let Some(task) = task.filter(|_| reserved.insert(job.order)) else {
            return Err("a job without its task, or a task reserved twice");
        };
        // Its priority is the task's when he took it: the task's may have changed since.
        if (job.target, job.kind) != (task.target, task.kind)
            || Priority::new(job.priority.level()).is_none()
        {
            return Err(
                "a job off its task: another target or kind than the task's, or a priority \
                 outside 1 to 7",
            );
        }
        match &job.stage {
            DigStage::Walking { path } if !path.iter().all(|&p| sim.world.in_bounds(p)) => {
                return Err("a walk to work through a cell outside the world");
            }
            DigStage::Digging { hits, .. } => {
                let block = job.worked_block(&sim.world);
                let last = super::hits_needed(&sim.world, block, job.kind);
                if last.is_some_and(|n| *hits >= n) || task.progress.is_some() {
                    return Err(
                        "a dig with all the hits its block takes, or a task keeping hits while \
                         a dwarf digs it",
                    );
                }
            }
            DigStage::Walking { .. } => {}
        }
    }
    Ok(())
}

/// The stair records of a loaded save: unique ids, at least one cell each, no cell in two, and
/// each cell either built (a stair block for a spiral, a ramp for a straight stair) or the target
/// of a task that builds it.
fn check_stairs(sim: &Sim) -> Result<(), &'static str> {
    let ids: BTreeSet<u32> = sim.stairs.iter().map(|s| s.id).collect();
    let mut cells = BTreeSet::new();
    let valid = ids.len() == sim.stairs.len()
        && sim.stairs.iter().all(|s| {
            !s.cells.is_empty()
                && s.cells.iter().all(|&c| {
                    let built = if s.spiral {
                        sim.world.is_stair(c)
                    } else {
                        sim.world.ramp(c).is_some()
                    };
                    let queued = (sim.tasks.iter()).any(|t| t.target == c && s.takes(t.kind));
                    cells.insert(c) && (built || queued)
                })
        });
    if valid {
        Ok(())
    } else {
        Err(
            "a stair record with a repeated id, no cell, a cell in two, or a cell neither built nor ordered",
        )
    }
}

/// Stands in for `Sim::world` while a save is read; `load_json` rebuilds it.
pub(super) fn placeholder_world() -> World {
    World::new(Pos::new(1, 1, 1))
}
