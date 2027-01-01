//! The top of the level cut: the caps of what it goes through, their contour, and what is open over it.

use terrier_sim::world::HORIZONTAL;
use terrier_sim::{Block, BlockKind, Dir, Pos, World};

use super::{CUT_HEIGHT, Corners, Layer, MeshData, is_turf, push_cap, push_flat, push_polygon};
use crate::cut_style::{CAP_TURF, CHIPS, RIM, TURF_ALPHA, TURF_EDGE, cap_color, raw_rim};
use crate::grass::share;
use crate::hills::Hills;
use crate::tall;
use crate::tall::Tall;
use crate::tiles::Area;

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
pub(super) fn cap_of(world: &World, p: Pos) -> [f32; 3] {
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
pub(super) const RIM_INSET: f32 = 0.012;

/// In how many pieces a raw block's contour is broken, a side.
pub(super) const CHIPPED: u32 = 7;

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
