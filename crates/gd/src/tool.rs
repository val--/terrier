//! The tools the player picks from: five orders, the stockpile, the ladder and the cancel tool, in
//! the tool bar's order (`Tool::ALL`, the one table the bar, the keys, the help and the shots
//! derive from), and which way a carved ramp faces, engine-free. Both views use them: the hover
//! preview and the click give the same order. The stockpile tool lays out a rectangle by dragging
//! instead, and the digs and felling take a drag too, for their order over a rectangle
//! (`Tool::drag`, main.gd), as the cancel tool does to cancel the orders in one. The ladder
//! tool is armed on a cell by a click, its depth set by changing the level (PgDn, PgUp), and the
//! next click orders it (`ladder_levels`).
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
    DigDown,
    RampDown,
    RampUp,
    Ladder,
    Fell,
    Stockpile,
    Cancel,
}

/// The four directions a quarter turn apart, clockwise seen from above (x east, z south): the
/// order R steps through and ties are broken in.
pub const TURN: [Dir; 4] = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];

impl Tool {
    /// The tool bar, left to right, grouped by intent (`group`): a tool's key is its digit,
    /// position + 1, and main.gd derives the bar, the keys, the help and the hints from this
    /// order (`TerrierSim.tool_info`); the shots pick tools by `id`. Adding a tool is one entry
    /// here plus its arms below (the compiler asks for each). Next: the fireman pole, after
    /// Ladder in group 1 (its icon, `godot/ui/icons/pole.svg`, is ready); the keys after it shift.
    pub const ALL: [Tool; 8] = [
        Tool::Dig,
        Tool::DigDown,
        Tool::RampDown,
        Tool::RampUp,
        Tool::Ladder,
        Tool::Fell,
        Tool::Stockpile,
        Tool::Cancel,
    ];

    /// Its id: the shots pick it by this, and its icon is `godot/ui/icons/<id>.svg`.
    pub const fn id(self) -> &'static str {
        match self {
            Tool::Dig => "dig",
            Tool::DigDown => "dig_down",
            Tool::RampDown => "ramp_down",
            Tool::RampUp => "ramp_up",
            Tool::Ladder => "ladder",
            Tool::Fell => "fell",
            Tool::Stockpile => "stockpile",
            Tool::Cancel => "cancel",
        }
    }

    /// Its group on the tool bar, a separator between two: 0 digging, 1 between levels, 2 wood
    /// and stone, 3 undo.
    pub const fn group(self) -> u8 {
        match self {
            Tool::Dig | Tool::DigDown => 0,
            Tool::RampDown | Tool::RampUp | Tool::Ladder => 1,
            Tool::Fell | Tool::Stockpile => 2,
            Tool::Cancel => 3,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Tool::Dig => "Dig",
            Tool::RampDown => "Ramp down",
            Tool::RampUp => "Ramp up",
            Tool::DigDown => "Dig down",
            Tool::Stockpile => "Stockpile",
            Tool::Fell => "Fell",
            Tool::Ladder => "Ladder",
            Tool::Cancel => "Cancel",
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
            Tool::Ladder => "carve a ladder",
            Tool::Cancel => "cancel",
        }
    }

    /// What its order is given on, as in "5 trees to fell": "tree" for felling, "order" for the
    /// cancel tool, "block" for the others.
    pub const fn unit(self) -> &'static str {
        match self {
            Tool::Fell => "tree",
            Tool::Cancel => "order",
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
    /// tool (its cells), "ladder" for the ladder tool (no drag: a click arms it, the level sets its
    /// depth, `ladder_levels`), "cancel" for the cancel tool (the orders the map shows in a
    /// rectangle cancelled, a click's in its cell: `TerrierSim::order_area` too), "" for the ramp
    /// tools, which click only: each ramp has its own direction.
    pub const fn drag(self) -> &'static str {
        match self {
            Tool::Dig | Tool::DigDown | Tool::Fell => "orders",
            Tool::Stockpile => "stockpile",
            Tool::Ladder => "ladder",
            Tool::Cancel => "cancel",
            Tool::RampDown | Tool::RampUp => "",
        }
    }

    /// The order this tool gives on a block, `None` for the stockpile (a drag only), the ladder
    /// (`TerrierSim::order_ladder`) and the cancel tool (it gives none); `rise`, for the ramp tools, is the direction the carved ramp rises towards.
    pub const fn order(self, rise: Dir) -> Option<OrderKind> {
        Some(match self {
            Tool::Dig => OrderKind::Dig,
            Tool::DigDown => OrderKind::DigDown,
            Tool::RampUp => OrderKind::RampUp(rise),
            Tool::RampDown => OrderKind::RampDown(rise),
            Tool::Fell => OrderKind::Fell,
            Tool::Stockpile | Tool::Ladder | Tool::Cancel => return None,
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
            Tool::Dig
            | Tool::DigDown
            | Tool::Stockpile
            | Tool::Fell
            | Tool::Ladder
            | Tool::Cancel => None,
        }
    }
}

/// The ladder tool armed on the map at level `armed` and the map shown at level `shown`: how
/// many levels the ladder links and whether it goes up from the armed level (`shown` above it)
/// or down. 0 levels while both are the same level.
pub const fn ladder_levels(armed: i32, shown: i32) -> (i32, bool) {
    ((shown - armed).abs(), shown > armed)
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

    /// Felling: its order goes on the cell over the block picked (where a tree stands on it),
    /// over a rectangle by a drag, counted in trees.
    #[test]
    fn felling_goes_on_the_cell_over_the_block_picked() {
        let b = Pos::new(5, 3, 5);
        assert_eq!(Tool::Fell.target(b), Pos::new(5, 4, 5));
        assert_eq!(Tool::Dig.target(b), b);
        assert_eq!((Tool::Fell.name(), Tool::Fell.verb()), ("Fell", "fell"));
        assert_eq!((Tool::Fell.unit(), Tool::Dig.unit()), ("tree", "block"));
        assert_eq!(Tool::Fell.drag(), "orders");
        assert_eq!(Tool::Fell.entrance(b, Dir::PlusX), None);
    }

    /// The ladder tool takes no drag; its depth and way come from the level shown against the
    /// one it was armed on.
    #[test]
    fn a_ladder_links_the_armed_level_to_the_shown_one() {
        assert_eq!((Tool::Ladder.drag(), Tool::RampDown.drag()), ("ladder", ""));
        assert_eq!(Tool::Ladder.order(Dir::PlusX), None);
        assert_eq!(ladder_levels(7, 3), (4, false));
        assert_eq!(ladder_levels(3, 7), (4, true));
        assert_eq!(ladder_levels(5, 5), (0, false));
    }

    /// The cancel tool gives no order; its drag (or click) cancels orders, counted as such.
    #[test]
    fn cancel_gives_no_order() {
        assert_eq!(Tool::Cancel.order(Dir::PlusX), None);
        assert_eq!(Tool::Cancel.drag(), "cancel");
        assert_eq!(
            (Tool::Cancel.verb(), Tool::Cancel.unit()),
            ("cancel", "order")
        );
        let b = Pos::new(5, 3, 5);
        assert_eq!(Tool::Cancel.target(b), b);
    }

    /// The bar: every tool once, ids unique, groups in bar order with no gap and no group split
    /// (a separator goes between two groups), Cancel last, apart.
    #[test]
    fn the_bar_lists_each_tool_once_in_contiguous_groups() {
        for (i, t) in Tool::ALL.iter().enumerate() {
            assert!(
                Tool::ALL[..i].iter().all(|o| o != t && o.id() != t.id()),
                "{t:?} twice"
            );
        }
        for pair in Tool::ALL.windows(2) {
            let (a, b) = (pair[0].group(), pair[1].group());
            assert!(
                b == a || b == a + 1,
                "{:?} then {:?}: groups out of order",
                pair[0],
                pair[1]
            );
        }
        assert_eq!(Tool::ALL[0].group(), 0);
        let last = Tool::ALL[Tool::ALL.len() - 1];
        assert_eq!(last, Tool::Cancel);
        assert_eq!(
            Tool::ALL
                .iter()
                .filter(|t| t.group() == last.group())
                .count(),
            1
        );
        assert!(Tool::ALL.len() <= 9, "one digit key per tool");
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
