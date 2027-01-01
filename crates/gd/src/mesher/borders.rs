//! The ragged borders of one matter over the one beside it: turf over bare ground, and the caps of the level cut.

use terrier_sim::{BlockKind, Dir, Pos, World};

use super::{
    AO_STRENGTH, CUT_HEIGHT, FACES, GRASS_ALPHA, MeshData, RAMP_HIGH, RAMP_LOW, UP, ao, ao_light,
    is_turf, push_polygon, rough_share,
};
use crate::cut_style::{CAP_EARTH, CAP_TURF, TURF_ALPHA, cap_color};
use crate::hills::Hills;
use crate::palette::{block_color, jitter};
use crate::tiles::Area;

/// The turf beside bare ground grows over its edge: a border that comes in by `EDGE_TURF` (blocks, the
/// least and the most), in and out every `EDGE_WAVE` blades, with blades of uneven length, `EDGE_BLADES` a
/// block, that reach `EDGE_BLADE` more, over a thin shade on the ground, `EDGE_SHADE` wider. Dug earth lay in
/// the meadow as tiles cut with a ruler.
pub(super) const EDGE_BLADES: i32 = 9;

const EDGE_WAVE: i32 = 3;

pub(super) const EDGE_TURF: [f32; 2] = [0.02, 0.27];

pub(super) const EDGE_BLADE: [f32; 2] = [0.0, 0.1];

const EDGE_SHADE: f32 = 0.03;

/// How bright the ground is in that shade, and how far from its end (blocks) a border thins out.
const EDGE_DARK: f32 = 0.72;

const EDGE_END: f32 = 0.35;

/// How high over the ground the border and its shade lie, and how far back over the turf the border starts:
/// the ground showed between them as a thread.
pub(super) const EDGE_LIFT: [f32; 2] = [0.006, 0.003];

pub(super) const EDGE_BACK: f32 = 0.02;

/// `MeshData::ramps` of the border: it is lit as the ground nobody dug, not as the hole it hangs over (`view3d`).
pub(super) const OVERGROWN: f32 = 0.35;

/// Whether the top of `p` is ground with no turf under the open sky, as nobody smoothed it.
pub(super) fn is_bare_ground(world: &World, p: Pos) -> bool {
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
pub(super) fn add_overgrown_edges(mesh: &mut MeshData, world: &World, p: Pos) {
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
        // Whether the border goes on past its two ends, or meets the turf of the next side there.
        let goes_on = [-1, 1].map(|way| {
            let next = p.offset(way * dz.abs(), 0, way * dx.abs());
            world.in_bounds(next)
                && (is_turf(world, next)
                    || is_bare_ground(world, next) && turf_beside(world, next, d).is_some())
        });
        let [r, g, b] = block_color(BlockKind::Grass, true).map(|c| c * bright);
        let under = block_color(world.get(p), true).map(|c| c * jitter(p));
        let colors = ([r, g, b, GRASS_ALPHA], under);
        let first = mesh.ramps.len();
        let turf = add_border(mesh, (p, side, d), &GROUND_FRINGE, goes_on, colors, light);
        mesh.ramps[first..turf].fill(0.0);
        mesh.ramps[turf..].fill(OVERGROWN);
    }
}

/// How one matter runs over the one beside it (`add_border`): turf over bare ground, and the caps of the level cut (`build_fringes`).
struct Border {
    /// How far it comes in, the least and the most, in blocks.
    reach: [f32; 2],
    /// The reach of the blades past it, the least and the most; none for earth.
    blade: Option<[f32; 2]>,
    /// How much wider its shade is, and the share of that its shade's blades are longer by.
    shade: f32,
    shade_blade: f32,
    /// What it lies on, over the foot of its block, and how far above that it lies, and its shade.
    top: f32,
    lift: [f32; 2],
    /// How far back over its own matter it starts.
    back: f32,
    salt: i32,
}

/// Turf over bare ground.
const GROUND_FRINGE: Border = Border {
    reach: EDGE_TURF,
    blade: Some(EDGE_BLADE),
    shade: EDGE_SHADE,
    shade_blade: 0.3,
    top: 1.0,
    lift: EDGE_LIFT,
    back: EDGE_BACK,
    salt: 11,
};

/// The turf of a hill's top, over the mass. Wide, as the outline is seen from afar; under the contour and the outline of `build_open_above`.
const TURF_FRINGE: Border = Border {
    reach: [0.04, 0.46],
    blade: Some([0.02, 0.14]),
    shade: 0.05,
    shade_blade: 0.0,
    top: CUT_HEIGHT,
    lift: [0.0012, 0.0009],
    back: 0.0,
    salt: 21,
};

/// Earth, over rock.
const EARTH_FRINGE: Border = Border {
    reach: [0.0, 0.52],
    blade: None,
    shade: 0.04,
    shade_blade: 0.0,
    top: CUT_HEIGHT,
    lift: [0.0006, 0.0003],
    back: 0.0,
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
    border: &Border,
    colors: ([f32; 4], [f32; 3]),
    is_over: impl Fn(Pos) -> bool,
    is_under: impl Fn(Pos) -> bool,
) {
    let (dx, dz) = d.delta();
    let goes_on = [-1, 1].map(|way| {
        let next = p.offset(way * dz.abs(), 0, way * dx.abs());
        let past = next.offset(dx, 0, dz);
        world.in_bounds(next)
            && (is_over(next) || is_under(next) && world.in_bounds(past) && is_over(past))
    });
    add_border(mesh, (p, side, d), border, goes_on, colors, |_, _| 1.0);
}

/// A border over the edge of `p` on its side `d` (the `side`th), and its shade, over the ground or over a cap. `goes_on`: whether it goes on past
/// each of its ends, or thins out there. The colours of what comes over and of what lies under, which the shade darkens, and the light at
/// (x, z) of the block's top, each from 0 to 1. Returns where the border starts among the vertices, its shade being before it.
fn add_border(
    mesh: &mut MeshData,
    (p, side, d): (Pos, usize, Dir),
    border: &Border,
    goes_on: [bool; 2],
    (over, under): ([f32; 4], [f32; 3]),
    light: impl Fn(f32, f32) -> f32,
) -> usize {
    let (dx, dz) = d.delta();
    let (ax, az) = (dz.abs(), dx.abs()); // along the edge
    let share = |i: i32, salt: u32| {
        let at = EDGE_BLADES * (p.x * ax + p.z * az) + i;
        let line = p.x * dx.abs() + p.z * dz.abs() + (dx + dz).max(0);
        rough_share([at, p.y, line, border.salt + side as i32], salt)
    };
    let thins = |t: f32| {
        let end = |on: bool, far: f32| if on { 1.0 } else { (far / EDGE_END).min(1.0) };
        end(goes_on[0], t) * end(goes_on[1], 1.0 - t)
    };
    let between = |[lo, hi]: [f32; 2], share: f32| lo + (hi - lo) * share;
    // The point `t` along the edge, `reach` in from it: on the block's top, 0 to 1.
    let on_top = |(t, reach): (f32, f32)| {
        let across = |way: i32| if way > 0 { 1.0 - reach } else { reach };
        if dx != 0 {
            [across(dx), t]
        } else {
            [t, across(dz)]
        }
    };
    let [r, g, b] = under.map(|c| c * EDGE_DARK);
    let mut start = 0;
    for (color, wider, lift, back) in [
        ([r, g, b, 1.0], border.shade, border.lift[1], 0.0),
        (over, 0.0, border.lift[0], -border.back),
    ] {
        start = mesh.ramps.len();
        for i in 0..EDGE_BLADES {
            let along = |i: f32| i / EDGE_BLADES as f32;
            let root = |i: i32| {
                let t = along(i as f32);
                let (node, past) = (i / EDGE_WAVE, i % EDGE_WAVE);
                let ease = past as f32 / EDGE_WAVE as f32;
                let at = |node: i32| share(node * EDGE_WAVE, 1);
                let wave = at(node) + (at(node + 1) - at(node)) * ease;
                (t, (between(border.reach, wave) + wider) * thins(t))
            };
            let (from, to) = (root(i), root(i + 1));
            let mut points = vec![(from.0, back), (to.0, back), to];
            if let Some(blade) = border.blade {
                let t = along(i as f32 + 0.25 + 0.5 * share(i, 2));
                let past = between(blade, share(i, 3)) + border.shade_blade * wider;
                points.push((t, from.1.max(to.1) + past * thins(t)));
            }
            points.push(from);
            let points: Vec<_> = points.into_iter().map(on_top).collect();
            let corners: Vec<_> = (points.iter())
                .map(|[x, z]| {
                    [
                        p.x as f32 + x,
                        p.y as f32 + border.top + lift,
                        p.z as f32 + z,
                    ]
                })
                .collect();
            let colors: Vec<_> = (points.iter())
                .map(|&[x, z]| {
                    let light = light(x, z);
                    [
                        color[0] * light,
                        color[1] * light,
                        color[2] * light,
                        color[3],
                    ]
                })
                .collect();
            push_polygon(mesh, &corners, [0.0, 1.0, 0.0], &colors, p.y);
        }
    }
    start
}
