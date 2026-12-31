//! What of a level's cut is the top of a hill, in its turf, and what is the land itself, cut into: earth. Engine-free.

use terrier_sim::{BlockKind, Pos, World};

use crate::mesher::is_turf;
use crate::tiles::TileStamps;

/// Per column of a level, row by row, whether its block there is a hill's top.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hills {
    wide: i32,
    tops: Vec<bool>,
}

impl Hills {
    /// A patch of blocks with their turf on is a hill where it stands on a meadow at least as wide as itself. A wider one, or
    /// one with no meadow round it, is the country, seen from just under its surface: green there, the ground round a stairwell
    /// read as a lawn.
    pub fn of(world: &World, level: i32) -> Hills {
        Ground::default().hills(world, level, &TileStamps::new(world.size(), 1))
    }

    fn from(size: Pos, turf: &[bool], meadow: &[bool]) -> Hills {
        let count = turf.len();
        let mut hills = Hills {
            wide: size.x,
            tops: vec![false; count],
        };
        if !turf.contains(&true) {
            return hills;
        }
        let (patch_of, widths) = patches(turf, size.x);
        let (meadow_of, meadows) = patches(meadow, size.x);
        let mut round: Vec<Vec<usize>> = vec![Vec::new(); widths.len()];
        for i in (0..count).filter(|&i| turf[i]) {
            for j in beside(i, size.x, count).filter(|&j| meadow[j]) {
                let near = &mut round[patch_of[i]];
                if !near.contains(&meadow_of[j]) {
                    near.push(meadow_of[j]);
                }
            }
        }
        let hill: Vec<bool> = (widths.iter().zip(&round))
            .map(|(&wide, near)| {
                !near.is_empty() && near.iter().map(|&m| meadows[m]).sum::<usize>() >= wide
            })
            .collect();
        for i in (0..count).filter(|&i| turf[i]) {
            hills.tops[i] = hill[patch_of[i]];
        }
        hills
    }

    /// Whether the block in column `(x, z)` is a hill's top.
    pub fn top(&self, x: i32, z: i32) -> bool {
        (0..self.wide).contains(&x)
            && z >= 0
            && (self.tops.get((z * self.wide + x) as usize)) == Some(&true)
    }

    /// The columns that are not the same in `other`, of the same world.
    pub fn changed<'a>(&'a self, other: &'a Hills) -> impl Iterator<Item = (i32, i32)> + 'a {
        (self.tops.iter().zip(&other.tops).enumerate())
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| (i as i32 % self.wide, i as i32 / self.wide))
    }
}

/// What the hills of a level are told from, looked at again only in the tiles where something changed.
#[derive(Default)]
pub struct Ground {
    level: i32,
    size: (i32, i32, i32),
    stamps: Vec<u64>,
    /// Per column: a block of the level with its turf on; grass under the open sky, on the level or lower, as nobody dug it.
    turf: Vec<bool>,
    meadow: Vec<bool>,
    hills: Hills,
}

impl Ground {
    /// `Hills::of`. `stamps`: those of `world`, which must have been the same one the last time but for what they tell.
    pub fn hills(&mut self, world: &World, level: i32, stamps: &TileStamps) -> Hills {
        let size = world.size();
        let anew = (self.level, self.size) != (level, (size.x, size.y, size.z));
        if anew {
            let columns = vec![false; (size.x * size.z) as usize];
            *self = Ground {
                level,
                size: (size.x, size.y, size.z),
                stamps: Vec::new(),
                turf: columns.clone(),
                meadow: columns,
                hills: Hills::default(),
            };
        }
        let mut changed = anew;
        for (i, stamp) in stamps.stamps().iter().enumerate() {
            if self.stamps.get(i) != Some(stamp) {
                for (x, z) in stamps.area(i).columns() {
                    changed |= self.look(world, Pos::new(x, level, z));
                }
            }
        }
        self.stamps = stamps.stamps().to_vec();
        if changed {
            self.hills = Hills::from(size, &self.turf, &self.meadow);
        }
        self.hills.clone()
    }

    /// Looks at a column again: whether it changed.
    fn look(&mut self, world: &World, p: Pos) -> bool {
        let turf = world.in_bounds(p) && is_turf(world, p);
        let meadow = world.in_bounds(p) && !world.is_full(p) && {
            let top = world.surface_level(p.x, p.z).unwrap_or(0) - 1;
            top <= p.y && world.get(Pos::new(p.x, top, p.z)) == BlockKind::Grass
        };
        let i = (p.z * self.size.0 + p.x) as usize;
        let was = (self.turf[i], self.meadow[i]);
        (self.turf[i], self.meadow[i]) = (turf, meadow);
        was != (turf, meadow)
    }
}

fn beside(i: usize, wide: i32, count: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (i as i32 % wide, i as i32 / wide);
    [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(move |(dx, dz)| (x + dx, z + dz))
        .filter(move |&(x, z)| x >= 0 && z >= 0 && x < wide && ((z * wide + x) as usize) < count)
        .map(move |(x, z)| (z * wide + x) as usize)
}

/// Which patch each column that is `on` is of, joined by their sides, and how wide each patch is.
fn patches(on: &[bool], wide: i32) -> (Vec<usize>, Vec<usize>) {
    let mut of = vec![usize::MAX; on.len()];
    let mut widths = Vec::new();
    for start in 0..on.len() {
        if !on[start] || of[start] != usize::MAX {
            continue;
        }
        of[start] = widths.len();
        let mut patch = vec![start];
        let mut next = 0;
        while next < patch.len() {
            for j in beside(patch[next], wide, on.len()) {
                if on[j] && of[j] == usize::MAX {
                    of[j] = widths.len();
                    patch.push(j);
                }
            }
            next += 1;
        }
        widths.push(patch.len());
    }
    (of, widths)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grass over earth up to level `ground`, and `hill` by `hill` columns of it one level more.
    fn land(ground: i32, hill: i32) -> World {
        let mut w = World::new(Pos::new(16, 16, 16));
        for x in 0..16 {
            for z in 0..16 {
                let top = if x < hill && z < hill {
                    ground + 1
                } else {
                    ground
                };
                for y in 0..top {
                    w.set(Pos::new(x, y, z), BlockKind::Dirt);
                }
                w.set(Pos::new(x, top, z), BlockKind::Grass);
            }
        }
        w
    }

    #[test]
    fn a_hill_on_the_meadow_keeps_its_turf_and_the_country_under_its_surface_does_not() {
        let w = land(2, 5);
        let hills = Hills::of(&w, 3);
        assert!(hills.top(2, 2) && !hills.top(9, 9));
        assert_eq!((0..256).filter(|i| hills.top(i % 16, i / 16)).count(), 25);
        // One level down, all of it is cut, but for the hill, which has ground over it.
        assert!((0..256).all(|i| !Hills::of(&w, 2).top(i % 16, i / 16)));
        // A hollow in a country wider than it: earth all round it.
        assert!((0..256).all(|i| !Hills::of(&land(2, 13), 3).top(i % 16, i / 16)));
    }

    #[test]
    fn a_stairwell_dug_under_the_meadow_makes_no_hill_of_it() {
        let mut w = land(3, 0);
        for y in 1..4 {
            w.set(Pos::new(8, y, 8), BlockKind::Air);
        }
        assert_eq!(Hills::of(&w, 3), Hills::of(&land(3, 0), 3));
        assert_eq!(Hills::of(&w, 3).changed(&Hills::of(&w, 3)).count(), 0);
    }

    #[test]
    fn looked_at_tile_by_tile_the_hills_are_those_of_the_whole_level() {
        let mut w = World::new(Pos::new(48, 16, 48));
        for (x, z) in (0..48).flat_map(|x| (0..48).map(move |z| (x, z))) {
            let top = 3 + i32::from((8..20).contains(&x) && (10..22).contains(&z));
            for y in 0..top {
                w.set(Pos::new(x, y, z), BlockKind::Dirt);
            }
            w.set(Pos::new(x, top, z), BlockKind::Grass);
        }
        let mut stamps = TileStamps::new(w.size(), 1);
        let mut ground = Ground::default();
        assert!(ground.hills(&w, 4, &stamps).top(12, 12));
        let mut turned = 0;
        // The hill dug away block by block, then a wall of earth across the meadow, which cuts it in two.
        let hill = (8..20).flat_map(|x| (10..22).map(move |z| (Pos::new(x, 4, z), BlockKind::Air)));
        let wall = (0..48).map(|z| (Pos::new(24, 4, z), BlockKind::Dirt));
        for (k, (p, kind)) in hill.chain(wall).enumerate() {
            w.set(p, kind);
            stamps.mark([(p.x, p.z)], k as u64 + 2);
            let before = ground.hills.clone();
            let hills = ground.hills(&w, 4, &stamps);
            assert_eq!(hills, Hills::of(&w, 4), "{p:?}");
            turned += hills.changed(&before).count();
        }
        assert_eq!(turned, 144);
        assert_eq!(
            ground.hills(&w, 3, &stamps),
            Hills::of(&w, 3),
            "another level"
        );
        assert_eq!(ground.hills(&w, -1, &stamps), Hills::of(&w, -1));
    }
}
