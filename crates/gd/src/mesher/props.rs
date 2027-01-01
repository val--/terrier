//! What stands on the ground or hangs on a wall and is part of a chunk's mesh: torches, ladders, flights of stairs and spirals.

use terrier_sim::{BlockKind, Dir, Pos, Torch, World};

use super::{
    FLIGHT, LADDER_WHOLE, MeshData, RIM_LIFT, SIDE_SHADE, UNDER_STAIRS, WIND, cap_of, cross,
    push_flat, push_polygon, ramp_point, unit,
};
use crate::cut_style::RIM;
use crate::palette::{
    LADDER_RAIL_WOOD, RUNG_WOOD, TORCH_CLOTH, TORCH_EDGE, TORCH_FLAME, TORCH_IRON, TREE_BARK,
    block_color, jitter,
};
use crate::tiles::Area;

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
pub(super) fn add_torch(mesh: &mut MeshData, p: Pos, torch: Torch) {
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
pub(super) fn add_ladder(mesh: &mut MeshData, world: &World, p: Pos) {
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

/// How many steps a flight of stairs has on its level.
pub const STEPS: i32 = 4;

/// The worn edge of a step, paler: how deep, how much brighter.
const NOSING: (f32, f32) = (0.055, 1.55);

/// The flight of stairs at `p` rising towards `d`: `STEPS` treads and their risers, the walking slope through the middle
/// of each, so the floor after the last one is a step up too; its sides and its back down to its own floor.
pub(super) fn add_steps(mesh: &mut MeshData, world: &World, p: Pos, kind: BlockKind, d: Dir) {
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
pub(super) fn add_wind(
    mesh: &mut MeshData,
    p: Pos,
    wind: terrier_sim::Wind,
    last: bool,
    landing: bool,
) {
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
