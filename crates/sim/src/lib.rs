//! Terrier simulation: an engine-free colony sim. No Godot types here; the view reads
//! state and per-tick reports, and sends orders.

pub mod path;
pub mod sim;
pub mod world;
pub mod worldgen;

pub use path::{
    CLIMB_DOWN_TICKS, CLIMB_UP_TICKS, MoveKind, RAMP_DOWN_TICKS, RAMP_UP_TICKS, STEP_TICKS,
};
pub use sim::{
    Activity, BlockChange, DIG_HIT_TICKS, DigError, DigOrder, Dwarf, DwarfId, Event, FixedClock,
    LoadError, Movement, OrderId, OrderKind, SAVE_FORMAT, Sim, TICKS_PER_SECOND, TickReport,
};
pub use world::{
    Block, BlockKind, CHUNK_SIZE, ChunkPos, Dir, ObjectKind, Pos, RayHit, Shape, World, WorldObject,
};
