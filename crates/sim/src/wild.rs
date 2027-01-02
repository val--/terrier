//! What grows or lies wild on the meadow's open grass: bushes and clumps of flowers in patches, flat stones and old stumps here and there.
//! Fixed by the place, not by the seed: the same column always has the same. Of these the game counts the berry bushes only
//! (`sim/berries.rs`); the 3D view draws them all (`terrier-gd`, `wild.rs`).

use crate::world::{BlockKind, Pos, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wild {
    Bush,
    Flowers,
    Stone,
    Stump,
}

/// What is wild on the open grass block `p` (`is_open_grass`), if anything.
pub fn wild(p: Pos) -> Option<Wild> {
    let luck = share(p.x, p.z, 101);
    let bushy = ((patch(p.x, p.z, 9.0, 102) - 0.55) / 0.45).max(0.0);
    let flowery = ((patch(p.x, p.z, 6.0, 103) - 0.52) / 0.48).max(0.0);
    if share(p.x, p.z, 104) < 0.006 {
        Some(Wild::Stump)
    } else if share(p.x, p.z, 105) < 0.014 {
        Some(Wild::Stone)
    } else if luck < 0.012 + 0.34 * bushy {
        Some(Wild::Bush)
    } else if luck > 1.0 - 0.75 * flowery {
        Some(Wild::Flowers)
    } else {
        None
    }
}

/// Whether the bush on `p` is one that bears berries: one in three.
pub fn bears(p: Pos) -> bool {
    share(p.x, p.z, 119) < 0.33
}

/// Whether the block `p` is a whole one of grass with no block over it.
pub fn is_turf(world: &World, p: Pos) -> bool {
    world.is_full(p) && world.get(p) == BlockKind::Grass && !world.get(p.up()).is_solid()
}

/// Whether the block `p` is grass with nothing over it, a tree or a boulder neither.
pub fn is_open_grass(world: &World, p: Pos) -> bool {
    is_turf(world, p) && world.object_at(p.up()).is_none() && world.bank(p.up()).is_none()
}

/// Whether a dwarf's way up or down starts or ends beside `p`: no bush or stump to walk through there.
pub fn on_a_way(world: &World, p: Pos) -> bool {
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .any(|(x, z)| {
            let q = p.offset(x, 0, z);
            [q, q.up()].into_iter().any(|q| {
                world.in_bounds(q)
                    && (world.is_ladder(q) || world.ramp(q).is_some() || world.wind(q).is_some())
            })
        })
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
