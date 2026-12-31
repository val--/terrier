//! Which dwarves are hidden by the ground from the camera (main.gd stops moving their limbs, `DwarfView.be_seen`), engine-free.

use terrier_sim::Pos;

/// How far on each side of his feet, and over them, some of him may show, in blocks, with what he carries.
const ABOUT: f32 = 0.7;
const OVER: f32 = 1.4;
/// The way along a ray from one look to the next, in blocks.
const LOOK: f32 = 0.25;

/// Whether the ground hides all of one whose feet are at `feet` from far off `towards` (the way to the camera, 1 long, going up): from every corner of
/// the box he is in, a block that is `full` is on that way before `top`, the height over which there are none.
pub fn hidden(full: impl Fn(Pos) -> bool, feet: [f32; 3], towards: [f32; 3], top: f32) -> bool {
    if towards[1] < 0.05 {
        return false;
    }
    (0..8).all(|corner| {
        let side = |bit: i32| if corner & bit == 0 { -ABOUT } else { ABOUT };
        let from = [
            feet[0] + side(1),
            feet[1] + if corner & 2 == 0 { 0.1 } else { OVER },
            feet[2] + side(4),
        ];
        let looks = ((top - from[1]) / (towards[1] * LOOK)).ceil().max(0.0) as i32;
        (0..looks).any(|k| {
            let [x, y, z] =
                [0, 1, 2].map(|c| (from[c] + towards[c] * LOOK * k as f32).floor() as i32);
            y < top as i32 && full(Pos::new(x, y, z))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rock up to height 10, a gallery at 2 along x with a shaft over x = 0.
    #[test]
    fn he_is_hidden_deep_in_a_gallery_and_not_under_its_shaft_nor_outside() {
        let full = |p: Pos| p.y < 10 && !(p.z == 0 && (p.x == 0 || p.y == 2 && p.x > 0));
        let up = [0.0, 0.8, 0.6];
        let seen = |x: f32, y: f32, top: f32| !hidden(full, [x, y, 0.5], up, top);
        assert!(!seen(6.5, 2.0, 10.0));
        assert!(seen(0.5, 10.0, 10.0)); // on the ground
        assert!(seen(6.5, 2.0, 2.0)); // the ground is cut at his level
        assert!(seen(6.5, 2.0, 3.0));
        assert!(!hidden(full, [6.5, 2.0, 0.5], [1.0, 0.0, 0.0], 10.0)); // level: not told
        // Straight up the shaft.
        assert!(!hidden(full, [0.5, 8.0, 0.5], [0.0, 1.0, 0.0], 8.0));
        let wide = |p: Pos| p.y < 10 && p.x > 1;
        assert!(!hidden(wide, [0.5, 2.0, 0.5], [0.0, 1.0, 0.0], 10.0));
    }
}
