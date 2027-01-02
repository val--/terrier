//! The simulation: world + dwarves + the colony's task list, advanced one fixed tick at a time.
//! A dwarf is in `dwarf`, his digging in `dig`, what a tick tells in `report`, what is kept between ticks in `caches`.
//! Orders, the task list and assignment are in `tasks`, the trap rule in `trap`, what a dwarf
//! with no task does in `free_time`, what digging leaves on the ground and the stockpile in
//! `items`, carrying items to the stockpile in `haul`, hunger and sleep in `needs`, how fast a
//! step goes in `pace`, who may stop in a cell in `stops`, when a dwarf may leave what he is at and
//! what he lets go of in `leave`, the berries they pick in `berries`, saves in `save`. Rooms are in `rooms`:
//! the way in of one in `way_in`, its other ways out in `more`, where they come out in `outlets`,
//! spiral stairs in `spiral`, rooms dug already in `dug`. Laying stones is in `build`, the fill
//! orders in `fill`, adding rock under a world in `deepen`.

mod berries;
mod build;
mod caches;
mod deepen;
mod dig;
mod dug;
mod dwarf;
mod fill;
mod free_time;
mod haul;
mod items;
mod kept;
mod leave;
mod more;
mod needs;
mod outlets;
mod pace;
mod report;
mod room_work;
mod rooms;
mod save;
mod spiral;
mod stops;
mod tasks;
mod trap;
mod trials;
mod way_in;
mod way_search;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::known::Known;
use crate::path::{MoveKind, Reach, move_between, moves};
use crate::world::{ChunkPos, Pos, World};
use crate::worldgen::{DEFAULT_SIZE, Land, Rng, generate_land};

pub use berries::{BERRIES_GROW_TICKS, PICK_TICKS};
use caches::{KeptScratch, LeavingCache, PathCache, ReachCache, Trapping};
use dig::hits_needed;
pub use dug::DugRoom;
pub use dwarf::{Activity, Dwarf, Movement, Why};
use dwarf::{DigJob, DigStage, Idle, Job, Step};
use free_time::FreeTime;
pub use free_time::{
    CHAT_TICKS, ChatPose, GROUP_RADIUS, LONGEST_WALK, LOOKOUT_STEPS, LOOKOUT_TICKS, PAUSE_TICKS,
    Pastime, REST_TICKS, WANDER_STEPS,
};
pub use haul::HaulJob;
use items::Items;
pub use items::{ItemKind, STACK_MAX, Stack, StockpileError, holds_items, rest_cell};
use kept::Kept;
pub use more::{MORE_WAYS, MoreWay};
pub use needs::{
    EAT_TICKS, FOOD_LOW_DAYS, HUNGER_FULL, HUNGER_LOW, HUNGER_URGENT, MEALS_PER_DAY,
    NEEDS_DAY_TICKS, Need, NeedLevel, Needs, NoFood, SLEEP_FULL, SLEEP_GAIN, SLEEP_LOW,
    SLEEP_URGENT, SLOW_SWING_TICKS, START_FOOD_DAYS,
};
pub use outlets::{Outlet, OutletOf, Place};
use pace::Errand;
pub use report::{BlockChange, Event, TickReport};
pub use rooms::{Access, ROOM_HEIGHTS, RoomAccess, RoomError, RoomPlan, RoomTurn, RoomWish};
pub use save::{LoadError, SAVE_FORMAT};
pub use spiral::{WELL_HEIGHTS, is_landing, is_pillar, is_well, spiral_at};
use stops::{Room, Stops};
pub use tasks::{
    DigError, LADDER_WALLS, OrderKind, Priority, TORCH_STEPS, Task, dig_spots, in_sight, is_floor,
    ladder_steps, ladder_stop_reason, ladder_wall_for, order_spots, wall_column,
};
use tasks::{block_after, check_blocks, order_blocks};
pub use trap::world_after;
pub use way_in::{RoomLeft, RoomState, RoomWork, WayIn, WayKind};

pub const TICKS_PER_SECOND: u32 = 10;
/// Ticks between two pickaxe hits; the hit lands at the end of the interval.
pub const DIG_HIT_TICKS: u32 = 6;
/// Hits to fell a tree (`OrderKind::Fell`), at the same pace as the pickaxe: 5, as a rock block
/// takes (`BlockKind::dig_hits`), 3 seconds of work. A tree is about a block of wood, and rock is
/// the hardest block, so felling is as long as the longest dig, never longer: it shares the dig
/// orders' class and should not hold a dwarf longer than any of them.
pub const FELL_HITS: u32 = 5;
/// Logs a felled tree leaves on its cell: 3, from a trunk 3 or 4 levels tall (`tree_height`),
/// within one stack (`STACK_MAX`).
pub const LOGS_PER_TREE: u32 = 3;
/// Hits to smooth a wall or a floor (`OrderKind::is_smoothing`), whatever it is made of: a little longer than to dig
/// it out of rock, as care takes time.
pub const SMOOTH_HITS: u32 = 6;
/// Hits to lay a stone (`OrderKind::builds`) or take a ladder's level down.
const BUILD_HITS: u32 = 4;
/// Dwarves in a new game.
pub const START_DWARVES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DwarfId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OrderId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sim {
    seed: u64,
    tick: u64,
    /// The world as it is, unseen parts included.
    truth: Kept<World>,
    /// Which blocks of `truth` the colony has seen.
    known: Known,
    /// The world as the colony knows it (`Known::masked`): every unknown block is rock. Dwarves
    /// plan on it and the views draw it. Not saved: `load_json` rebuilds it.
    #[serde(skip, default = "save::placeholder_world")]
    world: Kept<World>,
    dwarves: Vec<Dwarf>,
    /// Every task not done or failed yet, reserved or not, oldest first.
    tasks: Kept<Vec<Task>>,
    next_order: u64,
    /// The rooms ordered, as long as something of them is left to do (and until the next is ordered).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rooms: Vec<rooms::RoomOrder>,
    /// Those an order of which failed this tick. Empty between ticks.
    #[serde(skip)]
    upset: BTreeSet<OrderId>,
    /// Free time's setting, random stream and chat counts.
    free: FreeTime,
    /// The bushes picked, left out when none is.
    #[serde(default, skip_serializing_if = "berries::Bushes::all_bear")]
    bushes: berries::Bushes,
    /// What lies on the ground. The last field saved.
    items: Items,
    /// `reaches()` as assignment last used it, kept while it holds (`reaches_hold`); dropped when
    /// the world changes. Not saved.
    #[serde(skip)]
    reach_cache: ReachCache,
    #[serde(skip)]
    trapping: Trapping,
    /// The set of blocks tasks take away as last built (`leaving_set`). Not saved.
    #[serde(skip)]
    leaving: LeavingCache,
    /// The path search arrays of the walks to an item, a place or a meal (`walk_to_goal`), kept
    /// from one to the next: new ones cost the size of the world each time. Not saved.
    #[serde(skip)]
    walk_paths: PathCache,
    /// What assignment tries orders on, kept from one pass to the next (`KeptScratch`). Not saved.
    #[serde(skip)]
    scratch: KeptScratch,
    /// Routes chosen as before `MoveKind::cost`: a test switch (`set_route_preference`). Not
    /// saved.
    #[serde(skip)]
    plain_routes: bool,
    /// The cells the dwarves hold (`stops`), built on the first tick. Not saved.
    #[serde(skip)]
    stops: Stops,
    /// Needs turned off: a test switch (`set_needs`). Not saved.
    #[serde(skip)]
    needs_off: bool,
    /// Every step at `Pace::Plain`: a test switch (`set_fast_walk`). Not saved.
    #[serde(skip)]
    one_pace: bool,
}

impl Sim {
    /// A new game as it starts by default: a generated mountainside with no caverns and
    /// `START_DWARVES` dwarves around its spawn point.
    pub fn new(seed: u64) -> Self {
        Self::with_dwarves(seed, START_DWARVES, false)
    }

    /// A generated mountainside, with caverns or not (`worldgen::generate`), with `count` dwarves
    /// (at least one) on the cells nearest its spawn point, their gauges staggered
    /// (`stagger_gauges`), the starting food beside them. With caverns, the colony knows what
    /// `Known::at_start` gives; without, nothing is hidden and it knows the whole world
    /// (`Known::all`).
    pub fn with_dwarves(seed: u64, count: usize, caverns: bool) -> Self {
        Self::with_size(seed, DEFAULT_SIZE, count, caverns)
    }

    /// `with_dwarves` on a world of `size` (`worldgen::check_size` says which sizes generate).
    /// A sim over a hand-built world (`with_world`) keeps full gauges.
    pub fn with_size(seed: u64, size: Pos, count: usize, caverns: bool) -> Self {
        Self::with_land(seed, size, count, caverns, Land::Broken)
    }

    /// `with_size`, the lowland as `land` says.
    pub fn with_land(seed: u64, size: Pos, count: usize, caverns: bool, land: Land) -> Self {
        assert!(count > 0, "a colony needs a dwarf");
        let generated = generate_land(seed, size, caverns, land);
        let spawns = nearest_cells(&generated.world, generated.spawn, count);
        let known = if caverns {
            Known::at_start(&generated.world, &spawns)
        } else {
            Known::all(size)
        };
        let mut sim = Self::with_known(seed, generated.world, known, &spawns);
        sim.stagger_gauges();
        sim.place_start_food(generated.spawn, count);
        sim
    }

    /// A sim over a hand-built world (tests, scenarios), one dwarf per spawn, named from the seed.
    /// The colony knows what `Known::at_start` gives. Panics on a non-standable spawn, or a spawn
    /// given twice (one dwarf per cell).
    pub fn with_world(seed: u64, world: World, spawns: &[Pos]) -> Self {
        let known = Known::at_start(&world, spawns);
        Self::with_known(seed, world, known, spawns)
    }

    /// `with_world`, the colony knowing `known` of it.
    fn with_known(seed: u64, world: World, known: Known, spawns: &[Pos]) -> Self {
        let distinct: BTreeSet<Pos> = spawns.iter().copied().collect();
        assert_eq!(
            distinct.len(),
            spawns.len(),
            "two dwarves spawn on one cell"
        );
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
                    needs: Needs::default(),
                }
            })
            .collect();
        let home = *spawns.first().expect("a colony needs a dwarf");
        Self {
            seed,
            tick: 0,
            world: Kept::new(known.masked(&world)),
            truth: Kept::new(world),
            known,
            dwarves,
            tasks: Kept::new(Vec::new()),
            rooms: Vec::new(),
            upset: BTreeSet::new(),
            next_order: 0,
            free: FreeTime::new(seed, home),
            bushes: berries::Bushes::default(),
            items: Items::default(),
            reach_cache: ReachCache::default(),
            trapping: Trapping::default(),
            leaving: LeavingCache::default(),
            walk_paths: PathCache::default(),
            scratch: KeptScratch::default(),
            plain_routes: false,
            stops: Stops::default(),
            needs_off: false,
            one_pace: false,
        }
    }

    /// A test switch, for the recorded games of `tests/tasks.rs` only; the game never turns it
    /// off. On (the default), every walk, work and free time, takes the cheapest route by
    /// `MoveKind::cost`: flat ground, then ramps, then whole-block climbs, and blocks are dug from
    /// their own level rather than from above (`assign`). Off, routes are chosen
    /// as before that (work walks by duration alone, free-time walks by number of moves), so a
    /// test can pin that it changed which route a dwarf takes and nothing else. Not saved: a
    /// loaded game has it on.
    pub fn set_route_preference(&mut self, on: bool) {
        self.plain_routes = !on;
    }

    /// What a move costs a work walk's path search (`set_route_preference`).
    fn work_move_cost(&self) -> fn(MoveKind) -> u32 {
        if self.plain_routes {
            MoveKind::plain_ticks
        } else {
            MoveKind::cost
        }
    }

    /// What a move costs a free-time walk (`set_route_preference`).
    fn free_move_cost(&self) -> fn(MoveKind) -> u32 {
        if self.plain_routes {
            |_| 1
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

    /// `why` in the HUD's words, the dwarves by name: `chatting with Dagna`, `digging (priority 4,
    /// the nearest: 3 blocks)`, `felling a tree (priority 4, the nearest: 2 blocks)`.
    pub fn why_text(&self, why: Why) -> String {
        let name = |id: DwarfId| self.dwarves[id.0 as usize].name.as_str();
        match why {
            Why::NoTask => "idle, no task".to_owned(),
            Why::NoneReachable => "idle, no task he can reach".to_owned(),
            Why::StepAside => "stepping aside".to_owned(),
            Why::Task {
                priority,
                distance,
                digging,
                felling,
                smoothing,
                floor,
                building,
                fetching,
                ..
            } => format!(
                "{} (priority {}, the nearest: {distance} blocks)",
                match (felling, smoothing, digging) {
                    _ if fetching => "fetching a stone to build with",
                    (_, _, true) if building => "building",
                    (_, _, false) if building => "going to build",
                    (true, _, true) => "felling a tree",
                    (true, _, false) => "going to fell a tree",
                    (_, true, true) if floor => "smoothing the floor",
                    (_, true, false) if floor => "going to smooth the floor",
                    (_, true, true) => "smoothing a wall",
                    (_, true, false) => "going to smooth a wall",
                    (_, _, true) => "digging",
                    (_, _, false) => "going to dig",
                },
                priority.level()
            ),
            Why::Waiting { .. } => "waiting for a dwarf to step off the block".to_owned(),
            Why::Eat { eating: true } => "eating".to_owned(),
            Why::Eat { eating: false } => "going to eat".to_owned(),
            Why::Sleep { asleep: true } => "sleeping".to_owned(),
            Why::Sleep { asleep: false } => "going to sleep".to_owned(),
            Why::Haul { kind, carrying } => {
                if carrying {
                    format!("carrying a {} to the stockpile", kind.name())
                } else {
                    format!("going to fetch a {} for the stockpile", kind.name())
                }
            }
            Why::Berries { picking: true } => "picking berries".to_owned(),
            Why::Berries { picking: false } => "going to pick berries".to_owned(),
            Why::BringBerries => "bringing berries to the food".to_owned(),
            Why::FreeTime {
                pastime,
                out_of_reach,
            } => {
                let what = match pastime {
                    Pastime::Wander => "wandering".to_owned(),
                    Pastime::Join(with) => format!("going to chat with {}", name(with)),
                    Pastime::Chat(with) => format!("chatting with {}", name(with)),
                    Pastime::Rest => "resting".to_owned(),
                };
                if out_of_reach {
                    what + " (no task he can reach)"
                } else {
                    what
                }
            }
        }
    }

    /// Where the dwarves can walk in the current state, for `check_order_with`: one region per
    /// group of dwarves who can walk to each other, each found with one flood fill (so 50
    /// dwarves in one cave cost one). The first holds the first dwarf.
    pub fn reaches(&self) -> Vec<Reach> {
        let mut regions: Vec<Reach> = Vec::new();
        for d in &self.dwarves {
            if !walked(&regions, d.pos) {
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
        self.dwarves.iter().all(|d| walked(reaches, d.pos))
            && reaches
                .iter()
                .all(|r| self.dwarves.iter().any(|d| r.contains(d.pos)))
    }

    /// `reaches()`, copied from the sim's own cache when it holds: no flood fill of the world after
    /// most digs.
    pub fn kept_reaches(&self) -> Vec<Reach> {
        match &self.reach_cache.0 {
            Some(reaches) if self.reaches_hold(reaches) => reaches.clone(),
            _ => self.reaches(),
        }
    }

    /// `self.reaches()`, from the cache when it holds. Give it back with `keep_reaches`.
    fn take_reaches(&mut self) -> Vec<Reach> {
        match self.reach_cache.0.take() {
            Some(reaches) if self.reaches_hold(&reaches) => reaches,
            _ => {
                self.trapping = Trapping::default();
                self.reaches()
            }
        }
    }

    /// Caches `reaches`, `self.reaches()` of this same state.
    fn keep_reaches(&mut self, reaches: Vec<Reach>) {
        self.reach_cache.0 = Some(reaches);
    }

    /// Changes the world as the colony knows it, and the kept copy of it with it (`KeptScratch`).
    fn change_world(&mut self, change: impl Fn(&mut World)) {
        let copy = (self.scratch.world.as_mut()).filter(|(of, _)| *of == self.world.stamp());
        change(&mut self.world);
        if let Some((of, copy)) = copy {
            change(copy);
            *of = self.world.stamp();
        }
    }

    /// A copy of the world to try changes on, the kept one if it can be, with the stamp of the world it copies. Give both
    /// back with `keep_scratch_world`, the changes undone.
    fn take_scratch_world(&mut self) -> (u64, World) {
        match self.scratch.world.take() {
            Some((of, copy)) if of == self.world.stamp() => (of, copy),
            _ => (self.world.stamp(), World::clone(&self.world)),
        }
    }

    fn keep_scratch_world(&mut self, taken: (u64, World)) {
        self.scratch.world = Some(taken);
    }

    /// Brings the cached `reaches()` up to date after the blocks `changed` changed (a block dug
    /// or carved, blocks revealed, a tree felled), with no flood fill of the world unless
    /// the change cuts a region in two or joins two (`trap::update_regions`); then drops it, for a full `reaches()` when next
    /// needed. Kept only when it is `self.reaches()` exactly, regions in the same order: every
    /// dwarf still stands on ground in one, the first dwarf's region first, and so on.
    fn update_reaches(&mut self, changed: &[Pos]) {
        self.trapping = Trapping::default();
        let Some(mut regions) = self.reach_cache.0.take() else {
            return;
        };
        if trap::update_regions(&self.world, changed, &mut regions) && self.in_order(&regions) {
            self.reach_cache.0 = Some(regions);
        }
    }

    /// True when every dwarf stands on ground in one of `regions`, and the regions come in the
    /// order of their first dwarf, each holding one (the order `reaches()` gives).
    fn in_order(&self, regions: &[Reach]) -> bool {
        let mut seen = 0;
        for d in &self.dwarves {
            if !self.world.is_standable(d.pos) {
                return false;
            }
            match regions.iter().position(|r| r.contains(d.pos)) {
                Some(i) if i < seen => {}
                Some(i) if i == seen => seen += 1,
                _ => return false,
            }
        }
        seen == regions.len()
    }

    /// Advances one fixed tick: the dwarves' needs grow, idle dwarves take tasks, then each dwarf
    /// moves, works, eats or sleeps, or spends his free time. The cells the dwarves hold (`stops`) are kept up to date as they go, so
    /// each sees the choices of those before him.
    pub fn tick(&mut self) -> TickReport {
        self.tick += 1;
        let mut report = TickReport {
            tick: self.tick,
            ..TickReport::default()
        };
        if !self.stops.built_for(self.dwarves.len()) {
            self.stops = Stops::new(&self.dwarves);
        }
        self.update_needs(&mut report);
        self.grow_berries(&mut report);
        self.assign(&mut report);
        for i in 0..self.dwarves.len() {
            self.update_dwarf(i, &mut report);
            self.stops.sync(i, &self.dwarves[i]);
        }
        self.leave_shared_cells();
        self.replan_rooms(&mut report);
        report.changed_chunks = self.chunks_to_remesh(&report);
        report
    }

    /// `TickReport::changed_chunks` for the changed and revealed blocks of `report`.
    fn chunks_to_remesh(&self, report: &TickReport) -> Vec<ChunkPos> {
        let changed = report.changed_blocks.iter().map(|c| c.pos);
        let around = changed
            .chain(report.revealed.iter().copied())
            .flat_map(|pos| {
                (-1..=1).flat_map(move |dy| {
                    (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| pos.offset(dx, dy, dz)))
                })
            });
        let chunks: BTreeSet<ChunkPos> = around
            .filter(|&p| self.world.in_bounds(p))
            .map(World::chunk_of)
            .collect();
        chunks.into_iter().collect()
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
    /// for long; that ends his free time. He steps aside to a cell no other dwarf holds
    /// (`room_for`), onto flat ground if he can, as free time keeps off slopes: from a slope (a
    /// ramp whose only way out is the block being dug, say) his free time would walk him back
    /// over the block. With none and free time off (a test switch), or on a spiral staircase, he steps onto any cell off
    /// such a block, held or not. He stays when every move leads onto such a block too.
    fn step_aside(&mut self, i: usize) {
        // A task's blocks are its target and the block over it (`order_blocks`): only one whose
        // target is within two blocks of his cell can change his own or the one under it. So
        // tasks far off (a room waiting for its entrance) cost no set of blocks each tick.
        let at = self.dwarves[i].pos;
        if !(self.tasks.iter()).any(|t| tasks::manhattan(t.target, at) <= 2) {
            return;
        }
        let designated = self.leaving_set();
        let on_task = |c: Pos| designated.contains(&c) || designated.contains(&c.down());
        if !on_task(at) {
            return;
        }
        // On a spiral staircase, one behind the other, there is seldom room near.
        let held_too = !self.free.on() || self.world.wind(at).is_some();
        let room = self.room_for(i).or_else(|| {
            (moves(&self.world, at).filter(|&(q, _)| held_too && !on_task(q)))
                .min_by_key(|&(q, _)| !self.flat(q))
                .map(|(to, kind)| Room::Step(to, kind))
        });
        if let Some(room) = room.or_else(|| self.off_the_dig(i)) {
            self.go_to_room(i, room);
        }
    }

    /// One tick of dwarf `i`: the move under way, then a need that calls (`need_now`), then his
    /// job (the walk to it or the digging, his haul, his meal or sleep), or, with none, stepping
    /// off a block a task changes, then free time. Then, with no job and stopped on a cell
    /// another dwarf holds, he steps off it (`make_room`).
    fn update_dwarf(&mut self, i: usize, report: &mut TickReport) {
        if !self.finish_step(i, report) {
            return;
        }
        self.need_now(i, report);
        match self.dwarves[i].job.take() {
            None => {
                self.step_aside(i);
                if self.free.on() && self.dwarves[i].step.is_none() {
                    self.update_free_time(i, report);
                }
            }
            Some(Job::Dig(job)) => {
                self.dwarves[i].job = match job.stage {
                    DigStage::Walking { .. } => self.walk_to_work(i, job, report),
                    DigStage::Fetching { .. } => self.fetch_stone(i, job, report),
                    DigStage::Digging { .. } => self.dig(i, job, report),
                }
                .map(Job::Dig);
            }
            Some(Job::Haul(job)) => {
                self.dwarves[i].job = self.haul(i, job, report).map(Job::Haul);
            }
            Some(Job::Need(job)) => {
                self.dwarves[i].job = self.need(i, job, report).map(Job::Need);
            }
            Some(Job::Berries(job)) => {
                self.dwarves[i].job = self.gather(i, job, report).map(Job::Berries);
            }
        }
        self.make_room(i);
    }

    /// Carries dwarf `i`'s move under way one tick on. True when he has none left: it ended now
    /// (the next one starts in the same tick, for smooth motion) or he had none.
    fn finish_step(&mut self, i: usize, report: &mut TickReport) -> bool {
        if let Some(&Step {
            to,
            kind,
            pace,
            wait: wait @ 1..,
            ..
        }) = self.dwarves[i].step.as_ref()
        {
            // No longer than he has to: who was before him may have gone elsewhere.
            let wait = (wait - 1).min(self.headway(i, to, kind, pace));
            if let Some(step) = &mut self.dwarves[i].step {
                step.wait = wait;
            }
            return false;
        }
        let dwarf = &mut self.dwarves[i];
        let Some(step) = &mut dwarf.step else {
            return true;
        };
        step.elapsed += 1;
        if step.elapsed < step.kind.ticks(step.pace) {
            return false;
        }
        dwarf.pos = step.to;
        dwarf.step = None;
        // Between two cells of a free-time walk, work comes first, as for an idle dwarf.
        if dwarf.doing.is_some() {
            self.assign_among(vec![i], report);
        }
        true
    }

    /// One tick of dwarf `i`'s walk to the spot of his job: the next move, or at the spot the
    /// digging starts. `None` once the task is released or failed (the way was cut).
    fn walk_to_work(
        &mut self,
        i: usize,
        mut job: DigJob,
        report: &mut TickReport,
    ) -> Option<DigJob> {
        let DigStage::Walking { path } = &mut job.stage else {
            unreachable!("a walking job");
        };
        *path = self.round_sleepers(i, std::mem::take(path).into()).into();
        let Some(&next) = path.front() else {
            // He goes on from the hits a dwarf before him left on the block (`Task::progress`).
            let block = job.worked_block(&self.world);
            let kept = (self.tasks.iter_mut())
                .find(|t| t.id == job.order)
                .and_then(|t| t.progress.take());
            job.stage = DigStage::Digging {
                hits: kept
                    .filter(|&(b, _)| b == block)
                    .map_or(0, |(_, hits)| hits),
                until_next: self.swing_ticks(i),
                waiting: false,
            };
            return Some(job);
        };
        match move_between(&self.world, self.dwarves[i].pos, next) {
            Some(kind) => {
                path.pop_front();
                let errand = if job.stone {
                    Errand::Carry
                } else {
                    Errand::Order
                };
                self.start_step(i, next, kind, errand);
            }
            // The way changed under his feet: plan again from here, and go on at once (he does not
            // stop on a cell he may share).
            None => {
                let path = self.plan_again(i, &job, false, report)?;
                job.stage = DigStage::Walking { path: path.into() };
                return self.walk_to_work(i, job, report);
            }
        }
        Some(job)
    }
}

/// Whether dwarves walk on `p` or can get to it: one of the regions `reaches` holds it.
fn walked(reaches: &[Reach], p: Pos) -> bool {
    reaches.iter().any(|r| r.contains(p))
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
