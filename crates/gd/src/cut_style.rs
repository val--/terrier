//! How the 3D level cutaway draws the cut: `B` (the default), `A`, or `Current`, the look before
//! the cut styles (caps in the 2D map's wall colour). Key F5 cycles them, `--cut-style=` picks one.
//! Engine-free: the cap colour, contour and ramp marks go into the cap mesh
//! (`mesher::build_caps`), the rest are the cut shader's settings and the deep-opening marks
//! (`view3d.rs`). The whole world and the 2D map never change.
//!
//! - A: every cut block capped in one dark "inside the rock" colour, whatever its material, with
//!   a solid white contour where the cut meets open space (openings, holes, tunnels), dashed on a
//!   ramp's cut edge (where its slope shows): a dashed edge can be walked over, a solid one drops.
//! - B: A, plus a faint tile grid on the floors, a depth fade under the level's floor in distinct
//!   steps (one, two, three or more levels down) for the terrain and the props standing on it,
//!   and one depth badge on each hollow three or more levels deep.

use terrier_sim::{BlockKind, Pos};

use crate::palette::cut_color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CutStyle {
    Current,
    A,
    #[default]
    B,
}

/// The contour drawn on a cap along each side that borders open space (dashed on a ramp's cut
/// edge, `mesher::RAMP_DASH`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    /// Width in blocks.
    pub width: f32,
    /// sRGB.
    pub color: [f32; 3],
}

/// "Inside the rock": the caps' one colour in A and B, a cool dark grey (no material shows; the
/// first, near black-brown [0.13, 0.115, 0.10] made deep levels, mostly cap, look like mud).
pub const CAP: [f32; 3] = [0.155, 0.16, 0.175];

/// The depth fade's steps (B): the share of the perceived brightness (sRGB) kept one, two and
/// three or more levels under the level's floor.
pub const DEPTH_STEPS: [f32; 3] = [0.7, 0.5, 0.34];
/// The cool tint of the deepest step (linear, per channel), reached three levels down.
pub const DEPTH_COOL: [f32; 3] = [0.72, 0.86, 1.0];

impl CutStyle {
    /// In the F5 cycle's order.
    pub const ALL: [CutStyle; 3] = [CutStyle::Current, CutStyle::A, CutStyle::B];

    pub fn name(self) -> &'static str {
        match self {
            CutStyle::Current => "current",
            CutStyle::A => "A",
            CutStyle::B => "B",
        }
    }

    /// From `name` (any case); `None` for anything else.
    pub fn parse(name: &str) -> Option<CutStyle> {
        Self::ALL
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name))
    }

    /// The next style, for the F5 cycle.
    pub fn next(self) -> CutStyle {
        let i = Self::ALL.iter().position(|&s| s == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// sRGB colour of the cap of block `p` of `kind`, cut by the level; `open_beside` when it
    /// borders open space at that level.
    pub fn cap_color(self, kind: BlockKind, p: Pos, open_beside: bool) -> [f32; 3] {
        match self {
            CutStyle::Current => cut_color(kind, p, open_beside),
            CutStyle::A | CutStyle::B => CAP,
        }
    }

    pub fn rim(self) -> Option<Rim> {
        match self {
            CutStyle::Current => None,
            CutStyle::A | CutStyle::B => Some(Rim {
                width: 0.1,
                color: [0.93, 0.96, 1.0],
            }),
        }
    }

    /// How much the tile lines darken the floors (0: no grid).
    pub fn grid(self) -> f32 {
        match self {
            CutStyle::Current | CutStyle::A => 0.0,
            CutStyle::B => 0.16,
        }
    }

    /// The depth fade under the level's floor (`depth_factor`).
    pub fn depth_fade(self) -> bool {
        self == CutStyle::B
    }

    /// The depth badges over deep hollows (`mesher::deep_openings`).
    pub fn depth_marks(self) -> bool {
        self == CutStyle::B
    }
}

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

    fn luma(c: [f32; 3]) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    #[test]
    fn names_round_trip_and_f5_cycles_through_all() {
        for s in CutStyle::ALL {
            assert_eq!(CutStyle::parse(s.name()), Some(s));
            assert_eq!(CutStyle::parse(&s.name().to_lowercase()), Some(s));
        }
        assert_eq!(CutStyle::parse("C"), None);
        assert_eq!(CutStyle::default(), CutStyle::B);
        let mut s = CutStyle::B;
        for want in [CutStyle::Current, CutStyle::A, CutStyle::B] {
            s = s.next();
            assert_eq!(s, want);
        }
    }

    #[test]
    fn current_caps_are_the_map_wall_colour() {
        let p = Pos::new(3, 4, 5);
        for open in [false, true] {
            assert_eq!(
                CutStyle::Current.cap_color(BlockKind::Grass, p, open),
                cut_color(BlockKind::Grass, p, open)
            );
        }
        assert_eq!(CutStyle::Current.rim(), None);
    }

    #[test]
    fn variant_caps_are_one_dark_colour_with_a_white_contour() {
        for s in [CutStyle::A, CutStyle::B] {
            for kind in [BlockKind::Grass, BlockKind::Dirt, BlockKind::Rock] {
                for (p, open) in [(Pos::new(3, 4, 5), true), (Pos::new(9, 1, 2), false)] {
                    assert_eq!(s.cap_color(kind, p, open), CAP, "{s:?}");
                }
            }
            // Under half as bright as the darkest floor top (dirt, luma 0.49; grass 0.64).
            assert!(luma(CAP) * 2.0 < luma(block_color(BlockKind::Dirt, true)));
            let rim = s.rim().expect("a contour");
            assert!(luma(rim.color) > 0.9 && rim.width > 0.0 && rim.width < 0.2);
        }
    }

    #[test]
    fn the_depth_fade_only_darkens_in_distinct_steps() {
        assert_eq!(depth_factor(0.0), [1.0; 3]);
        assert_eq!(depth_factor(-1.0), [1.0; 3]);
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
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
