//! Saves: the sim as JSON, and the checks a loaded save must pass.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{DIG_HIT_TICKS, DigJob, DigStage, DwarfId, OrderId, Priority, Sim, free_time};
use crate::world::{Pos, World};

/// 2: blocks are numbers with a shape (ramps), steps have a move kind. 3: orders and jobs have a
/// kind (dig, dig down, ramp up, ramp down). 4: several dwarves with a name; orders are tasks
/// with a priority, reserved by a dwarf's job. 5: what the colony has seen (`known`, a bitset)
/// beside the true world (`truth`). 6: free time (`free`: its setting, random stream, the
/// colony's start and the chats per pair; each dwarf's `doing`, left out when he has none).
pub const SAVE_FORMAT: u32 = 6;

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
                    "save format {v} is not supported (expected {SAVE_FORMAT})"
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
        if save.format != SAVE_FORMAT {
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
        if !sim.dwarves.iter().all(|d| sim.world.in_bounds(d.pos)) {
            return Err(LoadError::Inconsistent("dwarf outside the world"));
        }
        // The views find a dwarf by his id as an index.
        if !(sim.dwarves.iter().enumerate()).all(|(i, d)| d.id == DwarfId(i as u32)) {
            return Err(LoadError::Inconsistent(
                "a dwarf's id is not his place in the list",
            ));
        }
        for d in &sim.dwarves {
            if let Some(step) = &d.step {
                let (dx, dz) = (step.to.x - d.pos.x, step.to.z - d.pos.z);
                let next = dx.abs() + dz.abs() == 1 && (step.to.y - d.pos.y).abs() <= 1;
                if !next || !sim.world.in_bounds(step.to) || step.elapsed >= step.kind.ticks() {
                    return Err(LoadError::Inconsistent(
                        "a move under way to a cell not next to the dwarf, or past its end",
                    ));
                }
            }
            if let Some(DigJob {
                stage: DigStage::Digging { until_next, .. },
                ..
            }) = &d.job
                && !(1..=DIG_HIT_TICKS).contains(until_next)
            {
                return Err(LoadError::Inconsistent(
                    "ticks to the next hit outside 1 to DIG_HIT_TICKS",
                ));
            }
        }
        let task_ids: BTreeSet<OrderId> = sim.tasks.iter().map(|t| t.id).collect();
        if task_ids.len() != sim.tasks.len() {
            return Err(LoadError::Inconsistent("two tasks with one id"));
        }
        if task_ids.last().is_some_and(|id| id.0 >= sim.next_order) {
            return Err(LoadError::Inconsistent(
                "a task id not given yet (the next order would take it again)",
            ));
        }
        if !(sim.tasks.iter()).all(|t| Priority::new(t.priority.level()).is_some()) {
            return Err(LoadError::Inconsistent("task priority outside 1 to 7"));
        }
        let mut reserved = BTreeSet::new();
        for job in sim.dwarves.iter().filter_map(|d| d.job.as_ref()) {
            if !task_ids.contains(&job.order) || !reserved.insert(job.order) {
                return Err(LoadError::Inconsistent(
                    "a job without its task, or a task reserved twice",
                ));
            }
        }
        free_time::check_save(&sim).map_err(LoadError::Inconsistent)?;
        Ok(sim)
    }
}

/// Stands in for `Sim::world` while a save is read; `load_json` rebuilds it.
pub(super) fn placeholder_world() -> World {
    World::new(Pos::new(1, 1, 1))
}
