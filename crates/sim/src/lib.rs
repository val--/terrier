//! Terrier simulation: an engine-free colony sim. No Godot types here; the view reads
//! state and per-tick reports, and sends orders.

pub mod known;
pub mod path;
pub mod sim;
pub mod world;
pub mod worldgen;

pub use known::Known;
pub use path::{
    CLIMB_DOWN_TICKS, CLIMB_UP_TICKS, MoveKind, RAMP_DOWN_TICKS, RAMP_UP_TICKS, STEP_TICKS,
};
pub use sim::{
    Activity, BlockChange, ChatPose, DIG_HIT_TICKS, DigError, Dwarf, DwarfId, Event, FELL_HITS,
    FixedClock, HaulJob, ItemKind, LOGS_PER_TREE, LoadError, Movement, OrderId, OrderKind, Pastime,
    Priority, SAVE_FORMAT, STACK_MAX, START_DWARVES, Sim, Stack, StockpileError, TICKS_PER_SECOND,
    Task, TickReport, Why,
};
pub use world::{
    Block, BlockKind, CHUNK_SIZE, CROWN_LEVELS, ChunkPos, Dir, ObjectKind, Pos, RayHit, Shape,
    TREE_HEIGHTS, World, WorldObject, tree_height, tree_variant,
};
