//! What can be ordered, and why not: the kinds of orders, their priority, a task of the list, the refusals in the player's words.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::level::Level;
use crate::sim::{OrderId, RoomTurn};
use crate::world::{Dir, Pos, Wind, World};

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
    pub(in crate::sim) fn in_room(&self, room: OrderId) -> bool {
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
