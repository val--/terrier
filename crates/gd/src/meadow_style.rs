//! How the 3D view of the whole world shades its grass (`view3d::WHOLE_SHADER`), engine-free: at its
//! blocks' own green, flat ground, slopes and hills ran together. The level cut has its own
//! (`cut_style.rs`).

/// The grass: its gain (linear) and the share of its hue left.
pub const MEADOW: ([f32; 3], f32) = ([0.77, 0.725, 0.66], 0.80);

/// The slopes' gain, over the meadow's: darker than any flat ground, whichever way they face.
pub const SLOPE: [f32; 3] = [0.62, 0.70, 0.66];

/// How much lighter the grass is a level over the land's middle height, and darker a level under,
/// and how many levels down and up that goes.
pub const RISE: f32 = 0.07;
pub const RISE_REACH: [f32; 2] = [4.0, 2.5];

/// The meadow's hue drifts from one to the other (linear, per channel) in patches of these sizes,
/// in blocks: broad ones, and smaller ones over them.
pub const TINTS: [[f32; 3]; 2] = [[0.90, 1.0, 0.98], [1.12, 1.02, 0.80]];
pub const TINT_PATCHES: [f32; 2] = [11.0, 4.0];

/// The gain (linear) of rock and earth on the sides turned away from the sun, where only the blue sky lights
/// them: without it, half the turns of the camera showed cliffs in navy blue.
pub const LEE: [f32; 3] = [1.6, 1.48, 1.28];
/// The way to the sun (its rotation in `godot/main.tscn`): well aside of the way the camera looks at every turn, or a trunk hides its own
/// shadow; and high, or the crown's lies apart from the tree.
pub const TO_SUN: [f32; 3] = [-0.356, 0.927, 0.116];

/// How much the tile lines darken the flat tops.
pub const GRID: f32 = 0.07;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes_and_levels_read_apart() {
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        // A slope stays darker than the ground at its foot, a level or two down.
        assert!(luma(SLOPE) < 1.0 - 2.0 * RISE);
        // The lowest ground is darker, never black, and a level tells more than the tints do.
        const { assert!(RISE * RISE_REACH[0] < 0.5) };
        let [cool, warm] = TINTS;
        assert!((luma(cool) - luma(warm)).abs() < RISE);
    }
}
