//! Orders and the colony's task list: the rules an order must pass (`Sim::check_order`), and
//! the assignment of free tasks to idle dwarves (`Sim::assign`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::rooms::in_box;
use super::trap::{
    changes, do_orders, joined_after, stays_joined, undo_orders, update_regions, world_after,
};
use super::{
    DigJob, DigStage, DwarfId, Event, Idle, Job, OrderId, RoomTurn, Sim, TickReport, walked,
};
use crate::level::Level;
use crate::path::{MoveKind, PathSearch, Reach, STEP_TICKS, move_between};
use crate::world::{
    Block, BlockKind, Dir, HORIZONTAL, ObjectKind, Pos, Wind, World, grid_index, grid_volume,
};

/// What an order does to its target block. Every kind is dug with the pickaxe from a cell a dwarf
/// can walk to, hit by hit, each block taking its material's hits; a tree is felled the same way,
/// in `FELL_HITS` hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "SavedOrderKind")]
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
    /// Fells the tree standing in the target cell (open air: the order's "block" is the tree's
    /// base), from a cell next to it as for a dig. The tree is gone, trunk and crown on every
    /// level at once, its cell ordinary ground of what is under it, and `LOGS_PER_TREE` logs lie
    /// there. It changes no block, so it can trap nobody: taking a tree away only adds ground to
    /// stand on.
    Fell,
    /// Carves a cube into one level of a ladder (`Shape::Ladder`) of its material
    /// (`BlockKind::cut_into`), its ladder against the wall the direction names (the same for
    /// every level of one ladder, `ladder_steps`): from a cell next to it as for a dig, from on top
    /// of it (the ladder is dug on down from the level above), or from the ladder under it (dug on
    /// up). A rock block gives its stone as a dig does. Every level of a ladder is one such order
    /// (`ladder_steps`). Saved as `{"Ladder": wall}`; format 10 saved it as "Spiral" (its first
    /// lot's name), with no wall: read as `Dir::PlusX`, then given its wall on load (`save.rs`).
    Ladder(Dir),
    /// Turns a block into a flight of a room's stairs (`Shape::Step`) rising towards the direction, its headroom
    /// dug first, as for a ramp: from its foot, its head or its sides, whichever a dwarf gets to. Given with a room
    /// only (`Sim::order_room`), so it waits for a way in rather than being refused.
    Step(Dir),
    /// Digs a block over open air from the floor under it, however high: what is left of a room's ceiling where nobody
    /// gets to it any more. Never given: a room's dig becomes one (`Sim::bring_down`).
    BringDown,
    /// Lays a stone in an open cell, or in a ladder's level (its shaft walled up): a dressed block (`Block::smooth`). The dwarf
    /// fetches the stone first (`build`), then works from a cell beside it as for a dig. A room's only.
    Fill,
    /// Lays a stone as a flight of stairs rising towards the direction, on a block, its headroom dug first when there is
    /// rock over it. As `Fill` in all else, given alone too.
    Build(Dir),
    /// Turns a block into a quarter of a spiral staircase (`Shape::Wind`), its headroom dug first. A room's only.
    Wind(Wind),
    /// Lays a stone as one, in an open cell. As `Fill` in all else.
    BuildWind(Wind),
    /// Takes a ladder's top level down: its cell is open then. For a room made larger over its own ladder only.
    TakeLadder,
    /// Works the sides of a wall smooth (`Shape::Smooth`), a cube beside a cell a dwarf can stand in,
    /// from such a cell on its level, in `SMOOTH_HITS` hits. The block stays: it opens nothing, gives
    /// nothing and traps nobody.
    Smooth,
    /// Works the top of a floor smooth, under a roof (`is_floor`), from a cell beside the one on it. As
    /// `Smooth` in all else; dwarves walk and stand there meanwhile.
    SmoothFloor,
}

/// How an `OrderKind` is read from a save: as it is written, or a format 10 ladder level (no
/// wall yet, see `OrderKind::Ladder`).
#[derive(Deserialize)]
enum SavedOrderKind {
    Dig,
    DigDown,
    RampUp(Dir),
    RampDown(Dir),
    Fell,
    Ladder(Dir),
    Step(Dir),
    BringDown,
    Fill,
    Build(Dir),
    Wind(Wind),
    BuildWind(Wind),
    TakeLadder,
    Spiral,
    Smooth,
    SmoothFloor,
}

impl From<SavedOrderKind> for OrderKind {
    fn from(saved: SavedOrderKind) -> Self {
        match saved {
            SavedOrderKind::Dig => OrderKind::Dig,
            SavedOrderKind::DigDown => OrderKind::DigDown,
            SavedOrderKind::RampUp(d) => OrderKind::RampUp(d),
            SavedOrderKind::RampDown(d) => OrderKind::RampDown(d),
            SavedOrderKind::Fell => OrderKind::Fell,
            SavedOrderKind::Ladder(wall) => OrderKind::Ladder(wall),
            SavedOrderKind::BringDown => OrderKind::BringDown,
            SavedOrderKind::Fill => OrderKind::Fill,
            SavedOrderKind::Build(d) => OrderKind::Build(d),
            SavedOrderKind::Wind(w) => OrderKind::Wind(w),
            SavedOrderKind::BuildWind(w) => OrderKind::BuildWind(w),
            SavedOrderKind::TakeLadder => OrderKind::TakeLadder,
            SavedOrderKind::Step(d) => OrderKind::Step(d),
            SavedOrderKind::Spiral => OrderKind::Ladder(Dir::PlusX),
            SavedOrderKind::Smooth => OrderKind::Smooth,
            SavedOrderKind::SmoothFloor => OrderKind::SmoothFloor,
        }
    }
}

impl OrderKind {
    /// The direction the ramp the order carves rises towards, `None` for digs.
    pub const fn ramp(self) -> Option<Dir> {
        match self {
            OrderKind::RampUp(d)
            | OrderKind::RampDown(d)
            | OrderKind::Step(d)
            | OrderKind::Build(d) => Some(d),
            OrderKind::BringDown
            | OrderKind::Fill
            | OrderKind::Wind(_)
            | OrderKind::BuildWind(_)
            | OrderKind::TakeLadder
            | OrderKind::Dig
            | OrderKind::DigDown
            | OrderKind::Fell
            | OrderKind::Ladder(_)
            | OrderKind::Smooth
            | OrderKind::SmoothFloor => None,
        }
    }

    /// A flight of stairs or a quarter of a spiral, carved or built.
    pub const fn is_step(self) -> bool {
        matches!(self, OrderKind::Step(_) | OrderKind::Build(_)) || self.winding().is_some()
    }

    /// The quarter of a spiral staircase it makes.
    pub const fn winding(self) -> Option<Wind> {
        match self {
            OrderKind::Wind(w) | OrderKind::BuildWind(w) => Some(w),
            _ => None,
        }
    }

    /// One walks on what it makes: the block over it is dug out first.
    pub const fn needs_headroom(self) -> bool {
        self.ramp().is_some() || self.winding().is_some()
    }

    /// It lays a stone, which a dwarf brings.
    pub const fn builds(self) -> bool {
        matches!(
            self,
            OrderKind::Fill | OrderKind::Build(_) | OrderKind::BuildWind(_)
        )
    }

    /// The wall of the ladder level the order carves, `None` for any other order.
    pub const fn ladder_wall(self) -> Option<Dir> {
        match self {
            OrderKind::Ladder(wall) => Some(wall),
            _ => None,
        }
    }

    /// The block stays where it is, a side or its top smooth.
    pub const fn is_smoothing(self) -> bool {
        matches!(self, OrderKind::Smooth | OrderKind::SmoothFloor)
    }

    /// A ladder level (`OrderKind::Ladder`).
    pub const fn is_ladder(self) -> bool {
        self.ladder_wall().is_some()
    }
}

/// The walls a ladder may stand against, first to last when several hold it as well
/// (`ladder_wall_for`): east and north first, the far sides of its shaft from the 3D view's
/// starting camera (it looks from the south-west), so a ladder seen down its shaft from there is
/// in sight.
pub const LADDER_WALLS: [Dir; 4] = [Dir::PlusX, Dir::MinusZ, Dir::PlusZ, Dir::MinusX];

/// The wall for a ladder whose levels are the blocks `cells` (one column), as `world` is: the
/// side with a cube beside it on the most of them, ties in `LADDER_WALLS` order. Chosen once, when
/// the ladder is ordered (`ladder_steps`; a format 10 save's ladders on load), so a ladder dug into
/// a mountain's face stands against the rock, and nothing dug beside it later moves it.
pub fn ladder_wall_for(world: &World, cells: &[Pos]) -> Dir {
    let held = |d: Dir| {
        let (dx, dz) = d.delta();
        (cells.iter())
            .filter(|p| world.is_full(p.offset(dx, 0, dz)))
            .count()
    };
    let mut best = (LADDER_WALLS[0], held(LADDER_WALLS[0]));
    for d in LADDER_WALLS {
        let n = held(d);
        if n > best.1 {
            best = (d, n);
        }
    }
    best.0
}

/// The steps of a ladder of `levels` levels on the map cell `cell` (the cell at the level
/// it was ordered on: a wall there is block `cell`, a floor is the air over a cube), going down
/// or up, in the order they are given. Down: `cell` is dug first when solid, then each block
/// under it carved into a ladder, down to `levels` levels below; it links `cell.y - levels` to
/// `cell.y`. Up: `cell` and the blocks above it carved, up to `levels - 1` above, then the
/// block over the top one dug when solid (the way out); it links `cell.y` to `cell.y + levels`.
/// An open floor cannot be carved: going up from one is refused (`NotSolid`), as in Dwarf
/// Fortress, where a way up is dug into a wall. Every level is carved against one wall: that of
/// the ladder block right under its foot or over its top when it goes on from one, else the one
/// `ladder_wall_for` gives its levels now (`Sim::order_ladder` also goes on from a ladder ordered
/// and not yet dug).
pub fn ladder_steps(world: &World, cell: Pos, levels: i32, up: bool) -> Vec<(Pos, OrderKind)> {
    let carved: Vec<Pos> = if up {
        (0..levels).map(|k| cell.offset(0, k, 0)).collect()
    } else {
        (1..=levels).map(|k| cell.offset(0, -k, 0)).collect()
    };
    let (low, high) = (
        carved.iter().map(|p| p.y).min(),
        carved.iter().map(|p| p.y).max(),
    );
    let joined = [low.map(|y| y - 1), high.map(|y| y + 1)]
        .into_iter()
        .flatten()
        .find_map(|y| world.ladder_wall(Pos::new(cell.x, y, cell.z)));
    let wall = joined.unwrap_or_else(|| ladder_wall_for(world, &carved));
    let carve = |p: Pos| (p, OrderKind::Ladder(wall));
    let dig = |p: Pos| world.get(p).is_solid().then_some((p, OrderKind::Dig));
    if up {
        (carved.into_iter().map(carve))
            .chain(dig(cell.offset(0, levels, 0)))
            .collect()
    } else {
        (dig(cell).into_iter())
            .chain(carved.into_iter().map(carve))
            .collect()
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
    /// The hits already landed on one of its blocks (the tree, for a felling) by a dwarf who
    /// left it before the block went (for a need, or it went out of his reach): whoever digs it
    /// next goes on from there. Kept here while no dwarf digs it, in his job while one does.
    /// Saved, left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<(Pos, u32)>,
    /// The room it is part of, and its turn there (`rooms`). Saved, left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<RoomTurn>,
}

impl Task {
    /// Whether it is part of the room `room`.
    pub(super) fn in_room(&self, room: OrderId) -> bool {
        self.room.is_some_and(|r| r.room == room)
    }
}

/// Why a dig order is refused (when given) or abandoned (when started).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DigError {
    OutOfBounds,
    NotSolid,
    /// The bottom layer (y = 0) is bedrock.
    Undiggable,
    /// A boulder rests on the block.
    SupportsObject,
    /// A tree stands on the block: felling it comes first (its trunk and crown go with it).
    UnderTree,
    /// A ramp rests on the block: dig the ramp first.
    SupportsRamp,
    AlreadyOrdered,
    /// No dwarf can reach a cell next to the block now (when taking a task: this dwarf cannot).
    /// When an order is given it refuses nothing (`refuses`): the order is queued and waits until
    /// digging opens a way in.
    Unreachable,
    /// Ramp orders: the block is a ramp already.
    AlreadyRamp,
    /// Ramp orders and ladder levels: no cube under the block for the ramp to rest on (or, for a
    /// ladder level, no cube and no ladder level).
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
    /// Ramp orders and ladder levels, when started: the first swing found that the block under
    /// it, unknown when it was ordered, is open space, a cavern (`NoSupport` once known).
    CavernBelow,
    /// Fell: no tree stands in the cell.
    NoTree,
    /// Any order on a ladder's block, or a ramp order whose headroom is one: a ladder
    /// passes there.
    OnLadder,
    /// Dig, dig down: a ladder rests on the block.
    SupportsLadder,
    /// Smooth, SmoothFloor: it is smooth already.
    AlreadySmooth,
    /// Smooth: no cell to stand in beside the block, on its level: it is no wall of a room.
    NotWall,
    /// SmoothFloor: not `is_floor`.
    NotRoomFloor,
    /// Fill, Build: there is a block already.
    NotOpen,
    /// Fill, Build: a tree or a boulder stands in the cell, or a ramp or a ladder under it needs it open.
    InTheWay,
    /// Fill, where the player asks: no block under the cell or beside it.
    NothingHolds,
    /// TakeLadder: no ladder there.
    NoLadder,
}

impl fmt::Display for DigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DigError::OutOfBounds => "outside the world",
            DigError::NotSolid => "nothing to dig there",
            DigError::Undiggable => "bedrock cannot be dug",
            DigError::SupportsObject => "something rests on this block",
            DigError::UnderTree => "a tree stands on it: fell the tree first",
            DigError::SupportsRamp => "a ramp rests on this block",
            DigError::AlreadyOrdered => "already ordered",
            DigError::Unreachable => "no dwarf can reach it",
            DigError::AlreadyRamp => "it is a ramp already",
            DigError::NoSupport => "nothing solid under it",
            DigError::HeadroomBlocked => "something rests on the block above it",
            DigError::NotFloor => "dig down takes a floor block, with open air above",
            DigError::NoRampSide => "no dwarf can stand at the end it is carved from",
            DigError::WouldTrap => "a dwarf would be cut off from ground he can reach now",
            DigError::CavernBelow => "nothing solid under it: a cavern below",
            DigError::NoTree => "no tree to fell there",
            DigError::OnLadder => "a ladder passes there",
            DigError::SupportsLadder => "a ladder rests on this block",
            DigError::AlreadySmooth => "it is smooth already",
            DigError::NotWall => "smoothing takes a wall, with open ground beside it",
            DigError::NotRoomFloor => {
                "smoothing takes a floor under a roof, with nothing built on it"
            }
            DigError::NotOpen => "there is a block there already",
            DigError::InTheWay => "something is in the way there",
            DigError::NothingHolds => "no rock under it or beside it to hold a stone",
            DigError::NoLadder => "no ladder there",
        })
    }
}

impl std::error::Error for DigError {}

/// Why a ladder stops at its step `step` (a level, or the dig at one end), `reason` its refusal
/// or failure, located by absolute level, as the HUD names levels: "open air under level 5" (no
/// cube under a level, open air there), "a cavern opens under level 5" (found by its first swing),
/// "open air at level 4" (the level itself is open), else the reason and its level. `world` as the
/// colony knows it.
pub fn ladder_stop_reason(world: &World, step: Pos, reason: DigError) -> String {
    let y = Level(step.y);
    match reason {
        DigError::CavernBelow => format!("a cavern opens under level {y}"),
        DigError::NoSupport if world.is_air(step.down()) => format!("open air under level {y}"),
        DigError::NoSupport => format!("nothing solid under level {y}"),
        DigError::NotSolid => format!("open air at level {y}"),
        e => format!("{e}, at level {y}"),
    }
}

impl DigError {
    /// Whether this answer of a check (`Sim::check_order`) refuses the order: true for every
    /// reason but `Unreachable`. An order no dwarf can reach now is given all the same
    /// (`Sim::order`): it waits in the task list, passed by in assignment at no cost (`assign`),
    /// until a cell to work it from joins ground a dwarf walks on.
    pub const fn refuses(self) -> bool {
        !matches!(self, DigError::Unreachable)
    }
}

/// The cells an order can be worked from (`order_spots`), split by whether they stand on a
/// block a task changes.
struct Spots {
    free: Vec<Pos>,
    on_task: Vec<Pos>,
}

/// What `plan` reuses from one call to the next within one assignment pass (or one re-plan),
/// where neither the world, the dwarves' cells nor the task list change, except for tasks that
/// fail.
struct Planning {
    /// A copy of the world: orders are done on it for a check, then undone (`Sim::take_scratch_world`).
    scratch: World,
    /// The stamp of the world `scratch` copies.
    scratch_of: u64,
    /// By task target (no two tasks share one): why its blocks refuse it (`check_blocks`), or
    /// whether it has `order_spots`, those not on a block a task changes and those on one.
    /// Redone when a task fails.
    spots: BTreeMap<Pos, Result<Spots, DigError>>,
    /// `Sim::leaving_blocks`, for `spots`.
    designated: Arc<BTreeSet<Pos>>,
    /// The blocks the orders of the last trap check that passed change, and what they become
    /// (`changes`): the world with them done traps nobody.
    safe: Option<BTreeMap<Pos, Block>>,
    path: PathSearch,
}

impl Planning {
    /// With what `sim` keeps for it: give it back with `end`.
    fn new(sim: &mut Sim) -> Self {
        let (scratch_of, scratch) = sim.take_scratch_world();
        Self {
            designated: sim.leaving_set(),
            scratch,
            scratch_of,
            spots: BTreeMap::new(),
            safe: None,
            path: std::mem::take(&mut sim.scratch.path),
        }
    }

    fn end(self, sim: &mut Sim) {
        sim.keep_scratch_world((self.scratch_of, self.scratch));
        sim.scratch.path = self.path;
    }

    /// Why the order's blocks refuse it (`check_blocks`), or its `order_spots`: those free, not
    /// on a block a task changes nor on top of one (he would stand on it while it is dug), and
    /// those on one.
    fn spots(&mut self, world: &World, target: Pos, kind: OrderKind) -> Result<&Spots, DigError> {
        let Self {
            scratch,
            designated,
            ..
        } = self;
        let spots = self.spots.entry(target).or_insert_with(|| {
            check_blocks(world, target, kind)?;
            let mut undo = Vec::new();
            do_orders(scratch, &[(target, kind)], &mut undo);
            let spots = order_spots(world, scratch, target, kind);
            undo_orders(scratch, &mut undo);
            // A ladder's level is carved from on top of it: that spot stays ground.
            let carved_under =
                |q: &Pos| (kind.is_ladder() || world.is_ladder(target)) && q.down() == target;
            let (on_task, free) = (spots.into_iter()).partition(|q| {
                designated.contains(q) || (designated.contains(&q.down()) && !carved_under(q))
            });
            Ok(Spots { free, on_task })
        });
        spots.as_ref().map_err(|e| *e)
    }

    /// After a task failed: its blocks are free again.
    fn task_failed(&mut self, sim: &Sim) {
        self.designated = sim.leaving_set();
        self.spots.clear();
    }

    /// True when doing `others` (the other dwarves' jobs, in dwarf order), then the order, would
    /// trap a dwarf: the trap rule of `Sim::check_order` over `reaches`. When the world with
    /// `others` done is the last one found safe, as it is after each task taken, `joined_after`
    /// looks at the order's own blocks only; the whole check runs when that proves nothing.
    fn traps(
        &mut self,
        others: &[(Pos, OrderKind)],
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> bool {
        let scratch = &mut self.scratch;
        let mut undo = Vec::new();
        do_orders(scratch, others, &mut undo);
        let known_safe = (self.safe.as_ref()).is_some_and(|safe| *safe == changes(scratch, &undo));
        let own_blocks = match check_blocks(scratch, target, kind) {
            Ok(()) => order_blocks(scratch, target, kind),
            Err(_) => Vec::new(),
        };
        let touched: Vec<(Pos, bool)> = (own_blocks.iter())
            .flat_map(|&b| [b.down(), b, b.up()])
            .map(|t| (t, scratch.is_standable(t)))
            .collect();
        do_orders(scratch, &[(target, kind)], &mut undo);
        let joined = (known_safe && joined_after(scratch, &own_blocks, &touched, reaches)) || {
            let changed: Vec<Pos> = undo.iter().map(|&(p, _)| p).collect();
            reaches.iter().all(|r| stays_joined(scratch, &changed, r))
        };
        if joined {
            self.safe = Some(changes(scratch, &undo));
        }
        undo_orders(scratch, &mut undo);
        !joined
    }
}

impl Sim {
    /// The dwarf who took the task, if any.
    pub fn reserved_by(&self, order: OrderId) -> Option<DwarfId> {
        self.dwarves
            .iter()
            .find(|d| d.dig_job().is_some_and(|j| j.order == order))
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

    /// The ladder `cell` is part of, read from the blocks: the column of ladder blocks, built or
    /// ordered (`OrderKind::Ladder`), through `cell` or, for its open top, through the block
    /// under it; lowest first. `None` when there is none.
    pub fn ladder_at(&self, cell: Pos) -> Option<Vec<Pos>> {
        let part = |p: Pos| {
            self.world.in_bounds(p)
                && (self.world.is_ladder(p)
                    || (self.tasks.iter()).any(|t| t.target == p && t.kind.is_ladder()))
        };
        let mut low = [cell, cell.down()].into_iter().find(|&p| part(p))?;
        while part(low.down()) {
            low = low.down();
        }
        Some(
            (0..)
                .map(|k| low.offset(0, k, 0))
                .take_while(|&p| part(p))
                .collect(),
        )
    }

    /// Every block a task will change, reserved or not, with the direction of the ramp it
    /// becomes (`None` when it is dug out or carved into a ladder): a ramp order's target, and
    /// the block above it while that is solid.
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

    /// Those a task takes away or carves, which nobody should stand on: not the walls and floors to smooth, which stay (a
    /// room whose whole floor is ordered would leave no spot to work it from); nor a room's level whose
    /// turn has not come (`later_turns`), which those over it are dug from, but for a block a dwarf digs already.
    pub(super) fn leaving_blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        let later = self.later_turns();
        let dug: Vec<OrderId> = self.orders_dug().collect();
        (self.tasks.iter())
            .filter(move |t| !t.kind.is_smoothing() && (!later(t) || dug.contains(&t.id)))
            .flat_map(|t| order_blocks(&self.world, t.target, t.kind))
    }

    /// The orders whose block a dwarf digs now, by dwarf.
    fn orders_dug(&self) -> impl Iterator<Item = OrderId> + '_ {
        (self.dwarves.iter())
            .filter_map(|d| d.dig_job())
            .filter(|j| matches!(j.stage, DigStage::Digging { .. }))
            .map(|j| j.order)
    }

    /// `leaving_blocks` as a set, the one kept when nothing it is made from has changed: every walk, bed and assignment asks
    /// for it, and it can hold hundreds of blocks.
    pub(super) fn leaving_set(&self) -> Arc<BTreeSet<Pos>> {
        let key = (
            self.tasks.stamp(),
            self.world.stamp(),
            self.orders_dug().collect(),
        );
        let mut kept = self.leaving.0.borrow_mut();
        match &*kept {
            Some((of, blocks)) if *of == key => blocks.clone(),
            _ => {
                let blocks: Arc<BTreeSet<Pos>> = Arc::new(self.leaving_blocks().collect());
                *kept = Some((key, blocks.clone()));
                blocks
            }
        }
    }

    /// True when a task changes `block` and waits for a way in: no cell next to its target is
    /// ground a dwarf walks on (`reaches`, `self.reaches()` of this state), so assignment passes
    /// it by until digging opens one (a room ordered in the rock before its entrance).
    pub fn waits_for_way_in(&self, block: Pos, reaches: &[Reach]) -> bool {
        (self.tasks.iter())
            .filter(|t| order_blocks(&self.world, t.target, t.kind).contains(&block))
            .any(|t| out_of_reach(&self.world, t.target, t.kind, reaches))
    }

    /// The blocks of every task a dwarf has taken (as `designations` lists them), each with the
    /// index of that dwarf, from when he takes it until it is done, failed or released.
    pub fn taken_blocks(&self) -> impl Iterator<Item = (Pos, usize)> + '_ {
        (self.dwarves.iter().enumerate())
            .filter_map(|(i, d)| Some((i, d.dig_job()?)))
            .flat_map(move |(i, j)| {
                (order_blocks(&self.world, j.target, j.kind).into_iter()).map(move |p| (p, i))
            })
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
    /// It costs walks from the ground round the order until they meet (`stays_joined`). `Unreachable` (every rule passes, the trap
    /// rule included, but no dwarf reaches a cell to work it from now) refuses nothing
    /// (`DigError::refuses`): `order` gives it, and it waits. The trap rule is checked for such an
    /// order on the world with every task done too (`check_order_with`).
    pub fn check_order(&self, target: Pos, kind: OrderKind) -> Result<(), DigError> {
        self.check_order_with(target, kind, &self.reaches())
    }

    /// Same answer as `check_order`, given `self.reaches()` of this same state: many checks (hover
    /// feedback every frame) then cost no path search, and the trap rule's walks only for orders
    /// that pass every other rule.
    ///
    /// An order no dwarf can reach now is checked as `order_area` checks a block of an area: on
    /// the world with every task done (`later`), where the trap rule refuses it if a dwarf reaches
    /// it there (`WouldTrap`, as a drag over it says at once); else `Unreachable`, it waits. With
    /// no task queued that world is this one, where no dwarf reaches it: nothing more to check.
    pub fn check_order_with(
        &self,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        check_blocks(&self.world, target, kind)?;
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        self.check_order_among(&mut None, &designated, target, kind, reaches)
    }

    /// `check_order_with`, on what several checks of this same state share: see `check_order_in`.
    pub(super) fn check_order_among(
        &self,
        scratch: &mut Option<World>,
        designated: &BTreeSet<Pos>,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        match self.check_order_in(scratch, designated, target, kind, reaches) {
            Err(DigError::Unreachable) if !self.tasks.is_empty() => {
                let (mut later, regions) = self.later(&[]);
                takes_later(&mut later, &regions, target, kind)?;
                Err(DigError::Unreachable)
            }
            checked => checked,
        }
    }

    /// `check_order_with`, `designated` being every block with a task (`designated_blocks`), with
    /// these not ordered yet as if they were. `scratch` is `None`, or a copy of `self.world` kept
    /// from an earlier check (each check does the order on it and undoes it): many checks then
    /// copy the world once.
    fn check_order_in(
        &self,
        scratch: &mut Option<World>,
        designated: &BTreeSet<Pos>,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        check_blocks(&self.world, target, kind)?;
        // What a spiral starts on. Not a rule of the blocks: one carved from its top has rock under its treads.
        if self.world.wind(target.up()).is_some() && self.world.is_full(target) && takes_away(kind)
        {
            return Err(DigError::SupportsRamp);
        }
        if kind == OrderKind::Fill && self.world.is_ladder(target) {
            return Err(DigError::OnLadder);
        }
        if kind == OrderKind::Fill && !super::fill::is_held(&self.world, target) {
            return Err(DigError::NothingHolds);
        }
        if order_blocks(&self.world, target, kind)
            .iter()
            .any(|p| designated.contains(p))
        {
            return Err(DigError::AlreadyOrdered);
        }
        // One tread dug, the whole staircase goes (`push_dig`).
        let whole: Vec<_> = (self.whole_dig(target, kind).into_iter())
            .map(|p| (p, kind))
            .collect();
        if whole.iter().any(|(p, _)| designated.contains(p)) {
            return Err(DigError::AlreadyOrdered);
        }
        let after = scratch.get_or_insert_with(|| World::clone(&self.world));
        if whole.len() > 1 {
            let joined = super::spiral::leaves_joined(after, &whole, reaches);
            let beside = |p: &Pos| [*p, p.up()].into_iter().any(|q| walked(reaches, q));
            return match whole.iter().any(|(p, _)| beside(p)) {
                _ if !joined => Err(DigError::WouldTrap),
                true => Ok(()),
                false => Err(DigError::Unreachable),
            };
        }
        let mut undo = Vec::new();
        do_orders(after, &[(target, kind)], &mut undo);
        let changed: Vec<Pos> = undo.iter().map(|&(p, _)| p).collect();
        let spots = order_spots(&self.world, after, target, kind);
        // The trap rule holds for an order no dwarf reaches too: it is given, to wait
        // (`DigError::refuses`). Far from every dwarf, it is cleared at once.
        let result = if spots.is_empty() && kind.ramp().is_some() && !kind.is_step() {
            Err(DigError::NoRampSide)
        } else if !reaches.iter().all(|r| stays_joined(after, &changed, r)) {
            Err(DigError::WouldTrap)
        } else if reaches.iter().any(|r| spots.iter().any(|&q| r.contains(q))) {
            Ok(())
        } else {
            Err(DigError::Unreachable)
        };
        undo_orders(after, &mut undo);
        result
    }

    /// Queues a dig order, or says why it cannot be done.
    pub fn order_dig(&mut self, target: Pos) -> Result<OrderId, DigError> {
        self.order(target, OrderKind::Dig)
    }

    /// Adds an order to the task list at `Priority::DEFAULT`, or says why it cannot be done
    /// (`check_order`). One no dwarf can reach now is added too (`DigError::refuses`): it waits
    /// until digging opens a way to it, as a room drawn in the rock before its entrance is; unless
    /// it would trap a dwarf once the queued orders open that way (`WouldTrap`), as in an area.
    pub fn order(&mut self, target: Pos, kind: OrderKind) -> Result<OrderId, DigError> {
        match self.check_order(target, kind) {
            Err(e) if e.refuses() => Err(e),
            _ => Ok(self.push_whole(target, kind)),
        }
    }

    /// What goes with `target` when it is dug, itself included: all the treads of a spiral staircase, from its top.
    fn whole_dig(&self, target: Pos, kind: OrderKind) -> Vec<Pos> {
        let spiral =
            (kind == OrderKind::Dig).then(|| super::spiral::spiral_at(&self.world, target));
        (spiral.flatten()).map_or(vec![target], |treads| treads.into_iter().rev().collect())
    }

    /// `push_task`, with the rest of the staircase when it digs a tread of a spiral: one after the other, from its top, and cancelled together.
    fn push_whole(&mut self, target: Pos, kind: OrderKind) -> OrderId {
        let whole = self.whole_dig(target, kind);
        let first = OrderId(self.next_order);
        for (turn, &p) in whole.iter().enumerate() {
            if whole.len() > 1 {
                let (room, turn) = (first, turn as u16);
                self.push_room_task(p, kind, RoomTurn { room, turn });
            } else {
                self.push_task(p, kind);
            }
        }
        first
    }

    /// The tasks one of whose blocks (`designations`; a felling's is the tree's cell) passes
    /// `keep`, in task order: the orders a player picks on the map (the cancel tool's drag).
    pub fn orders_on(&self, keep: impl Fn(Pos) -> bool) -> Vec<OrderId> {
        (self.tasks.iter())
            .filter(|t| {
                order_blocks(&self.world, t.target, t.kind)
                    .into_iter()
                    .any(&keep)
            })
            .map(|t| t.id)
            .collect()
    }

    /// The tasks `cancel` takes off for `orders`, in task order: each of them still in the list
    /// and, for a ladder still to dig (one of its levels, or the dig over its top: the way in of
    /// one dug down, the way out of one dug up), every level of it still queued and that dig. Its
    /// levels are worked one from the next, so a level left alone under one cancelled would wait
    /// forever: one cancelled cancels what is left of the ladder.
    ///
    /// One of a room's orders cancels what is left of the room, its ladder included.
    pub fn cancelled_with(&self, orders: &[OrderId]) -> Vec<OrderId> {
        let rooms: BTreeSet<u64> = (self.tasks.iter())
            .filter(|t| orders.contains(&t.id))
            .filter_map(|t| Some(t.room?.room.0))
            .collect();
        let of_room = |t: &Task| t.room.is_some_and(|r| rooms.contains(&r.room.0));
        let all: Vec<OrderId> = (self.tasks.iter())
            .filter(|t| orders.contains(&t.id) || of_room(t))
            .map(|t| t.id)
            .collect();
        self.with_ladders(&all)
    }

    /// `orders` with what is left to dig of the ladders they are part of.
    fn with_ladders(&self, orders: &[OrderId]) -> Vec<OrderId> {
        let picked: Vec<&Task> = (self.tasks.iter())
            .filter(|t| orders.contains(&t.id))
            .collect();
        let columns: Vec<Vec<Pos>> = (picked.iter())
            .filter_map(|t| self.ladder_at(t.target))
            .collect();
        let of_ladder = |t: &Task| {
            columns.iter().any(|c| {
                (t.kind.is_ladder() && c.contains(&t.target))
                    || (t.kind == OrderKind::Dig && c.last().map(|p| p.up()) == Some(t.target))
            })
        };
        (self.tasks.iter())
            .filter(|t| orders.contains(&t.id) || of_ladder(t))
            .map(|t| t.id)
            .collect()
    }

    /// Cancels orders: takes `orders` off the task list, with the rest of a ladder they belong to
    /// (`cancelled_with`), whether they wait for a way in, are free or taken. A dwarf who took one
    /// drops it at once, as when it fails: he finishes the step under way and is idle (the hits he
    /// landed go with it; a ramp's headroom already dug stays dug). Nothing else changes: no block,
    /// no item, no event. The orders taken off, in task order.
    pub fn cancel(&mut self, orders: &[OrderId]) -> Vec<OrderId> {
        let gone = self.cancelled_with(orders);
        self.drop_tasks(&gone);
        gone
    }

    /// Takes `gone` off the task list (a cancel, or a ladder's orders gone with one that failed,
    /// `fail_task`): a dwarf who took one drops it at once, idle.
    pub(super) fn drop_tasks(&mut self, gone: &[OrderId]) {
        self.tasks.retain(|t| !gone.contains(&t.id));
        for i in 0..self.dwarves.len() {
            let d = &mut self.dwarves[i];
            if (d.job.as_ref().and_then(Job::dig)).is_some_and(|j| gone.contains(&j.order)) {
                let job = d.job.take();
                d.idle = Idle::NoTask;
                self.lay_down(i, job.as_ref().and_then(Job::dig));
                self.stops.sync(i, &self.dwarves[i]);
            }
        }
    }

    pub(super) fn push_task(&mut self, target: Pos, kind: OrderKind) -> OrderId {
        let id = OrderId(self.next_order);
        self.next_order += 1;
        self.tasks.push(Task {
            id,
            target,
            kind,
            priority: Priority::DEFAULT,
            progress: None,
            room: None,
        });
        id
    }

    /// `push_task`, as part of a room, at its `turn` there.
    pub(super) fn push_room_task(&mut self, target: Pos, kind: OrderKind, turn: RoomTurn) {
        self.push_task(target, kind);
        let task = self.tasks.last_mut().expect("just pushed");
        task.room = Some(turn);
    }

    /// Orders `kind`, a dig, a dig down or a felling, on each of `targets` (an area the player
    /// dragged), as `order` would one by one, with one more rule: a block no dwarf can reach now
    /// that a dwarf can reach once every task is done, the area's own included, passes the trap
    /// rule there too. So a room drawn into a rock face is ordered whole, and dug from its open
    /// face inward; a room drawn in the rock with no way in yet is ordered whole too, and waits
    /// until its entrance is dug, as a click there does.
    ///
    /// It goes in waves: first every block as `check_order_with` takes it now; then, on the world
    /// as the colony knows it (the unknown is the rock it looks like, so this tells nothing a
    /// click does not) with every task done, a block left out for reach is taken when a dwarf's
    /// region there reaches a spot to dig it from and the trap rule passes there; again with
    /// those done, until a wave takes none; then, last, the blocks still out of reach. A task
    /// taken after the first wave waits in the list like one whose way was cut: idle dwarves pass
    /// it by (`assign` finds it next to no region in constant time) until a block next to it is
    /// dug. Each target's order, or why it was refused, in order; the targets are distinct.
    pub fn order_area(
        &mut self,
        targets: &[Pos],
        kind: OrderKind,
    ) -> Vec<Result<OrderId, DigError>> {
        let reaches = self.kept_reaches();
        let (of, world) = self.take_scratch_world();
        let mut scratch = Some(world);
        let waves = self.area_waves(&mut scratch, targets, kind, &reaches);
        self.keep_scratch_world((of, scratch.expect("given back")));
        // The tasks in the order the waves take them, each wave's in the targets' order.
        let mut taken: Vec<(usize, usize)> = (waves.iter().enumerate())
            .filter_map(|(i, w)| Some((*w.as_ref().ok()?, i)))
            .collect();
        taken.sort();
        let mut results: Vec<Result<OrderId, DigError>> = (waves.into_iter())
            .map(|w| w.map(|_| OrderId(u64::MAX)))
            .collect();
        for (_, i) in taken {
            results[i] = Ok(self.push_whole(targets[i], kind));
        }
        results
    }

    /// What `order_area` would answer for each of `targets`, ordering nothing: `Ok` where it
    /// would order, else why not. `reaches` is `self.reaches()` of this state. For a drag's
    /// preview: the same rule, without a copy of the sim.
    pub fn check_area(
        &self,
        targets: &[Pos],
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Vec<Result<(), DigError>> {
        let waves = self.area_waves(&mut None, targets, kind, reaches);
        waves.into_iter().map(|w| w.map(|_| ())).collect()
    }

    /// `order_area`'s rule, ordering nothing: for each target, the wave that takes it (0: now,
    /// as a click would; 1 and on: once the tasks and the waves before are done; `usize::MAX`:
    /// out of reach even then, it waits), or why not. `scratch` as in `check_order_in`.
    fn area_waves(
        &self,
        scratch: &mut Option<World>,
        targets: &[Pos],
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Vec<Result<usize, DigError>> {
        assert!(kind.ramp().is_none(), "an area takes digs only");
        debug_assert_eq!(
            targets.iter().collect::<BTreeSet<_>>().len(),
            targets.len(),
            "distinct targets"
        );
        let mut designated: BTreeSet<Pos> = self.designated_blocks().collect();
        // The orders taken so far, in the order they would be given.
        let mut taken: Vec<(Pos, OrderKind)> = Vec::new();
        let mut results: Vec<Result<usize, DigError>> = Vec::with_capacity(targets.len());
        for &p in targets {
            let result = self.check_order_in(scratch, &designated, p, kind, reaches);
            if result.is_ok() {
                designated.extend(order_blocks(&self.world, p, kind));
                let whole = self.whole_dig(p, kind);
                designated.extend(&whole);
                taken.extend(whole.into_iter().map(|p| (p, kind)));
            }
            results.push(result.map(|()| 0));
        }
        // The world of the next wave and the regions in it, made from the last one's by the orders not done on it yet.
        let mut regions: Vec<Reach> = Vec::new();
        let later = scratch.get_or_insert_with(|| World::clone(&self.world));
        let mut undo = Vec::new();
        let mut to_do: Vec<(Pos, OrderKind)> = (self.tasks.iter())
            .map(|t| (t.target, t.kind))
            .chain(taken)
            .collect();
        for wave in 1.. {
            if !results.contains(&Err(DigError::Unreachable)) {
                break;
            }
            let done = undo.len();
            do_orders(later, &to_do, &mut undo);
            let changed: Vec<Pos> = undo[done..].iter().map(|&(p, _)| p).collect();
            if wave == 1
                || !update_regions(later, &changed, &mut regions)
                || !self.are_regions_in(later, &regions)
            {
                regions = self.regions_in(later);
            }
            to_do.clear();
            let mut took = Vec::new();
            for (i, &p) in targets.iter().enumerate() {
                if results[i] != Err(DigError::Unreachable) {
                    continue;
                }
                match takes_later(later, &regions, p, kind) {
                    Ok(true) => took.push(i),
                    Ok(false) => {}
                    Err(reason) => results[i] = Err(reason),
                }
            }
            if took.is_empty() {
                break;
            }
            for i in took {
                results[i] = Ok(wave);
                to_do.push((targets[i], kind));
            }
        }
        undo_orders(later, &mut undo);
        // Out of reach even with every task done: ordered last, to wait for a way in.
        for r in &mut results {
            if *r == Err(DigError::Unreachable) {
                *r = Ok(usize::MAX);
            }
        }
        results
    }

    /// Orders a ladder (the ladder tool's order): `steps` (block and order, each worked from the
    /// one before: `ladder_steps`, its ladder blocks with a dig at one end) in turn, each as
    /// `order` would, with `order_area`'s rule added: a step no dwarf can reach now
    /// (`Unreachable`: the level next to it is not carved yet) must pass the trap rule once every
    /// task is done, the ladder's earlier steps included, if a dwarf can reach it then; one out of
    /// reach even then is taken, to wait for a way in. Stops at the first step refused: each step
    /// tried, with its order or why it was refused (the last one, when it stopped). When not one
    /// ladder level passes, nothing is ordered, not the dig at one end either: the answer is the
    /// step refused alone (`check_ladder`).
    ///
    /// Its levels take the wall of a ladder level already ordered right under its foot or over its
    /// top, when it goes on from one (`ladder_steps` takes that of a dug one): one ladder, one wall.
    pub fn order_ladder(
        &mut self,
        steps: &[(Pos, OrderKind)],
    ) -> Vec<(Pos, Result<OrderId, DigError>)> {
        let steps = self.join_ordered_ladder(steps);
        let reaches = self.reaches();
        let tried = self.check_ladder(&steps, &reaches);
        (tried.into_iter().zip(&steps))
            .map(|((p, result), &(_, kind))| (p, result.map(|()| self.push_task(p, kind))))
            .collect()
    }

    /// `steps` with their ladder levels against the wall of a ladder level ordered (not dug yet)
    /// right under the lowest of them or over the highest, if there is one.
    fn join_ordered_ladder(&self, steps: &[(Pos, OrderKind)]) -> Vec<(Pos, OrderKind)> {
        let carved = || steps.iter().filter(|(_, k)| k.is_ladder()).map(|&(p, _)| p);
        let ends = [
            carved().min_by_key(|p| p.y).map(Pos::down),
            carved().max_by_key(|p| p.y).map(Pos::up),
        ];
        let ordered = ends.into_iter().flatten().find_map(|end| {
            (self.tasks.iter())
                .find(|t| t.target == end)
                .and_then(|t| t.kind.ladder_wall())
        });
        (steps.iter())
            .map(|&(p, k)| match (k, ordered) {
                (OrderKind::Ladder(_), Some(wall)) => (p, OrderKind::Ladder(wall)),
                _ => (p, k),
            })
            .collect()
    }

    /// What `order_ladder` would answer, ordering nothing: each step tried, `Ok` where it would
    /// order; the step refused alone when no ladder level would be. `reaches` is `self.reaches()`
    /// of this state. For the ladder tool's preview, as `check_area`.
    pub fn check_ladder(
        &self,
        steps: &[(Pos, OrderKind)],
        reaches: &[Reach],
    ) -> Vec<(Pos, Result<(), DigError>)> {
        assert!(
            (steps.iter()).all(|&(_, k)| matches!(k, OrderKind::Dig | OrderKind::Ladder(_))),
            "a ladder takes ladder levels and digs"
        );
        let mut scratch = None;
        let mut designated: BTreeSet<Pos> = self.designated_blocks().collect();
        let mut taken: Vec<(Pos, OrderKind)> = Vec::new();
        let mut tried = Vec::with_capacity(steps.len());
        for &(p, kind) in steps {
            let result = match self.check_order_in(&mut scratch, &designated, p, kind, reaches) {
                Err(DigError::Unreachable) => {
                    let (mut later, regions) = self.later(&taken);
                    // Taken whether a dwarf reaches it then or not: out of reach, it waits.
                    takes_later(&mut later, &regions, p, kind).map(|_| ())
                }
                checked => checked,
            };
            let stop = result.is_err();
            if !stop {
                designated.extend(order_blocks(&self.world, p, kind));
                taken.push((p, kind));
            }
            tried.push((p, result));
            if stop {
                break;
            }
        }
        // No level passes: nothing is ordered, not the dig at its end either (a way in to no
        // ladder). Only the step that stopped it is told.
        let levels = (tried.iter().zip(steps)).any(|((_, r), (_, k))| r.is_ok() && k.is_ladder());
        if !levels {
            tried.retain(|(_, r)| r.is_err());
        }
        tried
    }

    /// The world as the colony knows it with every task done, then `more` orders, and the
    /// regions the dwarves walk in there, one per group who can walk to each other.
    fn later(&self, more: &[(Pos, OrderKind)]) -> (World, Vec<Reach>) {
        let tasks: Vec<(Pos, OrderKind)> = (self.tasks.iter())
            .map(|t| (t.target, t.kind))
            .chain(more.iter().copied())
            .collect();
        let (later, _) = world_after(&self.world, &tasks);
        let regions = self.regions_in(&later);
        (later, regions)
    }

    /// The regions the dwarves walk in were the world `later`, but for those with no ground under them there.
    fn regions_in(&self, later: &World) -> Vec<Reach> {
        let mut regions: Vec<Reach> = Vec::new();
        for d in &self.dwarves {
            if later.is_standable(d.pos) && !walked(&regions, d.pos) {
                regions.push(Reach::new(later, &[d.pos]));
            }
        }
        regions
    }

    /// Whether `regions`, brought up to date to `later`, are those of the dwarves (`regions_in`): each who has ground under
    /// him is in one, and none is left without a dwarf.
    fn are_regions_in(&self, later: &World, regions: &[Reach]) -> bool {
        let standing = || (self.dwarves.iter()).filter(|d| later.is_standable(d.pos));
        standing().all(|d| walked(regions, d.pos))
            && (regions.iter()).all(|r| standing().any(|d| r.contains(d.pos)))
    }

    /// The path dwarf `i` takes to do a task, or why he cannot. `Unreachable` is his alone (no
    /// free spot to work from where he can walk; another dwarf may have one); any other error
    /// means nobody can do it now. The task's blocks are checked again (the world may have
    /// changed since it was ordered). A spot on a block a task changes is not free: he would
    /// stand on it while it is dug. Nor is one another dwarf holds (`stops`): he takes the
    /// nearest of the others (to dig sideways, rather one level with the block than over it:
    /// `FROM_ABOVE_COST`), and only when there is none, one held by dwarves with no job who
    /// would make room for him (`would_make_room`) before he gets there (not the cell he stands
    /// in); a spot a worker holds, the task waits for or goes to another dwarf. With `stuck`
    /// (nobody works on any task: no free spot is left to dig from) and no free spot in his
    /// region, he may stand on the block of a task nobody has taken, else two tasks each worked
    /// only from the other's block (or from the block of one nobody can work) wait forever. That
    /// task's digger then holds its last hit until he is done and steps off (`someone_on`); a
    /// dwarf never stands on a taken task's block, so a digger only ever waits for one who took
    /// his task earlier: no two wait for each other. The trap rule (`check_order`) is checked for
    /// every dwarf with the other dwarves' jobs done too: they run at the same time, and two
    /// orders each harmless alone can trap together. `planning` is `Planning::new(self)`, or one
    /// kept from an earlier call on this same state.
    fn plan(
        &self,
        i: usize,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
        planning: &mut Planning,
        stuck: bool,
    ) -> Result<Vec<Pos>, DigError> {
        #[cfg(test)]
        PLANS.with(|n| n.set(n.get() + 1));
        let Spots { free, on_task } = planning.spots(&self.world, target, kind)?;
        let any_spot = !free.is_empty() || !on_task.is_empty();
        let at = self.dwarves[i].pos;
        let region = reaches
            .iter()
            .find(|r| r.contains(at))
            .expect("the regions hold every dwarf's cell");
        // Every spot is beside the target, one level up or down at most: a task he is nowhere near
        // is out of his reach, whatever its spots.
        if !beside(&self.world, target, kind).any(|q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        if !any_spot && kind.ramp().is_some() && !kind.is_step() {
            return Err(DigError::NoRampSide);
        }
        // Most tasks of an area just ordered: every spot is on another of its blocks. Asked of each for each idle dwarf.
        if !stuck && !free.iter().any(|&q| region.contains(q)) {
            return Err(DigError::Unreachable);
        }
        // In his region, so a walk to each exists. Held spots are left out before the trap check
        // (long walks at worst): a task whose spots are all held waits, and idle dwarves ask
        // again every tick.
        // Nor on the block another digs, though its turn has not come (`leaving_blocks`): each on the other's, both would wait forever.
        let taken: Vec<Pos> = (self.taken_blocks())
            .filter_map(|(b, j)| (j != i && b != target).then_some(b))
            .collect();
        let (open, held): (Vec<Pos>, Vec<Pos>) = (free.iter().copied())
            .filter(|&q| region.contains(q))
            .filter(|q| !taken.contains(q) && !taken.contains(&q.down()))
            .partition(|&q| !self.stops.held_by_other(q, i));
        let none_free = open.is_empty() && held.is_empty();
        let mut spots: Vec<Pos> = if open.is_empty() {
            (held.into_iter())
                .filter(|&q| q != at && self.would_make_room(q, i))
                .collect()
        } else {
            open
        };
        // Nobody else works: who stands on it may have nowhere to go but where it would be dug from.
        if stuck && self.someone_on(target, i) {
            return Err(DigError::Unreachable);
        }
        if none_free && stuck {
            spots = (on_task.iter().copied())
                .filter(|&q| region.contains(q) && !self.stops.held_by_other(q, i))
                .filter(|q| !taken.contains(q) && !taken.contains(&q.down()))
                .collect();
        }
        if spots.is_empty() {
            return Err(DigError::Unreachable);
        }
        let others = self.orders_of_others(i);
        if planning.traps(&others, target, kind, reaches) {
            if stuck {
                spots.retain(|&q| self.cuts_off_leftovers(&others, target, kind, reaches, (i, q)));
            }
            if !stuck || spots.is_empty() {
                return Err(DigError::WouldTrap);
            }
        }
        // What each spot's height, and the food that lies there, add to its way, over the least: with no
        // choice, nothing.
        let through = self.through_food();
        let height = |q: &Pos| match kind {
            OrderKind::Dig if !self.plain_routes && q.y > target.y => FROM_ABOVE_COST,
            _ => 0,
        };
        let there = |q: &Pos| height(q) + through(*q);
        let least = spots.iter().map(there).min().unwrap_or(0);
        let spots: Vec<(Pos, u32)> = spots.iter().map(|q| (*q, there(q) - least)).collect();
        (planning
            .path
            .find_best(&self.world, at, &spots, self.work_move_cost(), through))
        .ok_or(DigError::Unreachable)
    }

    /// Whether a room's order cuts off ground only, no dwarf, `digger` counted where he would dig `from`. The room whole was found to cut
    /// nothing off when it was ordered (`plan_room`): what it does now was opened since, as the top of what is left of its ceiling,
    /// or the stairs of one given up.
    fn cuts_off_leftovers(
        &self,
        others: &[(Pos, OrderKind)],
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
        (digger, from): (usize, Pos),
    ) -> bool {
        let mut cells: Vec<Pos> = self.dwarves.iter().map(|d| d.pos).collect();
        cells[digger] = from;
        (self.tasks.iter()).any(|t| t.target == target && t.room.is_some())
            && self.holds_block_by_block(others, target, kind, reaches, &cells)
    }

    /// `plan` outside an assignment pass, for dwarf `i` with his job out of his record: `stuck`
    /// when no other dwarf works on a task.
    pub(super) fn plan_alone(
        &mut self,
        i: usize,
        target: Pos,
        kind: OrderKind,
    ) -> Result<Vec<Pos>, DigError> {
        let reaches = self.take_reaches();
        let stuck = !self.anyone_digs();
        let mut planning = Planning::new(self);
        let planned = self.plan(i, target, kind, &reaches, &mut planning, stuck);
        planning.end(self);
        self.keep_reaches(reaches);
        planned
    }

    /// What the dwarves other than `i` work on, in dwarf order.
    fn orders_of_others(&self, i: usize) -> Vec<(Pos, OrderKind)> {
        (self.dwarves.iter().enumerate())
            .filter(|&(j, _)| j != i)
            .filter_map(|(_, d)| d.dig_job())
            .map(|job| (job.target, job.kind))
            .collect()
    }

    /// Gives idle dwarves free tasks. Every (idle dwarf, free task) pair is a candidate; they are
    /// taken in order of priority, then distance, then task and dwarf id (a total order, so the
    /// same state always gives the same choice), each dwarf and task once. A pair whose dwarf
    /// cannot reach the task is skipped, so it goes to the next nearest dwarf; a task nobody can
    /// do any more fails. A dwarf whose need is urgent is left out (`needs_first`). When that
    /// gives nobody a task and nobody works on one, the pairs are offered again, each task now
    /// allowed a spot on the block of a task nobody has taken (`plan`, `stuck`): the tasks with a
    /// free spot are done first, and those worked only from each other's blocks are not left
    /// waiting forever.
    ///
    /// Distance is the Manhattan distance in blocks from the dwarf's cell to the task's block:
    /// constant time per pair (50 dwarves by 100 tasks is 5 000 subtractions), where the walking
    /// cost would take a path search per pair. It never exceeds the walk in moves (a move changes
    /// x + z by one and y by at most one) and ignores detours; only the pair taken pays for a
    /// path.
    ///
    /// A block to dig sideways that can only be worked from the ground over it now (`faced`) counts as
    /// `FROM_ABOVE_CELLS` farther, so the digging starts from an area's open side; and while someone
    /// digs into its area, it waits for him to come to it, unless it is more urgent (`Roofs`).
    ///
    /// A dwarf on free time counts as idle, and taking a task ends it (and his partner's chat).
    /// A room's order waits for those of its earlier turns (`waits_its_turn`), until none of these can be worked.
    ///
    /// Those left idle once every task has been offered are offered a haul (`haul`): digging
    /// first, then hauling, then free time.
    pub(super) fn assign(&mut self, report: &mut TickReport) {
        let idle: Vec<usize> = (0..self.dwarves.len())
            .filter(|&i| self.dwarves[i].job.is_none() && self.dwarves[i].step.is_none())
            .collect();
        self.assign_among(idle, report);
    }

    /// Whether a dwarf can get to a cell on the level of block `target`, or under it, to dig it from.
    fn faced(&self, target: Pos, reaches: &[Reach]) -> bool {
        (HORIZONTAL.into_iter()).any(|(dx, dz)| {
            [0, -1]
                .into_iter()
                .any(|dy| walked(reaches, target.offset(dx, dy, dz)))
        }) || (self.world.is_ladder(target.down()) && walked(reaches, target.down()))
    }

    /// The free tasks left for the digging to come to them (`assign`): dug now, it would be from above.
    pub fn waiting_for_digging(&self) -> BTreeSet<OrderId> {
        let free: Vec<Task> = (self.tasks.iter())
            .filter(|t| self.reserved_by(t.id).is_none())
            .copied()
            .collect();
        let roofs = Roofs::new(self, &free, &self.reaches());
        (free
            .iter()
            .filter(|t| roofs.waits(roofs.roofed(t), t.priority)))
        .map(|t| t.id)
        .collect()
    }

    /// `assign` over the dwarves `idle` only, all without a job or a move under way: a walk on
    /// free time asks between two cells.
    pub(super) fn assign_among(&mut self, mut idle: Vec<usize>, report: &mut TickReport) {
        // An urgent need comes first (`needs`).
        idle.retain(|&i| !self.needs_first(i));
        if idle.is_empty() {
            return;
        }
        let reserved: BTreeSet<OrderId> = (self.dwarves.iter())
            .filter_map(|d| d.dig_job().map(|j| j.order))
            .collect();
        let free: Vec<Task> = (self.tasks.iter())
            .filter(|t| !reserved.contains(&t.id))
            .copied()
            .collect();
        let mut reaches = (!free.is_empty()).then(|| self.take_reaches());
        let mut offered = Vec::new();
        for task in free {
            // Beside no region (an order waiting for the digging to reach it), a task whose
            // blocks still allow it is out of every dwarf's reach (`plan`): no pair for it. That
            // costs a dozen cell lookups per region and per waiting task, and only while a
            // dwarf is idle.
            let regions = reaches.as_deref().unwrap_or_default();
            if out_of_reach(&self.world, task.target, task.kind, regions)
                && check_blocks(&self.world, task.target, task.kind).is_ok()
            {
                continue;
            }
            offered.push(task);
        }
        self.bring_down(&reserved, reaches.as_deref().unwrap_or_default());
        let mut roofs = Roofs::new(self, &offered, reaches.as_deref().unwrap_or_default());
        let waits_its_turn = self.waits_its_turn(&reserved, reaches.as_deref().unwrap_or_default());
        // What decides the order, looked up once per task: a colony all idle before a day's orders is 80 000 pairs.
        let mut candidates: Vec<(Priority, u32, OrderId, usize, usize)> = Vec::new();
        let roofed: Vec<Option<u32>> = offered.iter().map(|t| roofs.roofed(t)).collect();
        for (k, task) in offered.iter().enumerate() {
            if roofs.waits(roofed[k], task.priority) {
                continue;
            }
            let bent = if roofs.above.contains(&task.id) {
                FROM_ABOVE_CELLS
            } else {
                0
            };
            candidates.extend(idle.iter().map(|&i| {
                let distance = manhattan(self.dwarves[i].pos, task.target);
                (task.priority, distance + bent, task.id, i, k)
            }));
        }
        candidates.sort_unstable();
        let waits_for_a_step = self.waits_for_a_step();
        let in_rooms: Vec<Pos> = (self.dwarves.iter().map(|d| d.pos))
            .filter(|&p| (self.rooms.iter()).any(|r| in_box(r.low, r.high.up(), p)))
            .collect();
        if self.trapping.in_rooms != in_rooms {
            self.trapping.orders.retain(|&(_, stuck)| !stuck);
            self.trapping.in_rooms = in_rooms;
        }
        let mut planning = None;
        let mut busy = vec![false; self.dwarves.len()];
        let mut left = idle.len();
        let mut settled = vec![false; offered.len()];
        // A room's levels in turn as long as one can be worked at all; then as they come.
        for (stuck, in_turn) in [(false, true), (true, true), (true, false)] {
            if stuck && self.anyone_digs() {
                break;
            }
            for &(.., i, k) in &candidates {
                if left == 0 {
                    break;
                }
                if busy[i] || settled[k] {
                    continue;
                }
                let task = offered[k];
                if roofs.waits(roofed[k], task.priority)
                    || (in_turn && waits_its_turn(&task))
                    || waits_for_a_step(&task)
                    || (task.kind.builds() && !self.any_stone())
                {
                    continue;
                }
                let order = (task.target, task.kind);
                if self.trapping.orders.contains(&(order, stuck))
                    && self.trapping.others == self.orders_of_others(i)
                {
                    continue;
                }
                let reaches = reaches.as_deref().expect("taken with the free tasks");
                let planning = planning.get_or_insert_with(|| Planning::new(self));
                match self.plan(i, task.target, task.kind, reaches, planning, stuck) {
                    Ok(path) => {
                        let stage = if task.kind.builds() {
                            match self.stone_for(i, task.target, reaches) {
                                Some((from, path)) => DigStage::Fetching { from, path },
                                None => continue,
                            }
                        } else {
                            DigStage::Walking { path: path.into() }
                        };
                        busy[i] = true;
                        left -= 1;
                        settled[k] = true;
                        roofs.dug_into(&task);
                        self.end_free_time(i);
                        let dwarf = &mut self.dwarves[i];
                        let distance = manhattan(dwarf.pos, task.target);
                        report.events.push(Event::OrderStarted {
                            order: task.id,
                            dwarf: dwarf.id,
                        });
                        dwarf.job = Some(Job::Dig(DigJob {
                            order: task.id,
                            target: task.target,
                            kind: task.kind,
                            priority: task.priority,
                            distance,
                            stage,
                            stone: false,
                        }));
                        self.stops.sync(i, &self.dwarves[i]);
                    }
                    Err(DigError::Unreachable) => {}
                    Err(reason) if self.tried_again(task.id, reason) => {
                        let others = self.orders_of_others(i);
                        if self.trapping.others != others {
                            self.trapping.orders.clear();
                            self.trapping.others = others;
                        }
                        self.trapping.orders.push((order, stuck));
                    }
                    Err(reason) => {
                        // With it, the rest of its ladder, if it is one's.
                        let gone = self.fail_task(task.id, reason, report);
                        for (settled, task) in settled.iter_mut().zip(&offered) {
                            *settled |= gone.contains(&task.id);
                        }
                        planning.task_failed(self);
                    }
                }
            }
        }
        if let Some(planning) = planning {
            planning.end(self);
        }
        // Then hauls, for those still idle, with a stockpile to haul to (`haul`).
        let still: Vec<usize> = idle.iter().copied().filter(|&i| !busy[i]).collect();
        if !still.is_empty() && self.stockpile().next().is_some() {
            let regions = reaches.take().unwrap_or_else(|| self.take_reaches());
            for i in self.assign_hauls(&still, &regions) {
                busy[i] = true;
            }
            reaches = Some(regions);
        }
        if let Some(reaches) = reaches {
            self.keep_reaches(reaches);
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

    /// True when a dwarf has a task (walks to it or works on it).
    pub(super) fn anyone_digs(&self) -> bool {
        (self.dwarves.iter()).any(|d| d.dig_job().is_some())
    }

    fn task(&self, order: OrderId) -> &Task {
        (self.tasks.iter())
            .find(|t| t.id == order)
            .expect("a reserved or candidate task is in the list")
    }

    /// Takes a task off the list as failed (`OrderFailed`). One of a ladder's orders (a level, or
    /// the dig over its top with levels still to dig) takes the rest of that ladder with it, as a
    /// cancel does (`with_ladders`): its levels are worked one from the next, so a level left
    /// under one that failed would wait forever, or be carved into a stub of ladder nobody asked
    /// for. The levels dug stay, a shorter ladder. One event for it all, `LadderStopped`. The
    /// orders taken off (a dwarf who took one of the others drops it, idle).
    pub(super) fn fail_task(
        &mut self,
        order: OrderId,
        reason: DigError,
        report: &mut TickReport,
    ) -> Vec<OrderId> {
        let task = *self.task(order);
        let gone = self.with_ladders(&[order]);
        self.upset.extend(task.room.map(|r| r.room));
        let event = match self.ladder_at(task.target) {
            Some(column) if task.kind.is_ladder() || gone.len() > 1 => {
                self.ladder_stopped(&task, reason, &column, gone.len())
            }
            _ => Event::OrderFailed {
                order,
                target: task.target,
                reason,
            },
        };
        self.drop_tasks(&gone);
        report.events.push(event);
        gone
    }

    /// The journal's line for a `LadderStopped`: which ladder, how far it got, why it stopped,
    /// "Ladder 6 → 1 stopped at level 4: a cavern opens under level 3", or "Ladder 6 → 1 dropped:
    /// a cavern opens under level 5" when not one level was dug. `None` for any other event.
    pub(super) fn ladder_stopped_line(&self, event: &Event) -> Option<String> {
        let Event::LadderStopped {
            target,
            reason,
            from,
            to,
            reached,
            ..
        } = *event
        else {
            return None;
        };
        let why = ladder_stop_reason(&self.world, target, reason);
        let (from, to) = (Level(from), Level(to));
        Some(match reached.map(Level) {
            None => format!("Ladder {from} → {to} dropped: {why}"),
            Some(r) => format!("Ladder {from} → {to} stopped at level {r}: {why}"),
        })
    }

    /// The `LadderStopped` of `task`, one of the orders of the ladder whose blocks are `column`
    /// (`ladder_at`, lowest first), failed for `reason`, `dropped` orders going with it. Which way
    /// it was dug is read from its blocks: down when its dug levels are above the one that failed
    /// (or none is dug and the failed one is not its foot: a ladder dug down starts at its top),
    /// up otherwise. Its dug levels are those next to the end it was dug from, one after another.
    fn ladder_stopped(
        &self,
        task: &Task,
        reason: DigError,
        column: &[Pos],
        dropped: usize,
    ) -> Event {
        let (low, high) = (column[0].y, column[column.len() - 1].y);
        let dug = |p: &&Pos| self.world.is_ladder(**p);
        let down = match column.iter().filter(dug).map(|p| p.y).max() {
            Some(y) => y > task.target.y,
            None => task.target.y != low || column.len() == 1,
        };
        let (from, to, run) = if down {
            let run = column.iter().rev().take_while(|p| dug(p)).count() as i32;
            (high + 1, low, -run)
        } else {
            (
                low,
                high + 1,
                column.iter().take_while(|p| dug(p)).count() as i32,
            )
        };
        Event::LadderStopped {
            order: task.id,
            target: task.target,
            reason,
            from,
            to,
            reached: (run != 0).then_some(from + run),
            dropped: dropped as u32,
        }
    }
}

/// Whether the block is gone, or no longer whole, once the order is done.
fn takes_away(kind: OrderKind) -> bool {
    !kind.is_smoothing() && !kind.builds() && kind != OrderKind::Fell
}

/// The cells next to `target`, one level up or down at most, the ladder block under it (dug from
/// below), and for a ladder level the cell on top of it: every spot to work a `kind` order on
/// it from in `world` is one (`order_spots`).
fn beside(world: &World, target: Pos, kind: OrderKind) -> impl Iterator<Item = Pos> {
    let ring = HORIZONTAL
        .iter()
        .flat_map(move |&(dx, dz)| [-1, 0, 1].map(|dy| target.offset(dx, dy, dz)));
    let under = world.is_ladder(target.down()).then_some(target.down());
    let on =
        (kind.is_ladder() || (kind.builds() && world.is_ladder(target))).then_some(target.up());
    let floor = (kind == OrderKind::BringDown)
        .then(|| floor_under(world, target))
        .into_iter()
        .flatten();
    let foot = (kind == OrderKind::Smooth)
        .then(|| beside_wall(world, target))
        .into_iter()
        .flatten();
    ring.chain(under).chain(on).chain(floor).chain(foot)
}

/// The floor, or the flight of stairs, under a block left over open air, two levels down or more. Over a spiral's tread or a
/// ladder, the floor round it too: one left of what was taken away may lead nowhere.
fn floor_under(world: &World, target: Pos) -> Vec<Pos> {
    let under = (1..super::ROOM_HEIGHTS.1)
        .map(|k| target.offset(0, -k, 0))
        .find(|&q| !world.is_air(q) || world.is_floor(q))
        .filter(|&q| q.y < target.y - 1);
    let Some(q) = under else {
        return Vec::new();
    };
    if world.wind(q).is_some() || world.is_ladder(q) {
        let round = HORIZONTAL.iter().map(|&(dx, dz)| q.offset(dx, 0, dz));
        let floor = round.filter(|&c| world.is_floor(c));
        return [q].into_iter().chain(floor).collect();
    }
    let ground = world.is_floor(q) || world.is_step(q);
    ground.then_some(q).into_iter().collect()
}

/// True when no cell `beside` an order's target is in one of `regions`: no dwarf is anywhere
/// near a spot to work it from, so it waits (`Sim::waits_for_way_in`).
pub(super) fn out_of_reach(world: &World, target: Pos, kind: OrderKind, regions: &[Reach]) -> bool {
    !beside(world, target, kind).any(|q| walked(regions, q))
}

/// `order_area`'s later rule for `kind` on `p`, on `later` (`Sim::later`: the world with every
/// task done, given back unchanged) and its dwarves' `regions`: why its blocks refuse it there,
/// or whether a dwarf there reaches a spot to work it from (`order_spots`) and the trap rule
/// passes (`WouldTrap` when not).
fn takes_later(
    later: &mut World,
    regions: &[Reach],
    p: Pos,
    kind: OrderKind,
) -> Result<bool, DigError> {
    check_blocks(later, p, kind)?;
    let before: Vec<Pos> = beside(later, p, kind)
        .filter(|&q| later.is_standable(q))
        .collect();
    let mut undo = Vec::new();
    do_orders(later, &[(p, kind)], &mut undo);
    let spots: Vec<Pos> = match kind {
        OrderKind::Dig
        | OrderKind::DigDown
        | OrderKind::BringDown
        | OrderKind::Fell
        | OrderKind::Ladder(_) => before,
        OrderKind::RampUp(_)
        | OrderKind::RampDown(_)
        | OrderKind::Step(_)
        | OrderKind::Fill
        | OrderKind::Build(_)
        | OrderKind::Wind(_)
        | OrderKind::BuildWind(_)
        | OrderKind::TakeLadder
        | OrderKind::Smooth
        | OrderKind::SmoothFloor => (order_spots(later, later, p, kind).into_iter())
            .filter(|q| before.contains(q))
            .collect(),
    };
    let reached = regions.iter().any(|r| spots.iter().any(|&q| r.contains(q)));
    let changed: Vec<Pos> = undo.iter().map(|&(q, _)| q).collect();
    let joined = !reached || regions.iter().all(|r| stays_joined(later, &changed, r));
    undo_orders(later, &mut undo);
    if joined {
        Ok(reached)
    } else {
        Err(DigError::WouldTrap)
    }
}

pub(super) fn manhattan(a: Pos, b: Pos) -> u32 {
    a.x.abs_diff(b.x) + a.y.abs_diff(b.y) + a.z.abs_diff(b.z)
}

/// The rules on the blocks an order changes, whoever does it.
pub(super) fn check_blocks(world: &World, target: Pos, kind: OrderKind) -> Result<(), DigError> {
    match kind {
        OrderKind::Dig | OrderKind::BringDown => {
            check_diggable(world, target)?;
            check_nothing_on(world, target)
        }
        OrderKind::DigDown => {
            check_diggable(world, target)?;
            check_nothing_on(world, target)?;
            if world.is_air(target.up()) {
                Ok(())
            } else {
                Err(DigError::NotFloor)
            }
        }
        OrderKind::Fell => {
            if !world.in_bounds(target) {
                return Err(DigError::OutOfBounds);
            }
            match world.object_at(target) {
                Some(o) if o.kind == ObjectKind::Tree => Ok(()),
                _ => Err(DigError::NoTree),
            }
        }
        OrderKind::RampUp(_) | OrderKind::RampDown(_) | OrderKind::Step(_) => {
            // A ramp is always inside the world and solid: this comes first, as it always has.
            if world.ramp(target).is_some() || world.wind(target).is_some() {
                return Err(DigError::AlreadyRamp);
            }
            check_diggable(world, target)?;
            if !world.is_full(target.down()) {
                return Err(DigError::NoSupport);
            }
            check_no_object_on(world, target)?;
            let head = target.up();
            if world.is_ladder(head) {
                return Err(DigError::OnLadder);
            }
            if world.get(head).is_solid()
                && (world.object_at(head.up()).is_some()
                    || world.ramp(head.up()).is_some()
                    || world.is_ladder(head.up()))
            {
                return Err(DigError::HeadroomBlocked);
            }
            Ok(())
        }
        OrderKind::Wind(_) | OrderKind::BuildWind(_) => {
            if kind.builds() {
                check_open(world, target, kind)?;
            } else {
                check_diggable(world, target)?;
                if !world.is_full(target) {
                    return Err(DigError::AlreadyRamp);
                }
            }
            check_no_object_on(world, target)?;
            let head = target.up();
            if world.is_air(head) {
                Ok(())
            } else if world.is_ladder(head) {
                Err(DigError::OnLadder)
            } else if !world.is_full(head) {
                Err(DigError::HeadroomBlocked)
            } else {
                check_diggable(world, head)?;
                check_nothing_on(world, head).map_err(|_| DigError::HeadroomBlocked)
            }
        }
        OrderKind::Ladder(_) => {
            if world.ramp(target).is_some() || world.wind(target).is_some() {
                return Err(DigError::AlreadyRamp);
            }
            check_diggable(world, target)?;
            if !world.is_full(target.down()) && !world.is_ladder(target.down()) {
                return Err(DigError::NoSupport);
            }
            check_no_object_on(world, target)?;
            if world.ramp(target.up()).is_some() {
                return Err(DigError::SupportsRamp);
            }
            Ok(())
        }
        OrderKind::Fill | OrderKind::Build(_) => {
            check_open(world, target, kind)?;
            if kind == OrderKind::Fill {
                return Ok(());
            }
            if !world.is_full(target.down()) {
                return Err(DigError::NoSupport);
            }
            let head = target.up();
            if world.is_air(head) {
                Ok(())
            } else if world.is_ladder(head) {
                Err(DigError::OnLadder)
            } else {
                check_diggable(world, head)?;
                check_nothing_on(world, head).map_err(|_| DigError::HeadroomBlocked)
            }
        }
        OrderKind::TakeLadder => {
            if !world.is_ladder(target) {
                Err(DigError::NoLadder)
            } else if world.is_ladder(target.up()) {
                Err(DigError::SupportsLadder)
            } else {
                Ok(())
            }
        }
        OrderKind::Smooth => {
            check_diggable(world, target)?;
            if world.is_smooth(target) {
                Err(DigError::AlreadySmooth)
            } else if !is_wall(world, target) {
                Err(DigError::NotWall)
            } else {
                Ok(())
            }
        }
        OrderKind::SmoothFloor => {
            check_diggable(world, target)?;
            if world.is_smooth_floor(target) {
                Err(DigError::AlreadySmooth)
            } else if !is_floor(world, target) {
                Err(DigError::NotRoomFloor)
            } else {
                Ok(())
            }
        }
    }
}

/// The cell of a stone to lay: open, or a ladder's level, with nothing in it but loose items, and nothing under it that needs it open.
fn check_open(world: &World, target: Pos, kind: OrderKind) -> Result<(), DigError> {
    if !world.in_bounds(target) {
        return Err(DigError::OutOfBounds);
    }
    if kind == OrderKind::Fill && world.is_ladder(target) {
        return Ok(());
    }
    if !world.is_air(target) {
        return Err(DigError::NotOpen);
    }
    let under = target.down();
    let walked = world.ramp(under).is_some() || world.wind(under).is_some();
    if world.object_at(target).is_some() || walked || world.is_ladder(under) {
        return Err(DigError::InTheWay);
    }
    Ok(())
}

/// Whether the block at `p` is a wall a dwarf can smooth, or did: a cube beside a cell of its level
/// he can stand in, or beside the open height of a room.
fn is_wall(world: &World, p: Pos) -> bool {
    world.is_full(p) && !beside_wall(world, p).is_empty()
}

/// Whether the block at `p` is a floor a dwarf can smooth, or did: a cube of rock or earth under a cell
/// he can stand in, itself under a roof.
pub fn is_floor(world: &World, p: Pos) -> bool {
    let on = p.up();
    world.is_full(p)
        && world.get(p) != BlockKind::Grass
        && world.is_air(on)
        && world.is_standable(on)
        && world.is_roofed(on)
}

/// How far (blocks along x and z added) a torch keeps the next one it can be seen from, on its level.
pub const TORCH_STEPS: u32 = 5;

/// Whether a dwarf standing at `from`, done smoothing the wall `target`, hangs a torch on its side
/// there, and which side that is: under a roof, no torch in sight within `TORCH_STEPS`, the wall going
/// on past it both ways (no torch in a doorway, where it would light neither room), and not in the room's corner while the wall beside goes on past it (a torch
/// there would light half as much).
pub(super) fn torch_side(world: &World, target: Pos, from: Pos) -> Option<Dir> {
    let side = Dir::ALL.into_iter().find(|d| d.step(target, 0) == from)?;
    if !world.is_roofed(from) {
        return None;
    }
    let along = match side {
        Dir::PlusX | Dir::MinusX => [Dir::PlusZ, Dir::MinusZ],
        Dir::PlusZ | Dir::MinusZ => [Dir::PlusX, Dir::MinusX],
    };
    if !(along.into_iter()).all(|way| world.is_full(way.step(target, 0))) {
        return None;
    }
    let corner = |cell: Pos| {
        along
            .into_iter()
            .any(|way| world.is_full(way.step(cell, 0)))
    };
    let better = |way: Dir| {
        let (cell, wall) = (way.step(from, 0), way.step(target, 0));
        world.is_standable(cell) && world.is_full(wall) && !corner(cell)
    };
    if corner(from) && along.into_iter().any(better) {
        return None;
    }
    let reach = TORCH_STEPS as i32;
    let near = (-reach..=reach)
        .flat_map(|dz| (-reach..=reach).map(move |dx| from.offset(dx, 0, dz)))
        .filter(|&cell| manhattan(from, cell) <= TORCH_STEPS && !world.is_full(cell));
    let lit = |cell: Pos| {
        Dir::ALL
            .into_iter()
            .any(|way| world.block(way.step(cell, 0)).torch() == Some(way.opposite()))
    };
    (!near
        .into_iter()
        .any(|cell| lit(cell) && in_sight(world, from, cell)))
    .then_some(side)
}

/// Whether no cube stands between two cells of a level, going from middle to middle.
pub fn in_sight(world: &World, from: Pos, to: Pos) -> bool {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let steps = 8 * dx.abs().max(dz.abs());
    // The cell `k` steps on, a middle being half a cell in: in halves of a step.
    let on = |start: i32, way: i32, k: i32| {
        (2 * steps * start + steps + 2 * way * k).div_euclid(2 * steps)
    };
    (1..steps).all(|k| !world.is_full(Pos::new(on(from.x, dx, k), from.y, on(from.z, dz, k))))
}

/// The cells a dwarf can stand in to smooth the wall `target`: beside it on its level, or, for one higher in a room, on the floor
/// right under the open cell beside it (as `BringDown` reaches a ceiling).
fn beside_wall(world: &World, target: Pos) -> Vec<Pos> {
    (HORIZONTAL.iter())
        .filter_map(|&(dx, dz)| {
            let q = target.offset(dx, 0, dz);
            if world.is_standable(q) {
                return Some(q);
            }
            if !world.is_air(q) || !world.is_roofed(q) {
                return None;
            }
            (1..super::ROOM_HEIGHTS.1)
                .map(|k| q.offset(0, -k, 0))
                .find(|&f| !world.is_air(f) || world.is_floor(f))
                .filter(|&f| world.is_floor(f) && world.is_standable(f))
        })
        .collect()
}

/// The wall `p` and those over it up to the ceiling of the room it is beside, from the lowest.
pub fn wall_column(world: &World, p: Pos) -> Vec<Pos> {
    let up = |k: i32| p.offset(0, k, 0);
    if !is_wall(world, p) {
        return Vec::new();
    }
    let height = (HORIZONTAL.iter())
        .map(|&(dx, dz)| p.offset(dx, 0, dz))
        .filter(|&q| world.is_standable(q) && world.is_roofed(q))
        .map(|q| {
            (0..super::ROOM_HEIGHTS.1)
                .take_while(|&k| world.is_air(q.offset(0, k, 0)))
                .count() as i32
        })
        .max()
        .unwrap_or(1);
    (std::iter::once(p))
        .chain((1..height).map(up).filter(|&q| is_wall(world, q)))
        .collect()
}

/// No tree or boulder stands on `target`: a tree is felled first (`UnderTree`, which says so).
fn check_no_object_on(world: &World, target: Pos) -> Result<(), DigError> {
    match world.object_at(target.up()) {
        Some(o) if o.kind == ObjectKind::Tree => Err(DigError::UnderTree),
        Some(_) => Err(DigError::SupportsObject),
        None => Ok(()),
    }
}

/// Every order's target: inside the world, solid, above the bedrock layer.
fn check_diggable(world: &World, target: Pos) -> Result<(), DigError> {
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
    if world.is_ladder(target) {
        return Err(DigError::OnLadder);
    }
    Ok(())
}

/// A dug block goes: nothing may rest on it.
fn check_nothing_on(world: &World, target: Pos) -> Result<(), DigError> {
    check_no_object_on(world, target)?;
    if world.ramp(target.up()).is_some() {
        return Err(DigError::SupportsRamp);
    }
    if world.is_ladder(target.up()) {
        return Err(DigError::SupportsLadder);
    }
    Ok(())
}

/// The blocks to dig sideways that can only be dug from above now, and the areas (orders side by side on
/// one level) someone digs into from their own level, which come to them (`Sim::assign`).
struct Roofs {
    above: BTreeSet<OrderId>,
    /// The number of the area each block to dig is in. Empty when `above` is.
    areas: Areas,
    /// Per area dug into, the most urgent of the tasks at work there.
    opening: Vec<Option<Priority>>,
}

impl Roofs {
    fn new(sim: &Sim, free: &[Task], reaches: &[Reach]) -> Self {
        let above: BTreeSet<OrderId> = (free.iter())
            .filter(|t| !sim.plain_routes && t.kind == OrderKind::Dig)
            .filter(|t| !sim.faced(t.target, reaches))
            .map(|t| t.id)
            .collect();
        let mut digs: Vec<Pos> = Vec::new();
        if !above.is_empty() {
            digs.extend(
                (sim.tasks.iter())
                    .filter(|t| t.kind == OrderKind::Dig)
                    .map(|t| t.target),
            );
        }
        let areas = Areas::new(&digs);
        let mut roofs = Self {
            above,
            opening: vec![None; areas.count as usize],
            areas,
        };
        if roofs.above.is_empty() {
            return roofs;
        }
        for job in (sim.dwarves.iter()).filter_map(|d| d.dig_job()) {
            let task = sim.tasks.iter().find(|t| t.id == job.order);
            if let Some(task) = task.filter(|t| sim.faced(t.target, reaches)) {
                roofs.dug_into(task);
            }
        }
        roofs
    }

    /// `task` is worked on.
    fn dug_into(&mut self, task: &Task) {
        if task.kind != OrderKind::Dig || self.above.contains(&task.id) {
            return;
        }
        if let Some(area) = self.areas.of(task.target) {
            let first = self.opening[area as usize].get_or_insert(task.priority);
            *first = task.priority.min(*first);
        }
    }

    /// The area of `task` when it can only be dug from above: the same for the whole pass.
    fn roofed(&self, task: &Task) -> Option<u32> {
        (self.above.contains(&task.id)).then(|| self.areas.of(task.target))?
    }

    /// Whether a task is left for the digging to come to it, `roofed` and `priority` being its own: not when it is more
    /// urgent.
    fn waits(&self, roofed: Option<u32>, priority: Priority) -> bool {
        (roofed.and_then(|area| self.opening[area as usize])).is_some_and(|first| first <= priority)
    }
}

/// Blocks in areas, those side by side on one level in the same, numbered from 0: a grid over the box round them (an
/// assignment asks for every block ordered).
struct Areas {
    min: Pos,
    size: Pos,
    /// 0 for no block of them, else the area's number and 1.
    cells: Vec<u32>,
    count: u32,
}

impl Areas {
    fn new(blocks: &[Pos]) -> Self {
        let (mut min, mut max) = (Pos::new(0, 0, 0), Pos::new(-1, -1, -1));
        if let Some(&first) = blocks.first() {
            (min, max) = (first, first);
        }
        for b in blocks {
            min = Pos::new(min.x.min(b.x), min.y.min(b.y), min.z.min(b.z));
            max = Pos::new(max.x.max(b.x), max.y.max(b.y), max.z.max(b.z));
        }
        let size = max.offset(1 - min.x, 1 - min.y, 1 - min.z);
        const UNNUMBERED: u32 = u32::MAX;
        let mut areas = Self {
            min,
            size,
            cells: vec![0; grid_volume(size)],
            count: 0,
        };
        for &b in blocks {
            let at = areas.index(b).expect("inside the box");
            areas.cells[at] = UNNUMBERED;
        }
        let mut open = Vec::new();
        for &b in blocks {
            open.push(b);
            let before = areas.count;
            while let Some(p) = open.pop() {
                let Some(at) = areas.index(p).filter(|&at| areas.cells[at] == UNNUMBERED) else {
                    continue;
                };
                areas.count = before + 1;
                areas.cells[at] = areas.count;
                open.extend(HORIZONTAL.map(|(dx, dz)| p.offset(dx, 0, dz)));
            }
        }
        areas
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let d = p.offset(-self.min.x, -self.min.y, -self.min.z);
        d.is_within(self.size).then(|| grid_index(self.size, d))
    }

    /// The area of block `p`, if it is one of them.
    fn of(&self, p: Pos) -> Option<u32> {
        self.cells[self.index(p)?].checked_sub(1)
    }
}

/// What digging a block sideways (`OrderKind::Dig`) from the ground over it, bent to his feet, adds to
/// the way there (`MoveKind::cost`): 32 flat steps, more than a climb down. So he climbs down into the gallery, or walks round
/// to the hill's foot, and digs it standing before it, unless that is much farther or cannot be.
const FROM_ABOVE_COST: u32 = 32 * STEP_TICKS;
/// The same in cells, where tasks are ordered by their distance (`Sim::assign`).
const FROM_ABOVE_CELLS: u32 = 16;

/// Cells a dwarf can dig `target` from: horizontally next to it, with the target at
/// floor level, foot level or head level; or the ladder block under it (over his head).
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
    if world.is_ladder(target.down()) && world.is_standable(target.down()) {
        spots.push(target.down());
    }
    spots
}

/// The blocks an order changes, in the order they are worked: a ramp order's headroom (the block
/// above its target, while solid), then its target.
pub(super) fn order_blocks(world: &World, target: Pos, kind: OrderKind) -> Vec<Pos> {
    let mut blocks = Vec::with_capacity(2);
    if kind.needs_headroom() && world.get(target.up()).is_solid() {
        blocks.push(target.up());
    }
    blocks.push(target);
    blocks
}

/// What block `p`, one of `order_blocks`, becomes when the order is done: the ramp for a ramp
/// order's target, the ladder block for a ladder level (`BlockKind::cut_into` its material), the same
/// block smooth for a wall or a floor smoothed, air
/// otherwise (a felled tree's cell is air already: the order changes no block).
pub(super) fn block_after(world: &World, p: Pos, target: Pos, kind: OrderKind) -> Block {
    match (kind, kind.ramp()) {
        (OrderKind::Fill, _) => Block::smooth(BlockKind::Rock, None),
        (OrderKind::BuildWind(w), _) if p == target => Block::wind(BlockKind::Rock, w),
        (OrderKind::Wind(w), _) if p == target => Block::wind(world.get(p).cut_into(), w),
        (OrderKind::Build(rise), _) if p == target => Block::step(BlockKind::Rock, rise),
        (OrderKind::Step(rise), _) if p == target => Block::step(world.get(p).cut_into(), rise),
        (_, Some(rise)) if p == target => Block::ramp(world.get(p).cut_into(), rise),
        (OrderKind::Ladder(wall), _) if p == target => Block::ladder(world.get(p).cut_into(), wall),
        (OrderKind::Smooth, _) => world.block(p).with_smooth_sides(None),
        (OrderKind::SmoothFloor, _) => world.block(p).with_smooth_floor(),
        _ => Block::AIR,
    }
}

/// Cells a dwarf can do an order from, standing there now and still in `after`, the world with
/// the order done. Digs and felling: `dig_spots` (a tree's cell is the target). A ladder level:
/// those, and the cell on top of it (he carves the ladder on down under his feet). A wall to smooth:
/// the cells beside it on its level (`beside_wall`); a floor, those beside the cell on it. Ramps: the
/// cell next to the target from which he walks onto the new ramp afterwards, by its low end for
/// a ramp up (onto it, going up) and by its high end for a ramp down (onto it, going down), any side for stairs; a
/// floor, or a ramp leading on in the same line.
pub fn order_spots(world: &World, after: &World, target: Pos, kind: OrderKind) -> Vec<Pos> {
    let (side, onto) = match kind {
        OrderKind::Dig | OrderKind::DigDown | OrderKind::Fell => return dig_spots(world, target),
        OrderKind::Fill
        | OrderKind::Build(_)
        | OrderKind::Wind(_)
        | OrderKind::BuildWind(_)
        | OrderKind::TakeLadder => {
            let mut spots = dig_spots(world, target);
            // A ladder's level is walled up from the one over it too.
            spots.extend(world.is_ladder(target).then_some(target.up()));
            spots.retain(|&q| world.is_standable(q) && after.is_standable(q));
            return spots;
        }
        OrderKind::BringDown => {
            let mut spots = dig_spots(world, target);
            spots.extend(
                floor_under(world, target)
                    .into_iter()
                    .filter(|&q| world.is_standable(q)),
            );
            return spots;
        }
        OrderKind::Ladder(_) => {
            let on = target.up();
            let mut spots = dig_spots(world, target);
            if world.is_standable(on) && after.is_standable(on) {
                spots.push(on);
            }
            return spots;
        }
        OrderKind::Smooth => return beside_wall(world, target),
        OrderKind::SmoothFloor => return beside_wall(world, target.up()),
        OrderKind::Step(_) => {
            return beside(world, target, kind)
                .filter(|&q| {
                    world.is_standable(q)
                        && after.is_standable(q)
                        && move_between(after, q, target).is_some()
                })
                .collect();
        }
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

#[cfg(test)]
thread_local! {
    /// How many plans (`Sim::plan`: a trap check and a path search at worst) this thread made: a
    /// test's own count.
    static PLANS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::BlockKind;

    /// Open ground at level 3, and from x = 8 on a mountain three blocks high.
    fn mountain() -> World {
        let mut world = World::new(Pos::new(32, 8, 32));
        for z in 0..32 {
            for x in 0..32 {
                for y in 0..=if x >= 8 { 5 } else { 2 } {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        world
    }

    /// A 20 x 20 room drawn in a mountain two blocks behind its face waits at no planning cost:
    /// with ten dwarves idle every tick, its 400 tasks never reach `plan` (no trap check, no path
    /// search), only `assign`'s lookup of the cells next to each in the cached regions. Once its
    /// entrance is ordered, the way in is found and the digging starts.
    #[test]
    fn a_large_waiting_room_costs_no_plan_a_tick() {
        let world = mountain();
        let spawns: Vec<Pos> = (0..10)
            .map(|i| Pos::new(1 + i % 5, 3, 13 + i / 5))
            .collect();
        let mut sim = Sim::with_world(42, world, &spawns);
        let room: Vec<Pos> = (6..26)
            .flat_map(|z| (10..30).map(move |x| Pos::new(x, 3, z)))
            .collect();
        assert!(
            sim.order_area(&room, OrderKind::Dig)
                .iter()
                .all(Result::is_ok)
        );
        assert_eq!(sim.tasks().len(), 400);
        for _ in 0..100 {
            let before = PLANS.with(|n| n.get());
            sim.tick();
            assert_eq!(PLANS.with(|n| n.get()), before, "tick {}", sim.tick_count());
        }
        assert_eq!(sim.tasks().len(), 400);
        for x in [8, 9] {
            sim.order_dig(Pos::new(x, 3, 15)).unwrap();
        }
        let before = PLANS.with(|n| n.get());
        for _ in 0..300 {
            sim.tick();
        }
        assert!(PLANS.with(|n| n.get()) > before);
        assert!(sim.tasks().len() < 400, "the room's digging began");
    }

    /// `area_waves` told plainly: the regions found anew, and each wave on a new copy of the world.
    fn plain_waves(sim: &Sim, targets: &[Pos], kind: OrderKind) -> Vec<Result<usize, DigError>> {
        let reaches = sim.reaches();
        let mut clicks = sim.clone();
        let mut taken = Vec::new();
        let mut results: Vec<Result<usize, DigError>> = (targets.iter())
            .map(|&p| {
                let designated = clicks.designated_blocks().collect();
                clicks.check_order_in(&mut None, &designated, p, kind, &reaches)?;
                clicks.push_whole(p, kind);
                taken.push((p, kind));
                Ok(0)
            })
            .collect();
        for wave in 1.. {
            let (mut later, regions) = sim.later(&taken);
            let before = taken.len();
            for (result, &p) in results.iter_mut().zip(targets) {
                if *result == Err(DigError::Unreachable) {
                    match takes_later(&mut later, &regions, p, kind) {
                        Ok(true) => {
                            *result = Ok(wave);
                            taken.push((p, kind));
                        }
                        Ok(false) => {}
                        Err(reason) => *result = Err(reason),
                    }
                }
            }
            if taken.len() == before {
                break;
            }
        }
        for r in &mut results {
            if *r == Err(DigError::Unreachable) {
                *r = Ok(usize::MAX);
            }
        }
        results
    }

    /// Drags given one on top of the other in a colony at work at the foot of a mountain, one dwarf apart on its top, which has its regions and its
    /// copy of the world kept: each gives the orders `plain_waves` tells, in its order, and leaves the copy as it was.
    #[test]
    fn an_area_is_ordered_from_what_is_kept_as_from_scratch() {
        let mut world = mountain();
        for (x, z) in (0..32).flat_map(|x| (0..32).map(move |z| (x, z))) {
            if (x * 7 + z * 3) % 11 == 0 && x != 1 {
                world.add_object(ObjectKind::Tree, Pos::new(x, if x >= 8 { 6 } else { 3 }, z));
            }
        }
        let spawns: Vec<Pos> = (0..5)
            .map(|i| Pos::new(1, 3, 10 + 2 * i))
            .chain([Pos::new(20, 6, 20)])
            .collect();
        let start = Sim::with_world(42, world, &spawns);
        let mut sim = start.clone();
        let mut seed: u64 = 7;
        let mut next = |n: i32| {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        let (mut warm, mut waiting, mut refused) = (0, 0, 0);
        let mut taken = [0; 3];
        // Drags with a second wave or more while dwarves are apart, and drags to smooth that gave an order.
        let (mut apart, mut smoothed) = (0, 0);
        for round in 0..300 {
            if round % 10 == 0 {
                sim = start.clone(); // before the digs join the two groups for good
            }
            let (kind, y) = [
                (OrderKind::Dig, 3),
                (OrderKind::Dig, 4),
                (OrderKind::DigDown, 2),
                (OrderKind::DigDown, 5),
                (OrderKind::Fell, 3),
                (OrderKind::Fell, 6),
                (OrderKind::Smooth, 3),
                (OrderKind::Smooth, 5),
            ][next(8) as usize];
            let low = Pos::new(next(24), y, next(24));
            let (w, h) = (1 + next(9), 1 + next(9));
            let targets: Vec<Pos> = (0..h)
                .flat_map(|z| (0..w).map(move |x| low.offset(x, 0, z)))
                .filter(|&p| sim.world.in_bounds(p))
                .collect();
            let waves = plain_waves(&sim, &targets, kind);
            let mut plain: Vec<(usize, Pos)> = (waves.iter().zip(&targets))
                .filter_map(|(w, &p)| Some(((*w).ok()?, p)))
                .collect();
            plain.sort_by_key(|&(w, _)| w);
            let deep = waves
                .iter()
                .any(|w| w.is_ok_and(|w| (2..usize::MAX).contains(&w)));
            apart += usize::from(deep && sim.reaches().len() > 1);
            smoothed += usize::from(kind == OrderKind::Smooth && !plain.is_empty());
            let queued = sim.tasks.len();
            warm += usize::from(sim.reach_cache.0.is_some());
            let results = sim.order_area(&targets, kind);
            assert_eq!(
                (results.iter().map(|r| r.err())).collect::<Vec<_>>(),
                (waves.iter().map(|w| w.err())).collect::<Vec<_>>(),
                "round {round}"
            );
            assert_eq!(
                (sim.tasks[queued..].iter().map(|t| t.target)).collect::<Vec<_>>(),
                (plain.iter().map(|&(_, p)| p)).collect::<Vec<_>>(),
                "round {round}"
            );
            sim.assert_scratch_is_the_world();
            for wave in waves {
                *match wave {
                    Ok(usize::MAX) => &mut waiting,
                    Ok(w) => &mut taken[w.min(2)],
                    Err(_) => &mut refused,
                } += 1;
            }
            for _ in 0..100 {
                sim.tick();
            }
        }
        let seen = [warm, taken[0], taken[1], taken[2], waiting, refused];
        assert!(seen.iter().all(|&n| n > 20), "{seen:?}");
        assert!(apart > 10 && smoothed > 3, "{apart} {smoothed}");
    }
}
