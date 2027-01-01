//! Seeded generation of a small mountainside: grassy lowland, a rock cliff, a rising rock slope,
//! with ramps on the one-block steps so the ground reads as slopes (see `place_ramps`), and,
//! when asked for, caverns underground, sealed off from the surface (see `carve_caverns`).

use std::collections::{HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::path::moves;

use crate::world::{BlockKind, Dir, HORIZONTAL, ObjectKind, Pos, World};

pub const DEFAULT_SIZE: Pos = Pos::new(48, 24, 48);

/// SplitMix64: tiny, fast, and stable across crate versions, so saves and tests stay reproducible.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }

    /// Uniform in [0, 1).
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// SplitMix64's finaliser: a well-spread 64-bit hash of `z`.
pub(crate) fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Lattice value in [0, 1) for integer coordinates.
fn lattice(seed: u64, x: i64, z: i64) -> f64 {
    let h = mix(seed ^ mix((x as u64).wrapping_mul(0x632B_E59B_D9B4_E019) ^ (z as u64)));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Smooth value noise in [0, 1), one lattice cell per `scale` blocks.
fn value_noise(seed: u64, x: f64, z: f64, scale: f64) -> f64 {
    let (fx, fz) = (x / scale, z / scale);
    let (x0, z0) = (fx.floor(), fz.floor());
    let (tx, tz) = (fx - x0, fz - z0);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (sx, sz) = (s(tx), s(tz));
    let (ix, iz) = (x0 as i64, z0 as i64);
    let a = lattice(seed, ix, iz);
    let b = lattice(seed, ix + 1, iz);
    let c = lattice(seed, ix, iz + 1);
    let d = lattice(seed, ix + 1, iz + 1);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sz
}

/// Result of generation: the world and where the first dwarf appears.
pub struct Generated {
    pub world: World,
    pub spawn: Pos,
}

/// The widest and deepest world a new game may have (`check_size`): the largest measured
/// (docs/performance.md "Performance", world size).
const MAX_SIDE: i32 = 256;
/// The least a mountainside fits in.
pub const SMALLEST: Pos = Pos::new(24, 16, 16);

/// Whether `generate` takes this size, and why not in the player's words: at least `SMALLEST`, at most
/// `MAX_SIDE` across.
pub fn check_size(size: Pos) -> Result<(), String> {
    if size.x < SMALLEST.x || size.z < SMALLEST.z || size.y < SMALLEST.y {
        Err(format!(
            "world {} x {} with {} levels is too small for a mountainside: at least {} x {} \
             with {} levels",
            size.x, size.z, size.y, SMALLEST.x, SMALLEST.z, SMALLEST.y
        ))
    } else if size.x > MAX_SIDE || size.z > MAX_SIDE {
        Err(format!(
            "world {} x {} is too large: at most {MAX_SIDE} x {MAX_SIDE}",
            size.x, size.z
        ))
    } else {
        Ok(())
    }
}

/// Panics on a size `check_size` refuses. With `caverns`, sealed caverns are carved underground
/// (`carve_caverns`); without (the game's default), the ground under the surface is solid. Either
/// way the surface, strata, ramps and props are the same for a seed: the caverns are carved last,
/// from their own random stream.
pub fn generate(seed: u64, size: Pos, caverns: bool) -> Generated {
    generate_land(seed, size, caverns, Land::Broken)
}

/// How the lowland lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Land {
    /// Broad flats a level apart, with long even edges: a new game's (`calm_lowland`).
    Calm,
    /// Many small steps, dips and spurs: the land of the first versions, that the tests and the shots were made for.
    Broken,
}

/// `generate`, the lowland as `land` says.
pub fn generate_land(seed: u64, size: Pos, caverns: bool, land: Land) -> Generated {
    if let Err(e) = check_size(size) {
        panic!("{e}");
    }
    let mut world = World::new(size);
    let max_h = size.y - 4;
    let cliff_base = size.x / 2;

    // Column heights: the number of solid blocks from y = 0.
    let mut heights = vec![0i32; (size.x * size.z) as usize];
    let mut mountain = vec![false; heights.len()];
    let col = |x: i32, z: i32| (z * size.x + x) as usize;
    let calm = (land == Land::Calm).then(|| calm_lowland(seed, size));
    for z in 0..size.z {
        let cliff_x = cliff_base as f64 + 8.0 * (value_noise(seed ^ 1, 0.0, z as f64, 11.0) - 0.5);
        for x in 0..size.x {
            let (xf, zf) = (x as f64, z as f64);
            let roll =
                0.7 * value_noise(seed ^ 2, xf, zf, 9.0) + 0.3 * value_noise(seed ^ 3, xf, zf, 4.0);
            let low = match &calm {
                Some(calm) => calm[col(x, z)],
                None => 5 + (roll * 3.0) as i32,
            };
            let d = xf - cliff_x;
            let h = if d < 0.0 {
                low
            } else {
                let rise = 5.0 + d * 0.4 + 3.0 * value_noise(seed ^ 4, xf, zf, 6.0);
                (low + rise as i32).min(max_h)
            };
            heights[col(x, z)] = h;
            mountain[col(x, z)] = d >= 0.0;
        }
    }

    for z in 0..size.z {
        for x in 0..size.x {
            let h = heights[col(x, z)];
            let is_mountain = mountain[col(x, z)];
            // Grass patches on the slope only where the ground is not a ledge edge.
            let flat = HORIZONTAL.iter().all(|&(dx, dz)| {
                let (nx, nz) = (x + dx, z + dz);
                nx < 0
                    || nz < 0
                    || nx >= size.x
                    || nz >= size.z
                    || (heights[col(nx, nz)] - h).abs() <= 1
            });
            let slope_grass = flat && value_noise(seed ^ 5, x as f64, z as f64, 5.0) > 0.55;
            for y in 0..h {
                let depth = h - 1 - y;
                let kind = if is_mountain {
                    if depth == 0 && slope_grass {
                        BlockKind::Grass
                    } else {
                        BlockKind::Rock
                    }
                } else {
                    match depth {
                        0 => BlockKind::Grass,
                        1..=3 => BlockKind::Dirt,
                        _ => BlockKind::Rock,
                    }
                };
                world.set(Pos::new(x, y, z), kind);
            }
        }
    }

    place_ramps(&mut world, &heights);
    let spawn = find_spawn(&world, &heights, size);

    let mut rng = Rng::new(seed ^ 0xD1CE);
    for z in 0..size.z {
        for x in 0..size.x {
            let p = Pos::new(x, heights[col(x, z)], z);
            let roll = rng.next_f64();
            let near_spawn = (p.x - spawn.x).abs() <= 2 && (p.z - spawn.z).abs() <= 2;
            if near_spawn
                || !world.is_floor(p)
                || has_object_near(&world, p)
                || next_to_ramp(&world, p)
            {
                continue;
            }
            let kind = if mountain[col(x, z)] {
                (roll < 0.02).then_some(ObjectKind::Boulder)
            } else if roll < 0.04 {
                (land == Land::Broken || !has_tree_near(&world, p)).then_some(ObjectKind::Tree)
            } else if roll < 0.05 {
                Some(ObjectKind::Boulder)
            } else {
                None
            };
            if let Some(kind) = kind {
                world.add_object(kind, p);
            }
        }
    }

    settle_ramps(&mut world, &mountain);
    if caverns {
        carve_caverns(&mut world, &heights, seed);
    }
    Generated { world, spawn }
}

/// Whether a tree stands so near `p` that the crown of another there would go through its own.
fn has_tree_near(world: &World, p: Pos) -> bool {
    world.objects().iter().any(|o| {
        let (dx, dz) = (o.pos.x - p.x, o.pos.z - p.z);
        o.kind == ObjectKind::Tree && dx * dx + dz * dz < CROWNS_APART * CROWNS_APART
    })
}

/// How far apart the trees of the calm land stand at least, in cells.
const CROWNS_APART: i32 = 3;

/// The fewest cells a flat or a hollow of the calm lowland has.
const CALM_LEAST: usize = 40;
/// How far apart two edges of it keep, in cells: a flat floor between the slopes on both.
const CALM_APART: i32 = 4;

/// The heights of a lowland easy to read: from broad noise alone, each level's edge evened out (a cell goes with most of
/// those round it), nothing narrower than three cells, no small bump or hollow, and room between one edge and the next.
fn calm_lowland(seed: u64, size: Pos) -> Vec<i32> {
    let (w, d) = (size.x, size.z);
    let index = |x: i32, z: i32| (z * w + x) as usize;
    // Past the world's sides it goes on as at them.
    let at = |of: &[bool], x: i32, z: i32| of[index(x.clamp(0, w - 1), z.clamp(0, d - 1))];
    let around = |of: &[bool], r: i32, takes: &dyn Fn(i32) -> bool| -> Vec<bool> {
        let cells = (0..d).flat_map(|z| (0..w).map(move |x| (x, z)));
        cells
            .map(|(x, z)| {
                let near = (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)));
                takes(near.filter(|&(dx, dz)| at(of, x + dx, z + dz)).count() as i32)
            })
            .collect()
    };
    let all = |r: i32| (2 * r + 1) * (2 * r + 1);
    let shrink = |of: &[bool], r: i32| around(of, r, &|n| n == all(r));
    let grow = |of: &[bool], r: i32| around(of, r, &|n| n > 0);
    let even = |of: &[bool], r: i32| around(of, r, &|n| 2 * n > all(r));
    let mut heights = vec![5; (w * d) as usize];
    let mut under = vec![true; heights.len()];
    for level in 1..=2 {
        let mut over: Vec<bool> = (0..d)
            .flat_map(|z| (0..w).map(move |x| (x as f64, z as f64)))
            .map(|(x, z)| {
                let roll = 0.75 * value_noise(seed ^ 2, x, z, 24.0)
                    + 0.25 * value_noise(seed ^ 3, x, z, 12.0);
                roll * 3.0 >= level as f64
            })
            .collect();
        for r in [3, 3, 2, 2] {
            over = even(&over, r);
        }
        over = grow(&shrink(&over, 1), 1);
        over = shrink(&grow(&over, 1), 1);
        for up in [true, false] {
            drop_small(&mut over, w, up);
        }
        let room = shrink(&under, CALM_APART);
        for (i, over) in over.iter_mut().enumerate() {
            *over &= level == 1 || room[i];
            heights[i] += *over as i32;
        }
        under = over;
    }
    heights
}

/// Turns the groups of fewer than `CALM_LEAST` cells that are `up` in `of`, `w` wide, over to what is round them.
fn drop_small(of: &mut [bool], w: i32, up: bool) {
    let mut seen = vec![false; of.len()];
    for start in 0..of.len() {
        if seen[start] || of[start] != up {
            continue;
        }
        let mut group = vec![start];
        seen[start] = true;
        let mut next = 0;
        while let Some(&i) = group.get(next) {
            next += 1;
            let (x, z) = (i as i32 % w, i as i32 / w);
            for (dx, dz) in HORIZONTAL {
                let j = (z + dz) * w + x + dx;
                if x + dx < 0 || x + dx >= w || j < 0 || j >= of.len() as i32 {
                    continue;
                }
                let j = j as usize;
                if of[j] == up && !seen[j] {
                    seen[j] = true;
                    group.push(j);
                }
            }
        }
        if group.len() < CALM_LEAST {
            for i in group {
                of[i] = !up;
            }
        }
    }
}

/// A ramp's sides cannot be walked or climbed over, so a ramp can cut a cell off that the plain
/// step there let through (a pit between two ramp sides and a tree, say). Every ramp whose cell,
/// as a plain step, had a move to some cell it can no longer reach nearby goes back to a plain
/// step; true if any did. Run until it returns false, the land is then at least as connected as
/// with no ramps at all.
fn keep_paths_open(world: &mut World) -> bool {
    let mut removed = false;
    let ramps: Vec<(Pos, Dir)> = world.ramps().collect();
    for (p, d) in ramps {
        let kind = world.get(p);
        world.set(p, BlockKind::Air);
        let before: Vec<Pos> = moves(world, p).map(|(n, _)| n).collect();
        world.set_ramp(p, kind, d);
        if !before.iter().all(|&n| reaches_near(world, p, n, 8)) {
            world.set(p, BlockKind::Air);
            removed = true;
        }
    }
    removed
}

/// `to` can be reached from `from` without going more than `r` columns away from it.
fn reaches_near(world: &World, from: Pos, to: Pos, r: i32) -> bool {
    let mut seen = HashSet::from([from]);
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        if p == to {
            return true;
        }
        for (n, _) in moves(world, p) {
            if (n.x - from.x).abs() <= r && (n.z - from.z).abs() <= r && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    false
}

/// Ramps on one-block steps. A ramp goes on top of a column of height `h` (in the air cell where
/// a dwarf would stand) when its neighbour on one side rises to exactly `h + 1` (the ramp leans
/// on it and leads up onto it) and its neighbour on the opposite side is exactly `h` (flat ground
/// leads onto it). So every ramp joins two floors one level apart, and a rise of two or more
/// (the cliff, the steep bits of the slope) never gets one: cliffs stay cliffs. Candidates that
/// share their direction with more side neighbours go first, so a long step becomes one wide,
/// straight slope; a candidate whose foot or top is already a ramp, or that is the foot or top of
/// one, is dropped, so each ramp keeps a floor at both ends. The ramp is made of the block under
/// it (grass on the lowland, rock or grass on the mountain).
///
/// `settle_ramps` then thins them on the mountain and where they would block a way through.
fn place_ramps(world: &mut World, heights: &[i32]) {
    let size = world.size();
    let height = |x: i32, z: i32| {
        (x >= 0 && z >= 0 && x < size.x && z < size.z).then(|| heights[(z * size.x + x) as usize])
    };
    let cell = |x: i32, z: i32| Pos::new(x, heights[(z * size.x + x) as usize], z);
    let qualifies = |x: i32, z: i32, d: Dir| {
        let (dx, dz) = d.delta();
        let h = heights[(z * size.x + x) as usize];
        h > 0
            && h + 1 < size.y
            && height(x + dx, z + dz) == Some(h + 1)
            && height(x - dx, z - dz) == Some(h)
    };
    // (side neighbours sharing the direction, storage order, cell, direction)
    let mut candidates = Vec::new();
    for z in 0..size.z {
        for x in 0..size.x {
            for d in Dir::ALL {
                if !qualifies(x, z, d) {
                    continue;
                }
                let (dx, dz) = d.delta();
                let shared = [(dz, dx), (-dz, -dx)]
                    .iter()
                    .filter(|&&(sx, sz)| {
                        height(x + sx, z + sz) == height(x, z) && qualifies(x + sx, z + sz, d)
                    })
                    .count();
                candidates.push((shared, candidates.len(), cell(x, z), d));
            }
        }
    }
    candidates.sort_by_key(|&(shared, order, _, _)| (std::cmp::Reverse(shared), order));
    let (mut ramps, mut ends) = (HashSet::new(), HashSet::new());
    for (_, _, p, d) in candidates {
        let (foot, top) = (d.opposite().step(p, 0), d.step(p, 1));
        if ramps.contains(&p) || ends.contains(&p) || ramps.contains(&foot) || ramps.contains(&top)
        {
            continue;
        }
        let kind = world.get(p.down());
        world.set_ramp(p, kind, d);
        ramps.insert(p);
        ends.extend([foot, top]);
    }
}

/// Cavern seeds tried on a world of `DEFAULT_SIZE`'s area, and as many per area on any other;
/// most are dropped (too shallow, or by the depth roll).
const CAVERN_TRIES: i64 = 40;
/// Solid blocks kept between a cavern and the surface above it and beside it.
const CAVERN_ROOF: i32 = 2;

/// Caverns: open pockets of air in the rock, more and larger the deeper they are, none joined to
/// the surface. Each try picks a column and a height in it; at depth `d` (blocks under the
/// column's surface) it is kept with chance `(d - 2) / 16`, and carves a flat ellipsoid of
/// horizontal radius `1.5 + d / 4` and vertical radius `1 + d / 12` (both with a little noise).
/// A cavern block keeps `CAVERN_ROOF` solid blocks under the surface of its own and its 8
/// neighbouring columns, stays 2 blocks from the world's sides and above the bedrock layer: so
/// no cavern block is within one block (in any direction, diagonals too) of open ground, and
/// the colony does not see any at the start (see `known`). Its own random stream, so the
/// surface, ramps and props do not change with it.
fn carve_caverns(world: &mut World, heights: &[i32], seed: u64) {
    let size = world.size();
    let col = |x: i32, z: i32| heights[(z * size.x + x) as usize];
    // The highest a cavern block may be in column (x, z), if it may be there at all.
    let ceiling = |x: i32, z: i32| {
        if x < 2 || z < 2 || x >= size.x - 2 || z >= size.z - 2 {
            return None;
        }
        let lowest = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| col(x + dx, z + dz)))
            .min()
            .expect("nine columns");
        Some(lowest - CAVERN_ROOF - 1).filter(|&c| c >= 1)
    };
    let mut rng = Rng::new(seed ^ 0xCA7E_2025);
    let mut below = |n: i32| (rng.next_u64() % n as u64) as i32;
    let area = |s: Pos| i64::from(s.x) * i64::from(s.z);
    for _ in 0..CAVERN_TRIES * area(size) / area(DEFAULT_SIZE) {
        let (x, z) = (2 + below(size.x - 4), 2 + below(size.z - 4));
        let Some(top) = ceiling(x, z) else {
            continue;
        };
        let y = 1 + below(top);
        let depth = col(x, z) - y;
        let (keep, wide, tall) = (below(16), below(4), below(4));
        if keep >= depth - 2 {
            continue;
        }
        let r = 1.5 + depth as f64 / 4.0 + wide as f64 * 0.25;
        let ry = 1.0 + depth as f64 / 12.0 + tall as f64 * 0.15;
        let (rx, ryi) = (r.ceil() as i32, ry.ceil() as i32);
        for dy in -ryi..=ryi {
            for dz in -rx..=rx {
                for dx in -rx..=rx {
                    let (fx, fy, fz) = (dx as f64 / r, dy as f64 / ry, dz as f64 / r);
                    let p = Pos::new(x + dx, y + dy, z + dz);
                    if fx * fx + fy * fy + fz * fz <= 1.0
                        && world.in_bounds(p)
                        && ceiling(p.x, p.z).is_some_and(|c| p.y >= 1 && p.y <= c)
                    {
                        world.set(p, BlockKind::Air);
                    }
                }
            }
        }
    }
}

/// Ramps a mountain ramp needs in its row (itself included) to stay, unless it is on a path.
const MOUNTAIN_ROW: usize = 3;

/// Thins the ramps until both rules hold. On the mountain the broken ground gives many short
/// steps, and short ramps there read as noise: only ramps in a row of `MOUNTAIN_ROW` or more, or
/// on a path (one's top is another's foot), stay; the others go back to plain one-block steps,
/// which a dwarf climbs. The lowland keeps them all. And no ramp may block a way through
/// (`keep_paths_open`). Each removal can break the other rule for a neighbour, so this repeats
/// until nothing changes.
fn settle_ramps(world: &mut World, mountain: &[bool]) {
    let width = world.size().x;
    loop {
        let short: Vec<Pos> = world
            .ramps()
            .filter(|&(p, d)| {
                mountain[(p.z * width + p.x) as usize] && !in_row_or_path(world, p, d)
            })
            .map(|(p, _)| p)
            .collect();
        for &p in &short {
            world.set(p, BlockKind::Air);
        }
        if !keep_paths_open(world) && short.is_empty() {
            break;
        }
    }
}

/// The ramp at `p` rising `d` is in a row of `MOUNTAIN_ROW` ramps rising the same way, or
/// another ramp leads on from its top or onto its foot.
pub fn in_row_or_path(world: &World, p: Pos, d: Dir) -> bool {
    let (dx, dz) = d.delta();
    let run = |sx: i32, sz: i32| {
        (1..)
            .take_while(|&i| world.ramp(p.offset(sx * i, 0, sz * i)) == Some(d))
            .count()
    };
    let row = 1 + run(dz, dx) + run(-dz, -dx);
    let (top, foot) = (d.step(p, 1), d.opposite().step(p, 0));
    let path = Dir::ALL.into_iter().any(|d2| {
        world.ramp(d2.step(top, 0)) == Some(d2)
            || world.ramp(d2.opposite().step(foot, -1)) == Some(d2)
    });
    row >= MOUNTAIN_ROW || path
}

/// Some ramp leads onto `p` (its foot or its top), so a tree or boulder there would block it.
fn next_to_ramp(world: &World, p: Pos) -> bool {
    Dir::ALL
        .into_iter()
        .any(|d| world.ramp(d.step(p, 0)).is_some() || world.ramp(d.step(p, -1)).is_some())
}

fn has_object_near(world: &World, p: Pos) -> bool {
    world
        .objects()
        .iter()
        .any(|o| (o.pos.x - p.x).abs() <= 1 && (o.pos.z - p.z).abs() <= 1)
}

/// A lowland cell a few blocks in front of the cliff, middle of the map.
fn find_spawn(world: &World, heights: &[i32], size: Pos) -> Pos {
    let (cx, cz) = (size.x / 4, size.z / 2);
    for r in 0..size.x.max(size.z) {
        for dz in -r..=r {
            for dx in -r..=r {
                let (x, z) = (cx + dx, cz + dz);
                if x < 0 || z < 0 || x >= size.x || z >= size.z {
                    continue;
                }
                let p = Pos::new(x, heights[(z * size.x + x) as usize], z);
                if world.is_floor(p) && world.object_at(p).is_none() {
                    return p;
                }
            }
        }
    }
    panic!("generated world has no standable cell");
}
