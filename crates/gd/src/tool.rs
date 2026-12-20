//! The tools the player picks from (keys 1 to 8): five orders, the stockpile and two stairs, and
//! which way a carved ramp faces, engine-free. Both views use them: the hover preview and the click give the
//! same order. The stockpile tool lays out a rectangle by dragging instead, and the digs and
//! felling take a drag too, for their order over a rectangle (`Tool::drag`, main.gd). The stair
//! tool takes a drag only: ramps down (or up, R) in a line along it (`straight_stair`); the spiral
//! tool too: as many levels of a spiral stair as the drag covers columns (`spiral_stair`).
//!
//! Direction rule: a ramp tool proposes, among the directions the sim accepts on the block, the
//! one whose entrance (the side a dwarf walks onto the ramp from: its high end for a ramp down,
//! its low end for a ramp up) is nearest a dwarf; ties go in `TURN` order. The cursor's place
//! within the cell plays no part. R turns to the next accepted direction (`next_rise`).

use terrier_sim::{Dir, OrderKind, Pos};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Dig,
    RampDown,
    RampUp,
    DigDown,
    Stockpile,
    Fell,
    Stair,
    Spiral,
}

/// The four directions a quarter turn apart, clockwise seen from above (x east, z south): the
/// order R steps through and ties are broken in.
pub const TURN: [Dir; 4] = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];

impl Tool {
    /// In key order: 1 to 8.
    pub const ALL: [Tool; 8] = [
        Tool::Dig,
        Tool::RampDown,
        Tool::RampUp,
        Tool::DigDown,
        Tool::Stockpile,
        Tool::Fell,
        Tool::Stair,
        Tool::Spiral,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Tool::Dig => "Dig",
            Tool::RampDown => "Ramp down",
            Tool::RampUp => "Ramp up",
            Tool::DigDown => "Dig down",
            Tool::Stockpile => "Stockpile",
            Tool::Fell => "Fell",
            Tool::Stair => "Stair",
            Tool::Spiral => "Spiral",
        }
    }

    /// What the tool does, as in "Can't dig: ...".
    pub const fn verb(self) -> &'static str {
        match self {
            Tool::Dig => "dig",
            Tool::RampDown => "carve a ramp down",
            Tool::RampUp => "carve a ramp up",
            Tool::DigDown => "dig down",
            Tool::Stockpile => "lay out a stockpile",
            Tool::Fell => "fell",
            Tool::Stair => "carve a stair",
            Tool::Spiral => "carve a spiral stair",
        }
    }

    /// What its order is given on, as in "5 trees to fell": "tree" for felling, "block" for the
    /// others.
    pub const fn unit(self) -> &'static str {
        match self {
            Tool::Fell => "tree",
            _ => "block",
        }
    }

    /// Where its order goes for a pick on `block` (the block a map cell shows, or the one a 3D
    /// ray meets): the cell on it for felling (a tree stands in the cell over its ground), the
    /// block itself for the others.
    pub const fn target(self, block: Pos) -> Pos {
        match self {
            Tool::Fell => block.up(),
            _ => block,
        }
    }

    pub const fn is_ramp(self) -> bool {
        matches!(self, Tool::RampDown | Tool::RampUp)
    }

    /// What a drag with this tool does: "orders" for the digs and felling (their order on the
    /// blocks or trees of a rectangle, `TerrierSim::order_area`), "stockpile" for the stockpile
    /// tool (its cells), "stair" for the stair tools (`straight_stair`, `spiral_stair`), "" for the ramp tools,
    /// which click only: each ramp has its own direction.
    pub const fn drag(self) -> &'static str {
        match self {
            Tool::Dig | Tool::DigDown | Tool::Fell => "orders",
            Tool::Stockpile => "stockpile",
            Tool::Stair | Tool::Spiral => "stair",
            Tool::RampDown | Tool::RampUp => "",
        }
    }

    /// The order this tool gives on a block, `None` for the stockpile and stair tools (a drag
    /// only); `rise`, for the ramp tools, is the direction the carved ramp rises towards.
    pub const fn order(self, rise: Dir) -> Option<OrderKind> {
        Some(match self {
            Tool::Dig => OrderKind::Dig,
            Tool::DigDown => OrderKind::DigDown,
            Tool::RampUp => OrderKind::RampUp(rise),
            Tool::RampDown => OrderKind::RampDown(rise),
            Tool::Fell => OrderKind::Fell,
            Tool::Stockpile | Tool::Stair | Tool::Spiral => return None,
        })
    }

    /// The cell a dwarf walks onto the ramp from, for the ramp this tool carves on `target`
    /// rising towards `rise`: beside its high end and one level up for a ramp down, beside its
    /// low end on the same level for a ramp up (the main spot of `Sim`'s `order_spots`). `None`
    /// for the digs.
    pub const fn entrance(self, target: Pos, rise: Dir) -> Option<Pos> {
        match self {
            Tool::RampDown => Some(rise.step(target, 1)),
            Tool::RampUp => Some(rise.opposite().step(target, 0)),
            Tool::Dig | Tool::DigDown | Tool::Stockpile | Tool::Fell => None,
            Tool::Stair | Tool::Spiral => None,
        }
    }
}

/// The stair tool's drag from block `from` to the column of `to`: a straight line from `from`
/// along the axis (x or z) the drag goes furthest on (x on a tie), one step per column up to
/// `to`'s on that axis, every ramp facing the drag, going down (`up` false: each rising back
/// towards the start) or up (rising away from it); `OrderKind::stair_step`. Each step's block
/// and ramp order, in the order they are dug; `None` for a drag that stays in `from`'s column on
/// that axis (a click).
pub fn straight_stair(up: bool, from: Pos, to: Pos) -> Option<Vec<(Pos, OrderKind)>> {
    let (kind, columns) = first_step(up, from, to)?;
    Some(
        (0..columns)
            .map(|i| (kind.stair_step(from, i).expect("a ramp order"), kind))
            .collect(),
    )
}

/// The spiral tool's drag from block `from` to the column of `to`: a spiral stair
/// (`OrderKind::spiral`, turning clockwise seen from above) of as many levels as the drag covers
/// columns along its longer axis, its first ramp on `from` facing the drag as a straight stair's
/// (`straight_stair`): the same drag reaches the same level either way. Its ramps and landings in
/// the order they are dug; `None` for a click.
pub fn spiral_stair(up: bool, from: Pos, to: Pos) -> Option<Vec<(Pos, OrderKind)>> {
    let (kind, columns) = first_step(up, from, to)?;
    kind.spiral(from, columns)
}

/// A stair drag's first ramp order (on `from`), and how many columns the drag covers along its
/// longer axis; `None` for a drag that stays in `from`'s column on that axis.
fn first_step(up: bool, from: Pos, to: Pos) -> Option<(OrderKind, i32)> {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let (len, along) = if dx.abs() >= dz.abs() {
        (dx.abs(), if dx > 0 { Dir::PlusX } else { Dir::MinusX })
    } else {
        (dz.abs(), if dz > 0 { Dir::PlusZ } else { Dir::MinusZ })
    };
    let kind = if up {
        OrderKind::RampUp(along)
    } else {
        OrderKind::RampDown(along.opposite())
    };
    (len > 0).then_some((kind, len + 1))
}

/// The direction a ramp tool proposes on `target`: among `accepted` (the rises the sim accepts
/// there), the one whose entrance is nearest one of `dwarves` (their cells), ties in `TURN`
/// order. `None` when nothing is accepted or the tool carves no ramp.
pub fn default_rise(tool: Tool, target: Pos, accepted: &[Dir], dwarves: &[Pos]) -> Option<Dir> {
    TURN.into_iter()
        .filter(|d| accepted.contains(d))
        .filter_map(|d| {
            let e = tool.entrance(target, d)?;
            let near = dwarves
                .iter()
                .map(|p| {
                    let (dx, dy, dz) = (p.x - e.x, p.y - e.y, p.z - e.z);
                    dx * dx + dy * dy + dz * dz
                })
                .min()
                .unwrap_or(0);
            Some((near, d))
        })
        // `min_by_key` keeps the first of equal keys: the tie goes in `TURN` order.
        .min_by_key(|&(near, _)| near)
        .map(|(_, d)| d)
}

/// The accepted direction after `current` in `TURN` order, wrapping (`current` itself when it is
/// the only one); `None` when nothing is accepted.
pub fn next_rise(accepted: &[Dir], current: Dir) -> Option<Dir> {
    let at = TURN.iter().position(|&d| d == current).unwrap_or(0);
    (1..=4)
        .map(|k| TURN[(at + k) % 4])
        .find(|d| accepted.contains(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_rises_the_way_given() {
        assert_eq!(
            Tool::RampUp.order(Dir::PlusX),
            Some(OrderKind::RampUp(Dir::PlusX))
        );
        assert_eq!(
            Tool::RampDown.order(Dir::MinusX),
            Some(OrderKind::RampDown(Dir::MinusX))
        );
        assert_eq!(Tool::Dig.order(Dir::PlusZ), Some(OrderKind::Dig));
        assert_eq!(Tool::DigDown.order(Dir::PlusZ), Some(OrderKind::DigDown));
        assert_eq!(Tool::Stockpile.order(Dir::PlusZ), None);
        assert_eq!(Tool::Fell.order(Dir::PlusZ), Some(OrderKind::Fell));
    }

    /// Key 6 fells: its order goes on the cell over the block picked (where a tree stands on
    /// it), over a rectangle by a drag, counted in trees.
    #[test]
    fn felling_is_key_6_on_the_cell_over_the_block_picked() {
        assert_eq!(Tool::ALL[5], Tool::Fell);
        let b = Pos::new(5, 3, 5);
        assert_eq!(Tool::Fell.target(b), Pos::new(5, 4, 5));
        assert_eq!(Tool::Dig.target(b), b);
        assert_eq!((Tool::Fell.name(), Tool::Fell.verb()), ("Fell", "fell"));
        assert_eq!((Tool::Fell.unit(), Tool::Dig.unit()), ("tree", "block"));
        assert_eq!(Tool::Fell.drag(), "orders");
        assert_eq!(Tool::Fell.entrance(b, Dir::PlusX), None);
    }

    /// Key 7: the stair tool's drag is a straight stair along its longer axis, one step a column,
    /// its ramps facing the drag: down, each rising back towards the start; up, rising away.
    /// Key 8: the spiral tool's drag is a spiral stair of as many levels as the drag covers
    /// columns along its longer axis, its first ramp the straight stair's (same start, same way),
    /// then a landing and a ramp a quarter turn clockwise on, round a pillar.
    #[test]
    fn a_spiral_drag_sets_its_levels_by_length_and_its_first_step_by_direction() {
        assert_eq!(Tool::ALL[7], Tool::Spiral);
        assert_eq!(Tool::Spiral.drag(), "stair");
        let from = Pos::new(5, 7, 5);
        for (up, to) in [(false, Pos::new(5, 7, 12)), (true, Pos::new(3, 7, 6))] {
            let spiral = spiral_stair(up, from, to).unwrap();
            let straight = straight_stair(up, from, to).unwrap();
            assert_eq!(spiral[0], straight[0]);
            let ramps = spiral.iter().filter(|(_, k)| k.ramp().is_some()).count();
            assert_eq!(ramps, straight.len());
            assert_eq!(spiral.len(), 2 * ramps - 1);
        }
        // Down south 3: a ramp rising north on `from`, its low end's corner dug (landing), then
        // a ramp a level lower heading west (clockwise from south), rising east.
        let steps = spiral_stair(false, from, Pos::new(5, 7, 8)).unwrap();
        assert_eq!(
            steps[..3],
            [
                (from, OrderKind::RampDown(Dir::MinusZ)),
                (Pos::new(5, 7, 6), OrderKind::Dig),
                (Pos::new(4, 6, 6), OrderKind::RampDown(Dir::PlusX)),
            ]
        );
        assert_eq!(spiral_stair(false, from, from), None);
    }

    #[test]
    fn a_stair_drag_is_a_line_of_ramps_along_its_longer_axis() {
        assert_eq!(Tool::ALL[6], Tool::Stair);
        assert_eq!((Tool::Stair.drag(), Tool::RampDown.drag()), ("stair", ""));
        assert_eq!(Tool::Stair.order(Dir::PlusX), None);
        let from = Pos::new(5, 7, 5);
        let shape = |up, to| {
            let steps = straight_stair(up, from, to)?;
            Some((steps[0].1, steps.len()))
        };
        // East 4 and south 1: along x, 5 steps; the level of `to` plays no part.
        assert_eq!(
            shape(false, Pos::new(9, 2, 6)),
            Some((OrderKind::RampDown(Dir::MinusX), 5))
        );
        assert_eq!(
            shape(true, Pos::new(9, 7, 6)),
            Some((OrderKind::RampUp(Dir::PlusX), 5))
        );
        // North 3, west 1: along z.
        assert_eq!(
            shape(false, Pos::new(4, 7, 2)),
            Some((OrderKind::RampDown(Dir::PlusZ), 4))
        );
        // A tie goes along x.
        assert_eq!(
            shape(true, Pos::new(3, 7, 7)),
            Some((OrderKind::RampUp(Dir::MinusX), 3))
        );
        // Down one level and one column on each step, the first on `from`, all facing alike.
        let steps = straight_stair(false, from, Pos::new(8, 7, 5)).unwrap();
        let blocks: Vec<Pos> = steps.iter().map(|&(p, _)| p).collect();
        assert_eq!(
            blocks,
            [(5, 7), (6, 6), (7, 5), (8, 4)].map(|(x, y)| Pos::new(x, y, 5))
        );
        assert!(steps.iter().all(|&(_, k)| k == steps[0].1));
        let up: Vec<i32> = (straight_stair(true, from, Pos::new(5, 7, 7))
            .unwrap()
            .iter())
        .map(|&(p, _)| p.y)
        .collect();
        assert_eq!(up, [7, 8, 9]);
        // Staying in the start's column is a click.
        assert_eq!(straight_stair(false, from, Pos::new(5, 7, 5)), None);
    }

    #[test]
    fn the_entrance_is_the_high_side_down_and_the_low_side_up() {
        let t = Pos::new(5, 3, 5);
        assert_eq!(
            Tool::RampDown.entrance(t, Dir::PlusX),
            Some(Pos::new(6, 4, 5))
        );
        assert_eq!(
            Tool::RampUp.entrance(t, Dir::PlusX),
            Some(Pos::new(4, 3, 5))
        );
        assert_eq!(Tool::Dig.entrance(t, Dir::PlusX), None);
    }

    #[test]
    fn the_default_has_its_entrance_nearest_a_dwarf() {
        let t = Pos::new(5, 3, 5);
        let all = Dir::ALL;
        // A dwarf on the floor west of a floor block: the ramp down rises west, towards him.
        let west = [Pos::new(4, 4, 5)];
        assert_eq!(
            default_rise(Tool::RampDown, t, &all, &west),
            Some(Dir::MinusX)
        );
        // The same dwarf before a wall: the ramp up rises east, away from him.
        let west_up = [Pos::new(4, 3, 5)];
        assert_eq!(
            default_rise(Tool::RampUp, t, &all, &west_up),
            Some(Dir::PlusX)
        );
        // The nearest of several dwarves wins, whichever comes first.
        let two = [Pos::new(20, 4, 5), Pos::new(5, 4, 3)];
        assert_eq!(
            default_rise(Tool::RampDown, t, &all, &two),
            Some(Dir::MinusZ)
        );
        // Only accepted directions count, however near a dwarf is to another side.
        assert_eq!(
            default_rise(Tool::RampDown, t, &[Dir::MinusZ, Dir::PlusZ], &west),
            Some(Dir::PlusZ),
            "a tie (both entrances as far from him) goes in TURN order"
        );
        assert_eq!(
            default_rise(Tool::RampDown, t, &[Dir::PlusX], &west),
            Some(Dir::PlusX)
        );
        assert_eq!(default_rise(Tool::RampDown, t, &[], &west), None);
        assert_eq!(default_rise(Tool::Dig, t, &all, &west), None);
    }

    #[test]
    fn the_default_does_not_depend_on_the_order_accepted_comes_in() {
        let t = Pos::new(5, 3, 5);
        let far = [Pos::new(50, 4, 50)];
        let a = default_rise(Tool::RampDown, t, &[Dir::MinusZ, Dir::PlusX], &far);
        let b = default_rise(Tool::RampDown, t, &[Dir::PlusX, Dir::MinusZ], &far);
        assert_eq!(a, b);
    }

    #[test]
    fn r_steps_through_the_accepted_directions_a_quarter_turn_at_a_time() {
        let all = Dir::ALL;
        assert_eq!(next_rise(&all, Dir::PlusX), Some(Dir::PlusZ));
        assert_eq!(next_rise(&all, Dir::PlusZ), Some(Dir::MinusX));
        assert_eq!(next_rise(&all, Dir::MinusX), Some(Dir::MinusZ));
        assert_eq!(next_rise(&all, Dir::MinusZ), Some(Dir::PlusX));
        let two = [Dir::MinusZ, Dir::PlusX];
        assert_eq!(next_rise(&two, Dir::PlusX), Some(Dir::MinusZ));
        assert_eq!(next_rise(&two, Dir::MinusZ), Some(Dir::PlusX));
        assert_eq!(
            next_rise(&two, Dir::PlusZ),
            Some(Dir::MinusZ),
            "from a refused one, the next accepted"
        );
        assert_eq!(next_rise(&[Dir::PlusZ], Dir::PlusZ), Some(Dir::PlusZ));
        assert_eq!(next_rise(&[], Dir::PlusZ), None);
    }
}
