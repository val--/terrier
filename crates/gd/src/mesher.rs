//! Chunk mesh data from the block grid, engine-free: hidden faces culled, flat colours per
//! block kind, per-vertex ambient occlusion from the neighbouring blocks. Cubes have six square
//! faces; a ramp has a square bottom, a square high side, two right-triangle sides and its slope.

use terrier_sim::{Block, BlockKind, CHUNK_SIZE, ChunkPos, Dir, Pos, Shape, World};

use crate::palette::{block_color, jitter};

#[derive(Default)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// sRGB colours.
    pub colors: Vec<[f32; 4]>,
    /// Clockwise triangles (Godot's front-face winding).
    pub indices: Vec<i32>,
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

/// Brightness for 0..=3 free neighbours around a vertex.
const AO_LEVELS: [f32; 4] = [0.52, 0.68, 0.84, 1.0];
/// Sides are a little darker than tops so block edges read whatever the sun angle.
pub(crate) const SIDE_SHADE: f32 = 0.86;
/// A ramp's faces darken towards its low end and lighten towards its high end: baked into the
/// vertex colours, so "lighter is uphill" reads from every camera turn and under any sun,
/// like the 2D map's ramps. No extra material or draw call.
pub(crate) const RAMP_LOW: f32 = 0.74;
pub(crate) const RAMP_HIGH: f32 = 1.14;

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
        Shape::Cube => Cover::Full,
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
        Shape::Cube => true,
        Shape::Ramp(d) => along(d, cell, corner) == 1,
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

pub fn build_chunk(world: &World, chunk: ChunkPos) -> MeshData {
    let mut mesh = MeshData::default();
    let origin = World::chunk_origin(chunk);
    for dy in 0..CHUNK_SIZE {
        for dz in 0..CHUNK_SIZE {
            for dx in 0..CHUNK_SIZE {
                let p = origin.offset(dx, dy, dz);
                let block = world.block(p);
                if block.kind() == BlockKind::Air {
                    continue;
                }
                for &(n, u, v) in &FACES {
                    let mine = cover(block, n);
                    let front = p.offset(n[0], n[1], n[2]);
                    // Bottom faces are never seen from the camera; world-edge sides are (diorama look).
                    if mine == Cover::None
                        || hidden(cover(world.block(front), n.map(|c| -c)), mine)
                        || (n[1] == -1 && p.y == 0)
                    {
                        continue;
                    }
                    add_face(&mut mesh, world, p, block, n, u, v);
                }
                if let Some(d) = block.ramp_dir() {
                    add_slope(&mut mesh, world, p, block.kind(), d);
                }
            }
        }
    }
    mesh
}

/// One side of block `p` (a square, or for a ramp's side the triangle under its slope).
fn add_face(
    mesh: &mut MeshData,
    world: &World,
    p: Pos,
    block: Block,
    n: [i32; 3],
    u: [i32; 3],
    v: [i32; 3],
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
    push(
        mesh,
        corners,
        aos,
        normal,
        block_color(block.kind(), top),
        light,
        drop,
    );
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
        corners,
        aos,
        normal,
        block_color(kind, true),
        light,
        None,
    );
}

/// Brightness of a ramp face corner at its low end (0) or high end (1).
fn ramp_grade(end: i32) -> f32 {
    if end == 0 { RAMP_LOW } else { RAMP_HIGH }
}

/// A quad given counter-clockwise from outside, or the triangle left when corner `drop` is
/// removed; `light` scales each corner's brightness (with its ambient occlusion).
fn push(
    mesh: &mut MeshData,
    corners: [[i32; 3]; 4],
    aos: [usize; 4],
    normal: [f32; 3],
    color: [f32; 3],
    light: [f32; 4],
    drop: Option<usize>,
) {
    let start = mesh.positions.len() as i32;
    // The kept corners, still counter-clockwise.
    let kept: Vec<usize> = (0..4)
        .map(|k| (k + drop.map_or(0, |m| m + 1)) % 4)
        .take(if drop.is_some() { 3 } else { 4 })
        .collect();
    for &k in &kept {
        let light = AO_LEVELS[aos[k]] * light[k];
        mesh.positions.push(corners[k].map(|c| c as f32));
        mesh.normals.push(normal);
        mesh.colors
            .push([color[0] * light, color[1] * light, color[2] * light, 1.0]);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with(blocks: &[Pos]) -> World {
        let mut w = World::new(Pos::new(16, 16, 16));
        for &p in blocks {
            w.set(p, BlockKind::Rock);
        }
        w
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
            let len = if quad { 4 } else { 3 };
            let first = base as usize;
            if m.normals[first] == n {
                faces.push(m.positions[first..first + len].to_vec());
            }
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

    /// Rough cost of the per-dig rebuild, mesh data only (Godot upload not included).
    /// `cargo test --release -p terrier-gd -- --ignored --nocapture`
    #[test]
    #[ignore = "timing, run on demand"]
    fn chunk_rebuild_timing() {
        let sim = terrier_sim::Sim::new(42);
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
    }
}
