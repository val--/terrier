//! Block grid and world objects. Coordinates: x and z horizontal, y up.
//! Block `p` fills the unit cube `[p, p + 1)` in world units, or, for a ramp, the wedge of it
//! under a slope rising from the floor on one side to the top on the opposite side.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    pub const fn offset(self, dx: i32, dy: i32, dz: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.z + dz)
    }

    pub const fn up(self) -> Self {
        self.offset(0, 1, 0)
    }

    pub const fn down(self) -> Self {
        self.offset(0, -1, 0)
    }

    /// Inside the box from the origin to `size` (excluded).
    pub const fn is_within(self, size: Pos) -> bool {
        self.x >= 0
            && self.y >= 0
            && self.z >= 0
            && self.x < size.x
            && self.y < size.y
            && self.z < size.z
    }
}

/// Number of cells in a grid of `size`.
pub(crate) const fn grid_volume(size: Pos) -> usize {
    (size.x * size.y * size.z) as usize
}

/// Whether a grid of `size` has `cells` cells, whatever a damaged save gives as its size (`grid_volume` takes a size
/// known to be good).
fn is_volume(size: Pos, cells: usize) -> bool {
    let side = |n: i32| usize::try_from(n).ok().filter(|&n| n > 0);
    let volume = || {
        side(size.x)?
            .checked_mul(side(size.y)?)?
            .checked_mul(side(size.z)?)
    };
    volume() == Some(cells)
}

/// Where cell `p`, inside `size`, is in a grid stored layer by layer from the bottom, each layer
/// row by row along x: the order of `World`'s blocks, `Known`'s bits and the path searches'
/// arrays.
pub(crate) const fn grid_index(size: Pos, p: Pos) -> usize {
    ((p.y * size.z + p.z) * size.x + p.x) as usize
}

/// The cell at `index` in the order of `grid_index`.
pub(crate) const fn grid_cell(size: Pos, index: usize) -> Pos {
    let i = index as i32;
    Pos::new(i % size.x, i / (size.x * size.z), (i / size.x) % size.z)
}

/// The four horizontal directions, as (dx, dz).
pub const HORIZONTAL: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// A horizontal direction; `Dir::ALL` is in the order of `HORIZONTAL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dir {
    PlusX,
    MinusX,
    PlusZ,
    MinusZ,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::PlusX, Dir::MinusX, Dir::PlusZ, Dir::MinusZ];

    /// (dx, dz).
    pub const fn delta(self) -> (i32, i32) {
        HORIZONTAL[self as usize]
    }

    pub const fn opposite(self) -> Dir {
        match self {
            Dir::PlusX => Dir::MinusX,
            Dir::MinusX => Dir::PlusX,
            Dir::PlusZ => Dir::MinusZ,
            Dir::MinusZ => Dir::PlusZ,
        }
    }

    /// A quarter turn the other way.
    pub const fn anticlockwise(self) -> Dir {
        self.clockwise().opposite()
    }

    /// A quarter turn clockwise seen from above (x east, z south): east, south, west, north.
    pub const fn clockwise(self) -> Dir {
        match self {
            Dir::PlusX => Dir::PlusZ,
            Dir::PlusZ => Dir::MinusX,
            Dir::MinusX => Dir::MinusZ,
            Dir::MinusZ => Dir::PlusX,
        }
    }

    /// `p` moved one cell this way, `dy` levels up.
    pub const fn step(self, p: Pos, dy: i32) -> Pos {
        let (dx, dz) = self.delta();
        p.offset(dx, dy, dz)
    }

    /// How far a point at cell-local `(fx, fz)` (each in [0, 1]) is along this direction, from
    /// 0 on the cell's side opposite to it to 1 on its side.
    pub fn along(self, fx: f32, fz: f32) -> f32 {
        match self {
            Dir::PlusX => fx,
            Dir::MinusX => 1.0 - fx,
            Dir::PlusZ => fz,
            Dir::MinusZ => 1.0 - fz,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BlockKind {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Rock = 3,
}

impl BlockKind {
    pub fn is_solid(self) -> bool {
        self != BlockKind::Air
    }

    /// Pickaxe hits needed to remove the block (its durability), `None` if it cannot be dug.
    pub fn dig_hits(self) -> Option<u32> {
        match self {
            BlockKind::Air => None,
            BlockKind::Grass => Some(2),
            BlockKind::Dirt => Some(3),
            BlockKind::Rock => Some(5),
        }
    }

    /// What a block of this kind shows once dwarves cut into it: turf gives way to the dirt
    /// under it (a carved ramp's slope is bare earth, like a trench floor); dirt and rock stay.
    pub fn cut_into(self) -> Self {
        match self {
            BlockKind::Grass => BlockKind::Dirt,
            kind => kind,
        }
    }
}

/// Shape of a non-air block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Fills its cell.
    Cube,
    /// The same, worked smooth by a dwarf: its sides (`OrderKind::Smooth`, a room's wall), its top
    /// (`OrderKind::SmoothFloor`, a room's floor) or both. A cube in every other way
    /// (`Block::is_full`), dug and carved as one.
    Smooth(Finish),
    /// A wedge rising towards the direction: full height on that side, nothing on the opposite
    /// side, a full square underneath. A dwarf walks on its slope; it rests on a cube below.
    Ramp(Dir),
    /// One flight of a room's stairs, cut in the rock (`OrderKind::Step`): a ramp in every way
    /// (`Block::ramp_dir`), but its sides are open: a dwarf steps off it onto the floor beside its foot or its
    /// head (`path::moves`), as he does off a real stair.
    Step(Dir),
    /// One level of a ladder: a shaft cell a dwarf stands in and climbs, one level per move, to
    /// the ladder cell (or the open floor) right above it, or down to the ladder right under it.
    /// It rests on a cube or another ladder. Not flat floor: nothing is laid on it. The direction
    /// is its wall: the side of its cell the wooden ladder stands against, chosen once when the
    /// ladder is ordered (`ladder_wall_for`) and never changed by what is dug around it.
    Ladder(Dir),
    /// A quarter of a turn of a spiral staircase, two a level round a post four cells share (`Wind`). Nothing holds it but the post.
    Wind(Wind),
}

/// One cell of a spiral staircase, which winds clockwise as it goes up, half a turn a level: the lower or the upper half of a level's rise,
/// on wedge-shaped treads round a post at the corner of the cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Wind {
    /// The way one leaves it going up.
    pub way: Dir,
    /// The upper half: it ends on the level above.
    pub high: bool,
}

impl Wind {
    /// The way one comes into it going up.
    pub const fn enters(self) -> Dir {
        self.way.anticlockwise()
    }

    /// The cell and the quarter after the one in `p`, going up.
    pub const fn next(self, p: Pos) -> (Pos, Wind) {
        let next = Wind {
            way: self.way.clockwise(),
            high: !self.high,
        };
        (self.way.step(p, self.high as i32), next)
    }

    /// The post, from the middle of the cell, in halves of a block along x and z.
    pub const fn post(self) -> (i32, i32) {
        let ((ax, az), (bx, bz)) = (self.way.delta(), self.enters().delta());
        (ax - bx, az - bz)
    }

    /// How high over its cell's floor its tread is, a share `turn` (0 to 1) of the way through it.
    pub fn rise(self, turn: f32) -> f32 {
        0.5 * (turn + f32::from(self.high as u8))
    }

    /// How far through it the point at cell-local `(fx, fz)` is, 0 to 1.
    pub fn turn(self, fx: f32, fz: f32) -> f32 {
        let (px, pz) = self.post();
        let (x, z) = (fx - 0.5 - 0.5 * px as f32, fz - 0.5 - 0.5 * pz as f32);
        let along = |(dx, dz): (i32, i32)| (x * dx as f32 + z * dz as f32).max(0.0);
        let (on, from) = (
            along(self.enters().delta()),
            along(self.way.opposite().delta()),
        );
        on.atan2(from) / std::f32::consts::FRAC_PI_2
    }

    /// Whether one steps between it, in the cell `p`, and flat ground in the cell beside it on `side`, `up` levels over its own: where its
    /// treads are nearly level with it.
    pub fn opens(self, side: Dir, up: i32) -> bool {
        if self.high {
            side == self.enters() && up == 1
        } else {
            (side == self.way.opposite() || side == self.enters().opposite()) && up == 0
        }
    }
}

/// A torch hung on a smooth wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Torch {
    /// The wall's side it hangs on.
    pub side: Dir,
    /// It burns; the player puts it out and lights it again (`Sim::light_torch`).
    pub lit: bool,
}

/// What of a cube a dwarf worked smooth (`Shape::Smooth`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Finish {
    /// Its sides, with the torch the dwarf put there, if he did (`Sim`'s `torch_side`).
    Sides(Option<Torch>),
    /// Its top, the floor of the cell over it.
    Floor,
    /// Both: a wall whose top is the floor of the level above.
    Both(Option<Torch>),
}

/// One cell of the grid: what it is made of and its shape. Air is always a "cube" of nothing.
/// Saved as one number (`kind + 4 * shape`, shape 0 for a cube, 1 + `Dir` for a ramp, 5 + `Dir`
/// for a ladder against that wall, 9 for a cube with smooth sides, 10 + `Dir` for
/// one with a torch on that side, 14 for one with a smooth top, 15 and 16 + `Dir` for both, 20 + `Dir` for a stair's flight, 24 + `Dir` for the lower half of a spiral's level and 28 + `Dir` for the upper, 32 + `Dir` for smooth sides with a torch put out, 36 + `Dir` with a smooth top too), so a save cannot hold an air ramp or an air ladder. Format 10
/// saves wrote every ladder as shape 5 with no wall: read as `Dir::PlusX`, then given its wall on
/// load (`save.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "u8", try_from = "u8")]
pub struct Block {
    kind: BlockKind,
    shape: Shape,
}

impl Block {
    pub const AIR: Block = Block {
        kind: BlockKind::Air,
        shape: Shape::Cube,
    };

    pub const fn cube(kind: BlockKind) -> Self {
        Self {
            kind,
            shape: Shape::Cube,
        }
    }

    /// Panics on an air ramp.
    pub fn ramp(kind: BlockKind, dir: Dir) -> Self {
        assert!(kind.is_solid(), "a ramp must be made of something");
        Self {
            kind,
            shape: Shape::Ramp(dir),
        }
    }

    /// A flight of stairs. Panics on an air one.
    pub fn step(kind: BlockKind, dir: Dir) -> Self {
        Self {
            shape: Shape::Step(dir),
            ..Self::ramp(kind, dir)
        }
    }

    /// A quarter of a spiral staircase. Panics on an air one.
    pub fn wind(kind: BlockKind, wind: Wind) -> Self {
        assert!(kind.is_solid(), "stairs must be made of something");
        Self {
            kind,
            shape: Shape::Wind(wind),
        }
    }

    /// A ladder block standing against its `wall`. Panics on an air ladder.
    pub fn ladder(kind: BlockKind, wall: Dir) -> Self {
        assert!(kind.is_solid(), "a ladder must be made of something");
        Self {
            kind,
            shape: Shape::Ladder(wall),
        }
    }

    /// The cube of `kind` with its sides smooth, a torch on its side `torch`. Panics on air.
    pub fn smooth(kind: BlockKind, torch: Option<Dir>) -> Self {
        Self::cube(kind).with_smooth_sides(torch)
    }

    /// The same cube with its sides smooth too, a torch burning on its side `torch`. Panics on what is no cube.
    pub fn with_smooth_sides(self, torch: Option<Dir>) -> Self {
        self.with_torch(torch.map(|side| Torch { side, lit: true }))
    }

    /// The same cube with its sides smooth and `torch` on it. Panics on what is no cube.
    pub fn with_torch(self, torch: Option<Torch>) -> Self {
        self.finished(match self.shape {
            Shape::Smooth(Finish::Floor | Finish::Both(_)) => Finish::Both(torch),
            _ => Finish::Sides(torch),
        })
    }

    /// The same cube with its top smooth too. Panics on what is no cube.
    pub fn with_smooth_floor(self) -> Self {
        self.finished(match self.shape {
            Shape::Smooth(Finish::Sides(torch) | Finish::Both(torch)) => Finish::Both(torch),
            _ => Finish::Floor,
        })
    }

    fn finished(self, finish: Finish) -> Self {
        assert!(self.is_full(), "only a cube is worked smooth: {self:?}");
        Self {
            kind: self.kind,
            shape: Shape::Smooth(finish),
        }
    }

    pub const fn kind(self) -> BlockKind {
        self.kind
    }

    pub const fn shape(self) -> Shape {
        self.shape
    }

    /// The direction the ramp, or the stairs' flight, rises towards, `None` for cubes and air.
    pub const fn ramp_dir(self) -> Option<Dir> {
        match self.shape {
            Shape::Ramp(d) | Shape::Step(d) => Some(d),
            Shape::Cube | Shape::Smooth(_) | Shape::Ladder(_) | Shape::Wind(_) => None,
        }
    }

    /// The quarter of a spiral staircase it is.
    pub const fn winding(self) -> Option<Wind> {
        match self.shape {
            Shape::Wind(wind) => Some(wind),
            _ => None,
        }
    }

    /// A flight of stairs (`Shape::Step`).
    pub const fn is_step(self) -> bool {
        matches!(self.shape, Shape::Step(_))
    }

    /// A ladder block.
    pub fn is_ladder(self) -> bool {
        self.ladder_wall().is_some()
    }

    /// The wall a ladder block's ladder stands against, `None` for any other block.
    pub const fn ladder_wall(self) -> Option<Dir> {
        match self.shape {
            Shape::Ladder(wall) => Some(wall),
            Shape::Cube | Shape::Smooth(_) | Shape::Ramp(_) | Shape::Step(_) | Shape::Wind(_) => {
                None
            }
        }
    }

    /// A non-air cube: fills the cell, supports what stands on it, blocks the way.
    pub fn is_full(self) -> bool {
        self.kind.is_solid() && matches!(self.shape, Shape::Cube | Shape::Smooth(_))
    }

    /// A cube whose sides a dwarf worked smooth.
    pub fn is_smooth(self) -> bool {
        matches!(
            self.shape,
            Shape::Smooth(Finish::Sides(_) | Finish::Both(_))
        )
    }

    /// A cube whose top a dwarf worked smooth.
    pub fn is_smooth_floor(self) -> bool {
        matches!(self.shape, Shape::Smooth(Finish::Floor | Finish::Both(_)))
    }

    /// The side of a smooth wall a torch hangs on, burning or not, if one does.
    pub fn torch(self) -> Option<Dir> {
        self.hung_torch().map(|torch| torch.side)
    }

    /// The torch on a smooth wall, if one hangs there.
    pub const fn hung_torch(self) -> Option<Torch> {
        match self.shape {
            Shape::Smooth(Finish::Sides(torch) | Finish::Both(torch)) => torch,
            Shape::Smooth(Finish::Floor)
            | Shape::Cube
            | Shape::Ramp(_)
            | Shape::Step(_)
            | Shape::Wind(_)
            | Shape::Ladder(_) => None,
        }
    }
}

impl From<Block> for u8 {
    fn from(b: Block) -> u8 {
        let shape = match b.shape {
            Shape::Cube => 0,
            Shape::Ramp(d) => 1 + d as u8,
            Shape::Ladder(wall) => 5 + wall as u8,
            Shape::Smooth(Finish::Sides(Some(Torch { side, lit: false }))) => 32 + side as u8,
            Shape::Smooth(Finish::Both(Some(Torch { side, lit: false }))) => 36 + side as u8,
            Shape::Smooth(Finish::Sides(torch)) => 9 + torch.map_or(0, |t| 1 + t.side as u8),
            Shape::Smooth(Finish::Floor) => 14,
            Shape::Smooth(Finish::Both(torch)) => 15 + torch.map_or(0, |t| 1 + t.side as u8),
            Shape::Step(d) => 20 + d as u8,
            Shape::Wind(w) => 24 + w.way as u8 + 4 * w.high as u8,
        };
        b.kind as u8 + 4 * shape
    }
}

impl TryFrom<u8> for Block {
    type Error = String;

    fn try_from(v: u8) -> Result<Block, String> {
        let kind = match v % 4 {
            0 => BlockKind::Air,
            1 => BlockKind::Grass,
            2 => BlockKind::Dirt,
            _ => BlockKind::Rock,
        };
        match v / 4 {
            0 => Ok(Block::cube(kind)),
            s @ 1..=4 if kind.is_solid() => Ok(Block {
                kind,
                shape: Shape::Ramp(Dir::ALL[s as usize - 1]),
            }),
            s @ 5..=8 if kind.is_solid() => Ok(Block::ladder(kind, Dir::ALL[s as usize - 5])),
            s @ 9..=13 if kind.is_solid() => {
                let torch = (s > 9).then(|| Dir::ALL[s as usize - 10]);
                Ok(Block::smooth(kind, torch))
            }
            s @ 14..=19 if kind.is_solid() => {
                let floor = Block::cube(kind).with_smooth_floor();
                let torch = (s > 15).then(|| Dir::ALL[s as usize - 16]);
                Ok(if s == 14 {
                    floor
                } else {
                    floor.with_smooth_sides(torch)
                })
            }
            s @ 20..=23 if kind.is_solid() => Ok(Block::step(kind, Dir::ALL[s as usize - 20])),
            s @ 24..=31 if kind.is_solid() => Ok(Block::wind(
                kind,
                Wind {
                    way: Dir::ALL[s as usize % 4],
                    high: s >= 28,
                },
            )),
            s @ 32..=39 if kind.is_solid() => {
                let cube = Block::cube(kind);
                let cube = if s >= 36 {
                    cube.with_smooth_floor()
                } else {
                    cube
                };
                Ok(cube.with_torch(Some(Torch {
                    side: Dir::ALL[s as usize % 4],
                    lit: false,
                })))
            }
            _ => Err(format!("invalid block code {v}")),
        }
    }
}

/// Edge length of a chunk, the unit in which changes are reported to the view.
pub const CHUNK_SIZE: i32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectKind {
    Tree,
    Boulder,
}

/// Something standing in an air cell on top of a solid block. Blocks walking. A tree is taller
/// than its cell: see `tree_height`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldObject {
    pub kind: ObjectKind,
    pub pos: Pos,
}

/// The heights a tree may have, in levels: its trunk fills its own cell (its base, where the
/// object stands) and the cells above it up to its top, one cell wide (`World::trunk_at`); its
/// crown the cells around the trunk on its top `CROWN_LEVELS` levels (`World::crown`).
pub const TREE_HEIGHTS: [i32; 2] = [3, 4];
/// Levels of a tree's crown, counted down from its top.
pub const CROWN_LEVELS: i32 = 2;

/// See `tree_hash`.
pub const TREE_LEVELS: i32 = 24;

/// A number drawn from a tree's cell alone, so the trees of a seed are the same with or without
/// it (it takes nothing from the world generator's random streams) and need not be saved. Of its level,
/// what is left over `TREE_LEVELS`: under a world made deeper by as many (`Sim::deepened`), a tree is still the same.
fn tree_hash(base: Pos) -> u64 {
    crate::worldgen::mix(
        (base.x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (base.y.rem_euclid(TREE_LEVELS) as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (base.z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
            ^ 0x7EE5,
    )
}

/// How tall the tree standing at `base` is, in levels (`TREE_HEIGHTS`), by its position.
pub fn tree_height(base: Pos) -> i32 {
    TREE_HEIGHTS[(tree_hash(base) % TREE_HEIGHTS.len() as u64) as usize]
}

/// A number for the views, by the tree's position as its height: they pick its look and turn
/// from it.
pub fn tree_variant(base: Pos) -> u32 {
    (tree_hash(base) >> 32) as u32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub block: Pos,
    /// Outward normal of the face the ray entered through; zero when the ray starts inside the block.
    pub normal: Pos,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "WorldData")]
pub struct World {
    size: Pos,
    blocks: Vec<Block>,
    objects: Vec<WorldObject>,
    /// One bit per block, in `blocks`' order, set where an object stands: `object_at` runs for
    /// every cell a walk or a flood fill looks at, and most hold none. Derived from `objects`, not
    /// saved.
    #[serde(skip)]
    object_cells: Vec<u64>,
    /// `surface_level` of each column, by z then x: free time asks it of hundreds of columns for one walk to a view. Derived
    /// from `blocks` (`put`), not saved.
    #[serde(skip)]
    tops: Vec<i32>,
}

/// What a save holds of a `World`; loading derives the rest.
#[derive(Deserialize)]
struct WorldData {
    size: Pos,
    blocks: Vec<Block>,
    objects: Vec<WorldObject>,
}

impl From<WorldData> for World {
    /// Never panics: a save's world is checked after (`is_consistent`), so its bits cover its
    /// blocks, whatever its size says.
    fn from(data: WorldData) -> Self {
        let mut world = World {
            size: data.size,
            object_cells: vec![0; data.blocks.len().div_ceil(64)],
            blocks: data.blocks,
            objects: Vec::new(),
            tops: Vec::new(),
        };
        let s = data.size;
        if is_volume(s, world.blocks.len()) {
            world.tops = (0..s.z)
                .flat_map(|z| (0..s.x).map(move |x| Pos::new(x, s.y - 1, z)))
                .map(|top| world.top_from(top))
                .collect();
        }
        for o in &data.objects {
            if world.in_bounds(o.pos) && world.index(o.pos) < world.blocks.len() {
                world.mark_object(o.pos);
            }
        }
        world.objects = data.objects;
        world
    }
}

impl World {
    /// An all-air world. Panics on a non-positive size.
    pub fn new(size: Pos) -> Self {
        assert!(
            size.x > 0 && size.y > 0 && size.z > 0,
            "world size must be positive, got {size:?}"
        );
        Self {
            size,
            blocks: vec![Block::AIR; grid_volume(size)],
            objects: Vec::new(),
            object_cells: vec![0; grid_volume(size).div_ceil(64)],
            tops: vec![0; (size.x * size.z) as usize],
        }
    }

    /// Puts `block` in `p`, inside the world: every change to `blocks` goes through here.
    fn put(&mut self, p: Pos, block: Block) {
        let i = self.index(p);
        self.blocks[i] = block;
        let column = self.column(p.x, p.z);
        if block.kind() != BlockKind::Air {
            self.tops[column] = self.tops[column].max(p.y + 1);
        } else if self.tops[column] == p.y + 1 {
            self.tops[column] = self.top_from(p);
        }
    }

    fn column(&self, x: i32, z: i32) -> usize {
        (z * self.size.x + x) as usize
    }

    /// The level just above the highest block from `p` down, 0 with none.
    fn top_from(&self, p: Pos) -> i32 {
        (0..=p.y)
            .rev()
            .find(|&y| !self.is_air(Pos::new(p.x, y, p.z)))
            .map_or(0, |y| y + 1)
    }

    pub fn size(&self) -> Pos {
        self.size
    }

    /// The same world on `levels` more levels of rock.
    pub(crate) fn deepened(&self, levels: i32) -> Self {
        let size = self.size.offset(0, levels, 0);
        let under = grid_volume(Pos::new(size.x, levels, size.z));
        let mut blocks = vec![Block::cube(BlockKind::Rock); under];
        blocks.extend_from_slice(&self.blocks);
        let objects = (self.objects.iter())
            .map(|o| WorldObject {
                pos: o.pos.offset(0, levels, 0),
                ..*o
            })
            .collect();
        World::from(WorldData {
            size,
            blocks,
            objects,
        })
    }

    /// Checks the invariants serde cannot express (used on load): sizes agree, every ramp rests
    /// on a cube, every ladder on a cube or a ladder, each object stands alone on flat ground
    /// (`add_object`).
    pub fn is_consistent(&self) -> bool {
        let s = self.size;
        let mut cells = BTreeSet::new();
        is_volume(s, self.blocks.len())
            && self.ramps().all(|(p, _)| self.is_full(p.down()))
            && (0..self.blocks.len())
                .map(|i| grid_cell(s, i))
                .filter(|&p| self.is_ladder(p))
                .all(|p| self.holds_ladder(p.down()))
            && (self.objects.iter()).all(|o| self.is_floor(o.pos) && cells.insert(o.pos))
    }

    /// Every ramp and the direction it rises towards, in storage order.
    pub fn ramps(&self) -> impl Iterator<Item = (Pos, Dir)> + '_ {
        (self.blocks.iter().enumerate())
            .filter_map(|(i, b)| b.ramp_dir().map(|d| (grid_cell(self.size, i), d)))
    }

    pub fn in_bounds(&self, p: Pos) -> bool {
        p.is_within(self.size)
    }

    fn index(&self, p: Pos) -> usize {
        grid_index(self.size, p)
    }

    /// Block at `p`; outside the world is air.
    pub fn block(&self, p: Pos) -> Block {
        if self.in_bounds(p) {
            self.blocks[self.index(p)]
        } else {
            Block::AIR
        }
    }

    /// What the block at `p` is made of, whatever its shape; outside the world is air.
    pub fn get(&self, p: Pos) -> BlockKind {
        self.block(p).kind
    }

    pub fn is_air(&self, p: Pos) -> bool {
        self.get(p) == BlockKind::Air
    }

    /// A cube of something (not air, not a ramp).
    pub fn is_full(&self, p: Pos) -> bool {
        self.block(p).is_full()
    }

    /// Direction the ramp at `p` rises towards, if there is one.
    pub fn ramp(&self, p: Pos) -> Option<Dir> {
        self.block(p).ramp_dir()
    }

    /// A flight of stairs at `p` (`Shape::Step`).
    pub fn is_step(&self, p: Pos) -> bool {
        self.block(p).is_step()
    }

    /// The quarter of a spiral staircase at `p`, if there is one.
    pub fn wind(&self, p: Pos) -> Option<Wind> {
        self.block(p).winding()
    }

    /// A ladder block at `p`.
    pub fn is_ladder(&self, p: Pos) -> bool {
        self.block(p).is_ladder()
    }

    /// The wall the ladder block at `p` stands against (`Shape::Ladder`), `None` when `p` is no
    /// ladder block.
    pub fn ladder_wall(&self, p: Pos) -> Option<Dir> {
        self.block(p).ladder_wall()
    }

    /// What a ladder block rests on: a cube or another ladder.
    fn holds_ladder(&self, p: Pos) -> bool {
        self.is_full(p) || self.is_ladder(p)
    }

    /// Sets a cube of `kind` (or air). Panics outside the world, and when it would take the
    /// support from under a ramp or a ladder: callers remove those first.
    pub fn set(&mut self, p: Pos, kind: BlockKind) {
        assert!(self.in_bounds(p), "set out of bounds: {p:?}");
        assert!(
            kind.is_solid() || self.ramp(p.up()).is_none(),
            "removing {p:?} would leave the ramp above it unsupported"
        );
        assert!(
            kind.is_solid() || !self.is_ladder(p.up()),
            "removing {p:?} would leave the ladder above it unsupported"
        );
        self.put(p, Block::cube(kind));
    }

    /// Sets `p` to `block`: a cube (smooth or not), air, a ramp, a flight of stairs, a spiral's
    /// quarter or a ladder (by `set`, `set_ramp` or `set_ladder`, and their panics).
    pub fn set_block(&mut self, p: Pos, block: Block) {
        match block.shape() {
            Shape::Ramp(d) => self.set_ramp(p, block.kind(), d),
            Shape::Step(d) => {
                self.set_ramp(p, block.kind(), d);
                self.put(p, block);
            }
            Shape::Ladder(wall) => self.set_ladder(p, block.kind(), wall),
            Shape::Cube => self.set(p, block.kind()),
            Shape::Smooth(_) | Shape::Wind(_) => {
                self.set(p, block.kind());
                self.put(p, block);
            }
        }
    }

    /// Puts a ladder block of `kind` at `p`, its ladder against `wall`. Panics outside the world,
    /// for air, unless it rests on a cube or a ladder, and under a ramp.
    pub fn set_ladder(&mut self, p: Pos, kind: BlockKind, wall: Dir) {
        assert!(self.in_bounds(p), "set_ladder out of bounds: {p:?}");
        assert!(
            self.holds_ladder(p.down()),
            "a ladder rests on a cube or a ladder, nothing under {p:?}"
        );
        assert!(
            self.ramp(p.up()).is_none(),
            "the ramp above {p:?} would rest on a ladder"
        );
        self.put(p, Block::ladder(kind, wall));
    }

    /// Puts a ramp of `kind` rising towards `dir` at `p`. Panics outside the world, for air,
    /// and unless it rests on a cube.
    pub fn set_ramp(&mut self, p: Pos, kind: BlockKind, dir: Dir) {
        assert!(self.in_bounds(p), "set_ramp out of bounds: {p:?}");
        assert!(
            self.is_full(p.down()),
            "a ramp rests on a cube, nothing under {p:?}"
        );
        assert!(
            self.ramp(p.up()).is_none(),
            "the ramp above {p:?} would rest on a ramp"
        );
        self.put(p, Block::ramp(kind, dir));
    }

    /// A cube whose sides a dwarf worked smooth (`Shape::Smooth`).
    pub fn is_smooth(&self, p: Pos) -> bool {
        self.block(p).is_smooth()
    }

    /// A cube whose top a dwarf worked smooth: a floor.
    pub fn is_smooth_floor(&self, p: Pos) -> bool {
        self.block(p).is_smooth_floor()
    }

    /// Whether blocks lie somewhere over the cell `p`, a tree's crown not being any: no sky there.
    pub fn is_roofed(&self, p: Pos) -> bool {
        self.surface_level(p.x, p.z).is_some_and(|top| top > p.y)
    }

    /// Which corners of the cell `p` a rise of the meadow comes up to, at (x, z), (x + 1, z), (x + 1, z + 1) and (x, z + 1): those that
    /// touch a turf block of its own level with nothing over it. Told of a turf ramp up such a block (but one that goes on from a ramp under it), and of a turf cell in the
    /// angle between two of them, so slopes turn corners and join. `None` anywhere else: a step no ramp leads up stays a wall.
    pub fn bank(&self, p: Pos) -> Option<[bool; 4]> {
        let turf = |q: Pos| {
            self.in_bounds(q)
                && self.is_full(q)
                && self.get(q) == BlockKind::Grass
                && !self.is_smooth(q)
                && !self.is_full(q.up())
        };
        let ramp = self.ramp(p);
        match ramp {
            Some(d) => {
                if self.get(p) != BlockKind::Grass || self.is_step(p) || !turf(d.step(p, 0)) {
                    return None;
                }
                // The top of a way up from under the ground: its foot stays level with that, not rounded up over it.
                if self.ramp(d.opposite().step(p, -1)) == Some(d) {
                    return None;
                }
            }
            None => {
                let slope = |q: Pos| self.ramp(q).is_some() && self.get(q) == BlockKind::Grass;
                let open = self.in_bounds(p) && self.is_air(p) && turf(p.down());
                let walled = HORIZONTAL.iter().any(|&(x, z)| turf(p.offset(x, 0, z)));
                let between = [(-1, -1), (1, -1), (1, 1), (-1, 1)].iter().all(|&(x, z)| {
                    !turf(p.offset(x, 0, z)) || slope(p.offset(x, 0, 0)) && slope(p.offset(0, 0, z))
                });
                if !open || walled || !between {
                    return None;
                }
            }
        }
        let corners = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(cx, cz)| {
            [(cx - 1, cz - 1), (cx, cz - 1), (cx - 1, cz), (cx, cz)]
                .into_iter()
                .any(|(x, z)| (x, z) != (0, 0) && turf(p.offset(x, 0, z)))
        });
        let high = corners.iter().filter(|&&c| c).count();
        (high > 0 && (high < 4 || ramp.is_some())).then_some(corners)
    }

    /// Height of the walking surface at cell-local `(fx, fz)` of `cell` (each in [0, 1]): the
    /// slope on a ramp, the rounded foot of a rise (`bank`), else the cell's floor.
    pub fn feet_height(&self, cell: Pos, fx: f32, fz: f32) -> f32 {
        if let Some(wind) = self.wind(cell) {
            return cell.y as f32 + wind.rise(wind.turn(fx, fz));
        }
        if let Some(corners) = self.bank(cell) {
            return cell.y as f32 + bank_height(corners, fx, fz);
        }
        match self.ramp(cell) {
            Some(d) => cell.y as f32 + d.along(fx.clamp(0.0, 1.0), fz.clamp(0.0, 1.0)),
            None => cell.y as f32,
        }
    }

    pub fn objects(&self) -> &[WorldObject] {
        &self.objects
    }

    pub fn object_at(&self, p: Pos) -> Option<&WorldObject> {
        if !self.in_bounds(p) {
            return None;
        }
        let i = self.index(p);
        if self.object_cells[i / 64] & (1 << (i % 64)) == 0 {
            return None;
        }
        self.objects.iter().find(|o| o.pos == p)
    }

    /// The base of the tree whose trunk fills cell `p`: a tree standing in `p` or in one of the
    /// cells under it, tall enough to reach it (`tree_height`). Above its base a trunk cell is
    /// always open air over open air, never ground, so no dwarf stands or walks there (walls are
    /// never built: `is_standable` needs no check of its own); the map and the 3D view draw it.
    pub fn trunk_at(&self, p: Pos) -> Option<Pos> {
        let tallest = TREE_HEIGHTS.iter().max().copied().unwrap_or(1);
        (0..tallest).map(|k| p.offset(0, -k, 0)).find(|&b| {
            self.object_at(b)
                .is_some_and(|o| o.kind == ObjectKind::Tree && tree_height(b) > p.y - b.y)
        })
    }

    /// The crown of the tree standing at `base`: the 8 cells around its trunk on its top
    /// `CROWN_LEVELS` levels, inside the world, where the world is air and no trunk stands
    /// (terrain and other trunks win); none when no tree stands there (a felled one's goes with
    /// it). Display only: a crown blocks nothing.
    pub fn crown(&self, base: Pos) -> impl Iterator<Item = Pos> + '_ {
        let tree = (self.object_at(base)).is_some_and(|o| o.kind == ObjectKind::Tree);
        let top = base.y + tree_height(base) - 1;
        let levels = (top + 1 - CROWN_LEVELS..=top).filter(move |_| tree);
        levels
            .flat_map(move |y| {
                (-1..=1).flat_map(move |dz| {
                    (-1..=1).map(move |dx| Pos::new(base.x + dx, y, base.z + dz))
                })
            })
            .filter(move |&c| {
                (c.x, c.z) != (base.x, base.z)
                    && self.in_bounds(c)
                    && self.is_air(c)
                    && self.trunk_at(c).is_none()
            })
    }

    fn mark_object(&mut self, p: Pos) {
        let i = self.index(p);
        self.object_cells[i / 64] |= 1 << (i % 64);
    }

    /// Panics if the cell is not free floor: objects rest on cubes, not on ramps.
    pub fn add_object(&mut self, kind: ObjectKind, pos: Pos) {
        assert!(
            self.is_floor(pos) && self.object_at(pos).is_none(),
            "object {kind:?} placed on a cell that is not free floor {pos:?}"
        );
        self.objects.push(WorldObject { kind, pos });
        self.mark_object(pos);
    }

    /// Takes away the object at `pos` (a felled tree), keeping the others in their order. Panics
    /// when there is none.
    pub fn remove_object(&mut self, pos: Pos) {
        let at = (self.objects.iter().position(|o| o.pos == pos))
            .unwrap_or_else(|| panic!("no object to remove at {pos:?}"));
        self.objects.remove(at);
        let i = self.index(pos);
        self.object_cells[i / 64] &= !(1 << (i % 64));
    }

    /// The surface level of the column at `(x, z)`: the level just above its highest block (a
    /// dwarf on top of that column stands there), 0 for an empty column; `None` outside the world.
    pub fn surface_level(&self, x: i32, z: i32) -> Option<i32> {
        if !self.in_bounds(Pos::new(x, 0, z)) {
            return None;
        }
        Some(self.tops[self.column(x, z)])
    }

    /// Flat ground: inside, air, on a cube.
    pub fn is_floor(&self, p: Pos) -> bool {
        self.in_bounds(p) && self.is_air(p) && self.is_full(p.down())
    }

    /// A cell a dwarf can occupy: free floor, a ramp, a flight of stairs or a spiral's quarter with
    /// air above it (the dwarf stands on the slope or the treads, his head in the cell above), a
    /// ladder block (he stands in its shaft), or the air over a ladder (its top, where he steps
    /// off). No object.
    pub fn is_standable(&self, p: Pos) -> bool {
        if !self.in_bounds(p) {
            return false;
        }
        let here = self.block(p);
        let ground = match here.shape() {
            Shape::Cube | Shape::Smooth(_) => {
                here.kind() == BlockKind::Air && {
                    let under = self.block(p.down());
                    under.is_full() || under.is_ladder()
                }
            }
            Shape::Ramp(_) | Shape::Step(_) | Shape::Wind(_) => self.is_air(p.up()),
            Shape::Ladder(_) => true,
        };
        ground && self.object_at(p).is_none()
    }

    /// Number of chunks along each axis.
    fn chunk_counts(&self) -> ChunkPos {
        let n = |v: i32| (v + CHUNK_SIZE - 1) / CHUNK_SIZE;
        ChunkPos {
            x: n(self.size.x),
            y: n(self.size.y),
            z: n(self.size.z),
        }
    }

    pub fn chunk_of(p: Pos) -> ChunkPos {
        ChunkPos {
            x: p.x.div_euclid(CHUNK_SIZE),
            y: p.y.div_euclid(CHUNK_SIZE),
            z: p.z.div_euclid(CHUNK_SIZE),
        }
    }

    pub fn chunk_origin(c: ChunkPos) -> Pos {
        Pos::new(c.x * CHUNK_SIZE, c.y * CHUNK_SIZE, c.z * CHUNK_SIZE)
    }

    pub fn all_chunks(&self) -> Vec<ChunkPos> {
        let n = self.chunk_counts();
        let mut out = Vec::new();
        for y in 0..n.y {
            for z in 0..n.z {
                for x in 0..n.x {
                    out.push(ChunkPos { x, y, z });
                }
            }
        }
        out
    }

    /// First block along the ray (voxel traversal), within `max_dist` world units. A ramp is hit
    /// only where the ray meets its wedge (a hit on the slope reports the normal as up).
    pub fn raycast(&self, origin: [f32; 3], dir: [f32; 3], max_dist: f32) -> Option<RayHit> {
        self.raycast_below(origin, dir, max_dist, self.size.y as f32)
    }

    /// `raycast` as if everything above height `ceiling` were air (the 3D view's level cutaway):
    /// a ray coming down into the cut enters the blocks it cuts through their cut, reported as
    /// their top (normal up); a ramp cut low enough is still hit on its slope.
    pub fn raycast_below(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_dist: f32,
        ceiling: f32,
    ) -> Option<RayHit> {
        let ceiling = ceiling.min(self.size.y as f32);
        if ceiling <= 0.0 {
            return None;
        }
        // The traversal runs in the world box cut at `ceiling`, over the layers it reaches into.
        let layers = ceiling.ceil() as i32;
        let size = [self.size.x as f32, ceiling, self.size.z as f32];
        let cells = [self.size.x, layers, self.size.z];
        // Clip the ray to the world box so a far-away camera costs nothing.
        let (mut t_enter, mut t_exit) = (0.0f32, max_dist);
        let mut enter_axis = None;
        for a in 0..3 {
            if dir[a].abs() < 1e-9 {
                if origin[a] < 0.0 || origin[a] > size[a] {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / dir[a];
            let (mut ta, mut tb) = ((0.0 - origin[a]) * inv, (size[a] - origin[a]) * inv);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            if ta > t_enter {
                t_enter = ta;
                enter_axis = Some(a);
            }
            t_exit = t_exit.min(tb);
            if t_enter > t_exit {
                return None;
            }
        }

        let start: [f32; 3] = std::array::from_fn(|a| origin[a] + dir[a] * t_enter);
        let mut cell: [i32; 3] =
            std::array::from_fn(|a| (start[a].floor() as i32).clamp(0, cells[a] - 1));
        let step: [i32; 3] = std::array::from_fn(|a| if dir[a] >= 0.0 { 1 } else { -1 });
        let t_delta: [f32; 3] = std::array::from_fn(|a| {
            if dir[a].abs() < 1e-9 {
                f32::INFINITY
            } else {
                1.0 / dir[a].abs()
            }
        });
        let mut t_max: [f32; 3] = std::array::from_fn(|a| {
            if dir[a].abs() < 1e-9 {
                f32::INFINITY
            } else if dir[a] > 0.0 {
                (cell[a] as f32 + 1.0 - start[a]) / dir[a]
            } else {
                (start[a] - cell[a] as f32) / -dir[a]
            }
        });
        let axis_normal = |a: usize, s: i32| {
            let mut n = [0; 3];
            n[a] = -s;
            Pos::new(n[0], n[1], n[2])
        };
        let mut normal = enter_axis.map_or(Pos::new(0, 0, 0), |a| axis_normal(a, step[a]));
        // Ray parameter (from `start`) where it entered the current cell.
        let mut t_in = 0.0f32;

        loop {
            let p = Pos::new(cell[0], cell[1], cell[2]);
            if !self.in_bounds(p) || p.y >= layers {
                return None;
            }
            let a = (0..3)
                .min_by(|&i, &j| t_max[i].total_cmp(&t_max[j]))
                .expect("three axes");
            let block = self.block(p);
            if block.is_full() {
                return Some(RayHit { block: p, normal });
            }
            if let Some(d) = block.ramp_dir() {
                // Inside the wedge where the height over the cell floor is under the slope; that
                // difference is linear along the ray, so the ends of the segment decide.
                let under = |t: f32| {
                    let q: [f32; 3] =
                        std::array::from_fn(|i| start[i] + dir[i] * t - cell[i] as f32);
                    q[1] - d.along(q[0].clamp(0.0, 1.0), q[2].clamp(0.0, 1.0))
                };
                let t_out = t_max[a].min(t_exit - t_enter);
                if under(t_in) <= 1e-4 {
                    return Some(RayHit { block: p, normal });
                }
                if under(t_out) <= 1e-4 {
                    return Some(RayHit {
                        block: p,
                        normal: Pos::new(0, 1, 0),
                    });
                }
            }
            if let Some(wind) = block.winding() {
                // On a tread, or into the side of one: looked for step by step, they are thin and turn.
                const LOOKS: i32 = 12;
                let t_out = t_max[a].min(t_exit - t_enter);
                let on = (0..=LOOKS).any(|k| {
                    let t = t_in + (t_out - t_in) * k as f32 / LOOKS as f32;
                    let q: [f32; 3] =
                        std::array::from_fn(|i| start[i] + dir[i] * t - cell[i] as f32);
                    let top = wind.rise(wind.turn(q[0], q[2]));
                    (top - 0.3..=top + 0.02).contains(&q[1])
                });
                if on {
                    return Some(RayHit {
                        block: p,
                        normal: Pos::new(0, 1, 0),
                    });
                }
            }
            if t_enter + t_max[a] > t_exit {
                return None;
            }
            t_in = t_max[a];
            cell[a] += step[a];
            t_max[a] += t_delta[a];
            normal = axis_normal(a, step[a]);
        }
    }
}

/// How much of the round shape a bank has, the rest straight (`bank_height`).
const BANK_ROUND: f32 = 0.45;

/// How high over its floor the ground of a cell is at `(fx, fz)` (each in [0, 1]), its corners up or not (`World::bank`): level where it
/// meets the floor and the top of the rise, and the same on both sides of an edge two cells share. Between a straight slope across
/// the corners, which alone turns by sharp ridges, and a round one, which alone makes a scallop of each step.
pub fn bank_height(corners: [bool; 4], fx: f32, fz: f32) -> f32 {
    let (x, z) = (fx.clamp(0.0, 1.0), fz.clamp(0.0, 1.0));
    // How near each corner is, from 1 on it to 0 on the line between the two beside it.
    let near = [1.0 - x - z, x - z, x + z - 1.0, z - x];
    let nearest = |up: bool| {
        (0..4)
            .filter(|&i| corners[i] == up)
            .map(|i| near[i])
            .fold(0.0, f32::max)
    };
    let t = match corners.iter().filter(|&&up| up).count() {
        0 => 0.0,
        1 => nearest(true),
        2 if corners[0] == corners[2] => nearest(true),
        2 if corners[0] && corners[1] => 1.0 - z,
        2 if corners[1] && corners[2] => x,
        2 if corners[2] && corners[3] => z,
        2 => 1.0 - x,
        3 => 1.0 - nearest(false),
        _ => 1.0,
    };
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (ease(x), ease(z));
    let [a, b, c, d] = corners.map(|up| up as u8 as f32);
    let round = (a * (1.0 - u) + b * u) * (1.0 - v) + (d * (1.0 - u) + c * u) * v;
    ease(t) + (round - ease(t)) * BANK_ROUND
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::Rng;

    /// The surface kept for each column is the one its blocks give, through digging, laying and carving at random, and as
    /// a save is read.
    #[test]
    fn the_kept_surface_is_the_one_of_the_blocks() {
        let size = Pos::new(4, 9, 3);
        let mut world = World::new(size);
        let mut rng = Rng::new(3);
        let mut draw = |n: i32| (rng.next_u64() % n as u64) as i32;
        let agrees = |w: &World| {
            (0..size.z).all(|z| {
                (0..size.x).all(|x| {
                    let top = w.top_from(Pos::new(x, size.y - 1, z));
                    w.surface_level(x, z) == Some(top)
                })
            })
        };
        for step in 0..5000 {
            let p = Pos::new(draw(size.x), draw(size.y), draw(size.z));
            if world.ramp(p.up()).is_some() || world.is_ladder(p.up()) {
                world.set_block(p.up(), Block::AIR);
            }
            let block = match draw(6) {
                0 if world.is_full(p.down()) => Block::ramp(BlockKind::Rock, Dir::PlusX),
                1 if world.is_full(p.down()) => Block::ladder(BlockKind::Rock, Dir::PlusZ),
                0..=3 => Block::cube(BlockKind::Dirt),
                _ => Block::AIR,
            };
            world.set_block(p, block);
            assert!(agrees(&world), "step {step}, {p:?}");
        }
        let saved = serde_json::to_string(&world).unwrap();
        let loaded: World = serde_json::from_str(&saved).unwrap();
        assert!(loaded == world && agrees(&loaded));
    }
}
