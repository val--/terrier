//! How much of the day's light reaches each open cell under ground: all of it under the open sky, down to
//! where the ground was; less for each level down a shaft (little lost in a wide pit, much down a ladder's hole);
//! then from cell to cell, fainter the farther from the opening, round corners too. For the level cut's look
//! (`view3d::CUT_SHADER`, `TerrierView::figure_fade_at`): the game's rules know nothing of it.

use std::collections::VecDeque;

use terrier_sim::{Pos, World};

/// What is kept of the light a level further down a hole one block wide, and down an open pit.
const SHAFT: f32 = 0.82;
const PIT: f32 = 0.98;
/// What is kept from a cell to the next one, whichever way, out of the sky's sight.
pub const SPREAD: f32 = 0.74;
/// Less than this is none.
const LEAST: f32 = 0.02;

#[derive(Default)]
pub struct Daylight {
    size: (i32, i32, i32),
    /// Of each cell, x first, then z, then y; 0 in full blocks.
    of: Vec<f32>,
}

impl Daylight {
    /// `grounds`: the ground's height over each column as the world was made (`TerrierSim::grounds`).
    pub fn new(world: &World, grounds: &[i32]) -> Self {
        let size = world.size();
        let mut day = Self {
            size: (size.x, size.y, size.z),
            of: vec![0.0; (size.x * size.y * size.z) as usize],
        };
        // Of each column, the lowest cell the sky is seen from.
        let sky: Vec<i32> = (0..size.z)
            .flat_map(|z| (0..size.x).map(move |x| (x, z)))
            .map(|(x, z)| {
                let full = |y: &i32| world.is_full(Pos::new(x, *y, z));
                (0..size.y).rev().find(full).map_or(0, |y| y + 1)
            })
            .collect();
        let column = |x: i32, z: i32| (z * size.x + x) as usize;
        let around = [-1, 0, 1].map(|z| [-1, 0, 1].map(|x| (x, z)));
        let mut lit = VecDeque::new();
        // Over all the ground there is nothing to work out.
        let top = sky.iter().copied().max().unwrap_or(0);
        day.of[(top * size.x * size.z) as usize..].fill(1.0);
        for z in 0..size.z {
            for x in 0..size.x {
                let from = sky[column(x, z)];
                let ground = grounds[column(x, z)];
                let beside = (around.iter().flatten())
                    .map(|(dx, dz)| (x + dx, z + dz))
                    .filter(|&(x, z)| x >= 0 && z >= 0 && x < size.x && z < size.z)
                    .map(|(x, z)| sky[column(x, z)]);
                // Only what has a cell out of the sky's sight beside it can light one.
                let edge = beside.clone().max().unwrap_or(0);
                let mut light = 1.0;
                for y in (from..top).rev() {
                    if y < ground {
                        let open = beside.clone().filter(|&sky| sky <= y).count();
                        light *= SHAFT + (PIT - SHAFT) * (open as f32 - 1.0) / 8.0;
                    }
                    let p = Pos::new(x, y, z);
                    let i = day.index(p).expect("in the world");
                    day.of[i] = light;
                    if y < edge {
                        lit.push_back(p);
                    }
                }
            }
        }
        let slant = SPREAD.powf(1.41);
        while let Some(p) = lit.pop_front() {
            let light = day.of[day.index(p).expect("in the world")];
            if light * SPREAD <= LEAST {
                continue;
            }
            let free = |x: i32, z: i32| {
                let q = Pos::new(p.x + x, p.y, p.z + z);
                world.in_bounds(q) && !world.is_full(q)
            };
            for (dx, dz) in around.into_iter().flatten().filter(|&way| way != (0, 0)) {
                let aslant = dx != 0 && dz != 0;
                if free(dx, dz) && (!aslant || (free(dx, 0) && free(0, dz))) {
                    let kept = if aslant { slant } else { SPREAD };
                    let q = Pos::new(p.x + dx, p.y, p.z + dz);
                    day.brighten(q, light * kept, &mut lit);
                }
            }
            for q in [p.up(), p.down()] {
                if world.in_bounds(q) && !world.is_full(q) {
                    day.brighten(q, light * SPREAD, &mut lit);
                }
            }
        }
        day
    }

    fn brighten(&mut self, p: Pos, light: f32, lit: &mut VecDeque<Pos>) {
        let Some(i) = self.index(p) else { return };
        if light > LEAST && light > self.of[i] + 1e-4 {
            self.of[i] = light;
            lit.push_back(p);
        }
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let (x, y, z) = self.size;
        (p.x >= 0 && p.y >= 0 && p.z >= 0 && p.x < x && p.y < y && p.z < z)
            .then(|| ((p.y * z + p.z) * x + p.x) as usize)
    }

    /// 0 to 1; 1 over the world.
    pub fn at(&self, p: Pos) -> f32 {
        if p.y >= self.size.1 {
            return 1.0;
        }
        self.index(p).map_or(0.0, |i| self.of[i])
    }

    /// Of the cells at height `y`, row by row, 0 to 255: the shader's texture.
    pub fn level(&self, y: i32) -> Vec<u8> {
        (0..self.size.2)
            .flat_map(|z| (0..self.size.0).map(move |x| Pos::new(x, y, z)))
            .map(|p| (self.at(p) * 255.0).round() as u8)
            .collect()
    }

    /// At a point of the cells at height `y`, passing from cell to cell as the shader has it; full blocks do not count.
    pub fn between(&self, world: &World, x: f32, y: i32, z: f32) -> f32 {
        let (left, back) = ((x - 0.5).floor(), (z - 0.5).floor());
        let (fx, fz) = (x - 0.5 - left, z - 0.5 - back);
        let (mut sum, mut all) = (0.0, 0.0);
        for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
            for (dz, wz) in [(0, 1.0 - fz), (1, fz)] {
                let p = Pos::new(left as i32 + dx, y, back as i32 + dz);
                if world.in_bounds(p) && !world.is_full(p) {
                    sum += self.at(p) * wx * wz;
                    all += wx * wz;
                }
            }
        }
        if all > 1e-3 { sum / all } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::BlockKind;

    /// Rock up to height 6 in a world 16 wide, `dug` out of it.
    fn dug(dug: &[Pos]) -> Daylight {
        let mut world = World::new(Pos::new(16, 16, 16));
        for (x, y, z) in
            (0..16).flat_map(|x| (0..6).flat_map(move |y| (0..16).map(move |z| (x, y, z))))
        {
            world.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        for &p in dug {
            world.set(p, BlockKind::Air);
        }
        Daylight::new(&world, &[6; 256])
    }

    #[test]
    fn a_hole_lets_less_and_less_light_down() {
        let shaft: Vec<Pos> = (2..6).map(|y| Pos::new(8, y, 8)).collect();
        let tunnel: Vec<Pos> = (9..16).map(|x| Pos::new(x, 2, 8)).collect();
        let day = dug(&[shaft, tunnel].concat());
        assert_eq!(day.at(Pos::new(3, 6, 3)), 1.0, "outdoors");
        for y in 2..6 {
            let (over, here) = (day.at(Pos::new(8, y + 1, 8)), day.at(Pos::new(8, y, 8)));
            assert!(here < over && here > 0.3, "{here} under {over}");
        }
        for x in 9..16 {
            let (before, here) = (day.at(Pos::new(x - 1, 2, 8)), day.at(Pos::new(x, 2, 8)));
            assert!(here < before && here > 0.0, "{here} after {before}");
        }
        assert!(day.at(Pos::new(15, 2, 8)) < 0.08, "dark at the end");
    }

    #[test]
    fn a_wide_pit_stays_light_and_a_sealed_cave_dark() {
        let pit: Vec<Pos> = (5..10)
            .flat_map(|x| (5..10).flat_map(move |z| (2..6).map(move |y| Pos::new(x, y, z))))
            .collect();
        let day = dug(&pit);
        assert!(day.at(Pos::new(7, 2, 7)) > 0.85);
        let day = dug(&[Pos::new(7, 2, 7), Pos::new(8, 2, 7)]);
        assert_eq!(day.at(Pos::new(7, 2, 7)), 0.0);
    }
}
