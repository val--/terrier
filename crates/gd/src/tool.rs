//! The order tools the player picks from (keys 1 to 4), and which way a carved ramp faces,
//! engine-free. Both views use them: the hover preview and the click give the same order.
//!
//! Direction rule: the player points at the side of the block the dwarf works from, the clicked
//! side face, or on a top (and on the 2D map) the edge of the cell nearest the cursor. A ramp up
//! rises away from that side (the dwarf walks up it from there), a ramp down rises towards it
//! (he stands there, one level up, and walks down it).

use terrier_sim::{Dir, OrderKind};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Dig,
    RampDown,
    RampUp,
    DigDown,
}

impl Tool {
    /// In key order: 1 to 4.
    pub const ALL: [Tool; 4] = [Tool::Dig, Tool::RampDown, Tool::RampUp, Tool::DigDown];

    pub const fn name(self) -> &'static str {
        match self {
            Tool::Dig => "Dig",
            Tool::RampDown => "Ramp down",
            Tool::RampUp => "Ramp up",
            Tool::DigDown => "Dig down",
        }
    }

    /// What the tool does, as in "Can't dig: ...".
    pub const fn verb(self) -> &'static str {
        match self {
            Tool::Dig => "dig",
            Tool::RampDown => "carve a ramp down",
            Tool::RampUp => "carve a ramp up",
            Tool::DigDown => "dig down",
        }
    }

    /// The order this tool gives on a block, `side` being the side the player points at.
    pub const fn order(self, side: Dir) -> OrderKind {
        match self {
            Tool::Dig => OrderKind::Dig,
            Tool::DigDown => OrderKind::DigDown,
            Tool::RampUp => OrderKind::RampUp(side.opposite()),
            Tool::RampDown => OrderKind::RampDown(side),
        }
    }
}

/// The side of a cell nearest to the point `(fx, fz)` in it (each in [0, 1]); ties go to x, then
/// to the positive side.
pub fn nearest_side(fx: f32, fz: f32) -> Dir {
    let (dx, dz) = (fx - 0.5, fz - 0.5);
    if dx.abs() >= dz.abs() {
        if dx >= 0.0 { Dir::PlusX } else { Dir::MinusX }
    } else if dz >= 0.0 {
        Dir::PlusZ
    } else {
        Dir::MinusZ
    }
}

/// The side a 3D pick points at: a side face's own side, else (a top, a cut, a slope) the edge
/// nearest to where the ray met it, `(fx, fz)` within the block's cell.
pub fn picked_side(normal: (i32, i32, i32), fx: f32, fz: f32) -> Dir {
    Dir::ALL
        .into_iter()
        .find(|d| normal.1 == 0 && d.delta() == (normal.0, normal.2))
        .unwrap_or_else(|| nearest_side(fx, fz))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramps_rise_away_from_or_towards_the_side_pointed_at() {
        assert_eq!(
            Tool::RampUp.order(Dir::MinusX),
            OrderKind::RampUp(Dir::PlusX)
        );
        assert_eq!(
            Tool::RampDown.order(Dir::MinusX),
            OrderKind::RampDown(Dir::MinusX)
        );
        assert_eq!(Tool::Dig.order(Dir::PlusZ), OrderKind::Dig);
        assert_eq!(Tool::DigDown.order(Dir::PlusZ), OrderKind::DigDown);
    }

    #[test]
    fn the_side_is_the_face_clicked_or_the_nearest_edge() {
        assert_eq!(nearest_side(0.9, 0.5), Dir::PlusX);
        assert_eq!(nearest_side(0.1, 0.4), Dir::MinusX);
        assert_eq!(nearest_side(0.45, 0.95), Dir::PlusZ);
        assert_eq!(nearest_side(0.6, 0.05), Dir::MinusZ);
        assert_eq!(
            nearest_side(0.5, 0.5),
            Dir::PlusX,
            "the centre: a fixed answer"
        );
        assert_eq!(picked_side((0, 0, -1), 0.9, 0.0), Dir::MinusZ);
        assert_eq!(picked_side((0, 1, 0), 0.1, 0.5), Dir::MinusX);
    }
}
