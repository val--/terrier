//! The tools the player picks from: seven orders, the stockpile, the ladder and the cancel tool, in
//! the tool bar's order (`Tool::ALL`, the one table the bar, the keys, the help and the shots
//! derive from), and which way a carved ramp faces, engine-free. Both views use them: the hover
//! preview and the click give the same order. The stockpile tool lays out a rectangle by dragging
//! instead, and the digs, felling and smoothing take a drag too, for their order over a rectangle
//! (`Tool::drag`, main.gd), as the cancel tool does to cancel the orders in one. The ladder
//! tool is armed on a cell by a click, its depth set by changing the level (PgDn, PgUp), and the
//! next click orders it (`ladder_levels`).
//!
//! Direction rule: a ramp tool proposes, among the directions the sim accepts on the block, the
//! one that goes on from the ramps beside it, carved, natural or ordered (`ramp_fit`: the next
//! step of a staircase, then a wider ramp), else the one whose entrance (the side a dwarf walks
//! onto the ramp from: its high end for a ramp down, its low end for a ramp up) is nearest a
//! dwarf; ties go in `TURN` order. At the foot of a ramp, in a block of its level, no ramp could
//! join it: the ramp down tool proposes the next step instead, one level down
//! (`ramp_choices`). The cursor's place within the cell plays no part. R turns to the
//! next choice.

use std::cmp::Reverse;

use terrier_sim::{Dir, OrderKind, Pos, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Dig,
    DigDown,
    Room,
    RampDown,
    RampUp,
    Ladder,
    Fell,
    Stockpile,
    Smooth,
    Fill,
    Cancel,
}

/// The four directions a quarter turn apart, clockwise seen from above (x east, z south): the
/// order R steps through and ties are broken in.
pub const TURN: [Dir; 4] = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];

impl Tool {
    /// The tool bar, left to right, grouped by intent (`group`), each with its key (`key`): main.gd derives
    /// the bar, the keys, the help and the hints from this order (`TerrierSim.tool_info`); the shots pick tools by `id`. Adding a tool is one entry
    /// here plus its arms below (the compiler asks for each). Next: the fireman pole, after
    /// Ladder in group 1 (its icon, `godot/ui/icons/pole.svg`, is ready), on a letter as the room.
    pub const ALL: [Tool; 11] = [
        Tool::Dig,
        Tool::DigDown,
        Tool::Room,
        Tool::RampDown,
        Tool::RampUp,
        Tool::Ladder,
        Tool::Fell,
        Tool::Stockpile,
        Tool::Smooth,
        Tool::Fill,
        Tool::Cancel,
    ];

    /// Its key, by position on a US keyboard: a digit, or a letter for those added once each digit had
    /// its tool, which kept theirs.
    pub const fn key(self) -> char {
        match self {
            Tool::Dig => '1',
            Tool::DigDown => '2',
            Tool::RampDown => '3',
            Tool::RampUp => '4',
            Tool::Ladder => '5',
            Tool::Fell => '6',
            Tool::Stockpile => '7',
            Tool::Smooth => '8',
            Tool::Cancel => '9',
            Tool::Room => 'B',
            Tool::Fill => 'U',
        }
    }

    /// Its id: the shots pick it by this, and its icon is `godot/ui/icons/<id>.svg`.
    pub const fn id(self) -> &'static str {
        match self {
            Tool::Dig => "dig",
            Tool::DigDown => "dig_down",
            Tool::Room => "room",
            Tool::RampDown => "ramp_down",
            Tool::RampUp => "ramp_up",
            Tool::Ladder => "ladder",
            Tool::Fell => "fell",
            Tool::Stockpile => "stockpile",
            Tool::Smooth => "smooth",
            Tool::Fill => "fill",
            Tool::Cancel => "cancel",
        }
    }

    /// Its group on the tool bar, a separator between two: 0 digging, 1 between levels, 2 wood,
    /// stone and rooms, 3 undo.
    pub const fn group(self) -> u8 {
        match self {
            Tool::Dig | Tool::DigDown | Tool::Room => 0,
            Tool::RampDown | Tool::RampUp | Tool::Ladder => 1,
            Tool::Fell | Tool::Stockpile | Tool::Smooth | Tool::Fill => 2,
            Tool::Cancel => 3,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Tool::Dig => "Dig",
            Tool::Room => "Room",
            Tool::RampDown => "Ramp down",
            Tool::RampUp => "Ramp up",
            Tool::DigDown => "Dig down",
            Tool::Stockpile => "Stockpile",
            Tool::Fell => "Fell",
            Tool::Ladder => "Ladder",
            Tool::Smooth => "Smooth",
            Tool::Fill => "Fill",
            Tool::Cancel => "Cancel",
        }
    }

    /// What the tool does, as in "Can't dig: ...".
    pub const fn verb(self) -> &'static str {
        match self {
            Tool::Dig => "dig",
            Tool::Room => "dig a room",
            Tool::RampDown => "carve a ramp down",
            Tool::RampUp => "carve a ramp up",
            Tool::DigDown => "dig down",
            Tool::Stockpile => "lay out a stockpile",
            Tool::Fell => "fell",
            Tool::Ladder => "carve a ladder",
            Tool::Smooth => "smooth",
            Tool::Fill => "fill",
            Tool::Cancel => "cancel",
        }
    }

    /// What its order is given on, as in "5 trees to fell": "tree" for felling, "wall" for
    /// smoothing (its floors are counted apart, `TerrierSim::counted`), "order" for the cancel tool, "block" for the others.
    pub const fn unit(self) -> &'static str {
        match self {
            Tool::Fell => "tree",
            Tool::Smooth => "wall",
            Tool::Cancel => "order",
            Tool::Fill => "cell",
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

    /// Why this dig does not take the block a player points at at height `y` with the map shown at
    /// `level`, naming the one that does: Dig takes the walls of the level (never the ground
    /// underfoot, which a stray click would drop a level), Dig down the floors under it. `None` when
    /// it may, and for the other tools.
    pub fn wrong_level(self, y: i32, level: i32) -> Option<String> {
        let (what, other) = match self {
            Tool::Dig if y < level => ("the floor", Tool::DigDown),
            Tool::DigDown if y >= level => ("a wall", Tool::Dig),
            _ => return None,
        };
        let (name, key) = (other.name(), other.key());
        Some(format!("this is {what}, {name} ({key}) takes it"))
    }

    /// The level a drag begun on a block at height `y` gives its orders on, the map shown at `level`:
    /// a dig's own (`wrong_level`), wherever it was begun, the block's for the other tools.
    pub const fn drag_level(self, y: i32, level: i32) -> i32 {
        match self {
            Tool::Dig if y < level => level,
            Tool::DigDown if y >= level => level - 1,
            Tool::Room => level,
            _ => y,
        }
    }

    /// The cell the fill tool lays its stone in, in the column of `block`, the map shown at `level`: the floor's when that is open, a
    /// hole, else the one over it.
    pub fn filled(world: &World, block: Pos, level: i32) -> Pos {
        let floor = Pos::new(block.x, level - 1, block.z);
        if world.in_bounds(floor) && !world.get(floor).is_solid() {
            floor
        } else {
            floor.up()
        }
    }

    pub const fn is_ramp(self) -> bool {
        matches!(self, Tool::RampDown | Tool::RampUp)
    }

    /// What a drag with this tool does: "orders" for the digs, felling and smoothing (their order on
    /// the blocks, trees or walls of a rectangle, `TerrierSim::order_area`), "stockpile" for the stockpile
    /// tool (its cells), "ladder" for the ladder tool (no drag: a click arms it, the level sets its
    /// depth, `ladder_levels`), "room" for the room tool (its floor; the level keys then set its
    /// height, and a click orders it: `TerrierSim::order_room`), "cancel" for the cancel tool (the orders the map shows in a
    /// rectangle cancelled, a click's in its cell: `TerrierSim::order_area` too), "" for the ramp
    /// tools, which click only: each ramp has its own direction.
    pub const fn drag(self) -> &'static str {
        match self {
            Tool::Dig | Tool::DigDown | Tool::Fell | Tool::Smooth | Tool::Fill => "orders",
            Tool::Stockpile => "stockpile",
            Tool::Ladder => "ladder",
            Tool::Cancel => "cancel",
            Tool::Room => "room",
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
            Tool::Smooth => OrderKind::Smooth,
            Tool::Fill => OrderKind::Fill,
            Tool::Stockpile | Tool::Ladder | Tool::Cancel | Tool::Room => return None,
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
            | Tool::Smooth
            | Tool::Fill
            | Tool::Room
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

/// The height of a ramp's edge on its `side`, in blocks over its foot (`rise`: the way it rises):
/// 0 its low end, 1 its high end, `None` along its slope.
fn ramp_edge(rise: Dir, side: Dir) -> Option<i32> {
    match side {
        s if s == rise => Some(1),
        s if s == rise.opposite() => Some(0),
        _ => None,
    }
}

/// How a ramp fits those beside it (`ramp_fit`), better ones greater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RampFit {
    /// A ramp beside it on its level, and no ramp a dwarf walks onto from it or back.
    Apart,
    /// No ramp beside it, or one it joins otherwise: foot to foot, top to top.
    Plain,
    /// Side by side with one rising the same way: a wider ramp.
    Wider,
    /// In line with one rising the same way, a level up or down: a staircase.
    Stairs,
}

/// How a ramp on `target` rising towards `rise` fits the ramps beside it (`ramp_at`: the way the
/// ramp in a block rises, if there is one), by the rule dwarves walk by (`path::moves`): edges at
/// one height, or two slopes side by side rising the same way.
pub fn ramp_fit(target: Pos, rise: Dir, ramp_at: impl Fn(Pos) -> Option<Dir>) -> RampFit {
    let mut fit = None;
    let mut apart = false;
    for side in Dir::ALL {
        for dy in [0, 1, -1] {
            let Some(other) = ramp_at(side.step(target, dy)) else {
                continue;
            };
            let joined = match (ramp_edge(rise, side), ramp_edge(other, side.opposite())) {
                (Some(here), Some(there)) if here == dy + there && dy != 0 && other == rise => {
                    Some(RampFit::Stairs)
                }
                (Some(here), Some(there)) if here == dy + there => Some(RampFit::Plain),
                (None, None) if dy == 0 && other == rise => Some(RampFit::Wider),
                _ => None,
            };
            apart |= joined.is_none() && dy == 0;
            fit = fit.max(joined);
        }
    }
    fit.unwrap_or(if apart {
        RampFit::Apart
    } else {
        RampFit::Plain
    })
}

/// The direction a ramp tool proposes on `target`: among `accepted` (the rises the sim accepts
/// there), the one that fits the ramps beside it best (`ramp_fit`, `ramp_at` as there), then the
/// one whose entrance is nearest one of `dwarves` (their cells), ties in `TURN` order. `None`
/// when nothing is accepted or the tool carves no ramp.
pub fn default_rise(
    tool: Tool,
    target: Pos,
    accepted: &[Dir],
    dwarves: &[Pos],
    ramp_at: impl Fn(Pos) -> Option<Dir>,
) -> Option<Dir> {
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
            Some(((Reverse(ramp_fit(target, d, &ramp_at)), near), d))
        })
        // `min_by_key` keeps the first of equal keys: the tie goes in `TURN` order.
        .min_by_key(|&(key, _)| key)
        .map(|(_, d)| d)
}

/// A ramp a ramp tool can order: the block it goes in and the way it rises.
pub type RampChoice = (Pos, Dir);

/// What ramp tool `tool` can carve for a click on `block` of `world`, in the order R goes through
/// (`next_choice`), `accepts` saying whether the sim takes an order. For a ramp down on a block at
/// the foot of a ramp and of its level, first the next step of the staircase, one level down and
/// rising the same way (a ramp in the block itself could not join that one: its high end would
/// stand at the other's foot); then each direction accepted in the block, in `TURN` order.
pub fn ramp_choices(
    tool: Tool,
    world: &World,
    block: Pos,
    mut accepts: impl FnMut(Pos, OrderKind) -> bool,
) -> Vec<RampChoice> {
    let foot = tool == Tool::RampDown && world.is_full(block);
    let step = (TURN.into_iter())
        .filter(|d| foot && world.ramp(d.step(block, 0)) == Some(*d))
        .map(|d| (block.down(), d));
    step.chain(TURN.map(|d| (block, d)))
        .filter(|&(p, d)| tool.order(d).is_some_and(|kind| accepts(p, kind)))
        .collect()
}

/// The choice after `now`, wrapping (`now` itself when it is the only one), the first when `now`
/// is no longer one; `None` when there is none.
pub fn next_choice(choices: &[RampChoice], now: RampChoice) -> Option<RampChoice> {
    let next = (choices.iter().position(|&c| c == now)).map_or(0, |i| (i + 1) % choices.len());
    choices.get(next).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::path::moves;
    use terrier_sim::{BlockKind, MoveKind, Sim};

    /// Dig takes walls only, Dig down floors only, and a drag stays on the tool's own level.
    #[test]
    fn each_dig_keeps_to_its_level() {
        let level = 7;
        assert_eq!(Tool::Dig.wrong_level(7, level), None);
        assert_eq!(
            Tool::Dig.wrong_level(6, level).as_deref(),
            Some("this is the floor, Dig down (2) takes it")
        );
        assert_eq!(Tool::DigDown.wrong_level(6, level), None);
        assert_eq!(Tool::DigDown.wrong_level(4, level), None, "a pit's floor");
        assert_eq!(
            Tool::DigDown.wrong_level(7, level).as_deref(),
            Some("this is a wall, Dig (1) takes it")
        );
        assert_eq!(Tool::Dig.drag_level(6, level), 7);
        assert_eq!(Tool::Dig.drag_level(7, level), 7);
        assert_eq!(Tool::DigDown.drag_level(7, level), 6);
        assert_eq!(Tool::DigDown.drag_level(4, level), 4);
        // A room's floor is the level shown, wherever its drag begins.
        assert_eq!(Tool::Room.drag_level(6, level), 7);
        assert_eq!(Tool::Room.wrong_level(6, level), None);
        for tool in Tool::ALL {
            if !matches!(tool, Tool::Dig | Tool::DigDown | Tool::Room) {
                assert_eq!(tool.wrong_level(6, level), None);
                assert_eq!(tool.drag_level(6, level), 6);
            }
        }
    }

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

    #[test]
    fn the_fill_tool_takes_the_hole_else_the_cell_over_the_floor() {
        let mut w = World::new(Pos::new(4, 6, 4));
        for y in 0..3 {
            for x in 0..4 {
                w.set(Pos::new(x, y, 1), BlockKind::Rock);
            }
        }
        w.set(Pos::new(1, 2, 1), BlockKind::Air);
        w.set(Pos::new(1, 1, 1), BlockKind::Air);
        let filled = |x| Tool::filled(&w, Pos::new(x, 0, 1), 3);
        assert_eq!(filled(1), Pos::new(1, 2, 1));
        assert_eq!(filled(2), Pos::new(2, 3, 1));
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
        let keys: std::collections::BTreeSet<char> = Tool::ALL.iter().map(|t| t.key()).collect();
        assert_eq!(keys.len(), Tool::ALL.len(), "one key per tool");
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
            default_rise(Tool::RampDown, t, &all, &west, |_| None),
            Some(Dir::MinusX)
        );
        // The same dwarf before a wall: the ramp up rises east, away from him.
        let west_up = [Pos::new(4, 3, 5)];
        assert_eq!(
            default_rise(Tool::RampUp, t, &all, &west_up, |_| None),
            Some(Dir::PlusX)
        );
        // The nearest of several dwarves wins, whichever comes first.
        let two = [Pos::new(20, 4, 5), Pos::new(5, 4, 3)];
        assert_eq!(
            default_rise(Tool::RampDown, t, &all, &two, |_| None),
            Some(Dir::MinusZ)
        );
        // Only accepted directions count, however near a dwarf is to another side.
        assert_eq!(
            default_rise(Tool::RampDown, t, &[Dir::MinusZ, Dir::PlusZ], &west, |_| {
                None
            }),
            Some(Dir::PlusZ),
            "a tie (both entrances as far from him) goes in TURN order"
        );
        assert_eq!(
            default_rise(Tool::RampDown, t, &[Dir::PlusX], &west, |_| None),
            Some(Dir::PlusX)
        );
        assert_eq!(default_rise(Tool::RampDown, t, &[], &west, |_| None), None);
        assert_eq!(default_rise(Tool::Dig, t, &all, &west, |_| None), None);
    }

    #[test]
    fn the_default_does_not_depend_on_the_order_accepted_comes_in() {
        let t = Pos::new(5, 3, 5);
        let far = [Pos::new(50, 4, 50)];
        let a = default_rise(Tool::RampDown, t, &[Dir::MinusZ, Dir::PlusX], &far, |_| {
            None
        });
        let b = default_rise(Tool::RampDown, t, &[Dir::PlusX, Dir::MinusZ], &far, |_| {
            None
        });
        assert_eq!(a, b);
    }

    #[test]
    fn r_steps_through_the_choices_and_wraps() {
        let t = Pos::new(5, 3, 5);
        let two = [(t.down(), Dir::MinusX), (t, Dir::PlusZ)];
        assert_eq!(next_choice(&two, two[0]), Some(two[1]));
        assert_eq!(next_choice(&two, two[1]), Some(two[0]));
        let gone = (t, Dir::PlusX);
        assert_eq!(next_choice(&two, gone), Some(two[0]), "no longer a choice");
        assert_eq!(next_choice(&two[..1], two[0]), Some(two[0]));
        assert_eq!(next_choice(&[], gone), None);
    }

    /// Every fit agrees with where dwarves walk: a ramp apart from the one beside it is one no
    /// dwarf walks onto from it, on a floor two ramps are carved in, all ways round.
    #[test]
    fn a_ramp_fits_another_when_dwarves_walk_between_them() {
        let at = Pos::new(4, 3, 4);
        for (side, dy) in Dir::ALL.into_iter().flat_map(|s| [(s, 0), (s, 1), (s, -1)]) {
            for (rise, other) in Dir::ALL.into_iter().flat_map(|a| Dir::ALL.map(|b| (a, b))) {
                let beside = side.step(at, dy);
                let mut w = World::new(Pos::new(9, 8, 9));
                for y in 0..=beside.y.min(at.y) - 1 {
                    for (x, z) in (0..9).flat_map(|x| (0..9).map(move |z| (x, z))) {
                        w.set(Pos::new(x, y, z), BlockKind::Rock);
                    }
                }
                for (p, d) in [(at, rise), (beside, other)] {
                    w.set(p.down(), BlockKind::Rock);
                    w.set_ramp(p, BlockKind::Rock, d);
                }
                let fit = ramp_fit(at, rise, |p| w.ramp(p).filter(|_| p != at));
                let walks = moves(&w, at).any(|(q, _)| q == beside);
                let what = format!("{rise:?} by {other:?} on {side:?}, {dy}: {fit:?}");
                if dy == 0 {
                    assert_eq!(fit != RampFit::Apart, walks, "{what}");
                }
                assert!(walks || fit <= RampFit::Plain, "{what}");
                if fit == RampFit::Stairs {
                    assert!(rise == other && dy != 0, "{what}");
                }
            }
        }
    }

    /// The player's case: a ramp down, then a click on the block at its foot, a dwarf on the
    /// other side. The next step goes one level down the same way, and once dug the dwarf walks
    /// the staircase; beside the ramp, a second one rises as it does, wherever the dwarf is.
    #[test]
    fn a_ramp_down_goes_on_from_the_ramp_beside_it() {
        let mut w = World::new(Pos::new(16, 10, 16));
        for (x, y, z) in
            (0..16).flat_map(|x| (0..6).flat_map(move |y| (0..16).map(move |z| (x, y, z))))
        {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        let first = Pos::new(6, 5, 8);
        w.set_ramp(first, BlockKind::Rock, Dir::MinusX);
        let start = Pos::new(9, 6, 11);
        let mut sim = Sim::with_world(1, w, &[start]);
        let tool = Tool::RampDown;
        let dwarves = [start];
        let choices = |sim: &Sim, b: Pos| {
            ramp_choices(tool, sim.world(), b, |p, k| sim.check_order(p, k).is_ok())
        };
        let foot = Dir::PlusX.step(first, 0);
        let step = (foot.down(), Dir::MinusX);
        let got = choices(&sim, foot);
        assert_eq!(got[0], step);
        assert!(
            got.len() > 1 && got[1..].iter().all(|c| c.0 == foot),
            "{got:?}"
        );

        let wide = Dir::PlusZ.step(first, 0);
        let accepted: Vec<Dir> = choices(&sim, wide).iter().map(|c| c.1).collect();
        assert_eq!(accepted.len(), 3, "all but off the first ramp's side");
        let ramp_at = |p| sim.world().ramp(p);
        let rise = |ramps: bool| {
            default_rise(tool, wide, &accepted, &dwarves, |p| {
                ramp_at(p).filter(|_| ramps)
            })
        };
        assert_eq!(rise(true), Some(Dir::MinusX), "as the ramp beside it");
        assert_ne!(rise(false), Some(Dir::MinusX), "the dwarf is not there");

        sim.order(step.0, OrderKind::RampDown(step.1)).unwrap();
        for _ in 0..600 {
            sim.tick();
        }
        assert_eq!(sim.world().ramp(step.0), Some(Dir::MinusX));
        assert!(moves(sim.world(), first).any(|(q, k)| q == step.0 && k == MoveKind::RampDown));
    }
}
