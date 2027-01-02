//! Saves: the sim as JSON, and the checks a loaded save must pass.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{
    DigJob, DigStage, DwarfId, Job, Kept, OrderId, OrderKind, Priority, SLOW_SWING_TICKS, Sim,
    berries, free_time, haul, items, ladder_wall_for, needs, order_blocks, walked,
};
use crate::path::{Pace, move_between};
use crate::world::{Block, Pos, World};

/// 2: blocks are numbers with a shape (ramps), steps have a move kind. 3: orders and jobs have a
/// kind (dig, dig down, ramp up, ramp down). 4: several dwarves with a name; orders are tasks
/// with a priority, reserved by a dwarf's job. 5: what the colony has seen (`known`, a bitset)
/// beside the true world (`truth`). 6: free time (`free`: its setting, random stream, the
/// colony's start and the chats per pair; each dwarf's `doing`, left out when he has none). 7:
/// items (`items`, saved last: the loose ones, as `[[cell, kind], count]`, and the stockpile's
/// cells, as `[cell, [kind, count] or null]`, left out when there is none; a dwarf's job is a
/// dig job as before or a haul, `{kind, from, to, carrying, path}`). 8: trees to fell (an order
/// kind, `Fell`) and logs (an item kind, `Log`); nothing else changed, so a format 7 save is read
/// as a format 8 one. 9: needs (a dwarf's `needs`, left out when full; a job may be a meal or a sleep,
/// `{"Eat": {food, path, left}}` or `{"Sleep": {path, asleep}}`) and rations (an item kind,
/// `Ration`); nothing else changed, so formats 7 and 8 are read as they are but for the starting food (`READS_FORMATS`):
/// their dwarves have full gauges, and get the food a new colony starts with (`give_start_food`). Format 9 later added a task's kept hits (`progress`,
/// `[block, hits]`, left out when none), with no new number: a save without them reads as before.
/// So did a step's pace (`pace`, written only for `Hurry`): a step without it is a walk, and a
/// ramp down saved past its new end (it took `PLAIN_RAMP_DOWN_TICKS`) ends on the next tick.
/// 10: ladders (a block shape, code `kind + 20`; an order kind, saved as `Spiral`; two move
/// kinds, saved as `StairUp` and `StairDown`: the names of their first lot). Nothing else
/// changed, so formats 7 to 9 are read as before it: they hold no ladder block (a helix of ramps
/// ordered with the old spiral tool is plain ramps and digs). The first format 10 saves also
/// listed the stairs given with the stair tools of then (`stairs`, before `items`); a ladder is
/// now read from its blocks (`Sim::ladder_at`), and that list is ignored on load: a straight
/// stair's ramps there are plain ramps. 11: a ladder's wall (the side its ladder stands against),
/// fixed when it is ordered: a ladder block's code is `kind + 4 * (5 + wall)`, a ladder order is
/// `{"Ladder": wall}`. Nothing else changed. A format 10 save's ladders had no wall (the view read
/// one from the blocks around them each time): each gets on load the one `ladder_wall_for` gives
/// its levels, built and ordered, on the world as the colony knows it (`wall_old_ladders`).
/// 12: smooth walls (a block shape, codes `kind + 36` and, with a
/// torch, `kind + 4 * (10 + side)`; an order kind, `Smooth`). Nothing else
/// changed: a format 11 save holds none, and is read as it is. 13: smooth floors (codes `kind + 56`, and
/// `kind + 4 * 15` on for a block whose sides are smooth too; an order kind, `SmoothFloor`), the same way.
/// 14: a room's stairs (codes `kind + 4 * (20 + rise)`; an order kind, `Step`), the same way.
/// 15: what is left of a room's ceiling dug from its floor (an order kind, `BringDown`), the same way.
/// 16: stones laid and ladders taken down (order kinds `Fill`, `Build` and `TakeLadder`; a dig job's stage, `Fetching`, and its
/// `stone`, left out when he carries none; the rooms being dug, `rooms`, left out when there is none), the same way.
/// 17: spiral staircases of a piece (codes `kind + 4 * (24 + way)`, and `28 + way` for the upper half of a level; order kinds `Wind` and
/// `BuildWind`), the same way: the spirals of before, flights round a pillar of rock, stay as they are.
/// 18: torches put out (codes `kind + 4 * (32 + side)`, and `36 + side` over a smooth top), the same way.
/// 19: berries (the bushes picked, `bushes`, left out when there is none; a job may be `{"Pick": {bush, path, left}}` or
/// `{"Bring": {to, path}}`), the same way.
pub const SAVE_FORMAT: u32 = 19;
/// The older formats `load_json` still reads: every format 18 save is a format 19 save whose bushes all bear; every format 17 save is a format 18 save whose torches all burn; every format 16 save is a format 17 save with no such staircase; every format 15 save is a format 16 save with no such order; every format 14 save is a format 15 save with no such order; every format 13 save is a format 14 save with no stairs; every format 12 save is a format 13 save with no smooth floor;
/// every format 11 save is a format 12 save with no smooth
/// wall; every format 10 save is a format 11 save whose
/// ladders get their wall on load; every format 9 save, also with no ladder block; every format 8
/// save, also with full gauges, no meal or sleep and no ration (the starting food is put down on load); every format 7 save, also with no
/// tree ordered and no log.
const READS_FORMATS: [u32; 12] = [7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18];

#[derive(Deserialize)]
struct SaveFile {
    format: u32,
    sim: Sim,
}

/// A `SaveFile` as it is written, its sim borrowed.
#[derive(Serialize)]
struct SaveRef<'a> {
    format: u32,
    sim: &'a Sim,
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
        serde_json::to_string(&SaveRef {
            format: SAVE_FORMAT,
            sim: self,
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
                "world size and blocks disagree, a ramp or a ladder is unsupported, or an object \
                 is not alone on flat ground",
            ));
        }
        if !sim.known.fits(&sim.truth) {
            return Err(LoadError::Inconsistent("known blocks do not fit the world"));
        }
        sim.world = Kept::new(sim.known.masked(&sim.truth));
        if save.format == 10 {
            wall_old_ladders(&mut sim);
        }
        check_dwarves(&sim).map_err(LoadError::Inconsistent)?;
        check_tasks(&sim).map_err(LoadError::Inconsistent)?;
        free_time::check_save(&sim).map_err(LoadError::Inconsistent)?;
        items::check_save(&sim).map_err(LoadError::Inconsistent)?;
        haul::check_save(&sim).map_err(LoadError::Inconsistent)?;
        needs::check_save(&sim).map_err(LoadError::Inconsistent)?;
        berries::check_save(&sim).map_err(LoadError::Inconsistent)?;
        if save.format < 9 {
            give_start_food(&mut sim);
        }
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
            if !allowed
                || !ground(step.to)
                || step.elapsed >= step.kind.ticks(pace)
                || step.wait > super::pace::MOST_WAIT
            {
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
    for t in sim.tasks.iter() {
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
    for job in (sim.dwarves.iter()).filter_map(|d| d.dig_job()) {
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
        let fetches = matches!(job.stage, DigStage::Fetching { .. });
        if job.stone != (job.kind.builds() && !fetches) || (fetches && !job.kind.builds()) {
            return Err("a stone to lay with no order for it, or an order with no stone");
        }
        match &job.stage {
            DigStage::Fetching { from, path } => {
                if !path.iter().chain([from]).all(|&p| sim.world.in_bounds(p)) {
                    return Err("a stone to fetch in or through a cell outside the world");
                }
                if sim.stones_at(*from) < sim.fetching(*from, super::ItemKind::Stone) {
                    return Err("dwarves on their way to more stones than lie there");
                }
            }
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

/// A format 10 save's ladders, read against `Dir::PlusX` (their blocks and orders held no wall):
/// each ladder, the column of ladder blocks and ladder orders it is (`Sim::ladder_at`), stands
/// against the wall `ladder_wall_for` gives its levels on the world as the colony knows it, its
/// blocks (true and seen), its orders and the jobs on them alike. The same save always gives the
/// same walls.
fn wall_old_ladders(sim: &mut Sim) {
    let size = sim.truth.size();
    let mut left: BTreeSet<Pos> = (0..size.y)
        .flat_map(|y| (0..size.z).flat_map(move |z| (0..size.x).map(move |x| Pos::new(x, y, z))))
        .filter(|&p| sim.truth.is_ladder(p))
        .chain(
            sim.tasks
                .iter()
                .filter(|t| t.kind.is_ladder())
                .map(|t| t.target),
        )
        .collect();
    while let Some(start) = left.pop_first() {
        let column = sim.ladder_at(start).unwrap_or_else(|| vec![start]);
        let wall = ladder_wall_for(&sim.world, &column);
        for &p in &column {
            left.remove(&p);
            for world in [&mut *sim.truth, &mut *sim.world] {
                if world.is_ladder(p) {
                    world.set_block(p, Block::ladder(world.get(p), wall));
                }
            }
        }
        let wall_of = |kind: &mut OrderKind, target: Pos| {
            if kind.is_ladder() && column.contains(&target) {
                *kind = OrderKind::Ladder(wall);
            }
        };
        for t in sim.tasks.iter_mut() {
            wall_of(&mut t.kind, t.target);
        }
        for d in &mut sim.dwarves {
            if let Some(Job::Dig(job)) = &mut d.job {
                wall_of(&mut job.kind, job.target);
            }
        }
    }
}

/// A colony saved before needs came (format 9) has no ration: it gets the food a
/// new one of as many dwarves starts with, laid out the same way around where it arrived, or
/// around its first dwarf when nobody can walk there any more.
fn give_start_food(sim: &mut Sim) {
    let home = sim.free.home();
    let at = if walked(&sim.reaches(), home) {
        home
    } else {
        sim.dwarves[0].pos
    };
    sim.place_start_food(at, sim.dwarves.len());
}

/// Stands in for `Sim::world` while a save is read; `load_json` rebuilds it.
pub(super) fn placeholder_world() -> Kept<World> {
    Kept::new(World::new(Pos::new(1, 1, 1)))
}
