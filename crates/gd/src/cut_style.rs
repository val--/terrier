//! How the 3D level cutaway draws the cut. Engine-free: the cap colour and contour go into the cap
//! mesh (`mesher::build_caps`), the rest are the cut shader's settings and the deep-opening marks
//! (`view3d.rs`). The whole world (`meadow_style.rs`) and the 2D map have their own look.
//!
//! Every cut block with ground over it is capped in a dark tint of its material (brown earth, grey
//! rock), a hill's top in its turf (`CAP_TURF`), its slopes a little deeper than its own green, the grass floors a little
//! paler (`HILL`, `MEADOW`: neighbouring greens, the hills the deeper), under a faint
//! tile grid, so the mass reads as solid ground with cells to dig, with a contour (white round smoothed blocks, dull and broken round raw ones) where
//! the cut meets open space (openings, holes, tunnels); a faint tile grid on the floors too, a depth fade under the level's floor in distinct steps (one, two, three or
//! more levels down) for the terrain and the props standing on it, and one depth badge on each
//! hollow three or more levels deep.

use terrier_sim::BlockKind;

/// The contour drawn on a cap along each side that borders open space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    /// Width in blocks.
    pub width: f32,
    /// sRGB.
    pub color: [f32; 3],
}

/// The caps' colours: earth (under grass too) a dark brown, rock a cool dark grey of the same
/// brightness, both far under any floor's: it is the inside of the ground, and twice as bright it looked like ground one walks on.
/// (One near-black for every material, before, read as a pit rather than as solid ground.)
pub const CAP_EARTH: [f32; 3] = [0.128, 0.09, 0.062];
pub const CAP_ROCK: [f32; 3] = [0.088, 0.095, 0.113];

/// How much of its grain is drawn, its cracks and pebbles: whole, they made paving of it.
pub const CAP_GRAIN: f32 = 0.6;

/// The cap of a grass block with nothing over it: its own turf, the top of a hill, a green
/// deeper than the floors' (`MEADOW`), but near it: a dark one on pale floors tired the eye. In the earth's brown a low hill read as a field of
/// soil or a pit.
pub const CAP_TURF: [f32; 3] = [0.39, 0.585, 0.305];

/// A turf cap's gain (linear) once the shown level is under the land's middle height by the second of
/// `HOLLOW_REACH` levels (none at the first): there it is a hollow of the country, far from the rooms one
/// looks at, and at its full green the brightest thing among the dark ground.
pub const HOLLOW: [f32; 3] = [0.17, 0.20, 0.18];
pub const HOLLOW_REACH: [f32; 2] = [0.5, 2.0];

/// The grass under the shown level: its gain (linear) and the share of its hue left. As green as the hills and the trees, the floors, slopes and tops ran together.
pub const MEADOW: ([f32; 3], f32) = ([0.98, 0.96, 0.95], 0.72);
/// The shown level's own grass, its hills' slopes, the same way: between the floors and the tops. At
/// their full hue they were the brightest thing on the screen, over the dwarves and the orders.
pub const HILL: ([f32; 3], f32) = ([0.74, 0.76, 0.74], 0.78);

/// Its vertices' alpha, by which the cap shader gives it the floors' tile lines (`GRID`), not the
/// mass's (`CAP_GRID`).
pub const TURF_ALPHA: f32 = 0.75;
/// The border along a hill's top, where it ends (not beside what is dug in it, which has the
/// contour): a dark green line, or the green of its far slopes ran into the ground's.
pub const TURF_EDGE: Rim = Rim {
    width: 0.07,
    color: [0.14, 0.28, 0.11],
};

/// The cap of a cut block of `kind` with ground over it.
pub fn cap_color(kind: BlockKind) -> [f32; 3] {
    match kind {
        BlockKind::Grass | BlockKind::Dirt => CAP_EARTH,
        BlockKind::Rock => CAP_ROCK,
        BlockKind::Air => unreachable!("air is not cut"),
    }
}

/// How much the tile lines darken the caps.
pub const CAP_GRID: f32 = 0.3;

/// The contour of a smoothed block's cap: white, a tenth of a block wide, ruler-straight.
pub const RIM: Rim = Rim {
    width: 0.1,
    color: [0.93, 0.96, 1.0],
};
/// The contour of a raw block's, by its matter: duller, and broken along its inner side (`CHIPS`, the least and
/// the most it is wide there), so that raw rock and dressed stone are told apart at a glance.
pub const RIM_EARTH: Rim = Rim {
    width: 0.085,
    color: [0.60, 0.50, 0.41],
};
pub const RIM_ROCK: Rim = Rim {
    width: 0.085,
    color: [0.50, 0.53, 0.58],
};
pub const CHIPS: [f32; 2] = [0.05, 0.155];

/// The contour of the cap of a raw block of `kind`.
pub fn raw_rim(kind: BlockKind) -> Rim {
    match kind {
        BlockKind::Rock => RIM_ROCK,
        _ => RIM_EARTH,
    }
}

/// How much the tile lines darken the floors, and the hills' tops.
pub const GRID: f32 = 0.16;
/// The same on the meadow, where the whole country would look like squared paper.
pub const MEADOW_GRID: f32 = 0.07;
/// Round the pointer, how much more the lines darken every ground, all of it up to the first distance
/// (blocks), then less and less down to nothing at the second: the cells count where one aims.
pub const POINTER_GRID: f32 = 0.3;
pub const POINTER_REACH: [f32; 2] = [1.5, 5.0];

/// With a tool in hand that digs (`TerrierView::set_block_lines`), how much more the lines darken every ground, in place of the pointer's
/// where that is less, and how far the blocks' edges on the walls go from the stone's own shade to `BLOCK_EDGE` times it: pale, for the
/// joints drawn on the stone are dark and follow no block.
pub const BLOCK_GRID: f32 = 0.24;
pub const WALL_GRID: f32 = 0.65;
pub const BLOCK_EDGE: f32 = 2.6;

/// The meadow's hue drifts from one to the other (linear, per channel) in broad patches, its brightness
/// hardly: the hollows (`OPEN_STEPS`) show by theirs.
pub const TINTS: [[f32; 3]; 2] = [[0.97, 1.0, 1.0], [1.06, 1.0, 0.86]];
/// The patches' size, in blocks: broad ones, and smaller ones over them.
pub const TINT_PATCHES: [f32; 2] = [15.0, 6.0];

/// The depth fade's steps: the share of the perceived brightness (sRGB) kept one, two and three
/// or more levels under the level's floor.
pub const DEPTH_STEPS: [f32; 3] = [0.78, 0.6, 0.45];
/// The cool tint of the deepest step (linear, per channel), reached three levels down.
pub const DEPTH_COOL: [f32; 3] = [0.72, 0.86, 1.0];

/// The depth fade's factor (linear, per channel, each at most 1: it only darkens) `depth` levels
/// under the level's floor (0 at the floor, 3 and more the deepest step): `DEPTH_STEPS` made
/// linear, between whole levels linearly (walls go from step to step), times `DEPTH_COOL` by
/// depth. `view3d::CUT_SHADER` computes the same from these constants.
pub fn depth_factor(depth: f32) -> [f32; 3] {
    let d = depth.clamp(0.0, 3.0);
    let keep = perceived(DEPTH_STEPS, d).powf(2.2);
    std::array::from_fn(|c| keep * (1.0 + (DEPTH_COOL[c] - 1.0) * d / 3.0))
}

/// `DEPTH_STEPS` for the ground under the open sky where nobody dug: one clear step, so a
/// hollow of the meadow shows, then hardly any. From high up, the whole country fell to the deepest
/// step, as at night.
pub const OPEN_STEPS: [f32; 3] = [0.89, 0.86, 0.84];
/// The cool tint of that ground, from one level down (linear, per channel).
pub const OPEN_COOL: [f32; 3] = [0.86, 0.97, 1.0];

/// `depth_factor` under the open sky (`OPEN_STEPS`, `OPEN_COOL`).
pub fn open_factor(depth: f32) -> [f32; 3] {
    let keep = perceived(OPEN_STEPS, depth).powf(2.2);
    OPEN_COOL.map(|c| keep * (1.0 + (c - 1.0) * depth.clamp(0.0, 1.0)))
}

/// What is dug with ground over it, when the hats' lamps shine (`TerrierView::set_lamplight`): the light
/// it keeps of noon's (linear, per channel), a little cool, day and night: only just seen, so that the deep is feared.
pub const GLOOM: [f32; 3] = [0.040, 0.044, 0.056];
/// The day's light come in through an opening (`daylight.rs`), where little of it is left: cooler than outdoors.
pub const DAY_COOL: [f32; 3] = [0.86, 0.96, 1.10];
/// How much of the day's light puts a dwarf's lamp out, and how little of it lights it again.
pub const DAY_LIT: [f32; 2] = [0.62, 0.52];
/// The gain there on the sides turned away from the sun, which does not shine under ground: without it, the
/// earth walls out of the lamps' light were black.
pub const GLOOM_LEE: f32 = 4.6;
/// A hat's lamp: its light on what it shines on (linear, per channel), how far it reaches (blocks),
/// and the share of it that falls behind him.
pub const LAMP: [f32; 3] = [1.75, 1.12, 0.52];
pub const LAMP_REACH: f32 = 5.5;
pub const LAMP_BEHIND: f32 = 0.35;
/// A torch's strength, a hat's lamp's being 1: it shines all around (`TerrierView::set_lamps`).
pub const TORCH: f32 = 0.85;
/// The most dwarves whose shadows the torches cast (`TerrierView::set_figures`), and the points each is
/// told by.
pub const FIGURES: usize = 24;
pub const FIGURE_POINTS: usize = 10;
/// How high over the floor the torches' light comes from for the shadows (blocks). The flames hang lower than
/// a dwarf's head: from there his shadow had no end, and no head.
pub const SHADOW_FROM: f32 = 1.9;
/// The share of a torch's light a dwarf stops.
pub const SHADOW: f32 = 0.85;

/// The torch at (`x`, `z`) at `time` (seconds): how strong it burns, about 1, and how far its flame leans
/// (blocks, under 0.1), each at its own time.
pub fn dance(x: f32, z: f32, time: f64) -> (f32, [f32; 2]) {
    let own = f64::from(x) * 12.9898 + f64::from(z) * 78.233;
    let wave = |speed: f64, from: f64| (time * speed + own * from).sin() as f32;
    let strength = 1.0 + 0.045 * wave(2.3, 1.0) + 0.04 * wave(7.1, 1.7) + 0.025 * wave(12.7, 2.3);
    let lean = [
        0.040 * wave(3.1, 1.3) + 0.022 * wave(8.3, 0.7),
        0.040 * wave(2.7, 2.1) + 0.022 * wave(9.7, 1.9),
    ];
    (strength, lean)
}

/// How near a torch in sight a dwarf puts his lamp out, and how far from it he lights it again (blocks):
/// apart, or it would blink at the edge.
pub const TORCH_LIT: [f32; 2] = [4.5, 5.2];
/// The most lamps and torches that shine at once (`view3d::CUT_SHADER`'s arrays).
pub const LAMPS: usize = 40;

/// The least (linear, about 53 % of the perceived brightness) a dwarf or an item keeps of its own light:
/// at the deepest step, dark as they are, they were black shapes.
pub const FIGURE_MIN: f32 = 0.25;
/// The same under the night's sky.
pub const FIGURE_NIGHT: f32 = 0.24;
/// What a dwarf or an item keeps of its own light under cover (linear, per channel), out of any lamp's light
/// and full in it: cool and dim, still far easier to see than the ground there (`GLOOM`); then warm.
pub const FIGURE_GLOOM: [f32; 3] = [0.24, 0.28, 0.38];
pub const FIGURE_LIT: [f32; 3] = [1.0, 0.93, 0.80];

/// Between the two, `lit` from 0 to 1.
pub fn figure_light(lit: f32) -> [f32; 3] {
    let t = (lit * 1.35).clamp(0.0, 1.0);
    std::array::from_fn(|c| FIGURE_GLOOM[c] + (FIGURE_LIT[c] - FIGURE_GLOOM[c]) * t)
}

/// The share of the perceived brightness `steps` keep at `depth`, linear between whole levels.
fn perceived(steps: [f32; 3], depth: f32) -> f32 {
    let d = depth.clamp(0.0, 3.0);
    let steps = [1.0, steps[0], steps[1], steps[2]];
    let i = (d.floor() as usize).min(2);
    steps[i] + (steps[i + 1] - steps[i]) * (d - i as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shader tells a torch from a lamp by how short its lean is (`beams`), under 0.1.
    #[test]
    fn a_torch_dances_a_little() {
        let at = |k: i32| dance(3.21, 7.5, f64::from(k) * 0.05);
        for (strength, [x, z]) in (0..4000).map(at) {
            assert!((0.88..1.12).contains(&strength));
            assert!(x.hypot(z) < 0.095);
        }
        assert_ne!(
            dance(3.21, 7.5, 1.0),
            dance(5.21, 7.5, 1.0),
            "not all alike"
        );
    }
    use crate::palette::block_color;

    fn luma(c: [f32; 3]) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    #[test]
    fn caps_are_dark_with_a_white_contour() {
        // Under half as bright as the darkest floor top (dirt, luma 0.49; grass 0.64).
        let floor = luma(block_color(BlockKind::Dirt, true));
        assert!(luma(CAP_EARTH) * 2.0 < floor && luma(CAP_ROCK) * 2.0 < floor);
        // Earth is brown, rock is not, and neither stands out by its brightness.
        let (earth, rock) = (cap_color(BlockKind::Dirt), cap_color(BlockKind::Rock));
        assert!(earth[0] > earth[2] * 1.4 && rock[0] < rock[2]);
        assert!((luma(CAP_EARTH) - luma(CAP_ROCK)).abs() < 0.02);
        assert_eq!(cap_color(BlockKind::Grass), cap_color(BlockKind::Dirt));
        // A hill's top is green, darker than the grass floors, lighter than the mass.
        let grass = luma(block_color(BlockKind::Grass, true));
        let [red, green, blue] = CAP_TURF;
        assert!(green > red.max(blue) * 1.4);
        assert!(luma(CAP_TURF) < grass * 0.9 && luma(CAP_TURF) > luma(CAP_EARTH) * 2.0);
        assert!(luma(RIM.color) > 0.9 && RIM.width > 0.0 && RIM.width < 0.2);
        // A raw block's is duller, but well over its cap.
        for kind in [BlockKind::Dirt, BlockKind::Rock] {
            let raw = luma(raw_rim(kind).color);
            assert!(raw < luma(RIM.color) * 0.65 && raw > luma(cap_color(kind)) * 3.0);
        }
    }

    #[test]
    fn the_meadow_s_tints_differ_in_hue_not_in_brightness() {
        let [cool, warm] = TINTS;
        assert!(cool[2] > cool[0] && warm[0] > warm[2]);
        let step = 1.0 - luma(open_factor(1.0));
        assert!((luma(cool) - luma(warm)).abs() < step / 4.0);
        const { assert!(MEADOW_GRID < GRID && MEADOW_GRID + POINTER_GRID > GRID * 1.5) };
    }

    #[test]
    fn the_depth_fade_only_darkens_in_distinct_steps() {
        assert_eq!(depth_factor(0.0), [1.0; 3]);
        assert_eq!(depth_factor(-1.0), [1.0; 3]);
        // Under the open sky it hardly darkens, however deep.
        assert_eq!(open_factor(0.0), [1.0; 3]);
        assert!(luma(open_factor(20.0)).powf(1.0 / 2.2) > 0.8);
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
