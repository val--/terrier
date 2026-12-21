//! How the 3D level cutaway draws the cut. Engine-free: the cap colour and contour go into the cap
//! mesh (`mesher::build_caps`), the rest are the cut shader's settings and the deep-opening marks
//! (`view3d.rs`). The whole world and the 2D map never change.
//!
//! Every cut block is capped in one dark "inside the rock" colour, whatever its material, with a
//! solid white contour where the cut meets open space (openings, holes, tunnels); a faint tile
//! grid on the floors, a depth fade under the level's floor in distinct steps (one, two, three or
//! more levels down) for the terrain and the props standing on it, and one depth badge on each
//! hollow three or more levels deep.

/// The contour drawn on a cap along each side that borders open space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    /// Width in blocks.
    pub width: f32,
    /// sRGB.
    pub color: [f32; 3],
}

/// "Inside the rock": the caps' one colour, a cool dark grey (no material shows; the first, near
/// black-brown [0.13, 0.115, 0.10] made deep levels, mostly cap, look like mud).
pub const CAP: [f32; 3] = [0.155, 0.16, 0.175];

/// The caps' contour: white, a tenth of a block wide.
pub const RIM: Rim = Rim {
    width: 0.1,
    color: [0.93, 0.96, 1.0],
};

/// How much the tile lines darken the floors.
pub const GRID: f32 = 0.16;

/// The depth fade's steps: the share of the perceived brightness (sRGB) kept one, two and three
/// or more levels under the level's floor.
pub const DEPTH_STEPS: [f32; 3] = [0.7, 0.5, 0.34];
/// The cool tint of the deepest step (linear, per channel), reached three levels down.
pub const DEPTH_COOL: [f32; 3] = [0.72, 0.86, 1.0];

/// The depth fade's factor (linear, per channel, each at most 1: it only darkens) `depth` levels
/// under the level's floor (0 at the floor, 3 and more the deepest step): `DEPTH_STEPS` made
/// linear, between whole levels linearly (walls go from step to step), times `DEPTH_COOL` by
/// depth. `view3d::CUT_SHADER` computes the same from these constants.
pub fn depth_factor(depth: f32) -> [f32; 3] {
    let d = depth.clamp(0.0, 3.0);
    let steps = [1.0, DEPTH_STEPS[0], DEPTH_STEPS[1], DEPTH_STEPS[2]];
    let i = (d.floor() as usize).min(2);
    let b = steps[i] + (steps[i + 1] - steps[i]) * (d - i as f32);
    let keep = b.powf(2.2);
    std::array::from_fn(|c| keep * (1.0 + (DEPTH_COOL[c] - 1.0) * d / 3.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::block_color;
    use terrier_sim::BlockKind;

    fn luma(c: [f32; 3]) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    #[test]
    fn caps_are_dark_with_a_white_contour() {
        // Under half as bright as the darkest floor top (dirt, luma 0.49; grass 0.64).
        assert!(luma(CAP) * 2.0 < luma(block_color(BlockKind::Dirt, true)));
        assert!(luma(RIM.color) > 0.9 && RIM.width > 0.0 && RIM.width < 0.2);
    }

    #[test]
    fn the_depth_fade_only_darkens_in_distinct_steps() {
        assert_eq!(depth_factor(0.0), [1.0; 3]);
        assert_eq!(depth_factor(-1.0), [1.0; 3]);
        let mut last = 1.0;
        for d in 1..=3 {
            let f = depth_factor(d as f32);
            assert!(f.iter().all(|&c| c > 0.0 && c <= 1.0), "{d}: {f:?}");
            // Each whole level at least a fifth darker (perceived) than the one above.
            let perceived = luma(f).powf(1.0 / 2.2);
            assert!(perceived < last * 0.8, "{d}: {perceived} after {last}");
            last = perceived;
        }
        assert_eq!(depth_factor(7.0), depth_factor(3.0), "3 and more: one step");
        // Cooler with depth: red loses more than blue.
        let f = depth_factor(3.0);
        assert!(f[0] < f[2]);
    }
}
