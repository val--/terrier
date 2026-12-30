//! The planning view's hole in the land (`TerrierView::set_pit`): a box one looks into from any side, the ground and what stands on it left
//! out where they would hide it.

use godot::prelude::*;

/// How near a crown or a boulder comes to the line of its middle, in metres.
const HALF_WIDE: f32 = 1.5;
/// Points looked at from the foot to the top of what stands on the land, this far apart.
const EVERY: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pit {
    pub low: Vector3,
    pub high: Vector3,
}

impl Pit {
    /// Whether the line of sight from `eye` goes on into it past `at`: `sees_pit` of the shader (`MODEL_ONLY`).
    pub fn seen_past(&self, eye: Vector3, at: Vector3) -> bool {
        let along = at - eye;
        let axes = [
            (eye.x, along.x, self.low.x, self.high.x),
            (eye.y, along.y, self.low.y, self.high.y),
            (eye.z, along.z, self.low.z, self.high.z),
        ];
        let (enter, leave) = (axes.iter()).fold((1.0f32, f32::INFINITY), |(near, far), axis| {
            let &(from, by, low, high) = axis;
            let by = if by.abs() < 1e-5 { 1e-5 } else { by };
            let (one, other) = ((low - from) / by, (high - from) / by);
            (near.max(one.min(other)), far.min(one.max(other)))
        });
        leave > enter + 1e-4
    }

    /// Whether what stands on `foot`, `tall` metres, is before it or over it, seen from `eye`.
    pub fn hidden_by(&self, eye: Vector3, foot: Vector3, tall: f32) -> bool {
        let look = foot - eye;
        let across = Vector3::new(-look.z, 0.0, look.x)
            .try_normalized()
            .unwrap_or(Vector3::RIGHT);
        (0..=(tall / EVERY).ceil() as i32).any(|k| {
            let at = foot + Vector3::UP * (k as f32 * EVERY).min(tall);
            [-HALF_WIDE, 0.0, HALF_WIDE]
                .iter()
                .any(|&by| self.seen_past(eye, at + across * by))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIT: Pit = Pit {
        low: Vector3::new(10.0, 0.0, 10.0),
        high: Vector3::new(20.0, 8.0, 20.0),
    };
    /// From the south, over the ground at 8.
    const EYE: Vector3 = Vector3::new(15.0, 20.0, 35.0);

    #[test]
    fn the_ground_before_it_and_over_it_is_open_and_the_one_behind_is_not() {
        assert!(PIT.seen_past(EYE, Vector3::new(15.0, 8.0, 15.0)), "over it");
        assert!(
            PIT.seen_past(EYE, Vector3::new(15.0, 8.0, 21.0)),
            "before it"
        );
        assert!(
            !PIT.seen_past(EYE, Vector3::new(15.0, 8.0, 5.0)),
            "behind it"
        );
        assert!(
            !PIT.seen_past(EYE, Vector3::new(30.0, 8.0, 15.0)),
            "beside it"
        );
    }

    #[test]
    fn a_tree_goes_when_its_crown_alone_hides_it() {
        let foot = Vector3::new(15.0, 8.0, 28.0);
        assert!(!PIT.seen_past(EYE, foot) && !PIT.hidden_by(EYE, foot, 0.5));
        assert!(PIT.hidden_by(EYE, foot, 6.0));
        assert!(
            !PIT.hidden_by(EYE, Vector3::new(15.0, 8.0, 5.0), 3.0),
            "behind it"
        );
    }

    #[test]
    fn it_is_seen_from_inside_too() {
        assert!(PIT.seen_past(Vector3::new(15.0, 4.0, 15.0), Vector3::new(15.0, 4.0, 14.0)));
    }
}
