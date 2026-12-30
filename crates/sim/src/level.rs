//! How a level is named to the player: from the meadow, 0, up to the hills, +4, and down, −3. In the world's own numbers it is `Pos::y`.

use std::cell::Cell;
use std::fmt;

thread_local! {
    static ZERO: Cell<Option<i32>> = const { Cell::new(None) };
}

/// From here on, on this thread, `Level` counts from the level `zero` of the world; before, or with `None`, from its bottom.
pub fn count_levels_from(zero: Option<i32>) {
    ZERO.set(zero);
}

/// The level of the world that is named 0.
pub fn level_zero() -> i32 {
    ZERO.get().unwrap_or(0)
}

/// The meadow's level: the commonest of `grounds`, the levels one walks on out of doors, in the lower half of the heights there are, as the
/// top of the mountain is often as wide; the lowest of those as common.
pub fn meadow(grounds: &[i32]) -> Option<i32> {
    let middle = grounds.iter().min()? + grounds.iter().max()?;
    let mut sorted: Vec<i32> = (grounds.iter().copied())
        .filter(|y| 2 * y <= middle)
        .collect();
    sorted.sort_unstable();
    (sorted.chunk_by(|a, b| a == b))
        .min_by_key(|same| std::cmp::Reverse(same.len()))
        .map(|same| same[0])
}

/// A level of the world (`Pos::y`), written as the player reads it everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level(pub i32);

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(zero) = ZERO.get() else {
            return write!(f, "{}", self.0);
        };
        match self.0 - zero {
            0 => f.write_str("0"),
            up @ 1.. => write!(f, "+{up}"),
            down => write!(f, "−{}", -down),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Pos;

    #[test]
    fn levels_are_named_from_the_meadow() {
        let names = || [34, 30, 29, 0].map(|y| Level(y).to_string());
        assert_eq!(names(), ["34", "30", "29", "0"]);
        count_levels_from(Some(30));
        assert_eq!(names(), ["+4", "0", "−1", "−30"]);
        count_levels_from(None);
    }

    #[test]
    fn the_meadow_is_the_commonest_low_ground() {
        assert_eq!(meadow(&[29, 30, 30, 31, 44, 44, 44, 44]), Some(30));
        assert_eq!(meadow(&[30, 30, 30]), Some(30));
        assert_eq!(meadow(&[]), None);
    }

    #[test]
    fn a_new_world_s_meadow_is_where_grass_is_the_widest() {
        use crate::worldgen::{Land, generate_land};
        for (seed, side, land) in
            (0..12).flat_map(|seed| [(seed, 64, Land::Broken), (seed, 128, Land::Calm)])
        {
            let world = generate_land(seed, Pos::new(side, 24, side), false, land).world;
            let ground = |x: i32, z: i32| world.surface_level(x, z).unwrap_or(0);
            let all = || (0..side).flat_map(|z| (0..side).map(move |x| (x, z)));
            let grounds: Vec<i32> = all().map(|(x, z)| ground(x, z)).collect();
            // West of the mountain, all is meadow.
            let mut wide = [0; 24];
            for (x, z) in all().filter(|&(x, _)| x < side / 2 - 5) {
                wide[ground(x, z) as usize] += 1;
            }
            let widest = (0..24).max_by_key(|&y| wide[y as usize]).unwrap();
            assert_eq!(meadow(&grounds), Some(widest), "seed {seed}, {side} wide");
        }
    }
}
