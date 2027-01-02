//! What a tick tells: its events, the blocks it changed, the trees it felled.

use serde::{Deserialize, Serialize};

use super::needs::Need;
use super::rooms::Access;
use super::tasks::DigError;
use super::{DwarfId, OrderId};
use crate::world::{Block, ChunkPos, Pos};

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
    /// The bushes picked bare this tick, and those that bear again (`Sim::ripe`).
    pub bushes: Vec<Pos>,
    /// Chunks whose mesh must be rebuilt: the changed and revealed blocks' chunks and any chunk touching them
    /// (face culling and corner shading look one block across chunk borders). Sorted, unique.
    pub changed_chunks: Vec<ChunkPos>,
}
