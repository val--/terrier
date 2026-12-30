//! What of a level's cut is the top of a hill, in its turf, and what is the land itself, cut into: earth. Engine-free.

use terrier_sim::{BlockKind, Pos, World};

use crate::mesher::is_turf;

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
        let size = world.size();
        let count = (size.x * size.z) as usize;
        let mut hills = Hills {
            wide: size.x,
            tops: vec![false; count],
        };
        if level < 0 || level >= size.y {
            return hills;
        }
        let at = |i: usize| Pos::new(i as i32 % size.x, level, i as i32 / size.x);
        let turf: Vec<bool> = (0..count).map(|i| is_turf(world, at(i))).collect();
        if !turf.contains(&true) {
            return hills;
        }
        // Grass under the open sky, on the level or lower, as nobody dug it.
        let meadow: Vec<bool> = (0..count)
            .map(|i| {
                let p = at(i);
                let top = world.surface_level(p.x, p.z).unwrap_or(0) - 1;
                !world.is_full(p)
                    && top <= level
                    && world.get(Pos::new(p.x, top, p.z)) == BlockKind::Grass
            })
            .collect();
        let (patch_of, widths) = patches(&turf, size.x);
        let (meadow_of, meadows) = patches(&meadow, size.x);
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
}
