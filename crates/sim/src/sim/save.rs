//! Saves: the sim as JSON, and the checks a loaded save must pass.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{
    DigJob, DigStage, DwarfId, Job, OrderId, Priority, SLOW_SWING_TICKS, Sim, free_time, haul,
    items, needs, order_blocks,
};
use crate::path::Pace;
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
pub const SAVE_FORMAT: u32 = 9;
/// The older formats `load_json` still reads: every format 8 save is a format 9 save with full
/// gauges, no meal or sleep and no ration; every format 7 save, also with no tree ordered and no
/// log.
pub const READS_FORMATS: [u32; 2] = [7, 8];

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
                "world size and blocks disagree, or a ramp is unsupported",
            ));
        }
        if !sim.known.fits(&sim.truth) {
            return Err(LoadError::Inconsistent("known blocks do not fit the world"));
        }
        sim.world = sim.known.masked(&sim.truth);
        check_dwarves(&sim).map_err(LoadError::Inconsistent)?;
        check_tasks(&sim).map_err(LoadError::Inconsistent)?;
        free_time::check_save(&sim).map_err(LoadError::Inconsistent)?;
        items::check_save(&sim).map_err(LoadError::Inconsistent)?;
        haul::check_save(&sim).map_err(LoadError::Inconsistent)?;
        needs::check_save(&sim).map_err(LoadError::Inconsistent)?;
        Ok(sim)
    }
}

/// The dwarves of a loaded save: inside the world, in id order, moves and hits in range.
fn check_dwarves(sim: &Sim) -> Result<(), &'static str> {
    if !sim.dwarves.iter().all(|d| sim.world.in_bounds(d.pos)) {
        return Err("dwarf outside the world");
    }
    // The views find a dwarf by his id as an index.
    if !(sim.dwarves.iter().enumerate()).all(|(i, d)| d.id == DwarfId(i as u32)) {
        return Err("a dwarf's id is not his place in the list");
    }
    for d in &sim.dwarves {
        if let Some(step) = &d.step {
            let (dx, dz) = (step.to.x - d.pos.x, step.to.z - d.pos.z);
            let next = dx.abs() + dz.abs() == 1 && (step.to.y - d.pos.y).abs() <= 1;
            // An older save's walk is at `Pace::Plain`'s ticks: its ramp down took longer.
            let pace = match step.pace {
                Pace::Walk => Pace::Plain,
                pace => pace,
            };
            if !next || !sim.world.in_bounds(step.to) || step.elapsed >= step.kind.ticks(pace) {
                return Err("a move under way to a cell not next to the dwarf, or past its end");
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

/// The tasks of a loaded save: unique ids already given, valid priorities, each reserved once.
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
        if !task_ids.contains(&job.order) || !reserved.insert(job.order) {
            return Err("a job without its task, or a task reserved twice");
        }
    }
    Ok(())
}

/// Stands in for `Sim::world` while a save is read; `load_json` rebuilds it.
pub(super) fn placeholder_world() -> World {
    World::new(Pos::new(1, 1, 1))
}
