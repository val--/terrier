//! Terrier simulation: an engine-free colony sim. No Godot types here; the view reads
//! state and per-tick reports, and sends orders.

pub mod day;
pub mod known;
pub mod level;
pub mod lookout;
pub mod path;
pub mod sim;
pub mod wild;
pub mod world;
pub mod worldgen;

pub use known::Known;
pub use level::{Level, count_levels_from, level_zero, meadow};
pub use lookout::lookout;
pub use path::{
    CLIMB_DOWN_TICKS, CLIMB_UP_TICKS, FAST_STEP_TICKS, LADDER_STEP_TICKS, MoveKind,
    PLAIN_RAMP_DOWN_TICKS, Pace, RAMP_DOWN_TICKS, RAMP_UP_TICKS, STEP_TICKS,
};
pub use sim::{
    Access, Activity, BERRIES_GROW_TICKS, BlockChange, ChatPose, DIG_HIT_TICKS, DigError, DugRoom,
    Dwarf, DwarfId, EAT_TICKS, Event, FELL_HITS, FOOD_LOW_DAYS, FixedClock, HUNGER_FULL,
    HUNGER_LOW, HUNGER_URGENT, HaulJob, ItemKind, LOGS_PER_TREE, LoadError, MEALS_PER_DAY,
    MORE_WAYS, MoreWay, Movement, NEEDS_DAY_TICKS, Need, NeedLevel, Needs, NoFood, OrderId,
    OrderKind, Outlet, OutletOf, PICK_TICKS, Pastime, Place, Priority, ROOM_HEIGHTS, RoomAccess,
    RoomError, RoomLeft, RoomPlan, RoomState, RoomTurn, RoomWish, RoomWork, SAVE_FORMAT,
    SLEEP_FULL, SLEEP_GAIN, SLEEP_LOW, SLEEP_URGENT, SLOW_SWING_TICKS, SMOOTH_HITS, STACK_MAX,
    START_DWARVES, START_FOOD_DAYS, Sim, Stack, StockpileError, TICKS_PER_SECOND, TORCH_STEPS,
    Task, TickReport, WELL_HEIGHTS, WayIn, WayKind, Why, in_sight, is_floor, is_landing, is_pillar,
    is_well, ladder_steps, ladder_stop_reason, ladder_wall_for, spiral_at, wall_column,
};
pub use world::{
    Block, BlockKind, CHUNK_SIZE, CROWN_LEVELS, ChunkPos, Dir, ObjectKind, Pos, RayHit, Shape,
    TREE_HEIGHTS, TREE_LEVELS, Torch, Wind, World, WorldObject, tree_height, tree_variant,
};
