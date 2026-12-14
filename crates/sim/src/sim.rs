//! The simulation: world + dwarves + the colony's task list, advanced one fixed tick at a time.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::known::Known;
use crate::path::{
    MoveKind, PathSearch, Reach, feet_position, move_between, moves, standing_position,
};
use crate::world::{Block, ChunkPos, Dir, HORIZONTAL, Pos, World};
use crate::worldgen::{DEFAULT_SIZE, Rng, generate};

pub const TICKS_PER_SECOND: u32 = 10;
/// Ticks between two pickaxe hits; the hit lands at the end of the interval.
pub const DIG_HIT_TICKS: u32 = 6;
/// Dwarves in a new game.
pub const START_DWARVES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DwarfId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OrderId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Idle,
    Walking,
    Digging,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Step {
    to: Pos,
    kind: MoveKind,
    elapsed: u32,
}

/// A move in progress: from the dwarf's cell to the next, `elapsed` of `kind.ticks()` ticks done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Movement {
    pub kind: MoveKind,
    pub from: Pos,
    pub to: Pos,
    pub elapsed: u32,
}

impl Movement {
    /// Fraction done, 0 when it starts, 1 when it ends.
    pub fn progress(&self) -> f32 {
        self.elapsed as f32 / self.kind.ticks() as f32
    }

    /// Feet position `extra_ticks` (fractional) after now, clamped to the move's end.
    pub fn feet_at(&self, world: &World, extra_ticks: f32) -> [f32; 3] {
        let t = (self.elapsed as f32 + extra_ticks) / self.kind.ticks() as f32;
        feet_position(world, self.from, self.to, self.kind, t)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum DigStage {
    Walking {
        path: VecDeque<Pos>,
    },
    /// `waiting`: the last hit is held because a dwarf stands on the block (see `update_dwarf`).
    Digging {
        hits: u32,
        until_next: u32,
        waiting: bool,
    },
}

/// The task a dwarf has reserved and his progress on it. `target` and `kind` are the task's;
/// `priority` and `distance` are why he took it (the task's priority then, and how far it was).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct DigJob {
    order: OrderId,
    target: Pos,
    kind: OrderKind,
    priority: Priority,
    distance: u32,
    stage: DigStage,
}

impl DigJob {
    /// The block the pickaxe works on now: a ramp order first clears the block above its target
    /// (headroom), then carves the target.
    fn worked_block(&self, world: &World) -> Pos {
        if self.kind.ramp().is_some() && world.get(self.target.up()).is_solid() {
            self.target.up()
        } else {
            self.target
        }
    }
}

/// Why an idle dwarf is idle (last assignment), or that he steps off a block to be dug.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Idle {
    #[default]
    NoTask,
    NoneReachable,
    StepAside,
}

/// What a dwarf does and why, for a "why" panel: plain data; `Display` gives the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No free task.
    NoTask,
    /// Free tasks wait, but he has no free spot to work any of them from.
    NoneReachable,
    /// Steps off a block a task changes, so its digger does not wait on him.
    StepAside,
    /// Walks to or works on the task he took: the most urgent he could, then the nearest.
    Task {
        order: OrderId,
        priority: Priority,
        distance: u32,
        digging: bool,
    },
    /// The block's last hit is held: a dwarf stands on it.
    Waiting { order: OrderId },
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Why::NoTask => f.write_str("inactif : aucune tâche"),
            Why::NoneReachable => f.write_str("inactif : aucune tâche accessible"),
            Why::StepAside => f.write_str("s'écarte d'un bloc à creuser"),
            Why::Task {
                priority,
                distance,
                digging,
                ..
            } => write!(
                f,
                "{} (priorité {}, la plus proche : {distance} blocs)",
                if digging { "creuse" } else { "va creuser" },
                priority.level()
            ),
            Why::Waiting { .. } => f.write_str("attend qu'un nain s'écarte du bloc"),
        }
    }
}

/// One dwarf: everything about him lives here, so he can later leave one game for another (his
/// job is the one part tied to this colony). Needs, mood and thoughts will be fields next to
/// `job`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dwarf {
    pub id: DwarfId,
    pub name: String,
    /// Cell the dwarf stands in (feet in this cell, on the block below).
    pub pos: Pos,
    step: Option<Step>,
    job: Option<DigJob>,
    idle: Idle,
}

impl Dwarf {
    pub fn activity(&self) -> Activity {
        match &self.job {
            None if self.step.is_some() => Activity::Walking,
            None => Activity::Idle,
            Some(DigJob {
                stage: DigStage::Walking { .. },
                ..
            }) => Activity::Walking,
            Some(DigJob {
                stage: DigStage::Digging { .. },
                ..
            }) => Activity::Digging,
        }
    }

    /// Ticks until the next pickaxe hit lands, from 1 to `DIG_HIT_TICKS`, while digging; the view
    /// times its swing on it.
    pub fn ticks_to_next_hit(&self) -> Option<u32> {
        match &self.job {
            Some(DigJob {
                stage: DigStage::Digging { until_next, .. },
                ..
            }) => Some(*until_next),
            _ => None,
        }
    }

    /// What he does now and why.
    pub fn why(&self) -> Why {
        let Some(job) = &self.job else {
            return match self.idle {
                Idle::NoTask => Why::NoTask,
                Idle::NoneReachable => Why::NoneReachable,
                Idle::StepAside => Why::StepAside,
            };
        };
        match job.stage {
            DigStage::Digging { waiting: true, .. } => Why::Waiting { order: job.order },
            ref stage => Why::Task {
                order: job.order,
                priority: job.priority,
                distance: job.distance,
                digging: matches!(stage, DigStage::Digging { .. }),
            },
        }
    }

    /// Block being worked on (walked to or dug), if any.
    pub fn job_target(&self) -> Option<Pos> {
        self.job.as_ref().map(|j| j.target)
    }

    /// The move under way, if any.
    pub fn movement(&self) -> Option<Movement> {
        self.step.as_ref().map(|s| Movement {
            kind: s.kind,
            from: self.pos,
            to: s.to,
            elapsed: s.elapsed,
        })
    }

    /// Feet position in world units: the cell centre on its floor or slope, or along the move
    /// under way (see `path::feet_position`).
    pub fn visual_pos(&self, world: &World) -> [f32; 3] {
        match self.movement() {
            Some(m) => m.feet_at(world, 0.0),
            None => standing_position(world, self.pos),
        }
    }
}

/// What an order does to its target block. Every kind is dug with the pickaxe from a cell a dwarf
/// can walk to, hit by hit, each block taking its material's hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OrderKind {
    /// Removes the block, from a cell next to it where it is at floor, foot or head level.
    Dig,
    /// The same, for a floor block only (open air above it): a hole or a channel. A dwarf digs it
    /// from a neighbouring cell, never from the cell on it (blocks and dwarves do not fall).
    DigDown,
    /// Turns a block at a dwarf's foot level into a ramp of its material (`BlockKind::cut_into`:
    /// grass gives dirt) rising towards the direction, away from him: he works from its low end,
    /// on the same level (or from a ramp leading up to it), and walks up it afterwards. The block
    /// above it is dug out first (headroom), as part of the same order.
    RampUp(Dir),
    /// Turns a block at a dwarf's floor level into a ramp of its material (`cut_into`) rising
    /// towards the direction, towards him: he works from its high end, one level up (or from a
    /// ramp leading down to it), and walks down it afterwards. The block above it is dug out
    /// first.
    RampDown(Dir),
}

impl OrderKind {
    /// The direction the ramp the order carves rises towards, `None` for digs.
    pub const fn ramp(self) -> Option<Dir> {
        match self {
            OrderKind::RampUp(d) | OrderKind::RampDown(d) => Some(d),
            OrderKind::Dig | OrderKind::DigDown => None,
        }
    }
}

/// How urgent a task is: 1 (most) to 7 (least), Dwarf Fortress's scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Priority(u8);

impl Priority {
    pub const MOST: Priority = Priority(1);
    pub const LEAST: Priority = Priority(7);
    /// New orders get it.
    pub const DEFAULT: Priority = Priority(4);

    /// `None` outside 1 to 7.
    pub const fn new(level: u8) -> Option<Self> {
        if level >= Self::MOST.0 && level <= Self::LEAST.0 {
            Some(Self(level))
        } else {
            None
        }
    }

    pub const fn level(self) -> u8 {
        self.0
    }
}

/// An order in the colony's task list, from when it is given until it is done or fails. A dwarf
/// reserves it by taking it as his job (`Sim::reserved_by`); at most one dwarf has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: OrderId,
    pub target: Pos,
    pub kind: OrderKind,
    pub priority: Priority,
}

/// Why a dig order is refused (when given) or abandoned (when started).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DigError {
    OutOfBounds,
    NotSolid,
    /// The bottom layer (y = 0) is bedrock.
    Undiggable,
    /// A tree or boulder rests on the block.
    SupportsObject,
    /// A ramp rests on the block: dig the ramp first.
    SupportsRamp,
    AlreadyOrdered,
    /// No dwarf can reach a cell next to the block (when taking a task: this dwarf cannot).
    Unreachable,
    /// Ramp orders: the block is a ramp already.
    AlreadyRamp,
    /// Ramp orders: no cube under the block for the ramp to rest on.
    NoSupport,
    /// Ramp orders: the block above (dug out for headroom) carries a tree, a boulder or a ramp.
    HeadroomBlocked,
    /// Dig down: the block has no open air above it.
    NotFloor,
    /// Ramp orders: no dwarf can stand at the end of the ramp it is carved from (the low end
    /// for a ramp up, the high end for a ramp down).
    NoRampSide,
    /// The order would cut a dwarf off from ground he can walk to now (see `Sim::check_order`).
    WouldTrap,
}

impl fmt::Display for DigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DigError::OutOfBounds => "outside the world",
            DigError::NotSolid => "nothing to dig there",
            DigError::Undiggable => "bedrock cannot be dug",
            DigError::SupportsObject => "something rests on this block",
            DigError::SupportsRamp => "a ramp rests on this block",
            DigError::AlreadyOrdered => "already ordered",
            DigError::Unreachable => "no dwarf can reach it",
            DigError::AlreadyRamp => "it is a ramp already",
            DigError::NoSupport => "a ramp needs a solid block under it",
            DigError::HeadroomBlocked => "something rests on the block above it",
            DigError::NotFloor => "dig down takes a floor block, with open air above",
            DigError::NoRampSide => "no dwarf can stand at the end it is carved from",
            DigError::WouldTrap => "a dwarf would be cut off from ground he can reach now",
        })
    }
}

impl std::error::Error for DigError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// A dwarf took (reserved) the task.
    OrderStarted { order: OrderId, dwarf: DwarfId },
    /// The dwarf can no longer reach the task he took: it is free again, for him or another.
    TaskReleased { order: OrderId, dwarf: DwarfId },
    /// A pickaxe hit landed this tick. `hit` counts from 1 to `hits_needed`.
    DigHit {
        order: OrderId,
        dwarf: DwarfId,
        target: Pos,
        hit: u32,
        hits_needed: u32,
    },
    OrderCompleted {
        order: OrderId,
        dwarf: DwarfId,
        target: Pos,
    },
    OrderFailed {
        order: OrderId,
        target: Pos,
        reason: DigError,
    },
    /// A dig opened onto space nobody had seen, a cavern: it and the blocks around it are known
    /// now (see `known`). `at` is its block next to the dug one, `blocks` its open blocks; the
    /// dwarf and his order are the cause.
    CavernFound {
        at: Pos,
        blocks: u32,
        dwarf: DwarfId,
        order: OrderId,
    },
}

/// A block that changed: dug out (to air) or carved (a cube to a ramp of the same material).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockChange {
    pub pos: Pos,
    pub from: Block,
    pub to: Block,
}

/// What one tick changed, so the view can update coarsely.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickReport {
    pub tick: u64,
    pub events: Vec<Event>,
    pub changed_blocks: Vec<BlockChange>,
    /// Blocks seen for the first time that look different now (unknown blocks look like rock):
    /// a cavern and its walls when one is found.
    pub revealed: Vec<Pos>,
    /// Chunks whose mesh must be rebuilt: the changed and revealed blocks' chunks and any chunk touching them
    /// (face culling and corner shading look one block across chunk borders). Sorted, unique.
    pub changed_chunks: Vec<ChunkPos>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sim {
    seed: u64,
    tick: u64,
    /// The world as it is, unseen parts included.
    truth: World,
    /// Which blocks of `truth` the colony has seen.
    known: Known,
    /// The world as the colony knows it (`Known::masked`): every unknown block is rock. Dwarves
    /// plan on it and the views draw it. Not saved: `load_json` rebuilds it.
    #[serde(skip, default = "placeholder_world")]
    world: World,
    dwarves: Vec<Dwarf>,
    /// Every task not done or failed yet, reserved or not, oldest first.
    tasks: Vec<Task>,
    next_order: u64,
    /// `reaches()` as assignment last used it, kept while it holds (`reaches_hold`); dropped when
    /// the world changes. Not saved.
    #[serde(skip)]
    reach_cache: ReachCache,
}

/// A cached `Sim::reaches()`: derived state, so two sims that differ only in it are equal.
#[derive(Clone, Debug, Default)]
struct ReachCache(Option<Vec<Reach>>);

impl PartialEq for ReachCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// What `plan` reuses from one call to the next within one assignment pass (or one re-plan),
/// where neither the world, the dwarves' cells nor the task list change, except for tasks that
/// fail.
struct Planning {
    /// A copy of the world: orders are done on it for a check, then undone.
    scratch: World,
    /// By task target (no two tasks share one): why its blocks refuse it (`check_blocks`), or
    /// whether it has `order_spots`, and those not on a block a task changes. Redone when a
    /// task fails.
    spots: BTreeMap<Pos, Result<(bool, Vec<Pos>), DigError>>,
    /// `Sim::designated_blocks`, for `spots`.
    designated: BTreeSet<Pos>,
    /// The blocks the orders of the last trap check that passed change, and what they become
    /// (`changes`): the world with them done traps nobody.
    safe: Option<BTreeMap<Pos, Block>>,
    path: PathSearch,
}

impl Planning {
    fn new(sim: &Sim) -> Self {
        Self {
            designated: sim.designated_blocks().collect(),
            scratch: sim.world.clone(),
            spots: BTreeMap::new(),
            safe: None,
            path: PathSearch::default(),
        }
    }

    /// Why the order's blocks refuse it (`check_blocks`), or whether it has `order_spots`, and
    /// those free: not on a block a task changes, nor on top of one (he would stand on it while
    /// it is dug).
    fn spots(
        &mut self,
        world: &World,
        target: Pos,
        kind: OrderKind,
    ) -> Result<(bool, &[Pos]), DigError> {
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
            let free = (spots.iter().copied())
                .filter(|q| !designated.contains(q) && !designated.contains(&q.down()))
                .collect();
            Ok((!spots.is_empty(), free))
        });
        match spots {
            Ok((any, free)) => Ok((*any, free)),
            Err(e) => Err(*e),
        }
    }

    /// After a task failed: its blocks are free again.
    fn task_failed(&mut self, sim: &Sim) {
        self.designated = sim.designated_blocks().collect();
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

/// 2: blocks are numbers with a shape (ramps), steps have a move kind. 3: orders and jobs have a
/// kind (dig, dig down, ramp up, ramp down). 4: several dwarves with a name; orders are tasks
/// with a priority, reserved by a dwarf's job. 5: what the colony has seen (`known`, a bitset)
/// beside the true world (`truth`).
pub const SAVE_FORMAT: u32 = 5;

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
    /// A generated mountainside with `START_DWARVES` dwarves around its spawn point.
    pub fn new(seed: u64) -> Self {
        Self::with_dwarves(seed, START_DWARVES)
    }

    /// A generated mountainside with `count` dwarves (at least one) on the cells nearest its
    /// spawn point.
    pub fn with_dwarves(seed: u64, count: usize) -> Self {
        assert!(count > 0, "a colony needs a dwarf");
        let generated = generate(seed, DEFAULT_SIZE);
        let spawns = nearest_cells(&generated.world, generated.spawn, count);
        Self::with_world(seed, generated.world, &spawns)
    }

    /// A sim over a hand-built world (tests, scenarios), one dwarf per spawn, named from the seed.
    /// The colony knows what `Known::at_start` gives. Panics on a non-standable spawn.
    pub fn with_world(seed: u64, world: World, spawns: &[Pos]) -> Self {
        let first_name = (Rng::new(seed ^ NAME_SALT).next_u64() % NAMES.len() as u64) as usize;
        let dwarves = spawns
            .iter()
            .enumerate()
            .map(|(i, &pos)| {
                assert!(
                    world.is_standable(pos),
                    "dwarf spawn {pos:?} is not standable"
                );
                let name = NAMES[(first_name + i) % NAMES.len()];
                Dwarf {
                    id: DwarfId(i as u32),
                    name: match i / NAMES.len() {
                        0 => name.to_owned(),
                        round => format!("{name} {}", round + 1),
                    },
                    pos,
                    step: None,
                    job: None,
                    idle: Idle::NoTask,
                }
            })
            .collect();
        let known = Known::at_start(&world, spawns);
        Self {
            seed,
            tick: 0,
            world: known.masked(&world),
            truth: world,
            known,
            dwarves,
            tasks: Vec::new(),
            next_order: 0,
            reach_cache: ReachCache::default(),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn tick_count(&self) -> u64 {
        self.tick
    }

    /// The world as the colony knows it: unknown blocks are rock.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Which blocks the colony has seen.
    pub fn known(&self) -> &Known {
        &self.known
    }

    pub fn dwarves(&self) -> &[Dwarf] {
        &self.dwarves
    }

    /// The task list: every order not done or failed yet, reserved or not, oldest first.
    pub fn tasks(&self) -> &[Task] {
        &self.tasks
    }

    /// The dwarf who took the task, if any.
    pub fn reserved_by(&self, order: OrderId) -> Option<DwarfId> {
        self.dwarves
            .iter()
            .find(|d| d.job.as_ref().is_some_and(|j| j.order == order))
            .map(|d| d.id)
    }

    /// Sets a task's priority; false when there is no such task (done or failed). A dwarf who
    /// took it keeps it.
    pub fn set_priority(&mut self, order: OrderId, priority: Priority) -> bool {
        match self.tasks.iter_mut().find(|t| t.id == order) {
            Some(task) => {
                task.priority = priority;
                true
            }
            None => false,
        }
    }

    /// Every block a task will change, reserved or not, with the direction of the ramp it
    /// becomes (`None` when it is dug out): a ramp order's target, and the block above it while
    /// that is solid.
    pub fn designations(&self) -> impl Iterator<Item = (Pos, Option<Dir>)> + '_ {
        self.tasks.iter().flat_map(move |t| {
            order_blocks(&self.world, t.target, t.kind)
                .into_iter()
                .map(move |p| (p, if p == t.target { t.kind.ramp() } else { None }))
        })
    }

    /// Every block with a task, reserved or not.
    pub fn designated_blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        self.designations().map(|(p, _)| p)
    }

    /// Checks a dig order without giving it.
    pub fn check_dig(&self, target: Pos) -> Result<(), DigError> {
        self.check_order(target, OrderKind::Dig)
    }

    /// Checks an order without giving it. Besides the rules of each kind, an order is refused
    /// when it would trap a dwarf (`DigError::WouldTrap`): for every dwarf, the world after it
    /// must still let him walk between all the cells he can walk between now that are still
    /// ground to stand on. That covers "he could not get back to where he is now", digging
    /// himself into a pocket he already stands in, and digging away the only ground a dwarf has.
    /// It costs a flood fill of the world with the order done per group of dwarves the order
    /// touches, usually none (see `joined_nearby`).
    pub fn check_order(&self, target: Pos, kind: OrderKind) -> Result<(), DigError> {
        self.check_order_with(target, kind, &self.reaches())
    }

    /// Where the dwarves can walk in the current state, for `check_order_with`: one region per
    /// group of dwarves who can walk to each other, each found with one flood fill (so 50
    /// dwarves in one cave cost one). The first holds the first dwarf.
    pub fn reaches(&self) -> Vec<Reach> {
        let mut regions: Vec<Reach> = Vec::new();
        for d in &self.dwarves {
            if !regions.iter().any(|r| r.contains(d.pos)) {
                regions.push(Reach::new(&self.world, &[d.pos]));
            }
        }
        regions
    }

    /// True when `reaches`, `self.reaches()` of an earlier state with the same world, is still
    /// `self.reaches()` (in another order, maybe): every dwarf stands in one of its regions and
    /// each region holds a dwarf. A dwarf walking around his region changes nothing: moves are
    /// two-way, so the region is where he can walk from any cell of it.
    pub fn reaches_hold(&self, reaches: &[Reach]) -> bool {
        self.dwarves
            .iter()
            .all(|d| reaches.iter().any(|r| r.contains(d.pos)))
            && reaches
                .iter()
                .all(|r| self.dwarves.iter().any(|d| r.contains(d.pos)))
    }

    /// `self.reaches()`, from the cache when it holds. Give it back with `keep_reaches`.
    fn take_reaches(&mut self) -> Vec<Reach> {
        match self.reach_cache.0.take() {
            Some(reaches) if self.reaches_hold(&reaches) => reaches,
            _ => self.reaches(),
        }
    }

    /// Caches `reaches`, `self.reaches()` of this same state.
    fn keep_reaches(&mut self, reaches: Vec<Reach>) {
        self.reach_cache.0 = Some(reaches);
    }

    /// Same answer as `check_dig`, given `self.reaches()` of this same state.
    pub fn check_dig_with(&self, target: Pos, reaches: &[Reach]) -> Result<(), DigError> {
        self.check_order_with(target, OrderKind::Dig, reaches)
    }

    /// Same answer as `check_order`, given `self.reaches()` of this same state: many checks (hover
    /// feedback every frame) then cost no path search, and a flood fill only for orders that
    /// pass every other rule and that `joined_nearby` cannot clear.
    pub fn check_order_with(
        &self,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        check_blocks(&self.world, target, kind)?;
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        if order_blocks(&self.world, target, kind)
            .iter()
            .any(|p| designated.contains(p))
        {
            return Err(DigError::AlreadyOrdered);
        }
        let (after, changed) = world_after(&self.world, &[(target, kind)]);
        let spots = order_spots(&self.world, &after, target, kind);
        if spots.is_empty() && kind.ramp().is_some() {
            return Err(DigError::NoRampSide);
        }
        if !reaches.iter().any(|r| spots.iter().any(|&q| r.contains(q))) {
            return Err(DigError::Unreachable);
        }
        if reaches.iter().all(|r| stays_joined(&after, &changed, r)) {
            Ok(())
        } else {
            Err(DigError::WouldTrap)
        }
    }

    /// Queues a dig order, or says why it cannot be done.
    pub fn order_dig(&mut self, target: Pos) -> Result<OrderId, DigError> {
        self.order(target, OrderKind::Dig)
    }

    /// Adds an order to the task list at `Priority::DEFAULT`, or says why it cannot be done
    /// (`check_order`).
    pub fn order(&mut self, target: Pos, kind: OrderKind) -> Result<OrderId, DigError> {
        self.check_order(target, kind)?;
        let id = OrderId(self.next_order);
        self.next_order += 1;
        self.tasks.push(Task {
            id,
            target,
            kind,
            priority: Priority::DEFAULT,
        });
        Ok(id)
    }

    /// The path dwarf `i` takes to do a task, or why he cannot. `Unreachable` is his alone (no
    /// free spot to work from where he can walk; another dwarf may have one); any other error
    /// means nobody can do it now. The task's blocks are checked again (the world may have
    /// changed since it was ordered). A spot on a block a task changes is not free: he would
    /// stand on it while it is dug. The trap rule (`check_order`) is checked for every dwarf with
    /// the other dwarves' jobs done too: they run at the same time, and two orders each harmless
    /// alone can trap together. `planning` is `Planning::new(self)`, or one kept from an earlier
    /// call on this same state.
    fn plan(
        &self,
        i: usize,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
        planning: &mut Planning,
    ) -> Result<Vec<Pos>, DigError> {
        let (any_spot, free) = planning.spots(&self.world, target, kind)?;
        let at = self.dwarves[i].pos;
        let region = reaches
            .iter()
            .find(|r| r.contains(at))
            .expect("the regions hold every dwarf's cell");
        // Every spot is beside the target, one level up or down at most: a task he is nowhere near
        // is out of his reach, whatever its spots.
        let mut beside = HORIZONTAL
            .iter()
            .flat_map(|&(dx, dz)| [-1, 0, 1].map(|dy| target.offset(dx, dy, dz)));
        if !beside.any(|q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        if !any_spot && kind.ramp().is_some() {
            return Err(DigError::NoRampSide);
        }
        let free: Vec<Pos> = (free.iter().copied())
            .filter(|&q| region.contains(q))
            .collect();
        if free.is_empty() {
            return Err(DigError::Unreachable);
        }
        let others: Vec<(Pos, OrderKind)> = (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .filter_map(|(_, d)| d.job.as_ref().map(|job| (job.target, job.kind)))
            .collect();
        if planning.traps(&others, target, kind, reaches) {
            return Err(DigError::WouldTrap);
        }
        (planning.path.find(&self.world, at, &free)).ok_or(DigError::Unreachable)
    }

    /// `plan` outside an assignment pass.
    fn plan_alone(&mut self, i: usize, target: Pos, kind: OrderKind) -> Result<Vec<Pos>, DigError> {
        let reaches = self.take_reaches();
        let planned = self.plan(i, target, kind, &reaches, &mut Planning::new(self));
        self.keep_reaches(reaches);
        planned
    }

    /// Advances one fixed tick: idle dwarves take tasks, then each dwarf moves or works.
    pub fn tick(&mut self) -> TickReport {
        self.tick += 1;
        let mut report = TickReport {
            tick: self.tick,
            ..TickReport::default()
        };
        self.assign(&mut report);
        for i in 0..self.dwarves.len() {
            self.update_dwarf(i, &mut report);
        }
        let mut chunks = BTreeSet::new();
        let changed = report.changed_blocks.iter().map(|c| c.pos);
        for pos in changed.chain(report.revealed.iter().copied()) {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let p = pos.offset(dx, dy, dz);
                        if self.world.in_bounds(p) {
                            chunks.insert(World::chunk_of(p));
                        }
                    }
                }
            }
        }
        report.changed_chunks = chunks.into_iter().collect();
        report
    }

    /// Gives idle dwarves free tasks. Every (idle dwarf, free task) pair is a candidate; they are
    /// taken in order of priority, then distance, then task and dwarf id (a total order, so the
    /// same state always gives the same choice), each dwarf and task once. A pair whose dwarf
    /// cannot reach the task is skipped, so it goes to the next nearest dwarf; a task nobody can
    /// do any more fails. Needs (sleep, hunger) will add their own candidates for a dwarf, with a
    /// priority, to the same list.
    ///
    /// Distance is the Manhattan distance in blocks from the dwarf's cell to the task's block:
    /// constant time per pair (50 dwarves by 100 tasks is 5 000 subtractions), where the walking
    /// cost would take a path search per pair. It never exceeds the walk in moves (a move changes
    /// x + z by one and y by at most one) and ignores detours; only the pair taken pays for a
    /// path.
    fn assign(&mut self, report: &mut TickReport) {
        let idle: Vec<usize> = (0..self.dwarves.len())
            .filter(|&i| self.dwarves[i].job.is_none() && self.dwarves[i].step.is_none())
            .collect();
        if idle.is_empty() {
            return;
        }
        let reserved: BTreeSet<OrderId> = (self.dwarves.iter())
            .filter_map(|d| d.job.as_ref().map(|j| j.order))
            .collect();
        let mut candidates: Vec<(Priority, u32, OrderId, usize, Pos, OrderKind)> = Vec::new();
        for task in self.tasks.iter().filter(|t| !reserved.contains(&t.id)) {
            for &i in &idle {
                let distance = manhattan(self.dwarves[i].pos, task.target);
                candidates.push((task.priority, distance, task.id, i, task.target, task.kind));
            }
        }
        candidates.sort_unstable_by_key(|&(priority, distance, order, i, ..)| {
            (priority, distance, order, i)
        });
        let mut reaches = None;
        let mut planning = None;
        let mut busy = vec![false; self.dwarves.len()];
        let mut settled = BTreeSet::new();
        for (priority, distance, order, i, target, kind) in candidates {
            if busy[i] || settled.contains(&order) {
                continue;
            }
            if reaches.is_none() {
                reaches = Some(self.take_reaches());
            }
            let reaches = reaches.as_deref().expect("set just above");
            let planning = planning.get_or_insert_with(|| Planning::new(self));
            match self.plan(i, target, kind, reaches, planning) {
                Ok(path) => {
                    busy[i] = true;
                    settled.insert(order);
                    let dwarf = &mut self.dwarves[i];
                    report.events.push(Event::OrderStarted {
                        order,
                        dwarf: dwarf.id,
                    });
                    dwarf.job = Some(DigJob {
                        order,
                        target,
                        kind,
                        priority,
                        distance,
                        stage: DigStage::Walking { path: path.into() },
                    });
                }
                Err(DigError::Unreachable) => {}
                Err(reason) => {
                    settled.insert(order);
                    self.fail_task(order, reason, report);
                    planning.task_failed(self);
                }
            }
        }
        if let Some(reaches) = reaches {
            self.keep_reaches(reaches);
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

    fn task(&self, order: OrderId) -> &Task {
        (self.tasks.iter())
            .find(|t| t.id == order)
            .expect("a reserved or candidate task is in the list")
    }

    /// Takes a task off the list as failed.
    fn fail_task(&mut self, order: OrderId, reason: DigError, report: &mut TickReport) {
        let target = self.task(order).target;
        self.tasks.retain(|t| t.id != order);
        report.events.push(Event::OrderFailed {
            order,
            target,
            reason,
        });
    }

    /// True when a dwarf other than `i` stands on `block` (in its cell, a ramp, or on top of it)
    /// or is moving there: changing it would leave him on nothing.
    fn someone_on(&self, block: Pos, i: usize) -> bool {
        let on = |c: Pos| c == block || c == block.up();
        (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .any(|(_, d)| on(d.pos) || d.step.as_ref().is_some_and(|s| on(s.to)))
    }

    /// An idle dwarf on a block a task changes steps off it, so its digger never waits on him
    /// for long. He stays when every move leads onto such a block too.
    fn step_aside(&mut self, i: usize) {
        if self.tasks.is_empty() {
            return;
        }
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        let on_task = |c: Pos| designated.contains(&c) || designated.contains(&c.down());
        let at = self.dwarves[i].pos;
        if !on_task(at) {
            return;
        }
        if let Some((to, kind)) = moves(&self.world, at).find(|&(q, _)| !on_task(q)) {
            let dwarf = &mut self.dwarves[i];
            dwarf.step = Some(Step {
                to,
                kind,
                elapsed: 0,
            });
            dwarf.idle = Idle::StepAside;
        }
    }

    fn update_dwarf(&mut self, i: usize, report: &mut TickReport) {
        // Finish the step in progress; the next one starts in the same tick for smooth motion.
        let dwarf = &mut self.dwarves[i];
        if let Some(step) = &mut dwarf.step {
            step.elapsed += 1;
            if step.elapsed < step.kind.ticks() {
                return;
            }
            dwarf.pos = step.to;
            dwarf.step = None;
        }

        let Some(mut job) = self.dwarves[i].job.take() else {
            self.step_aside(i);
            return;
        };
        let (id, pos) = (self.dwarves[i].id, self.dwarves[i].pos);
        let block = job.worked_block(&self.world);
        match &mut job.stage {
            DigStage::Walking { path } => match path
                .front()
                .map(|&next| (next, move_between(&self.world, pos, next)))
            {
                None => {
                    job.stage = DigStage::Digging {
                        hits: 0,
                        until_next: DIG_HIT_TICKS,
                        waiting: false,
                    }
                }
                Some((next, Some(kind))) => {
                    path.pop_front();
                    self.dwarves[i].step = Some(Step {
                        to: next,
                        kind,
                        elapsed: 0,
                    });
                }
                // The way changed under our feet: plan again from here.
                Some((_, None)) => match self.plan_alone(i, job.target, job.kind) {
                    Ok(new_path) => *path = new_path.into(),
                    Err(DigError::Unreachable) => {
                        report.events.push(Event::TaskReleased {
                            order: job.order,
                            dwarf: id,
                        });
                        return;
                    }
                    Err(reason) => {
                        self.fail_task(job.order, reason, report);
                        return;
                    }
                },
            },
            DigStage::Digging {
                hits,
                until_next,
                waiting,
            } => {
                *until_next -= 1;
                if *until_next == 0 {
                    // Another dwarf's work may have changed the blocks since this one was taken.
                    if let Err(reason) = check_blocks(&self.world, job.target, job.kind) {
                        self.fail_task(job.order, reason, report);
                        return;
                    }
                    let hits_needed = self
                        .world
                        .get(block)
                        .dig_hits()
                        .expect("an order's blocks were checked diggable just now");
                    *waiting = *hits + 1 >= hits_needed && self.someone_on(block, i);
                    if *waiting {
                        // Blocks and dwarves do not fall: hold the last hit until he is off.
                        *until_next = 1;
                        self.dwarves[i].job = Some(job);
                        return;
                    }
                    *hits += 1;
                    *until_next = DIG_HIT_TICKS;
                    report.events.push(Event::DigHit {
                        order: job.order,
                        dwarf: id,
                        target: block,
                        hit: *hits,
                        hits_needed,
                    });
                    if *hits >= hits_needed {
                        let cause = (id, job.order);
                        if block != job.target {
                            // The headroom is clear; the ramp is carved next, from hit 1.
                            self.set_block(block, Block::AIR, cause, report);
                            *hits = 0;
                        } else {
                            let to = match job.kind.ramp() {
                                Some(rise) => Block::ramp(self.world.get(block).cut_into(), rise),
                                None => Block::AIR,
                            };
                            self.set_block(block, to, cause, report);
                            self.tasks.retain(|t| t.id != job.order);
                            report.events.push(Event::OrderCompleted {
                                order: job.order,
                                dwarf: id,
                                target: job.target,
                            });
                            return;
                        }
                    }
                }
            }
        }
        self.dwarves[i].job = Some(job);
    }

    /// Digs or carves `pos` (the dwarf's work, `cause`), then applies the reveal rule around it
    /// (`Known::look_around`): what the colony sees for the first time is copied into `world`,
    /// and each unseen space it opens onto is a `CavernFound`.
    fn set_block(
        &mut self,
        pos: Pos,
        to: Block,
        (dwarf, order): (DwarfId, OrderId),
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
        set_block(&mut self.truth, pos, to);
        set_block(&mut self.world, pos, to);
        self.reach_cache = ReachCache::default();
        report.changed_blocks.push(BlockChange { pos, from, to });
        let mut newly = Vec::new();
        let found = self.known.look_around(&self.truth, pos, &mut newly);
        for p in newly {
            let block = self.truth.block(p);
            if self.world.block(p) != block {
                set_block(&mut self.world, p, block);
                report.revealed.push(p);
            }
        }
        report
            .events
            .extend(found.into_iter().map(|(at, blocks)| Event::CavernFound {
                at,
                blocks,
                dwarf,
                order,
            }));
    }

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
        Ok(sim)
    }
}

/// Stands in for `Sim::world` while a save is read; `load_json` rebuilds it.
fn placeholder_world() -> World {
    World::new(Pos::new(1, 1, 1))
}

/// Names for new dwarves, drawn from the seed.
const NAMES: [&str; 16] = [
    "Urist", "Brokk", "Dagna", "Hilda", "Odvar", "Grimma", "Torvald", "Ingrid", "Rurik", "Sigrun",
    "Kadol", "Helga", "Orsik", "Bera", "Ragna", "Mira",
];
const NAME_SALT: u64 = 0x6e61_6d65;

/// The first `n` cells a walk from `start` reaches (it included), breadth first in `moves`
/// order: the same cells for the same world.
fn nearest_cells(world: &World, start: Pos, n: usize) -> Vec<Pos> {
    let mut cells = vec![start];
    let mut next = 0;
    while cells.len() < n && next < cells.len() {
        for (q, _) in moves(world, cells[next]) {
            if cells.len() < n && !cells.contains(&q) {
                cells.push(q);
            }
        }
        next += 1;
    }
    cells
}

fn manhattan(a: Pos, b: Pos) -> u32 {
    a.x.abs_diff(b.x) + a.y.abs_diff(b.y) + a.z.abs_diff(b.z)
}

/// The rules on the blocks an order changes, whoever does it.
fn check_blocks(world: &World, target: Pos, kind: OrderKind) -> Result<(), DigError> {
    match kind {
        OrderKind::Dig => check_target(world, target),
        OrderKind::DigDown => {
            check_target(world, target)?;
            if world.is_air(target.up()) {
                Ok(())
            } else {
                Err(DigError::NotFloor)
            }
        }
        OrderKind::RampUp(_) | OrderKind::RampDown(_) => {
            if !world.in_bounds(target) {
                return Err(DigError::OutOfBounds);
            }
            let block = world.block(target);
            if !block.kind().is_solid() {
                return Err(DigError::NotSolid);
            }
            if block.ramp_dir().is_some() {
                return Err(DigError::AlreadyRamp);
            }
            if target.y == 0 || block.kind().dig_hits().is_none() {
                return Err(DigError::Undiggable);
            }
            if !world.is_full(target.down()) {
                return Err(DigError::NoSupport);
            }
            if world.object_at(target.up()).is_some() {
                return Err(DigError::SupportsObject);
            }
            let head = target.up();
            if world.get(head).is_solid()
                && (world.object_at(head.up()).is_some() || world.ramp(head.up()).is_some())
            {
                return Err(DigError::HeadroomBlocked);
            }
            Ok(())
        }
    }
}

fn check_target(world: &World, target: Pos) -> Result<(), DigError> {
    if !world.in_bounds(target) {
        return Err(DigError::OutOfBounds);
    }
    let kind = world.get(target);
    if !kind.is_solid() {
        return Err(DigError::NotSolid);
    }
    if target.y == 0 || kind.dig_hits().is_none() {
        return Err(DigError::Undiggable);
    }
    if world.object_at(target.up()).is_some() {
        return Err(DigError::SupportsObject);
    }
    if world.ramp(target.up()).is_some() {
        return Err(DigError::SupportsRamp);
    }
    Ok(())
}

/// Cells a dwarf can dig `target` from: horizontally next to it, with the target at
/// floor level, foot level or head level.
pub fn dig_spots(world: &World, target: Pos) -> Vec<Pos> {
    let mut spots = Vec::new();
    for (dx, dz) in HORIZONTAL {
        for dy in [0, 1, -1] {
            let p = target.offset(dx, dy, dz);
            if world.is_standable(p) {
                spots.push(p);
            }
        }
    }
    spots
}

/// The blocks an order changes, in the order they are worked: a ramp order's headroom (the block
/// above its target, while solid), then its target.
fn order_blocks(world: &World, target: Pos, kind: OrderKind) -> Vec<Pos> {
    let mut blocks = Vec::with_capacity(2);
    if kind.ramp().is_some() && world.get(target.up()).is_solid() {
        blocks.push(target.up());
    }
    blocks.push(target);
    blocks
}

/// Sets `p` to `to`, a cube, air or a ramp.
fn set_block(world: &mut World, p: Pos, to: Block) {
    match to.ramp_dir() {
        Some(d) => world.set_ramp(p, to.kind(), d),
        None => world.set(p, to.kind()),
    }
}

/// A copy of `world` with orders done one after another, and the blocks they changed. An order
/// its block rules (`check_blocks`) no longer allow by its turn is left out: it would fail.
pub fn world_after(world: &World, orders: &[(Pos, OrderKind)]) -> (World, Vec<Pos>) {
    let mut after = world.clone();
    let mut undo = Vec::new();
    do_orders(&mut after, orders, &mut undo);
    (after, undo.into_iter().map(|(p, _)| p).collect())
}

/// Does orders on `world` as `world_after` does, pushing each block it changes, with what it was,
/// onto `undo`, in the order they change.
fn do_orders(world: &mut World, orders: &[(Pos, OrderKind)], undo: &mut Vec<(Pos, Block)>) {
    for &(target, kind) in orders {
        if check_blocks(world, target, kind).is_err() {
            continue;
        }
        for p in order_blocks(world, target, kind) {
            let to = match kind.ramp() {
                Some(rise) if p == target => Block::ramp(world.get(p).cut_into(), rise),
                _ => Block::AIR,
            };
            undo.push((p, world.block(p)));
            set_block(world, p, to);
        }
    }
}

/// What the blocks `do_orders` changed (`undo`) are now in `world`: with the world they were
/// done on, it tells the world they give.
fn changes(world: &World, undo: &[(Pos, Block)]) -> BTreeMap<Pos, Block> {
    undo.iter().map(|&(p, _)| (p, world.block(p))).collect()
}

/// Puts back the blocks `do_orders` changed, last first, and empties `undo`.
fn undo_orders(world: &mut World, undo: &mut Vec<(Pos, Block)>) {
    while let Some((p, was)) = undo.pop() {
        set_block(world, p, was);
    }
}

/// Cells a dwarf can do an order from, standing there now and still in `after`, the world with
/// the order done. Digs: `dig_spots`. Ramps: the cell next to the target from which he walks
/// onto the new ramp afterwards, by its low end for a ramp up (onto it, going up) and by its
/// high end for a ramp down (onto it, going down); a floor, or a ramp leading on in the same line.
pub fn order_spots(world: &World, after: &World, target: Pos, kind: OrderKind) -> Vec<Pos> {
    let (side, onto) = match kind {
        OrderKind::Dig | OrderKind::DigDown => return dig_spots(world, target),
        OrderKind::RampUp(rise) => (rise.opposite(), MoveKind::RampUp),
        OrderKind::RampDown(rise) => (rise, MoveKind::RampDown),
    };
    [0, 1, -1]
        .into_iter()
        .map(|dy| side.step(target, dy))
        .filter(|&q| {
            world.is_standable(q)
                && after.is_standable(q)
                && move_between(after, q, target) == Some(onto)
        })
        .collect()
}

/// True when every cell of `region` (where some dwarves can walk now) that is still ground to
/// stand on in `after` (the world with orders done, `changed` the blocks they turn) can still
/// reach every other: no dwarf there is cut off from ground he walks to now. False too when no
/// cell of it is left: its dwarves would stand on nothing. Moves are two-way (a climb up and down
/// the same step need the same headroom), so one flood fill from any kept cell decides it;
/// `joined_nearby` usually answers first without one.
fn stays_joined(after: &World, changed: &[Pos], region: &Reach) -> bool {
    joined_nearby(after, changed, region) || joined_by_flood(after, region)
}

/// How far around the changed blocks `joined_nearby` looks: horizontally, and up or down.
const NEARBY: (i32, i32) = (6, 3);

/// True when the cells of `region` whose moves an order can change are still joined in `after`
/// by paths that stay near the changed blocks. A move depends only on the blocks at, under and
/// over its two cells, so every other move between cells of `region` is the same in `after`; a
/// path between two cells of `region` that are still standable then only needs its changed
/// moves replaced, by these paths. So every such cell still reaches every other, from any spot:
/// nothing is cut off, and `stays_joined` needs no flood fill of the whole world (the hover check
/// runs every frame). False proves nothing.
fn joined_nearby(after: &World, changed: &[Pos], region: &Reach) -> bool {
    let (around, ends, joined) = ends_joined(after, changed, |c| region.contains(c));
    if ends.is_empty() {
        // No changed move between cells left standing. Cells away from the change are left
        // (and joined) unless the change took every cell of the region.
        return region.len() > around;
    }
    joined
}

/// `stays_joined` for every region of `reaches`, given that `after` is a world where they all
/// stay joined (`before`) with one more order done, which changed `changed`; `touched` holds the
/// blocks at, under and over them, with whether each was standable in `before`. The proof of
/// `joined_nearby`, from `before` to `after`: if no cell of a region becomes standable, every
/// one still standable was joined to the others in `before`, by paths whose changed moves have
/// both ends next to the change, as many ends still standable; those joined in `after`, whatever
/// their region, join them all again. False proves nothing.
fn joined_after(
    after: &World,
    changed: &[Pos],
    touched: &[(Pos, bool)],
    reaches: &[Reach],
) -> bool {
    let in_a_region = |p: Pos| reaches.iter().any(|r| r.contains(p));
    if (touched.iter()).any(|&(t, was)| !was && in_a_region(t) && after.is_standable(t)) {
        return false;
    }
    let (_, ends, joined) = ends_joined(after, changed, |_| true);
    // A region keeps a cell to stand on: one of the ends, or any it had when the change
    // touches none of its cells.
    joined
        && reaches.iter().all(|r| {
            ends.iter().any(|&e| r.contains(e)) || touched.iter().all(|&(t, _)| !r.contains(t))
        })
}

/// The cells `keep` accepts among those next to the `changed` blocks (`around`, a count), the
/// ones still standable in `after` (the ends), and whether paths that stay near the changed
/// blocks join the ends (true when there are none).
fn ends_joined(
    after: &World,
    changed: &[Pos],
    keep: impl Fn(Pos) -> bool,
) -> (usize, Vec<Pos>, bool) {
    if changed.is_empty() {
        return (0, Vec::new(), true);
    }
    let mut cells = Cells::new(changed);
    // Every changed move has an end in `touched` (the changed blocks, the ones under and over
    // them) and the other next to it (moves go to one of the four neighbours, one level up, down
    // or the same).
    let (mut around, mut ends) = (0, Vec::new());
    for t in changed.iter().flat_map(|&b| [b.down(), b, b.up()]) {
        let next = HORIZONTAL
            .iter()
            .flat_map(move |&(dx, dz)| [-1, 0, 1].map(|dy| t.offset(dx, dy, dz)));
        for c in next.chain([t]) {
            if keep(c) && cells.mark(c, Cells::AROUND) {
                around += 1;
                if after.is_standable(c) {
                    cells.mark(c, Cells::END);
                    ends.push(c);
                }
            }
        }
    }
    let Some(&start) = ends.first() else {
        return (around, ends, true);
    };
    let mut left = ends.len();
    cells.mark(start, Cells::SEEN);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if cells.has(p, Cells::END) {
            left -= 1;
            if left == 0 {
                return (around, ends, true);
            }
        }
        for (q, _) in moves(after, p) {
            if cells.has(q, Cells::NEAR) && cells.mark(q, Cells::SEEN) {
                queue.push_back(q);
            }
        }
    }
    (around, ends, false)
}

/// Flags on the cells within `NEARBY` of some blocks, over their bounding box, for
/// `joined_nearby`: each lookup costs the same however many blocks there are (the orders of every
/// dwarf at work, for an assignment's trap check). Cells outside have no flag.
struct Cells {
    min: Pos,
    size: Pos,
    flags: Vec<u8>,
}

impl Cells {
    /// Within `NEARBY` of a block.
    const NEAR: u8 = 1;
    const AROUND: u8 = 2;
    const END: u8 = 4;
    const SEEN: u8 = 8;

    /// `NEAR` on the cells near `blocks`. Panics on no blocks.
    fn new(blocks: &[Pos]) -> Self {
        let (h, v) = NEARBY;
        let (mut min, mut max) = (blocks[0], blocks[0]);
        for b in blocks {
            min = Pos::new(min.x.min(b.x), min.y.min(b.y), min.z.min(b.z));
            max = Pos::new(max.x.max(b.x), max.y.max(b.y), max.z.max(b.z));
        }
        let min = min.offset(-h, -v, -h);
        let size = Pos::new(
            max.x - min.x + h + 1,
            max.y - min.y + v + 1,
            max.z - min.z + h + 1,
        );
        let mut cells = Self {
            min,
            size,
            flags: vec![0; (size.x * size.y * size.z) as usize],
        };
        for b in blocks {
            for y in b.y - v..=b.y + v {
                for z in b.z - h..=b.z + h {
                    let row = cells
                        .index(Pos::new(b.x - h, y, z))
                        .expect("inside the box");
                    cells.flags[row..=row + 2 * h as usize].fill(Self::NEAR);
                }
            }
        }
        cells
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let d = p.offset(-self.min.x, -self.min.y, -self.min.z);
        ((0..self.size.x).contains(&d.x)
            && (0..self.size.y).contains(&d.y)
            && (0..self.size.z).contains(&d.z))
        .then(|| ((d.y * self.size.z + d.z) * self.size.x + d.x) as usize)
    }

    fn has(&self, p: Pos, flag: u8) -> bool {
        self.index(p).is_some_and(|i| self.flags[i] & flag != 0)
    }

    /// Sets `flag` on `p`, inside the box; true when it was not set.
    fn mark(&mut self, p: Pos, flag: u8) -> bool {
        let i = self.index(p).expect("marked cells are near the blocks");
        let new = self.flags[i] & flag == 0;
        self.flags[i] |= flag;
        new
    }
}

/// `stays_joined` by a flood fill of `after`: exact, whatever the orders.
fn joined_by_flood(after: &World, region: &Reach) -> bool {
    let mut keep = region.cells().filter(|&c| after.is_standable(c));
    let Some(first) = keep.next() else {
        return false;
    };
    let reach = Reach::new(after, &[first]);
    keep.all(|c| reach.contains(c))
}

/// Turns frame time into a whole number of fixed ticks.
#[derive(Clone, Debug, Default)]
pub struct FixedClock {
    accumulator: f64,
}

impl FixedClock {
    pub const TICK_SECONDS: f64 = 1.0 / TICKS_PER_SECOND as f64;

    /// Ticks to run for `dt` seconds of frame time, at most `max_ticks` (excess time is dropped
    /// so a long stall does not trigger a burst).
    pub fn advance(&mut self, dt: f64, max_ticks: u32) -> u32 {
        self.accumulator += dt.max(0.0);
        let due = (self.accumulator / Self::TICK_SECONDS + 1e-9).floor() as u32;
        let run = due.min(max_ticks);
        self.accumulator = if due > max_ticks {
            0.0
        } else {
            (self.accumulator - run as f64 * Self::TICK_SECONDS).max(0.0)
        };
        run
    }

    /// Fraction of the next tick already elapsed, in [0, 1): the view's interpolation factor.
    pub fn alpha(&self) -> f32 {
        (self.accumulator / Self::TICK_SECONDS).clamp(0.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The local shortcut of the trap rule gives the flood fill's answer, on the orders around
    /// the generated world's dwarf and on a dug-out staircase whose last ramp is a trap.
    #[test]
    fn joined_nearby_agrees_with_the_flood_fill() {
        let mut checked = 0;
        let mut shortcut = 0;
        let mut compare = |sim: &Sim, around: Pos, radius: i32| {
            let region = &sim.reaches()[0];
            for y in around.y - 3..=around.y + 1 {
                for z in around.z - radius..=around.z + radius {
                    for x in around.x - radius..=around.x + radius {
                        let target = Pos::new(x, y, z);
                        for kind in [
                            OrderKind::Dig,
                            OrderKind::DigDown,
                            OrderKind::RampUp(Dir::PlusX),
                            OrderKind::RampDown(Dir::MinusX),
                            OrderKind::RampDown(Dir::PlusZ),
                        ] {
                            if check_blocks(&sim.world, target, kind).is_err() {
                                continue;
                            }
                            let (after, changed) = world_after(&sim.world, &[(target, kind)]);
                            let spots = order_spots(&sim.world, &after, target, kind);
                            if !spots.iter().any(|&q| region.contains(q)) {
                                continue;
                            }
                            checked += 1;
                            if joined_nearby(&after, &changed, region) {
                                shortcut += 1;
                            }
                            assert_eq!(
                                stays_joined(&after, &changed, region),
                                joined_by_flood(&after, region),
                                "{target:?} {kind:?}"
                            );
                        }
                    }
                }
            }
        };
        let sim = Sim::new(42);
        compare(&sim, sim.dwarves()[0].pos, 3);

        // A staircase three levels down (as in the carve tests) with the dwarf at its foot.
        let size = Pos::new(12, 10, 6);
        let mut world = World::new(size);
        for y in 0..7 {
            for z in 0..size.z {
                for x in 0..size.x {
                    world.set(Pos::new(x, y, z), crate::world::BlockKind::Rock);
                }
            }
        }
        for k in 0..3 {
            let r = Pos::new(3 + k, 6 - k, 2);
            world.set(r.up(), crate::world::BlockKind::Air);
            world.set_ramp(r, crate::world::BlockKind::Rock, Dir::MinusX);
        }
        world.set(Pos::new(6, 4, 2), crate::world::BlockKind::Air);
        world.set(Pos::new(7, 4, 2), crate::world::BlockKind::Air);
        let sim = Sim::with_world(1, world, &[Pos::new(7, 4, 2)]);
        assert_eq!(
            sim.check_order(Pos::new(5, 4, 2), OrderKind::Dig),
            Err(DigError::WouldTrap)
        );
        compare(&sim, Pos::new(5, 5, 2), 3);
        assert!(
            shortcut > 0 && shortcut < checked,
            "{shortcut} of {checked}"
        );
    }
}
