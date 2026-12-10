//! The simulation: world + dwarves + orders, advanced one fixed tick at a time.

use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::path::{
    MoveKind, Reach, feet_position, find_path, move_between, moves, standing_position,
};
use crate::world::{Block, ChunkPos, Dir, HORIZONTAL, Pos, World};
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
    kind: OrderKind,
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

/// What an order does to its target block. Every kind is dug with the pickaxe from a cell a dwarf
/// can walk to, hit by hit, each block taking its material's hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OrderKind {
    /// Removes the block, from a cell next to it where it is at floor, foot or head level.
    Dig,
    /// The same, for a floor block only (open air above it): a hole or a channel. A dwarf digs it
    /// from a neighbouring cell, never from the cell on it (blocks and dwarves do not fall).
    DigDown,
    /// Turns a block at a dwarf's foot level into a ramp of its material rising towards the
    /// direction, away from him: he works from its low end, on the same level (or from a ramp
    /// leading up to it), and walks up it afterwards. The block above it is dug out first
    /// (headroom), as part of the same order.
    RampUp(Dir),
    /// Turns a block at a dwarf's floor level into a ramp of its material rising towards the
    /// direction, towards him: he works from its high end, one level up (or from a ramp leading
    /// down to it), and walks down it afterwards. The block above it is dug out first.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DigOrder {
    pub id: OrderId,
    pub target: Pos,
    pub kind: OrderKind,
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
    /// Done from any cell a dwarf can reach, the order would cut him off from ground he can walk
    /// to now (see `Sim::check_order`).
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
            DigError::WouldTrap => "the dwarf would be cut off from ground he can reach now",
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

/// 2: blocks are numbers with a shape (ramps), steps have a move kind. 3: orders and jobs have a
/// kind (dig, dig down, ramp up, ramp down).
pub const SAVE_FORMAT: u32 = 3;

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

    /// Every block an order will change, queued or in progress, with the direction of the ramp
    /// it becomes (`None` when it is dug out): a ramp order's target, and the block above it
    /// while that is solid.
    pub fn designations(&self) -> impl Iterator<Item = (Pos, Option<Dir>)> + '_ {
        let queued = self.orders.iter().map(|o| (o.target, o.kind));
        let taken = self
            .dwarves
            .iter()
            .filter_map(|d| d.job.as_ref().map(|j| (j.target, j.kind)));
        queued.chain(taken).flat_map(move |(target, kind)| {
            order_blocks(&self.world, target, kind)
                .into_iter()
                .map(move |p| (p, if p == target { kind.ramp() } else { None }))
        })
    }

    /// Every block with an order, queued or in progress.
    pub fn designated_blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        self.designations().map(|(p, _)| p)
    }

    /// Checks a dig order without giving it.
    pub fn check_dig(&self, target: Pos) -> Result<(), DigError> {
        self.check_order(target, OrderKind::Dig)
    }

    /// Checks an order without giving it. Besides the rules of each kind, an order is refused
    /// when it would trap the dwarf: done from any cell he can reach, the world after it would
    /// cut that cell off from some cell he can walk to now that is still ground to stand on
    /// (`DigError::WouldTrap`). That covers "he could not get back to where he is now", and also
    /// digging himself into a pocket he already stands in. It costs one flood fill of the world
    /// with the order done.
    pub fn check_order(&self, target: Pos, kind: OrderKind) -> Result<(), DigError> {
        self.check_order_with(target, kind, &self.reaches())
    }

    /// Where each dwarf can walk in the current state (one flood fill each), for
    /// `check_order_with`.
    pub fn reaches(&self) -> Vec<Reach> {
        self.dwarves
            .iter()
            .map(|d| Reach::new(&self.world, &[d.pos]))
            .collect()
    }

    /// Same answer as `check_dig`, given `self.reaches()` of this same state.
    pub fn check_dig_with(&self, target: Pos, reaches: &[Reach]) -> Result<(), DigError> {
        self.check_order_with(target, OrderKind::Dig, reaches)
    }

    /// Same answer as `check_order`, given `self.reaches()` of this same state: many checks (hover
    /// feedback every frame) then cost no path search, and a flood fill only for orders that
    /// pass every other rule.
    pub fn check_order_with(
        &self,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        self.check_blocks(target, kind)?;
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        if order_blocks(&self.world, target, kind)
            .iter()
            .any(|p| designated.contains(p))
        {
            return Err(DigError::AlreadyOrdered);
        }
        let after = world_after(&self.world, target, kind);
        let spots = order_spots(&self.world, &after, target, kind);
        if spots.is_empty() && kind.ramp().is_some() {
            return Err(DigError::NoRampSide);
        }
        let mut reached = false;
        for region in reaches {
            if spots.iter().any(|&q| region.contains(q)) {
                reached = true;
                let changed = order_blocks(&self.world, target, kind);
                if !safe_spots(&after, &changed, &spots, region).is_empty() {
                    return Ok(());
                }
            }
        }
        Err(if reached {
            DigError::WouldTrap
        } else {
            DigError::Unreachable
        })
    }

    /// Queues a dig order, or says why it cannot be done.
    pub fn order_dig(&mut self, target: Pos) -> Result<OrderId, DigError> {
        self.order(target, OrderKind::Dig)
    }

    /// Queues an order, or says why it cannot be done (`check_order`).
    pub fn order(&mut self, target: Pos, kind: OrderKind) -> Result<OrderId, DigError> {
        self.check_order(target, kind)?;
        let id = OrderId(self.next_order);
        self.next_order += 1;
        self.orders.push_back(DigOrder { id, target, kind });
        Ok(id)
    }

    /// The rules on the blocks an order changes, whoever does it.
    fn check_blocks(&self, target: Pos, kind: OrderKind) -> Result<(), DigError> {
        match kind {
            OrderKind::Dig => self.check_target(target),
            OrderKind::DigDown => {
                self.check_target(target)?;
                if self.world.is_air(target.up()) {
                    Ok(())
                } else {
                    Err(DigError::NotFloor)
                }
            }
            OrderKind::RampUp(_) | OrderKind::RampDown(_) => {
                let world = &self.world;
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

    /// The path dwarf `i` takes to do an order, or why he cannot: the order's blocks are checked
    /// again (the world may have changed since it was given), then he heads for the nearest cell
    /// he can do it from without being trapped (see `check_order`).
    fn plan(&self, i: usize, target: Pos, kind: OrderKind) -> Result<Vec<Pos>, DigError> {
        self.check_blocks(target, kind)?;
        let at = self.dwarves[i].pos;
        let after = world_after(&self.world, target, kind);
        let spots = order_spots(&self.world, &after, target, kind);
        if spots.is_empty() && kind.ramp().is_some() {
            return Err(DigError::NoRampSide);
        }
        let region = Reach::new(&self.world, &[at]);
        if !spots.iter().any(|&q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        let changed = order_blocks(&self.world, target, kind);
        let safe = safe_spots(&after, &changed, &spots, &region);
        if safe.is_empty() {
            return Err(DigError::WouldTrap);
        }
        find_path(&self.world, at, &safe).ok_or(DigError::Unreachable)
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
                Some((_, None)) => match self.plan(i, job.target, job.kind) {
                    Ok(new_path) => *path = new_path.into(),
                    Err(reason) => {
                        report.events.push(Event::OrderFailed {
                            order: job.order,
                            target: job.target,
                            reason,
                        });
                        return;
                    }
                },
            },
            DigStage::Digging { hits, until_next } => {
                *until_next -= 1;
                if *until_next == 0 {
                    let hits_needed = self.world.get(block).dig_hits().expect(
                        "an order's blocks were checked diggable and only its digger changes them",
                    );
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
                        if block != job.target {
                            // The headroom is clear; the ramp is carved next, from hit 1.
                            self.set_block(block, Block::AIR, report);
                            *hits = 0;
                        } else {
                            let to = match job.kind.ramp() {
                                Some(rise) => Block::ramp(self.world.get(block), rise),
                                None => Block::AIR,
                            };
                            self.set_block(block, to, report);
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

    fn take_order(&mut self, i: usize, report: &mut TickReport) {
        while let Some(order) = self.orders.pop_front() {
            match self.plan(i, order.target, order.kind) {
                Ok(path) => {
                    report.events.push(Event::OrderStarted {
                        order: order.id,
                        dwarf: self.dwarves[i].id,
                    });
                    self.dwarves[i].job = Some(DigJob {
                        order: order.id,
                        target: order.target,
                        kind: order.kind,
                        stage: DigStage::Walking { path: path.into() },
                    });
                    return;
                }
                Err(reason) => report.events.push(Event::OrderFailed {
                    order: order.id,
                    target: order.target,
                    reason,
                }),
            }
        }
    }

    fn set_block(&mut self, pos: Pos, to: Block, report: &mut TickReport) {
        let from = self.world.block(pos);
        if from == to {
            return;
        }
        set_block(&mut self.world, pos, to);
        report.changed_blocks.push(BlockChange { pos, from, to });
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

/// A copy of `world` with an order done (its blocks checked first: see `Sim::check_blocks`).
fn world_after(world: &World, target: Pos, kind: OrderKind) -> World {
    let mut after = world.clone();
    for p in order_blocks(world, target, kind) {
        let to = match kind.ramp() {
            Some(rise) if p == target => Block::ramp(world.get(p), rise),
            _ => Block::AIR,
        };
        set_block(&mut after, p, to);
    }
    after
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

/// The spots in `region` (where a dwarf can walk now) from which, in `after` (the world with the
/// order done, `changed` the blocks it turns), he can still walk to every cell of `region` that is
/// still ground to stand on.
fn safe_spots(after: &World, changed: &[Pos], spots: &[Pos], region: &Reach) -> Vec<Pos> {
    if joined_nearby(after, changed, region) {
        return spots
            .iter()
            .copied()
            .filter(|&q| region.contains(q))
            .collect();
    }
    safe_spots_by_flood(after, spots, region)
}

/// How far around the changed blocks `joined_nearby` looks: horizontally, and up or down.
const NEARBY: (i32, i32) = (6, 3);

/// True when the cells of `region` whose moves an order can change are still joined in `after`
/// by paths that stay near the changed blocks. A move depends only on the blocks at, under and
/// over its two cells, so every other move between cells of `region` is the same in `after`; a
/// path between two cells of `region` that are still standable then only needs its changed
/// moves replaced, by these paths. So every such cell still reaches every other, from any spot:
/// nothing is cut off, and `safe_spots` needs no flood fill of the whole world (the hover check
/// runs every frame). False proves nothing.
fn joined_nearby(after: &World, changed: &[Pos], region: &Reach) -> bool {
    let touched: BTreeSet<Pos> = changed
        .iter()
        .flat_map(|&b| [b.down(), b, b.up()])
        .collect();
    // Every changed move has an end in `touched` and the other next to it (moves go to one of the
    // four neighbours, one level up, down or the same).
    let mut ends: BTreeSet<Pos> = touched
        .iter()
        .flat_map(|&t| {
            HORIZONTAL
                .iter()
                .flat_map(move |&(dx, dz)| [-1, 0, 1].map(|dy| t.offset(dx, dy, dz)))
                .chain([t])
        })
        .filter(|&c| region.contains(c) && after.is_standable(c))
        .collect();
    let Some(&start) = ends.iter().next() else {
        return true;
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

/// `safe_spots` by flood fills of `after` from the spots: exact, whatever the order.
fn safe_spots_by_flood(after: &World, spots: &[Pos], region: &Reach) -> Vec<Pos> {
    // The cells of `region` the order leaves standable; usually every spot is in one region of
    // `after`, so this is one flood fill.
    let keep: Vec<Pos> = region.cells().filter(|&c| after.is_standable(c)).collect();
    let mut regions_after: Vec<Reach> = Vec::new();
    let mut safe = Vec::new();
    for &q in spots.iter().filter(|&&q| region.contains(q)) {
        let k = match regions_after.iter().position(|r| r.contains(q)) {
            Some(k) => k,
            None => {
                regions_after.push(Reach::new(after, &[q]));
                regions_after.len() - 1
            }
        };
        if keep.iter().all(|&c| regions_after[k].contains(c)) {
            safe.push(q);
        }
    }
    safe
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
                            if sim.check_blocks(target, kind).is_err() {
                                continue;
                            }
                            let after = world_after(&sim.world, target, kind);
                            let spots = order_spots(&sim.world, &after, target, kind);
                            if !spots.iter().any(|&q| region.contains(q)) {
                                continue;
                            }
                            let changed = order_blocks(&sim.world, target, kind);
                            checked += 1;
                            if joined_nearby(&after, &changed, region) {
                                shortcut += 1;
                            }
                            assert_eq!(
                                safe_spots(&after, &changed, &spots, region),
                                safe_spots_by_flood(&after, &spots, region),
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
