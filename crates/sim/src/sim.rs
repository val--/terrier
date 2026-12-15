//! The simulation: world + dwarves + the colony's task list, advanced one fixed tick at a time.
//! Orders, the task list and assignment are in `tasks`, the trap rule in `trap`, what a dwarf
//! with no task does in `free_time`, saves in `save`.

mod free_time;
mod save;
mod tasks;
mod trap;

use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::known::Known;
use crate::path::{MoveKind, Reach, feet_position, move_between, moves, standing_position};
use crate::world::{Block, ChunkPos, Dir, Pos, World};
use crate::worldgen::{DEFAULT_SIZE, Rng, generate};

pub use free_time::{ChatPose, Pastime};
use free_time::{Doing, FreeTime};
pub use save::{LoadError, SAVE_FORMAT};
pub use tasks::{DigError, OrderKind, Priority, Task, dig_spots, order_spots};
use tasks::{check_blocks, order_blocks};
pub use trap::world_after;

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
    /// No task for him: free time (see `free_time`). `out_of_reach`: free tasks wait, but he has
    /// no free spot to work any of them from.
    FreeTime {
        pastime: Pastime,
        out_of_reach: bool,
    },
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
            Why::FreeTime {
                pastime,
                out_of_reach,
            } => {
                match pastime {
                    Pastime::Wander => f.write_str("se promène")?,
                    Pastime::Join(with) => write!(f, "va bavarder avec le nain {}", with.0)?,
                    Pastime::Chat(with) => write!(f, "bavarde avec le nain {}", with.0)?,
                    Pastime::Rest => f.write_str("se repose")?,
                }
                if out_of_reach {
                    f.write_str(" (aucune tâche accessible)")?;
                }
                Ok(())
            }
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
    /// What he does with no job, if anything; never set with a job. Not written when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    doing: Option<Doing>,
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
            if let Some(doing) = &self.doing {
                return Why::FreeTime {
                    pastime: doing.pastime(),
                    out_of_reach: self.idle == Idle::NoneReachable,
                };
            }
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

    /// What he does on free time, if he is on it.
    pub fn pastime(&self) -> Option<Pastime> {
        self.doing.as_ref().map(Doing::pastime)
    }

    /// The dwarf he chats with, if he does.
    pub fn chatting_with(&self) -> Option<DwarfId> {
        match self.pastime() {
            Some(Pastime::Chat(with)) => Some(with),
            _ => None,
        }
    }

    /// How he stands in his chat and the way he looks, if he chats.
    pub fn chat_pose(&self) -> Option<(ChatPose, Dir)> {
        self.doing.as_ref().and_then(Doing::chat_pose)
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
    /// A dig opened onto space nobody had seen, a cavern, from its first swing on: it and the
    /// blocks around it are known now (see `known`). `at` is its block next to the order's block,
    /// `blocks` its open blocks; the dwarf and his order are the cause.
    CavernFound {
        at: Pos,
        blocks: u32,
        dwarf: DwarfId,
        order: OrderId,
    },
    /// Two free dwarves next to each other started chatting; `a` began it.
    ChatStarted { a: DwarfId, b: DwarfId },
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
    #[serde(skip, default = "save::placeholder_world")]
    world: World,
    dwarves: Vec<Dwarf>,
    /// Every task not done or failed yet, reserved or not, oldest first.
    tasks: Vec<Task>,
    next_order: u64,
    /// Free time's setting, random stream and chat counts. The last field saved.
    free: FreeTime,
    /// `reaches()` as assignment last used it, kept while it holds (`reaches_hold`); dropped when
    /// the world changes. Not saved.
    #[serde(skip)]
    reach_cache: ReachCache,
    /// Routes chosen as before `MoveKind::cost` (`set_route_preference`). Not saved.
    #[serde(skip)]
    plain_routes: bool,
}

/// A cached `Sim::reaches()`: derived state, so two sims that differ only in it are equal.
#[derive(Clone, Debug, Default)]
struct ReachCache(Option<Vec<Reach>>);

impl PartialEq for ReachCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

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
                    doing: None,
                }
            })
            .collect();
        let home = *spawns.first().expect("a colony needs a dwarf");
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
            free: FreeTime::new(seed, home),
            reach_cache: ReachCache::default(),
            plain_routes: false,
        }
    }

    /// On (the default), every walk, work and free time, takes the cheapest route by
    /// `MoveKind::cost`: flat ground, then ramps, then whole-block climbs. Off, routes are chosen
    /// as before that (work walks by duration alone, free-time walks by number of moves), so a
    /// test can pin that it changed which route a dwarf takes and nothing else. Not saved: a
    /// loaded game has it on.
    pub fn set_route_preference(&mut self, on: bool) {
        self.plain_routes = !on;
    }

    /// What a move costs a work walk's path search (`set_route_preference`).
    fn work_move_cost(&self) -> fn(MoveKind) -> u32 {
        if self.plain_routes {
            MoveKind::ticks
        } else {
            MoveKind::cost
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

    /// Advances one fixed tick: idle dwarves take tasks, then each dwarf moves, works or spends
    /// his free time.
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

    /// True when a dwarf other than `i` stands on `block` (in its cell, a ramp, or on top of it)
    /// or is moving there: changing it would leave him on nothing.
    fn someone_on(&self, block: Pos, i: usize) -> bool {
        let on = |c: Pos| c == block || c == block.up();
        (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .any(|(_, d)| on(d.pos) || d.step.as_ref().is_some_and(|s| on(s.to)))
    }

    /// An idle dwarf on a block a task changes steps off it, so its digger never waits on him
    /// for long; that ends his free time. He stays when every move leads onto such a block too.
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
        let off = moves(&self.world, at).find(|&(q, _)| !on_task(q));
        if let Some((to, kind)) = off {
            self.end_free_time(i);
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
            // Between two cells of a free-time walk, work comes first, as for an idle dwarf.
            if dwarf.doing.is_some() {
                self.assign_among(vec![i], report);
            }
        }

        let Some(mut job) = self.dwarves[i].job.take() else {
            self.step_aside(i);
            if self.free.on() && self.dwarves[i].step.is_none() {
                self.update_free_time(i, report);
            }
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
                    // The first swing at the order makes its blocks and the blocks around them
                    // known, as a finished dig does (later swings find nothing new): orders are
                    // checked on the world as known, where the unknown is rock, and a cavern the
                    // swing opens onto may change the verdict. Then the order is checked again,
                    // every rule of `check_order`; one that no longer holds fails before any
                    // block changes. So a block is only ever dug or carved when its order holds
                    // on the world as it is around it.
                    let hidden_below = !self.known.contains(job.target.down());
                    let mut found = false;
                    for b in order_blocks(&self.world, job.target, job.kind) {
                        found |= self.reveal_around(b, (id, job.order), report);
                    }
                    if found {
                        match self.plan_alone(i, job.target, job.kind) {
                            Ok(_) => {}
                            Err(DigError::Unreachable) => {
                                report.events.push(Event::TaskReleased {
                                    order: job.order,
                                    dwarf: id,
                                });
                                return;
                            }
                            Err(reason) => {
                                let reason = match reason {
                                    DigError::NoSupport if hidden_below => DigError::CavernBelow,
                                    reason => reason,
                                };
                                self.fail_task(job.order, reason, report);
                                return;
                            }
                        }
                    }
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
    /// (`reveal_around`).
    fn set_block(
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
        set_block(&mut self.truth, pos, to);
        set_block(&mut self.world, pos, to);
        self.reach_cache = ReachCache::default();
        report.changed_blocks.push(BlockChange { pos, from, to });
        self.reveal_around(pos, cause, report);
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
                set_block(&mut self.world, p, block);
                report.revealed.push(p);
            }
        }
        if found.is_empty() {
            return false;
        }
        self.reach_cache = ReachCache::default();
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

/// Names for new dwarves, drawn from the seed.
const NAMES: [&str; 16] = [
    "Halvar", "Brokk", "Dagna", "Hilda", "Odvar", "Grimma", "Torvald", "Ingrid", "Rurik", "Sigrun",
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

/// Sets `p` to `to`, a cube, air or a ramp.
fn set_block(world: &mut World, p: Pos, to: Block) {
    match to.ramp_dir() {
        Some(d) => world.set_ramp(p, to.kind(), d),
        None => world.set(p, to.kind()),
    }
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
