//! The simulation: world + dwarves + orders, advanced one fixed tick at a time.

use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::path::{MoveKind, Reach, feet_position, find_path, move_between, standing_position};
use crate::world::{BlockKind, ChunkPos, HORIZONTAL, Pos, World};
use crate::worldgen::{DEFAULT_SIZE, generate};

pub const TICKS_PER_SECOND: u32 = 10;
/// Ticks between two pickaxe hits; the hit lands at the end of the interval.
pub const DIG_HIT_TICKS: u32 = 6;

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
    Walking { path: VecDeque<Pos> },
    Digging { hits: u32, until_next: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct DigJob {
    order: OrderId,
    target: Pos,
    stage: DigStage,
}

/// One dwarf. Needs, mood and thoughts will be added as fields next to `job`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dwarf {
    pub id: DwarfId,
    /// Cell the dwarf stands in (feet in this cell, on the block below).
    pub pos: Pos,
    step: Option<Step>,
    job: Option<DigJob>,
}

impl Dwarf {
    pub fn activity(&self) -> Activity {
        match &self.job {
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
pub struct DigOrder {
    pub id: OrderId,
    pub target: Pos,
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
    /// No dwarf can reach a cell next to the block.
    Unreachable,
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
        })
    }
}

impl std::error::Error for DigError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    OrderStarted {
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockChange {
    pub pos: Pos,
    pub from: BlockKind,
    pub to: BlockKind,
}

/// What one tick changed, so the view can update coarsely.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickReport {
    pub tick: u64,
    pub events: Vec<Event>,
    pub changed_blocks: Vec<BlockChange>,
    /// Chunks whose mesh must be rebuilt: the changed blocks' chunks and any chunk touching them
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
    world: World,
    dwarves: Vec<Dwarf>,
    orders: VecDeque<DigOrder>,
    next_order: u64,
}

/// 2: blocks are numbers with a shape (ramps), steps have a move kind.
const SAVE_FORMAT: u32 = 2;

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
    /// A generated mountainside with one dwarf.
    pub fn new(seed: u64) -> Self {
        let generated = generate(seed, DEFAULT_SIZE);
        Self::with_world(seed, generated.world, &[generated.spawn])
    }

    /// A sim over a hand-built world (tests, scenarios). Panics on a non-standable spawn.
    pub fn with_world(seed: u64, world: World, spawns: &[Pos]) -> Self {
        let dwarves = spawns
            .iter()
            .enumerate()
            .map(|(i, &pos)| {
                assert!(
                    world.is_standable(pos),
                    "dwarf spawn {pos:?} is not standable"
                );
                Dwarf {
                    id: DwarfId(i as u32),
                    pos,
                    step: None,
                    job: None,
                }
            })
            .collect();
        Self {
            seed,
            tick: 0,
            world,
            dwarves,
            orders: VecDeque::new(),
            next_order: 0,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn tick_count(&self) -> u64 {
        self.tick
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn dwarves(&self) -> &[Dwarf] {
        &self.dwarves
    }

    /// Orders not yet taken by a dwarf, oldest first.
    pub fn pending_orders(&self) -> impl Iterator<Item = &DigOrder> {
        self.orders.iter()
    }

    /// Every block with a dig order, queued or in progress.
    pub fn designated_blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        self.orders
            .iter()
            .map(|o| o.target)
            .chain(self.dwarves.iter().filter_map(Dwarf::job_target))
    }

    /// Checks a dig order without giving it.
    pub fn check_dig(&self, target: Pos) -> Result<(), DigError> {
        self.check_new_order(target)?;
        let goals = dig_spots(&self.world, target);
        if self
            .dwarves
            .iter()
            .any(|d| find_path(&self.world, d.pos, &goals).is_some())
        {
            Ok(())
        } else {
            Err(DigError::Unreachable)
        }
    }

    /// Cells some dwarf can walk to in the current state, for `check_dig_with`.
    pub fn reach(&self) -> Reach {
        let starts: Vec<Pos> = self.dwarves.iter().map(|d| d.pos).collect();
        Reach::new(&self.world, &starts)
    }

    /// Same answer as `check_dig`, given `self.reach()` of this same state: many checks (hover
    /// feedback every frame) then cost one flood fill instead of one path search each.
    pub fn check_dig_with(&self, target: Pos, reach: &Reach) -> Result<(), DigError> {
        self.check_new_order(target)?;
        if dig_spots(&self.world, target)
            .into_iter()
            .any(|p| reach.contains(p))
        {
            Ok(())
        } else {
            Err(DigError::Unreachable)
        }
    }

    fn check_new_order(&self, target: Pos) -> Result<(), DigError> {
        self.check_target(target)?;
        if self.designated_blocks().any(|p| p == target) {
            return Err(DigError::AlreadyOrdered);
        }
        Ok(())
    }

    /// Queues a dig order, or says why it cannot be done.
    pub fn order_dig(&mut self, target: Pos) -> Result<OrderId, DigError> {
        self.check_dig(target)?;
        let id = OrderId(self.next_order);
        self.next_order += 1;
        self.orders.push_back(DigOrder { id, target });
        Ok(id)
    }

    fn check_target(&self, target: Pos) -> Result<(), DigError> {
        if !self.world.in_bounds(target) {
            return Err(DigError::OutOfBounds);
        }
        let kind = self.world.get(target);
        if !kind.is_solid() {
            return Err(DigError::NotSolid);
        }
        if target.y == 0 || kind.dig_hits().is_none() {
            return Err(DigError::Undiggable);
        }
        if self.world.object_at(target.up()).is_some() {
            return Err(DigError::SupportsObject);
        }
        if self.world.ramp(target.up()).is_some() {
            return Err(DigError::SupportsRamp);
        }
        Ok(())
    }

    /// Advances one fixed tick.
    pub fn tick(&mut self) -> TickReport {
        self.tick += 1;
        let mut report = TickReport {
            tick: self.tick,
            ..TickReport::default()
        };
        for i in 0..self.dwarves.len() {
            let before = (
                self.dwarves[i].activity(),
                self.dwarves[i].visual_pos(&self.world),
            );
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
        for change in &report.changed_blocks {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let p = change.pos.offset(dx, dy, dz);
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

    fn update_dwarf(&mut self, i: usize, report: &mut TickReport) {
        if self.dwarves[i].job.is_none() {
            self.take_order(i, report);
        }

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
            return;
        };
        let (id, pos) = (self.dwarves[i].id, self.dwarves[i].pos);
        match &mut job.stage {
            DigStage::Walking { path } => match path
                .front()
                .map(|&next| (next, move_between(&self.world, pos, next)))
            {
                None => {
                    job.stage = DigStage::Digging {
                        hits: 0,
                        until_next: DIG_HIT_TICKS,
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
                Some((_, None)) => {
                    match find_path(&self.world, pos, &dig_spots(&self.world, job.target)) {
                        Some(new_path) => *path = new_path.into(),
                        None => {
                            report.events.push(Event::OrderFailed {
                                order: job.order,
                                target: job.target,
                                reason: DigError::Unreachable,
                            });
                            return;
                        }
                    }
                }
            },
            DigStage::Digging { hits, until_next } => {
                *until_next -= 1;
                if *until_next == 0 {
                    let hits_needed =
                        self.world.get(job.target).dig_hits().expect(
                            "dig target was checked diggable and only its digger removes it",
                        );
                    *hits += 1;
                    *until_next = DIG_HIT_TICKS;
                    report.events.push(Event::DigHit {
                        order: job.order,
                        dwarf: id,
                        target: job.target,
                        hit: *hits,
                        hits_needed,
                    });
                    if *hits >= hits_needed {
                        self.set_block(job.target, BlockKind::Air, report);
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
        self.dwarves[i].job = Some(job);
    }

    fn take_order(&mut self, i: usize, report: &mut TickReport) {
        while let Some(order) = self.orders.pop_front() {
            if let Err(reason) = self.check_target(order.target) {
                report.events.push(Event::OrderFailed {
                    order: order.id,
                    target: order.target,
                    reason,
                });
                continue;
            }
            let dwarf = &self.dwarves[i];
            match find_path(
                &self.world,
                dwarf.pos,
                &dig_spots(&self.world, order.target),
            ) {
                Some(path) => {
                    report.events.push(Event::OrderStarted {
                        order: order.id,
                        dwarf: dwarf.id,
                    });
                    self.dwarves[i].job = Some(DigJob {
                        order: order.id,
                        target: order.target,
                        stage: DigStage::Walking { path: path.into() },
                    });
                    return;
                }
                None => report.events.push(Event::OrderFailed {
                    order: order.id,
                    target: order.target,
                    reason: DigError::Unreachable,
                }),
            }
        }
    }

    fn set_block(&mut self, pos: Pos, kind: BlockKind, report: &mut TickReport) {
        let from = self.world.get(pos);
        if from == kind {
            return;
        }
        self.world.set(pos, kind);
        report.changed_blocks.push(BlockChange {
            pos,
            from,
            to: kind,
        });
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
        let sim = save.sim;
        if !sim.world.is_consistent() {
            return Err(LoadError::Inconsistent(
                "world size and blocks disagree, or a ramp is unsupported",
            ));
        }
        if !sim.dwarves.iter().all(|d| sim.world.in_bounds(d.pos)) {
            return Err(LoadError::Inconsistent("dwarf outside the world"));
        }
        Ok(sim)
    }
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
