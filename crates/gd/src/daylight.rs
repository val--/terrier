//! How much of the day's light reaches each open cell under ground: all of it under the open sky, down to
//! where the ground was; less for each level down a shaft (little lost in a wide pit, much down a ladder's hole);
//! then from cell to cell, fainter the farther from the opening, round corners too. For the level cut's look
//! (`view3d::CUT_SHADER`, `TerrierView::figure_fade_at`): the game's rules know nothing of it.

use std::collections::VecDeque;

use terrier_sim::{Pos, World};

use crate::tiles::TileStamps;

/// What is kept of the light a level further down a hole one block wide, and down an open pit.
const SHAFT: f32 = 0.82;
const PIT: f32 = 0.98;
/// What is kept from a cell to the next one, whichever way, out of the sky's sight.
pub const SPREAD: f32 = 0.74;
/// Less than this is none.
const LEAST: f32 = 0.02;

/// A column and those round it, row by row.
const AROUND: [(i32, i32); 9] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (0, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// How many columns away a changed column can change the light: what is left of it after as many steps is under `LEAST`, and
/// the sky's own light reads the columns beside (`Daylight::lit_by_sky`).
const REACH: i32 = 13;

#[derive(Default)]
pub struct Daylight {
    size: (i32, i32, i32),
    /// Of each cell, x first, then z, then y; 0 in full blocks.
    of: Vec<f32>,
    /// What it was worked out from: the full blocks, cell by cell as `of`; per column, the lowest cell the sky is seen from, and the
    /// ground's height as the world was made; the stamps of its tiles.
    full: Vec<bool>,
    sky: Vec<i32>,
    grounds: Vec<i32>,
    stamps: Vec<u64>,
    /// Over all the ground: nothing to work out from there up.
    top: i32,
}

impl Daylight {
    /// Brings it up to date with `world`, in the columns a change since the last time can reach (`stamps`: where to look for one); true when
    /// something changed. What it comes to is the same as worked out anew: each cell has the most light any way from the sky leaves it.
    /// `grounds`: the ground's height over each column as the world was made (`TerrierSim::grounds`).
    pub fn sync(&mut self, world: &World, grounds: &[i32], stamps: &TileStamps) -> bool {
        let size = world.size();
        let columns = (size.x * size.z) as usize;
        let anew = self.size != (size.x, size.y, size.z) || self.grounds != grounds;
        if anew {
            let cells = columns * size.y as usize;
            *self = Self {
                size: (size.x, size.y, size.z),
                of: vec![0.0; cells],
                full: vec![false; cells],
                sky: vec![0; columns],
                grounds: grounds.to_vec(),
                ..Self::default()
            };
        }
        let mut changed = Vec::new();
        for (i, stamp) in stamps.stamps().iter().enumerate() {
            if self.stamps.get(i) != Some(stamp) {
                changed.extend(stamps.area(i).columns().filter(|&at| self.look(world, at)));
            }
        }
        self.stamps = stamps.stamps().to_vec();
        if changed.is_empty() && !anew {
            return false;
        }
        let top = self.sky.iter().copied().max().unwrap_or(0);
        let mut stale = vec![anew || top != self.top; columns];
        self.top = top;
        for (x, z) in changed {
            let near = (z - REACH).max(0)..(z + REACH + 1).min(size.z);
            for row in near.map(|z| z * size.x) {
                let (from, to) = ((x - REACH).max(0), (x + REACH + 1).min(size.x));
                stale[(row + from) as usize..(row + to) as usize].fill(true);
            }
        }
        self.light(&stale);
        true
    }

    /// Looks at the blocks of a column again: whether a full one came or went.
    fn look(&mut self, world: &World, (x, z): (i32, i32)) -> bool {
        let mut changed = false;
        for y in 0..self.size.1 {
            let i = self.cell(x, y, z);
            let full = world.is_full(Pos::new(x, y, z));
            changed |= self.full[i] != full;
            self.full[i] = full;
        }
        if changed {
            let full = |y: &i32| self.full[self.cell(x, *y, z)];
            let sky = (0..self.size.1).rev().find(full).map_or(0, |y| y + 1);
            let column = self.column(x, z);
            self.sky[column] = sky;
        }
        changed
    }

    /// Works out the light of the `stale` columns, the others giving them theirs.
    fn light(&mut self, stale: &[bool]) {
        let mut lit = VecDeque::new();
        let mut sky = vec![0.0; self.size.1 as usize];
        for z in 0..self.size.2 {
            for x in 0..self.size.0 {
                let beside = |dx: i32, dz: i32| {
                    ((0..self.size.0).contains(&(x + dx)) && (0..self.size.2).contains(&(z + dz)))
                        .then(|| self.column(x + dx, z + dz))
                };
                let around = AROUND.map(|(dx, dz)| beside(dx, dz));
                let stands = stale[self.column(x, z)];
                if !stands && !around.iter().flatten().any(|&i| stale[i]) {
                    continue;
                }
                self.lit_by_sky(x, z, &around, &mut sky);
                if stands {
                    for y in 0..self.size.1 {
                        let i = self.cell(x, y, z);
                        self.of[i] = sky[y as usize];
                    }
                }
                // The sky's light goes on only from beside a cell out of its sight; what a cell of the others has more than the sky
                // gives it came from beside, and goes on wherever it is.
                let edge = (around.iter().flatten().map(|&i| self.sky[i])).max();
                let edge = edge.unwrap_or(0).min(self.top);
                for y in (0..self.top).rev() {
                    let light = self.of[self.cell(x, y, z)];
                    if light > 0.0 && (y < edge || light > sky[y as usize]) {
                        lit.push_back(Pos::new(x, y, z));
                    }
                }
            }
        }
        let slant = SPREAD.powf(1.41);
        while let Some(p) = lit.pop_front() {
            let light = self.of[self.cell(p.x, p.y, p.z)];
            if light * SPREAD <= LEAST {
                continue;
            }
            let free =
                |x: i32, z: i32| (self.index(p.offset(x, 0, z))).is_some_and(|i| !self.full[i]);
            let ways = AROUND.map(|(dx, dz)| {
                let aslant = dx != 0 && dz != 0;
                let open =
                    (dx, dz) != (0, 0) && free(dx, dz) && (!aslant || (free(dx, 0) && free(0, dz)));
                open.then(|| (p.offset(dx, 0, dz), if aslant { slant } else { SPREAD }))
            });
            let up_down = [p.up(), p.down()].map(|q| Some((q, SPREAD)));
            for (q, kept) in ways.into_iter().chain(up_down).flatten() {
                self.brighten(q, light * kept, &mut lit);
            }
        }
    }

    /// The light the sky itself gives the column, into `lit` from the bottom up, `around` it (`AROUND`) those there are.
    fn lit_by_sky(&self, x: i32, z: i32, around: &[Option<usize>; 9], lit: &mut [f32]) {
        let column = self.column(x, z);
        let (from, ground) = (self.sky[column], self.grounds[column]);
        let mut light = 1.0;
        for y in (0..self.size.1).rev() {
            if y < from {
                light = 0.0;
            } else if y < self.top && y < ground {
                let open = (around.iter().flatten()).filter(|&&i| self.sky[i] <= y);
                light *= SHAFT + (PIT - SHAFT) * (open.count() as f32 - 1.0) / 8.0;
            }
            lit[y as usize] = light;
        }
    }

    fn brighten(&mut self, p: Pos, light: f32, lit: &mut VecDeque<Pos>) {
        let Some(i) = self.index(p).filter(|&i| !self.full[i]) else {
            return;
        };
        if light > LEAST && light > self.of[i] {
            self.of[i] = light;
            lit.push_back(p);
        }
    }

    fn column(&self, x: i32, z: i32) -> usize {
        (z * self.size.0 + x) as usize
    }

    /// Of a cell in the world.
    fn cell(&self, x: i32, y: i32, z: i32) -> usize {
        ((y * self.size.2 + z) * self.size.0 + x) as usize
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let (x, y, z) = self.size;
        (p.x >= 0 && p.y >= 0 && p.z >= 0 && p.x < x && p.y < y && p.z < z)
            .then(|| self.cell(p.x, p.y, p.z))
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
    use crate::tiles::Area;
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
        anew(&world, &[6; 256])
    }

    fn anew(world: &World, grounds: &[i32]) -> Daylight {
        let mut day = Daylight::default();
        assert!(day.sync(world, grounds, &TileStamps::new(world.size(), 1)));
        day
    }

    /// A world being dug, with its light brought up to date from one change to the next, as `TerrierView` keeps it.
    struct Kept {
        world: World,
        grounds: Vec<i32>,
        stamps: TileStamps,
        version: u64,
        day: Daylight,
    }

    impl Kept {
        /// Rock up to `ground` over each column.
        fn new(size: Pos, ground: impl Fn(i32, i32) -> i32) -> Self {
            let mut world = World::new(size);
            let mut grounds = Vec::new();
            for (x, z) in Area::whole(size).columns() {
                grounds.push(ground(x, z));
                for y in 0..ground(x, z) {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
            let (stamps, day) = (TileStamps::new(size, 1), Daylight::default());
            let mut kept = Self {
                world,
                grounds,
                stamps,
                version: 1,
                day,
            };
            assert!(kept.sync());
            kept
        }

        /// Makes the blocks from `low` to `high`, both in, those there are, of `kind`; the light is not brought up to date.
        fn set(&mut self, low: (i32, i32, i32), high: (i32, i32, i32), kind: BlockKind) {
            self.version += 1;
            for (x, z) in (low.2..=high.2).flat_map(|z| (low.0..=high.0).map(move |x| (x, z))) {
                if !self.world.in_bounds(Pos::new(x, 0, z)) {
                    continue;
                }
                for y in low.1..=high.1 {
                    self.world.set(Pos::new(x, y, z), kind);
                }
                self.stamps.mark([(x, z)], self.version);
            }
        }

        fn sync(&mut self) -> bool {
            self.day.sync(&self.world, &self.grounds, &self.stamps)
        }

        /// Brings the light up to date: it is, cell for cell, the one worked out anew, as a loaded game has it.
        fn check(&mut self, when: &str) {
            self.sync();
            let fresh = anew(&self.world, &self.grounds);
            let off = (self.day.of.iter().zip(&fresh.of)).position(|(kept, fresh)| kept != fresh);
            if let Some(i) = off {
                let (at, (wide, _, deep)) = (i as i32, self.day.size);
                let (x, y, z) = (at % wide, at / wide / deep, at / wide % deep);
                let (kept, fresh) = (self.day.of[i], fresh.of[i]);
                panic!("{when}: {kept} at x {x} y {y} z {z}, anew {fresh}");
            }
        }
    }

    /// Along the world's edge an open pit darkens faster than one column in: deep down, what a block left on its floor has lit beside it is
    /// brighter there than the sky's own light, and passes on, in the sky's sight all the way.
    #[test]
    fn deep_in_a_pit_on_the_worlds_edge_it_is_the_light_worked_out_anew() {
        for depth in [10, 14, 20, 30] {
            let mut kept = Kept::new(Pos::new(48, 48, 24), |_, _| 36);
            let floor = 36 - depth;
            kept.set((4, floor, 0), (43, 35, 8), BlockKind::Air);
            kept.set((24, floor, 1), (24, floor, 1), BlockKind::Rock);
            kept.check("the pit");
            for x in 4..44 {
                for kind in [BlockKind::Air, BlockKind::Rock] {
                    kept.set((x, floor - 1, 0), (x, floor - 1, 0), kind);
                    kept.check(&format!("{depth} deep, {kind:?} at {x}"));
                }
            }
        }
    }

    /// Digs, fills and roofs all over a world of hills, some of them many at once: the light brought up to date each time is, cell for cell,
    /// the one worked out anew, darker where an opening closed too.
    #[test]
    fn brought_up_to_date_it_is_the_light_worked_out_anew() {
        let size = Pos::new(70, 24, 60);
        let mut world = World::new(size);
        let ground = |x: i32, z: i32| 9 + (x / 11 + z / 13) % 4 + i32::from(x > 50) * 3;
        for (x, z) in Area::whole(size).columns() {
            for y in 0..ground(x, z) {
                world.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
        let grounds: Vec<i32> = (Area::whole(size).columns())
            .map(|(x, z)| ground(x, z))
            .collect();
        let mut stamps = TileStamps::new(size, 1);
        let mut day = Daylight::default();
        assert!(day.sync(&world, &grounds, &stamps));
        assert!(!day.sync(&world, &grounds, &stamps), "nothing changed");
        let mut seed = 7u64;
        let mut any = |n: i32| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) % n as u64) as i32
        };
        let mut lit_underground = 0;
        for round in 0..160u64 {
            // A shaft, a tunnel, a hall, or one of them given its rock back; now and then two at once, or the highest ground off.
            for _ in 0..1 + any(2) {
                let (x, y, z) = (any(size.x), 1 + any(10), any(size.z));
                let (wide, high, deep) = match any(5) {
                    0 => (1, 14, 1),
                    1 => (2 + any(14), 1 + any(2), 1),
                    2 => (1, 1 + any(2), 2 + any(14)),
                    3 => (2 + any(5), 2, 2 + any(5)),
                    _ => (3, 14, 3),
                };
                let kind = if any(3) == 0 {
                    BlockKind::Rock
                } else {
                    BlockKind::Air
                };
                let mut columns = Vec::new();
                for (dx, dz) in (0..wide).flat_map(|dx| (0..deep).map(move |dz| (dx, dz))) {
                    for p in (0..high).map(|dy| Pos::new(x + dx, y + dy, z + dz)) {
                        if world.in_bounds(p) && p.y < 18 {
                            world.set(p, kind);
                            columns.push((p.x, p.z));
                        }
                    }
                }
                stamps.mark(columns, round + 2);
            }
            day.sync(&world, &grounds, &stamps);
            let fresh = anew(&world, &grounds);
            assert!(day.of == fresh.of, "round {round}");
            lit_underground += (Area::whole(size).columns().zip(&grounds))
                .filter(|((x, z), g)| (0.03..0.7).contains(&day.at(Pos::new(*x, **g - 4, *z))))
                .count();
        }
        assert!(lit_underground > 1000, "{lit_underground}");
        // A new game of the same size.
        let grounds = vec![4; grounds.len()];
        assert!(day.sync(&world, &grounds, &stamps));
        assert!(day.of == anew(&world, &grounds).of);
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
