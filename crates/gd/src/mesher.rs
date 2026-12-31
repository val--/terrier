//! Chunk mesh data from the block grid, engine-free: hidden faces culled, flat colours per
//! block kind, per-vertex ambient occlusion from the neighbouring blocks. Cubes have six square
//! faces; a ramp has a square bottom, a square high side, two right-triangle sides and its slope.
//! Also the caps of the 3D view's level cutaway (`build_caps`).

use terrier_sim::world::{HORIZONTAL, bank_height};
use terrier_sim::{
    Block, BlockKind, CHUNK_SIZE, ChunkPos, Dir, Pos, Shape, Torch, World, is_floor,
};

use crate::cut_style::{
    CAP_EARTH, CAP_TURF, CHIPS, RIM, TURF_ALPHA, TURF_EDGE, cap_color, raw_rim,
};
use crate::grass::share;
use crate::hills::Hills;
use crate::palette::{
    LADDER_RAIL_WOOD, RUNG_WOOD, TORCH_CLOTH, TORCH_EDGE, TORCH_FLAME, TORCH_IRON, TREE_BARK,
    block_color, is_grass, jitter, wall_color,
};
use crate::slice::ladder_level_sign;
use crate::tall::{self, Tall};
use crate::tiles::Area;

#[derive(Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// sRGB colours.
    pub colors: Vec<[f32; 4]>,
    /// The level (y) of the block each vertex belongs to: the level cutaway's shader drops the
    /// faces of blocks above the shown level without a rebuild.
    pub levels: Vec<f32>,
    /// 1 for the faces of a ramp, `FLIGHT` for a flight of stairs', `LADDER_WHOLE` for a ladder's, `SMOOTH` for a smooth wall's sides,
    /// `TORCH` and `FLAME` for what hangs on them, `rough_side` for a raw wall's, 0 for the rest: the level cutaway leaves
    /// both whole on the shown level (their low end on the level's floor, they lead up out of it), so
    /// the way up shows; a ladder's height is not drawn low with the level's either.
    pub ramps: Vec<f32>,
    /// Clockwise triangles (Godot's front-face winding).
    pub indices: Vec<i32>,
}

/// How far into the shown level the 3D cutaway cuts, in blocks: the blocks of that level are
/// walls cut this high, the floor a dwarf walks on below them. Full height, so a room's walls
/// stand as high as the 1 m dwarves; what they hide of the dwarves, the stones and the orders
/// shows through them (main.gd, `xray.gd`); the floor behind a wall stays hidden (the iso camera,
/// 35° down, does not see a one-wide tunnel's floor past the wall on its side). Just under 1: at
/// exactly 1 the caps would lie in the plane of the cut blocks' own tops and fight with them.
pub const CUT_HEIGHT: f32 = 0.999;

/// `MeshData::ramps` of a flight of stairs' faces: whole on the shown level, as a ramp's.
const FLIGHT: f32 = 0.75;
/// `MeshData::ramps` of a spiral staircase's: whole as a flight, and always seen from its own cell, whichever way they face.
const WIND: f32 = 0.6;
/// `MeshData::ramps` of a ladder's faces.
const LADDER_WHOLE: f32 = 2.0;
/// The alpha of the chunks' grass, by which the cut shader knows it (`cut_style::MEADOW`).
pub const GRASS_ALPHA: f32 = 0.5;
/// The alpha of a raw floor under a roof, by which the shaders grow no moss on it (`mountain`).
pub const SHELTERED_ALPHA: f32 = 0.9;

/// How the level cut draws a tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TreeClip {
    /// Not at all: it stands above the shown level.
    Hidden,
    /// Whole: its top cell is on the shown level or under it.
    Whole,
    /// Whole, greyed above this height (the level's cut; main.gd, tree.gdshader): it rises
    /// through the cut.
    GreyedAbove(f32),
}

/// The cut rule of a tree on `base` (its trunk's foot), `height` levels tall, at the shown level
/// `level` (`None`: the whole world shows): a tree standing on the shown level or under it shows
/// whole, what rises above the level's cut (`CUT_HEIGHT` into it) greyed, so trees keep their
/// shape outdoors; one standing above the level is hidden, as the terrain it stands on. Under the
/// surface, the trees above stand on terrain above the level: hidden too.
pub fn tree_clip(base: i32, height: i32, level: Option<i32>) -> TreeClip {
    match level {
        Some(level) if base > level => TreeClip::Hidden,
        Some(level) if base + height - 1 > level => {
            TreeClip::GreyedAbove(level as f32 + CUT_HEIGHT)
        }
        _ => TreeClip::Whole,
    }
}

/// (normal, u, v) with u x v = normal, so (o, o+u, o+u+v, o+v) is counter-clockwise from outside.
const FACES: [([i32; 3], [i32; 3], [i32; 3]); 6] = [
    ([1, 0, 0], [0, 1, 0], [0, 0, 1]),
    ([-1, 0, 0], [0, 0, 1], [0, 1, 0]),
    ([0, 1, 0], [0, 0, 1], [1, 0, 0]),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
    ([0, 0, 1], [1, 0, 0], [0, 1, 0]),
    ([0, 0, -1], [0, 1, 0], [1, 0, 0]),
];
const UP: usize = 2;

/// Ambient occlusion strength: how much darker than an open vertex one is when its three
/// neighbours (two sides and the diagonal) are all blocked, or both sides are; otherwise each
/// blocked neighbour takes a third of it. 0 turns AO off. It multiplies the side shade and the
/// ramp grade. 0.48 is the look the mesher has had so far (brightness 0.52, 0.68, 0.84, 1.0).
/// An f64, so a decimal strength gives the f32 nearest to each decimal level (in f32, 0.48 would
/// give 0.84000003 for 0.84).
const AO_STRENGTH: f64 = 0.48;

/// A ladder block's cell is an open shaft (no face of its own, no cap) with a wooden ladder up
/// it against its wall (the block's, `Shape::Ladder`, fixed when the ladder was ordered;
/// `add_ladder`): two rails (`palette::LADDER_RAIL_WOOD`) and `LADDER_RUNGS` paler rungs a level between
/// them (`palette::RUNG_WOOD`), both lighter than dirt and warmer than rock so they read on either
/// wall, so the ladder's blocks make one ladder from its foot to its top, whose rails go on
/// `LADDER_ABOVE` over the way out (its mouth reads from the surface). In blocks (1 m; the dwarf
/// is 0.86 m tall, his hips 0.26 m up and his knees 0.14 m in the model's rest pose): the rails'
/// middles `2 * LADDER_HALF_WIDTH` apart, wider than his shoulders so they show on both sides of a
/// climber seen from behind, `LADDER_RAIL` across and deep, `LADDER_GAP` off the wall; rungs every
/// 1/8 m, a step under his knee (closer would blur into stripes at the play zoom), `LADDER_RUNG`
/// thick. The dwarf's ladder clip (tools/blender/build_dwarf.py `LADDER`) is built on these.
const LADDER_HALF_WIDTH: f32 = 0.225;
const LADDER_RAIL: [f32; 2] = [0.06, 0.0525];
const LADDER_GAP: f32 = 0.03;
pub const LADDER_RUNGS: i32 = 8;
const LADDER_RUNG: f32 = 0.0375;
pub const LADDER_ABOVE: f32 = 0.45;
/// How far the ladder's front (its rails' and rungs' face) stands out from its wall, in blocks.
pub const LADDER_DEPTH: f32 = LADDER_GAP + LADDER_RAIL[1];
/// Sides are a little darker than tops so block edges read whatever the sun angle.
pub(crate) const SIDE_SHADE: f32 = 0.86;
/// A ramp's faces darken towards its low end and lighten towards its high end: baked into the
/// vertex colours, so "lighter is uphill" reads from every camera turn and under any sun,
/// like the 2D map's ramps. No extra material or draw call.
pub(crate) const RAMP_LOW: f32 = 0.74;
pub(crate) const RAMP_HIGH: f32 = 1.14;
/// The upright grass faces beside a slope (a grass ramp's sides, what shows of a grass block over
/// one) are the turf's colour this bright, all over and without ambient occlusion. Of a slope going
/// down away from the camera only its side shows, often in shade: graded as the slope and darkened
/// as a side, a row of them read as holes.
const FLANK: f32 = 1.05;

/// The turf on the sides of a grass block open to the sky above: a green edge this deep, in blocks,
/// along their top, the rest of them earth (`palette::wall_color`); the shader cuts it in blades (`view3d`'s
/// `bare`), told by `FRINGE` in `MeshData::ramps`. Not beside a ramp, where only a
/// corner of the side shows: brown there spotted every hill.
pub const TURF: f32 = 0.26;
pub const FRINGE: f32 = 0.45;

/// How much of one side of its cell a block fills.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cover {
    None,
    Full,
    /// A side of a ramp rising towards the direction: the right triangle under its slope.
    Triangle(Dir),
}

fn dir_of(n: [i32; 3]) -> Option<Dir> {
    Dir::ALL
        .into_iter()
        .find(|d| d.delta() == (n[0], n[2]) && n[1] == 0)
}

fn cover(block: Block, n: [i32; 3]) -> Cover {
    match block.shape() {
        _ if block.kind() == BlockKind::Air => Cover::None,
        Shape::Cube | Shape::Smooth(_) => Cover::Full,
        Shape::Ladder(_) | Shape::Wind(_) => Cover::None,
        // Its treads and sides are drawn by `add_steps`.
        Shape::Step(_) if n[1] == -1 => Cover::Full,
        Shape::Step(_) => Cover::None,
        Shape::Ramp(d) => match dir_of(n) {
            None if n[1] == -1 => Cover::Full,
            None => Cover::None,
            Some(side) if side == d => Cover::Full,
            Some(side) if side == d.opposite() => Cover::None,
            Some(_) => Cover::Triangle(d),
        },
    }
}

/// The side `mine` of a block, facing a neighbour whose facing side is `theirs`, cannot be seen.
fn hidden(theirs: Cover, mine: Cover) -> bool {
    match (theirs, mine) {
        (Cover::Full, _) => true,
        (Cover::Triangle(a), Cover::Triangle(b)) => a == b,
        _ => false,
    }
}

/// Whether the block in `cell` darkens a vertex at `corner` (a corner of that cell): cubes do;
/// a ramp only along its high side, where it is full height.
fn occludes(world: &World, cell: Pos, corner: [i32; 3]) -> bool {
    let block = world.block(cell);
    match block.shape() {
        _ if block.kind() == BlockKind::Air => false,
        Shape::Cube | Shape::Smooth(_) => true,
        Shape::Ladder(_) | Shape::Wind(_) => false,
        Shape::Ramp(d) | Shape::Step(d) => along(d, cell, corner) == 1,
    }
}

/// 0 or 1: where a cell corner lies along `d`, from the cell's side opposite to `d`.
fn along(d: Dir, cell: Pos, corner: [i32; 3]) -> i32 {
    match d {
        Dir::PlusX => corner[0] - cell.x,
        Dir::MinusX => cell.x + 1 - corner[0],
        Dir::PlusZ => corner[2] - cell.z,
        Dir::MinusZ => cell.z + 1 - corner[2],
    }
}

/// Free neighbours (0..=3) around the corner `(du, dv)` of a face whose front cell is `front`.
fn ao(
    world: &World,
    front: Pos,
    u: [i32; 3],
    v: [i32; 3],
    du: i32,
    dv: i32,
    corner: [i32; 3],
) -> usize {
    let su = if du == 1 { 1 } else { -1 };
    let sv = if dv == 1 { 1 } else { -1 };
    let at = |a: i32, b: i32| {
        front.offset(
            a * u[0] + b * v[0],
            a * u[1] + b * v[1],
            a * u[2] + b * v[2],
        )
    };
    let side1 = occludes(world, at(su, 0), corner);
    let side2 = occludes(world, at(0, sv), corner);
    let diagonal = occludes(world, at(su, sv), corner);
    if side1 && side2 {
        0
    } else {
        3 - side1 as usize - side2 as usize - diagonal as usize
    }
}

#[cfg(test)]
pub fn build_chunk(world: &World, chunk: ChunkPos) -> MeshData {
    build_chunk_over(world, chunk, &|_, _| false)
}

/// The mesh of `chunk`; `undug`: whether nobody dug the ground of the column (x, z) lower than it was.
pub fn build_chunk_over(
    world: &World,
    chunk: ChunkPos,
    undug: &dyn Fn(i32, i32) -> bool,
) -> MeshData {
    let mut mesh = MeshData::default();
    let origin = World::chunk_origin(chunk);
    for dy in 0..CHUNK_SIZE {
        for dz in 0..CHUNK_SIZE {
            for dx in 0..CHUNK_SIZE {
                let p = origin.offset(dx, dy, dz);
                let block = world.block(p);
                if block.kind() == BlockKind::Air {
                    add_bank(&mut mesh, world, p);
                    continue;
                }
                let banked = block.ramp_dir().is_some() && world.bank(p).is_some();
                for &(n, u, v) in &FACES {
                    let mine = cover(block, n);
                    let front = p.offset(n[0], n[1], n[2]);
                    // The world's own bottom is never seen; its sides are (diorama look), and the ceilings by a dwarf (dwarf_eye.gd).
                    if mine == Cover::None
                        || hidden(cover(world.block(front), n.map(|c| -c)), mine)
                        || (n[1] == -1 && p.y == 0)
                    {
                        continue;
                    }
                    // Its slope and its sides are its bank's.
                    if banked || (n[1] == 1 && world.bank(p.up()).is_some()) {
                        continue;
                    }
                    if is_rough_floor(world, p, n) {
                        add_rough_floor(&mut mesh, world, p, u, v);
                        continue;
                    }
                    if is_rough(world, p, n) {
                        add_rough(&mut mesh, world, p, n, u, v);
                        continue;
                    }
                    let first = mesh.ramps.len();
                    let bank = n[1] == 0 && is_bank(world, p, front, undug);
                    add_face(&mut mesh, world, p, block, (n, u, v), bank);
                    if (block.is_smooth() && n[1] == 0) || (block.is_smooth_floor() && n[1] == 1) {
                        mesh.ramps[first..].fill(SMOOTH);
                    }
                    if n[1] == 1 && is_bare_ground(world, p) {
                        add_overgrown_edges(&mut mesh, world, p);
                    }
                }
                if let Shape::Step(d) = block.shape() {
                    add_steps(&mut mesh, world, p, block.kind(), d);
                } else if banked {
                    add_bank(&mut mesh, world, p);
                } else if let Some(d) = block.ramp_dir() {
                    add_slope(&mut mesh, world, p, block.kind(), d);
                }
                if block.is_ladder() {
                    add_ladder(&mut mesh, world, p);
                }
                if let Some(wind) = block.winding() {
                    let goes_on = wind.next(p);
                    let last = world.wind(goes_on.0) != Some(goes_on.1);
                    let over = goes_on.0;
                    let landing = !world.is_full(over) && !world.is_full(over.down());
                    add_wind(&mut mesh, p, wind, last, landing);
                }
                if let Some(torch) = block.hung_torch() {
                    add_torch(&mut mesh, p, torch);
                }
            }
        }
    }
    mesh
}

/// A raw wall's side is cut in `ROUGH_CELLS` by `ROUGH_CELLS` facets, whose corners stand out of its plane
/// by up to `ROUGH_ROCK` or `ROUGH_EARTH` (blocks).
const ROUGH_CELLS: i32 = 3;
const ROUGH_ROCK: f32 = 0.24;
const ROUGH_EARTH: f32 = 0.18;

/// Whether the side of `p` towards `n` is a raw wall underground, drawn as it was hacked (`add_rough`):
/// nobody smoothed it, and before it is open air under a roof. Not behind a ladder, which stands closer to
/// its wall than the facets do.
fn is_rough(world: &World, p: Pos, n: [i32; 3]) -> bool {
    let front = p.offset(n[0], n[1], n[2]);
    n[1] == 0
        && world.is_full(p)
        && !world.is_smooth(p)
        && world.in_bounds(front)
        && (world.is_air(front) || world.wind(front).is_some())
        && (world.surface_level(front.x, front.z)).is_some_and(|top| top > front.y)
}

/// A share (0 to 1) drawn from a point of a wall: the same for the two blocks it is on the edge of.
fn rough_share(key: [i32; 4], salt: u32) -> f32 {
    let mut h = salt.wrapping_mul(0x9e37_79b1);
    for k in key {
        h = (h ^ k as u32).wrapping_mul(0x85eb_ca77);
        h ^= h >> 15;
    }
    h = h.wrapping_mul(0xc2b2_ae3d);
    ((h ^ (h >> 13)) & 0xffff) as f32 / 65535.0
}

/// How far a raw wall's side stands out of its plane at most, on rock or on earth.
fn rough_most(kind: BlockKind) -> f32 {
    match kind {
        BlockKind::Rock => ROUGH_ROCK,
        _ => ROUGH_EARTH,
    }
}

/// How far the raw side of `p` towards `n` stands out at the facets' corner `a` along it (`along`), `y` up.
fn rough_out(kind: BlockKind, p: Pos, n: [i32; 3], along: [i32; 3], a: i32, y: i32) -> f32 {
    let height = y as f32 / ROUGH_CELLS as f32;
    let share = rough_share(rough_key(p, n, along, a, y), 1);
    rough_most(kind) * (0.15 + 0.85 * share) * (1.0 - 0.45 * height)
}

fn rough_key(p: Pos, n: [i32; 3], along: [i32; 3], a: i32, y: i32) -> [i32; 4] {
    let plane: [i32; 3] = std::array::from_fn(|i| [p.x, p.y, p.z][i] + n[i].max(0));
    [
        n[0] + 2 * n[2],
        plane[0] * n[0].abs() + plane[2] * n[2].abs(),
        ROUGH_CELLS * (p.x * along[0] + p.z * along[2]) + a,
        ROUGH_CELLS * p.y + y,
    ]
}

/// How far the side of the cube `p` towards `n` stands out where a dwarf's back leans on it: at his shoulders, or
/// at his hips, which are `HIPS_OFF` farther from it.
pub fn stands_out(world: &World, p: Pos, n: [i32; 3]) -> f32 {
    const HIPS_OFF: f32 = 0.07;
    if !is_rough(world, p, n) {
        return 0.0;
    }
    let along = [n[2].abs(), 0, n[0].abs()];
    (1..ROUGH_CELLS)
        .flat_map(|a| [(a, 2, 0.0), (a, 1, HIPS_OFF)])
        .map(|(a, y, off)| rough_out(world.get(p), p, n, along, a, y) - off)
        .fold(0.0, f32::max)
}

/// `MeshData::ramps` of a raw wall's facets: which way the wall looks, read back by `view3d::SHARED`'s `side_of`. A facet
/// may look along its wall more than out of it, and was taken for another wall's: holes opened there.
pub fn rough_side(n: [i32; 3]) -> f32 {
    let way = match n {
        [1, _, _] => 1,
        [-1, _, _] => 2,
        [_, _, 1] => 3,
        _ => 4,
    };
    0.02 * way as f32
}

/// The corners of the facets of a raw wall or floor, row by row, each with its light: `point` tells where one is and how free it is.
fn rough_points(
    point: impl Fn(i32, i32) -> ([f32; 3], f32),
) -> [([f32; 3], f32); ((ROUGH_CELLS + 1) * (ROUGH_CELLS + 1)) as usize] {
    const SIDE: i32 = ROUGH_CELLS + 1;
    std::array::from_fn(|k| {
        let (at, free) = point(k as i32 % SIDE, k as i32 / SIDE);
        (at, ao_light(free, AO_STRENGTH))
    })
}

/// The side of `p` towards `n`, a raw wall (`is_rough`): facets, each its own shade, that stand out more
/// towards the foot. Its top stays in its plane, where the cut's caps end, and so do its ends where the
/// wall does not go on raw in the same plane, and its foot where no floor lies before it, on either side of an end.
fn add_rough(mesh: &mut MeshData, world: &World, p: Pos, n: [i32; 3], u: [i32; 3], v: [i32; 3]) {
    let front = p.offset(n[0], n[1], n[2]);
    let kind = world.get(p);
    let along = if u[1] == 0 { u } else { v };
    let goes_on = |way: i32| {
        let next = p.offset(way * along[0], 0, way * along[2]);
        is_rough(world, next, n)
            && (world.get(next) == BlockKind::Rock) == (kind == BlockKind::Rock)
    };
    let (before, after) = (goes_on(-1), goes_on(1));
    let floor = |way: i32| world.is_full(front.offset(way * along[0], -1, way * along[2]));
    let floors = [floor(-1), floor(0), floor(1)];
    let plane: [i32; 3] = std::array::from_fn(|i| [p.x, p.y, p.z][i] + n[i].max(0));
    let free: [f32; 4] = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(du, dv)| {
        let corner = std::array::from_fn(|i| plane[i] + du * u[i] + dv * v[i]);
        ao(world, front, u, v, du, dv, corner) as f32
    });
    const N: i32 = ROUGH_CELLS;
    let point = |i: i32, j: i32| -> ([f32; 3], f32) {
        let (a, y) = if u[1] == 0 { (i, j) } else { (j, i) };
        let key = rough_key(p, n, along, a, y);
        let end = a == 0 || a == N;
        let floor = floors[1] && (a > 0 || floors[0]) && (a < N || floors[2]);
        let held = y == N || (y == 0 && !floor) || (a == 0 && !before) || (a == N && !after);
        let out = match held {
            true => 0.0,
            false => rough_out(kind, p, n, along, a, y),
        };
        let nudge = |salt| 0.5 * (rough_share(key, salt) - 0.5) / N as f32;
        let slide = if end { 0.0 } else { nudge(2) };
        let lift = if y == 0 || y == N { 0.0 } else { nudge(3) };
        let (s, t) = (i as f32 / N as f32, j as f32 / N as f32);
        let at = std::array::from_fn(|k| {
            let base = plane[k] as f32 + s * u[k] as f32 + t * v[k] as f32;
            let up = if k == 1 { lift } else { 0.0 };
            base + out * n[k] as f32 + slide * along[k] as f32 + up
        });
        let low = free[0] + (free[1] - free[0]) * s;
        let high = free[3] + (free[2] - free[3]) * s;
        (at, low + (high - low) * t)
    };
    let points = rough_points(point);
    let color = wall_color(kind);
    let shade = jitter(p) * SIDE_SHADE;
    let first = mesh.ramps.len();
    for j in 0..N {
        for i in 0..N {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                .map(|(i, j)| points[(j * (N + 1) + i) as usize]);
            let key = [p.x * 4 + i, p.y * 4 + j, p.z, n[0] + 2 * n[2]];
            let halves = match rough_share(key, 4) < 0.5 {
                true => [[0, 1, 2], [0, 2, 3]],
                false => [[1, 2, 3], [1, 3, 0]],
            };
            for (half, three) in halves.into_iter().enumerate() {
                let at = three.map(|k| corners[k].0);
                let normal = facing(at, n);
                let own = 0.80 + 0.3 * rough_share(key, 5 + half as u32);
                let colors = three.map(|k| {
                    let light = shade * own * corners[k].1;
                    [color[0] * light, color[1] * light, color[2] * light, 1.0]
                });
                push_polygon(mesh, &at, normal, &colors, p.y);
            }
        }
    }
    mesh.ramps[first..].fill(rough_side(n));
}

/// A raw floor's facets sink under its plane by up to this (blocks): never over it, or they would hide the
/// marks, the shadows and the dwarves' feet drawn there.
const ROUGH_FLOOR: f32 = 0.085;

/// Whether the top of `p` (`n` up) is a raw floor underground, drawn uneven (`add_rough_floor`).
fn is_rough_floor(world: &World, p: Pos, n: [i32; 3]) -> bool {
    n[1] == 1 && is_floor(world, p) && !world.is_smooth_floor(p)
}

/// The top of `p`, a raw floor: facets as a raw wall's (`add_rough`), lower and nearer in shade, so that
/// what lies there still reads. Its edges stay in the plane where the floor does not go on raw.
fn add_rough_floor(mesh: &mut MeshData, world: &World, p: Pos, u: [i32; 3], v: [i32; 3]) {
    const N: i32 = ROUGH_CELLS;
    let up = [0, 1, 0];
    let kind = world.get(p);
    let front = p.up();
    let plane = [p.x, p.y + 1, p.z];
    let free: [f32; 4] = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(du, dv)| {
        let corner = std::array::from_fn(|i| plane[i] + du * u[i] + dv * v[i]);
        ao(world, front, u, v, du, dv, corner) as f32
    });
    let round: [[bool; 3]; 3] = std::array::from_fn(|z| {
        std::array::from_fn(|x| is_rough_floor(world, p.offset(x as i32 - 1, 0, z as i32 - 1), up))
    });
    let raw = |dx: i32, dz: i32| round[(dz + 1) as usize][(dx + 1) as usize];
    let point = |i: i32, j: i32| -> ([f32; 3], f32) {
        let (a, c) = (i * u[0] + j * v[0], i * u[2] + j * v[2]);
        let key = [N * p.x + a, p.y, N * p.z + c, 7];
        // The blocks round a point of an edge or a corner: it sinks when they are all raw floors.
        let way = |k: i32| match k {
            0 => -1,
            N => 1,
            _ => 0,
        };
        let (dx, dz) = (way(a), way(c));
        let sinks = raw(dx, 0) && raw(0, dz) && raw(dx, dz);
        let down = if sinks {
            ROUGH_FLOOR * rough_share(key, 1)
        } else {
            0.0
        };
        let nudge = |salt, k| match way(k) {
            0 => 0.5 * (rough_share(key, salt) - 0.5) / N as f32,
            _ => 0.0,
        };
        let at = [
            p.x as f32 + a as f32 / N as f32 + nudge(2, a),
            plane[1] as f32 - down,
            p.z as f32 + c as f32 / N as f32 + nudge(3, c),
        ];
        let (s, t) = (i as f32 / N as f32, j as f32 / N as f32);
        let low = free[0] + (free[1] - free[0]) * s;
        let high = free[3] + (free[2] - free[3]) * s;
        (at, low + (high - low) * t)
    };
    let points = rough_points(point);
    let color = block_color(kind, true);
    let shade = jitter(p);
    for j in 0..N {
        for i in 0..N {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                .map(|(i, j)| points[(j * (N + 1) + i) as usize]);
            let key = [p.x * 4 + i, p.y, p.z * 4 + j, 8];
            let halves = match rough_share(key, 4) < 0.5 {
                true => [[0, 1, 2], [0, 2, 3]],
                false => [[1, 2, 3], [1, 3, 0]],
            };
            for (half, three) in halves.into_iter().enumerate() {
                let at = three.map(|k| corners[k].0);
                let own = 0.93 + 0.12 * rough_share(key, 5 + half as u32);
                let colors = three.map(|k| {
                    let light = shade * own * corners[k].1;
                    [
                        color[0] * light,
                        color[1] * light,
                        color[2] * light,
                        SHELTERED_ALPHA,
                    ]
                });
                push_polygon(mesh, &at, facing(at, up), &colors, p.y);
            }
        }
    }
}

/// The turf beside bare ground grows over its edge: a border that comes in by `EDGE_TURF` (blocks, the
/// least and the most), in and out every `EDGE_WAVE` blades, with blades of uneven length, `EDGE_BLADES` a
/// block, that reach `EDGE_BLADE` more, over a thin shade on the ground, `EDGE_SHADE` wider. Dug earth lay in
/// the meadow as tiles cut with a ruler.
const EDGE_BLADES: i32 = 9;
const EDGE_WAVE: i32 = 3;
const EDGE_TURF: [f32; 2] = [0.02, 0.27];
const EDGE_BLADE: [f32; 2] = [0.0, 0.1];
const EDGE_SHADE: f32 = 0.03;
/// How bright the ground is in that shade, and how far from its end (blocks) a border thins out.
const EDGE_DARK: f32 = 0.72;
const EDGE_END: f32 = 0.35;
/// How high over the ground the border and its shade lie, and how far back over the turf the border starts:
/// the ground showed between them as a thread.
const EDGE_LIFT: [f32; 2] = [0.006, 0.003];
const EDGE_BACK: f32 = 0.02;
/// `MeshData::ramps` of the border: it is lit as the ground nobody dug, not as the hole it hangs over (`view3d`).
const OVERGROWN: f32 = 0.35;

/// Whether the top of `p` is ground with no turf under the open sky, as nobody smoothed it.
fn is_bare_ground(world: &World, p: Pos) -> bool {
    world.is_full(p)
        && matches!(world.get(p), BlockKind::Dirt | BlockKind::Rock)
        && !world.is_smooth_floor(p)
        && (!world.in_bounds(p.up()) || world.is_air(p.up()))
        && world
            .surface_level(p.x, p.z)
            .is_none_or(|top| top <= p.y + 1)
}

/// How bright the turf is that meets the top of `p` on its side towards `d`, at its height: a grass
/// block's top, the foot of a grass slope or its head; none if there is none.
fn turf_beside(world: &World, p: Pos, d: Dir) -> Option<f32> {
    let (dx, dz) = d.delta();
    let beside = p.offset(dx, 0, dz);
    if !world.in_bounds(beside) {
        return None;
    }
    let slope = |q: Pos, to: Dir| {
        world.in_bounds(q)
            && world.get(q) == BlockKind::Grass
            && world.block(q).ramp_dir() == Some(to)
    };
    if is_turf(world, beside) {
        Some(jitter(beside))
    } else if slope(beside.up(), d) {
        Some(jitter(beside.up()) * RAMP_LOW)
    } else if slope(beside, d.opposite()) {
        Some(jitter(beside) * RAMP_HIGH)
    } else {
        None
    }
}

/// The borders of turf over the edges of `p`, bare ground (`is_bare_ground`).
fn add_overgrown_edges(mesh: &mut MeshData, world: &World, p: Pos) {
    let (_, u, v) = FACES[UP];
    let plane = [p.x, p.y + 1, p.z];
    let free: [f32; 4] = [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(du, dv)| {
        let corner = std::array::from_fn(|i| plane[i] + du * u[i] + dv * v[i]);
        ao(world, p.up(), u, v, du, dv, corner) as f32
    });
    // The light on the ground at (x, z) of the block's top, each from 0 to 1.
    let light = |x: f32, z: f32| {
        let (s, t) = if u[0] == 1 { (x, z) } else { (z, x) };
        let low = free[0] + (free[1] - free[0]) * s;
        let high = free[3] + (free[2] - free[3]) * s;
        ao_light(low + (high - low) * t, AO_STRENGTH)
    };
    for (side, d) in Dir::ALL.into_iter().enumerate() {
        let Some(bright) = turf_beside(world, p, d) else {
            continue;
        };
        let (dx, dz) = d.delta();
        let (ax, az) = (dz.abs(), dx.abs()); // along the edge
        // Whether the border goes on past its two ends, or meets the turf of the next side there.
        let goes_on = [-1, 1].map(|way| {
            let next = p.offset(way * ax, 0, way * az);
            world.in_bounds(next)
                && (is_turf(world, next)
                    || is_bare_ground(world, next) && turf_beside(world, next, d).is_some())
        });
        let share = |i: i32, salt: u32| {
            let at = EDGE_BLADES * (p.x * ax + p.z * az) + i;
            let line = p.x * dx.abs() + p.z * dz.abs() + (dx + dz).max(0);
            rough_share([at, p.y, line, 11 + side as i32], salt)
        };
        let thins = |t: f32| {
            let end = |on: bool, far: f32| if on { 1.0 } else { (far / EDGE_END).min(1.0) };
            end(goes_on[0], t) * end(goes_on[1], 1.0 - t)
        };
        let between = |[lo, hi]: [f32; 2], share: f32| lo + (hi - lo) * share;
        // The point `t` along the edge, `reach` in from it: on the block's top, 0 to 1.
        let on_top = |t: f32, reach: f32| {
            let across = |way: i32| if way > 0 { 1.0 - reach } else { reach };
            if dx != 0 {
                [across(dx), t]
            } else {
                [t, across(dz)]
            }
        };
        let turf = block_color(BlockKind::Grass, true).map(|c| c * bright);
        let ground = block_color(world.get(p), true).map(|c| c * jitter(p) * EDGE_DARK);
        for (color, alpha, wider, lift, back, kind) in [
            (ground, 1.0, EDGE_SHADE, EDGE_LIFT[1], 0.0, 0.0),
            (turf, GRASS_ALPHA, 0.0, EDGE_LIFT[0], -EDGE_BACK, OVERGROWN),
        ] {
            for i in 0..EDGE_BLADES {
                let along = |i: f32| i / EDGE_BLADES as f32;
                let root = |i: i32| {
                    let t = along(i as f32);
                    let (node, past) = (i / EDGE_WAVE, i % EDGE_WAVE);
                    let ease = past as f32 / EDGE_WAVE as f32;
                    let at = |node: i32| share(node * EDGE_WAVE, 1);
                    let wave = at(node) + (at(node + 1) - at(node)) * ease;
                    (t, (between(EDGE_TURF, wave) + wider) * thins(t))
                };
                let (from, to) = (root(i), root(i + 1));
                let t = along(i as f32 + 0.25 + 0.5 * share(i, 2));
                let tip =
                    from.1.max(to.1) + (between(EDGE_BLADE, share(i, 3)) + 0.3 * wider) * thins(t);
                let points = [(from.0, back), (to.0, back), to, (t, tip), from]
                    .map(|(t, reach)| on_top(t, reach));
                let at =
                    points.map(|[x, z]| [p.x as f32 + x, plane[1] as f32 + lift, p.z as f32 + z]);
                let colors = points.map(|[x, z]| {
                    let light = light(x, z);
                    [color[0] * light, color[1] * light, color[2] * light, alpha]
                });
                let first = mesh.ramps.len();
                push_polygon(mesh, &at, [0.0, 1.0, 0.0], &colors, p.y);
                mesh.ramps[first..].fill(kind);
            }
        }
    }
}

/// The normal of a triangle, on the side `n` is.
fn facing(at: [[f32; 3]; 3], n: [i32; 3]) -> [f32; 3] {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (e, f) = (sub(at[1], at[0]), sub(at[2], at[0]));
    let out = cross(e, f);
    let size = out.iter().map(|c| c * c).sum::<f32>().sqrt();
    let way: f32 = (0..3).map(|i| out[i] * n[i] as f32).sum();
    out.map(|c| c * way.signum() / size)
}

/// `MeshData::ramps` of a smooth wall's sides and a smooth floor's top: the shader dresses them (`view3d::SHARED`'s `dressed`).
pub const SMOOTH: f32 = 0.25;
/// `MeshData::ramps` of a torch, drawn as high as its wall is, and of its flame, which shines.
pub const TORCH: f32 = 2.2;
pub const FLAME: f32 = 2.4;
/// The middle of a torch's flame: how far out of the wall and how high over the floor, in blocks.
pub const FLAME_AT: [f32; 2] = [0.21, 0.76];

/// A ring of a torch's part: how far out of the wall its middle is, how high over the floor, its half
/// width along the wall and its half depth out of it, and its colour.
type Ring = ([f32; 4], [f32; 3]);

/// The torch on the `side` of the smooth wall `p` (`Shape::Smooth`): an iron plate, pointed at both ends,
/// with two rivets; an arm and a ring that hold a slanted handle, bound in iron; its head wrapped in
/// cloth, in a basket of iron prongs; and, when it burns, its flame, a tall tongue and two small ones.
fn add_torch(mesh: &mut MeshData, p: Pos, torch: Torch) {
    let (dx, dz) = torch.side.delta();
    let (dx, dz) = (dx as f32, dz as f32);
    let (cx, cz) = (p.x as f32 + 0.5 + dx * 0.5, p.z as f32 + 0.5 + dz * 0.5);
    // Flat facets from ring to ring, each of `sides` corners, `along` the wall from the torch's middle,
    // each ring `twist` of a side further round than the one under it; closed on top.
    let mut part = |rings: &[Ring], sides: usize, along: f32, twist: f32, kind: f32| {
        let first = mesh.ramps.len();
        let corners = |k: usize| -> Vec<[f32; 3]> {
            let [out, y, w, d] = rings[k].0;
            (0..sides)
                .map(|s| {
                    // Four sides: a box, square to the wall.
                    let turn = (s as f32 + 0.5 + twist * k as f32) / sides as f32;
                    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                    let round = if sides == 4 {
                        std::f32::consts::SQRT_2
                    } else {
                        1.0
                    };
                    let (a, b) = (along + cos * w * round, out + sin * d * round);
                    [cx + dx * b - dz * a, p.y as f32 + y, cz + dz * b + dx * a]
                })
                .collect()
        };
        for k in 1..rings.len() {
            let (low, high) = (corners(k - 1), corners(k));
            let (c0, c1) = (rings[k - 1].1, rings[k].1);
            let middle: [f32; 3] =
                std::array::from_fn(|c| low.iter().map(|v| v[c]).sum::<f32>() / sides as f32);
            for s in 0..sides {
                let t = (s + 1) % sides;
                let (e1, e2) = (
                    std::array::from_fn(|c| high[t][c] - low[s][c]),
                    std::array::from_fn(|c| high[s][c] - low[t][c]),
                );
                let edge = |c: usize| (low[s][c] + low[t][c]) / 2.0 - middle[c];
                let mut normal = unit(cross(e1, e2));
                // A ring closed to a point under it has no width: its normal is told by the one over it.
                let way = if edge(0).abs() + edge(2).abs() > 1e-4 {
                    normal[0] * edge(0) + normal[2] * edge(2)
                } else {
                    -normal[1]
                };
                if way < 0.0 {
                    normal = normal.map(|v| -v);
                }
                let shade = match kind == FLAME {
                    true => [1.0, 0.93][s % 2],
                    false => 0.8 + 0.2 * normal[1] + 0.12 * (normal[0] * dx + normal[2] * dz),
                };
                let color = |c: [f32; 3]| [c[0] * shade, c[1] * shade, c[2] * shade, 1.0];
                push_polygon(
                    mesh,
                    &[low[s], low[t], high[t], high[s]],
                    normal,
                    &[color(c0), color(c0), color(c1), color(c1)],
                    p.y,
                );
            }
        }
        let ([_, _, w, _], [r, g, b]) = rings[rings.len() - 1];
        if w > 0.0 {
            let top = corners(rings.len() - 1);
            push_polygon(
                mesh,
                &top,
                [0.0, 1.0, 0.0],
                &vec![[r, g, b, 1.0]; sides],
                p.y,
            );
        }
        mesh.ramps[first..].fill(kind);
    };
    let (iron, edge, wood, cloth) = (TORCH_IRON, TORCH_EDGE, TREE_BARK, TORCH_CLOTH);
    // The plate, its rivets, the arm.
    part(
        &[
            ([0.015, 0.33, 0.0, 0.012], iron),
            ([0.015, 0.38, 0.055, 0.014], iron),
            ([0.015, 0.60, 0.055, 0.014], edge),
            ([0.015, 0.65, 0.0, 0.012], edge),
        ],
        4,
        0.0,
        0.0,
        TORCH,
    );
    for y in [0.40, 0.56] {
        part(
            &[
                ([0.035, y, 0.014, 0.01], edge),
                ([0.035, y + 0.025, 0.012, 0.008], edge),
            ],
            4,
            0.0,
            0.0,
            TORCH,
        );
    }
    part(
        &[
            ([0.08, 0.455, 0.018, 0.075], iron),
            ([0.09, 0.495, 0.018, 0.075], edge),
        ],
        4,
        0.0,
        0.0,
        TORCH,
    );
    // The handle, from its pommel up, and the ring that holds it.
    let light = LADDER_RAIL_WOOD;
    part(
        &[
            ([0.105, 0.25, 0.0, 0.0], iron),
            ([0.11, 0.275, 0.034, 0.034], iron),
            ([0.115, 0.305, 0.026, 0.026], edge),
            ([0.12, 0.31, 0.024, 0.024], wood),
            ([0.175, 0.56, 0.036, 0.036], light),
        ],
        6,
        0.0,
        0.0,
        TORCH,
    );
    part(
        &[
            ([0.153, 0.45, 0.048, 0.048], iron),
            ([0.162, 0.50, 0.05, 0.05], edge),
        ],
        6,
        0.0,
        0.0,
        TORCH,
    );
    // The head: cloth, a hoop round it, and the prongs of the basket, on the four sides.
    part(
        &[
            ([0.172, 0.55, 0.042, 0.042], cloth),
            ([0.185, 0.60, 0.064, 0.064], cloth),
            ([0.20, 0.67, 0.058, 0.058], cloth.map(|v| v * 0.45)),
        ],
        6,
        0.0,
        0.0,
        TORCH,
    );
    part(
        &[
            ([0.183, 0.595, 0.074, 0.074], iron),
            ([0.189, 0.625, 0.077, 0.077], edge),
        ],
        6,
        0.0,
        0.0,
        TORCH,
    );
    for (a, out) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        let prong =
            |y: f32, far: f32, half: f32| [0.186 + (y - 0.61) * 0.3 + out * far, y, half, half];
        part(
            &[
                (prong(0.60, 0.074, 0.012), iron),
                (prong(0.665, 0.092, 0.011), iron),
                (prong(0.72, 0.078, 0.0), edge),
            ],
            4,
            a * 0.08,
            0.0,
            TORCH,
        );
    }
    if !torch.lit {
        return;
    }
    // The flame.
    let [foot, middle, tip] = TORCH_FLAME;
    let b = FLAME_AT[0];
    part(
        &[
            ([b, 0.645, 0.045, 0.045], foot),
            ([b, 0.705, 0.075, 0.075], foot),
            ([b, 0.78, 0.062, 0.062], middle),
            ([b, 0.86, 0.032, 0.032], tip),
            ([b, 0.96, 0.0, 0.0], tip),
        ],
        6,
        0.0,
        0.35,
        FLAME,
    );
    for (along, out, high) in [(-0.05, 0.025, 0.85), (0.052, -0.015, 0.815)] {
        part(
            &[
                ([b + out, 0.66, 0.02, 0.02], foot),
                ([b + out, 0.73, 0.036, 0.036], middle),
                ([b + out, high, 0.0, 0.0], tip),
            ],
            5,
            along,
            0.3,
            FLAME,
        );
    }
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|c| {
        let (u, v) = ((c + 1) % 3, (c + 2) % 3);
        a[u] * b[v] - a[v] * b[u]
    })
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let long = v.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-9);
    v.map(|c| c / long)
}

/// The levels of the ladder the block `p` is part of, its blocks one over the other from `low` to
/// `high`; `None` when `p` is no ladder block.
pub fn ladder_span(world: &World, p: Pos) -> Option<(i32, i32)> {
    if !world.is_ladder(p) {
        return None;
    }
    let at = |y: i32| world.is_ladder(Pos::new(p.x, y, p.z));
    let (mut low, mut high) = (p.y, p.y);
    while at(low - 1) {
        low -= 1;
    }
    while at(high + 1) {
        high += 1;
    }
    Some((low, high))
}

/// Which part of a ladder block's ladder `add_ladder_part` adds.
#[derive(Clone, Copy, PartialEq)]
enum LadderPart {
    /// Its level: two rails from its floor to its top and the rungs between them.
    Level,
    /// Over the top block of a ladder, on the way out: the rails' ends, `LADDER_ABOVE` high.
    OverTop,
}

/// The ladder in the ladder block `p` (see `LADDER_RUNGS`): its level against its wall, and over
/// its top block the rails' ends, on the level above (the way out).
fn add_ladder(mesh: &mut MeshData, world: &World, p: Pos) {
    let Some(wall) = world.ladder_wall(p) else {
        return;
    };
    add_ladder_part(mesh, p, wall, LadderPart::Level, p.y);
    if !world.is_ladder(p.up()) {
        add_ladder_part(mesh, p, wall, LadderPart::OverTop, p.y + 1);
    }
}

/// `part` of the ladder of block `p` against `wall`, its faces tagged with `level` (the level cut
/// drops them above it, `MeshData::levels`). Only the faces the camera can see: a rail's back too
/// (seen from behind when the ladder stands over the cut, `build_ladder_exits`), no bottom, a
/// rung's ends in the rails.
fn add_ladder_part(mesh: &mut MeshData, p: Pos, wall: Dir, part: LadderPart, level: i32) {
    let (dx, dz) = wall.delta();
    let (dx, dz) = (dx as f32, dz as f32);
    // `a` across the ladder from its middle, `b` out from the wall, `y` up.
    let (cx, cz) = (p.x as f32 + 0.5 + dx * 0.5, p.z as f32 + 0.5 + dz * 0.5);
    let at = |a: f32, b: f32, y: f32| [cx - dx * b - dz * a, y, cz - dz * b + dx * a];
    let out = [-dx, 0.0, -dz];
    let across = [-dz, 0.0, dx];
    let shade = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k, 1.0];
    let first = mesh.ramps.len();
    let mut bar = |[a0, a1]: [f32; 2], [b0, b1]: [f32; 2], [y0, y1]: [f32; 2], c, rail, top| {
        let side = shade(c, SIDE_SHADE);
        let face = |b: f32| [at(a0, b, y0), at(a1, b, y0), at(a1, b, y1), at(a0, b, y1)];
        push_polygon(mesh, &face(b1), out, &[side; 4], level);
        if rail {
            push_polygon(mesh, &face(b0), out.map(|v| -v), &[side; 4], level);
            for (a, n) in [(a0, across.map(|v| -v)), (a1, across)] {
                let face = [at(a, b0, y0), at(a, b1, y0), at(a, b1, y1), at(a, b0, y1)];
                push_polygon(mesh, &face, n, &[side; 4], level);
            }
        }
        if top {
            let face = [
                at(a0, b0, y1),
                at(a1, b0, y1),
                at(a1, b1, y1),
                at(a0, b1, y1),
            ];
            push_polygon(mesh, &face, [0.0, 1.0, 0.0], &[shade(c, 1.0); 4], level);
        }
    };
    let y = p.y as f32;
    let rail_b = [LADDER_GAP, LADDER_DEPTH];
    let rung_b = [
        LADDER_GAP + (LADDER_RAIL[1] - LADDER_RUNG) / 2.0,
        LADDER_GAP + (LADDER_RAIL[1] + LADDER_RUNG) / 2.0,
    ];
    let rails = match part {
        LadderPart::Level => [y, y + 1.0],
        LadderPart::OverTop => [y + 1.0, y + 1.0 + LADDER_ABOVE],
    };
    for s in [-1.0, 1.0] {
        let a = [
            s * LADDER_HALF_WIDTH - LADDER_RAIL[0] / 2.0,
            s * LADDER_HALF_WIDTH + LADDER_RAIL[0] / 2.0,
        ];
        bar(
            a,
            rail_b,
            rails,
            LADDER_RAIL_WOOD,
            true,
            part == LadderPart::OverTop,
        );
    }
    if part == LadderPart::Level {
        let inner = LADDER_HALF_WIDTH - LADDER_RAIL[0] / 2.0;
        for k in 0..LADDER_RUNGS {
            let mid = y + (k as f32 + 0.5) / LADDER_RUNGS as f32;
            let ys = [mid - LADDER_RUNG / 2.0, mid + LADDER_RUNG / 2.0];
            bar([-inner, inner], rung_b, ys, RUNG_WOOD, false, true);
        }
    }
    mesh.ramps[first..].fill(LADDER_WHOLE);
}

/// The ladder a ladder order carves in block `p` against `wall`, its level only (rails and rungs),
/// as the chunk mesh will show it once dug: the 3D view's ghost of the order
/// (`TerrierView::ladder_ghost`).
pub fn ladder_level(p: Pos, wall: Dir) -> MeshData {
    let mut mesh = MeshData::default();
    add_ladder_part(&mut mesh, p, wall, LadderPart::Level, p.y);
    mesh
}

/// What the level cutaway at `level` shows of its ladders, drawn with the caps: each ladder going
/// up out of the level stands whole over the cut, as the level's own ramps do (`build_caps`), so
/// a dwarf climbing out, drawn whole until his feet pass the cut, is seen on it: the ladder block
/// over a ladder block of the level, its level (rails and rungs), or over the ladder's top, the
/// rails' ends (`LadderPart::OverTop`). And the mouth of a ladder whose top is one level down (its
/// way out, an open cell of the level) gets the contour (`cut_style::RIM`, alpha 0, just over the
/// floor) on the floor cells beside it, as a shaft has on the caps round it on the levels below.
/// Over the columns of `area`.
pub fn build_ladder_exits(world: &World, level: i32, area: Area) -> MeshData {
    let mut mesh = MeshData::default();
    for (x, z) in area.columns() {
        let p = Pos::new(x, level, z);
        if let Some(wall) = world.ladder_wall(p) {
            match world.ladder_wall(p.up()) {
                Some(up) => add_ladder_part(&mut mesh, p.up(), up, LadderPart::Level, level),
                None => add_ladder_part(&mut mesh, p, wall, LadderPart::OverTop, level),
            }
        } else if world.is_ladder(p.down()) && !world.get(p).is_solid() {
            let w = RIM.width;
            let color = [RIM.color[0], RIM.color[1], RIM.color[2], 0.0];
            let y = level as f32 + RIM_LIFT;
            let (x0, z0, x1, z1) = (x as f32, z as f32, x as f32 + 1.0, z as f32 + 1.0);
            for d in Dir::ALL {
                let (dx, dz) = d.delta();
                let n = p.offset(dx, 0, dz);
                if world.get(n).is_solid() || !world.is_full(n.down()) {
                    continue; // a wall there has its cap's contour; a drop, no floor to draw on
                }
                let (lo, hi) = match d {
                    Dir::PlusX => ([x1, z0 - w], [x1 + w, z1 + w]),
                    Dir::MinusX => ([x0 - w, z0 - w], [x0, z1 + w]),
                    Dir::PlusZ => ([x0 - w, z1], [x1 + w, z1 + w]),
                    Dir::MinusZ => ([x0 - w, z0 - w], [x1 + w, z0]),
                };
                push_flat(&mut mesh, lo, hi, y, color, level);
            }
        }
    }
    mesh
}

/// One side of block `p` (a square, or for a ramp's side the triangle under its slope); `bank`: `is_bank`.
fn add_face(
    mesh: &mut MeshData,
    world: &World,
    p: Pos,
    block: Block,
    (n, u, v): ([i32; 3], [i32; 3], [i32; 3]),
    bank: bool,
) {
    let plane: [i32; 3] = std::array::from_fn(|i| {
        [p.x, p.y, p.z][i] + n[i].max(0) // the face lies on the block's positive side for +normals
    });
    let front = p.offset(n[0], n[1], n[2]);
    let mut corners = [[0; 3]; 4];
    let mut aos = [0; 4];
    for (k, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
        corners[k] = std::array::from_fn(|i| plane[i] + du * u[i] + dv * v[i]);
        aos[k] = ao(world, front, u, v, du, dv, corners[k]);
    }
    // A ramp's side: drop the top corner on its low side.
    let drop = match cover(block, n) {
        Cover::Triangle(d) => corners
            .iter()
            .position(|c| c[1] == p.y + 1 && along(d, p, *c) == 0),
        _ => None,
    };
    let top = n[1] == 1;
    let shade = jitter(p) * if top { 1.0 } else { SIDE_SHADE };
    let normal = n.map(|c| c as f32);
    let light = match cover(block, n) {
        Cover::Triangle(d) => corners.map(|c| shade * ramp_grade(along(d, p, c))),
        _ => [shade; 4],
    };
    let ramp = block.ramp_dir().is_some();
    let at = corners.map(|c| c.map(|v| v as f32));
    let free = aos.map(|k| k as f32);
    // Beside a ramp (its own sides, or what shows of a cube's over one) it is a hill's slope: grass.
    let slope = ramp || world.block(front).ramp_dir().is_some() || bank;
    if n[1] == 0 && (bank || slope && block.kind() == BlockKind::Grass) {
        let (light, color) = ([jitter(p) * FLANK; 4], block_color(BlockKind::Grass, true));
        push(mesh, at, [3.0; 4], normal, color, light, drop, (p.y, ramp));
        return;
    }
    let mut add = |corners, free, color| {
        push(mesh, corners, free, normal, color, light, drop, (p.y, ramp));
    };
    if n[1] != 0 || slope {
        // Under a block of grass, a ceiling is earth.
        let under = n[1] == -1;
        let color = if under {
            wall_color(block.kind())
        } else {
            block_color(block.kind(), top)
        };
        add(at, free, color);
        return;
    }
    let turf =
        block.kind() == BlockKind::Grass && cover(world.block(p.up()), [0, -1, 0]) != Cover::Full;
    if !turf {
        add(at, free, wall_color(block.kind()));
        return;
    }
    // The side in two, cut `TURF` under its top: the corners of the part from `lo` to `hi` (shares
    // of the block's height), with the occlusion of the whole side there.
    let part = |lo: f32, hi: f32| {
        let mut part = (at, free);
        for k in 0..4 {
            let share = if corners[k][1] == p.y { lo } else { hi };
            part.0[k][1] = p.y as f32 + share;
            // The side's other corner on the same edge, up or down.
            let other = (0..4)
                .find(|&j| {
                    j != k && corners[j][0] == corners[k][0] && corners[j][2] == corners[k][2]
                })
                .expect("a side's corners go by two");
            let (low, high) = if corners[k][1] == p.y {
                (k, other)
            } else {
                (other, k)
            };
            part.1[k] = free[low] + (free[high] - free[low]) * share;
        }
        part
    };
    let (earth, green) = (part(0.0, 1.0 - TURF), part(1.0 - TURF, 1.0));
    add(earth.0, earth.1, wall_color(block.kind()));
    add(green.0, green.1, block_color(block.kind(), false));
    let from = mesh.ramps.len() - 4;
    mesh.ramps[from..].fill(FRINGE);
}

/// Whether the side of the turf block `p` towards the cell `front` is a step of the country itself, over
/// grass, or over rock in a column nobody dug: green all over, as the slopes beside it. Of bare earth, the
/// corner between two slopes read as a hole, and the mountain was spotted with brown. What is dug shows earth,
/// so a pit's sides stay brown; the world's edge too. Where a step is two blocks high, the earth under its
/// turf is green as well, if nobody dug on either side. Only under the open sky: a room dug under a hill leaves
/// its column as high as it was, and its walls of earth were green. Never a wall someone smoothed.
fn is_bank(world: &World, p: Pos, front: Pos, undug: &dyn Fn(i32, i32) -> bool) -> bool {
    let covered = || (front.y + 1..world.size().y).any(|y| world.is_full(Pos { y, ..front }));
    if !world.in_bounds(front)
        || !world.is_air(front)
        || world.block(p).is_smooth()
        || !matches!(world.get(p), BlockKind::Grass | BlockKind::Dirt)
        || covered()
    {
        return false;
    }
    let natural = undug(front.x, front.z);
    match world.get(p) {
        BlockKind::Grass if is_turf(world, p) => natural || is_turf(world, front.down()),
        _ => natural && undug(p.x, p.z),
    }
}

/// How many steps a flight of stairs has on its level.
pub const STEPS: i32 = 4;
/// The worn edge of a step, paler: how deep, how much brighter.
const NOSING: (f32, f32) = (0.055, 1.55);

/// The most rock a room leaves under a flight of its stairs, in levels (`terrier_sim::ROOM_HEIGHTS`).
const UNDER_STAIRS: i32 = terrier_sim::ROOM_HEIGHTS.1 - 2;

/// The highest level the cut at `level` draws, its rooms showing up to `rooms` levels from it, 1 without a tall one:
/// `CUT_SHADER` drops what is over both `level` and `tallest - 1`, and `tallest` is `level + rooms`.
pub fn highest_drawn(level: i32, rooms: i32) -> i32 {
    level + rooms - 1
}

/// Whether nothing of `chunk`'s mesh, nor of what grows there, is drawn when `highest` is the highest level drawn:
/// its lowest faces are those `add_steps` puts under a flight, `UNDER_STAIRS` levels under the chunk.
pub fn is_over_cut(chunk: ChunkPos, highest: i32) -> bool {
    World::chunk_origin(chunk).y - UNDER_STAIRS > highest
}

/// The flight of stairs at `p` rising towards `d`: `STEPS` treads and their risers, the walking slope through the middle
/// of each, so the floor after the last one is a step up too; its sides and its back down to its own floor.
fn add_steps(mesh: &mut MeshData, world: &World, p: Pos, kind: BlockKind, d: Dir) {
    let first = mesh.ramps.len();
    let base = block_color(kind, false);
    let shade = |k: f32| {
        let l = jitter(p) * k;
        [base[0] * l, base[1] * l, base[2] * l, 1.0]
    };
    let y = p.y as f32;
    let at = |a: f32, b: f32, h: f32| ramp_point(p, d, a, b, y + h);
    let (dx, dz) = d.delta();
    let across = [-dz as f32, 0.0, dx as f32];
    let back = [-dx as f32, 0.0, -dz as f32];
    let n = STEPS as f32;
    let [red, green, blue] = cap_of(world, p.down());
    let cut = [red, green, blue, 1.0];
    for i in 0..STEPS {
        let (a0, a1) = (i as f32 / n, (i + 1) as f32 / n);
        let top = (i as f32 + 0.5) / n;
        let under = (top - 1.0 / n).max(0.0);
        let flat = |a: f32, b: f32| {
            [
                at(a, 0.0, top),
                at(b, 0.0, top),
                at(b, 1.0, top),
                at(a, 1.0, top),
            ]
        };
        let edge = a0 + NOSING.0;
        let up = [0.0, 1.0, 0.0];
        push_polygon(mesh, &flat(a0, edge), up, &[shade(NOSING.1); 4], p.y);
        // Darker into the corner under the next one.
        let (light, dark) = (shade(1.12), shade(0.8));
        push_polygon(mesh, &flat(edge, a1), up, &[light, dark, dark, light], p.y);
        let riser = [
            at(a0, 0.0, under),
            at(a0, 1.0, under),
            at(a0, 1.0, top),
            at(a0, 0.0, top),
        ];
        push_polygon(mesh, &riser, back, &[shade(0.62); 4], p.y);
        for (b, out) in [(0.0, across.map(|v| -v)), (1.0, across)] {
            let q = p.offset(out[0] as i32, 0, out[2] as i32);
            // The corners of the treads beside it too, or light shows between them.
            let side = [
                at(a0, b, 0.0),
                at(a1, b, 0.0),
                at(a1, b, top),
                at(edge, b, top),
                at(a0, b, top),
                at(a0, b, under),
            ];
            let color = if world.is_full(q) {
                cut
            } else {
                shade(SIDE_SHADE)
            };
            push_polygon(mesh, &side, out, &[color; 6], p.y);
        }
    }
    let top = 1.0 - 0.5 / n;
    let high = |y0: f32, y1: f32| {
        [
            at(1.0, 0.0, y0),
            at(1.0, 1.0, y0),
            at(1.0, 1.0, y1),
            at(1.0, 0.0, y1),
        ]
    };
    let behind = d.step(p, 0);
    let color = if world.is_full(behind) {
        cut
    } else {
        shade(SIDE_SHADE)
    };
    push_polygon(mesh, &high(0.0, top), back.map(|v| -v), &[color; 4], p.y);
    // The rock under it, where it is cut from the rock beside: only ever seen when a tall room shows whole, from behind.
    for down in 1..=UNDER_STAIRS {
        let (q, y) = (p.offset(0, -down, 0), -down as f32);
        if !world.is_full(q) {
            break;
        }
        for (b, out) in [(0.0, across.map(|v| -v)), (1.0, across)] {
            if world.is_full(q.offset(out[0] as i32, 0, out[2] as i32)) {
                let side = [
                    at(0.0, b, y),
                    at(1.0, b, y),
                    at(1.0, b, y + 1.0),
                    at(0.0, b, y + 1.0),
                ];
                push_polygon(mesh, &side, out, &[cut; 4], q.y);
            }
        }
        if world.is_full(d.step(q, 0)) && !world.is_step(d.step(p, 1)) {
            push_polygon(mesh, &high(y, y + 1.0), back.map(|v| -v), &[cut; 4], q.y);
        }
    }
    mesh.ramps[first..].fill(FLIGHT);
}

/// A spiral's treads: how many a quarter of a turn, how far out of the post's middle they go, how thick they are at their
/// edge, and how thick their rim is, which joins them in one ribbon.
pub const TREADS: i32 = 4;
const TREAD_OUT: f32 = 0.97;
const TREAD_THICK: f32 = 0.17;
const TREAD_RIM: f32 = 0.3;
/// Its post: its radius, how high it stands over the last tread's landing, its cap.
const POST: f32 = 0.13;
const POST_OVER: f32 = 0.3;
const POST_CAP: (f32, f32) = (0.19, 0.1);
/// The landing after its last tread, level with the ground there, over the quarter of the well left open: how thick it is.
const LANDING_THICK: f32 = 0.14;
/// Its stone, dressed, so paler than the rock round it: the treads, the post.
const TREAD_STONE: [f32; 3] = [0.71, 0.69, 0.66];
const POST_STONE: [f32; 3] = [0.6, 0.57, 0.54];

/// The quarter of a spiral staircase in `p`: its wedge-shaped treads, and for the lower one of a level the post on all of it;
/// over the `last`, the post's end; with `landing`, a slab beyond it.
fn add_wind(mesh: &mut MeshData, p: Pos, wind: terrier_sim::Wind, last: bool, landing: bool) {
    let first = mesh.ramps.len();
    let (px, pz) = wind.post();
    let post = [
        p.x as f32 + 0.5 + 0.5 * px as f32,
        p.z as f32 + 0.5 + 0.5 * pz as f32,
    ];
    let (from, on) = (wind.way.opposite().delta(), wind.enters().delta());
    // Out of the post, `turn` of the way through the quarter.
    let out = |turn: f32| {
        let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
        [
            cos * from.0 as f32 + sin * on.0 as f32,
            0.0,
            cos * from.1 as f32 + sin * on.1 as f32,
        ]
    };
    let at = |turn: f32, r: f32, y: f32| {
        let o = out(turn);
        [post[0] + r * o[0], y, post[1] + r * o[2]]
    };
    let shade = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k, 1.0];
    let up = [0.0, 1.0, 0.0];
    let n = TREADS as f32;
    for i in 0..TREADS {
        let (t0, t1) = (i as f32 / n, (i + 1) as f32 / n);
        let middle = (t0 + t1) / 2.0;
        let top = p.y as f32 + wind.rise(middle);
        // No two alike.
        let tone =
            1.0 + 0.05 * ((i * 5 + p.x * 3 + p.z * 7 + p.y * 2).rem_euclid(4) as f32 - 1.5) / 1.5;
        let nose = t0 + 0.05;
        let far = TREAD_OUT;
        push_polygon(
            mesh,
            &[at(t0, POST, top), at(t0, far, top), at(nose, far, top)],
            up,
            &[shade(TREAD_STONE, 1.32); 3],
            p.y,
        );
        let (light, dark) = (shade(TREAD_STONE, tone), shade(TREAD_STONE, 0.72 * tone));
        push_polygon(
            mesh,
            &[
                at(t0, POST, top),
                at(nose, far, top),
                at(middle, far, top),
                at(t1, far, top),
                at(t1, POST, top),
            ],
            up,
            &[light, light, light, dark, dark],
            p.y,
        );
        // The way one goes round, there.
        let round = |turn: f32| {
            let o = out(turn + 1.0);
            [o[0], 0.0, o[2]]
        };
        let edge = |t: f32| {
            let low = top - TREAD_THICK;
            [
                at(t, POST, low),
                at(t, far, low),
                at(t, far, top),
                at(t, POST, top),
            ]
        };
        let front = shade(TREAD_STONE, 0.56);
        push_polygon(mesh, &edge(t0), round(t0).map(|v| -v), &[front; 4], p.y);
        push_polygon(mesh, &edge(t1), round(t1), &[front; 4], p.y);
        for (a, b) in [(t0, middle), (middle, t1)] {
            let low = top - TREAD_RIM;
            let rim = [
                at(a, far, low),
                at(b, far, low),
                at(b, far, top),
                at(a, far, top),
            ];
            let (dark, light) = (shade(TREAD_STONE, 0.5), shade(TREAD_STONE, 0.78));
            push_polygon(
                mesh,
                &rim,
                out((a + b) / 2.0),
                &[dark, dark, light, light],
                p.y,
            );
            // Its inner side, seen across the well.
            let inner = [
                at(a, far - 0.02, low),
                at(b, far - 0.02, low),
                at(b, far - 0.02, top - TREAD_THICK),
                at(a, far - 0.02, top - TREAD_THICK),
            ];
            push_polygon(
                mesh,
                &inner,
                out((a + b) / 2.0).map(|v| -v),
                &[dark; 4],
                p.y,
            );
        }
    }
    if last && landing && wind.high {
        let (ox, oz) = on;
        let (wx, wz) = wind.way.delta();
        let corner = |a: f32, b: f32, y: f32| {
            [
                post[0] + a * ox as f32 + b * wx as f32,
                y,
                post[1] + a * oz as f32 + b * wz as f32,
            ]
        };
        let top = p.y as f32 + 1.0;
        let low = top - LANDING_THICK;
        let level = p.y + 1;
        let pale = shade(TREAD_STONE, 0.93);
        let slab = [
            corner(0.0, 0.0, top),
            corner(1.0, 0.0, top),
            corner(1.0, 1.0, top),
            corner(0.0, 1.0, top),
        ];
        push_polygon(mesh, &slab, up, &[pale; 4], level);
        // Its two sides over the well.
        let side = |(a, b): (f32, f32)| {
            [
                corner(0.0, 0.0, low),
                corner(a, b, low),
                corner(a, b, top),
                corner(0.0, 0.0, top),
            ]
        };
        let front = shade(TREAD_STONE, 0.62);
        let back = |(x, z): (i32, i32)| [-x as f32, 0.0, -z as f32];
        push_polygon(mesh, &side((1.0, 0.0)), back((wx, wz)), &[front; 4], level);
        push_polygon(mesh, &side((0.0, 1.0)), back((ox, oz)), &[front; 4], level);
    }
    let mut round_bar = |r: f32, y0: f32, y1: f32, tone: f32, level: i32| {
        const SIDES: i32 = 10;
        let turn = |k: i32| 4.0 * k as f32 / SIDES as f32;
        let mut top = Vec::new();
        for k in 0..SIDES {
            let (a, b) = (turn(k), turn(k + 1));
            let side = [at(a, r, y0), at(b, r, y0), at(b, r, y1), at(a, r, y1)];
            let color = [shade(POST_STONE, tone * SIDE_SHADE); 4];
            push_polygon(mesh, &side, out((a + b) / 2.0), &color, level);
            top.push(at(a, r, y1));
        }
        let color = vec![shade(POST_STONE, 1.25 * tone); top.len()];
        push_polygon(mesh, &top, up, &color, level);
    };
    let y = p.y as f32;
    if !wind.high {
        round_bar(POST, y, y + 1.0, 1.0, p.y);
    }
    if last {
        let floor = if wind.high { y + 1.0 } else { y + 0.5 };
        let (wide, thick) = POST_CAP;
        let level = p.y + 1;
        round_bar(POST, floor, floor + POST_OVER, 1.0, level);
        round_bar(
            wide,
            floor + POST_OVER,
            floor + POST_OVER + thick,
            1.2,
            level,
        );
    }
    mesh.ramps[first..].fill(WIND);
}

/// The spiral staircase of these `treads`, from the lowest, as the chunks will show it: a preview, or an order's ghost.
pub fn spiral(treads: impl IntoIterator<Item = (Pos, terrier_sim::Wind)>, whole: bool) -> MeshData {
    let mut mesh = MeshData::default();
    let mut treads = treads.into_iter().peekable();
    while let Some((p, wind)) = treads.next() {
        add_wind(&mut mesh, p, wind, whole && treads.peek().is_none(), true);
    }
    mesh
}

/// The slope of a ramp at `p` rising towards `d`: from its low bottom edge to its high top edge.
/// Its corners are shaded like the top of the block under them: the low ones like the floor
/// the ramp stands on, the high ones like the top of the ramp's own cell.
fn add_slope(mesh: &mut MeshData, world: &World, p: Pos, kind: BlockKind, d: Dir) {
    let (_, u, v) = FACES[UP];
    let local = |a: i32, lat: i32, h: i32| -> [i32; 3] {
        match d {
            Dir::PlusX => [p.x + a, p.y + h, p.z + lat],
            Dir::MinusX => [p.x + 1 - a, p.y + h, p.z + lat],
            Dir::PlusZ => [p.x + lat, p.y + h, p.z + a],
            Dir::MinusZ => [p.x + lat, p.y + h, p.z + 1 - a],
        }
    };
    let mut corners = [
        local(0, 0, 0),
        local(0, 1, 0),
        local(1, 1, 1),
        local(1, 0, 1),
    ];
    let (dx, dz) = d.delta();
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let normal = [-dx as f32 * k, k, -dz as f32 * k];
    let e1: [i32; 3] = std::array::from_fn(|i| corners[1][i] - corners[0][i]);
    let e2: [i32; 3] = std::array::from_fn(|i| corners[2][i] - corners[0][i]);
    let cross = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    if (cross[0] as f32 * normal[0] + cross[1] as f32 * normal[1] + cross[2] as f32 * normal[2])
        < 0.0
    {
        corners.reverse();
    }
    let aos = corners.map(|c| {
        // The block whose top this corner is a corner of: under the ramp, or the ramp's cell.
        let below = if c[1] == p.y { p.down() } else { p };
        ao(world, below.up(), u, v, c[2] - below.z, c[0] - below.x, c)
    });
    let light = corners.map(|c| jitter(p) * ramp_grade(c[1] - p.y));
    push(
        mesh,
        corners.map(|c| c.map(|v| v as f32)),
        aos.map(|k| k as f32),
        normal,
        block_color(kind, true),
        light,
        None,
        (p.y, true),
    );
}

/// Into how many strips a bank's cell is cut each way.
const BANK_CUTS: usize = 5;
/// How bright a bank is at its foot and at its top: lighter is uphill, less than on a dug ramp, or its foot drew a line on the meadow.
const BANK_LIGHT: [f32; 2] = [0.94, 1.06];
/// How much darker it is where it is steepest: a band along every rise, whichever way it faces, so the levels tell apart.
const BANK_STEEP: f32 = 0.24;

/// The rounded rise of the meadow in the cell `p` (`World::bank`), if it has one: one surface with those of the cells beside it, and its
/// sides where it stands over what is no bank.
fn add_bank(mesh: &mut MeshData, world: &World, p: Pos) {
    let Some(corners) = world.bank(p) else {
        return;
    };
    let height = |a: f32, b: f32| bank_height(corners, a, b);
    let base = block_color(BlockKind::Grass, true);
    let mut point = |at: [f32; 3], normal: [f32; 3], light: f32| {
        mesh.positions
            .push([p.x as f32 + at[0], p.y as f32 + at[1], p.z as f32 + at[2]]);
        mesh.normals.push(normal);
        let c = base.map(|c| c * light * jitter(p));
        mesh.colors.push([c[0], c[1], c[2], GRASS_ALPHA]);
        mesh.levels.push(p.y as f32);
        mesh.ramps.push(1.0);
        mesh.positions.len() as i32 - 1
    };
    let mut indices: Vec<i32> = Vec::new();
    let cut = |i: usize| i as f32 / BANK_CUTS as f32;
    let side = BANK_CUTS + 1;
    let mut first = 0;
    for i in 0..side * side {
        let (a, b) = (cut(i % side), cut(i / side));
        let near = 0.01;
        let [a0, a1, b0, b1] = [a - near, a + near, b - near, b + near].map(|t| t.clamp(0.0, 1.0));
        let lean = [
            (height(a0, b) - height(a1, b)) / (a1 - a0),
            (height(a, b0) - height(a, b1)) / (b1 - b0),
        ];
        let h = height(a, b);
        let normal = unit([lean[0], 1.0, lean[1]]);
        let light = (BANK_LIGHT[0] + (BANK_LIGHT[1] - BANK_LIGHT[0]) * h)
            * (1.0 - BANK_STEEP * (2.0 * (1.0 - normal[1])).min(1.0));
        let k = point([a, h, b], normal, light);
        if i == 0 {
            first = k;
        }
    }
    for i in 0..BANK_CUTS * BANK_CUTS {
        let k = first + (i / BANK_CUTS * side + i % BANK_CUTS) as i32;
        let (right, down) = (k + 1, k + side as i32);
        // Cut along the way it bends least.
        let middle = |a: usize, b: usize| height(cut(a), cut(b));
        let (x, z) = (i % BANK_CUTS, i / BANK_CUTS);
        if (middle(x, z) - middle(x + 1, z + 1)).abs() < (middle(x + 1, z) - middle(x, z + 1)).abs()
        {
            indices.extend([k, right, down + 1, k, down + 1, down]);
        } else {
            indices.extend([k, right, down, right, down + 1, down]);
        }
    }
    for d in Dir::ALL {
        let q = d.step(p, 0);
        if !world.in_bounds(q) || world.is_full(q) || world.bank(q).is_some() {
            continue;
        }
        let (dx, dz) = d.delta();
        // Along the edge, the outside on the left of the way from its first point to its last.
        let edge = |t: f32| match (dx, dz) {
            (1, _) => [1.0, 1.0 - t],
            (-1, _) => [0.0, t],
            (_, 1) => [t, 1.0],
            _ => [1.0 - t, 0.0],
        };
        for i in 0..BANK_CUTS {
            let ([a, b], [e, f]) = (edge(cut(i)), edge(cut(i + 1)));
            let (h, j) = (height(a, b), height(e, f));
            if h.max(j) <= 0.0 {
                continue;
            }
            let normal = [dx as f32, 0.0, dz as f32];
            let k =
                [[a, 0.0, b], [e, 0.0, f], [e, j, f], [a, h, b]].map(|at| point(at, normal, FLANK));
            indices.extend([k[0], k[2], k[1], k[0], k[3], k[2]]);
        }
    }
    mesh.indices.extend(indices);
}

/// Brightness of a vertex with `free` (0 to 3; between two vertices, a share) open neighbours, at
/// AO strength `strength`.
fn ao_light(free: f32, strength: f64) -> f32 {
    (1.0 - strength * (3.0 - free as f64) / 3.0) as f32
}

/// Brightness of a ramp face corner at its low end (0) or high end (1).
fn ramp_grade(end: i32) -> f32 {
    if end == 0 { RAMP_LOW } else { RAMP_HIGH }
}

/// A quad given counter-clockwise from outside, or the triangle left when corner `drop` is
/// removed; `light` scales each corner's brightness (with its ambient occlusion). `(level, ramp)`:
/// the face's block's level and whether it is a ramp.
#[allow(clippy::too_many_arguments)]
fn push(
    mesh: &mut MeshData,
    corners: [[f32; 3]; 4],
    aos: [f32; 4],
    normal: [f32; 3],
    color: [f32; 3],
    light: [f32; 4],
    drop: Option<usize>,
    (level, ramp): (i32, bool),
) {
    let start = mesh.positions.len() as i32;
    let alpha = if is_grass(color) { GRASS_ALPHA } else { 1.0 };
    // The kept corners, still counter-clockwise.
    let kept: Vec<usize> = (0..4)
        .map(|k| (k + drop.map_or(0, |m| m + 1)) % 4)
        .take(if drop.is_some() { 3 } else { 4 })
        .collect();
    for &k in &kept {
        let light = ao_light(aos[k], AO_STRENGTH) * light[k];
        mesh.positions.push(corners[k]);
        mesh.normals.push(normal);
        mesh.colors
            .push([color[0] * light, color[1] * light, color[2] * light, alpha]);
        mesh.levels.push(level as f32);
        mesh.ramps.push(ramp as u8 as f32);
    }
    let tris: &[i32] = if drop.is_some() {
        &[0, 2, 1] // reversed to clockwise
    } else if aos[0] + aos[2] >= aos[1] + aos[3] {
        // Split the quad along the diagonal that keeps the occlusion gradient symmetric.
        &[0, 2, 1, 0, 3, 2]
    } else {
        &[1, 3, 2, 1, 0, 3]
    };
    mesh.indices.extend(tris.iter().map(|i| start + i));
}

/// How far the cap contour (`cut_style::RIM`) lies above the caps, so it draws over them.
pub const RIM_LIFT: f32 = 0.003;
/// The same for a hill's border, under the contour.
const TURF_EDGE_LIFT: f32 = 0.002;

/// The caps of the level cutaway at `level`: every block of that level is cut `CUT_HEIGHT` above
/// its floor (drawn low or not, `walls`: the shader's business) and shows a flat cap there in a dark tint of its material (`cut_style::cap_color`), or a hill's top in its turf (`is_turf`;
/// the tile lines on it are the cap shader's, `view3d::CAP_SHADER`), so walls read as a
/// floor plan in relief. A cube's cap covers its cell, with a contour (`cut_style::RIM`): a strip
/// along every side that borders open space (`open_span`), and a square in a corner it touches
/// open space by only (an inner corner of a room); a raw block's is duller and broken (`cut_style::raw_rim`). In sRGB vertex colours: caps with alpha 1, the contour alpha 0
/// (so caps can be counted). Over the columns of `area`: a tile of the cut (`tiles`), or all of it.
///
/// A ramp of the level itself is not cut (its low end is on the level's floor: it is the way up
/// out of it; the cut shader leaves its faces whole, `MeshData::ramps`): no cap (see
/// `build_ramp_walls`). Nor is a ladder block: an open shaft, whose sides get the contour as air does.
pub fn build_caps(world: &World, level: i32, area: Area, hills: &Hills) -> MeshData {
    let mut mesh = MeshData::default();
    let size = world.size();
    if level < 0 || level >= size.y {
        return mesh;
    }
    let layer = Layer::new(world, level, area);
    let mut corners = Corners::new(area);
    for (x, z) in area.columns() {
        let p = Pos::new(x, level, z);
        let block = layer.blocks[layer.index(x, z)];
        if block.kind() == BlockKind::Air {
            continue;
        }
        if block.ramp_dir().is_some() || open_at_cut(block) {
            continue;
        }
        let (x0, z0) = (x as f32, z as f32);
        let (a, b) = ([x0, z0], [x0 + 1.0, z0 + 1.0]);
        let open_beside = HORIZONTAL
            .iter()
            .any(|&(dx, dz)| layer.get(x + dx, z + dz).is_some_and(|n| !n.is_full()));
        let y = level as f32 + CUT_HEIGHT;
        let turf = hills.top(x, z);
        let [red, green, blue] = if turf {
            CAP_TURF
        } else {
            cap_color(block.kind())
        };
        let alpha = if turf { TURF_ALPHA } else { 1.0 };
        push_cap(
            &mut mesh,
            &mut corners,
            ((x - area.x0) as usize, (z - area.z0) as usize),
            (a, b, y),
            [red, green, blue, alpha],
            level,
        );
        if turf && open_beside {
            add_turf_edge(&mut mesh, &layer, p, y + TURF_EDGE_LIFT);
        }
        // On a hill's top, only what is dug in it has the contour.
        let bare = |x: i32, z: i32| turf && !is_dug(world, level, x, z);
        add_rims(
            &mut mesh,
            &layer,
            p,
            (a, b),
            open_beside,
            y + RIM_LIFT,
            bare,
        );
    }
    mesh
}

/// What closes the rock of a spiral at the ceiling of the tall room it shows whole in (`tall::Tall`), where it goes on over it.
pub fn build_lids(world: &World, level: i32, tall: &Tall) -> MeshData {
    let mut mesh = MeshData::default();
    for (i, (&high, &stairs)) in tall.heights.iter().zip(&tall.stairs).enumerate() {
        if stairs < tall::LANDING || high < 2 {
            continue;
        }
        let (x, z) = (i as i32 % world.size().x, i as i32 / world.size().x);
        let p = Pos::new(x, level + i32::from(high) - 1, z);
        let goes_on = world.is_full(p.up()) || world.is_step(p.up());
        if !world.is_full(p) || !goes_on {
            continue;
        }
        let [red, green, blue] = cap_of(world, p);
        let (a, b) = ([x as f32, z as f32], [x as f32 + 1.0, z as f32 + 1.0]);
        let color = [red, green, blue, 1.0];
        push_flat(&mut mesh, a, b, p.y as f32 + 1.0, color, level);
    }
    mesh
}

/// The outline `build_open_above` draws on the caps: its width and its light grey-blue, quieter
/// than the contour (`cut_style::RIM`).
pub const OPEN_ABOVE_EDGE: (f32, [f32; 3]) = (0.06, [0.62, 0.68, 0.8]);

/// The dug-out space one level over the cut at `level`, as a light outline on the caps under it:
/// on each cap (a cube of the level) whose cell `open` says is dug out just above
/// (`slice::open_above`), a strip along each side bordering a cell that is not, so a tunnel or a
/// stair one level up reads as one path with the level's own. Contour quads (alpha 0), just under
/// the contour. Underground only, as `open` is: the caps under the open sky get none.
pub fn build_open_above(
    world: &World,
    level: i32,
    area: Area,
    open: impl Fn(i32, i32) -> bool,
) -> MeshData {
    let mut mesh = MeshData::default();
    let size = world.size();
    if level < 0 || level >= size.y {
        return mesh;
    }
    let (w, c) = OPEN_ABOVE_EDGE;
    let color = [c[0], c[1], c[2], 0.0];
    for (x, z) in area.columns() {
        if !world.is_full(Pos::new(x, level, z)) || !open(x, z) {
            continue;
        }
        for d in Dir::ALL {
            let (dx, dz) = d.delta();
            if open(x + dx, z + dz) {
                continue;
            }
            let (lo, hi) = side_strip(d, x as f32, z as f32, w);
            let y = level as f32 + CUT_HEIGHT + RIM_LIFT / 2.0;
            push_flat(&mut mesh, lo, hi, y, color, level);
        }
    }
    mesh
}

/// The corners, least and most, of the strip `w` wide along the side `d` of the cell whose least corner is `(x, z)`.
fn side_strip(d: Dir, x: f32, z: f32, w: f32) -> ([f32; 2], [f32; 2]) {
    match d {
        Dir::PlusX => ([x + 1.0 - w, z], [x + 1.0, z + 1.0]),
        Dir::MinusX => ([x, z], [x + w, z + 1.0]),
        Dir::PlusZ => ([x, z + 1.0 - w], [x + 1.0, z + 1.0]),
        Dir::MinusZ => ([x, z], [x + 1.0, z + w]),
    }
}

/// The level cutaway's ramp walls at `level`: the level's own ramps stand whole over the cut
/// (`build_caps`), so where a cube beside one, cut, hid one of its triangle sides or its high end
/// in the chunk mesh, that face's part above the cut, shaded as the chunk mesh shades a ramp's
/// sides (`SIDE_SHADE`, darker towards the low end; grass, `FLANK`), without ambient occlusion. Drawn with the caps.
pub fn build_ramp_walls(world: &World, level: i32, area: Area) -> MeshData {
    let mut mesh = MeshData::default();
    let size = world.size();
    if level < 0 || level >= size.y {
        return mesh;
    }
    let layer = Layer::new(world, level, area);
    for (x, z) in area.columns() {
        let block = layer.blocks[layer.index(x, z)];
        if let Shape::Ramp(d) = block.shape() {
            add_ramp_walls(&mut mesh, &layer, Pos::new(x, level, z), block.kind(), d);
        }
    }
    mesh
}

/// `build_ramp_walls` for the ramp `p`, of `kind`, rising towards `d`.
fn add_ramp_walls(mesh: &mut MeshData, layer: &Layer, p: Pos, kind: BlockKind, d: Dir) {
    let y1 = p.y as f32 + 1.0;
    let grass = kind == BlockKind::Grass;
    let base = block_color(kind, grass);
    let color = |a: f32| {
        let side = SIDE_SHADE * (RAMP_LOW + (RAMP_HIGH - RAMP_LOW) * a);
        let l = jitter(p) * if grass { FLANK } else { side };
        [base[0] * l, base[1] * l, base[2] * l, 1.0]
    };
    let (dx, dz) = d.delta();
    let (lx, lz) = (-dz, dx);
    let at = |a: f32, b: f32, y: f32| ramp_point(p, d, a, b, y);
    let cut_cube = |side: Dir| {
        let (sx, sz) = side.delta();
        let (x, z) = (p.x + sx, p.z + sz);
        (layer.get(x, z).filter(|n| n.is_full())).map(|_| CUT_HEIGHT)
    };
    let across = Dir::ALL
        .into_iter()
        .find(|s| s.delta() == (lx, lz))
        .expect("a quarter turn is a direction");
    for (b, side) in [(0.0, across.opposite()), (1.0, across)] {
        if let Some(h) = cut_cube(side) {
            let (sx, sz) = side.delta();
            let y0 = p.y as f32 + h;
            push_polygon(
                mesh,
                &[at(h, b, y0), at(1.0, b, y0), at(1.0, b, y1)],
                [sx as f32, 0.0, sz as f32],
                &[color(h), color(1.0), color(1.0)],
                p.y,
            );
        }
    }
    if let Some(h) = cut_cube(d) {
        let y0 = p.y as f32 + h;
        push_polygon(
            mesh,
            &[
                at(1.0, 0.0, y0),
                at(1.0, 1.0, y0),
                at(1.0, 1.0, y1),
                at(1.0, 0.0, y1),
            ],
            [dx as f32, 0.0, dz as f32],
            &[color(1.0); 4],
            p.y,
        );
    }
}

/// A point of the ramp `p` rising towards `d`, in its own frame: `a` along the rise (0 at its low
/// end, 1 at its high end), `b` across it (0 to 1), at height `y` (world units).
fn ramp_point(p: Pos, d: Dir, a: f32, b: f32, y: f32) -> [f32; 3] {
    let (dx, dz) = d.delta();
    let (lx, lz) = (-dz, dx);
    [
        p.x as f32 + 0.5 + (a - 0.5) * dx as f32 + (b - 0.5) * lx as f32,
        y,
        p.z as f32 + 0.5 + (a - 0.5) * dz as f32 + (b - 0.5) * lz as f32,
    ]
}

/// A wedge over the ramp on `p` rising towards `d` (or the ramp an order there carves), in world
/// coordinates, for the 3D view's hover highlight and ramp order markers: the ramp's shape, every
/// face (its slope too) moved out by `margin` so it lies just over the ramp's, and flat at height
/// `top` where that is lower (the level cut, `TerrierView::ramp_wedge`). Triangles, clockwise from
/// outside (Godot's front faces), as (positions, normals), one normal per vertex; none when `top`
/// is under the block.
pub fn ramp_wedge(p: Pos, d: Dir, margin: f32, top: f32) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let (mut positions, mut normals) = (Vec::new(), Vec::new());
    let m = margin;
    // In the ramp's frame (`ramp_point`), y up from its bottom; the ramp is y <= a. The wedge:
    // the block grown by m, under y = a + m * sqrt(2) (the slope moved out by m) and y = h (the
    // top, or the cut).
    let h = top - p.y as f32;
    let (a0, a1, y0) = (-m, 1.0 + m, -m);
    if h <= y0 {
        return (positions, normals);
    }
    let low = (a0 + m * std::f32::consts::SQRT_2).min(h); // the slope's height at the low end
    let a_top = (h - m * std::f32::consts::SQRT_2).max(a0); // where the slope reaches the top
    let at = |a: f32, b: f32, y: f32| ramp_point(p, d, a, b, p.y as f32 + y);
    let mut faces: Vec<Vec<[f32; 3]>> = [a0, a1]
        .into_iter()
        .map(|b| {
            // The sides.
            vec![
                at(a0, b, y0),
                at(a1, b, y0),
                at(a1, b, h),
                at(a_top, b, h),
                at(a0, b, low),
            ]
        })
        .collect();
    faces.extend([
        // Bottom, low end, slope, top, high end.
        vec![
            at(a0, a0, y0),
            at(a1, a0, y0),
            at(a1, a1, y0),
            at(a0, a1, y0),
        ],
        vec![
            at(a0, a0, y0),
            at(a0, a1, y0),
            at(a0, a1, low),
            at(a0, a0, low),
        ],
        vec![
            at(a0, a0, low),
            at(a0, a1, low),
            at(a_top, a1, h),
            at(a_top, a0, h),
        ],
        vec![
            at(a_top, a0, h),
            at(a_top, a1, h),
            at(a1, a1, h),
            at(a1, a0, h),
        ],
        vec![at(a1, a0, y0), at(a1, a1, y0), at(a1, a1, h), at(a1, a0, h)],
    ]);
    let inside = at(0.75, 0.5, y0 + 0.25 * (h - y0));
    let sub = |u: [f32; 3], v: [f32; 3]| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
    for f in &faces {
        let mut mid = [0.0; 3];
        for v in f {
            for i in 0..3 {
                mid[i] += v[i] / f.len() as f32;
            }
        }
        for i in 1..f.len() - 1 {
            let mut tri = [f[0], f[i], f[i + 1]];
            let (e1, e2) = (sub(tri[1], tri[0]), sub(tri[2], tri[0]));
            let mut n = cross(e1, e2);
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length < 1e-6 {
                continue; // a degenerate corner (the slope cut off at the low end): no triangle
            }
            let out = sub(mid, inside);
            if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] > 0.0 {
                tri.reverse(); // Godot's front faces wind clockwise
            } else {
                n = n.map(|c| -c);
            }
            positions.extend(tri);
            normals.extend([n.map(|c| c / length); 3]);
        }
    }
    (positions, normals)
}

/// The border (`TURF_EDGE`) of the hill's top `p` along its sides without a cube, just under the
/// contour's height, which covers it beside what is dug.
fn add_turf_edge(mesh: &mut MeshData, layer: &Layer, p: Pos, y: f32) {
    let (w, [red, green, blue]) = (TURF_EDGE.width, TURF_EDGE.color);
    let (x, z) = (p.x as f32, p.z as f32);
    for d in Dir::ALL {
        let (dx, dz) = d.delta();
        if layer.get(p.x + dx, p.z + dz).is_none_or(|n| n.is_full()) {
            continue;
        }
        let (lo, hi) = side_strip(d, x, z, w);
        push_flat(mesh, lo, hi, y, [red, green, blue, 0.0], p.y);
    }
}

/// How a cap's matter runs over the one beside it in the level cut (`build_fringes`).
struct Fringe {
    /// How far the border comes in, the least and the most, in blocks. Wide, as the outline is seen from afar.
    reach: [f32; 2],
    /// The reach of the blades past it, the least and the most; none for earth.
    blade: Option<[f32; 2]>,
    /// How much wider its shade is.
    shade: f32,
    /// How far it lies above the caps, and its shade: under the contour and the outline of `build_open_above`.
    lift: [f32; 2],
    salt: i32,
}

/// The turf of a hill's top, over the mass.
const TURF_FRINGE: Fringe = Fringe {
    reach: [0.04, 0.46],
    blade: Some([0.02, 0.14]),
    shade: 0.05,
    lift: [0.0012, 0.0009],
    salt: 21,
};
/// Earth, over rock.
const EARTH_FRINGE: Fringe = Fringe {
    reach: [0.0, 0.52],
    blade: None,
    shade: 0.04,
    lift: [0.0006, 0.0003],
    salt: 31,
};

/// The ragged borders of the caps of `level` (`build_caps`): the turf of the hills' tops over the edge of the mass
/// beside them, in blades as over the bare ground (`add_overgrown_edges`), and earth over the edge of rock. Square
/// by square, every outline was a flight of steps.
pub fn build_fringes(world: &World, level: i32, area: Area, hills: &Hills) -> MeshData {
    let mut mesh = MeshData::default();
    if level < 0 || level >= world.size().y {
        return mesh;
    }
    let turf = |p: Pos| hills.top(p.x, p.z);
    let mass = |p: Pos| world.in_bounds(p) && world.is_full(p) && !turf(p);
    let rock = |p: Pos| mass(p) && world.get(p) == BlockKind::Rock;
    let earth = |p: Pos| mass(p) && world.get(p) != BlockKind::Rock;
    for (x, z) in area.columns() {
        let p = Pos::new(x, level, z);
        if !mass(p) {
            continue;
        }
        let under = cap_color(world.get(p));
        for (side, d) in Dir::ALL.into_iter().enumerate() {
            let (dx, dz) = d.delta();
            let beside = p.offset(dx, 0, dz);
            if !world.in_bounds(beside) {
                continue;
            }
            if turf(beside) {
                let over = [CAP_TURF[0], CAP_TURF[1], CAP_TURF[2], TURF_ALPHA];
                add_fringe(
                    &mut mesh,
                    world,
                    (p, side, d),
                    &TURF_FRINGE,
                    (over, under),
                    turf,
                    mass,
                );
            } else if rock(p) && earth(beside) {
                let over = [CAP_EARTH[0], CAP_EARTH[1], CAP_EARTH[2], 1.0];
                add_fringe(
                    &mut mesh,
                    world,
                    (p, side, d),
                    &EARTH_FRINGE,
                    (over, under),
                    earth,
                    rock,
                );
            }
        }
    }
    mesh
}

/// The border over the edge of the cap `p` on its side `d` (the `side`th): the colours of what comes over and of
/// what lies under, and which cubes are of each, for where the border goes on past its ends.
fn add_fringe(
    mesh: &mut MeshData,
    world: &World,
    (p, side, d): (Pos, usize, Dir),
    fringe: &Fringe,
    (over, under): ([f32; 4], [f32; 3]),
    is_over: impl Fn(Pos) -> bool,
    is_under: impl Fn(Pos) -> bool,
) {
    let (dx, dz) = d.delta();
    let (ax, az) = (dz.abs(), dx.abs()); // along the edge
    let goes_on = [-1, 1].map(|way| {
        let next = p.offset(way * ax, 0, way * az);
        let past = next.offset(dx, 0, dz);
        world.in_bounds(next)
            && (is_over(next) || is_under(next) && world.in_bounds(past) && is_over(past))
    });
    let share = |i: i32, salt: u32| {
        let at = EDGE_BLADES * (p.x * ax + p.z * az) + i;
        let line = p.x * dx.abs() + p.z * dz.abs() + (dx + dz).max(0);
        rough_share([at, p.y, line, fringe.salt + side as i32], salt)
    };
    let thins = |t: f32| {
        let end = |on: bool, far: f32| if on { 1.0 } else { (far / EDGE_END).min(1.0) };
        end(goes_on[0], t) * end(goes_on[1], 1.0 - t)
    };
    let between = |[lo, hi]: [f32; 2], share: f32| lo + (hi - lo) * share;
    let y = p.y as f32 + CUT_HEIGHT;
    let on_cap = |(t, reach): (f32, f32), lift: f32| {
        let across = |way: i32| if way > 0 { 1.0 - reach } else { reach };
        let [cx, cz] = if dx != 0 {
            [across(dx), t]
        } else {
            [t, across(dz)]
        };
        [p.x as f32 + cx, y + lift, p.z as f32 + cz]
    };
    let [r, g, b] = under.map(|c| c * EDGE_DARK);
    for (color, wider, lift) in [
        ([r, g, b, 1.0], fringe.shade, fringe.lift[1]),
        (over, 0.0, fringe.lift[0]),
    ] {
        for i in 0..EDGE_BLADES {
            let along = |i: f32| i / EDGE_BLADES as f32;
            let root = |i: i32| {
                let t = along(i as f32);
                let (node, past) = (i / EDGE_WAVE, i % EDGE_WAVE);
                let ease = past as f32 / EDGE_WAVE as f32;
                let at = |node: i32| share(node * EDGE_WAVE, 1);
                let wave = at(node) + (at(node + 1) - at(node)) * ease;
                (t, (between(fringe.reach, wave) + wider) * thins(t))
            };
            let (from, to) = (root(i), root(i + 1));
            let mut corners = vec![(from.0, 0.0), (to.0, 0.0), to];
            if let Some(blade) = fringe.blade {
                let t = along(i as f32 + 0.25 + 0.5 * share(i, 2));
                corners.push((t, from.1.max(to.1) + between(blade, share(i, 3)) * thins(t)));
            }
            corners.push(from);
            let corners: Vec<_> = corners.into_iter().map(|at| on_cap(at, lift)).collect();
            let colors = vec![color; corners.len()];
            push_polygon(mesh, &corners, [0.0, 1.0, 0.0], &colors, p.y);
        }
    }
}

/// Whether the cube `p` is grass with nothing over it: its top is the turf of a hill.
pub fn is_turf(world: &World, p: Pos) -> bool {
    world.is_full(p) && world.get(p) == BlockKind::Grass && !world.get(p.up()).is_solid()
}

/// Whether column (x, z) of `level` is open where someone dug, or a cavern: a ladder, or an open cell
/// under a block, or over ground that is not grass. A rock terrace of the mountain looks the same and
/// counts. So does the cell a ladder comes up in.
fn is_dug(world: &World, level: i32, x: i32, z: i32) -> bool {
    let p = Pos::new(x, level, z);
    if !world.in_bounds(p) {
        return false;
    }
    if world.is_ladder(p) || world.wind(p).is_some() {
        return true;
    }
    if !world.is_air(p) {
        return false;
    }
    if world.in_bounds(p.up()) && !world.is_air(p.up()) {
        return true;
    }
    (0..level)
        .rev()
        .map(|y| Pos::new(x, y, z))
        .find(|&q| !world.is_air(q))
        .is_some_and(|q| {
            world.is_ladder(q) || world.wind(q).is_some() || world.get(q) != BlockKind::Grass
        })
}

/// The colour of the cube `p`'s cap.
fn cap_of(world: &World, p: Pos) -> [f32; 3] {
    if is_turf(world, p) {
        CAP_TURF
    } else {
        cap_color(world.get(p))
    }
}

/// The contour of the cube `p`'s cap `(a, b)` (see `build_caps`); `open_beside` false when no
/// side can be open (cubes all around: most of the mass); `bare`: the open columns that get none.
#[allow(clippy::too_many_arguments)]
fn add_rims(
    mesh: &mut MeshData,
    layer: &Layer,
    p: Pos,
    (a, b): ([f32; 2], [f32; 2]),
    open_beside: bool,
    y: f32,
    bare: impl Fn(i32, i32) -> bool,
) {
    let block = layer.blocks[layer.index(p.x, p.z)];
    let look = |smooth: bool| {
        let rim = if smooth { RIM } else { raw_rim(block.kind()) };
        (rim.width, [rim.color[0], rim.color[1], rim.color[2], 0.0])
    };
    let (w, color) = look(block.is_smooth());
    let open: [Option<[f32; 2]>; 4] = std::array::from_fn(|i| {
        if !open_beside {
            return None;
        }
        let d = Dir::ALL[i];
        // Along the side: x for a side facing z, z for one facing x.
        let (lo, hi) = if d.delta().0 != 0 {
            (a[1], b[1])
        } else {
            (a[0], b[0])
        };
        let span = open_span(layer, p, d)?;
        let (dx, dz) = d.delta();
        if layer.get(p.x + dx, p.z + dz).is_some_and(open_at_cut) && bare(p.x + dx, p.z + dz) {
            return None;
        }
        let span = [span[0].max(lo), span[1].min(hi)];
        (span[0] < span[1]).then_some(span)
    });
    for (i, d) in Dir::ALL.into_iter().enumerate() {
        let Some([t0, t1]) = open[i] else {
            continue;
        };
        let (lo, hi) = match d {
            Dir::PlusX => ([b[0] - w, t0], [b[0], t1]),
            Dir::MinusX => ([a[0], t0], [a[0] + w, t1]),
            Dir::PlusZ => ([t0, b[1] - w], [t1, b[1]]),
            Dir::MinusZ => ([t0, a[1]], [t1, a[1] + w]),
        };
        if block.is_smooth() {
            push_flat(mesh, lo, hi, y, color, p.y);
        } else {
            push_chipped(mesh, p, d, [t0, t1], y, w, color);
        }
    }
    // Inner corners: both sides closed, the cell across the corner open; not at a hillside's. They look as the
    // walls that meet there: the block in the corner shows no side, and cannot be smoothed.
    for (sx, sz) in [
        (Dir::PlusX, Dir::PlusZ),
        (Dir::PlusX, Dir::MinusZ),
        (Dir::MinusX, Dir::PlusZ),
        (Dir::MinusX, Dir::MinusZ),
    ] {
        let ((dx, _), (_, dz)) = (sx.delta(), sz.delta());
        if open[sx as usize].is_some()
            || open[sz as usize].is_some()
            || !layer.get(p.x + dx, p.z + dz).is_some_and(open_at_cut)
            || bare(p.x + dx, p.z + dz)
            || layer.is_hillside(p, sx)
            || layer.is_hillside(p, sz)
        {
            continue;
        }
        let smooth = |x: i32, z: i32| layer.get(x, z).is_some_and(|n| n.is_smooth());
        let (w, color) = look(smooth(p.x + dx, p.z) && smooth(p.x, p.z + dz));
        let x = if dx > 0 {
            [b[0] - w, b[0]]
        } else {
            [a[0], a[0] + w]
        };
        let z = if dz > 0 {
            [b[1] - w, b[1]]
        } else {
            [a[1], a[1] + w]
        };
        push_flat(mesh, [x[0], z[0]], [x[1], z[1]], y, color, p.y);
    }
}

/// The contour along the side `d` of the raw block `p`'s cap, over `span` (as `open_span`): its inner side is
/// broken, in `CHIPPED` quads, `w` wide at both ends, where it meets the next block's.
fn push_chipped(
    mesh: &mut MeshData,
    p: Pos,
    d: Dir,
    [t0, t1]: [f32; 2],
    y: f32,
    w: f32,
    color: [f32; 4],
) {
    let (dx, dz) = d.delta();
    let edge = |at: i32, step: i32| at as f32 + if step > 0 { 1.0 } else { 0.0 };
    // The point `s` along it, `deep` into the cap.
    let point = |s: u32, deep: f32| {
        let t = t0 + (t1 - t0) * s as f32 / CHIPPED as f32;
        if dx != 0 {
            [edge(p.x, dx) - dx as f32 * deep, y, t]
        } else {
            [t, y, edge(p.z, dz) - dz as f32 * deep]
        }
    };
    let deep = |s: u32| {
        if s == 0 || s == CHIPPED {
            return w;
        }
        let chip = share(p.x, p.z, 70 + d as u32 * CHIPPED + s);
        CHIPS[0] + (CHIPS[1] - CHIPS[0]) * chip * chip
    };
    for s in 0..CHIPPED {
        let corners = [
            point(s, RIM_INSET),
            point(s + 1, RIM_INSET),
            point(s + 1, deep(s + 1)),
            point(s, deep(s)),
        ];
        push_polygon(mesh, &corners, [0.0, 1.0, 0.0], &[color; 4], p.y);
    }
}

/// How far in from the edge a raw block's contour starts: right on it, it showed as a thread past the end of a wall standing before it.
const RIM_INSET: f32 = 0.012;

/// In how many pieces a raw block's contour is broken, a side.
const CHIPPED: u32 = 7;

/// Open space at the cut, all of its cell: air, a ladder's shaft (a ladder block, uncapped) or a spiral's.
fn open_at_cut(block: Block) -> bool {
    block.kind() == BlockKind::Air || block.is_ladder() || block.winding().is_some()
}

/// Where the side `d` of block `p`'s cell borders open space at the cut, as a span along that
/// side (world x for a side facing z, z for one facing x): all of it when the cell there, at the
/// same level, is open (`open_at_cut`) or a ramp rising away from `p` (its slope is below the cut); none when it is
/// a cube or a ramp rising towards `p` (its high end stands at `p`); for a ramp rising along the side, the
/// stretch at its low end where its slope is below the cut, but none along a hillside's
/// (`Layer::is_hillside`: outdoors those stretches were a row of dashes). The world's edge is not
/// open.
fn open_span(layer: &Layer, p: Pos, d: Dir) -> Option<[f32; 2]> {
    let (dx, dz) = d.delta();
    let n = p.offset(dx, 0, dz);
    let block = layer.get(n.x, n.z)?;
    let c = if dx != 0 { n.z } else { n.x } as f32;
    if open_at_cut(block) {
        return Some([c, c + 1.0]);
    }
    match block.ramp_dir()? {
        r if r == d.opposite() => None,
        r if r == d => Some([c, c + 1.0]),
        _ if layer.is_hillside(p, d) => None,
        r => {
            let (rx, rz) = r.delta();
            if rx + rz > 0 {
                Some([c, c + CUT_HEIGHT])
            } else {
                Some([c + 1.0 - CUT_HEIGHT, c + 1.0])
            }
        }
    }
}

/// One level of the world over an area and the columns round it, copied out once per cap build:
/// its many neighbour lookups (two columns away at most) are then plain indexing (they were most
/// of the caps' cost in the debug build).
struct Layer {
    /// The columns copied, `None` outside the world.
    area: Area,
    blocks: Vec<Block>,
}

impl Layer {
    fn new(world: &World, level: i32, area: Area) -> Layer {
        let area = area.grown(2, Area::whole(world.size()));
        let blocks = (area.columns())
            .map(|(x, z)| world.block(Pos::new(x, level, z)))
            .collect();
        Layer { area, blocks }
    }

    /// Whether the side `d` of the cube `p` borders a slope of its grassy hill: a grass ramp, but not
    /// one cut in between two blocks (dug in the hill, its sides are walls), nor beside a rock,
    /// whose side is a wall over the slope.
    fn is_hillside(&self, p: Pos, d: Dir) -> bool {
        if (self.get(p.x, p.z)).is_some_and(|b| b.kind() == BlockKind::Rock) {
            return false;
        }
        let (x, z) = (p.x + d.delta().0, p.z + d.delta().1);
        let Some(block) = self.get(x, z).filter(|b| b.kind() == BlockKind::Grass) else {
            return false;
        };
        block.ramp_dir().is_some_and(|r| {
            let (dx, dz) = r.delta();
            let full = |s: i32| (self.get(x - dz * s, z + dx * s)).is_some_and(|b| b.is_full());
            !(full(1) && full(-1))
        })
    }

    fn index(&self, x: i32, z: i32) -> usize {
        debug_assert!(self.area.contains(x, z), "({x}, {z}) is not in the layer");
        ((z - self.area.z0) * self.area.width() + x - self.area.x0) as usize
    }

    /// The block at (x, z), `None` outside the world.
    fn get(&self, x: i32, z: i32) -> Option<Block> {
        self.area
            .contains(x, z)
            .then(|| self.blocks[self.index(x, z)])
    }
}

/// A hollow of the level cut at least `DEEP_OPENING_MIN_DEPTH` deep (see `deep_openings`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeepOpening {
    /// Where its badge goes: the middle of its deepest cell nearest the middle of all of them,
    /// world x and z.
    pub x: f32,
    pub z: f32,
    /// Levels from the cut level down to its bottom (a hole whose bottom you stand on one level
    /// lower is 1 deep).
    pub depth: i32,
}

/// Hollows shallower than this get no badge: one and two levels down read by the depth fade's
/// steps; from three down the steps stop (3 and more are one step).
pub const DEEP_OPENING_MIN_DEPTH: i32 = 3;

/// The hollows of the level cut at `level` that get a depth badge: groups (side by side) of open
/// cells of the level (air, so not capped) whose bottom, the first block under them, lies lower
/// than the level's floor (the tops of the blocks one level down), whose deepest cell is at least
/// `DEEP_OPENING_MIN_DEPTH` levels down. One per hollow, however many pits it holds; with no
/// block under a cell, its bottom is the world's.
pub fn deep_openings(world: &World, level: i32) -> Vec<DeepOpening> {
    let size = world.size();
    if level < 1 || level >= size.y {
        return Vec::new();
    }
    let (w, d) = (size.x as usize, size.z as usize);
    // Levels down from the floor to the bottom; 0 for capped cells and cells on the floor.
    let mut depth = vec![0; w * d];
    for z in 0..size.z {
        for x in 0..size.x {
            if !world.is_air(Pos::new(x, level, z)) {
                continue;
            }
            let mut y = level - 1;
            while y >= 0 && world.is_air(Pos::new(x, y, z)) {
                y -= 1;
            }
            depth[z as usize * w + x as usize] = level - 1 - y;
        }
    }
    let mut seen = vec![false; w * d];
    let mut openings = Vec::new();
    for start in 0..w * d {
        if seen[start] || depth[start] < 1 {
            continue;
        }
        // The cells of this hollow, by flood fill.
        seen[start] = true;
        let mut cells = vec![start];
        let mut next = 0;
        while next < cells.len() {
            let (x, z) = (cells[next] % w, cells[next] / w);
            next += 1;
            for (dx, dz) in HORIZONTAL {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if nx < 0 || nz < 0 || nx >= size.x || nz >= size.z {
                    continue;
                }
                let n = nz as usize * w + nx as usize;
                if !seen[n] && depth[n] >= 1 {
                    seen[n] = true;
                    cells.push(n);
                }
            }
        }
        let deepest = cells.iter().map(|&c| depth[c]).max().unwrap_or(0);
        if deepest < DEEP_OPENING_MIN_DEPTH {
            continue;
        }
        let centre = |c: usize| ((c % w) as f32 + 0.5, (c / w) as f32 + 0.5);
        let bottom: Vec<(f32, f32)> = cells
            .iter()
            .filter(|&&c| depth[c] == deepest)
            .map(|&c| centre(c))
            .collect();
        let k = bottom.len() as f32;
        let (mx, mz) = (
            bottom.iter().map(|c| c.0).sum::<f32>() / k,
            bottom.iter().map(|c| c.1).sum::<f32>() / k,
        );
        let distance = |c: &(f32, f32)| (c.0 - mx).powi(2) + (c.1 - mz).powi(2);
        let at = bottom
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .copied()
            .unwrap_or((mx, mz));
        openings.push(DeepOpening {
            x: at.0,
            z: at.1,
            depth: deepest,
        });
    }
    openings
}

/// The sign beside a ladder of the level cut (`ladder_marks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LadderMark {
    /// The ladder's column.
    pub cell: (i32, i32),
    /// Where its badge goes, world x and z: `LADDER_MARK_OUT` from the shaft's middle, in the
    /// wall the ladder stands against, so it hides neither the ladder nor a dwarf on it.
    pub x: f32,
    pub z: f32,
    /// The map's sign there: `↓`, `↕` or `↑` (`slice::ladder_level_sign`).
    pub sign: char,
}

/// How far from the middle of its shaft a ladder's badge stands, in blocks: far enough to clear the
/// ladder's posts on screen at 35 degrees (0.95 hid half the rungs over a low wall).
pub const LADDER_MARK_OUT: f32 = 1.3;

/// The ladders the map shows on `level`, those with a block on it or their top one level down (an
/// open way out), each with the map's sign: from above a ladder is a dark hole, and from the other
/// angles a wall or a slope hides most of it.
pub fn ladder_marks(world: &World, level: i32) -> Vec<LadderMark> {
    let size = world.size();
    let mut marks = Vec::new();
    for z in 0..size.z {
        for x in 0..size.x {
            let p = Pos::new(x, level, z);
            let at = if world.is_ladder(p) {
                p
            } else if !world.get(p).is_solid() {
                p.down()
            } else {
                continue;
            };
            let (Some(wall), Some((low, high))) = (world.ladder_wall(at), ladder_span(world, at))
            else {
                continue;
            };
            let (dx, dz) = wall.delta();
            marks.push(LadderMark {
                cell: (x, z),
                x: x as f32 + 0.5 + dx as f32 * LADDER_MARK_OUT,
                z: z as f32 + 0.5 + dz as f32 * LADDER_MARK_OUT,
                sign: ladder_level_sign(low, high, level),
            });
        }
    }
    marks
}

impl MeshData {
    /// Adds `other`'s triangles after this mesh's.
    pub fn append(&mut self, other: MeshData) {
        let start = self.positions.len() as i32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.colors.extend(other.colors);
        self.levels.extend(other.levels);
        self.ramps.extend(other.ramps);
        self.indices.extend(other.indices.iter().map(|i| start + i));
    }
}

/// The caps' corners so far (`push_cap`): of each point of an area's grid, the last vertex made there.
struct Corners {
    across: usize,
    last: Vec<Option<i32>>,
}

impl Corners {
    fn new(area: Area) -> Corners {
        let across = area.width() as usize + 1;
        let down = (area.z1 - area.z0) as usize + 1;
        Corners {
            across,
            last: vec![None; across * down],
        }
    }
}

/// The quad of `push_flat` over the cell `(x, z)` of an area, on the vertices of the caps of its colour beside it: the same triangles
/// drawn in the same order, from up to four times fewer vertices.
fn push_cap(
    mesh: &mut MeshData,
    corners: &mut Corners,
    (x, z): (usize, usize),
    (a, b, y): ([f32; 2], [f32; 2], f32),
    color: [f32; 4],
    level: i32,
) {
    let points = [
        (a[0], a[1], 0, 0),
        (a[0], b[1], 0, 1),
        (b[0], b[1], 1, 1),
        (b[0], a[1], 1, 0),
    ];
    let quad = points.map(|(px, pz, dx, dz)| {
        let last = &mut corners.last[(z + dz) * corners.across + x + dx];
        if let Some(i) = last.filter(|&i| mesh.colors[i as usize] == color) {
            return i;
        }
        let i = mesh.positions.len() as i32;
        *last = Some(i);
        mesh.positions.push([px, y, pz]);
        mesh.normals.push([0.0, 1.0, 0.0]);
        mesh.colors.push(color);
        mesh.levels.push(level as f32);
        mesh.ramps.push(0.0);
        i
    });
    (mesh.indices).extend([0, 2, 1, 0, 3, 2].map(|i: usize| quad[i]));
}

/// A flat quad facing up over `(a, b)` (x, z) at height `y`.
fn push_flat(mesh: &mut MeshData, a: [f32; 2], b: [f32; 2], y: f32, color: [f32; 4], level: i32) {
    let start = mesh.positions.len() as i32;
    // Counter-clockwise from above, as `push` takes its corners.
    for (px, pz) in [(a[0], a[1]), (a[0], b[1]), (b[0], b[1]), (b[0], a[1])] {
        mesh.positions.push([px, y, pz]);
        mesh.normals.push([0.0, 1.0, 0.0]);
        mesh.colors.push(color);
        mesh.levels.push(level as f32);
        mesh.ramps.push(0.0);
    }
    mesh.indices
        .extend([0, 2, 1, 0, 3, 2].iter().map(|i| start + i));
}

/// A convex polygon `corners` facing `normal` (any winding: it is made clockwise from outside),
/// in sRGB `colors` per corner.
fn push_polygon(
    mesh: &mut MeshData,
    corners: &[[f32; 3]],
    normal: [f32; 3],
    colors: &[[f32; 4]],
    level: i32,
) {
    let start = mesh.positions.len() as i32;
    for (c, color) in corners.iter().zip(colors) {
        mesh.positions.push(*c);
        mesh.normals.push(normal);
        mesh.colors.push(*color);
        mesh.levels.push(level as f32);
        mesh.ramps.push(0.0);
    }
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let (e1, e2) = (sub(corners[1], corners[0]), sub(corners[2], corners[0]));
    let out = cross(e1, e2);
    let ccw = out[0] * normal[0] + out[1] * normal[1] + out[2] * normal[2] > 0.0;
    for k in 1..corners.len() as i32 - 1 {
        if ccw {
            mesh.indices.extend([start, start + k + 1, start + k]);
        } else {
            mesh.indices.extend([start, start + k, start + k + 1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// A chunk goes once the cut is under its lowest faces, those under a flight of stairs on its first level, and not before.
    #[test]
    fn a_chunk_is_over_the_cut_from_under_its_stairs_rock() {
        let foot = Pos::new(8, CHUNK_SIZE, 8);
        let mut w = World::new(Pos::new(16, 2 * CHUNK_SIZE, 16));
        for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
            for y in 0..CHUNK_SIZE {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
        w.set_block(foot, terrier_sim::Block::step(BlockKind::Rock, Dir::PlusX));
        let chunk = World::chunk_of(foot);
        let lowest =
            (build_chunk(&w, chunk).levels.into_iter()).fold(f32::INFINITY, f32::min) as i32;
        assert_eq!(
            lowest,
            CHUNK_SIZE - UNDER_STAIRS,
            "the rock under the flight"
        );
        assert!(!is_over_cut(chunk, CHUNK_SIZE), "the cut goes through it");
        assert!(
            !is_over_cut(chunk, CHUNK_SIZE - 1),
            "its stairs' rock shows"
        );
        assert!(!is_over_cut(chunk, lowest), "the last of it shows");
        assert!(is_over_cut(chunk, lowest - 1));
        let ground = World::chunk_of(Pos::new(8, 0, 8));
        assert!(!is_over_cut(ground, 0), "the lowest chunk always shows");
    }

    /// The highest level drawn is the shown one, or the last of its tallest room, whose walls keep their chunk.
    #[test]
    fn the_cut_draws_up_to_the_top_of_its_tallest_room() {
        assert_eq!(highest_drawn(5, 1), 5, "no tall room: the shown level");
        assert_eq!(highest_drawn(5, 6), 10, "six levels, the shown one first");
        // The rock under a flight, the lowest of the second row of chunks, on the last level of a room, then just over it.
        let chunk = World::chunk_of(Pos::new(8, CHUNK_SIZE, 8));
        let level = CHUNK_SIZE - UNDER_STAIRS - 2;
        assert!(!is_over_cut(chunk, highest_drawn(level, 3)));
        assert!(is_over_cut(chunk, highest_drawn(level, 2)));
    }

    /// A step of the country over grass is green all over; over what someone dug, earth under a fringe.
    #[test]
    fn a_step_over_grass_is_green_and_a_pits_side_is_earth() {
        let step = |floor| {
            let mut w = World::new(Pos::new(16, 16, 16));
            w.set(Pos::new(3, 0, 3), BlockKind::Dirt);
            w.set(Pos::new(3, 1, 3), BlockKind::Grass);
            w.set(Pos::new(4, 0, 3), floor);
            let m = build_chunk(&w, World::chunk_of(Pos::new(3, 1, 3)));
            // The side towards +x of the grass block.
            (0..m.positions.len())
                .filter(|&i| m.normals[i] == [1.0, 0.0, 0.0] && m.levels[i] == 1.0)
                .map(|i| m.colors[i][3] == GRASS_ALPHA)
                .collect::<Vec<_>>()
        };
        assert_eq!(step(BlockKind::Grass), [true; 4]);
        let pit = step(BlockKind::Dirt);
        assert_eq!(pit.iter().filter(|&&green| green).count(), 4, "the fringe");
        assert_eq!(pit.len(), 8, "and the earth under it");
        // Over the mountain's own rock it is green too; once dug, or at the world's edge, earth.
        let sides = |undug: bool| {
            let mut w = World::new(Pos::new(16, 16, 16));
            w.set(Pos::new(15, 1, 3), BlockKind::Grass);
            w.set(Pos::new(14, 0, 3), BlockKind::Rock);
            let chunk = World::chunk_of(Pos::new(15, 1, 3));
            let m = build_chunk_over(&w, chunk, &|_, _| undug);
            let side = |x: f32| {
                (0..m.positions.len())
                    .filter(|&i| m.normals[i] == [x, 0.0, 0.0] && m.levels[i] == 1.0)
                    .count()
            };
            (side(-1.0), side(1.0))
        };
        assert_eq!(sides(true), (4, 8));
        assert_eq!(sides(false), (8, 8));
        // The earth under the turf of a step two blocks high: green too, unless dug on one side or the other.
        let mut w = World::new(Pos::new(16, 16, 16));
        w.set(Pos::new(5, 1, 3), BlockKind::Dirt);
        w.set(Pos::new(5, 2, 3), BlockKind::Grass);
        let (earth, front) = (Pos::new(5, 1, 3), Pos::new(4, 1, 3));
        assert!(is_bank(&w, earth, front, &|_, _| true));
        assert!(!is_bank(&w, earth, front, &|x, _| x == 5));
        assert!(!is_bank(&w, earth, front, &|x, _| x == 4));
        // A room under a hill: its column is as high as it was, its walls are earth all the same.
        w.set(Pos::new(4, 3, 3), BlockKind::Grass);
        assert!(!is_bank(&w, earth, front, &|_, _| true));
    }

    /// A raw wall under a roof stands out into its room in facets, never back into the block nor far;
    /// its top stays in its plane, two blocks of it meet without a gap, and a smooth one is flat.
    #[test]
    fn a_raw_wall_underground_is_rough_and_whole() {
        let mut world = World::new(Pos::new(8, 5, 8));
        for y in 0..4 {
            for z in 0..8 {
                for x in 0..8 {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        for z in 2..6 {
            for x in 2..6 {
                world.set(Pos::new(x, 1, z), BlockKind::Air);
            }
        }
        // The vertices of the wall x = 1, whose sides are in the plane x = 2, by block along z.
        let wall = |world: &World, z: i32| -> Vec<[f32; 3]> {
            let mesh = build_chunk(world, World::chunk_of(Pos::new(1, 1, z)));
            (mesh.positions.chunks(3).zip(mesh.normals.chunks(3)))
                .filter(|(_, n)| n[0][0] > 0.4)
                .flat_map(|(at, _)| at.to_vec())
                .filter(|p| (2.0..2.3).contains(&p[0]) && (1.0..=2.0).contains(&p[1]))
                .filter(|p| (z as f32..=z as f32 + 1.0).contains(&p[2]))
                .collect()
        };
        let edge = |points: &[[f32; 3]], z: f32| -> BTreeSet<[u32; 3]> {
            (points.iter().filter(|p| p[2] == z))
                .map(|p| p.map(f32::to_bits))
                .collect()
        };
        let (a, b) = (wall(&world, 3), wall(&world, 4));
        assert!(a.iter().any(|p| p[0] > 2.05), "it stands out");
        assert!(a.iter().filter(|p| p[1] == 2.0).all(|p| p[0] == 2.0));
        assert_eq!(edge(&a, 4.0), edge(&b, 4.0), "no gap between two blocks");
        assert_eq!(edge(&a, 4.0).len(), ROUGH_CELLS as usize + 1);
        // Flat at the room's corner, where the next wall begins.
        let corner = wall(&world, 2);
        assert!(corner.iter().filter(|p| p[2] == 2.0).all(|p| p[0] == 2.0));
        let smooth = terrier_sim::Block::smooth(BlockKind::Rock, None);
        world.set_block(Pos::new(1, 1, 3), smooth);
        assert!(!is_rough(&world, Pos::new(1, 1, 3), [1, 0, 0]));
        assert!(
            wall(&world, 4)
                .iter()
                .filter(|p| p[2] == 4.0)
                .all(|p| p[0] == 2.0)
        );
        // Open to the sky, a cliff is the block it was.
        let mut open = world.clone();
        open.set(Pos::new(2, 2, 4), BlockKind::Air);
        open.set(Pos::new(2, 3, 4), BlockKind::Air);
        assert!(is_rough(&world, Pos::new(1, 1, 4), [1, 0, 0]));
        assert!(!is_rough(&open, Pos::new(1, 1, 4), [1, 0, 0]));
    }

    /// Whatever is dug round them, two blocks side by side in a raw wall share their edge: where the floor before them
    /// ended under one of the two, the sky showed between them.
    #[test]
    fn raw_walls_meet_without_a_gap_over_any_ground() {
        let edge = |world: &World, p: Pos, z: i32| -> BTreeSet<[u32; 3]> {
            let mut mesh = MeshData::default();
            let &(n, u, v) = (FACES.iter()).find(|(n, _, _)| *n == [1, 0, 0]).unwrap();
            add_rough(&mut mesh, world, p, n, u, v);
            (mesh.positions.iter().filter(|at| at[2] == z as f32))
                .map(|at| at.map(f32::to_bits))
                .collect()
        };
        let (mut met, mut over_an_end) = (0, 0);
        for salt in 0..40 {
            let mut world = World::new(Pos::new(8, 8, 8));
            for y in 0..8 {
                for z in 0..8 {
                    for x in 0..8 {
                        let dug = y < 7 && rough_share([x, y, z, 0], salt) < 0.5;
                        let kind = match rough_share([x, y, z, 1], salt) < 0.8 {
                            _ if dug => BlockKind::Air,
                            true => BlockKind::Rock,
                            false => BlockKind::Dirt,
                        };
                        world.set(Pos::new(x, y, z), kind);
                    }
                }
            }
            for y in 1..7 {
                for z in 0..7 {
                    for x in 0..7 {
                        let (a, b) = (Pos::new(x, y, z), Pos::new(x, y, z + 1));
                        if !is_rough(&world, a, [1, 0, 0]) || !is_rough(&world, b, [1, 0, 0]) {
                            continue;
                        }
                        met += 1;
                        let floor = |p: Pos| world.is_full(p.offset(1, -1, 0));
                        over_an_end += i32::from(floor(a) != floor(b));
                        assert_eq!(edge(&world, a, z + 1), edge(&world, b, z + 1), "{a:?}");
                    }
                }
            }
        }
        assert!(met > 200 && over_an_end > 50, "{met} {over_an_end}");
    }

    /// A raw floor under a roof is uneven, never over its plane, its edges by the walls in it, and two
    /// blocks of it meet without a gap; a smooth one is one flat face the shader paves.
    #[test]
    fn a_raw_floor_underground_sinks_and_is_whole() {
        let mut world = World::new(Pos::new(8, 5, 8));
        for y in 0..4 {
            for z in 0..8 {
                for x in 0..8 {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        for z in 2..6 {
            for x in 2..6 {
                world.set(Pos::new(x, 2, z), BlockKind::Air);
            }
        }
        // The vertices of the tops at height 2 or just under, over x, z.
        let top = |world: &World, x: i32, z: i32| -> Vec<[f32; 3]> {
            let mesh = build_chunk(world, World::chunk_of(Pos::new(x, 1, z)));
            let over = |p: &[f32; 3]| {
                (x as f32..=x as f32 + 1.0).contains(&p[0])
                    && (z as f32..=z as f32 + 1.0).contains(&p[2])
                    && (2.0 - 2.0 * ROUGH_FLOOR..=2.0).contains(&p[1])
            };
            (mesh.positions.iter().zip(&mesh.normals))
                .filter(|(p, n)| n[1] > 0.9 && over(p))
                .map(|(p, _)| *p)
                .collect()
        };
        let edge = |points: &[[f32; 3]]| -> BTreeSet<[u32; 3]> {
            (points.iter().filter(|p| p[0] == 4.0))
                .map(|p| p.map(f32::to_bits))
                .collect()
        };
        let (a, b) = (top(&world, 3, 3), top(&world, 4, 3));
        assert!(a.iter().any(|p| p[1] < 1.98), "it sinks");
        assert_eq!(edge(&a), edge(&b), "no gap between two blocks");
        let corner = top(&world, 2, 2);
        assert!(
            corner
                .iter()
                .filter(|p| p[0] == 2.0 || p[2] == 2.0)
                .all(|p| p[1] == 2.0)
        );
        let floor = Pos::new(4, 1, 3);
        world.set_block(floor, world.block(floor).with_smooth_floor());
        assert!(
            top(&world, 3, 3)
                .iter()
                .filter(|p| p[0] == 4.0)
                .all(|p| p[1] == 2.0)
        );
        let mesh = build_chunk(&world, World::chunk_of(floor));
        assert_eq!(mesh.ramps.iter().filter(|&&k| k == SMOOTH).count(), 4);
    }

    /// A smooth wall's sides are told to the shader, its top is not; its torch hangs in the cell on its
    /// side, on its level, the flame where the light is (`FLAME_AT`).
    #[test]
    fn a_smooth_wall_is_dressed_and_its_torch_hangs_out_of_it() {
        let mut world = World::new(Pos::new(8, 4, 8));
        let p = Pos::new(3, 1, 3);
        world.set(p.down(), BlockKind::Rock);
        world.set(p, BlockKind::Rock);
        let raw = build_chunk(&world, World::chunk_of(p));
        assert!(!raw.ramps.contains(&SMOOTH));
        world.set_block(p, terrier_sim::Block::smooth(BlockKind::Rock, None));
        let smooth = build_chunk(&world, World::chunk_of(p));
        assert_eq!(raw.positions, smooth.positions, "the same cube");
        for (kind, normal) in smooth.ramps.iter().zip(&smooth.normals) {
            assert!(*kind != SMOOTH || normal[1] == 0.0);
        }
        assert_eq!(smooth.ramps.iter().filter(|&&k| k == SMOOTH).count(), 16);
        for side in Dir::ALL {
            world.set_block(p, terrier_sim::Block::smooth(BlockKind::Rock, Some(side)));
            let mesh = build_chunk(&world, World::chunk_of(p));
            let cell = side.step(p, 0);
            let mut flame = 0;
            for (at, kind) in mesh.positions.iter().zip(&mesh.ramps) {
                if ![TORCH, FLAME].contains(kind) {
                    continue;
                }
                let inside = |v: f32, c: i32| (c as f32..=c as f32 + 1.0).contains(&v);
                assert!(
                    inside(at[0], cell.x) && inside(at[1], cell.y) && inside(at[2], cell.z),
                    "{side:?}: {at:?}"
                );
                flame += usize::from(*kind == FLAME);
            }
            assert!(flame > 0, "{side:?}");
        }
    }
    fn world_with(blocks: &[Pos]) -> World {
        let mut w = World::new(Pos::new(16, 16, 16));
        for &p in blocks {
            w.set(p, BlockKind::Rock);
        }
        w
    }

    /// The ladder `ys` of rock ladder blocks against `wall` on a cube at (3, ys[0] - 1, 3), with
    /// `cubes` round it.
    fn ladder_world(ys: std::ops::RangeInclusive<i32>, wall: Dir, cubes: &[Pos]) -> World {
        let mut w = world_with(&[Pos::new(3, *ys.start() - 1, 3)]);
        for &p in cubes {
            w.set(p, BlockKind::Rock);
        }
        for y in ys {
            w.set_ladder(Pos::new(3, y, 3), BlockKind::Rock, wall);
        }
        w
    }

    /// The positions of `m`'s vertices tagged `level` in either colour of `wood` (lit, shaded).
    fn wood_at(m: &MeshData, wood: [f32; 3], level: i32) -> Vec<[f32; 3]> {
        let of = [wood, wood.map(|v| v * SIDE_SHADE)];
        (m.positions.iter().zip(&m.colors).zip(&m.levels))
            .filter(|((_, c), l)| **l == level as f32 && of.iter().any(|o| c[..3] == o[..]))
            .map(|((p, _), _)| *p)
            .collect()
    }

    #[test]
    fn a_ladder_has_two_rails_and_its_rungs_against_its_wall_and_sticks_out_over_its_top() {
        // Against its south side (z 4), whatever stands round it: its block's wall.
        let cubes = [Pos::new(4, 3, 3), Pos::new(4, 4, 3)];
        let w = ladder_world(3..=4, Dir::PlusZ, &cubes);
        let m = build_chunk(&w, World::chunk_of(Pos::new(3, 3, 3)));
        for y in [3, 4] {
            // Each rung's front and top; each rail's front, back and two sides.
            let (rungs, rails) = (wood_at(&m, RUNG_WOOD, y), wood_at(&m, LADDER_RAIL_WOOD, y));
            assert_eq!(rungs.len(), LADDER_RUNGS as usize * 8, "level {y}");
            assert_eq!(rails.len(), 2 * 4 * 4, "level {y}");
            for p in [rungs, rails].concat() {
                assert!(
                    p[2] >= 4.0 - LADDER_DEPTH - 1e-5 && p[2] <= 4.0,
                    "{p:?} off its wall"
                );
                assert!(p[0] > 3.0 && p[0] < 4.0 && p[1] >= y as f32 && p[1] <= y as f32 + 1.0);
            }
        }
        // Over the top block (4), the rails go on, on the level above (the way out), with tops.
        let above = wood_at(&m, LADDER_RAIL_WOOD, 5);
        assert_eq!(above.len(), 2 * 5 * 4);
        let high = above.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert_eq!(high, 5.0 + LADDER_ABOVE);
        assert!(wood_at(&m, RUNG_WOOD, 5).is_empty());
        // The cube under it, the two beside it (their faces into the shaft), and the ladder.
        let ladder = 2 * (LADDER_RUNGS as usize * 8 + 32) + 40;
        // One side of the cube under it is under the two beside it: a raw wall, in facets.
        let rough = (ROUGH_CELLS * ROUGH_CELLS) as usize * 2 * 3;
        assert_eq!(m.positions.len() - ladder, (6 + 5 + 5 - 1) * 4 + rough);
    }

    /// The level cut shows the ladder going up out of its level whole over the cut: the next
    /// level's ladder over a ladder block of the level, the rails' ends over its top; none over a
    /// level with no ladder block. The mouth (the open cell over its top) gets the contour on the
    /// floor beside it, where there is floor.
    #[test]
    fn the_cut_shows_a_ladder_going_up_out_of_its_level_and_outlines_its_mouth() {
        let mut w = ladder_world(3..=4, Dir::PlusX, &[]);
        // Floor round the mouth (3, 5, 3) but on its west side.
        for (x, z) in [(4, 3), (3, 2), (3, 4)] {
            w.set(Pos::new(x, 4, z), BlockKind::Rock);
        }
        let all = Area::whole(w.size());
        let at3 = build_ladder_exits(&w, 3, all);
        assert_eq!(wood_at(&at3, RUNG_WOOD, 3).len(), LADDER_RUNGS as usize * 8);
        let (lo, hi) = at3
            .positions
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p[1]), hi.max(p[1]))
            });
        assert_eq!((lo, hi), (4.0, 5.0), "the level over the cut at 3");
        let at4 = build_ladder_exits(&w, 4, all);
        let rails = wood_at(&at4, LADDER_RAIL_WOOD, 4);
        assert_eq!(rails.len(), 2 * 5 * 4, "the rails' ends over its top");
        assert!(
            rails
                .iter()
                .all(|p| p[1] >= 5.0 && p[1] <= 5.0 + LADDER_ABOVE)
        );
        let at5 = build_ladder_exits(&w, 5, all);
        assert!(
            at5.colors.iter().all(|c| c[3] == 0.0),
            "no wood over its mouth"
        );
        assert_eq!(
            at5.positions.len(),
            3 * 4,
            "a strip on each side with floor"
        );
        assert!(at5.positions.iter().all(|p| p[1] == 5.0 + RIM_LIFT));
        assert!(build_ladder_exits(&w, 2, all).positions.is_empty());
    }

    #[test]
    fn a_ladder_has_the_map_s_sign_past_its_wall_on_each_level_it_shows_on() {
        let w = ladder_world(2..=4, Dir::PlusX, &[]);
        let sign = |level| {
            let marks = ladder_marks(&w, level);
            assert!(marks.len() <= 1);
            marks.first().map(|m| {
                assert_eq!((m.cell, m.x, m.z), ((3, 3), 3.5 + LADDER_MARK_OUT, 3.5));
                m.sign
            })
        };
        let signs = [1, 2, 3, 4, 5, 6].map(sign);
        assert_eq!(
            signs,
            [None, Some('↑'), Some('↕'), Some('↕'), Some('↓'), None]
        );
        assert!(ladder_marks(&w, 0).is_empty() && ladder_marks(&w, 16).is_empty());
    }

    #[test]
    fn a_ladder_shaft_gets_the_contour_an_open_cell_gets() {
        // The level's cubes round the cell (3, 3, 3): a ladder there, or air.
        let ring: Vec<Pos> = (2..=4)
            .flat_map(|x| (2..=4).map(move |z| Pos::new(x, 3, z)))
            .filter(|p| (p.x, p.z) != (3, 3))
            .collect();
        let rims = |m: &MeshData| m.colors.iter().filter(|c| c[3] == 0.0).count();
        let ladder = build_caps(
            &ladder_world(3..=3, Dir::PlusX, &ring),
            3,
            Area::whole(Pos::new(16, 16, 16)),
            &Hills::of(&ladder_world(3..=3, Dir::PlusX, &ring), 3),
        );
        let air = build_caps(
            &world_with(&ring),
            3,
            Area::whole(Pos::new(16, 16, 16)),
            &Hills::of(&world_with(&ring), 3),
        );
        assert!(rims(&air) > 0);
        assert_eq!(rims(&ladder), rims(&air));
    }

    #[test]
    fn lone_block_has_six_faces_minus_hidden_ones() {
        let w = world_with(&[Pos::new(3, 3, 3)]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(3, 3, 3)));
        assert_eq!(m.positions.len(), 6 * 4);
        assert_eq!(m.indices.len(), 6 * 6);

        let w = world_with(&[Pos::new(3, 3, 3), Pos::new(4, 3, 3)]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(3, 3, 3)));
        assert_eq!(m.positions.len(), 10 * 4, "the shared face pair is culled");
    }

    /// The turf comes over the edge of bare ground beside it, under the open sky only and not on a smooth
    /// floor, and stays on that ground's block.
    #[test]
    fn turf_grows_over_the_edge_of_bare_ground() {
        let p = Pos::new(3, 3, 3);
        let border = |w: &World| -> Vec<[f32; 3]> {
            let m = build_chunk(w, World::chunk_of(p));
            (0..m.positions.len())
                .filter(|&k| m.ramps[k] == OVERGROWN)
                .map(|k| m.positions[k])
                .collect()
        };
        let mut w = world_with(&[]);
        w.set(p, BlockKind::Dirt);
        assert!(border(&w).is_empty(), "no turf beside it");
        w.set(p.offset(1, 0, 0), BlockKind::Grass);
        let at = border(&w);
        assert!(!at.is_empty());
        let most = EDGE_TURF[1] + EDGE_BLADE[1];
        for [x, y, z] in at {
            assert!((4.0 - most..=4.0 + EDGE_BACK).contains(&x), "x {x}");
            assert!((3.0..=4.0).contains(&z) && y > 4.0, "y {y}, z {z}");
        }
        w.set(p.offset(0, 4, 0), BlockKind::Rock);
        assert!(border(&w).is_empty(), "under a roof");
    }

    /// A grass block's sides are earth under a green edge along the top, none where a block lies
    /// on it; its caps are earth's; a ramp of grass keeps its green sides.
    #[test]
    fn under_its_turf_a_grass_block_is_earth() {
        let p = Pos::new(3, 3, 3);
        let colors = |w: &World| {
            let m = build_chunk(w, World::chunk_of(p));
            let mut seen: Vec<([f32; 2], bool)> = (face_spans(&m).into_iter())
                .filter(|&(k, _)| m.normals[k][1] == 0.0 && m.levels[k] == 3.0)
                .map(|(k, len)| {
                    let ys = m.positions[k..k + len].iter().map(|q| q[1]);
                    let c = m.colors[k];
                    let span = [
                        ys.clone().fold(f32::MAX, f32::min),
                        ys.fold(f32::MIN, f32::max),
                    ];
                    (span, c[1] > c[0])
                })
                .collect();
            seen.sort_by(|a, b| a.partial_cmp(b).unwrap());
            seen.dedup();
            seen
        };
        let mut w = world_with(&[]);
        w.set(p, BlockKind::Grass);
        let split = 3.0 + (1.0 - TURF);
        assert_eq!(colors(&w), [([3.0, split], false), ([split, 4.0], true)]);
        w.set(Pos::new(2, 2, 3), BlockKind::Grass); // the meadow it stands on
        let caps = build_caps(&w, 3, Area::whole(w.size()), &Hills::of(&w, 3));
        assert_eq!(
            caps.colors[0][..3],
            CAP_TURF,
            "nothing over it: a hill's top"
        );
        w.set(p.up(), BlockKind::Dirt);
        let caps = build_caps(&w, 3, Area::whole(w.size()), &Hills::of(&w, 3));
        assert_eq!(caps.colors[0][..3], cap_color(BlockKind::Dirt));
        assert_eq!(colors(&w), [([3.0, 4.0], false)]);
        w.set(p.up(), BlockKind::Air);
        w.set(p.down(), BlockKind::Dirt);
        w.set_ramp(p, BlockKind::Grass, Dir::PlusX);
        assert_eq!(colors(&w), [([3.0, 4.0], true)]);
        // A cube's side over a ramp beside it: grass too.
        w.set(p, BlockKind::Grass);
        w.set(p.offset(1, -1, 0), BlockKind::Dirt);
        w.set_ramp(p.offset(1, 0, 0), BlockKind::Grass, Dir::PlusZ);
        assert!(colors(&w).contains(&([3.0, 4.0], true)));
    }

    #[test]
    fn bottom_layer_has_no_bottom_faces_and_faces_point_outward() {
        let w = world_with(&[Pos::new(0, 0, 0)]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        assert_eq!(m.positions.len(), 5 * 4);
        for tri in m.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| m.positions[tri[i] as usize]);
            let e1: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let e2: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let n = m.normals[tri[0] as usize];
            let dot: f32 = (0..3).map(|i| cross[i] * n[i]).sum();
            assert!(dot < 0.0, "clockwise seen from outside");
        }
    }

    #[test]
    fn occluded_corners_are_darker() {
        // A floor with a wall block: the floor's top vertices touching the wall get darker.
        let mut blocks: Vec<Pos> = (0..4)
            .flat_map(|x| (0..4).map(move |z| Pos::new(x, 0, z)))
            .collect();
        blocks.push(Pos::new(1, 1, 1));
        let w = world_with(&blocks);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        let top_light: Vec<f32> = m
            .normals
            .iter()
            .zip(&m.colors)
            .filter(|(n, _)| n[1] == 1.0)
            .map(|(_, c)| c[0])
            .collect();
        let max = top_light.iter().cloned().fold(0.0, f32::max);
        let min = top_light.iter().cloned().fold(1.0, f32::min);
        assert!(
            min < max * 0.8,
            "some top corners are occluded ({min} vs {max})"
        );
    }

    /// Rock floor at y = 0 over x, z in 0..8, plus a ramp of grass at (3, 1, 3) rising to +x.
    fn ramp_on_floor(extra: &[(Pos, Option<Dir>)]) -> World {
        let mut w = world_with(
            &(0..8)
                .flat_map(|x| (0..8).map(move |z| Pos::new(x, 0, z)))
                .collect::<Vec<_>>(),
        );
        w.set_ramp(Pos::new(3, 1, 3), BlockKind::Grass, Dir::PlusX);
        for &(p, ramp) in extra {
            match ramp {
                Some(d) => w.set_ramp(p, BlockKind::Grass, d),
                None => w.set(p, BlockKind::Rock),
            }
        }
        w
    }

    /// The vertices of every face whose normal is `n`: 4 for a square (two triangles over four
    /// consecutive vertices), 3 for a triangle.
    fn faces_with_normal(m: &MeshData, n: [f32; 3]) -> Vec<Vec<[f32; 3]>> {
        face_spans(m)
            .into_iter()
            .filter(|&(first, _)| m.normals[first] == n)
            .map(|(first, len)| m.positions[first..first + len].to_vec())
            .collect()
    }

    /// Every face as (first vertex, vertex count).
    fn face_spans(m: &MeshData) -> Vec<(usize, usize)> {
        let tris: Vec<&[i32]> = m.indices.chunks(3).collect();
        let mut faces = Vec::new();
        let mut j = 0;
        while j < tris.len() {
            let pair: Vec<i32> = tris[j]
                .iter()
                .chain(tris.get(j + 1).copied().unwrap_or(&[]))
                .copied()
                .collect();
            let low = *pair.iter().min().unwrap();
            let quad = pair.len() == 6 && pair.iter().all(|&k| (low..low + 4).contains(&k));
            let base = if quad {
                low
            } else {
                *tris[j].iter().min().unwrap()
            };
            faces.push((base as usize, if quad { 4 } else { 3 }));
            j += if quad { 2 } else { 1 };
        }
        faces
    }

    fn top_corner_light(m: &MeshData, normal: [f32; 3], corner: [f32; 3]) -> f32 {
        m.positions
            .iter()
            .zip(&m.normals)
            .zip(&m.colors)
            .find(|((p, n), _)| **p == corner && **n == normal)
            .map(|(_, c)| c[0])
            .expect("a vertex there")
    }

    fn slope_normal() -> [f32; 3] {
        let k = std::f32::consts::FRAC_1_SQRT_2;
        [-k, k, 0.0]
    }

    #[test]
    fn a_ramp_is_a_wedge_with_triangle_sides_and_a_slope() {
        let w = ramp_on_floor(&[]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        let slope = faces_with_normal(&m, slope_normal());
        assert_eq!(slope.len(), 1);
        let mut ys: Vec<(f32, f32)> = slope[0].iter().map(|p| (p[0], p[1])).collect();
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(
            ys,
            vec![(3.0, 1.0), (3.0, 1.0), (4.0, 2.0), (4.0, 2.0)],
            "foot low, top high"
        );
        let high = faces_with_normal(&m, [1.0, 0.0, 0.0]);
        assert!(
            high.iter()
                .any(|f| f.len() == 4 && f.iter().all(|p| p[0] == 4.0 && p[1] >= 1.0))
        );
        for n in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
            let sides: Vec<_> = faces_with_normal(&m, n)
                .into_iter()
                .filter(|f| f.iter().all(|p| p[1] >= 1.0))
                .collect();
            assert_eq!(sides.len(), 1, "one side triangle facing {n:?}");
            assert_eq!(sides[0].len(), 3);
            assert!(sides[0].contains(&[4.0, 2.0, if n[2] > 0.0 { 4.0 } else { 3.0 }]));
        }
        // No face on its low side, and the floor's top under it is hidden.
        assert!(
            faces_with_normal(&m, [-1.0, 0.0, 0.0])
                .iter()
                .all(|f| f.iter().all(|p| p[1] < 1.0 || p[0] == 0.0))
        );
        assert!(
            !faces_with_normal(&m, [0.0, 1.0, 0.0])
                .iter()
                .any(|f| f.contains(&[3.0, 1.0, 3.0]) && f.contains(&[4.0, 1.0, 4.0]))
        );
    }

    #[test]
    fn a_ramp_is_lighter_at_its_high_end_on_every_face() {
        // Open on all sides, so AO is the same at both ends and only the grade differs.
        let w = ramp_on_floor(&[]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        let low = top_corner_light(&m, slope_normal(), [3.0, 1.0, 3.0]);
        let high = top_corner_light(&m, slope_normal(), [4.0, 2.0, 3.0]);
        assert!(high > low * 1.3, "slope: low {low}, high {high}");
        // Its sides too, but on grass (`FLANK`).
        let mut w = w;
        w.set_ramp(Pos::new(3, 1, 3), BlockKind::Rock, Dir::PlusX);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        for n in [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
            let z = if n[2] > 0.0 { 4.0 } else { 3.0 };
            let low = top_corner_light(&m, n, [3.0, 1.0, z]);
            let high = top_corner_light(&m, n, [4.0, 1.0, z]);
            assert!(high > low * 1.3, "side {n:?}: low {low}, high {high}");
        }
    }

    #[test]
    fn ramps_hide_and_are_hidden_where_they_touch_fully() {
        // A cube at its high side, a ramp beside it facing the same way, a cube on its other side.
        let w = ramp_on_floor(&[
            (Pos::new(4, 1, 3), None),
            (Pos::new(3, 1, 4), Some(Dir::PlusX)),
            (Pos::new(3, 1, 2), None),
        ]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        let touches = |f: &Vec<[f32; 3]>, axis: usize, at: f32| {
            f.iter().all(|p| p[axis] == at) && f.iter().all(|p| p[1] >= 1.0)
        };
        // High side against the cube: neither face drawn.
        assert!(
            !faces_with_normal(&m, [1.0, 0.0, 0.0])
                .iter()
                .any(|f| touches(f, 0, 4.0) && f.iter().all(|p| p[2] >= 3.0 && p[2] <= 4.0))
        );
        assert!(
            !faces_with_normal(&m, [-1.0, 0.0, 0.0])
                .iter()
                .any(|f| touches(f, 0, 4.0) && f.iter().all(|p| p[2] >= 3.0 && p[2] <= 4.0))
        );
        // Between the two ramps: matching triangles, both culled.
        assert!(
            !faces_with_normal(&m, [0.0, 0.0, 1.0])
                .iter()
                .any(|f| touches(f, 2, 4.0) && f.iter().all(|p| p[0] >= 3.0 && p[0] <= 4.0))
        );
        assert!(
            !faces_with_normal(&m, [0.0, 0.0, -1.0])
                .iter()
                .any(|f| touches(f, 2, 4.0) && f.iter().all(|p| p[0] >= 3.0 && p[0] <= 4.0))
        );
        // Against the cube on its side: the ramp's triangle is hidden, the cube's square is not.
        assert!(
            !faces_with_normal(&m, [0.0, 0.0, -1.0])
                .iter()
                .any(|f| f.len() == 3 && touches(f, 2, 3.0))
        );
        assert!(
            faces_with_normal(&m, [0.0, 0.0, 1.0])
                .iter()
                .any(|f| f.len() == 4
                    && touches(f, 2, 3.0)
                    && f.iter().all(|p| p[0] >= 3.0 && p[0] <= 4.0))
        );
    }

    #[test]
    fn every_face_of_a_ramp_winds_outward() {
        for d in Dir::ALL {
            let mut w = world_with(
                &(0..8)
                    .flat_map(|x| (0..8).map(move |z| Pos::new(x, 0, z)))
                    .collect::<Vec<_>>(),
            );
            w.set_ramp(Pos::new(3, 1, 3), BlockKind::Dirt, d);
            let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
            for tri in m.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| m.positions[tri[i] as usize]);
                let e1: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
                let e2: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
                let cross = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let n = m.normals[tri[0] as usize];
                let dot: f32 = (0..3).map(|i| cross[i] * n[i]).sum();
                assert!(dot < 0.0, "{d:?}: clockwise seen from outside");
            }
        }
    }

    /// The hover and order wedge: clockwise from outside, inside the block grown by the margin and
    /// under its top; cut flat at a lower top, gone when that is under the block.
    #[test]
    fn a_ramp_wedge_winds_outward_and_stops_at_its_top() {
        let (p, m) = (Pos::new(3, 5, 3), 0.02);
        for d in Dir::ALL {
            for top in [6.0 + m, 5.43] {
                let (positions, normals) = ramp_wedge(p, d, m, top);
                assert!(!positions.is_empty() && positions.len() % 3 == 0);
                for (tri, n) in positions.chunks(3).zip(normals.chunks(3)) {
                    let e1: [f32; 3] = std::array::from_fn(|i| tri[1][i] - tri[0][i]);
                    let e2: [f32; 3] = std::array::from_fn(|i| tri[2][i] - tri[0][i]);
                    let cross = [
                        e1[1] * e2[2] - e1[2] * e2[1],
                        e1[2] * e2[0] - e1[0] * e2[2],
                        e1[0] * e2[1] - e1[1] * e2[0],
                    ];
                    let dot: f32 = (0..3).map(|i| cross[i] * n[0][i]).sum();
                    assert!(dot < 0.0, "{d:?}: clockwise seen from outside");
                }
                for v in &positions {
                    let lo = [3.0 - m, 5.0 - m, 3.0 - m];
                    let hi = [4.0 + m, top, 4.0 + m];
                    assert!((0..3).all(|i| v[i] >= lo[i] - 1e-5 && v[i] <= hi[i] + 1e-5));
                }
            }
            assert!(ramp_wedge(p, d, m, 4.9).0.is_empty());
        }
    }

    #[test]
    fn slope_corners_are_shaded_by_walls_beside_them_not_by_ramps() {
        // Left: a wall beside the ramp's foot. Right: the same ramp next to another ramp.
        let walled = ramp_on_floor(&[(Pos::new(3, 1, 4), None)]);
        let beside = ramp_on_floor(&[(Pos::new(3, 1, 4), Some(Dir::PlusX))]);
        let light = |w: &World| {
            top_corner_light(
                &build_chunk(w, World::chunk_of(Pos::new(0, 0, 0))),
                slope_normal(),
                [3.0, 1.0, 4.0],
            )
        };
        let open = light(&ramp_on_floor(&[]));
        assert!(
            light(&walled) < open * 0.9,
            "a wall darkens the foot corner"
        );
        assert!(
            (light(&beside) - open).abs() < 1e-6,
            "a ramp beside it does not"
        );
    }

    #[test]
    fn ao_strength_048_gives_the_former_levels() {
        // The brightness table the mesher had before AO_STRENGTH, bit for bit.
        for (free, level) in [0.52, 0.68, 0.84, 1.0].into_iter().enumerate() {
            assert_eq!(ao_light(free as f32, 0.48), level, "{free} free neighbours");
        }
        for free in 0..=3 {
            assert_eq!(ao_light(free as f32, 0.0), 1.0, "strength 0 turns AO off");
        }
    }

    /// A 6 x 6 rock floor at y = 0, plus `extra` rock blocks.
    fn floor_with(extra: &[Pos]) -> World {
        let mut blocks: Vec<Pos> = (0..6)
            .flat_map(|x| (0..6).map(move |z| Pos::new(x, 0, z)))
            .collect();
        blocks.extend_from_slice(extra);
        world_with(&blocks)
    }

    /// The first vertex of the square face of block `p` facing `n`. Panics if it is not drawn.
    fn face_first(m: &MeshData, p: Pos, n: [i32; 3]) -> usize {
        let normal = n.map(|c| c as f32);
        let centre: [f32; 3] =
            std::array::from_fn(|i| [p.x, p.y, p.z][i] as f32 + 0.5 + 0.5 * normal[i]);
        face_spans(m)
            .into_iter()
            .find(|&(first, len)| {
                let sum = m.positions[first..first + len]
                    .iter()
                    .fold([0.0; 3], |s, q| std::array::from_fn(|i| s[i] + q[i]));
                len == 4 && m.normals[first] == normal && sum.map(|s| s / 4.0) == centre
            })
            .unwrap_or_else(|| panic!("no face of {p:?} facing {n:?}"))
            .0
    }

    /// The square face of block `p` facing `n`, as drawn: each corner with its brightness (red
    /// channel).
    fn face(m: &MeshData, p: Pos, n: [i32; 3]) -> Vec<([f32; 3], f32)> {
        let first = face_first(m, p, n);
        (first..first + 4)
            .map(|k| (m.positions[k], m.colors[k][0]))
            .collect()
    }

    /// Asserts each `(corner, free neighbours)` of the face of rock block `p` facing `n` has the
    /// brightness of its block colour, jitter, side shade and that much AO.
    fn assert_face_ao(w: &World, p: Pos, n: [i32; 3], corners: &[([i32; 3], usize)]) {
        let m = build_chunk(w, World::chunk_of(p));
        let drawn = face(&m, p, n);
        let top = n[1] == 1;
        for &(corner, free) in corners {
            let at = corner.map(|c| c as f32);
            let got = drawn
                .iter()
                .find(|(q, _)| *q == at)
                .unwrap_or_else(|| panic!("{corner:?} is not a corner of {p:?} facing {n:?}"))
                .1;
            let shade = jitter(p) * if top { 1.0 } else { SIDE_SHADE };
            let want =
                block_color(BlockKind::Rock, top)[0] * (ao_light(free as f32, AO_STRENGTH) * shade);
            assert!(
                (got - want).abs() < 1e-6,
                "{p:?} facing {n:?}, corner {corner:?}: {got}, expected {free} free ({want})"
            );
        }
    }

    #[test]
    fn ao_open_floor_is_not_darkened() {
        let w = floor_with(&[]);
        let corners = [[2, 1, 2], [3, 1, 2], [3, 1, 3], [2, 1, 3]].map(|c| (c, 3));
        assert_face_ao(&w, Pos::new(2, 0, 2), [0, 1, 0], &corners);
    }

    #[test]
    fn ao_inner_corner_is_darkest_where_two_walls_meet() {
        // Walls along x = 3 and z = 3 on the floor: the floor cell (2, 0, 2) is in their corner.
        let walls: Vec<Pos> = (0..6)
            .map(|i| Pos::new(3, 1, i))
            .chain((0..3).map(|i| Pos::new(i, 1, 3)))
            .collect();
        let w = floor_with(&walls);
        let p = Pos::new(2, 0, 2);
        assert_face_ao(
            &w,
            p,
            [0, 1, 0],
            &[
                ([3, 1, 3], 0), // both walls: fully dark, whatever the diagonal
                ([3, 1, 2], 1), // along the x wall: one side and the diagonal
                ([2, 1, 3], 1), // along the z wall
                ([2, 1, 2], 3), // away from both
            ],
        );
        // The quad is split along the diagonal from the open corner to the dark one, so the
        // gradient stays symmetric.
        let m = build_chunk(&w, World::chunk_of(p));
        let first = face_first(&m, p, [0, 1, 0]);
        let at = |k: i32| m.positions[k as usize];
        let tris: Vec<[[f32; 3]; 3]> = m
            .indices
            .chunks(3)
            .filter(|t| {
                t.iter()
                    .all(|&k| (first..first + 4).contains(&(k as usize)))
            })
            .map(|t| [at(t[0]), at(t[1]), at(t[2])])
            .collect();
        assert_eq!(tris.len(), 2);
        for corner in [[2.0, 1.0, 2.0], [3.0, 1.0, 3.0]] {
            assert!(
                tris.iter().all(|t| t.contains(&corner)),
                "{corner:?} on both triangles"
            );
        }
    }

    #[test]
    fn ao_under_an_overhang() {
        // A two-block cliff at x = 3 with an overhang at (2, 2, 2) over the cell (2, 1, 2).
        let cliff = [Pos::new(3, 1, 2), Pos::new(3, 2, 2)];
        let overhang = Pos::new(2, 2, 2);
        let mut w = floor_with(&[cliff[0], cliff[1], overhang]);
        // The cliff's face under the overhang: dark at the top (the overhang), darker at the
        // bottom (the floor and its diagonal).
        // Smooth, its side is flat, and so is the floor under the overhang.
        let floor = Pos::new(2, 0, 2);
        w.set_block(floor, w.block(floor).with_smooth_floor());
        w.set_block(
            Pos::new(3, 1, 2),
            terrier_sim::Block::smooth(BlockKind::Rock, None),
        );
        assert_face_ao(
            &w,
            cliff[0],
            [-1, 0, 0],
            &[
                ([3, 2, 2], 2),
                ([3, 2, 3], 2),
                ([3, 1, 2], 1),
                ([3, 1, 3], 1),
            ],
        );
        // The overhang's underside: darker along the cliff.
        assert_face_ao(
            &w,
            overhang,
            [0, -1, 0],
            &[
                ([3, 2, 2], 2),
                ([3, 2, 3], 2),
                ([2, 2, 2], 3),
                ([2, 2, 3], 3),
            ],
        );
        // The floor under it: darker along the cliff only. AO looks at the layer in front of a
        // face, so a block two levels up does not darken the floor.
        assert_face_ao(
            &w,
            Pos::new(2, 0, 2),
            [0, 1, 0],
            &[
                ([3, 1, 2], 2),
                ([3, 1, 3], 2),
                ([2, 1, 2], 3),
                ([2, 1, 3], 3),
            ],
        );
    }

    #[test]
    fn ao_next_to_a_ramp_comes_from_its_high_side_only() {
        // A grass ramp at (3, 1, 3) rising to +x: full height along x = 4, nothing at x = 3.
        let w = ramp_on_floor(&[]);
        // Past its high side: darker against it.
        assert_face_ao(
            &w,
            Pos::new(4, 0, 3),
            [0, 1, 0],
            &[
                ([4, 1, 3], 2),
                ([4, 1, 4], 2),
                ([5, 1, 3], 3),
                ([5, 1, 4], 3),
            ],
        );
        // Before its foot: open.
        assert_face_ao(
            &w,
            Pos::new(2, 0, 3),
            [0, 1, 0],
            &[([3, 1, 3], 3), ([3, 1, 4], 3)],
        );
        // Beside it: darker at the high end only.
        assert_face_ao(
            &w,
            Pos::new(3, 0, 2),
            [0, 1, 0],
            &[([4, 1, 3], 2), ([3, 1, 3], 3)],
        );
    }

    #[test]
    fn every_vertex_knows_its_block_level() {
        let w = ramp_on_floor(&[(Pos::new(5, 1, 5), None), (Pos::new(5, 2, 5), None)]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(0, 0, 0)));
        assert_eq!(m.levels.len(), m.positions.len());
        for tri in m.indices.chunks(3) {
            let level = m.levels[tri[0] as usize];
            assert!(
                tri.iter().all(|&k| m.levels[k as usize] == level),
                "one level per face"
            );
            // A face of block y spans heights y to y + 1, but for the turf laid on its top.
            for &k in tri {
                let h = m.positions[k as usize][1];
                assert!(
                    (level..=level + 1.0 + 2.0 * EDGE_LIFT[0]).contains(&h),
                    "vertex at {h}, level {level}"
                );
            }
        }
        for level in [0.0, 1.0, 2.0] {
            assert!(m.levels.contains(&level));
        }
    }

    /// The caps at `level` (not their contour) as (corner min, corner max, colour), sorted.
    fn caps(w: &World, level: i32) -> Vec<([f32; 3], [f32; 3], [f32; 4])> {
        caps_of(&caps_apart(
            w,
            level,
            Area::whole(w.size()),
            &Hills::of(w, level),
        ))
    }

    /// `build_caps` with four vertices of its own for each quad, as `push_flat` makes them.
    fn caps_apart(world: &World, level: i32, area: Area, hills: &Hills) -> MeshData {
        let m = build_caps(world, level, area, hills);
        let mut apart = MeshData::default();
        for quad in m.indices.chunks(6) {
            let start = apart.positions.len() as i32;
            let cap = m.colors[quad[0] as usize][3] > 0.5;
            let first = *quad.iter().min().expect("six corners");
            let four = if cap {
                [quad[0], quad[2], quad[1], quad[4]]
            } else {
                [0, 1, 2, 3].map(|k| first + k)
            };
            for i in four.map(|i| i as usize) {
                apart.positions.push(m.positions[i]);
                apart.normals.push(m.normals[i]);
                apart.colors.push(m.colors[i]);
                apart.levels.push(m.levels[i]);
                apart.ramps.push(m.ramps[i]);
            }
            let place = |i: &i32| four.iter().position(|k| k == i).expect("of the four") as i32;
            (apart.indices).extend(quad.iter().map(|i| start + place(i)));
        }
        apart
    }

    #[test]
    fn caps_share_their_corners_within_a_colour() {
        // Rock 16 by 16, a block of earth in the middle, a cell open in a corner of the area.
        let area = Area::whole(Pos::new(16, 16, 16));
        let mut w = world_with(&[]);
        for (x, z) in area.columns() {
            w.set(Pos::new(x, 1, z), BlockKind::Rock);
        }
        let whole = build_caps(&w, 1, area, &Hills::default());
        assert_eq!(
            (whole.positions.len(), whole.indices.len()),
            (17 * 17, 6 * 256)
        );
        w.set(Pos::new(8, 1, 8), BlockKind::Dirt);
        let m = caps_apart(&w, 1, area, &Hills::default());
        let of = |kind| cap_color(kind).map(|c| c.to_bits());
        for (quad, colors) in m.positions.chunks(4).zip(m.colors.chunks(4)) {
            let [x, _, z] = quad[0];
            assert_eq!(quad[2], [x + 1.0, quad[0][1], z + 1.0], "a cell each");
            let earth = (x, z) == (8.0, 8.0);
            let kind = if earth {
                BlockKind::Dirt
            } else {
                BlockKind::Rock
            };
            assert!(
                (colors.iter()).all(|c| [c[0], c[1], c[2]].map(f32::to_bits) == of(kind)),
                "{x} {z}"
            );
        }
        assert_eq!(m.positions.len(), 4 * 256);
    }

    fn caps_of(m: &MeshData) -> Vec<([f32; 3], [f32; 3], [f32; 4])> {
        assert_eq!(m.positions.len(), m.levels.len());
        let mut out: Vec<_> = (0..m.positions.len() / 4)
            .map(|q| {
                let quad = &m.positions[4 * q..4 * q + 4];
                assert!(
                    m.normals[4 * q..4 * q + 4]
                        .iter()
                        .all(|n| *n == [0.0, 1.0, 0.0])
                );
                let lo =
                    std::array::from_fn(|i| quad.iter().map(|p| p[i]).fold(f32::MAX, f32::min));
                let hi =
                    std::array::from_fn(|i| quad.iter().map(|p| p[i]).fold(f32::MIN, f32::max));
                (lo, hi, m.colors[4 * q])
            })
            .collect();
        out.retain(|q| q.2[3] == 1.0);
        out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        out
    }

    #[test]
    fn caps_cover_the_blocks_cut_by_the_level_and_face_up() {
        // A 3 x 3 rock mass two high on a floor, a one-block room cut out of its middle at
        // level 1, a lone block on the floor elsewhere, and a ramp at level 1.
        let mut blocks: Vec<Pos> = (0..8)
            .flat_map(|x| (0..8).map(move |z| Pos::new(x, 0, z)))
            .collect();
        for x in 0..3 {
            for z in 0..3 {
                blocks.extend([Pos::new(x, 1, z), Pos::new(x, 2, z)]);
            }
        }
        blocks.push(Pos::new(6, 1, 6));
        let mut w = world_with(&blocks);
        w.set(Pos::new(1, 1, 1), BlockKind::Air);
        w.set_ramp(Pos::new(4, 1, 6), BlockKind::Rock, Dir::PlusX);
        let at = |c: &[([f32; 3], [f32; 3], [f32; 4])], x: f32, z: f32| {
            c.iter()
                .find(|q| q.0[0] <= x && x <= q.1[0] && q.0[2] <= z && z <= q.1[2])
                .copied()
        };
        let level1 = caps(&w, 1);
        // Eight blocks of the mass (the room is open), the lone block; not the level's own ramp.
        assert_eq!(level1.len(), 9);
        assert!(
            level1
                .iter()
                .all(|q| q.0[1] == 1.0 + CUT_HEIGHT && q.1[1] == 1.0 + CUT_HEIGHT)
        );
        assert!(at(&level1, 1.5, 1.5).is_none(), "no cap over the room");
        assert!(
            at(&level1, 4.9, 6.5).is_none() && at(&level1, 4.2, 6.5).is_none(),
            "the level's ramp stands whole: no cap"
        );
        // Level 2: the mass's top layer, all of it cut.
        assert_eq!(caps(&w, 2).len(), 9);
        // Nothing to cut above the world or on an empty level.
        assert!(caps(&w, 3).is_empty() && caps(&w, 16).is_empty() && caps(&w, -1).is_empty());
        // Caps wind clockwise seen from above, like every face of the chunk meshes.
        let m = caps_apart(&w, 1, Area::whole(w.size()), &Hills::of(&w, 1));
        for tri in m.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| m.positions[tri[i] as usize]);
            let cross_y = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
            assert!(cross_y < 0.0, "clockwise from above");
        }
    }

    /// Rough cost of the per-dig rebuild, mesh data only (Godot upload not included).
    /// `cargo test --release -p terrier-gd -- --ignored --nocapture`
    #[test]
    #[ignore = "timing, run on demand"]
    fn chunk_rebuild_timing() {
        let sim = terrier_sim::Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let world = sim.world();
        let chunks = world.all_chunks();
        let start = std::time::Instant::now();
        let rounds = 20;
        let mut faces = 0;
        for _ in 0..rounds {
            for &c in &chunks {
                faces += build_chunk(world, c).indices.len() / 6;
            }
        }
        let per_chunk = start.elapsed() / (rounds * chunks.len()) as u32;
        println!(
            "{} chunks, {} faces, {:?} per chunk on average",
            chunks.len(),
            faces / rounds,
            per_chunk
        );
        // A level change in the 3D cutaway rebuilds the caps only.
        let start = std::time::Instant::now();
        let mut caps = 0;
        for _ in 0..rounds {
            for level in 0..world.size().y {
                caps += build_caps(
                    world,
                    level,
                    Area::whole(world.size()),
                    &Hills::of(world, level),
                )
                .indices
                .len()
                    / 6;
            }
        }
        println!(
            "caps: {} quads over {} levels, {:?} per level change on average",
            caps / rounds,
            world.size().y,
            start.elapsed() / (rounds * world.size().y as usize) as u32
        );
        // It also finds the deep openings to mark.
        let start = std::time::Instant::now();
        let mut marks = 0;
        for _ in 0..rounds {
            for level in 0..world.size().y {
                marks += deep_openings(world, level).len();
            }
        }
        println!(
            "deep openings: {} over {} levels, {:?} per level change on average",
            marks / rounds,
            world.size().y,
            start.elapsed() / (rounds * world.size().y as usize) as u32
        );
    }

    /// Against the world's size (`--world`, seed 42): every chunk's mesh, as a new game builds
    /// them all, and a level change (the caps, the deep openings, the outline of the
    /// dug-out space over the level), on the dwarves' level.
    #[test]
    #[ignore = "timing, run on demand"]
    fn world_size_mesh_timing() {
        for side in [48, 96, 128, 192, 256] {
            let size = Pos::new(side, terrier_sim::worldgen::DEFAULT_SIZE.y, side);
            let sim = terrier_sim::Sim::with_size(42, size, 3, true);
            let (world, level) = (sim.world(), sim.dwarves()[0].pos.y);
            let chunks = world.all_chunks();
            let start = std::time::Instant::now();
            let faces: usize = (chunks.iter())
                .map(|&c| build_chunk(world, c).indices.len() / 6)
                .sum();
            let all = start.elapsed();
            let rounds = 10;
            let start = std::time::Instant::now();
            for _ in 0..rounds {
                std::hint::black_box(build_caps(
                    world,
                    level,
                    Area::whole(world.size()),
                    &Hills::of(world, level),
                ));
                std::hint::black_box(deep_openings(world, level));
                let open = |x, z| crate::slice::open_above(world, sim.known(), level, x, z);
                std::hint::black_box(build_open_above(
                    world,
                    level,
                    Area::whole(world.size()),
                    open,
                ));
            }
            println!(
                "{side} x {side}: {} chunks, {faces} faces, all built in {all:?}; a level change {:?}",
                chunks.len(),
                start.elapsed() / rounds
            );
        }
    }

    /// Two caps side by side with dug-out space over them, and a cell open over the level's own
    /// open floor: one outline around the pair (three sides each, none between them), on the caps
    /// just under the contour, as contour quads; nothing where no cap is.
    #[test]
    fn open_space_one_level_up_is_outlined_on_the_caps_under_it() {
        let blocks: Vec<Pos> = (0..8)
            .flat_map(|x| (0..8).map(move |z| Pos::new(x, 1, z)))
            .filter(|&p| p != Pos::new(5, 1, 5))
            .collect();
        let w = world_with(&blocks);
        let open = |x, z| [(2, 2), (3, 2), (5, 5)].contains(&(x, z));
        let m = build_open_above(&w, 1, Area::whole(w.size()), open);
        assert_eq!(m.indices.len(), 6 * 6, "six strips, two triangles each");
        assert!(m.colors.iter().all(|c| c[3] == 0.0));
        let y = 1.0 + CUT_HEIGHT + RIM_LIFT / 2.0;
        assert!(m.positions.iter().all(|p| p[1] == y));
        let (w0, _) = OPEN_ABOVE_EDGE;
        assert!(
            m.positions
                .iter()
                .all(|p| (2.0..=4.0).contains(&p[0]) && (2.0..=3.0).contains(&p[2]))
        );
        let between = |p: &&[f32; 3]| p[0] == 3.0 - w0 || p[0] == 3.0 + w0;
        assert_eq!(
            m.positions.iter().filter(between).count(),
            0,
            "none between them"
        );
        assert_eq!(
            m.positions.iter().filter(|p| p[0] == 2.0 + w0).count(),
            2,
            "west side"
        );
    }

    /// A ladder's faces are flagged apart from a ramp's: they stand whole when the level is drawn low.
    #[test]
    fn a_ladder_is_flagged_to_stand_whole() {
        let w = ladder_world(2..=3, Dir::PlusX, &[]);
        let m = build_chunk(&w, World::chunk_of(Pos::new(3, 2, 3)));
        assert!((m.levels.iter().zip(&m.ramps)).all(|(&l, &r)| (l >= 2.0) == (r == LADDER_WHOLE)));
    }

    #[test]
    fn variant_caps_are_dark_with_a_contour_along_open_space() {
        // As in the test above: a 3 x 3 rock mass two high, a one-block room in its middle at
        // level 1, and a ramp at level 1 rising +x.
        let mut blocks: Vec<Pos> = (0..8)
            .flat_map(|x| (0..8).map(move |z| Pos::new(x, 0, z)))
            .collect();
        for x in 0..3 {
            for z in 0..3 {
                blocks.extend([Pos::new(x, 1, z), Pos::new(x, 2, z)]);
            }
        }
        let mut w = world_with(&blocks);
        w.set(Pos::new(1, 1, 1), BlockKind::Air);
        w.set_ramp(Pos::new(4, 1, 6), BlockKind::Rock, Dir::PlusX);
        let rim = raw_rim(BlockKind::Rock);
        let m = caps_apart(&w, 1, Area::whole(w.size()), &Hills::of(&w, 1));
        assert_eq!(m.positions.len(), m.levels.len());
        let quads: Vec<([f32; 3], [f32; 3], [f32; 4])> = (0..m.positions.len() / 4)
            .map(|q| {
                let quad = &m.positions[4 * q..4 * q + 4];
                let lo =
                    std::array::from_fn(|i| quad.iter().map(|p| p[i]).fold(f32::MAX, f32::min));
                let hi =
                    std::array::from_fn(|i| quad.iter().map(|p| p[i]).fold(f32::MIN, f32::max));
                (lo, hi, m.colors[4 * q])
            })
            .collect();
        type Quad = ([f32; 3], [f32; 3], [f32; 4]);
        let (caps, rims): (Vec<&Quad>, Vec<&Quad>) = quads.iter().partition(|q| q.2[3] == 1.0);
        assert_eq!(caps.len(), 8, "one cap per cut block, none on the ramp");
        for c in &caps {
            assert_eq!(c.0[1], 1.0 + CUT_HEIGHT);
            assert_eq!(c.2[..3], cap_color(BlockKind::Rock), "its rock's dark tint");
        }
        for r in &rims {
            assert_eq!(r.0[1], 1.0 + CUT_HEIGHT + RIM_LIFT, "contour over the caps");
        }
        let covered = |x: f32, z: f32| {
            rims.iter()
                .any(|r| r.0[0] <= x && x <= r.1[0] && r.0[2] <= z && z <= r.1[2])
        };
        // All dull: nobody smoothed them.
        assert!(rims.iter().all(|r| r.2[..3] == rim.color[..]));
        let e = rim.width / 2.0;
        // The room's four walls, on the wall side of each edge.
        assert!(covered(1.5, 1.0 - e) && covered(1.5, 2.0 + e));
        assert!(covered(1.0 - e, 1.5) && covered(2.0 + e, 1.5));
        // The room's corners are covered: by the side strips of the blocks beside it, and
        // where only the diagonal block touches it, by a corner square.
        assert!(covered(1.0 - e, 1.0 - e) && covered(2.0 + e, 2.0 + e));
        // Not between two cut blocks, nor along the world's edge.
        assert!(!covered(0.5, 1.0) && !covered(1.0, 0.5) && !covered(0.0 + e, 0.5));
        // The mass's outside (open ground at level 1) is outlined too.
        assert!(covered(3.0 - e, 0.5) && covered(0.5, 3.0 - e));
        assert!(!covered(0.5, 0.5) && !covered(1.5, 0.5 + 2.0 * rim.width));
        // The ramp is not cut: no contour on it, low end or high end.
        assert!(!covered(4.2, 6.5) && !covered(4.8, 6.5));
        // A ramp rising towards a cut block: no contour between them.
        let mut w = world_with(&[Pos::new(3, 1, 3), Pos::new(4, 0, 3)]);
        w.set_ramp(Pos::new(4, 1, 3), BlockKind::Rock, Dir::MinusX);
        let m = caps_apart(&w, 1, Area::whole(w.size()), &Hills::of(&w, 1));
        let rim_at = |x: f32, z: f32| {
            (0..m.positions.len() / 4).any(|q| {
                let quad = &m.positions[4 * q..4 * q + 4];
                m.colors[4 * q][3] == 0.0
                    && quad.iter().map(|p| p[0]).fold(f32::MAX, f32::min) <= x
                    && x <= quad.iter().map(|p| p[0]).fold(f32::MIN, f32::max)
                    && quad.iter().map(|p| p[2]).fold(f32::MAX, f32::min) <= z
                    && z <= quad.iter().map(|p| p[2]).fold(f32::MIN, f32::max)
            })
        };
        assert!(!rim_at(3.98, 3.5) && !rim_at(4.02, 3.5));
        assert!(rim_at(3.5, 3.02), "the cube's other sides are open");
        assert!(!rim_at(4.3, 3.02), "the ramp, not cut, has none");

        // Two ramps side by side rising +x, and a cube beside them: no contour on the ramps, and
        // on the cube only along the ramp's low end, where its slope is under the cut: from x = 3
        // to 3 + CUT_HEIGHT.
        let mut w = world_with(&[Pos::new(3, 0, 3), Pos::new(3, 0, 4), Pos::new(3, 1, 5)]);
        w.set_ramp(Pos::new(3, 1, 3), BlockKind::Rock, Dir::PlusX);
        w.set_ramp(Pos::new(3, 1, 4), BlockKind::Rock, Dir::PlusX);
        let m = caps_apart(&w, 1, Area::whole(w.size()), &Hills::of(&w, 1));
        let rims: Vec<([f32; 2], [f32; 2])> = (0..m.positions.len() / 4)
            .filter(|&q| m.colors[4 * q][3] == 0.0)
            .map(|q| {
                let quad = &m.positions[4 * q..4 * q + 4];
                let min = |i: usize| quad.iter().map(|p| p[i]).fold(f32::MAX, f32::min);
                let max = |i: usize| quad.iter().map(|p| p[i]).fold(f32::MIN, f32::max);
                ([min(0), min(2)], [max(0), max(2)])
            })
            .collect();
        let at = |x: f32, z: f32| {
            rims.iter()
                .any(|r| r.0[0] <= x && x <= r.1[0] && r.0[1] <= z && z <= r.1[1])
        };
        assert!(!at(3.7, 4.0), "between the parallel ramps");
        assert!(at(3.2, 5.02), "the cube's side beside the slope");
        // The strip along the cube's side on z = 5, in pieces side by side (those of its east and west sides
        // are longer along z than across): it ends where the slope rises above the cut.
        let beside: Vec<_> = rims
            .iter()
            .filter(|r| r.0[1] == 5.0 + RIM_INSET && r.1[0] - r.0[0] > 0.1)
            .collect();
        assert_eq!(beside.len() as u32, CHIPPED, "{beside:?}");
        assert_eq!(beside[0].0[0], 3.0);
        assert!(beside.windows(2).all(|two| two[0].1[0] == two[1].0[0]));
        assert!(
            (beside[beside.len() - 1].1[0] - (3.0 + CUT_HEIGHT)).abs() < 1e-3,
            "the cube's side beside the ramp's high part"
        );
        assert!(!at(3.42, 3.5) && !at(3.42, 4.5), "the ramps are not cut");
    }

    /// A hill's turf grows over the mass beside it, within its cell, and over nothing else.
    #[test]
    fn a_hill_s_turf_grows_over_the_mass_beside_it() {
        let mut w = world_with(&[]);
        for x in 3..8 {
            for z in 3..8 {
                w.set(Pos::new(x, 1, z), BlockKind::Rock);
                w.set(Pos::new(x, 2, z), BlockKind::Rock);
            }
        }
        let fringe = |w: &World| build_fringes(w, 1, Area::whole(w.size()), &Hills::of(w, 1));
        assert!(fringe(&w).positions.is_empty(), "no turf");
        w.set(Pos::new(3, 1, 5), BlockKind::Grass);
        w.set(Pos::new(3, 2, 5), BlockKind::Air);
        w.set(Pos::new(2, 0, 5), BlockKind::Grass); // the meadow it stands on
        let m = fringe(&w);
        // On the three rock caps round it, not on the open side.
        assert_eq!(m.positions.len() as i32, 3 * 2 * 5 * EDGE_BLADES);
        for &[x, y, z] in &m.positions {
            assert!(x >= 3.0 && y > 1.0 + CUT_HEIGHT && y < 1.0 + CUT_HEIGHT + RIM_LIFT);
            let past = (x - 4.0).max(5.0 - z).max(z - 6.0);
            assert!((0.0..0.7).contains(&past), "({x}, {z})");
        }
        assert_eq!(m.positions, fringe(&w).positions, "always the same");
        // Earth runs over the rock beside it, the rock never over the earth.
        w.set(Pos::new(3, 1, 5), BlockKind::Dirt);
        w.set(Pos::new(3, 2, 5), BlockKind::Rock);
        let m = fringe(&w);
        assert_eq!(m.positions.len() as i32, 3 * 2 * 4 * EDGE_BLADES);
        assert!(
            m.positions
                .iter()
                .all(|&[x, _, z]| x >= 4.0 || z <= 5.0 || z >= 6.0)
        );
    }

    /// A smoothed wall has the white contour, straight; a raw one a dull one, broken but whole along its side; a corner
    /// the walls' that meet there.
    #[test]
    fn a_smoothed_wall_has_a_white_contour_and_a_raw_one_a_dull_broken_one() {
        let mut blocks = Vec::new();
        for x in 0..5 {
            for z in 0..5 {
                blocks.extend((0..3).map(|y| Pos::new(x, y, z)));
            }
        }
        let mut w = world_with(&blocks);
        w.set(Pos::new(2, 1, 2), BlockKind::Air);
        for p in [Pos::new(1, 1, 2), Pos::new(2, 1, 1)] {
            w.set_block(p, Block::smooth(BlockKind::Rock, None));
        }
        let m = caps_apart(&w, 1, Area::whole(w.size()), &Hills::of(&w, 1));
        // The contour's quads within the cell (x, z).
        let of = |x: f32, z: f32| -> Vec<(&[[f32; 3]], [f32; 4])> {
            (m.positions.chunks(4).zip(m.colors.chunks(4)))
                .filter(|(q, c)| {
                    let mid = |i: usize| q.iter().map(|p| p[i]).sum::<f32>() / 4.0;
                    c[0][3] == 0.0 && mid(0).floor() == x && mid(2).floor() == z
                })
                .map(|(q, c)| (q, c[0]))
                .collect()
        };
        let (white, dull) = (RIM.color, raw_rim(BlockKind::Rock).color);
        for (x, z) in [(1.0, 2.0), (2.0, 1.0), (1.0, 1.0)] {
            let quads = of(x, z);
            assert!(quads.len() == 1 && quads[0].1[..3] == white, "{x} {z}");
        }
        for (x, z) in [(1.0, 3.0), (3.0, 1.0), (3.0, 3.0)] {
            assert!(of(x, z).iter().all(|q| q.1[..3] == dull), "{x} {z}");
        }
        let raw = of(3.0, 2.0);
        assert!(raw.iter().all(|q| q.1[..3] == dull));
        let along: f32 = (raw.iter()).map(|(q, _)| (q[1][2] - q[0][2]).abs()).sum();
        assert!((along - 1.0).abs() < 1e-3, "{along}");
        let mut depths: Vec<f32> = raw.iter().map(|(q, _)| q[2][0] - 3.0).collect();
        assert!((depths.iter()).all(|&d| (CHIPS[0] - 1e-3..=CHIPS[1] + 1e-3).contains(&d)));
        depths.sort_by(f32::total_cmp);
        assert!(depths[depths.len() - 1] - depths[0] > 0.01);
    }

    /// A hill's top has the contour along what is dug in it, not along the meadow round it.
    #[test]
    fn a_hill_s_top_has_the_contour_only_round_what_is_dug() {
        let mut w = world_with(&[]);
        for x in 0..12 {
            for z in 0..12 {
                w.set(Pos::new(x, 0, z), BlockKind::Grass);
            }
        }
        for x in 3..8 {
            for z in 3..8 {
                w.set(Pos::new(x, 0, z), BlockKind::Dirt);
                w.set(Pos::new(x, 1, z), BlockKind::Grass);
            }
        }
        let drawn = |w: &World, color: [f32; 3]| -> Vec<[f32; 3]> {
            let m = caps_apart(w, 1, Area::whole(w.size()), &Hills::of(w, 1));
            (m.positions.iter().zip(&m.colors))
                .filter(|(_, c)| c[..3] == color)
                .map(|(p, _)| *p)
                .collect()
        };
        // Its border: a strip on each of its 4 x 5 outer sides.
        assert_eq!(drawn(&w, TURF_EDGE.color).len(), 4 * 20);
        assert_eq!(drawn(&w, CAP_TURF).len(), 4 * 25);
        assert!(drawn(&w, raw_rim(BlockKind::Dirt).color).is_empty());
        w.set(Pos::new(5, 1, 5), BlockKind::Air);
        let round = drawn(&w, raw_rim(BlockKind::Dirt).color);
        assert!(!round.is_empty());
        for p in round {
            assert!(
                (4.8..6.2).contains(&p[0]) && (4.8..6.2).contains(&p[2]),
                "{p:?}"
            );
        }
    }

    /// Beside a grass slope a cap has no contour, along its side or at a corner between two slopes;
    /// beside a ramp cut in between two blocks, or a rock one, it has; so has a real wall. The
    /// slope's side is lit evenly.
    #[test]
    fn a_hillside_has_no_contour_and_even_flanks() {
        let rims = |w: &World| -> Vec<[f32; 3]> {
            let m = caps_apart(w, 1, Area::whole(w.size()), &Hills::of(w, 1));
            (m.positions.iter().zip(&m.colors))
                .filter(|(_, c)| c[3] == 0.0)
                .map(|(p, _)| *p)
                .collect()
        };
        // A ramp rising +x on (3, 3), a cube on its -z side.
        use BlockKind::{Dirt, Grass, Rock};
        for (cube, ramp, other, want) in [
            (Dirt, Grass, false, false),
            (Dirt, Grass, true, true),
            (Dirt, Rock, false, true),
            (Rock, Grass, false, true),
        ] {
            let mut w = world_with(&[Pos::new(3, 0, 3)]);
            w.set(Pos::new(3, 1, 2), cube);
            if other {
                w.set(Pos::new(3, 1, 4), Rock);
            }
            w.set_ramp(Pos::new(3, 1, 3), ramp, Dir::PlusX);
            let along =
                (rims(&w).iter()).any(|p| p[2] == 3.0 - RIM_INSET && p[0] == 3.0 + CUT_HEIGHT);
            assert_eq!(along, want, "{cube:?} {ramp:?} {other}");
            assert!(
                rims(&w).iter().any(|p| p[2] == 2.0 + RIM_INSET),
                "its open sides"
            );
        }
        // A hill's corner between two slopes rising to it, open across.
        let mut w = world_with(&[(4, 3), (3, 4), (2, 3), (3, 2)].map(|(x, z)| Pos::new(x, 0, z)));
        w.set(Pos::new(3, 1, 3), Dirt);
        for (x, z, d) in [
            (4, 3, Dir::MinusX),
            (3, 4, Dir::MinusZ),
            (2, 3, Dir::PlusX),
            (3, 2, Dir::PlusZ),
        ] {
            w.set_ramp(Pos::new(x, 1, z), BlockKind::Grass, d);
        }
        assert!(rims(&w).is_empty());
        let m = build_chunk(&w, World::chunk_of(Pos::new(4, 1, 3)));
        let want =
            block_color(BlockKind::Grass, true).map(|c| c * jitter(Pos::new(4, 1, 3)) * FLANK);
        let flank: Vec<_> = (0..m.positions.len())
            .filter(|&i| {
                m.normals[i] == [0.0, 0.0, 1.0] && m.ramps[i] == 1.0 && m.positions[i][0] >= 4.0
            })
            .collect();
        assert_eq!(flank.len(), 3);
        for i in flank {
            assert!((0..3).all(|k| (m.colors[i][k] - want[k]).abs() < 1e-5));
        }
    }

    #[test]
    fn the_level_s_own_ramps_are_flagged_and_walled_where_a_cut_cube_hid_them() {
        // A ramp at level 1 rising +x, a cube at its high end and one on its -z side.
        let mut w = floor_with(&[Pos::new(4, 1, 3), Pos::new(3, 1, 2)]);
        w.set_ramp(Pos::new(3, 1, 3), BlockKind::Rock, Dir::PlusX);
        // Its faces in the chunk mesh are flagged (the cut shader keeps them), nothing else.
        let m = build_chunk(&w, World::chunk_of(Pos::new(3, 1, 3)));
        assert_eq!(m.ramps.len(), m.positions.len());
        for (p, &r) in m.positions.iter().zip(&m.ramps) {
            let inside = (3.0..=4.0).contains(&p[0])
                && (1.0..=2.0).contains(&p[1])
                && (3.0..=4.0).contains(&p[2]);
            assert!(r == 0.0 || inside, "{p:?}");
        }
        assert!(m.ramps.contains(&1.0));
        // Walls above the cut: the high end on x = 4, the triangle side on z = 3; not on the
        // open z = 4 side (the chunk mesh has that face), nor on another level. They fill what
        // the cut cubes no longer show, from the cut to the ramp's top (a sliver with the cut
        // just under the top).
        let walls = build_ramp_walls(&w, 1, Area::whole(w.size()));
        let y0 = 1.0 + CUT_HEIGHT;
        let normals = &walls.normals;
        assert!(walls.positions.iter().all(|p| p[1] >= y0 && p[1] <= 2.0));
        let heights = walls.positions.iter().map(|p| p[1]);
        assert_eq!(heights.clone().fold(f32::MAX, f32::min), y0);
        assert_eq!(heights.fold(f32::MIN, f32::max), 2.0);
        assert_eq!(walls.positions.len(), 4 + 3);
        assert!(normals.contains(&[1.0, 0.0, 0.0]) && normals.contains(&[0.0, 0.0, -1.0]));
        assert!(!normals.contains(&[0.0, 0.0, 1.0]));
        assert!(
            build_ramp_walls(&w, 2, Area::whole(w.size()))
                .positions
                .is_empty()
        );
        // Outward: clockwise seen from outside, like every face.
        for tri in walls.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| walls.positions[tri[i] as usize]);
            let n = walls.normals[tri[0] as usize];
            let (e1, e2) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            assert!(cross[0] * n[0] + cross[1] * n[1] + cross[2] * n[2] < 0.0);
        }
    }

    #[test]
    fn deep_openings_are_one_badge_per_hollow_three_or_more_deep() {
        // Ground 5 high (levels 0 to 4) over the whole world (16 x 16). Cut at level 5 its floor
        // is level 4's tops.
        let mut blocks = Vec::new();
        for x in 0..16 {
            for z in 0..16 {
                blocks.extend((0..5).map(|y| Pos::new(x, y, z)));
            }
        }
        let mut w = world_with(&blocks);
        let dig = |w: &mut World, x: i32, z: i32, ys: std::ops::Range<i32>| {
            for y in ys {
                w.set(Pos::new(x, y, z), BlockKind::Air);
            }
        };
        // A one-level pocket and a 1 x 3 trench two deep (no badge: the fade's steps show them),
        // a shaft three deep, and a hole to the world's bottom.
        dig(&mut w, 1, 1, 4..5);
        for x in 1..4 {
            dig(&mut w, x, 5, 3..5);
        }
        dig(&mut w, 5, 1, 2..5);
        dig(&mut w, 10, 10, 0..5);
        // A 3 x 3 basin one deep holding two shafts, three and four deep: one hollow, one badge,
        // over its deepest cell.
        for x in 6..9 {
            for z in 6..9 {
                dig(&mut w, x, z, 4..5);
            }
        }
        dig(&mut w, 6, 6, 2..4);
        dig(&mut w, 8, 8, 1..4);
        let mut found = deep_openings(&w, 5);
        found.sort_by(|a, b| (a.x, a.z).partial_cmp(&(b.x, b.z)).unwrap());
        let badge = |x, z, depth| DeepOpening { x, z, depth };
        let want = [badge(5.5, 1.5, 3), badge(8.5, 8.5, 4), badge(10.5, 10.5, 5)];
        assert_eq!(found, want);
        // One level down the shaft is two deep: no badge; the hole still has one.
        let found = deep_openings(&w, 4);
        assert_eq!(found, [badge(8.5, 8.5, 3), badge(10.5, 10.5, 4)]);
        // A capped cell is no opening, whatever is under it; nothing outside the world.
        w.set(Pos::new(5, 5, 1), BlockKind::Rock);
        assert!(!deep_openings(&w, 5).iter().any(|o| o.x == 5.5));
        assert!(deep_openings(&w, 0).is_empty() && deep_openings(&w, 16).is_empty());
    }

    /// At every shown level, a tree standing on that level or under it shows all its trunk and
    /// crown cells, greyed exactly those above the level (the grey starts `CUT_HEIGHT` into it:
    /// over every cell on the level or under it, under every one above); a tree standing above
    /// the level is hidden whole, and the whole world shows every tree whole, nothing greyed.
    #[test]
    fn a_level_greys_what_a_tree_raises_above_it() {
        for h in terrier_sim::TREE_HEIGHTS {
            let base = (1..15)
                .map(|x| Pos::new(x, 5, 8))
                .find(|&p| terrier_sim::tree_height(p) == h)
                .expect("both heights along a row");
            let mut w = world_with(&[base.offset(0, -1, 0)]);
            w.add_object(terrier_sim::ObjectKind::Tree, base);
            let trunk = (0..h).map(|k| base.offset(0, k, 0));
            assert!(trunk.clone().all(|c| w.trunk_at(c) == Some(base)));
            let cells: Vec<Pos> = trunk.chain(w.crown(base)).collect();
            assert_eq!(
                cells.len() as i32,
                h + 2 * 8,
                "the crown fills 3x3 on two levels"
            );
            assert_eq!(tree_clip(base.y, h, None), TreeClip::Whole);
            for level in 0..16 {
                let clip = tree_clip(base.y, h, Some(level));
                let expected = if level < base.y {
                    TreeClip::Hidden
                } else if level >= base.y + h - 1 {
                    TreeClip::Whole
                } else {
                    TreeClip::GreyedAbove(level as f32 + CUT_HEIGHT)
                };
                assert_eq!(clip, expected, "height {h}, level {level}");
                for &c in &cells {
                    let (shown, greyed) = match clip {
                        TreeClip::Hidden => (false, false),
                        TreeClip::Whole => (true, false),
                        TreeClip::GreyedAbove(y) => (true, c.y as f32 >= y),
                    };
                    let at = format!("cell {c:?}, height {h}, level {level}");
                    assert_eq!(shown, level >= base.y, "{at}");
                    assert_eq!(greyed, shown && c.y > level, "{at}");
                }
            }
        }
    }
}
