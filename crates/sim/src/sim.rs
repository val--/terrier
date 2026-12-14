//! The simulation: world + dwarves + the colony's task list, advanced one fixed tick at a time.

use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::known::Known;
use crate::path::{
    MoveKind, Reach, feet_position, find_path, move_between, moves, standing_position,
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
    OrderStarted {
        order: OrderId,
        dwarf: DwarfId,
    },
    /// The dwarf can no longer reach the task he took: it is free again, for him or another.
    TaskReleased {
        order: OrderId,
        dwarf: DwarfId,
    },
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
    ActivityChanged {
        dwarf: DwarfId,
        activity: Activity,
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
    /// Dwarves whose `visual_pos` changed this tick.
    pub moved_dwarves: Vec<DwarfId>,
    /// Every dwarf in the middle of a move after this tick: which kind of move and how far.
    pub moves: Vec<(DwarfId, Movement)>,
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
    /// alone can trap together.
    fn plan(
        &self,
        i: usize,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<Vec<Pos>, DigError> {
        check_blocks(&self.world, target, kind)?;
        let at = self.dwarves[i].pos;
        let region = reaches
            .iter()
            .find(|r| r.contains(at))
            .expect("the regions hold every dwarf's cell");
        // Every spot is beside the target, one level up or down at most: no world copy for a task
        // he is nowhere near (assignment asks for every free task, every tick he is idle).
        let mut beside = HORIZONTAL
            .iter()
            .flat_map(|&(dx, dz)| [-1, 0, 1].map(|dy| target.offset(dx, dy, dz)));
        if !beside.any(|q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        let after = world_after(&self.world, &[(target, kind)]).0;
        let spots = order_spots(&self.world, &after, target, kind);
        if spots.is_empty() && kind.ramp().is_some() {
            return Err(DigError::NoRampSide);
        }
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        let free: Vec<Pos> = spots
            .into_iter()
            .filter(|&q| {
                region.contains(q) && !designated.contains(&q) && !designated.contains(&q.down())
            })
            .collect();
        if free.is_empty() {
            return Err(DigError::Unreachable);
        }
        let mut work: Vec<(Pos, OrderKind)> = (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .filter_map(|(_, d)| d.job.as_ref().map(|job| (job.target, job.kind)))
            .collect();
        work.push((target, kind));
        let (after, changed) = world_after(&self.world, &work);
        if !reaches.iter().all(|r| stays_joined(&after, &changed, r)) {
            return Err(DigError::WouldTrap);
        }
        find_path(&self.world, at, &free).ok_or(DigError::Unreachable)
    }

    /// Advances one fixed tick: idle dwarves take tasks, then each dwarf moves or works.
    pub fn tick(&mut self) -> TickReport {
        self.tick += 1;
        let mut report = TickReport {
            tick: self.tick,
            ..TickReport::default()
        };
        let before: Vec<(Activity, [f32; 3])> = (self.dwarves.iter())
            .map(|d| (d.activity(), d.visual_pos(&self.world)))
            .collect();
        self.assign(&mut report);
        for (i, before) in before.into_iter().enumerate() {
            self.update_dwarf(i, &mut report);
            let dwarf = &self.dwarves[i];
            if dwarf.activity() != before.0 {
                report.events.push(Event::ActivityChanged {
                    dwarf: dwarf.id,
                    activity: dwarf.activity(),
                });
            }
            if dwarf.visual_pos(&self.world) != before.1 {
                report.moved_dwarves.push(dwarf.id);
            }
            if let Some(m) = dwarf.movement() {
                report.moves.push((dwarf.id, m));
            }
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
        let mut candidates: Vec<(Priority, u32, OrderId, usize)> = Vec::new();
        for task in self.tasks.iter().filter(|t| !reserved.contains(&t.id)) {
            for &i in &idle {
                let distance = manhattan(self.dwarves[i].pos, task.target);
                candidates.push((task.priority, distance, task.id, i));
            }
        }
        candidates.sort_unstable();
        let mut reaches = None;
        let mut busy = vec![false; self.dwarves.len()];
        let mut settled = BTreeSet::new();
        for (priority, distance, order, i) in candidates {
            if busy[i] || settled.contains(&order) {
                continue;
            }
            let Task { target, kind, .. } = *self.task(order);
            let reaches = reaches.get_or_insert_with(|| self.reaches());
            match self.plan(i, target, kind, reaches) {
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
                }
            }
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
                Some((_, None)) => match self.plan(i, job.target, job.kind, &self.reaches()) {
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
        let ids: BTreeSet<DwarfId> = sim.dwarves.iter().map(|d| d.id).collect();
        if ids.len() != sim.dwarves.len() {
            return Err(LoadError::Inconsistent("two dwarves with one id"));
        }
        if !(sim.tasks.iter()).all(|t| Priority::new(t.priority.level()).is_some()) {
            return Err(LoadError::Inconsistent("task priority outside 1 to 7"));
        }
        let mut reserved = BTreeSet::new();
        for job in sim.dwarves.iter().filter_map(|d| d.job.as_ref()) {
            if !sim.tasks.iter().any(|t| t.id == job.order) || !reserved.insert(job.order) {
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
fn world_after(world: &World, orders: &[(Pos, OrderKind)]) -> (World, Vec<Pos>) {
    let mut after = world.clone();
    let mut changed = Vec::new();
    for &(target, kind) in orders {
        if check_blocks(&after, target, kind).is_err() {
            continue;
        }
        for p in order_blocks(&after, target, kind) {
            let to = match kind.ramp() {
                Some(rise) if p == target => Block::ramp(after.get(p).cut_into(), rise),
                _ => Block::AIR,
            };
            set_block(&mut after, p, to);
            changed.push(p);
        }
    }
    (after, changed)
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
    let touched: BTreeSet<Pos> = changed
        .iter()
        .flat_map(|&b| [b.down(), b, b.up()])
        .collect();
    // Every changed move has an end in `touched` and the other next to it (moves go to one of the
    // four neighbours, one level up, down or the same).
    let around: BTreeSet<Pos> = touched
        .iter()
        .flat_map(|&t| {
            HORIZONTAL
                .iter()
                .flat_map(move |&(dx, dz)| [-1, 0, 1].map(|dy| t.offset(dx, dy, dz)))
                .chain([t])
        })
        .filter(|&c| region.contains(c))
        .collect();
    let mut ends: BTreeSet<Pos> = (around.iter().copied())
        .filter(|&c| after.is_standable(c))
        .collect();
    let Some(&start) = ends.iter().next() else {
        // No changed move between cells left standing. Cells away from the change are left
        // (and joined) unless the change took every cell of the region.
        return region.len() > around.len();
    };
    let near = |p: Pos| {
        changed.iter().any(|b| {
            (p.x - b.x).abs() <= NEARBY.0
                && (p.z - b.z).abs() <= NEARBY.0
                && (p.y - b.y).abs() <= NEARBY.1
        })
    };
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        ends.remove(&p);
        if ends.is_empty() {
            return true;
        }
        for (q, _) in moves(after, p) {
            if near(q) && seen.insert(q) {
                queue.push_back(q);
            }
        }
    }
    false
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
