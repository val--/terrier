//! How high the 3D level cut leaves the blocks of the shown level: full height (the game's
//! start), or low (`TerrierView::set_low_walls`), all of them alike, walls, hills and their slopes, so they
//! hide little of the floors behind them at the isometric angle. Low, the level's height is drawn
//! at a share of itself: nothing is meshed again, the shaders squash it (`view3d.rs`), and what
//! stands in it (a dwarf on a slope) or points at it follows by the functions here. Ladders stand
//! whole. Engine-free.

use terrier_sim::World;
use terrier_sim::world::RayHit;

use crate::mesher::CUT_HEIGHT;

/// How high a low block is drawn, in blocks. Of a one-cell corridor's floor it hides 30 % at 35
/// degrees down; one at full height, all.
pub const LOW_WALL: f32 = 0.3;

/// How far the 3D view's rays go, in world units.
const RAY_REACH: f32 = 1000.0;

/// How the shown level is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub level: i32,
    pub low: bool,
}

impl Cut {
    /// The share of its height the level is drawn at.
    pub fn share(self) -> f32 {
        if self.low { LOW_WALL } else { 1.0 }
    }

    /// Where a point at height `y` of the world is drawn: over the level's floor by the share of its
    /// height; over the level's top, as far over the top drawn. `drawn` in `view3d::SHARED` is the same. NAN, a height not found, stays
    /// it: `min` and `max` gave it back as the level's top.
    pub fn drawn(self, y: f32) -> f32 {
        let over = y - self.level as f32;
        if over.is_nan() || over <= 0.0 {
            return y;
        }
        self.level as f32 + over.min(1.0) * self.share() + (over - 1.0).max(0.0)
    }

    /// The height drawn at `y` (`drawn` undone).
    pub fn real(self, y: f32) -> f32 {
        let over = y - self.level as f32;
        if over <= 0.0 {
            return y;
        }
        let share = self.share();
        self.level as f32 + over.min(share) / share + (over - share).max(0.0)
    }

    /// The cut's height, as drawn.
    pub fn top(self) -> f32 {
        self.drawn(self.level as f32 + CUT_HEIGHT)
    }

    /// Whether what is at height `y` of the world is under the cut, so drawn: by its own height, not the one it is drawn at, so walls
    /// drawn low hide nothing more nor less.
    pub fn keeps(self, y: f32) -> bool {
        y < self.level as f32 + CUT_HEIGHT
    }

    /// The first block a ray of the view meets, as drawn. A line through the level drawn low is a
    /// steeper one through the world: followed so down to the level's floor, then as it is.
    pub fn raycast(self, world: &World, origin: [f32; 3], dir: [f32; 3]) -> Option<RayHit> {
        let top = self.level as f32 + CUT_HEIGHT;
        if !self.low || dir[1] >= -1e-6 {
            return world.raycast_below(origin, dir, RAY_REACH, top);
        }
        let t = (self.top() - origin[1]) / dir[1];
        let steep = [dir[0], dir[1] / self.share(), dir[2]];
        let length = steep.iter().map(|v| v * v).sum::<f32>().sqrt();
        let steep = steep.map(|v| v / length);
        // From a little over the cut, where the ray crosses it.
        let from: [f32; 3] = std::array::from_fn(|a| {
            let at = if a == 1 { top } else { origin[a] + dir[a] * t };
            at - steep[a]
        });
        (world.raycast_below(from, steep, RAY_REACH, top))
            // The floor too: found again by the other ray, one at a wall's foot could be the next cell's.
            .filter(|hit| hit.block.y == self.level || hit.block.y + hit.normal.y == self.level)
            .or_else(|| world.raycast_below(origin, dir, RAY_REACH, self.level as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{BlockKind, Dir, Pos};

    const LOW: Cut = Cut {
        level: 2,
        low: true,
    };

    #[test]
    fn only_the_shown_level_is_drawn_low() {
        for (y, drawn) in [(1.4, 1.4), (2.0, 2.0), (2.5, 2.15), (3.0, 2.3), (3.6, 2.9)] {
            assert!((LOW.drawn(y) - drawn).abs() < 1e-5, "{y}");
            assert!((LOW.real(drawn) - y).abs() < 1e-5, "{drawn}");
            let full = Cut { low: false, ..LOW };
            assert_eq!((full.drawn(y), full.real(y)), (y, y));
        }
    }

    /// The feet ask for the tread under them: with none there, they went up to the level's top and the dwarves hung over the floor, legs folded.
    #[test]
    fn a_height_not_found_is_not_drawn_anywhere() {
        for low in [false, true] {
            assert!(Cut { low, ..LOW }.drawn(f32::NAN).is_nan());
        }
    }

    /// What is under the cut is what is drawn under its top, whether the walls are low or not.
    #[test]
    fn the_cut_keeps_the_same_whatever_its_walls() {
        for low in [false, true] {
            let cut = Cut { low, ..LOW };
            for (y, kept) in [
                (1.0, true),
                (2.0, true),
                (2.5, true),
                (2.95, true),
                (2.998, true),
                (3.0, false),
                (4.2, false),
            ] {
                assert_eq!(cut.keeps(y), kept, "{y}, low {low}");
                assert_eq!(cut.drawn(y) < cut.top(), kept, "{y} as drawn, low {low}");
            }
        }
    }

    /// Along the camera's 35 degrees: what is drawn at a point is what the ray through it meets.
    #[test]
    fn a_ray_meets_what_is_drawn_low() {
        let mut w = World::new(Pos::new(16, 8, 16));
        for x in 0..12 {
            for z in 0..12 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
                w.set(Pos::new(x, 1, z), BlockKind::Rock);
                w.set(Pos::new(x, 2, z), BlockKind::Rock);
            }
        }
        // A corridor along x at z = 5 and a pit in its floor; a ramp in it rising +x.
        for x in 2..9 {
            w.set(Pos::new(x, 2, 5), BlockKind::Air);
        }
        w.set(Pos::new(3, 1, 5), BlockKind::Air);
        w.set_ramp(Pos::new(8, 2, 5), BlockKind::Rock, Dir::PlusX);
        let dir = [0.0, -0.57735, -0.8165];
        let at = |cut: Cut, p: [f32; 3]| {
            let from = std::array::from_fn(|a| p[a] - dir[a] * 40.0);
            (cut.raycast(&w, from, dir)).map(|h| (h.block, h.normal))
        };
        let up = Pos::new(0, 1, 0);
        let out = Pos::new(0, 0, 1);
        // The near wall's top, the floor behind it, the far wall's side and top.
        assert_eq!(at(LOW, [5.5, 2.3, 6.2]), Some((Pos::new(5, 2, 6), up)));
        assert_eq!(at(LOW, [5.5, 2.0, 5.4]), Some((Pos::new(5, 1, 5), up)));
        assert_eq!(at(LOW, [5.5, 2.15, 5.0]), Some((Pos::new(5, 2, 4), out)));
        assert_eq!(at(LOW, [5.5, 2.3, 4.8]), Some((Pos::new(5, 2, 4), up)));
        // At full height the near wall hides that floor.
        let full = Cut { low: false, ..LOW };
        assert_eq!(at(full, [5.5, 2.0, 5.4]).unwrap().0, Pos::new(5, 2, 6));
        // Down the pit, its far side; the ramp's slope, drawn 0.15 high in its middle.
        assert_eq!(at(LOW, [3.5, 1.7, 5.0]), Some((Pos::new(3, 1, 4), out)));
        assert_eq!(at(LOW, [8.5, 2.15, 5.5]).unwrap().0, Pos::new(8, 2, 5));
    }
}
