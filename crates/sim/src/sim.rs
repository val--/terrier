//! The simulation: world + dwarves + the colony's task list, advanced one fixed tick at a time.
//! Orders, the task list and assignment are in `tasks`, the trap rule in `trap`, what a dwarf
//! with no task does in `free_time`, what digging leaves on the ground and the stockpile in
//! `items`, carrying items to the stockpile in `haul`, hunger and sleep in `needs`, how fast a
//! step goes in `pace`, who may stop in a cell in `stops`, saves in `save`. Rooms are in `rooms`:
//! the way in of one in `way_in`, its other ways out in `more`, where they come out in `outlets`,
//! spiral stairs in `spiral`, rooms dug already in `dug`. Laying stones is in `build`, the fill
//! orders in `fill`, adding rock under a world in `deepen`.

mod build;
mod deepen;
mod dug;
mod fill;
mod free_time;
mod haul;
mod items;
mod kept;
mod more;
mod needs;
mod outlets;
mod pace;
mod rooms;
mod save;
mod spiral;
mod stops;
mod tasks;
mod trap;
mod way_in;

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::known::Known;
use crate::path::{MoveKind, Pace, PathSearch, Reach, feet_position, move_between, moves};
use crate::world::{Block, BlockKind, ChunkPos, Dir, Pos, World};
use crate::worldgen::{DEFAULT_SIZE, Land, Rng, generate_land};

pub use dug::DugRoom;
pub use free_time::{
    CHAT_TICKS, ChatPose, GROUP_RADIUS, LONGEST_WALK, LOOKOUT_STEPS, LOOKOUT_TICKS, PAUSE_TICKS,
    Pastime, REST_TICKS, WANDER_STEPS,
};
use free_time::{Doing, FreeTime};
pub use haul::HaulJob;
use items::Items;
pub use items::{ItemKind, STACK_MAX, Stack, StockpileError, holds_items, rest_cell};
use kept::Kept;
pub use more::{MORE_WAYS, MoreWay};
use needs::NeedJob;
pub use needs::{
    EAT_TICKS, FOOD_LOW_DAYS, HUNGER_FULL, HUNGER_LOW, HUNGER_URGENT, MEALS_PER_DAY,
    NEEDS_DAY_TICKS, Need, NeedLevel, Needs, NoFood, SLEEP_FULL, SLEEP_GAIN, SLEEP_LOW,
    SLEEP_URGENT, SLOW_SWING_TICKS, START_FOOD_DAYS,
};
pub use outlets::{Outlet, OutletOf, Place};
use pace::Errand;
pub use rooms::{Access, ROOM_HEIGHTS, RoomAccess, RoomError, RoomPlan, RoomTurn, RoomWish};
pub use save::{LoadError, SAVE_FORMAT};
pub use spiral::{WELL_HEIGHTS, is_landing, is_pillar, is_well, spiral_at};
use stops::{Room, Stops};
pub use tasks::{
    DigError, LADDER_WALLS, OrderKind, Priority, TORCH_STEPS, Task, dig_spots, in_sight, is_floor,
    ladder_steps, ladder_stop_reason, ladder_wall_for, order_spots, wall_column,
};
use tasks::{block_after, check_blocks, order_blocks, torch_side};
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
    /// Chosen as the step starts (`Sim::start_step`). Written only when hurrying.
    #[serde(default, skip_serializing_if = "Pace::unsaved")]
    pace: Pace,
    /// Ticks he waits first, for the one before him on the stairs to be ahead (`Sim::headway`).
    #[serde(default, skip_serializing_if = "pace::no_wait")]
    wait: u32,
}

/// A move in progress: from the dwarf's cell to the next, `elapsed` of `ticks()` ticks done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Movement {
    pub kind: MoveKind,
    pub from: Pos,
    pub to: Pos,
    pub elapsed: u32,
    pub pace: Pace,
    /// He stands in `from` still, for so many ticks.
    pub wait: u32,
}

impl Movement {
    /// How long the whole move takes, in ticks.
    pub fn ticks(&self) -> u32 {
        self.kind.ticks(self.pace)
    }

    /// Fraction done, 0 when it starts, 1 when it ends.
    pub fn progress(&self) -> f32 {
        self.elapsed as f32 / self.ticks() as f32
    }

    /// Feet position `extra_ticks` (fractional) after now, clamped to the move's end.
    pub fn feet_at(&self, world: &World, extra_ticks: f32) -> [f32; 3] {
        let extra = if self.wait > 0 { 0.0 } else { extra_ticks };
        let t = (self.elapsed as f32 + extra) / self.ticks() as f32;
        feet_position(world, self.from, self.to, self.kind, t)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum DigStage {
    Walking {
        path: VecDeque<Pos>,
    },
    /// To the stone he is to lay (`OrderKind::builds`), lying loose or stacked in `from`: it is his from the start.
    Fetching {
        from: Pos,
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
    /// He has the stone to lay with him. Not written when he has none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    stone: bool,
}

impl DigJob {
    /// The block the pickaxe works on now: a ramp order first clears the block above its target
    /// (headroom), then carves the target.
    fn worked_block(&self, world: &World) -> Pos {
        if self.kind.needs_headroom() && world.get(self.target.up()).is_solid() {
            self.target.up()
        } else {
            self.target
        }
    }
}

/// What a dwarf with a job does: a task of the list, hauling an item to the stockpile (a job
/// of its own, not a task), or serving a need (eating, sleeping). Saved as the job itself, so a
/// dig job reads as it always has; a need's is `{"Eat": ...}` or `{"Sleep": ...}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Job {
    Dig(DigJob),
    Haul(HaulJob),
    Need(NeedJob),
}

impl Job {
    fn dig(&self) -> Option<&DigJob> {
        match self {
            Job::Dig(job) => Some(job),
            Job::Haul(_) | Job::Need(_) => None,
        }
    }

    fn haul(&self) -> Option<&HaulJob> {
        match self {
            Job::Haul(job) => Some(job),
            Job::Dig(_) | Job::Need(_) => None,
        }
    }
}

/// Why an idle dwarf is idle (last assignment), or that he steps aside: off a block to be dug,
/// or off a cell another dwarf holds (`stops`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Idle {
    #[default]
    NoTask,
    NoneReachable,
    StepAside,
}

/// What a dwarf does and why, for a "why" panel: plain data; `Sim::why_text` gives the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No free task.
    NoTask,
    /// Free tasks wait, but he has no free spot to work any of them from.
    NoneReachable,
    /// Steps off a block a task changes, so its digger does not wait on him, or off a cell
    /// another dwarf holds (one stopped dwarf per cell, see `stops`).
    StepAside,
    /// Hauls an item of `kind` to the stockpile: walks to it, or `carrying` it, to the stockpile.
    Haul { kind: ItemKind, carrying: bool },
    /// Walks to or works on the task he took: the most urgent he could, then the nearest.
    /// `digging`: he works on it (swings at it); `felling`: it is a tree to fell.
    Task {
        order: OrderId,
        priority: Priority,
        distance: u32,
        digging: bool,
        felling: bool,
        /// The task is to smooth a wall or a floor (`OrderKind::is_smoothing`).
        smoothing: bool,
        /// It is a floor (`OrderKind::SmoothFloor`).
        floor: bool,
        /// The task is to lay a stone (`OrderKind::builds`).
        building: bool,
        /// He goes to fetch the stone.
        fetching: bool,
    },
    /// The block's last hit is held: a dwarf stands on it.
    Waiting { order: OrderId },
    /// Walks to a ration to eat it, or eats it (`eating`).
    Eat { eating: bool },
    /// Walks to where he sleeps, or sleeps (`asleep`).
    Sleep { asleep: bool },
    /// No task for him: free time (see `free_time`). `out_of_reach`: free tasks wait, but he has
    /// no free spot to work any of them from.
    FreeTime {
        pastime: Pastime,
        out_of_reach: bool,
    },
}

/// One dwarf: everything about him lives here, so he can later leave one game for another (his
/// job is the one part tied to this colony). Mood and thoughts will be fields next to `needs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dwarf {
    pub id: DwarfId,
    pub name: String,
    /// Cell the dwarf stands in (feet in this cell, on the block below).
    pub pos: Pos,
    step: Option<Step>,
    job: Option<Job>,
    idle: Idle,
    /// What he does with no job, if anything; never set with a job. Not written when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    doing: Option<Doing>,
    /// His hunger and sleep. Not written when both are full (a save before needs reads so).
    #[serde(default, skip_serializing_if = "Needs::is_full")]
    needs: Needs,
}

impl Dwarf {
    /// The block of the task he has taken, which his pickaxe works on or will: from when he sets out for it.
    pub fn target_block(&self, world: &World) -> Option<Pos> {
        self.dig_job().map(|job| job.worked_block(world))
    }

    pub fn activity(&self) -> Activity {
        match &self.job {
            // For the one before him on the stairs.
            _ if self.step.as_ref().is_some_and(|s| s.wait > 0) => Activity::Idle,
            None if self.step.is_some() => Activity::Walking,
            None => Activity::Idle,
            Some(Job::Dig(DigJob {
                stage: DigStage::Digging { .. },
                ..
            })) => Activity::Digging,
            // A hauler never stands still with his job: he picks up and puts down on arrival.
            Some(Job::Dig(_) | Job::Haul(_)) => Activity::Walking,
            // Eating or asleep, he stands still.
            Some(Job::Need(_)) if self.step.is_none() => Activity::Idle,
            Some(Job::Need(_)) => Activity::Walking,
        }
    }

    /// Ticks until the next pickaxe hit lands, from 1 to `DIG_HIT_TICKS`, while digging; the view
    /// times its swing on it.
    pub fn ticks_to_next_hit(&self) -> Option<u32> {
        match &self.job {
            Some(Job::Dig(DigJob {
                stage: DigStage::Digging { until_next, .. },
                ..
            })) => Some(*until_next),
            _ => None,
        }
    }

    /// What he does now and why.
    pub fn why(&self) -> Why {
        let job = match &self.job {
            Some(Job::Dig(job)) => job,
            Some(Job::Haul(h)) => {
                return Why::Haul {
                    kind: h.kind,
                    carrying: h.carrying,
                };
            }
            Some(Job::Need(NeedJob::Eat { left, .. })) => return Why::Eat { eating: *left > 0 },
            Some(Job::Need(NeedJob::Sleep { asleep, .. })) => {
                return Why::Sleep { asleep: *asleep };
            }
            None => return self.why_idle(),
        };
        match job.stage {
            DigStage::Digging { waiting: true, .. } => Why::Waiting { order: job.order },
            ref stage => Why::Task {
                order: job.order,
                priority: job.priority,
                distance: job.distance,
                digging: matches!(stage, DigStage::Digging { .. }),
                felling: job.kind == OrderKind::Fell,
                smoothing: job.kind.is_smoothing(),
                floor: job.kind == OrderKind::SmoothFloor,
                building: job.kind.builds(),
                fetching: matches!(stage, DigStage::Fetching { .. }),
            },
        }
    }

    /// `why` with no job.
    fn why_idle(&self) -> Why {
        if let Some(doing) = &self.doing {
            return Why::FreeTime {
                pastime: doing.pastime(),
                out_of_reach: self.idle == Idle::NoneReachable,
            };
        }
        match self.idle {
            Idle::NoTask => Why::NoTask,
            Idle::NoneReachable => Why::NoneReachable,
            Idle::StepAside => Why::StepAside,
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

    /// Block of the task he took (walked to or dug), if any.
    pub fn job_target(&self) -> Option<Pos> {
        self.dig_job().map(|j| j.target)
    }

    /// The task he took, as he does it, if any.
    fn dig_job(&self) -> Option<&DigJob> {
        self.job.as_ref().and_then(Job::dig)
    }

    /// His haul, if he hauls an item to the stockpile.
    pub fn haul_job(&self) -> Option<&HaulJob> {
        self.job.as_ref().and_then(Job::haul)
    }

    /// The item he carries, if any.
    pub fn carrying(&self) -> Option<ItemKind> {
        let to_lay = |j: &DigJob| j.stone && !matches!(j.stage, DigStage::Digging { .. });
        if self.dig_job().is_some_and(to_lay) {
            return Some(ItemKind::Stone);
        }
        self.haul_job().filter(|h| h.carrying).map(|h| h.kind)
    }

    /// The cell he goes to after the move under way, if he walks on.
    pub fn next_cell(&self) -> Option<Pos> {
        self.way_on()?.front().copied()
    }

    /// The cells he goes to after the move under way, if he walks on.
    fn way_on(&self) -> Option<&VecDeque<Pos>> {
        match (&self.job, &self.doing) {
            (Some(Job::Dig(job)), _) => match &job.stage {
                DigStage::Walking { path } | DigStage::Fetching { path, .. } => Some(path),
                DigStage::Digging { .. } => None,
            },
            (Some(Job::Haul(job)), _) => Some(job.path()),
            (Some(Job::Need(job)), _) => Some(job.path()),
            (None, doing) => doing.as_ref().and_then(Doing::path),
        }
    }

    /// The move under way, if any.
    pub fn movement(&self) -> Option<Movement> {
        self.step.as_ref().map(|s| Movement {
            kind: s.kind,
            from: self.pos,
            to: s.to,
            elapsed: s.elapsed,
            wait: s.wait,
            pace: s.pace,
        })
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
    /// One of a ladder's orders, `order` (a level, or the dig over its top), failed at `target`
    /// for `reason`, and every order of that ladder not done yet went with it: `dropped` orders
    /// taken off in all, this one included (`Sim::cancelled_with`). Told instead of an
    /// `OrderFailed`. The ladder links levels `from` (the end it is dug from) and `to`; its levels
    /// already dug stay, a ladder from `from` to `reached`, `None` when not one was dug. Its
    /// journal line: `Sim::journal_line`.
    LadderStopped {
        order: OrderId,
        target: Pos,
        reason: DigError,
        from: i32,
        to: i32,
        reached: Option<i32>,
        dropped: u32,
    },
    /// Something came in the way of the room from `low` to `high`, a cavern say: what was left of it is ordered anew, up by
    /// `access`. Told instead of the `OrderFailed` of its orders.
    RoomReplanned {
        low: Pos,
        high: Pos,
        access: Option<Access>,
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
    /// `dwarf` put the last item the stockpile had room for in it: it is full, and `loose` items
    /// it has no room for still lie loose. Once per filling: at the delivery that leaves no room
    /// and no other hauler on his way.
    StockpileFull { dwarf: DwarfId, loose: u32 },
    /// `dwarf`'s `need` fell below its urgent mark: it comes before his work now.
    NeedUrgent { dwarf: DwarfId, need: Need },
    /// `dwarf`'s `need` is empty: starving or exhausted, he swings slower until it is served.
    NeedEmpty { dwarf: DwarfId, need: Need },
    /// `dwarf` left the task he took for his urgent `need`: it is free again.
    TaskLeft {
        order: OrderId,
        dwarf: DwarfId,
        need: Need,
    },
    /// `dwarf` is hungry and no ration lies where he can walk (once, until he finds one).
    NoFood { dwarf: DwarfId },
    /// `dwarf` took a ration in cell `at` and eats it.
    Eating { dwarf: DwarfId, at: Pos },
    /// A ration taken left `rations` in the colony: as many as its dwarves eat in
    /// `FOOD_LOW_DAYS` (told as it falls there), or none.
    FoodLow { rations: u32 },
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
    /// Items appeared, moved or were taken (the views redraw them).
    pub items_changed: bool,
    /// The cells of the trees felled this tick: gone from the world (the views take them away).
    pub felled: Vec<Pos>,
    /// Chunks whose mesh must be rebuilt: the changed and revealed blocks' chunks and any chunk touching them
    /// (face culling and corner shading look one block across chunk borders). Sorted, unique.
    pub changed_chunks: Vec<ChunkPos>,
}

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

/// A cached `Sim::reaches()`: derived state, so two sims that differ only in it are equal.
#[derive(Clone, Debug, Default)]
struct ReachCache(Option<Vec<Reach>>);

impl PartialEq for ReachCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The free orders of rooms refused by the trap rule, which are offered again (`Sim::tried_again`), and the other dwarves'
/// orders they were refused with: refused still as long as these, the world and the regions are the same. Each with whether it was
/// when nobody digs (`Sim::plan`, `stuck`). Derived state.
#[derive(Clone, Debug, Default)]
struct Trapping {
    others: Vec<(Pos, OrderKind)>,
    orders: Vec<((Pos, OrderKind), bool)>,
    /// Where dwarves stand in rooms ordered: there they keep others from cutting ground off (`Sim::cuts_off_leftovers`).
    in_rooms: Vec<Pos>,
}

impl PartialEq for Trapping {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The set of `Sim::leaving_blocks`, with what it was built from: the stamps of the tasks and the world, and the orders
/// being dug, by dwarf. Derived state.
#[derive(Clone, Debug, Default)]
struct LeavingCache(RefCell<Option<(LeavingKey, Arc<BTreeSet<Pos>>)>>);

type LeavingKey = (u64, u64, Vec<OrderId>);

impl PartialEq for LeavingCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A copy of the world to do orders on and undo them, and the arrays of a path search: new ones cost the size of the
/// world, for each dwarf who looks for a task. The copy is the world as long as it has its stamp; a change to the world
/// is made to both (`Sim::change_world`), and one made otherwise, or while the copy is out, only costs a new copy.
/// Derived state.
#[derive(Debug, Default)]
struct KeptScratch {
    world: Option<(u64, World)>,
    path: PathSearch,
}

/// Empty: made again when needed.
impl Clone for KeptScratch {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for KeptScratch {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A kept `PathSearch`: scratch space, so two sims that differ only in it are equal.
#[derive(Debug, Default)]
struct PathCache(PathSearch);

/// Empty: a search reads nothing the ones before it left, and sizes the arrays when they do not fit.
impl Clone for PathCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for PathCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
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

    /// One tick of dwarf `i` digging. Every `swing_ticks` the pickaxe swings: the order is
    /// checked again (`holds_at_swing`); the last hit of a block is held while a dwarf stands on
    /// it, and fails the task when it would trap one (`change_traps`); then the hit lands. A
    /// block's last hit digs or carves it; the target's completes the order. `None` once the
    /// task is done, released or failed.
    fn dig(&mut self, i: usize, mut job: DigJob, report: &mut TickReport) -> Option<DigJob> {
        let DigStage::Digging {
            mut hits,
            mut until_next,
            mut waiting,
        } = job.stage
        else {
            unreachable!("a digging job");
        };
        until_next -= 1;
        if until_next == 0 {
            let block = job.worked_block(&self.world);
            if !self.holds_at_swing(i, &job, report) {
                return None;
            }
            let felling = job.kind == OrderKind::Fell;
            let hits_needed = hits_needed(&self.world, block, job.kind)
                .expect("an order's blocks were checked diggable just now");
            let last = hits + 1 >= hits_needed;
            // A block smoothed stays under who stands on it.
            let smoothing = job.kind.is_smoothing();
            waiting = last && !smoothing && self.someone_on(block, i);
            if waiting {
                // Blocks and dwarves do not fall: hold the last hit until he is off.
                until_next = 1;
            } else {
                let to =
                    match job.kind {
                        OrderKind::Smooth => (self.world.block(block))
                            .with_smooth_sides(torch_side(&self.world, block, self.dwarves[i].pos)),
                        kind => block_after(&self.world, block, job.target, kind),
                    };
                // Felling changes no block: it only adds ground, and traps nobody. Nor does smoothing.
                if last && !felling && !smoothing && self.change_traps(block, to) {
                    if self.tried_again(job.order, DigError::WouldTrap) {
                        self.release(i, &job, report);
                    } else {
                        self.fail_job(i, &job, DigError::WouldTrap, report);
                    }
                    return None;
                }
                let dwarf = self.dwarves[i].id;
                hits += 1;
                until_next = self.swing_ticks(i);
                report.events.push(Event::DigHit {
                    order: job.order,
                    dwarf,
                    target: block,
                    hit: hits,
                    hits_needed,
                });
                if hits >= hits_needed {
                    if felling {
                        self.fell_tree(block, report);
                    } else {
                        self.change_block(block, to, (dwarf, job.order), report);
                    }
                    if block == job.target {
                        self.tasks.retain(|t| t.id != job.order);
                        report.events.push(Event::OrderCompleted {
                            order: job.order,
                            dwarf,
                            target: job.target,
                        });
                        return None;
                    }
                    // The headroom is clear; the ramp is carved next, from hit 1.
                    hits = 0;
                }
            }
        }
        job.stage = DigStage::Digging {
            hits,
            until_next,
            waiting,
        };
        Some(job)
    }

    /// The checks at each swing of dwarf `i` at his job. The first swing makes the order's blocks
    /// and the blocks around them known, as a finished dig does (later swings find nothing new):
    /// orders are checked on the world as known, where the unknown is rock, and a cavern the
    /// swing opens onto may change the verdict, so the order is then planned again, every rule of
    /// `check_order`. Then its blocks' own rules, which another dwarf's work may have broken since
    /// it was taken. False once the task is released or failed: a block is only ever dug or
    /// carved when its order holds on the world as it is around it.
    fn holds_at_swing(&mut self, i: usize, job: &DigJob, report: &mut TickReport) -> bool {
        let cause = (self.dwarves[i].id, job.order);
        let hidden_below = !self.known.contains(job.target.down());
        let mut found = false;
        for b in order_blocks(&self.world, job.target, job.kind) {
            found |= self.reveal_around(b, cause, report);
        }
        if found && self.plan_again(i, job, hidden_below, report).is_none() {
            return false;
        }
        if let Err(reason) = check_blocks(&self.world, job.target, job.kind) {
            self.fail_job(i, job, reason, report);
            return false;
        }
        true
    }

    /// Plans dwarf `i`'s job again, the world having changed: the new path, or `None` once the
    /// task is released (he can no longer reach it; another dwarf may) or failed (nobody can do
    /// it). `hidden_below`: the block under the target was unknown before this swing, so a
    /// missing support is a cavern found below.
    fn plan_again(
        &mut self,
        i: usize,
        job: &DigJob,
        hidden_below: bool,
        report: &mut TickReport,
    ) -> Option<Vec<Pos>> {
        let reason = match self.plan_alone(i, job.target, job.kind) {
            Ok(path) => return Some(path),
            Err(e) if e == DigError::Unreachable || self.tried_again(job.order, e) => {
                self.release(i, job, report);
                return None;
            }
            Err(DigError::NoSupport) if hidden_below => DigError::CavernBelow,
            Err(reason) => reason,
        };
        self.fail_job(i, job, reason, report);
        None
    }

    /// Dwarf `i` gives `job` up: his task stays in the list, for whoever can do it.
    fn release(&mut self, i: usize, job: &DigJob, report: &mut TickReport) {
        self.keep_progress(job);
        report.items_changed |= job.stone;
        self.lay_down(i, Some(job));
        report.events.push(Event::TaskReleased {
            order: job.order,
            dwarf: self.dwarves[i].id,
        });
    }

    /// A dwarf leaves `job`, his task, undone: the hits he landed on its block stay with the task
    /// (`Task::progress`), for whoever takes it next.
    fn keep_progress(&mut self, job: &DigJob) {
        let DigStage::Digging { hits, .. } = job.stage else {
            return;
        };
        if hits == 0 {
            return;
        }
        let block = job.worked_block(&self.world);
        if let Some(task) = self.tasks.iter_mut().find(|t| t.id == job.order) {
            task.progress = Some((block, hits));
        }
    }

    /// Digs or carves `pos` (the dwarf's work, `cause`), then applies the reveal rule around it
    /// (`reveal_around`). A stockpile cell on it leaves the stockpile and items lying on it fall
    /// (`items_after_change`: only the cell above it can lose its ground, a ramp's own cell keeps
    /// the cube under it; haulers on their way to them follow), and rock leaves a stone at the
    /// digger's feet, or the nearest cell where it fits (`Items::landing`).
    fn change_block(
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
        self.truth.set_block(pos, to);
        self.change_world(|w| w.set_block(pos, to));
        report.changed_blocks.push(BlockChange { pos, from, to });
        let revealed = report.revealed.len();
        self.reveal_around(pos, cause, report);
        let changed: Vec<Pos> = [pos]
            .into_iter()
            .chain(report.revealed[revealed..].iter().copied())
            .collect();
        self.update_reaches(&changed);
        let feet = self.dwarves[cause.0.0 as usize].pos;
        if from.kind() == BlockKind::Air || from.is_ladder() {
            // Laid, or a ladder taken down or walled up: its stone came off when it was carved.
            report.items_changed |= self.clear_cell(pos, feet);
            self.unhang_torches(pos, report);
            return;
        }
        if to.is_full() {
            return; // the block stays: nothing falls, no stone comes off it
        }
        report.items_changed |= self.items_after_change(pos);
        if let Some(kind) = ItemKind::from_dug(from.kind()) {
            self.items.drop_at(&self.world, feet, kind);
            report.items_changed = true;
        }
    }

    /// Fells the tree in cell `pos`: it is gone from the world, its trunk and crown with it (they
    /// are derived from it; the cell is ordinary ground of what is under it, a dwarf may stand
    /// there now) and `LOGS_PER_TREE` logs lie in the cell (or where they fit, `Items::landing`).
    /// No block changes, so nothing is revealed and no item falls.
    fn fell_tree(&mut self, pos: Pos, report: &mut TickReport) {
        self.truth.remove_object(pos);
        self.change_world(|w| w.remove_object(pos));
        self.update_reaches(&[pos]);
        report.felled.push(pos);
        for _ in 0..LOGS_PER_TREE {
            self.items.drop_at(&self.world, pos, ItemKind::Log);
        }
        report.items_changed = true;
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
                self.change_world(|w| w.set_block(p, block));
                report.revealed.push(p);
            }
        }
        if found.is_empty() {
            return false;
        }
        self.reach_cache = ReachCache::default();
        self.trapping = Trapping::default();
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

/// Whether dwarves walk on `p` or can get to it: one of the regions `reaches` holds it.
fn walked(reaches: &[Reach], p: Pos) -> bool {
    reaches.iter().any(|r| r.contains(p))
}

/// Hits to take `block`, one of an order's blocks (`order_blocks`): its material's, or
/// `FELL_HITS` for a tree. `None` for a block no pickaxe takes.
fn hits_needed(world: &World, block: Pos, kind: OrderKind) -> Option<u32> {
    match kind {
        OrderKind::Fell => Some(FELL_HITS),
        OrderKind::Smooth | OrderKind::SmoothFloor => Some(SMOOTH_HITS),
        OrderKind::Fill | OrderKind::TakeLadder => Some(BUILD_HITS),
        OrderKind::Build(_) | OrderKind::BuildWind(_) if world.is_air(block) => Some(BUILD_HITS),
        _ => world.get(block).dig_hits(),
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
