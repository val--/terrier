//! Tufts of grass on the meadow of the 3D view, engine-free: a few low blades here and there
//! on the grass (in the level cut, that under the shown level), in patches, barely darker than the ground, and a rare pale
//! flower. They say how big things are, and what nobody touched: a tuft goes with its block, and does
//! not show where something is ordered, stored or lying (`TerrierView::update_mown`). Fixed by the
//! place, not by the seed: the same cell always grows the same tuft.

use terrier_sim::{BlockKind, CHUNK_SIZE, ChunkPos, Pos, World};

use crate::mesher::{GRASS_ALPHA, MeshData, is_turf};
use crate::palette::block_color;
use crate::wild::{Wild, add_wild, on_a_way, wild};

/// `MeshData::ramps` of the tufts, by which the cut shader knows them.
pub const TUFT: f32 = 3.0;
/// The side of a patch, in blocks.
const PATCH: f32 = 7.0;
/// The most of a patch's cells that grow a tuft.
const DENSEST: f32 = 0.6;
/// One tuft in this many has a flower.
const FLOWERS: u32 = 16;
/// The blades' brightness at their foot and at their tip, to the ground's.
const SHADES: [f32; 2] = [0.78, 0.9];
/// Their hue to the ground's (sRGB, per channel): greener, or they looked like dust.
const HUE: [f32; 3] = [0.84, 1.0, 0.74];
/// sRGB: cream, pale yellow, white. None near a dwarf's ring or an order's orange.
const PETALS: [[f32; 3]; 3] = [[0.95, 0.93, 0.82], [0.95, 0.89, 0.6], [0.93, 0.95, 0.96]];

/// Where something grows on the grass of `chunk`, and what: something wild (`wild.rs`), else a tuft.
/// `build_tufts` depends on nothing else, so the same list is the same mesh.
pub fn growth(world: &World, chunk: ChunkPos) -> Vec<(Pos, Option<Wild>)> {
    let mut out = Vec::new();
    let origin = World::chunk_origin(chunk);
    for dy in 0..CHUNK_SIZE {
        for dz in 0..CHUNK_SIZE {
            for dx in 0..CHUNK_SIZE {
                let p = origin.offset(dx, dy, dz);
                if !world.in_bounds(p) || !is_open_grass(world, p) {
                    continue;
                }
                match wild(p) {
                    Some(Wild::Bush | Wild::Stump) if on_a_way(world, p) => {}
                    Some(what) => out.push((p, Some(what))),
                    None if grows(p) => out.push((p, None)),
                    None => {}
                }
            }
        }
    }
    out
}

/// The mesh of what grows in `growth`, drawn by the ground's own shaders.
pub fn build_tufts(growth: &[(Pos, Option<Wild>)]) -> MeshData {
    let mut mesh = MeshData::default();
    for &(p, wild) in growth {
        match wild {
            Some(what) => add_wild(&mut mesh, p, what),
            None => add_tuft(&mut mesh, p),
        }
    }
    mesh
}

/// Whether the block `p` is grass with nothing over it, a tree or a boulder neither.
pub fn is_open_grass(world: &World, p: Pos) -> bool {
    is_turf(world, p) && world.object_at(p.up()).is_none() && world.bank(p.up()).is_none()
}

/// Whether a tuft grows on the open grass block `p`.
fn grows(p: Pos) -> bool {
    share(p.x, p.z, 1) < (patch(p.x, p.z, PATCH, 0) - 0.4).max(0.0) / 0.6 * DENSEST
}

pub fn hash(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add((z as u32).wrapping_mul(0x85eb_ca77))
        .wrapping_add(salt.wrapping_mul(0xc2b2_ae3d));
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// A number from 0 to 1 for the cell and `salt`.
pub fn share(x: i32, z: i32, salt: u32) -> f32 {
    (hash(x, z, salt) % 4096) as f32 / 4095.0
}

/// How thick something grows round a cell, 0 to 1, smoothly from patch to patch, each `size` blocks
/// wide; `salt`: which thing.
pub fn patch(x: i32, z: i32, size: f32, salt: u32) -> f32 {
    let (u, v) = (x as f32 / size, z as f32 / size);
    let (i, j) = (u.floor(), v.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (s, t) = (ease(u - i), ease(v - j));
    let at = |a: i32, b: i32| share(i as i32 + a, j as i32 + b, salt);
    let row = |b: i32| at(0, b) + (at(1, b) - at(0, b)) * s;
    row(0) + (row(1) - row(0)) * t
}

fn add_tuft(mesh: &mut MeshData, p: Pos) {
    let r = |salt: u32| share(p.x, p.z, salt);
    let ground = block_color(BlockKind::Grass, true);
    let (cx, cz) = (0.36 + 0.28 * r(2), 0.36 + 0.28 * r(3));
    let blades = 6 + hash(p.x, p.z, 4) % 4;
    for k in 0..blades {
        let turn = std::f32::consts::TAU * (k as f32 + 0.8 * r(10 + k)) / blades as f32;
        let (dx, dz) = (turn.cos(), turn.sin());
        let (out, height) = (0.03 + 0.11 * r(20 + k), 0.15 + 0.13 * r(30 + k));
        let lean = out + 0.08 + 0.09 * r(40 + k);
        let foot = [cx + dx * out, cz + dz * out];
        let tip = [cx + dx * lean, cz + dz * lean];
        // Across the way it leans, so it shows from above too.
        let half = 0.055;
        add_blade(
            mesh,
            p,
            [
                [foot[0] - dz * half, 0.0, foot[1] + dx * half],
                [foot[0] + dz * half, 0.0, foot[1] - dx * half],
                [tip[0], height, tip[1]],
            ],
            [SHADES[0], SHADES[0], SHADES[1]]
                .map(|s| std::array::from_fn(|c| ground[c] * HUE[c] * s)),
            GRASS_ALPHA,
        );
    }
    if hash(p.x, p.z, 5).is_multiple_of(FLOWERS) {
        let color = PETALS[hash(p.x, p.z, 6) as usize % PETALS.len()];
        // Two slim petals across each other.
        let (y, long, wide) = (0.26, 0.085, 0.032);
        for (u, v) in [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0])] {
            let at = |a: f32, b: f32| [cx + u[0] * a + v[0] * b, y, cz + u[1] * a + v[1] * b];
            for end in [long, -long] {
                let petal = [at(0.0, -wide), at(end, 0.0), at(0.0, wide)];
                add_blade(mesh, p, petal, [color; 3], 1.0);
            }
        }
    }
}

/// A triangle standing on the block `p`, seen from both sides and lit as the ground.
fn add_blade(
    mesh: &mut MeshData,
    p: Pos,
    corners: [[f32; 3]; 3],
    colors: [[f32; 3]; 3],
    alpha: f32,
) {
    let start = mesh.positions.len() as i32;
    let base = [p.x as f32, p.y as f32 + 1.0, p.z as f32];
    for (corner, [r, g, b]) in corners.into_iter().zip(colors) {
        mesh.positions
            .push(std::array::from_fn(|i| base[i] + corner[i]));
        mesh.normals.push([0.0, 1.0, 0.0]);
        mesh.colors.push([r, g, b, alpha]);
        mesh.levels.push(p.y as f32);
        mesh.ramps.push(TUFT);
    }
    mesh.indices
        .extend([0, 1, 2, 0, 2, 1].map(|i: i32| start + i));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wild::HIGHEST;

    fn meadow() -> World {
        let mut w = World::new(Pos::new(64, 16, 64));
        for z in 0..64 {
            for x in 0..64 {
                w.set(Pos::new(x, 0, z), BlockKind::Grass);
            }
        }
        w
    }

    fn cells(w: &World) -> Vec<(i32, i32)> {
        let mut cells: Vec<(i32, i32)> = (0..4)
            .flat_map(|z| (0..4).map(move |x| ChunkPos { x, y: 0, z }))
            .flat_map(|c| build_tufts(&growth(w, c)).positions)
            .map(|[x, _, z]| (x.floor() as i32, z.floor() as i32))
            .collect();
        cells.sort_unstable();
        cells.dedup();
        cells
    }

    #[test]
    fn tufts_are_sparse_low_and_within_their_cell() {
        let w = meadow();
        let grown = (0..64)
            .flat_map(|z| (0..64).map(move |x| Pos::new(x, 0, z)))
            .filter(|&p| wild(p).is_none() && grows(p))
            .count();
        let others = (0..64)
            .flat_map(|z| (0..64).map(move |x| Pos::new(x, 0, z)))
            .filter(|&p| wild(p).is_some())
            .count();
        assert!((0.08..0.25).contains(&(grown as f32 / 4096.0)), "{grown}");
        // No blade leaves its cell: as many cells have some as grow some.
        assert_eq!(cells(&w).len(), grown + others);
        let mesh = build_tufts(&growth(&w, ChunkPos { x: 0, y: 0, z: 0 }));
        assert!(
            mesh.positions
                .iter()
                .all(|p| (1.0..=1.0 + HIGHEST).contains(&p[1]))
        );
        assert!(mesh.ramps.iter().all(|&r| r >= TUFT));
    }

    #[test]
    fn they_grow_on_open_grass_only() {
        let mut w = meadow();
        let (x, z) = cells(&w)[0];
        let p = Pos::new(x, 0, z);
        w.set(p.up(), BlockKind::Dirt);
        assert!(!cells(&w).contains(&(x, z)));
        w.set(p.up(), BlockKind::Air);
        assert!(cells(&w).contains(&(x, z)));
        w.set(p, BlockKind::Rock);
        assert!(!cells(&w).contains(&(x, z)));
    }
}
