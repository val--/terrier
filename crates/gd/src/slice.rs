//! One horizontal level of the world seen from above as a Dwarf Fortress-style character map,
//! engine-free: what each cell shows, which block a click on it digs, what can be seen standing
//! where, and the glyph table that turns a cell into a character and two colours.
//!
//! Level `l` is what a dwarf standing at height `l` sees. A solid block at `l` is a wall cut by
//! the level. An open cell shows the first solid block below it: one level down, that is the
//! floor a dwarf on this level walks on; further down it is a drop, shown as that floor, darker the
//! deeper. A ramp is
//! not a wall: on the level it is a ramp going up, one level down a ramp going down. A ladder's
//! block is not a wall either: `↕` on a level it links up and down, `↑` at its foot, `↓` one
//! level over its top block, all on a grey-blue fill; a ladder still to dig shows the same signs
//! as a queued order (`queued_ladder_sign`). A tree is
//! several levels tall (`tree_height`): its `♣` on its own level, its trunk `○` on the levels
//! above, its crown's leaves `♧` around the trunk on its top levels, at the crown's edge
//! (`tree_sign`, `paint`).

use std::collections::{BTreeMap, BTreeSet};

use terrier_sim::{
    Activity, BlockKind, CROWN_LEVELS, Dwarf, ItemKind, Known, ObjectKind, OrderKind, Pos, Sim,
    Why, World, tree_height,
};

use crate::tiles::Area;

/// Map units per cell.
pub const CELL_PX: usize = 8;

/// sRGB colour, 8 bits a channel.
pub type Rgb = [u8; 3];

// The map's look: rooms lit, the ground dark. A floor a dwarf walks on is a clear mid-tone tinted
// by its material; solid ground (a wall cut by the level or the mass round it) is a dark fill of
// its material, and a wall's sides facing open space on the level carry a thin bright line
// (`paint`'s `Painted::edges`, drawn by `view2d`), as the 3D cut rims its floors. The floors are
// as dark as a mid-tone can be (relative luminance about 0.17, `the_palette_keeps_its_contrasts`)
// so every dwarf's colour reads on them at a WCAG contrast of 3 or more and the dark fill still
// reads under them at 3 or more.

const UNKNOWN_BG: Rgb = [0, 0, 0];
/// The unknown's thin hatch over its black (`Painted::hatch`): a dark slate, so the unknown never
/// reads as the solid ground's dark fill nor as outside the world.
pub const UNKNOWN_HATCH: Rgb = [34, 38, 50];
/// Outside the world, round the map (`view2d`): a slate blue, apart from the solid ground's dark
/// fill, the unknown's black and the floors' mid-tones, so the world's edge reads as an edge
/// against all of them.
pub const OUTSIDE: Rgb = [62, 74, 104];
/// The floors' fills (`floor_fill`), by material: grey-blue rock, warm dirt, green grass, all of
/// one brightness.
const ROCK_FLOOR: Rgb = [108, 114, 123];
const DIRT_FLOOR: Rgb = [133, 109, 87];
const GRASS_FLOOR: Rgb = [74, 124, 56];
/// Solid ground's dark fill (`mass`), by material: rock and dirt still apart by hue.
const ROCK_MASS: Rgb = [28, 31, 36];
const DIRT_MASS: Rgb = [38, 30, 22];
/// A wall's edge line (`edge_line`): pale for rock, tan for dirt (a grass block cut by the level is
/// dirt).
const ROCK_LINE: Rgb = [230, 233, 238];
const DIRT_LINE: Rgb = [226, 184, 138];
/// A tree: `♣`, a light green that reads on the grass floor and over lower ground.
const TREE: Rgb = [150, 240, 140];
/// A tree's trunk on the levels above its base (`Thing::Trunk`): `○`, a ring as a trunk seen from
/// above (the font's `O` reads as a zero), in a light bark brown, apart from the logs' paler wood
/// `=`, the dirt's greyer brown and the orders' orange.
const TRUNK: Rgb = [214, 150, 90];
/// A tree's crown (`Thing::Leaves`): `♧`, an outline, over the cells around the trunk on its top
/// levels (`World::crown`) at the crown's edge (`CROWN_EDGE`), in a shaded green: dimmer than the
/// level's own signs (trees, trunks, items), so a grove recedes behind them, yet over the lower
/// ground it covers.
const LEAVES: Rgb = [110, 170, 118];
const BOULDER: Rgb = [222, 222, 216];
/// A loose stone: a quiet grey a little lighter than the floors, drawn small (`view2d`): it does
/// not outshine the rooms it lies in.
const STONE: Rgb = [179, 180, 176];
/// A log: a pale wood (`=`, a log lying), apart from the stone's grey `▪`, the dirt's greyer brown
/// and the orders' orange.
const LOG: Rgb = [250, 200, 140];
/// A ration: `%`, food as Dwarf Fortress draws it, in a pale crust pink, apart from the stone's
/// grey, the log's wood, the orders' orange, the hover's yellow and the pink dwarf.
const RATION: Rgb = [244, 214, 200];
/// What lies stacked in a stockpile cell: its sign this much of the way to white, and drawn
/// larger (`view2d`), so a stack reads stronger than a loose item.
const STACK_LIFT: f32 = 0.6;
/// A sleeping dwarf's small `z` beside his disc (`view2d`): a pale night blue, apart from the
/// hover's yellow and the orders' orange.
pub const SLEEP_Z: Rgb = [200, 214, 255];
/// A ramp's sign on its floor's fill (`ramp_ink`): the fill this much as bright, dark ink.
const RAMP_INK: f32 = 0.22;
/// A ladder's fill on the map, under its `↓ ↕ ↑`: a saturated blue, apart from the floors'
/// material tints, the orders' orange and the stockpile's purple.
pub const LADDER_BG: Rgb = [47, 95, 184];
/// A ladder's sign on its fill.
const LADDER_FG: Rgb = [255, 255, 255];
/// Lower ground (2 or more levels down) is its floor's fill darker the deeper: a big first step,
/// then `LOWER_STEP` times less per level, never below `LOWER_MIN` of it (still apart from the
/// solid ground's fill), with its floor's sign (`.`, `,`) as dots `LOWER_SIGN` times its fill.
const LOWER_FIRST: f32 = 0.62;
const LOWER_STEP: f32 = 0.85;
const LOWER_MIN: f32 = 0.5;
const LOWER_SIGN: f32 = 1.6;
/// Something standing below the viewed level: its share of full brightness one level down, the
/// step per further level and the floor. Dwarves dim less, so they can still be found.
const THING_FIRST: f32 = 0.6;
const THING_STEP: f32 = 0.1;
const THING_MIN: f32 = 0.3;
const DWARF_FIRST: f32 = 0.7;
const DWARF_MIN: f32 = 0.5;
/// A stockpile cell's fill: a purple, apart from the floors' fills, the orders' orange and the
/// dwarves' colours; as bright as a floor, so an empty zone shows by its hue.
const STOCKPILE_BG: Rgb = [149, 88, 196];
/// The stockpile tool's drag on the map, (fill, outline): laying out, the zone's purple and a light
/// mauve edge; taking out (a drag from a stockpile cell), a dark veil and a grey mauve edge.
pub const AREA_ADD: [Rgb; 2] = [STOCKPILE_BG, [214, 160, 240]];
pub const AREA_REMOVE: [Rgb; 2] = [[8, 6, 10], [150, 132, 158]];
/// A dig tool's drag on the map: the queued orders' orange and a light orange edge.
pub const AREA_ORDER: [Rgb; 2] = [ORDER_BG, [255, 196, 120]];
/// How many levels up or down the map still hints at a queued order off the shown level
/// (`off_level_orders`): the level just above and the one just below, so a dig planned further
/// off never covers the shown level's own signs.
pub const ORDER_REACH: i32 = 1;
/// The map's patterns over a cell's fill (`Pattern`, drawn by `view2d` in screen pixels, the same
/// at every zoom). One rule: what is on the shown level is flat; what belongs to the level just
/// above or below is striped, down to the right (`HINT`): orange thin stripes for an order there
/// (`off_level_orders`), sparser pale ones on solid ground with dug-out space just over it
/// (`open_above`). The unknown's hatch runs the other way, dark on black (`UNKNOWN`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    /// Screen pixels from one line to the next, along a row.
    pub period: f32,
    /// Each line's width (pixels, along a row).
    pub width: f32,
    /// Where the lines start in the period (pixels), so two patterns of one way interleave.
    pub phase: f32,
    /// The lines' way on screen: `true` down to the right (`\`), `false` up to the right (`/`).
    pub down: bool,
}
/// The unknown's thin hatch (`Painted::hatch`, `UNKNOWN_HATCH`): one pixel every 6, up to the
/// right.
pub const UNKNOWN: Pattern = Pattern {
    period: 6.0,
    width: 1.0,
    phase: 0.0,
    down: false,
};
/// An order on the level just above or below: stripes of `OFF_LEVEL_STRIPE` two pixels wide
/// every 6, down to the right, over the cell's own fill, under its edge lines and what stands
/// there: a third of the cell in a duller orange, plainly weaker than the flat orange of an order
/// on the shown level, the ground still seen between them.
pub const HINT: Pattern = Pattern {
    period: 6.0,
    width: 2.0,
    phase: 0.0,
    down: true,
};
/// Solid ground with dug-out space just over it, under cover (`open_above`, `Painted::above`):
/// the same stripes, one pixel wide and pale (`above_stripe`), between the orders' (half a period
/// on), so a tunnel or stair one level up shows through from below when looked for, never as
/// bright as a lit floor nor as a wall's line.
pub const ABOVE: Pattern = Pattern {
    period: 6.0,
    width: 1.0,
    phase: 3.0,
    down: true,
};
/// The stripes of an order on the level just above or below: the orders' orange, duller.
pub const OFF_LEVEL_STRIPE: Rgb = [210, 116, 46];
/// The pale stripes over dug-out space just above (`above_stripe`): this share of the way from
/// the solid ground's fill to its wall line's colour.
const ABOVE_STRIPE_MIX: f32 = 0.35;
/// A stack's count: a digit this much brighter than the items' sign (so dimmed with it below
/// the level), on a near-black plate that reads over the sign and over any fill.
const COUNT_LIFT: f32 = 1.4;
const COUNT_PLATE: Rgb = [16, 17, 20];
/// Queued orders: the only orange on the map.
pub const ORDER_BG: Rgb = [236, 122, 28];
const ORDER_FG: Rgb = [24, 10, 0];
/// A target a dwarf has taken (`taken`) blinks between its colours and this share of their
/// brightness (`blink`), in both looks; its rhythm is `lively::BLINK_PERIOD` and
/// `BLINK_PLAIN_PERIOD`.
const TAKEN_DIM: f32 = 0.45;
/// A dwarf's disc (`view2d`): its dark ring and face.
pub const DWARF_RING: Rgb = [14, 15, 18];
/// One colour per dwarf, by index, repeating past the last, on the map (his disc) and in the 3D
/// view (his ring, his see-through): apart from each other and from every other colour that means
/// something: no yellow (hover, selection), orange or red (orders), white or grey (signs,
/// boulders, stones), leaf green (grass, trees), brown (dirt, trunks, logs) nor the ladder's blue
/// (`the_palette_keeps_its_contrasts`: `DWARF_APART` from each other, `DWARF_MARK` from the marks).
/// Each reaches a WCAG contrast of 3 or more against every floor, so the floors' mid-tone leaves
/// them light: cyan, aquamarine and lime saturated, the violet and the pinks pale, where light
/// colours have little hue to spare (the violet and the magenta are the closest pair).
const DWARVES: [Rgb; 6] = [
    [74, 225, 255],  // cyan
    [255, 180, 246], // magenta
    [196, 240, 64],  // lime
    [60, 245, 200],  // aquamarine
    [214, 198, 255], // violet
    [255, 190, 200], // pink
];

/// The block a cell shows: its material, how many levels below the shown level it is (0 a wall
/// or a ramp on the level, 1 the floor, more a drop), whether it is a ramp, and whether it is a
/// ladder block (`Some`, with whether the ladder goes on down under it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    pub kind: BlockKind,
    pub depth: i32,
    pub ramp: bool,
    pub ladder: Option<bool>,
}

/// Something standing on the ground a cell shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// The dwarf's index, which picks his colour.
    Dwarf(usize),
    Object(ObjectKind),
    /// A tree's trunk, this many levels below the shown one (0: the level crosses it; more: its
    /// top seen from above), on the levels over its base (`tree_sign`).
    Trunk(i32),
    /// A tree's leaves, this many levels below the shown one (`paint`).
    Leaves(i32),
    /// Items lying there (the first kind, if several).
    Item(ItemKind),
}

/// Everything the glyph table reads for one cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// `None` when the colony does not know the block (or the column is open to the bottom).
    pub ground: Option<Ground>,
    pub thing: Option<Thing>,
    /// A queued order targets the block the cell shows, or the tree standing there (`shown_order`):
    /// the orders' orange fill, the block's own sign left out.
    pub order: bool,
    /// The cell is a stockpile cell on the shown level (`on_level`).
    pub stockpile: bool,
    /// A ramp tool's hover preview in this colour: the block the cell shows, turned into a ramp.
    pub preview: Option<Rgb>,
    /// The cell's wall is solid ground with no open space beside it (`paint`), outside the world
    /// counting as full. In a world that hides nothing (the default), beside it on the level: the
    /// 8 blocks round it on the level are full cubes, whatever lies over or under it. In a world
    /// with hidden caverns, beside it in any direction: its block and the 26 around it are full
    /// cubes (the colony knows a wall only next to open space it has seen, so only blocks an
    /// order's first swing made known are), and the legend lists the unknown in place of it. A
    /// wall and a buried wall look the same, the dark fill: only a wall can have edge lines
    /// (`Painted::edges`), and the legend names the fill after the buried one.
    pub buried: bool,
}

/// What a cell looks like: a character in `fg` on `bg`. A space draws nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
}

/// A wall's sides and corners facing open space on the shown level (`paint`), one bit each:
/// north (z - 1), east (x + 1), south, west, then the corners north-east, south-east, south-west
/// and north-west (a corner's bit: the diagonal cell is open).
pub const EDGE_N: u8 = 1;
pub const EDGE_E: u8 = 2;
pub const EDGE_S: u8 = 4;
pub const EDGE_W: u8 = 8;
pub const EDGE_NE: u8 = 16;
pub const EDGE_SE: u8 = 32;
pub const EDGE_SW: u8 = 64;
pub const EDGE_NW: u8 = 128;
/// Each `EDGE_*` bit with the neighbour it stands for, (bit, dx, dz).
pub const EDGES: [(u8, i32, i32); 8] = [
    (EDGE_N, 0, -1),
    (EDGE_E, 1, 0),
    (EDGE_S, 0, 1),
    (EDGE_W, -1, 0),
    (EDGE_NE, 1, -1),
    (EDGE_SE, 1, 1),
    (EDGE_SW, -1, 1),
    (EDGE_NW, -1, -1),
];

/// A cell of the terrain layer as `paint` paints it: its glyph, and over it, its wall's edge
/// lines (`edges`, `EDGE_*` bits, in `line`, `view2d` drawing them a few pixels wide at any zoom),
/// the unknown's hatch (`hatch`, `UNKNOWN`) or, on a wall with dug-out space just over it
/// (`open_above`), the pale stripes of that hint in this colour (`above`, `ABOVE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Painted {
    pub glyph: Glyph,
    pub edges: u8,
    pub line: Rgb,
    pub hatch: bool,
    pub above: Option<Rgb>,
}

/// The glyph table: the one place that decides how a cell looks.
pub fn glyph(cell: Cell) -> Glyph {
    let Some(ground) = cell.ground else {
        // An order on a block the colony does not know (an area dragged into the rock): its
        // fill and nothing else, as the block is still unknown.
        let bg = if cell.order { ORDER_BG } else { UNKNOWN_BG };
        return Glyph {
            ch: ' ',
            fg: bg,
            bg,
        };
    };
    let wall =
        ground.depth == 0 && !ground.ramp && ground.ladder.is_none() && cell.preview.is_none();
    let bg = if cell.order {
        ORDER_BG
    } else if cell.stockpile {
        STOCKPILE_BG
    } else if ladder_sign(ground).is_some() && cell.preview.is_none() {
        LADDER_BG
    } else if wall {
        mass(ground.kind)
    } else if cell.preview.is_some() {
        // A ramp to be: walked on, the floor's fill.
        ground_fill(Ground {
            ramp: true,
            ..ground
        })
    } else {
        ground_fill(ground)
    };
    // Levels below the viewed one a thing stands: 0 on the level, even over a ramp's cell.
    let below = (ground.depth - i32::from(!ground.ramp)).max(0);
    let (ch, fg) = match (cell.preview, cell.thing) {
        (Some(color), _) => (
            ground_char(Ground {
                ramp: true,
                ..ground
            }),
            color,
        ),
        (None, Some(Thing::Dwarf(i))) => ('☺', scale(dwarf_color(i), dwarf_share(below))),
        (None, thing) => {
            let (ch, fg) = match thing {
                Some(Thing::Object(ObjectKind::Tree)) => {
                    ('♣', scale(TREE, thing_share(below, THING_FIRST, THING_MIN)))
                }
                Some(Thing::Object(ObjectKind::Boulder)) => (
                    '•',
                    scale(BOULDER, thing_share(below, THING_FIRST, THING_MIN)),
                ),
                Some(Thing::Trunk(k)) => {
                    ('○', scale(TRUNK, thing_share(k, THING_FIRST, THING_MIN)))
                }
                Some(Thing::Leaves(k)) => {
                    ('♧', scale(LEAVES, thing_share(k, THING_FIRST, THING_MIN)))
                }
                Some(Thing::Item(kind)) => item_sign(kind, below),
                // An order on the block hides its own sign (a ramp's, a floor's): the cell reads
                // as the order alone, the same on a known block as on an unknown one.
                _ if cell.order => (' ', ORDER_FG),
                _ if ladder_sign(ground).is_some() => (ground_char(ground), LADDER_FG),
                _ => (ground_char(ground), ground_color(ground)),
            };
            (ch, if cell.order { ORDER_FG } else { fg })
        }
    };
    Glyph { ch, fg, bg }
}

/// A sign `ch` dark on the orders' orange, as a queued order: a ladder's preview or queued level.
pub fn order_sign(ch: char) -> Glyph {
    Glyph {
        ch,
        fg: ORDER_FG,
        bg: ORDER_BG,
    }
}

/// How many levels above `level` (below when negative) a ramp order on block `p` is given from:
/// one level over a ramp down's block, a ramp up's own. 0: on `level`.
pub fn stair_offset(down: bool, p: Pos, level: i32) -> i32 {
    p.y + i32::from(down) - level
}

/// How many levels above `level` (below when negative) an order of `kind` on block `p` reads on
/// the map: where it is given from. A dig's wall, a ramp up's `▲` and a tree to fell on the
/// block's own level, a dig down's floor and a ramp down's `▼` one level over it (`stair_offset`).
pub fn order_offset(kind: OrderKind, p: Pos, level: i32) -> i32 {
    stair_offset(
        matches!(kind, OrderKind::DigDown | OrderKind::RampDown(_)),
        p,
        level,
    )
}

/// The queued orders, `tasks` (target and kind), the map shows on `level` though they are given
/// from another level (`order_offset`), `ORDER_REACH` levels up or down at most: per column not
/// showing an order of its own (`shown`, `shown_order`), the nearest one's offset (the higher on
/// a tie) and kind.
pub fn off_level_orders(
    level: i32,
    tasks: impl IntoIterator<Item = (Pos, OrderKind)>,
    shown: &[(i32, i32)],
) -> BTreeMap<(i32, i32), (i32, OrderKind)> {
    let shown: BTreeSet<&(i32, i32)> = shown.iter().collect();
    let mut off: BTreeMap<(i32, i32), (i32, OrderKind)> = BTreeMap::new();
    for (p, kind) in tasks {
        let offset = order_offset(kind, p, level);
        if offset == 0 || offset.abs() > ORDER_REACH || shown.contains(&(p.x, p.z)) {
            continue;
        }
        let slot = off.entry((p.x, p.z)).or_insert((offset, kind));
        if (offset.abs(), -offset) < (slot.0.abs(), -slot.0) {
            *slot = (offset, kind);
        }
    }
    off
}

/// The hover's words for an order of `kind` given `offset` levels off the shown one
/// (`off_level_orders`): "dig ordered 1 level below", "ramp up ordered 1 level above".
pub fn off_level_text(offset: i32, kind: OrderKind) -> String {
    let name = match kind {
        OrderKind::Dig => "dig",
        OrderKind::DigDown => "dig down",
        OrderKind::RampUp(_) => "ramp up",
        OrderKind::RampDown(_) => "ramp down",
        OrderKind::Ladder(_) => "ladder",
        OrderKind::Fell => "felling",
    };
    let n = offset.abs();
    let levels = if n == 1 { "level" } else { "levels" };
    let way = if offset < 0 { "below" } else { "above" };
    format!("{name} ordered {n} {levels} {way}")
}

/// How many levels above `level` (below when negative) the nearest level a ladder of blocks
/// `low` to `high` links is (from its foot's to the one over its top): 0 on one of them. The
/// ladder hover's offset (`view2d`).
pub fn ladder_offset_from(low: i32, high: i32, level: i32) -> i32 {
    if level < low {
        low - level
    } else if level > high + 1 {
        high + 1 - level
    } else {
        0
    }
}

/// A ladder's sign at the level `y` of the column it fills from `low` to `high` (its blocks; it
/// leads up to `high + 1`): `↑` at its foot, `↕` on its blocks above, `↓` over its top. The same
/// as the map shows once it is dug (`glyph`), for a preview and a queued ladder.
pub fn ladder_level_sign(low: i32, high: i32, y: i32) -> char {
    if y > high {
        '↓'
    } else if y > low {
        '↕'
    } else {
        '↑'
    }
}

/// Whether column `(x, z)` has dug-out space just over `level`, as the map and the 3D cut mark
/// it from below: the block over the level known to the colony and either air under cover
/// (something higher in its column: a tunnel, a room) or a ramp cut into the ground (full blocks
/// on two sides facing each other: a stair's step), not the open air over the ground nor a
/// hillside's ramps.
pub fn open_above(world: &World, known: &Known, level: i32, x: i32, z: i32) -> bool {
    let above = Pos::new(x, level + 1, z);
    if !known.contains(above) {
        return false;
    }
    let full = |dx: i32, dz: i32| world.is_full(above.offset(dx, 0, dz));
    if world.ramp(above).is_some() {
        (full(1, 0) && full(-1, 0)) || (full(0, 1) && full(0, -1))
    } else {
        world.is_air(above)
            && world
                .surface_level(x, z)
                .is_some_and(|top| top > above.y + 1)
    }
}

/// A taken cell's glyph `k` of the way into its blink (0 as `glyph` draws it, 1 the dimmest):
/// what marks it fades towards `TAKEN_DIM` of its brightness, an order's orange fill and the
/// sign on it, else the sign of the stone lying there.
pub fn blink(cell: Cell, k: f32) -> Glyph {
    let g = glyph(cell);
    let share = 1.0 - (1.0 - TAKEN_DIM) * k.clamp(0.0, 1.0);
    Glyph {
        fg: scale(g.fg, share),
        bg: if cell.order { scale(g.bg, share) } else { g.bg },
        ..g
    }
}

/// Whether the map shows the order on `p` (a block an order changes, or a tree's cell for
/// felling) on `level`: the block a cell shows (`seen_block`), or a tree standing where a viewer
/// on `level` sees it (`visible_depth`), its sign on the order's orange.
pub fn shown_order(world: &World, level: i32, p: Pos) -> bool {
    seen_block(world, level, p.x, p.z) == Some(p)
        || (world.object_at(p).is_some() && visible_depth(world, level, p).is_some())
}

/// The columns (x, z) of `level` whose target a dwarf has taken and is on his way to; they blink
/// on the map. The queued block a cell shows (`shown_order`, a tree to fell too) of a task a
/// dwarf took, until he starts digging or chopping it (the hit flash takes over: dig_feel.gd),
/// and the cell of a loose item a hauler walks to (`visible_depth`), until he picks it up or
/// lets it be (one under his feet he picks up as he takes the haul). A haul's place in a
/// stockpile stack does not blink.
pub fn taken(sim: &Sim, level: i32) -> BTreeSet<(i32, i32)> {
    let (world, dwarves) = (sim.world(), sim.dwarves());
    let digs = (sim.taken_blocks())
        .filter(|&(_, i)| dwarves[i].activity() != Activity::Digging)
        .map(|(p, _)| p)
        .filter(|&p| shown_order(world, level, p));
    let stones = (dwarves.iter())
        .filter_map(|d| Some((d.pos, d.haul_job()?)))
        .filter(|&(at, h)| !h.carrying && h.from != at)
        .map(|(_, h)| h.from)
        .filter(|&p| visible_depth(world, level, p).is_some());
    digs.chain(stones).map(|p| (p.x, p.z)).collect()
}

/// True when the dwarf sleeps (not on his way to): the map draws his `z`.
pub fn asleep(d: &Dwarf) -> bool {
    d.why() == (Why::Sleep { asleep: true })
}

/// Dwarf `index`'s own colour (`DWARVES`), on the map and in the 3D view's see-through.
pub fn dwarf_color(index: usize) -> Rgb {
    DWARVES[index % DWARVES.len()]
}

/// An item's sign and colour, `below` levels under the viewed one: lying on the ground, or small
/// at the side of the dwarf carrying it.
pub fn item_sign(kind: ItemKind, below: i32) -> (char, Rgb) {
    let (ch, base) = match kind {
        ItemKind::Stone => ('▪', STONE),
        ItemKind::Log => ('=', LOG),
        ItemKind::Ration => ('%', RATION),
    };
    (ch, scale(base, thing_share(below, THING_FIRST, THING_MIN)))
}

/// The colour of a stack's sign in a stockpile cell, from its loose sign colour `sign`: lighter
/// (`STACK_LIFT`), so a stack reads stronger than a loose item.
pub fn stack_color(sign: Rgb) -> Rgb {
    sign.map(|v| (f32::from(v) + (255.0 - f32::from(v)) * STACK_LIFT).round() as u8)
}

/// A stack's count colours, (digit, plate), from its items' sign colour `sign`.
pub fn count_colors(sign: Rgb) -> (Rgb, Rgb) {
    (scale(sign, COUNT_LIFT), COUNT_PLATE)
}

/// Ground a dwarf walks on at this level: the floor one level down, or a ramp on the level or
/// one level down.
fn walkable(g: Ground) -> bool {
    g.depth == 1 || ((g.ramp || g.ladder.is_some()) && g.depth == 0)
}

/// A dug ladder's sign as the map shows it on `ground` (`glyph`, no order nor thing over it),
/// `None` when the cell shows none: what a dwarf standing there keeps in his cell's corner.
pub fn ladder_glyph(ground: Option<Ground>) -> Option<Glyph> {
    Some(Glyph {
        ch: ladder_sign(ground?)?,
        fg: LADDER_FG,
        bg: LADDER_BG,
    })
}

/// The sign of a ladder still to dig on column (x, z) of `level`, for a cell showing a queued
/// order there: the ladder through that cell or under it (`Sim::ladder_at`, its levels built or
/// ordered) as it will show there once dug (`ladder_level_sign`), as a queued order
/// (`order_sign`). `None` when no ladder passes there.
pub fn queued_ladder_sign(sim: &Sim, level: i32, x: i32, z: i32) -> Option<Glyph> {
    let cells = sim.ladder_at(Pos::new(x, level, z))?;
    let (low, high) = (cells[0].y, cells[cells.len() - 1].y);
    Some(order_sign(ladder_level_sign(low, high, level)))
}

/// A ladder's sign when the cell shows one of its blocks on the level (`↕`, or `↑` at its
/// foot) or one level down (`↓`, its open top); `None` otherwise.
fn ladder_sign(g: Ground) -> Option<char> {
    match (g.depth, g.ladder?) {
        (0, true) => Some('↕'),
        (0, false) => Some('↑'),
        (1, _) => Some('↓'),
        _ => None,
    }
}

/// `▲` a ramp on the level, `▼` a ramp one level down, nothing on a wall or the floor (their
/// fills say it), `.` or `,` (grass) on ground further down: dots over its darker fill, a drop.
fn ground_char(g: Ground) -> char {
    if let Some(sign) = ladder_sign(g) {
        return sign;
    }
    match (g.depth, g.ramp) {
        (0, false) => ' ',
        (0, true) => '▲',
        (1, true) => '▼',
        (1, false) => ' ',
        (_, _) if g.kind == BlockKind::Grass => ',',
        _ => '.',
    }
}

/// The sign's colour on the ground `g` (no ladder, thing nor order): a ramp's dark ink on its
/// floor's fill (`RAMP_INK`), lower ground's dots lighter than its fill (`LOWER_SIGN`); a cell
/// with no sign, its fill.
fn ground_color(g: Ground) -> Rgb {
    match (g.depth, g.ramp) {
        (0, true) | (1, true) => scale(floor_fill(g), RAMP_INK),
        (d, _) if d >= 2 => scale(floor_fill(g), lower_share(d) * LOWER_SIGN),
        (0, false) => mass(g.kind),
        _ => floor_fill(g),
    }
}

/// The fill of open ground a cell shows: the floor's (`floor_fill`) where a dwarf walks at this
/// level (the floor one level down, a ramp or a ladder on the level or one level down), darker
/// the deeper below that (`lower_share`).
fn ground_fill(g: Ground) -> Rgb {
    scale(
        floor_fill(g),
        if walkable(g) {
            1.0
        } else {
            lower_share(g.depth)
        },
    )
}

/// A floor's fill, by its material. A grass block cut by the level is dirt.
fn floor_fill(g: Ground) -> Rgb {
    match g.kind {
        BlockKind::Rock => ROCK_FLOOR,
        BlockKind::Grass if g.depth > 0 || g.ramp => GRASS_FLOOR,
        BlockKind::Grass | BlockKind::Dirt => DIRT_FLOOR,
        BlockKind::Air => unreachable!("air is never the ground a cell shows"),
    }
}

/// Lower ground's share of its floor's fill, `depth` levels down (2 or more): `LOWER_FIRST`, then
/// `LOWER_STEP` times less per level, down to `LOWER_MIN`: 0.62, 0.53, 0.50.
fn lower_share(depth: i32) -> f32 {
    (LOWER_FIRST * LOWER_STEP.powi(depth - 2)).max(LOWER_MIN)
}

/// Solid ground's dark fill, by its material (a grass block is dirt).
fn mass(kind: BlockKind) -> Rgb {
    if kind == BlockKind::Rock {
        ROCK_MASS
    } else {
        DIRT_MASS
    }
}

/// A wall's edge line, by its material (a grass block is dirt).
pub fn edge_line(kind: BlockKind) -> Rgb {
    if kind == BlockKind::Rock {
        ROCK_LINE
    } else {
        DIRT_LINE
    }
}

/// The pale stripes (`ABOVE`) over solid ground of `kind` with dug-out space just over it: its
/// fill `ABOVE_STRIPE_MIX` of the way to its wall line's colour.
pub fn above_stripe(kind: BlockKind) -> Rgb {
    let (m, l) = (mass(kind), edge_line(kind));
    [0, 1, 2].map(|c| {
        (f32::from(m[c]) + (f32::from(l[c]) - f32::from(m[c])) * ABOVE_STRIPE_MIX).round() as u8
    })
}

/// Brightness of something standing `below` levels under the viewed one: full on the level,
/// `first` one level down, `THING_STEP` less per further level, never under `min`.
fn thing_share(below: i32, first: f32, min: f32) -> f32 {
    if below == 0 {
        1.0
    } else {
        (first - THING_STEP * (below - 1) as f32).max(min)
    }
}

/// Brightness of a dwarf standing `below` levels under the viewed one (the lively look dims his
/// signs and sparks by as much).
pub fn dwarf_share(below: i32) -> f32 {
    thing_share(below, DWARF_FIRST, DWARF_MIN)
}

/// A dwarf drawn this much smaller on the level (index 0), one level down (1), two or more down
/// (2), centred in his cell: both looks read it.
pub const DEPTH_SIZE: [f32; 3] = [1.0, 0.8, 0.65];

/// A dwarf's size `below` levels under the viewed one (`DEPTH_SIZE`).
pub fn dwarf_size(below: i32) -> f32 {
    DEPTH_SIZE[below.clamp(0, 2) as usize]
}

fn scale(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v as f32 * k).round().min(255.0) as u8)
}

/// The block cell `(x, z)` shows on `level`, which is also the block a click there digs: the
/// block at the level if there is one (cube or ramp), else the first block below it. `None`
/// outside the map or when the column is open down to the bottom of the world.
pub fn seen_block(world: &World, level: i32, x: i32, z: i32) -> Option<Pos> {
    let size = world.size();
    if x < 0 || z < 0 || x >= size.x || z >= size.z {
        return None;
    }
    (0..=level.min(size.y - 1))
        .rev()
        .map(|y| Pos::new(x, y, z))
        .find(|&p| !world.is_air(p))
}

/// The ground cell `(x, z)` shows on `level` (its `seen_block`), `None` when the colony does not
/// know it.
pub fn ground(world: &World, known: &Known, level: i32, x: i32, z: i32) -> Option<Ground> {
    let b = seen_block(world, level, x, z)?;
    known.contains(b).then(|| Ground {
        kind: world.get(b),
        depth: level - b.y,
        ramp: world.ramp(b).is_some(),
        ladder: world.is_ladder(b).then(|| world.is_ladder(b.down())),
    })
}

/// For something standing in cell `p` (a dwarf, tree or boulder), how many levels below `level`
/// it stands if a viewer on `level` can see it: 0 on the level itself, more when it stands on
/// the ground seen through an open cell. `None` above the level or under a wall or overhang.
/// Standing on a ramp or in a ladder block, it stands in that block's own cell.
pub fn visible_depth(world: &World, level: i32, p: Pos) -> Option<i32> {
    let ground = if world.ramp(p).is_some() || world.is_ladder(p) {
        p
    } else {
        p.down()
    };
    (p.y <= level && seen_block(world, level, p.x, p.z) == Some(ground)).then_some(level - p.y)
}

/// The dwarves each map cell shows, among those seen on the level, each given as (index, cell,
/// digging) in index order: all of them, the one digging first (his cell is the one given), then
/// by index. A map cell is a column (x, z). `(cell, dwarf indices)`, by column.
pub fn shown_dwarves(seen: impl IntoIterator<Item = (usize, Pos, bool)>) -> Vec<(Pos, Vec<usize>)> {
    let mut shown: BTreeMap<(i32, i32), (Pos, Vec<usize>, bool)> = BTreeMap::new();
    for (i, p, digging) in seen {
        let slot = shown.entry((p.x, p.z)).or_insert((p, Vec::new(), false));
        if digging && !slot.2 {
            (slot.0, slot.2) = (p, true);
            slot.1.insert(0, i);
        } else {
            slot.1.push(i);
        }
    }
    shown.into_values().map(|(p, here, _)| (p, here)).collect()
}

/// Where the discs of `n` dwarves sharing a cell sit (`view2d`, the plain look): each one's centre
/// (cells from the cell's centre, x then z) and size (of a lone dwarf's disc). One alone, centred;
/// two side by side; three or four in the cell's quarters; past four, the first four only.
pub fn shared_spots(n: usize) -> Vec<([f32; 2], f32)> {
    match n {
        0 | 1 => vec![([0.0, 0.0], 1.0)],
        2 => vec![
            ([-SHARE_OFFSET, 0.0], SHARE_SIZE),
            ([SHARE_OFFSET, 0.0], SHARE_SIZE),
        ],
        _ => [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]]
            .into_iter()
            .take(n)
            .map(|[x, z]| ([x * SHARE_OFFSET, z * SHARE_OFFSET], SHARE_SIZE))
            .collect(),
    }
}

/// The items the map shows on `level`, by column (x, z): the first kind lying in the one cell
/// of that column a viewer on `level` sees (`visible_depth`), and how many items lie there in
/// all. `items`: every cell's items as (cell, kind, count), in cell order.
pub fn shown_items(
    world: &World,
    level: i32,
    items: impl IntoIterator<Item = (Pos, ItemKind, u32)>,
) -> BTreeMap<(i32, i32), (ItemKind, u32)> {
    let mut shown: BTreeMap<(i32, i32), (ItemKind, u32)> = BTreeMap::new();
    for (p, kind, n) in items {
        if visible_depth(world, level, p).is_some() {
            shown.entry((p.x, p.z)).or_insert((kind, 0)).1 += n;
        }
    }
    shown
}

/// The columns (x, z) of the stockpile cells the map marks on `level`: those on the level
/// itself, whose floor is the level's. Stockpile cells further down are not marked.
pub fn on_level(level: i32, stockpile: impl IntoIterator<Item = Pos>) -> BTreeSet<(i32, i32)> {
    (stockpile.into_iter())
        .filter(|c| c.y == level)
        .map(|c| (c.x, c.z))
        .collect()
}

/// Every cell of `area` (a tile of the map, or all of it) on `level` with what does not move
/// (blocks, trees, boulders and the stockpile's cells), row by row: x to the right, z downward:
/// its glyph and its edge lines or hatch (`Painted`). Orders, items, dwarves and the hover are
/// drawn over it. A cell is painted the same whatever area it is painted in. `hidden`: the world
/// hides something from the colony (hidden caverns, `TerrierSim.caverns`), which `Cell::buried`
/// reads.
pub fn paint(
    world: &World,
    known: &Known,
    hidden: bool,
    level: i32,
    stockpile: impl IntoIterator<Item = Pos>,
    area: Area,
) -> Vec<Painted> {
    let size = world.size();
    // `Cell::buried`, one lookup a column (three with `hidden`): the columns of the area and one
    // round it with an open block on the level (or one level up or down); a wall is buried when
    // none of the 9 columns round it has one (outside the world: none).
    let around = area.grown(1, Area::whole(size));
    let reach = i32::from(hidden);
    let open: Vec<bool> = (around.columns())
        .map(|(x, z)| {
            (level - reach..=level + reach).any(|y| {
                let p = Pos::new(x, y, z);
                world.in_bounds(p) && !world.is_full(p)
            })
        })
        .collect();
    let on_around = |x: i32, z: i32| ((z - around.z0) * around.width() + x - around.x0) as usize;
    let open_at = |x: i32, z: i32| around.contains(x, z) && open[on_around(x, z)];
    let buried_at = |x: i32, z: i32| (-1..=1).all(|dz| (-1..=1).all(|dx| !open_at(x + dx, z + dz)));
    // The ground of the area's columns. A wall's side faces open space where the cell beside it
    // shows known ground that is not a wall (a floor, a drop, a ramp, a ladder), on the level;
    // never the unknown nor outside the world. Beside the area, a full block on the level is a
    // wall or unknown either way: only the others need their ground (most of a level underground
    // is full, so a tile's border costs little).
    let at = |x: i32, z: i32| ((z - area.z0) * area.width() + x - area.x0) as usize;
    let grounds: Vec<Option<Ground>> = (area.columns())
        .map(|(x, z)| ground(world, known, level, x, z))
        .collect();
    let is_wall = |g: Ground| g.depth == 0 && !g.ramp && g.ladder.is_none();
    let faces_open = |x: i32, z: i32| {
        let shows = if area.contains(x, z) {
            grounds[at(x, z)]
        } else {
            let p = Pos::new(x, level, z);
            if !world.in_bounds(p) || world.is_full(p) {
                return false;
            }
            ground(world, known, level, x, z)
        };
        shows.is_some_and(|g| !is_wall(g))
    };
    let mut edges: Vec<(u8, Rgb, Option<Rgb>)> =
        Vec::with_capacity((area.width() * (area.z1 - area.z0)) as usize);
    let mut cells: Vec<Cell> = area
        .columns()
        .map(|(x, z)| {
            let ground = grounds[at(x, z)];
            let wall = ground.is_some_and(is_wall);
            let buried = wall && buried_at(x, z);
            let mut mask = 0;
            // A buried wall has nothing open on the level round it: no line, nothing to look up.
            if wall && !buried {
                for (bit, dx, dz) in EDGES {
                    if faces_open(x + dx, z + dz) {
                        mask |= bit;
                    }
                }
            }
            let above = (wall && open_above(world, known, level, x, z))
                .then(|| ground.map(|g| above_stripe(g.kind)))
                .flatten();
            edges.push((mask, ground.map_or([0; 3], |g| edge_line(g.kind)), above));
            Cell {
                ground,
                buried,
                ..Cell::default()
            }
        })
        .collect();
    for (x, z) in on_level(level, stockpile) {
        if area.contains(x, z) {
            cells[at(x, z)].stockpile = true;
        }
    }
    for o in world.objects() {
        if area.contains(o.pos.x, o.pos.z) && visible_depth(world, level, o.pos).is_some() {
            cells[at(o.pos.x, o.pos.z)].thing = Some(match o.kind {
                ObjectKind::Tree => tree_sign(o.pos, level),
                kind => Thing::Object(kind),
            });
        }
    }
    // Leaves: the crown cell nearest under the level in each column around a trunk, seen down open
    // air (the ground the cell shows lies under it), never on the level's own ground (a floor or
    // ramp one level down, a wall: depth 2 or more). Only a crown's edge shows them: a crown cell
    // with all its `CROWN_EDGE` neighbours foliage or trunks on its level (inside a grove) shows
    // what lies under it. Dwarves, items and orders are drawn over them each frame: leaves hide
    // nothing that matters. The edge test looks one column round the area (`edge`), where the
    // trees two columns round it reach (a crown spans one column round its trunk).
    let edge = area.grown(1, Area::whole(size));
    let trees: Vec<(Pos, i32)> = (world.objects().iter())
        .filter(|o| o.kind == ObjectKind::Tree)
        .filter(|o| edge.grown(1, Area::whole(size)).contains(o.pos.x, o.pos.z))
        .map(|o| (o.pos, o.pos.y + tree_height(o.pos) - 1))
        .collect();
    let crown_level = |top: i32| Some(level.min(top)).filter(|&y| y > top - CROWN_LEVELS);
    // The levels leaves are drawn from, each with its cells of `edge` taken by foliage or a trunk.
    let ys: BTreeSet<i32> = trees
        .iter()
        .filter_map(|&(_, top)| crown_level(top))
        .collect();
    let on_edge = |x: i32, z: i32| ((z - edge.z0) * edge.width() + x - edge.x0) as usize;
    let edge_cells = (edge.width() * (edge.z1 - edge.z0)) as usize;
    let mut covered: BTreeMap<i32, Vec<bool>> = (ys.into_iter())
        .map(|y| (y, vec![false; edge_cells]))
        .collect();
    for &(base, top) in &trees {
        if !edge.contains(base.x, base.z) {
            continue;
        }
        for (_, taken) in covered.range_mut(base.y..=top) {
            taken[on_edge(base.x, base.z)] = true;
        }
    }
    let mut leaves = Vec::new();
    for &(base, top) in &trees {
        let Some(y) = crown_level(top) else { continue };
        for c in world.crown(base) {
            if !edge.contains(c.x, c.z) {
                continue;
            }
            if let Some(taken) = covered.get_mut(&c.y) {
                taken[on_edge(c.x, c.z)] = true;
            }
            if c.y == y && area.contains(c.x, c.z) {
                leaves.push(c);
            }
        }
    }
    for c in leaves {
        let taken = &covered[&c.y];
        let inner = CROWN_EDGE.iter().all(|&(dx, dz)| {
            let (x, z) = (c.x + dx, c.z + dz);
            (0..size.x).contains(&x) && (0..size.z).contains(&z) && taken[on_edge(x, z)]
        });
        if inner {
            continue;
        }
        let cell = &mut cells[at(c.x, c.z)];
        let k = level - c.y;
        let under = cell
            .ground
            .is_some_and(|g| g.depth >= 2 && level - g.depth < c.y);
        match cell.thing {
            None if under => cell.thing = Some(Thing::Leaves(k)),
            Some(Thing::Leaves(j)) if under && k < j => cell.thing = Some(Thing::Leaves(k)),
            _ => {}
        }
    }
    cells
        .into_iter()
        .zip(edges)
        .map(|(cell, (edges, line, above))| Painted {
            glyph: glyph(cell),
            edges,
            line: if edges == 0 { [0; 3] } else { line },
            hatch: cell.ground.is_none(),
            above,
        })
        .collect()
}

/// The neighbours a crown cell is checked against (`paint`): it shows its leaves only when one of
/// them, on its level, is neither foliage nor a trunk (the crown's edge).
const CROWN_EDGE: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// What the map shows on `level` of the tree standing at `base`, when it shows it
/// (`visible_depth`: its column open down to it): its `♣` on its own level, its trunk on the
/// levels it crosses above that, and from higher up its trunk's top, dimmed with the levels
/// between (as anything lower). One rule for every height.
pub fn tree_sign(base: Pos, level: i32) -> Thing {
    if level == base.y {
        Thing::Object(ObjectKind::Tree)
    } else {
        Thing::Trunk((level - (base.y + tree_height(base) - 1)).max(0))
    }
}

/// A loose item's sign (`view2d`, the legend): this share of a cell's size, quiet; a stack in a
/// stockpile cell's, larger (and lighter, `stack_color`).
pub const LOOSE_SIZE: f32 = 0.62;
pub const STACK_SIZE: f32 = 0.86;
/// A dwarf's disc (`view2d`): its diameter, in cells, on the shown level.
pub const DISC_SIZE: f32 = 0.8;
/// Dwarves sharing a cell (`shared_spots`): each disc this much of a lone one, its centre this far
/// (cells) from the cell's, so two touch without overlapping (the lively look's `SHARE_SHRINK`).
const SHARE_SIZE: f32 = 0.6;
const SHARE_OFFSET: f32 = 0.25;
/// A dwarf's disc is never smaller on screen than `DISC_MIN_PX` across, nor its dark ring thinner
/// than `RING_MIN_PX` (`view2d`): at the smallest zoom (4.8 px cells) a lone disc would be under 4
/// pixels, a dot with no ring, and two side by side one blob. 10 pixels is about the lone disc at
/// the start zoom (11 px): a 6 px colour core inside a 2 px ring, the thinnest ring that stays
/// dark all round once antialiased, findable on a whole screen, while a disc still fits within two
/// cells. The disc overflows its cell there; dwarves sharing a cell move apart with their discs
/// (`disc_grow`), so they still touch, never overlap.
pub const DISC_MIN_PX: f32 = 10.0;
pub const RING_MIN_PX: f32 = 2.0;

/// How much a dwarf's disc and its place in a shared cell (`shared_spots`) grow on cells of `px`
/// pixels, the disc `k` of a lone one's size (`shared_spots`, or the lively look's shrink): 1 when
/// it is `DISC_MIN_PX` across or more, else enough to be.
pub fn disc_grow(px: f32, k: f32) -> f32 {
    (DISC_MIN_PX / (DISC_SIZE * px * k).max(1e-3)).max(1.0)
}

/// A row of the map legend: its sample cell as the map draws it (`glyph`; along one side the edge
/// line `edge` of a wall facing open space; a dwarf's disc in `glyph.fg` for `disc`; the
/// unknown's hatch; the two hints' stripes, `hints`; its sign drawn at `size` of the cell) and its
/// name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegendRow {
    pub glyph: Glyph,
    pub name: &'static str,
    pub edge: Option<Rgb>,
    pub disc: bool,
    pub hatch: bool,
    pub hints: bool,
    pub size: f32,
}

/// The map legend: each sign with its name, drawn by the glyph table. A world that hides something
/// (`hidden`: a world with caverns) lists the unknown in place of the buried wall, which it shows
/// only for a block an order's first swing made known (`Cell::buried`), until the dig opens it: the
/// legend keeps one height, the one the map-first layout makes room for.
pub fn legend(hidden: bool) -> Vec<LegendRow> {
    let at = |kind, depth, ramp| {
        Some(Ground {
            kind,
            depth,
            ramp,
            ladder: None,
        })
    };
    let cell = |ground, thing| Cell {
        ground,
        thing,
        ..Cell::default()
    };
    let ladder = Some(Ground {
        kind: BlockKind::Rock,
        depth: 0,
        ramp: false,
        ladder: Some(true),
    });
    let row = |c: Cell, name| LegendRow {
        glyph: glyph(c),
        name,
        edge: None,
        disc: false,
        hatch: c.ground.is_none() && !c.order,
        hints: false,
        size: 1.0,
    };
    let lined = |kind| LegendRow {
        edge: Some(edge_line(kind)),
        ..row(cell(at(kind, 0, false), None), "")
    };
    let loose = |r: LegendRow| LegendRow {
        size: LOOSE_SIZE,
        ..r
    };
    let stone = |kind| Some(Thing::Item(kind));
    let rows = [
        (
            LegendRow {
                name: "rock wall: a pale line on its sides facing open space",
                ..lined(BlockKind::Rock)
            },
            None,
        ),
        (
            LegendRow {
                name: "dirt wall: a tan line",
                ..lined(BlockKind::Dirt)
            },
            None,
        ),
        (
            row(
                Cell {
                    buried: true,
                    ..cell(at(BlockKind::Rock, 0, false), None)
                },
                "solid rock, no open cell beside it (dirt: brown)",
            ),
            Some(false),
        ),
        (
            row(
                cell(at(BlockKind::Rock, 1, false), None),
                "rock floor on this level",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Dirt, 1, false), None),
                "dirt floor on this level",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Grass, 1, false), None),
                "grass floor on this level",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Grass, 0, true), None),
                "ramp up from this level",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Grass, 1, true), None),
                "ramp down from this level",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Dirt, 3, false), None),
                "lower ground, dotted (darker = deeper)",
            ),
            None,
        ),
        (
            row(
                cell(ladder, None),
                "ladder, up and down (↓ its top, ↑ its foot)",
            ),
            None,
        ),
        (
            LegendRow {
                disc: true,
                ..row(
                    cell(at(BlockKind::Dirt, 1, false), Some(Thing::Dwarf(0))),
                    "dwarf (a colour each)",
                )
            },
            None,
        ),
        (
            row(
                cell(
                    at(BlockKind::Grass, 1, false),
                    Some(Thing::Object(ObjectKind::Tree)),
                ),
                "tree",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Grass, 2, false), Some(Thing::Trunk(0))),
                "tree trunk, on the levels above the tree (dimmed: its top, seen from above)",
            ),
            None,
        ),
        (
            row(
                cell(at(BlockKind::Grass, 3, false), Some(Thing::Leaves(0))),
                "leaves: a tree's crown edge, around its trunk on its top two levels",
            ),
            None,
        ),
        (
            row(
                cell(
                    at(BlockKind::Grass, 1, false),
                    Some(Thing::Object(ObjectKind::Boulder)),
                ),
                "boulder",
            ),
            None,
        ),
        (
            loose(row(
                cell(at(BlockKind::Rock, 1, false), stone(ItemKind::Stone)),
                "stone (a number: how many, on a large enough cell; at a dwarf's side: carried)",
            )),
            None,
        ),
        (
            loose(row(
                cell(at(BlockKind::Grass, 1, false), stone(ItemKind::Log)),
                "log, from a felled tree (counted and carried as stones are)",
            )),
            None,
        ),
        (
            loose(row(
                cell(at(BlockKind::Grass, 1, false), stone(ItemKind::Ration)),
                "ration, food (counted and carried as stones are; a z by a dwarf: asleep)",
            )),
            None,
        ),
        (
            {
                let r = row(
                    Cell {
                        stockpile: true,
                        ..cell(at(BlockKind::Rock, 1, false), stone(ItemKind::Stone))
                    },
                    "stockpile, a stack on it larger and lighter",
                );
                LegendRow {
                    glyph: Glyph {
                        fg: stack_color(r.glyph.fg),
                        ..r.glyph
                    },
                    size: STACK_SIZE,
                    ..r
                }
            },
            None,
        ),
        (row(cell(None, None), "unknown"), Some(true)),
        (
            row(
                Cell {
                    order: true,
                    ..cell(at(BlockKind::Rock, 0, false), None)
                },
                "order queued",
            ),
            None,
        ),
        (
            LegendRow {
                hints: true,
                ..row(
                    Cell {
                        buried: true,
                        ..cell(at(BlockKind::Rock, 0, false), None)
                    },
                    "striped: from the level above or below (orange: an order; pale: dug out above)",
                )
            },
            None,
        ),
        (
            row(
                Cell {
                    order: true,
                    ..cell(
                        at(BlockKind::Grass, 1, false),
                        Some(Thing::Object(ObjectKind::Tree)),
                    )
                },
                "tree to fell",
            ),
            None,
        ),
    ];
    let blinking = LegendRow {
        glyph: blink(
            Cell {
                order: true,
                ..cell(at(BlockKind::Rock, 0, false), None)
            },
            1.0,
        ),
        name: "blinking: a dwarf is on his way to it",
        hatch: false,
        ..row(Cell::default(), "")
    };
    let ladder_to_dig = LegendRow {
        glyph: order_sign('↕'),
        name: "ladder to dig",
        hatch: false,
        ..row(Cell::default(), "")
    };
    // A row marked `Some(caverns)` shows only in a world with hidden caverns or only in one
    // without (the unknown, the solid ground's fill); the others in both.
    (rows.into_iter())
        .filter(|&(_, only)| only.is_none_or(|caverns| caverns == hidden))
        .map(|(r, _)| r)
        .chain([blinking, ladder_to_dig])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::Sim;

    /// 8 x 8 x 8, bedrock layer plus the given extra solid blocks.
    fn world(blocks: &[(i32, i32, i32)]) -> World {
        let mut w = World::new(Pos::new(8, 8, 8));
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
            }
        }
        for &(x, y, z) in blocks {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        w
    }

    fn on(kind: BlockKind, depth: i32, ramp: bool) -> Cell {
        Cell {
            ground: Some(Ground {
                kind,
                depth,
                ramp,
                ladder: None,
            }),
            ..Cell::default()
        }
    }

    fn luma(c: Rgb) -> u32 {
        c.iter().map(|&v| v as u32).sum()
    }

    /// The mean colour of a cell striped for an order one level off (`HINT`: its width over its
    /// period of it `OFF_LEVEL_STRIPE`) over its fill `g`.
    fn striped(g: Rgb) -> Rgb {
        over(g, OFF_LEVEL_STRIPE, HINT)
    }

    /// The mean colour of fill `g` under `pattern`'s lines of `line`.
    fn over(g: Rgb, line: Rgb, pattern: Pattern) -> Rgb {
        let k = pattern.width / pattern.period;
        [0, 1, 2].map(|c| (f32::from(g[c]) * (1.0 - k) + f32::from(line[c]) * k).round() as u8)
    }

    /// The relative luminance of an sRGB colour (WCAG 2), 0 to 1.
    fn luminance(c: Rgb) -> f32 {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    }

    /// The WCAG contrast of two colours, 1 to 21.
    fn contrast(a: Rgb, b: Rgb) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// CIELAB (D65) of an sRGB colour, (L, a, b).
    fn lab(c: Rgb) -> [f32; 3] {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
        let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
        let f = |t: f32| {
            if t > 0.008856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        };
        [
            116.0 * f(y) - 16.0,
            500.0 * (f(x) - f(y)),
            200.0 * (f(y) - f(z)),
        ]
    }

    /// CIE76 colour difference (CIELAB, D65) of two sRGB colours: about 2.3 is just noticeable.
    fn delta_e(a: Rgb, b: Rgb) -> f32 {
        let (p, q) = (lab(a), lab(b));
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()
    }

    /// CIELAB chroma of an sRGB colour: how colourful it is.
    fn chroma(c: Rgb) -> f32 {
        let [_, a, b] = lab(c);
        a.hypot(b)
    }

    /// The least CIE76 difference of two dwarves' colours, and of a dwarf's from the ladder's
    /// blue, a stone's grey, the orders' orange and the stockpile's purple.
    const DWARF_APART: f32 = 20.0;
    const DWARF_MARK: f32 = 25.0;

    /// The look's contrasts: every floor against every dark fill (rock and dirt, a grass floor
    /// beside a dirt one) and every dwarf against every floor at a WCAG contrast of 3 or more, as
    /// the shots measure on screen (fort.gd); the marks that mean something (the orders' orange,
    /// an order one level off's stripes over any ground, the stockpile, the ladder) and the dwarves
    /// apart from the ground and from each other (`DWARF_APART`), the dwarves from the ladder, a
    /// stone, the orange and the stockpile (`DWARF_MARK`); outside the world apart from all ground,
    /// lower ground and the unknown included; rock and dirt apart, filled or dug.
    #[test]
    fn the_palette_keeps_its_contrasts() {
        let floors = [ROCK_FLOOR, DIRT_FLOOR, GRASS_FLOOR];
        let masses = [ROCK_MASS, DIRT_MASS];
        for f in floors {
            for m in masses {
                assert!(
                    contrast(f, m) >= 3.0,
                    "floor {f:?} on fill {m:?}: {}",
                    contrast(f, m)
                );
            }
        }
        let marks = [ORDER_BG, STOCKPILE_BG, LADDER_BG];
        for (i, d) in DWARVES.iter().enumerate() {
            for f in floors {
                assert!(
                    contrast(*d, f) >= 3.0,
                    "dwarf {i} on {f:?}: {}",
                    contrast(*d, f)
                );
            }
            for m in marks.iter().chain(&[STONE]) {
                assert!(
                    delta_e(*d, *m) >= DWARF_MARK,
                    "dwarf {i} against {m:?}: {}",
                    delta_e(*d, *m)
                );
            }
            for e in &DWARVES[i + 1..] {
                assert!(
                    delta_e(*d, *e) >= DWARF_APART,
                    "dwarf {i} against {e:?}: {}",
                    delta_e(*d, *e)
                );
            }
        }
        let ground: Vec<Rgb> = floors.into_iter().chain(masses).collect();
        for &g in &ground {
            for m in marks {
                assert!(delta_e(m, g) >= 20.0, "{m:?} on {g:?}");
            }
            // An order one level off: each stripe reads on any ground, the cell apart from the
            // plain ground, and weaker than an order on the level (apart, and less colourful).
            assert!(delta_e(OFF_LEVEL_STRIPE, g) >= 30.0, "a stripe on {g:?}");
            assert!(delta_e(striped(g), g) >= 15.0, "stripes on {g:?}");
            assert!(
                delta_e(striped(g), ORDER_BG) >= 20.0 && chroma(striped(g)) < chroma(ORDER_BG),
                "stripes on {g:?}: weaker than an order"
            );
        }
        let lower = floors.map(|f| scale(f, LOWER_FIRST));
        let deepest = floors.map(|f| scale(f, LOWER_MIN));
        for g in ground
            .iter()
            .chain(&lower)
            .chain(&deepest)
            .chain(&[UNKNOWN_BG])
        {
            assert!(delta_e(OUTSIDE, *g) >= 15.0, "outside against {g:?}");
        }
        assert!(
            delta_e(ROCK_MASS, DIRT_MASS) >= 10.0,
            "rock and dirt filled"
        );
        assert!(delta_e(ROCK_FLOOR, DIRT_FLOOR) >= 20.0, "rock and dirt dug");
        assert!(
            delta_e(UNKNOWN_HATCH, UNKNOWN_BG) >= 10.0,
            "the unknown's hatch shows"
        );
        // Dug-out space just above: pale stripes that show on the mass (each line, and the cell's
        // mean), never as bright as a lit floor nor as a wall's line, apart from the orders'.
        for (kind, m) in [(BlockKind::Rock, ROCK_MASS), (BlockKind::Dirt, DIRT_MASS)] {
            let pale = above_stripe(kind);
            let cell = over(m, pale, ABOVE);
            assert!(delta_e(pale, m) >= 25.0, "{kind:?}: a pale stripe shows");
            assert!(delta_e(cell, m) >= 3.0, "{kind:?}: the striped mass");
            for f in floors {
                assert!(
                    contrast(f, cell) >= 2.5,
                    "{kind:?}: striped mass against {f:?}"
                );
            }
            assert!(
                delta_e(pale, edge_line(kind)) >= 40.0,
                "{kind:?}: against its wall line"
            );
            assert!(
                delta_e(pale, OFF_LEVEL_STRIPE) >= 40.0,
                "{kind:?}: against an order's"
            );
            assert!(
                delta_e(pale, UNKNOWN_HATCH) >= 20.0,
                "{kind:?}: against the unknown's"
            );
        }
    }

    /// The three patterns cannot be taken for one another: the unknown's hatch runs the other way
    /// from the two hints; the two hints, one way, differ by their colour (`the_palette_keeps_its_
    /// contrasts`) and width, and interleave (half a period apart).
    #[test]
    fn the_three_patterns_differ() {
        assert_ne!(UNKNOWN.down, HINT.down);
        assert_eq!(HINT.down, ABOVE.down);
        assert_eq!(HINT.period, ABOVE.period);
        const { assert!(ABOVE.width < HINT.width) };
        assert_eq!(ABOVE.phase - HINT.phase, HINT.period / 2.0);
    }

    /// A dwarf's disc reaches `DISC_MIN_PX` on small cells (two sharing one too, still touching),
    /// and keeps its size on larger ones.
    #[test]
    fn discs_keep_a_least_size_on_screen() {
        let smallest = 4.8;
        let lone = disc_grow(smallest, 1.0);
        assert!((DISC_SIZE * smallest * lone - DISC_MIN_PX).abs() < 1e-3);
        let spots = shared_spots(2);
        let k = spots[0].1;
        let grow = disc_grow(smallest, k);
        let across = DISC_SIZE * smallest * k * grow;
        let apart = (spots[1].0[0] - spots[0].0[0]) * smallest * grow;
        assert!((across - DISC_MIN_PX).abs() < 1e-3, "each of two: {across}");
        assert!(
            apart >= across,
            "two sharing a cell do not overlap: {apart} {across}"
        );
        assert_eq!(disc_grow(32.0, 1.0), 1.0, "a large cell: as drawn");
        assert_eq!(disc_grow(32.0, k), 1.0);
    }

    #[test]
    fn walls_are_the_dark_fill_of_their_material_with_no_sign() {
        let rock = glyph(on(BlockKind::Rock, 0, false));
        let dirt = glyph(on(BlockKind::Dirt, 0, false));
        let fill = |bg| Glyph {
            ch: ' ',
            fg: bg,
            bg,
        };
        assert_eq!(rock, fill(ROCK_MASS));
        assert_eq!(dirt, fill(DIRT_MASS));
        assert_eq!(
            glyph(on(BlockKind::Grass, 0, false)),
            dirt,
            "a grass block cut by the level is a dirt wall"
        );
        assert_eq!(edge_line(BlockKind::Rock), ROCK_LINE);
        assert_eq!(edge_line(BlockKind::Dirt), DIRT_LINE);
        assert_eq!(edge_line(BlockKind::Grass), DIRT_LINE);
        let open = glyph(on(BlockKind::Rock, 1, false)).bg;
        assert!(luma(rock.bg) * 2 < luma(open) && luma(dirt.bg) * 2 < luma(open));
    }

    #[test]
    fn floors_are_lit_in_their_material_with_no_sign() {
        for (kind, fill) in [
            (BlockKind::Rock, ROCK_FLOOR),
            (BlockKind::Dirt, DIRT_FLOOR),
            (BlockKind::Grass, GRASS_FLOOR),
        ] {
            let g = glyph(on(kind, 1, false));
            assert_eq!((g.ch, g.bg), (' ', fill), "{kind:?}");
        }
    }

    #[test]
    fn dirt_is_a_neutral_brown_never_the_orders_orange() {
        // Saturation (max - min) / max, and the hue's distance from the order orange.
        let sat = |c: Rgb| {
            let (max, min) = (*c.iter().max().unwrap(), *c.iter().min().unwrap());
            (max - min) as f32 / max as f32
        };
        assert!(sat(DIRT_FLOOR) < 0.4, "{}", sat(DIRT_FLOOR));
        assert!(sat(DIRT_LINE) < 0.4, "{}", sat(DIRT_LINE));
        assert!(sat(ORDER_BG) > 0.8);
        for g in [
            glyph(on(BlockKind::Dirt, 0, false)),
            glyph(on(BlockKind::Dirt, 1, false)),
        ] {
            assert_ne!(g.fg, ORDER_BG);
            assert_ne!(g.bg, ORDER_BG);
        }
    }

    #[test]
    fn deeper_ground_shows_its_depth_darker_each_level_with_dots() {
        let one = glyph(on(BlockKind::Dirt, 1, false));
        let two = glyph(on(BlockKind::Dirt, 2, false));
        let three = glyph(on(BlockKind::Dirt, 3, false));
        let nine = glyph(on(BlockKind::Dirt, 9, false));
        let deep = glyph(on(BlockKind::Rock, 12, false));
        assert_eq!(
            (one.ch, one.bg),
            (' ', DIRT_FLOOR),
            "one level down is the floor, lit"
        );
        for g in [two, three, nine, deep] {
            assert_eq!(g.ch, '.', "dotted, no digit");
            assert!(luma(g.fg) > luma(g.bg), "the dots lighter than their fill");
        }
        assert_eq!(two.bg, scale(DIRT_FLOOR, LOWER_FIRST), "a big first step");
        assert_eq!(two.fg, scale(DIRT_FLOOR, LOWER_FIRST * LOWER_SIGN));
        assert_eq!(three.bg, scale(DIRT_FLOOR, LOWER_FIRST * LOWER_STEP));
        assert_eq!(nine.bg, scale(DIRT_FLOOR, LOWER_MIN), "the darkest step");
        assert_eq!(nine, glyph(on(BlockKind::Dirt, 20, false)));
        assert!(luma(one.bg) > luma(two.bg) && luma(two.bg) > luma(three.bg));
        assert!(
            luma(deep.bg) > luma(ROCK_MASS) * 3 / 2,
            "still apart from the solid ground's fill far down"
        );
        // The same hue, only darker: the channels keep the material's order.
        assert!(three.bg[0] > three.bg[1] && three.bg[1] > three.bg[2]);
        assert_eq!(
            glyph(on(BlockKind::Grass, 2, true)).ch,
            ',',
            "a ramp further down is a drop, seen as its floor"
        );
    }

    #[test]
    fn the_floor_on_this_level_is_lit_and_lower_ground_darker() {
        for (kind, base) in [
            (BlockKind::Grass, GRASS_FLOOR),
            (BlockKind::Dirt, DIRT_FLOOR),
            (BlockKind::Rock, ROCK_FLOOR),
        ] {
            let floor = glyph(on(kind, 1, false));
            assert_eq!(floor.bg, base);
            let lower = glyph(on(kind, 2, false));
            assert!(luma(floor.bg) * 2 > luma(lower.bg) * 3, "a clear step down");
            let (up, down) = (glyph(on(kind, 0, true)), glyph(on(kind, 1, true)));
            assert_eq!((up.ch, up.bg), ('▲', floor.bg), "a ramp up is walked on");
            assert_eq!((down.ch, down.bg), ('▼', floor.bg), "so is a ramp down");
            assert_eq!(up.fg, scale(base, RAMP_INK));
            assert!(luma(up.fg) * 3 < luma(floor.bg), "dark ink");
        }
    }

    #[test]
    fn unknown_is_blank_on_black() {
        assert_eq!(
            glyph(Cell::default()),
            Glyph {
                ch: ' ',
                fg: UNKNOWN_BG,
                bg: [0, 0, 0]
            }
        );
        let ordered = Cell {
            order: true,
            ..Cell::default()
        };
        assert_eq!(
            glyph(ordered),
            Glyph {
                ch: ' ',
                fg: ORDER_BG,
                bg: ORDER_BG
            },
            "an order on an unknown block (an area dragged into the rock) shows, blank"
        );
    }

    /// The rule `Cell::buried` states, block by block, against which `paint`'s faster reading
    /// of it is checked: the blocks round `p` on its level (`hidden`: and one level up and down)
    /// full cubes, outside the world counting as full.
    fn buried(world: &World, hidden: bool, p: Pos) -> bool {
        let reach = i32::from(hidden);
        (-reach..=reach).all(|dy| {
            (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    let q = p.offset(dx, dy, dz);
                    !world.in_bounds(q) || world.is_full(q)
                })
            })
        })
    }

    #[test]
    fn buried_ground_is_the_dark_fill_of_a_wall() {
        let buried = |kind| Cell {
            buried: true,
            ..on(kind, 0, false)
        };
        for (kind, fill) in [(BlockKind::Rock, ROCK_MASS), (BlockKind::Dirt, DIRT_MASS)] {
            assert_eq!(
                glyph(buried(kind)),
                Glyph {
                    ch: ' ',
                    fg: fill,
                    bg: fill
                }
            );
            assert_eq!(
                glyph(buried(kind)),
                glyph(on(kind, 0, false)),
                "a wall's fill"
            );
        }
        let ordered = Cell {
            order: true,
            ..buried(BlockKind::Rock)
        };
        assert_eq!(
            glyph(ordered),
            glyph(Cell {
                order: true,
                ..on(BlockKind::Rock, 0, false)
            })
        );
        assert_ne!(
            glyph(buried(BlockKind::Rock)).bg,
            UNKNOWN_BG,
            "rock, not the unknown"
        );
    }

    /// Outside the world (`OUTSIDE`) is apart from every background the legend shows on the
    /// ground (CIE76 15 or more), with caverns and without; the marks (orders, stockpile, ladder)
    /// have hues of their own.
    #[test]
    fn outside_the_world_stands_apart_from_every_ground_background() {
        for hidden in [false, true] {
            for row in legend(hidden) {
                let bg = row.glyph.bg;
                if [ORDER_BG, STOCKPILE_BG, LADDER_BG].contains(&bg)
                    || row.name.starts_with("blinking")
                {
                    continue;
                }
                assert!(
                    delta_e(OUTSIDE, bg) >= 15.0,
                    "{}: {bg:?} against {OUTSIDE:?}",
                    row.name
                );
            }
        }
    }

    /// Rock up to y = 5, all known, one room dug at level 4 ((2..=4, 4, 3)): on level 4 its
    /// walls (the cells around it, the corners diagonal to it too) carry edge lines on exactly the
    /// sides and corners facing the room, in the rock's line; the rock further out none; all of
    /// it the rock's dark fill with no sign, with caverns and without. On level 5, the top under
    /// the open sky, over the room, nothing is open on the level: no line. On level 3, under the
    /// room: no line, the same dark fill, and over the solid ground with the room just over it
    /// (`open_above`) the pale stripes of that hint (`above_stripe`), none round it.
    #[test]
    fn the_map_lines_exactly_the_wall_sides_facing_open_space() {
        let mut w = World::new(Pos::new(8, 8, 8));
        for y in 0..6 {
            for z in 0..8 {
                for x in 0..8 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        for x in 2..=4 {
            w.set(Pos::new(x, 4, 3), BlockKind::Air);
        }
        let known = Known::all(w.size());
        let whole = Area::whole(w.size());
        let at = |cells: &[Painted], x: i32, z: i32| cells[(z * 8 + x) as usize];
        let wall = Glyph {
            ch: ' ',
            fg: ROCK_MASS,
            bg: ROCK_MASS,
        };
        for hidden in [false, true] {
            let four = paint(&w, &known, hidden, 4, [], whole);
            let floor = at(&four, 3, 3);
            assert_eq!(
                (floor.glyph.bg, floor.edges),
                (ROCK_FLOOR, 0),
                "the room's floor"
            );
            for (x, z, edges) in [
                (3, 2, EDGE_S | EDGE_SE | EDGE_SW),
                (3, 4, EDGE_N | EDGE_NE | EDGE_NW),
                (1, 3, EDGE_E),
                (5, 3, EDGE_W),
                (1, 2, EDGE_SE),
                (5, 4, EDGE_NW),
                (2, 2, EDGE_S | EDGE_SE),
                (0, 0, 0),
                (6, 3, 0),
                (3, 5, 0),
                (7, 7, 0),
            ] {
                let p = at(&four, x, z);
                assert_eq!(p.glyph, wall, "({x}, {z}), hidden {hidden}");
                assert_eq!(p.edges, edges, "({x}, {z}), hidden {hidden}");
                let line = if edges == 0 { [0; 3] } else { ROCK_LINE };
                assert_eq!((p.line, p.hatch), (line, false), "({x}, {z})");
            }
            let five = paint(&w, &known, hidden, 5, [], whole);
            assert!(
                five.iter().all(|p| p.edges == 0 && p.glyph == wall),
                "level 5"
            );
        }
        let pale = above_stripe(BlockKind::Rock);
        for hidden in [false, true] {
            let three = paint(&w, &known, hidden, 3, [], whole);
            assert!(three.iter().all(|p| p.edges == 0), "level 3");
            for x in 2..=4 {
                let under = at(&three, x, 3);
                assert_eq!(under.glyph, wall, "under the room at {x}: the plain fill");
                assert_eq!(under.above, Some(pale), "under the room at {x}: striped");
            }
            for (x, z) in [(1, 3), (5, 3), (3, 2), (0, 0)] {
                let beside = at(&three, x, z);
                assert_eq!(
                    (beside.glyph, beside.above),
                    (wall, None),
                    "beside the room's column ({x}, {z})"
                );
            }
        }
        assert!(luma(pale) >= luma(ROCK_MASS) + 120 && luma(pale) + 300 < luma(ROCK_LINE));
        assert!(
            buried(&w, true, Pos::new(0, 0, 0)),
            "the world's sides are no opening"
        );
        assert!(!buried(&w, true, Pos::new(3, 5, 3)));
        assert!(buried(&w, false, Pos::new(3, 5, 3)));
    }

    #[test]
    fn a_dwarf_is_smaller_the_lower_he_is_and_never_below_two_levels_size() {
        assert_eq!(
            [0, 1, 2, 3, 30].map(dwarf_size),
            [1.0, 0.8, 0.65, 0.65, 0.65]
        );
        assert_eq!(dwarf_size(-1), 1.0, "above the level counts as on it");
    }

    #[test]
    fn dwarves_trees_and_boulders_cover_the_ground_glyph() {
        let with = |thing, depth| Cell {
            thing: Some(thing),
            ..on(BlockKind::Grass, depth, false)
        };
        let dwarves: Vec<Glyph> = (0..DWARVES.len())
            .map(|i| glyph(with(Thing::Dwarf(i), 1)))
            .collect();
        let fill = GRASS_FLOOR;
        assert!(dwarves.iter().all(|g| g.ch == '☺' && g.bg == fill));
        for (i, a) in dwarves.iter().enumerate() {
            assert!(dwarves[i + 1..].iter().all(|b| b.fg != a.fg), "distinct");
            assert!(*a.fg.iter().max().unwrap() >= 240, "bright");
        }
        // A dwarf one level below the viewed one stands on ground 2 down: dimmer, but findable.
        let lower = |depth| glyph(with(Thing::Dwarf(3), depth)).fg;
        assert!(
            luma(lower(2)) < luma(dwarves[3].fg) * 4 / 5,
            "not on the level"
        );
        assert!(luma(lower(2)) > luma(lower(4)), "darker with depth");
        assert_eq!(lower(30), scale(DWARVES[3], DWARF_MIN));
        assert!(luma(lower(30)) * 2 >= luma(DWARVES[3]), "never below half");
        assert_eq!(lower(1), DWARVES[3], "on the level: full");
        let tree = glyph(with(Thing::Object(ObjectKind::Tree), 1));
        let boulder = glyph(with(Thing::Object(ObjectKind::Boulder), 1));
        let stone = glyph(with(Thing::Item(ItemKind::Stone), 1));
        assert_eq!((tree.ch, tree.fg), ('♣', TREE));
        assert_eq!((boulder.ch, boulder.fg), ('•', BOULDER));
        assert_eq!((stone.ch, stone.fg, stone.bg), ('▪', STONE, fill));
        assert!(luma(STONE) < luma(BOULDER), "quieter than a boulder");
        let (sat_max, sat_min) = (*STONE.iter().max().unwrap(), *STONE.iter().min().unwrap());
        assert!(sat_max - sat_min < 16, "a grey");
        let low_stone = glyph(with(Thing::Item(ItemKind::Stone), 3)).fg;
        assert_eq!(
            low_stone,
            scale(STONE, thing_share(2, THING_FIRST, THING_MIN))
        );
        let low = glyph(with(Thing::Object(ObjectKind::Tree), 3));
        assert!(luma(low.fg) < luma(TREE), "a lower tree is darker");
        let dwarf_low = glyph(with(Thing::Dwarf(3), 3));
        let tree_ratio = luma(low.fg) as f32 / luma(TREE) as f32;
        let dwarf_ratio = luma(dwarf_low.fg) as f32 / luma(DWARVES[3]) as f32;
        assert!(dwarf_ratio > tree_ratio, "dwarves dim less than the rest");
    }

    #[test]
    fn items_show_where_a_thing_standing_there_would() {
        // (1, 1) open down to bedrock; (3, 3) under a roof at y = 4.
        let w = world(&[(3, 4, 3)]);
        let stone = ItemKind::Stone;
        let items = [
            (Pos::new(1, 1, 1), stone, 2),
            (Pos::new(3, 1, 3), stone, 1),
            (Pos::new(3, 5, 3), stone, 3),
        ];
        let at = |level| {
            shown_items(&w, level, items)
                .into_iter()
                .collect::<Vec<_>>()
        };
        assert_eq!(at(1), vec![((1, 1), (stone, 2)), ((3, 3), (stone, 1))]);
        assert_eq!(
            at(6),
            vec![((1, 1), (stone, 2)), ((3, 3), (stone, 3))],
            "the lower stone is under the roof"
        );
        assert_eq!(at(0), vec![], "above the level");
    }

    #[test]
    fn a_shared_cell_shows_every_dwarf_the_digging_one_first() {
        let (a, b, c) = (Pos::new(1, 2, 3), Pos::new(4, 2, 3), Pos::new(7, 2, 7));
        // Dwarf 0 alone; 1 and 2 share a cell, nobody digging: both, by index.
        assert_eq!(
            shown_dwarves([(0, a, false), (1, b, false), (2, b, false)]),
            vec![(a, vec![0]), (b, vec![1, 2])]
        );
        // 2 digs there: first, whatever his index.
        assert_eq!(
            shown_dwarves([(0, b, false), (1, c, false), (2, b, true)]),
            vec![(b, vec![2, 0]), (c, vec![1])]
        );
        let above = Pos::new(4, 3, 3);
        assert_eq!(
            shown_dwarves([(3, above, false), (5, b, true)]),
            vec![(b, vec![5, 3])],
            "the digger's cell"
        );
        assert_eq!(shown_dwarves([]), vec![]);
    }

    /// Dwarves sharing a cell: side by side, or in its quarters, smaller, none overlapping and all
    /// inside the cell.
    #[test]
    fn dwarves_sharing_a_cell_sit_apart() {
        assert_eq!(shared_spots(1), vec![([0.0, 0.0], 1.0)]);
        for n in 2..=6 {
            let spots = shared_spots(n);
            assert_eq!(spots.len(), n.min(4));
            for (i, &([x, z], k)) in spots.iter().enumerate() {
                let r = DISC_SIZE * k / 2.0;
                assert!(
                    x.abs() + r <= 0.5 && z.abs() + r <= 0.5,
                    "{n}: inside the cell"
                );
                for &([x2, z2], _) in &spots[i + 1..] {
                    assert!(
                        ((x - x2).powi(2) + (z - z2).powi(2)).sqrt() >= 2.0 * r - 1e-6,
                        "{n}: apart"
                    );
                }
            }
        }
    }

    /// An ordered cell is the orders' orange with no sign of its block (no wall's fill to read as
    /// a wall), as one on an unknown block is; what stands there keeps its sign on it.
    #[test]
    fn a_queued_order_is_plain_orange_under_what_stands_there() {
        let order = |cell: Cell| {
            glyph(Cell {
                order: true,
                ..cell
            })
        };
        let wall = order(on(BlockKind::Rock, 0, false));
        let floor = order(on(BlockKind::Dirt, 1, false));
        let ramp = order(on(BlockKind::Grass, 0, true));
        let unknown = order(Cell::default());
        for g in [wall, floor, ramp] {
            assert_eq!((g.ch, g.bg), (unknown.ch, unknown.bg), "{g:?}");
        }
        assert_eq!((wall.ch, wall.bg), (' ', ORDER_BG));
        let tree = order(Cell {
            thing: Some(Thing::Object(ObjectKind::Tree)),
            ..on(BlockKind::Grass, 1, false)
        });
        assert_eq!((tree.ch, tree.fg, tree.bg), ('♣', ORDER_FG, ORDER_BG));
        let dwarf = order(Cell {
            thing: Some(Thing::Dwarf(1)),
            ..on(BlockKind::Dirt, 1, false)
        });
        assert_eq!((dwarf.ch, dwarf.fg, dwarf.bg), ('☺', DWARVES[1], ORDER_BG));
    }

    /// A ladder of three blocks, levels 1 to 3, in rock up to 4: `↑` at its foot, `↕` above, `↓`
    /// one level over its top, each on the ladders' grey-blue, never a wall; a dwarf in one of its
    /// blocks is seen on that level. A preview reads the same signs (`ladder_level_sign`).
    #[test]
    fn a_ladder_shows_up_down_and_both_on_a_grey_blue_fill() {
        let mut w = world(&[]);
        for y in 1..=4 {
            for z in 0..8 {
                for x in 0..8 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        w.set(Pos::new(3, 4, 3), BlockKind::Air);
        for y in 1..=3 {
            w.set_ladder(Pos::new(3, y, 3), BlockKind::Rock, terrier_sim::Dir::PlusX);
        }
        let known = Known::at_start(&w, &[]);
        let sign = |level| {
            let g = glyph(Cell {
                ground: ground(&w, &known, level, 3, 3),
                ..Cell::default()
            });
            (g.ch, g.bg)
        };
        assert_eq!(sign(1), ('↑', LADDER_BG));
        assert_eq!(sign(2), ('↕', LADDER_BG));
        assert_eq!(sign(3), ('↕', LADDER_BG));
        assert_eq!(sign(4), ('↓', LADDER_BG));
        let kept = |level| ladder_glyph(ground(&w, &known, level, 3, 3)).map(|g| (g.ch, g.bg));
        assert_eq!(kept(4), Some(('↓', LADDER_BG)), "a dwarf there keeps it");
        assert_eq!(kept(5), None, "two levels over its top");
        assert_eq!(
            ladder_glyph(ground(&w, &known, 3, 4, 3)),
            None,
            "not a ladder"
        );
        assert_eq!(
            [1, 2, 3, 4].map(|y| ladder_level_sign(1, 3, y)),
            ['↑', '↕', '↕', '↓']
        );
        assert_eq!(visible_depth(&w, 2, Pos::new(3, 2, 3)), Some(0));
        assert_eq!(visible_depth(&w, 4, Pos::new(3, 4, 3)), Some(0));
    }

    /// A ladder still to dig shows, on each level it will link, the sign it will have there once
    /// dug, as a queued order; its hover's offset is how far its nearest linked level is. A ramp
    /// order off the level is given from one level over a ramp down's block, from a ramp up's own.
    #[test]
    fn a_queued_ladder_shows_its_signs_to_be_as_an_order() {
        let mut w = world(&[]);
        for y in 1..=5 {
            for z in 0..8 {
                for x in 0..8 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        let mut sim = Sim::with_world(1, w, &[Pos::new(1, 6, 1)]);
        let steps = terrier_sim::ladder_steps(sim.world(), Pos::new(4, 6, 4), 3, false);
        assert!(sim.order_ladder(&steps).iter().all(|(_, r)| r.is_ok()));
        let sign = |level| queued_ladder_sign(&sim, level, 4, 4).map(|g| (g.ch, g.fg, g.bg));
        let order = |ch| Some((ch, ORDER_FG, ORDER_BG));
        assert_eq!(
            [6, 5, 4, 3].map(sign),
            [order('↓'), order('↕'), order('↕'), order('↑')]
        );
        assert_eq!(sign(7), None, "two levels over its top");
        assert_eq!(queued_ladder_sign(&sim, 5, 3, 4), None, "beside it");
        assert_eq!(
            [1, 3, 6, 7, 9].map(|l| ladder_offset_from(3, 5, l)),
            [2, 0, 0, -1, -3]
        );
        let down: Vec<i32> = (0..3)
            .map(|i| stair_offset(true, Pos::new(3 + i, 7 - i, 5), 8))
            .collect();
        assert_eq!(down, [0, -1, -2]);
        assert_eq!(stair_offset(false, Pos::new(3, 8, 5), 8), 0);
        assert_eq!(stair_offset(false, Pos::new(4, 9, 5), 8), 1);
    }

    /// Ramps down queued from level 8 (the first one's block at 7), each a level lower and a
    /// column east, a dig up at 9 and one more in the second ramp's column: seen from level 8,
    /// each column not showing its own order on the level hints at the nearest one (the higher on
    /// a tie), only from the level just above or below (`ORDER_REACH`). The hint is orange stripes
    /// over the cell's own fill (`striped`: their mean), plainly weaker than an order on the level,
    /// and the hover names it.
    #[test]
    fn orders_one_level_off_stripe_their_cell() {
        use terrier_sim::Dir;
        let down = OrderKind::RampDown(Dir::MinusX);
        let mut tasks: Vec<(Pos, OrderKind)> =
            (0..6).map(|i| (Pos::new(3 + i, 7 - i, 5), down)).collect();
        tasks.push((Pos::new(2, 9, 5), OrderKind::Dig));
        tasks.push((Pos::new(4, 9, 5), OrderKind::Dig));
        let off = off_level_orders(8, tasks.clone(), &[(3, 5)]);
        let offsets: Vec<(i32, i32)> = off.iter().map(|(&(x, _), &(k, _))| (x, k)).collect();
        assert_eq!(
            offsets,
            [(2, 1), (4, 1)],
            "nothing from 2 levels off or more"
        );
        let below = off_level_orders(8, tasks[1..3].to_vec(), &[]);
        assert_eq!(below.get(&(4, 5)), Some(&(-1, down)));
        assert_eq!(below.get(&(5, 5)), None, "2 levels below");
        assert_eq!(
            order_offset(OrderKind::RampUp(Dir::PlusX), Pos::new(4, 9, 5), 8),
            1
        );
        assert_eq!(order_offset(OrderKind::DigDown, Pos::new(4, 6, 5), 8), -1);
        // On every background the map draws but the orders' own: each stripe apart from the
        // fill, the cell more orange than the fill (red over blue up) and apart from it, and apart
        // from the plain orange of an order on the level and darker.
        for hidden in [false, true] {
            for row in legend(hidden) {
                let (bg, name) = (row.glyph.bg, row.name);
                if bg == ORDER_BG || name.starts_with("blinking") {
                    continue;
                }
                let t = striped(bg);
                let warm = |c: Rgb| i32::from(c[0]) - i32::from(c[2]);
                assert!(
                    delta_e(OFF_LEVEL_STRIPE, bg) >= 30.0,
                    "{name}: a stripe on {bg:?}"
                );
                assert!(warm(t) >= warm(bg) + 40, "{name}: {t:?} on {bg:?}");
                assert!(delta_e(t, bg) >= 15.0, "{name}: {t:?} on {bg:?}");
                assert!(
                    delta_e(t, ORDER_BG) >= 20.0 && luminance(t) < luminance(ORDER_BG),
                    "{name}: {t:?}"
                );
            }
        }
        assert_eq!(
            off_level_text(-1, OrderKind::Dig),
            "dig ordered 1 level below"
        );
        assert_eq!(
            off_level_text(1, OrderKind::RampUp(Dir::PlusX)),
            "ramp up ordered 1 level above"
        );
        assert_eq!(
            off_level_text(1, OrderKind::Fell),
            "felling ordered 1 level above"
        );
    }

    /// Rock up to level 5, all known. From below, the map marks a wall with dug-out space just
    /// over it: a ramp cut into the ground (a stair's step), a tunnel under the rock; not the
    /// open air over the ground, nor a ramp of a hillside (its sides not full).
    #[test]
    fn dug_out_space_one_level_up_shows_through_from_below() {
        use terrier_sim::Dir;
        let mut w = World::new(Pos::new(8, 8, 8));
        for (x, y, z) in
            (0..8).flat_map(|x| (0..6).flat_map(move |y| (0..8).map(move |z| (x, y, z))))
        {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        // A stair's step: the next one's headroom on its low side, full blocks on z's sides.
        for p in [Pos::new(3, 5, 3), Pos::new(2, 5, 3), Pos::new(2, 4, 3)] {
            w.set(p, BlockKind::Air);
        }
        w.set_ramp(Pos::new(3, 4, 3), BlockKind::Rock, Dir::PlusX);
        w.set(Pos::new(5, 3, 5), BlockKind::Air); // a tunnel, rock over it
        // A hillside: two ramps side by side up from open ground at level 4.
        for z in 6..8 {
            for p in [Pos::new(0, 5, z), Pos::new(0, 4, z), Pos::new(1, 5, z)] {
                w.set(p, BlockKind::Air);
            }
            w.set_ramp(Pos::new(1, 4, z), BlockKind::Rock, Dir::PlusX);
        }
        let mut known = Known::new(w.size());
        for i in 0..8 * 8 * 8 {
            known.insert(Pos::new(i % 8, i / 64, i / 8 % 8));
        }
        let open = |level, x, z| open_above(&w, &known, level, x, z);
        assert!(open(3, 3, 3) && open(2, 5, 5));
        assert!(!open(5, 0, 0) && !open(3, 1, 6) && !open(3, 0, 0));
        assert!(!open_above(&w, &Known::new(w.size()), 3, 3, 3), "unknown");
        let pale = above_stripe(BlockKind::Rock);
        let marked = |level| -> Vec<(usize, Rgb, Rgb)> {
            let cells = paint(&w, &known, true, level, [], Area::whole(w.size()));
            (cells.iter().enumerate())
                .filter_map(|(i, p)| Some((i, p.above?, p.glyph.bg)))
                .collect()
        };
        assert_eq!(marked(3), [(3 * 8 + 3, pale, ROCK_MASS)]);
        assert_eq!(marked(2), [(5 * 8 + 5, pale, ROCK_MASS)]);
    }

    /// Nothing dug yet: on the seed-42 world, of the walls of every level only the 5 under a
    /// natural ramp in a one-block notch (which reads as a stair's step) show dug-out space over
    /// them; the open air over the ground and the hillsides' ramps none.
    #[test]
    fn a_new_world_has_almost_nothing_dug_out_to_show_from_below() {
        let sim = Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let size = sim.world().size();
        let marked: Vec<Pos> = (0..size.y)
            .flat_map(|y| {
                (0..size.z).flat_map(move |z| (0..size.x).map(move |x| Pos::new(x, y, z)))
            })
            .filter(|p| open_above(sim.world(), sim.known(), p.y, p.x, p.z))
            .collect();
        assert_eq!(marked.len(), 5, "{marked:?}");
        assert!(marked.iter().all(|p| sim.world().ramp(p.up()).is_some()));
    }

    #[test]
    fn a_ramp_preview_shows_the_ramp_to_be_in_the_hover_colour() {
        let yellow = [255, 219, 77];
        let preview = |cell: Cell| {
            glyph(Cell {
                preview: Some(yellow),
                ..cell
            })
        };
        let up = preview(on(BlockKind::Rock, 0, false));
        let down = preview(on(BlockKind::Dirt, 1, false));
        assert_eq!(
            (up.ch, up.fg, up.bg),
            ('▲', yellow, ROCK_FLOOR),
            "walked on: lit"
        );
        assert_eq!((down.ch, down.fg, down.bg), ('▼', yellow, DIRT_FLOOR));
        let ordered = preview(Cell {
            order: true,
            ..on(BlockKind::Rock, 0, false)
        });
        assert_eq!((ordered.ch, ordered.fg), ('▲', yellow));
    }

    /// A stockpile cell: its floor's sign (none) on a purple of its own, apart from every floor
    /// and from the ladder's blue, darker than an order's orange; a stack on it reads stronger than
    /// a loose item (`stack_color`), its count light on a near-black plate.
    #[test]
    fn a_stockpile_cell_keeps_its_floor_sign_on_a_fill_of_its_own() {
        let floor = on(BlockKind::Grass, 1, false);
        let zoned = Cell {
            stockpile: true,
            ..floor
        };
        assert_eq!(glyph(zoned).ch, glyph(floor).ch);
        assert_eq!(glyph(zoned).bg, STOCKPILE_BG);
        let fills =
            [BlockKind::Rock, BlockKind::Dirt, BlockKind::Grass].map(|k| glyph(on(k, 1, false)).bg);
        assert!(!fills.contains(&STOCKPILE_BG) && STOCKPILE_BG != ORDER_BG);
        assert!(
            delta_e(STOCKPILE_BG, LADDER_BG) >= 30.0,
            "not the ladder's blue"
        );
        for fill in fills {
            assert!(
                delta_e(STOCKPILE_BG, fill) >= 40.0,
                "zone shows on {fill:?}"
            );
        }
        assert!(
            luminance(STOCKPILE_BG) < luminance(ORDER_BG),
            "quieter than an order"
        );
        let stacked = Cell {
            thing: Some(Thing::Item(ItemKind::Stone)),
            ..zoned
        };
        assert_eq!((glyph(stacked).ch, glyph(stacked).bg), ('▪', STOCKPILE_BG));
        let sign = glyph(stacked).fg;
        let stack = stack_color(sign);
        assert!(
            luma(stack) > luma(sign) + 60,
            "a stack lighter than a loose item"
        );
        assert!(contrast(stack, STOCKPILE_BG) > contrast(sign, STOCKPILE_BG));
        let (digit, plate) = count_colors(sign);
        assert!(luma(digit) > luma(sign), "over its sign");
        assert!(contrast(digit, plate) >= 7.0 && luma(plate) < luma(digit) / 10);
        let ordered = Cell {
            order: true,
            ..zoned
        };
        assert_eq!(glyph(ordered).bg, ORDER_BG, "an order on its floor shows");
        let cells = [Pos::new(1, 3, 2), Pos::new(4, 2, 5)];
        assert_eq!(on_level(3, cells), BTreeSet::from([(1, 2)]));
    }

    /// The legend: each sign once, as `paint` and `view2d` draw it: the walls by their edge line,
    /// the dwarf a disc, the unknown its hatch, the two hints one striped row, loose items small
    /// and a stack larger; one height with caverns or without.
    #[test]
    fn the_legend_lists_each_sign_once() {
        let legend = legend(true);
        let chars: String = legend.iter().map(|r| r.glyph.ch).collect();
        assert_eq!(chars, "     ▲▼.↕☺♣○♧•▪=%▪   ♣ ↕");
        let names = |hidden| {
            super::legend(hidden)
                .into_iter()
                .map(|r| r.name)
                .collect::<Vec<_>>()
        };
        let buried = "solid rock, no open cell beside it (dirt: brown)";
        let swapped: Vec<_> = names(true)
            .into_iter()
            .filter(|&n| n != "unknown")
            .collect();
        let mut plain = names(false);
        assert_eq!(plain.iter().position(|&n| n == buried), Some(2));
        plain.retain(|&n| n != buried);
        assert_eq!(
            (plain, names(true).len()),
            (swapped, names(false).len()),
            "the unknown in place of the buried wall, one height either way"
        );
        let row = |start: &str| legend.iter().find(|r| r.name.starts_with(start)).unwrap();
        let edges: Vec<_> = legend.iter().filter_map(|r| r.edge).collect();
        assert_eq!(
            edges,
            [ROCK_LINE, DIRT_LINE],
            "the walls alone, by their line"
        );
        assert_eq!(row("rock wall").glyph.bg, ROCK_MASS);
        assert_eq!(row("dirt wall").glyph.bg, DIRT_MASS);
        let discs: Vec<_> = legend.iter().filter(|r| r.disc).map(|r| r.name).collect();
        assert_eq!(discs, ["dwarf (a colour each)"]);
        assert_eq!(row("dwarf").glyph.fg, DWARVES[0]);
        let hatched: Vec<_> = legend.iter().filter(|r| r.hatch).map(|r| r.name).collect();
        assert_eq!(hatched, ["unknown"]);
        let striped: Vec<_> = legend
            .iter()
            .filter(|r| r.hints)
            .map(|r| r.glyph.bg)
            .collect();
        assert_eq!(striped, [ROCK_MASS], "both hints in one row, over the mass");
        for name in ["stone", "log", "ration"] {
            assert_eq!(row(name).size, LOOSE_SIZE, "{name}");
        }
        let stack = row("stockpile");
        assert_eq!((stack.size, stack.glyph.bg), (STACK_SIZE, STOCKPILE_BG));
        assert_eq!(stack.glyph.fg, stack_color(row("stone").glyph.fg));
        let to_dig = legend.last().unwrap().glyph;
        assert_eq!(
            (to_dig.fg, to_dig.bg),
            (ORDER_FG, ORDER_BG),
            "a ladder to dig: an order"
        );
        let floor = row("dirt floor").glyph.bg;
        let lower = row("lower").glyph;
        assert_eq!(lower.bg, scale(DIRT_FLOOR, lower_share(3)), "a darker fill");
        assert!(
            luma(lower.bg) < luma(floor) && luma(lower.fg) > luma(lower.bg),
            "dotted"
        );
        let [.., queued, _, tree, taken, _] = legend.as_slice() else {
            unreachable!("more than three signs")
        };
        assert_eq!(queued.glyph.bg, ORDER_BG);
        assert_eq!(
            (tree.glyph.ch, tree.glyph.fg, tree.glyph.bg),
            ('♣', ORDER_FG, ORDER_BG)
        );
        assert_eq!(
            taken.glyph.bg,
            scale(ORDER_BG, TAKEN_DIM),
            "the blink at its dimmest"
        );
    }

    #[test]
    fn a_taken_cell_blinks_what_marks_it_and_keeps_the_rest() {
        let k0 = |c: Cell| blink(c, 0.0);
        let ordered = |c: Cell| Cell { order: true, ..c };
        let wall = ordered(on(BlockKind::Rock, 0, false));
        let unknown = ordered(Cell::default());
        let low_floor = ordered(on(BlockKind::Dirt, 3, false));
        let stone = |depth| Cell {
            thing: Some(Thing::Item(ItemKind::Stone)),
            ..on(BlockKind::Rock, depth, false)
        };
        for c in [wall, unknown, low_floor, stone(1), stone(4)] {
            assert_eq!(k0(c), glyph(c), "as drawn at the start of its blink");
            assert_eq!(blink(c, 2.0), blink(c, 1.0), "never dimmer than TAKEN_DIM");
        }
        for c in [wall, unknown, low_floor] {
            let (lit, dim) = (glyph(c), blink(c, 1.0));
            assert_eq!(dim.bg, scale(ORDER_BG, TAKEN_DIM), "the orange fill dims");
            assert_eq!(dim.ch, lit.ch);
            assert!(
                luma(dim.bg) > luma(UNKNOWN_BG) + 60,
                "still an order, over black"
            );
            assert!(
                luma(blink(c, 0.5).bg) < luma(lit.bg),
                "a pulse goes through between"
            );
        }
        for depth in [1, 4] {
            let (lit, dim) = (glyph(stone(depth)), blink(stone(depth), 1.0));
            assert_eq!(dim.bg, lit.bg, "a stone's floor stays");
            assert_eq!(dim.fg, scale(lit.fg, TAKEN_DIM), "its sign dims");
        }
    }

    /// A log is its own sign, `=`, in a warm wood brown: apart at a glance from the stone's grey
    /// `▪`, the dirt's greyer brown and the orders' orange; dimmed below the level as a stone is;
    /// its count and its carried sign come from the same colour (`item_sign`).
    #[test]
    fn a_log_is_a_brown_bar_apart_from_the_stone() {
        let fill = GRASS_FLOOR;
        let with = |kind, depth| {
            glyph(Cell {
                thing: Some(Thing::Item(kind)),
                ..on(BlockKind::Grass, depth, false)
            })
        };
        let (log, stone) = (with(ItemKind::Log, 1), with(ItemKind::Stone, 1));
        assert_eq!((log.ch, log.fg, log.bg), ('=', LOG, fill));
        assert_ne!(log.ch, stone.ch);
        assert_eq!(item_sign(ItemKind::Log, 0), ('=', LOG));
        assert!(LOG[0] > LOG[1] && LOG[1] > LOG[2], "a warm brown");
        let apart = |a: Rgb, b: Rgb| {
            a.iter()
                .zip(b)
                .map(|(&x, y)| x.abs_diff(y) as u32)
                .sum::<u32>()
        };
        for other in [STONE, DIRT_FLOOR, ORDER_BG, TREE, TRUNK] {
            assert!(apart(LOG, other) >= 60, "{LOG:?} too near {other:?}");
        }
        for bg in [fill, STOCKPILE_BG, DIRT_FLOOR, ROCK_FLOOR] {
            assert!(luma(LOG) >= luma(bg) + 150, "reads over {bg:?}");
        }
        assert_eq!(
            with(ItemKind::Log, 3).fg,
            scale(LOG, thing_share(2, THING_FIRST, THING_MIN)),
            "dimmed below the level as a stone is"
        );
        assert_eq!(count_colors(LOG).0, scale(LOG, COUNT_LIFT));
    }

    #[test]
    fn a_ration_is_a_pale_percent_apart_from_the_other_signs() {
        let fill = GRASS_FLOOR;
        let ration = glyph(Cell {
            thing: Some(Thing::Item(ItemKind::Ration)),
            ..on(BlockKind::Grass, 1, false)
        });
        assert_eq!((ration.ch, ration.fg, ration.bg), ('%', RATION, fill));
        let apart = |a: Rgb, b: Rgb| {
            a.iter()
                .zip(b)
                .map(|(&x, y)| x.abs_diff(y) as u32)
                .sum::<u32>()
        };
        for other in [STONE, LOG, ORDER_BG, TREE, DIRT_FLOOR] {
            assert!(apart(RATION, other) >= 60, "{RATION:?} too near {other:?}");
        }
        assert!(luma(RATION) >= luma(fill) + 150, "reads over the grass");
    }

    /// A tree to fell keeps its `♣` on the orders' orange, dark like any order's sign, and its
    /// order shows where the map shows the tree: on the level, or seen through open cells below
    /// it, never under a roof.
    #[test]
    fn a_tree_to_fell_is_its_sign_on_the_orders_orange() {
        let tree = Cell {
            thing: Some(Thing::Object(ObjectKind::Tree)),
            order: true,
            ..on(BlockKind::Grass, 1, false)
        };
        let g = glyph(tree);
        assert_eq!((g.ch, g.fg, g.bg), ('♣', ORDER_FG, ORDER_BG));
        let dim = blink(tree, 1.0);
        assert_eq!((dim.ch, dim.bg), ('♣', scale(ORDER_BG, TAKEN_DIM)));
        // A tree on the bedrock at (1, 1, 1), one under a roof at (3, 1, 3) (rock at y = 3).
        let mut w = world(&[(3, 3, 3)]);
        w.add_object(ObjectKind::Tree, Pos::new(1, 1, 1));
        w.add_object(ObjectKind::Tree, Pos::new(3, 1, 3));
        assert!(shown_order(&w, 1, Pos::new(1, 1, 1)), "on the level");
        assert!(shown_order(&w, 4, Pos::new(1, 1, 1)), "seen from above");
        assert!(!shown_order(&w, 0, Pos::new(1, 1, 1)), "above the level");
        assert!(
            shown_order(&w, 2, Pos::new(3, 1, 3)),
            "under the roof's level"
        );
        assert!(!shown_order(&w, 4, Pos::new(3, 1, 3)), "the roof hides it");
        assert!(
            !shown_order(&w, 1, Pos::new(2, 1, 2)),
            "no tree: an open cell"
        );
    }

    #[test]
    fn a_tree_to_fell_blinks_until_its_dwarf_chops_it() {
        let mut w = world(&[]);
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 1, z), BlockKind::Dirt);
            }
        }
        let tree = Pos::new(5, 2, 3);
        w.add_object(ObjectKind::Tree, tree);
        let mut sim = Sim::with_world(1, w, &[Pos::new(1, 2, 3)]);
        sim.set_free_time(false);
        sim.order(tree, terrier_sim::OrderKind::Fell).unwrap();
        assert_eq!(taken(&sim, 2), BTreeSet::new(), "queued, nobody on his way");
        sim.tick();
        assert_eq!(taken(&sim, 2), BTreeSet::from([(5, 3)]));
        assert_eq!(taken(&sim, 5), taken(&sim, 2), "seen from above");
        tick_until(&mut sim, 200, |s| {
            s.dwarves()[0].activity() == Activity::Digging
        });
        assert_eq!(
            taken(&sim, 2),
            BTreeSet::new(),
            "chopping: the hit flash takes over"
        );
        tick_until(&mut sim, 200, |s| s.tasks().is_empty());
        assert!(sim.world().object_at(tree).is_none());
        let items = shown_items(sim.world(), 2, sim.items_on_ground());
        assert_eq!(
            items.get(&(5, 3)),
            Some(&(ItemKind::Log, terrier_sim::LOGS_PER_TREE)),
            "its logs, counted"
        );
    }

    /// Flat dirt ground at y = 1 (dwarves stand at y = 2), with rock walls at `walls` on level 2.
    fn dug_sim(walls: &[(i32, i32)], dwarf: Pos) -> Sim {
        let mut w = world(&[]);
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 1, z), BlockKind::Dirt);
            }
        }
        for &(x, z) in walls {
            w.set(Pos::new(x, 2, z), BlockKind::Rock);
        }
        let mut sim = Sim::with_world(1, w, &[dwarf]);
        sim.set_free_time(false);
        sim
    }

    /// Ticks until `done`, at most `max` ticks.
    fn tick_until(sim: &mut Sim, max: u32, done: impl Fn(&Sim) -> bool) {
        for _ in 0..max {
            if done(sim) {
                return;
            }
            sim.tick();
        }
        panic!("not reached in {max} ticks");
    }

    #[test]
    fn a_taken_dig_target_blinks_until_its_dwarf_digs_it_and_a_waiting_one_does_not() {
        let mut sim = dug_sim(&[(5, 3), (6, 6)], Pos::new(1, 2, 3));
        let (near, far) = (Pos::new(5, 2, 3), Pos::new(6, 2, 6));
        sim.order_dig(near).unwrap();
        sim.order_dig(far).unwrap();
        assert_eq!(taken(&sim, 2), BTreeSet::new(), "queued, nobody on his way");
        sim.tick();
        assert_eq!(
            taken(&sim, 2),
            BTreeSet::from([(5, 3)]),
            "the far one waits"
        );
        assert_eq!(
            taken(&sim, 3),
            taken(&sim, 2),
            "where its orange shows: its top, a level up"
        );
        assert_eq!(
            taken(&sim, 1),
            BTreeSet::new(),
            "level 1 shows the ground under it"
        );
        tick_until(&mut sim, 200, |s| {
            s.dwarves()[0].activity() == Activity::Digging
        });
        assert_eq!(
            taken(&sim, 2),
            BTreeSet::new(),
            "digging: the hit flash takes over"
        );
        tick_until(&mut sim, 500, |s| s.world().is_air(near));
        tick_until(&mut sim, 5, |s| s.dwarves()[0].job_target() == Some(far));
        assert_eq!(
            taken(&sim, 2),
            BTreeSet::from([(6, 6)]),
            "dug: on to the next"
        );
        tick_until(&mut sim, 900, |s| s.tasks().is_empty());
        assert_eq!(taken(&sim, 2), BTreeSet::new());
    }

    #[test]
    fn a_stone_a_hauler_walks_to_blinks_until_he_picks_it_up_or_lets_it_be() {
        // Two rock walls dug: a stone at each digger's spot, then a stockpile in the corner.
        let mut sim = dug_sim(&[(5, 1), (5, 6)], Pos::new(3, 2, 3));
        sim.order_dig(Pos::new(5, 2, 1)).unwrap();
        sim.order_dig(Pos::new(5, 2, 6)).unwrap();
        tick_until(&mut sim, 1500, |s| s.tasks().is_empty());
        let stones: Vec<Pos> = sim.loose_items().map(|(p, _, _)| p).collect();
        assert_eq!(stones.len(), 2, "{stones:?}");
        let pile = (Pos::new(0, 2, 0), Pos::new(1, 2, 7));
        let for_haul = |sim: &mut Sim| {
            sim.designate_stockpile(pile.0, pile.1).unwrap();
            // He hauls the stone under his feet first (picked up at once: it never blinks), then
            // walks back for the other.
            tick_until(sim, 400, |s| !taken(s, 2).is_empty());
            let d = &sim.dwarves()[0];
            let fetched = d.haul_job().expect("a haul").from;
            assert_ne!(d.pos, fetched, "on his way to it");
            assert_eq!(taken(sim, 2), BTreeSet::from([(fetched.x, fetched.z)]));
            fetched
        };
        let mut lets_be = sim.clone();
        for_haul(&mut sim);
        tick_until(&mut sim, 400, |s| s.dwarves()[0].carrying().is_some());
        assert_eq!(
            taken(&sim, 2),
            BTreeSet::new(),
            "picked up: it goes with him"
        );
        // The stockpile taken out while he walks to the stone: he lets it be.
        let fetched = for_haul(&mut lets_be);
        lets_be.remove_stockpile(pile.0, pile.1);
        lets_be.tick();
        assert!(lets_be.dwarves()[0].haul_job().is_none());
        assert_eq!(
            taken(&lets_be, 2),
            BTreeSet::new(),
            "let be, at {fetched:?}"
        );
    }

    #[test]
    fn a_cell_shows_the_wall_at_its_level_else_the_first_block_below() {
        // Column (1, 1): solid up to y = 3. Column (2, 2): an overhang at y = 5 over bedrock.
        let w = world(&[(1, 1, 1), (1, 2, 1), (1, 3, 1), (2, 5, 2)]);
        assert_eq!(
            seen_block(&w, 3, 1, 1),
            Some(Pos::new(1, 3, 1)),
            "wall cut by the level"
        );
        assert_eq!(
            seen_block(&w, 4, 1, 1),
            Some(Pos::new(1, 3, 1)),
            "floor one level down"
        );
        assert_eq!(
            seen_block(&w, 7, 1, 1),
            Some(Pos::new(1, 3, 1)),
            "drop, several levels down"
        );
        assert_eq!(
            seen_block(&w, 4, 2, 2),
            Some(Pos::new(2, 0, 2)),
            "what lies above the level is ignored"
        );
        assert_eq!(seen_block(&w, 6, 2, 2), Some(Pos::new(2, 5, 2)));
        assert_eq!(
            seen_block(&w, 50, 1, 1),
            seen_block(&w, 7, 1, 1),
            "above the world top"
        );
        assert_eq!(seen_block(&w, -1, 1, 1), None);
        assert_eq!(seen_block(&w, 3, 8, 1), None, "outside the map");
    }

    #[test]
    fn the_ground_a_cell_shows_is_unknown_until_the_colony_knows_its_block() {
        let mut w = world(&[(1, 1, 1), (1, 2, 1)]);
        w.set_ramp(Pos::new(3, 1, 3), BlockKind::Dirt, terrier_sim::Dir::PlusX);
        let mut known = Known::new(w.size());
        assert_eq!(ground(&w, &known, 2, 1, 1), None);
        known.insert(Pos::new(1, 2, 1));
        known.insert(Pos::new(3, 1, 3));
        let at = |kind, depth, ramp| {
            Some(Ground {
                kind,
                depth,
                ramp,
                ladder: None,
            })
        };
        assert_eq!(ground(&w, &known, 2, 1, 1), at(BlockKind::Rock, 0, false));
        assert_eq!(ground(&w, &known, 4, 1, 1), at(BlockKind::Rock, 2, false));
        assert_eq!(ground(&w, &known, 1, 3, 3), at(BlockKind::Dirt, 0, true));
        assert_eq!(ground(&w, &known, 2, 3, 3), at(BlockKind::Dirt, 1, true));
        // On the map: the unknown black under its hatch, no line; the known wall beside it lined
        // on no side, the unknown not being open space.
        let painted = paint(&w, &known, false, 2, [], Area::whole(w.size()));
        let unknown = painted[0];
        assert_eq!(
            (unknown.glyph.bg, unknown.hatch, unknown.edges),
            (UNKNOWN_BG, true, 0)
        );
        let wall = painted[8 + 1];
        assert_eq!(
            (wall.glyph.bg, wall.hatch, wall.edges),
            (ROCK_MASS, false, 0)
        );
    }

    #[test]
    fn digging_the_wall_a_cell_shows_turns_it_into_walkable_floor() {
        // Ground at y = 1 everywhere, one wall block on level 2, the dwarf two cells away.
        let mut w = world(&[]);
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 1, z), BlockKind::Dirt);
            }
        }
        w.set(Pos::new(4, 2, 3), BlockKind::Rock);
        let mut sim = Sim::with_world(1, w, &[Pos::new(2, 2, 3)]);
        let target = seen_block(sim.world(), 2, 4, 3).expect("the wall");
        assert_eq!(target, Pos::new(4, 2, 3));
        assert_eq!(
            paint(
                sim.world(),
                sim.known(),
                true,
                2,
                [],
                Area::whole(sim.world().size())
            )[3 * 8 + 4],
            Painted {
                glyph: glyph(on(BlockKind::Rock, 0, false)),
                edges: 0xff,
                line: ROCK_LINE,
                hatch: false,
                above: None
            },
            "a wall, open space all round it"
        );
        sim.order_dig(target)
            .expect("a wall next to the dwarf can be dug");
        for _ in 0..500 {
            sim.tick();
        }
        let now = seen_block(sim.world(), 2, 4, 3).expect("the ground");
        assert_eq!(2 - now.y, 1, "the cell now shows floor");
        assert!(sim.world().is_standable(now.up()));
        assert_eq!(
            paint(
                sim.world(),
                sim.known(),
                true,
                2,
                [],
                Area::whole(sim.world().size())
            )[3 * 8 + 4],
            Painted {
                glyph: glyph(on(BlockKind::Dirt, 1, false)),
                edges: 0,
                line: [0; 3],
                hatch: false,
                above: None
            },
            "a lit floor"
        );
    }

    #[test]
    fn things_show_on_their_level_and_through_open_cells_only() {
        // (1, 1) is open down to bedrock; (3, 3) has a roof at y = 4.
        let w = world(&[(3, 4, 3)]);
        assert_eq!(
            visible_depth(&w, 1, Pos::new(1, 1, 1)),
            Some(0),
            "on the level"
        );
        assert_eq!(
            visible_depth(&w, 5, Pos::new(1, 1, 1)),
            Some(4),
            "seen from above"
        );
        assert_eq!(
            visible_depth(&w, 0, Pos::new(1, 1, 1)),
            None,
            "above the level"
        );
        assert_eq!(
            visible_depth(&w, 6, Pos::new(3, 1, 3)),
            None,
            "under a roof"
        );
        assert_eq!(visible_depth(&w, 3, Pos::new(3, 1, 3)), Some(2));
        // Standing on a ramp, in the ramp's own cell.
        let mut w = world(&[(5, 1, 5)]);
        w.set_ramp(Pos::new(5, 2, 5), BlockKind::Rock, terrier_sim::Dir::PlusX);
        assert_eq!(visible_depth(&w, 2, Pos::new(5, 2, 5)), Some(0));
        assert_eq!(visible_depth(&w, 4, Pos::new(5, 2, 5)), Some(2));
    }

    /// Dirt ground at y = 1 on the 8 by 8 bedrock world, 10 levels high, so trees stand at y = 2
    /// and their tops (y = 4 or 5) are well under the sky.
    fn meadow(blocks: &[(i32, i32, i32)]) -> World {
        let mut w = World::new(Pos::new(8, 10, 8));
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
                w.set(Pos::new(x, 1, z), BlockKind::Dirt);
            }
        }
        for &(x, y, z) in blocks {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        w
    }

    /// A cell for a tree in the middle of `meadow` whose height is `h`.
    fn tree_of_height(h: i32) -> Pos {
        (2..6)
            .flat_map(|z| (2..6).map(move |x| Pos::new(x, 2, z)))
            .find(|&p| tree_height(p) == h)
            .expect("both heights among 16 cells")
    }

    /// A tree, level by level: its `♣` on its own level (as before), its trunk `○` on each level
    /// above up to its top, in full; its leaves `♧` around the trunk on its top two levels, in
    /// full on their own level; from above, trunk and leaves dimmed like anything lower, one step
    /// per level. Terrain in a crown cell wins (a wall there, its floor above); felled, the tree
    /// is gone from every level.
    #[test]
    fn a_tree_shows_its_trunk_and_crown_on_the_levels_they_fill() {
        for h in terrier_sim::TREE_HEIGHTS {
            let base = tree_of_height(h);
            let top = base.y + h - 1;
            let side = Pos::new(base.x + 1, top, base.z); // a crown cell on the top level
            let mut w = meadow(&[(side.x, side.y, side.z)]);
            w.add_object(ObjectKind::Tree, base);
            let known = Known::at_start(&w, &[]);
            let at = |w: &World, level, x: i32, z: i32| {
                paint(w, &known, true, level, [], Area::whole(w.size()))[(z * 8 + x) as usize].glyph
            };
            let lower = |level: i32| glyph(on(BlockKind::Dirt, level - 1, false));
            let base_glyph = at(&w, 2, base.x, base.z);
            assert_eq!(
                (base_glyph.ch, base_glyph.fg),
                ('♣', TREE),
                "its own level: as before"
            );
            let west = (base.x - 1, base.z);
            assert_eq!(at(&w, 2, west.0, west.1), lower(2), "around it, the floor");
            for level in 3..=top {
                let g = at(&w, level, base.x, base.z);
                assert_eq!(
                    (g.ch, g.fg, g.bg),
                    ('○', TRUNK, lower(level).bg),
                    "h {h}, level {level}"
                );
                let leaf = at(&w, level, west.0, west.1);
                if level > top - CROWN_LEVELS {
                    assert_eq!(
                        (leaf.ch, leaf.fg, leaf.bg),
                        ('♧', LEAVES, lower(level).bg),
                        "h {h}, {level}"
                    );
                } else {
                    assert_eq!(
                        leaf.ch, '.',
                        "h {h}, level {level}: under the crown, lower ground"
                    );
                }
            }
            for up in 1..4 {
                let dim = scale(TRUNK, thing_share(up, THING_FIRST, THING_MIN));
                assert_eq!(
                    at(&w, top + up, base.x, base.z).fg,
                    dim,
                    "its top, seen from above"
                );
                let leaf = at(&w, top + up, west.0, west.1);
                let dim = scale(LEAVES, thing_share(up, THING_FIRST, THING_MIN));
                assert_eq!(
                    (leaf.ch, leaf.fg),
                    ('♧', dim),
                    "h {h}: the crown from above"
                );
            }
            assert_eq!(
                at(&w, top, side.x, side.z),
                glyph(on(BlockKind::Rock, 0, false)),
                "a block in the crown wins"
            );
            assert_eq!(
                at(&w, top + 1, side.x, side.z),
                glyph(on(BlockKind::Rock, 1, false))
            );
            assert_eq!(
                at(&w, top - 1, side.x, side.z).ch,
                '♧',
                "under the block, the crown's other level shows"
            );
            assert!(luma(LEAVES) > luma(scale(TREE, THING_FIRST)) && LEAVES != TREE);
            w.remove_object(base);
            for level in 2..10 {
                for (x, z) in [(base.x, base.z), west] {
                    let g = at(&w, level, x, z);
                    assert_eq!(g, lower(level), "felled: gone on level {level} at {x} {z}");
                }
            }
        }
    }

    /// Only a crown's edge shows its leaves: a lone tree's crown is all edge; between two trees
    /// side by side, the crown cell with foliage or a trunk all around it on its level shows the
    /// ground under it, the cells on the grove's rim `♧`.
    #[test]
    fn leaves_show_only_on_a_crowns_edge() {
        let level = 4; // in the crown of a tree of either height standing on level 2
        let at = |x: i32, z: i32| (z * 8 + x) as usize;
        let mut w = meadow(&[]);
        w.add_object(ObjectKind::Tree, Pos::new(2, 2, 3));
        let lone = paint(
            &w,
            &Known::at_start(&w, &[]),
            true,
            level,
            [],
            Area::whole(w.size()),
        );
        for (dx, dz) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            assert_eq!(
                lone[at(2 + dx, 3 + dz)].glyph.ch,
                '♧',
                "lone tree, {dx} {dz}"
            );
        }
        w.add_object(ObjectKind::Tree, Pos::new(4, 2, 3));
        let grove = paint(
            &w,
            &Known::at_start(&w, &[]),
            true,
            level,
            [],
            Area::whole(w.size()),
        );
        assert_eq!(
            grove[at(3, 3)].glyph,
            glyph(on(BlockKind::Dirt, 3, false)),
            "inside the grove: the ground under it"
        );
        for (x, z) in [(1, 3), (3, 2), (3, 4), (5, 3), (1, 2), (5, 4)] {
            assert_eq!(grove[at(x, z)].glyph.ch, '♧', "the grove's rim, {x} {z}");
        }
    }

    /// Leaves recede: on the level itself (the brightest they get) they are dimmer than a tree, a
    /// trunk, an item or a dwarf (the level's own ground has no sign but a ramp's dark ink), and
    /// brighter than the lower ground's dots they cover.
    #[test]
    fn leaves_are_dimmer_than_the_levels_own_signs() {
        let leaves = glyph(Cell {
            thing: Some(Thing::Leaves(0)),
            ..on(BlockKind::Grass, 2, false)
        });
        assert_eq!(leaves.ch, '♧');
        let kinds = [BlockKind::Rock, BlockKind::Dirt, BlockKind::Grass];
        let own = [
            Thing::Object(ObjectKind::Tree),
            Thing::Trunk(0),
            Thing::Item(ItemKind::Stone),
            Thing::Item(ItemKind::Log),
        ]
        .into_iter()
        .chain((0..DWARVES.len()).map(Thing::Dwarf))
        .map(|t| Cell {
            thing: Some(t),
            ..on(BlockKind::Grass, 1, false)
        });
        for cell in own {
            let g = glyph(cell);
            assert!(luma(leaves.fg) < luma(g.fg), "{g:?}");
        }
        for k in kinds {
            assert!(luma(leaves.fg) > luma(glyph(on(k, 2, false)).fg), "{k:?}");
        }
    }

    /// A trunk and its leaves are drawn only where open air goes down to them: never on a wall,
    /// the level's ramps, its own floor or a stockpile cell (on seed 42, every level); a trunk sign only
    /// over a tree's column. A dwarf or an item under leaves is drawn over them each frame from
    /// its own `Cell` (a crown hides nobody from `visible_depth`), and a tree to fell shows its
    /// sign on the orders' orange on every level from its base up.
    #[test]
    fn trunks_and_leaves_never_take_a_cell_the_level_shows_as_its_own() {
        let sim = Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let (w, known) = (sim.world(), sim.known());
        let trees: Vec<Pos> = (w.objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .map(|o| o.pos)
            .collect();
        let (mut leaves, mut trunks) = (0, 0);
        for level in 0..w.size().y {
            for (i, g) in paint(w, known, true, level, [], Area::whole(w.size()))
                .into_iter()
                .map(|p| p.glyph)
                .enumerate()
            {
                let (x, z) = (i as i32 % w.size().x, i as i32 / w.size().x);
                if g.ch == '♧' || g.ch == '○' {
                    let below = ground(w, known, level, x, z).expect("known ground");
                    assert!(below.depth >= 2, "{level} {x} {z}: {below:?}");
                }
                if g.ch == '○' {
                    assert!(trees.iter().any(|t| (t.x, t.z) == (x, z) && t.y < level));
                    trunks += 1;
                }
                leaves += usize::from(g.ch == '♧');
            }
        }
        assert!(
            trunks > 0 && leaves > trunks,
            "{trunks} trunk signs, {leaves} leaves"
        );
        for thing in [Thing::Dwarf(0), Thing::Item(ItemKind::Stone)] {
            let c = Cell {
                thing: Some(thing),
                ..on(BlockKind::Grass, 2, false)
            };
            assert_ne!(glyph(c).ch, '♧');
        }
        let base = tree_of_height(4);
        let mut w = meadow(&[]);
        w.add_object(ObjectKind::Tree, base);
        let under = Pos::new(base.x + 1, 2, base.z);
        assert_eq!(
            visible_depth(&w, 5, under),
            Some(3),
            "a dwarf under the leaves is seen"
        );
        for level in 2..10 {
            assert!(shown_order(&w, level, base), "level {level}");
            let g = glyph(Cell {
                thing: Some(tree_sign(base, level)),
                order: true,
                ..on(BlockKind::Dirt, level - 1, false)
            });
            let sign = if level == 2 { '♣' } else { '○' };
            assert_eq!(
                (g.ch, g.fg, g.bg),
                (sign, ORDER_FG, ORDER_BG),
                "level {level}"
            );
        }
    }

    /// Cost of a full map repaint's glyph table pass (on a level change or a dug block), in the
    /// build profile used:
    /// `cargo test --release -p terrier-gd map_paint_timing -- --ignored --nocapture`
    #[test]
    #[ignore = "timing, run on demand"]
    fn map_paint_timing() {
        let sim = Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let rounds = 200;
        let start = std::time::Instant::now();
        for level in 0..rounds {
            std::hint::black_box(paint(
                sim.world(),
                sim.known(),
                true,
                4 + level % 12,
                [],
                Area::whole(sim.world().size()),
            ));
        }
        println!("{:?} per full map repaint", start.elapsed() / rounds as u32);
    }

    /// On every level of a generated world, with caverns and without, and in tiles as in the
    /// whole map: a wall's edge lines are exactly on its sides and corners whose neighbour on the
    /// level shows known ground that is not a wall (none outside the world nor on the unknown),
    /// any other cell has none, a buried wall (`buried`, on its level) none either; no wall shows a
    /// sign, and the unknown alone is hatched.
    #[test]
    fn the_map_lines_exactly_the_walls_facing_open_space_on_every_level() {
        let size = Pos::new(40, terrier_sim::worldgen::DEFAULT_SIZE.y, 37);
        for caverns in [true, false] {
            let sim = Sim::with_size(42, size, 3, caverns);
            let (world, known) = (sim.world(), sim.known());
            let mut seen = 0;
            for level in 0..size.y {
                let whole = paint(world, known, caverns, level, [], Area::whole(size));
                let tile = Area {
                    x0: 7,
                    z0: 5,
                    x1: 23,
                    z1: 21,
                };
                let part = paint(world, known, caverns, level, [], tile);
                let is_wall = |g: Ground| g.depth == 0 && !g.ramp && g.ladder.is_none();
                let open = |x: i32, z: i32| {
                    (0..size.x).contains(&x)
                        && (0..size.z).contains(&z)
                        && ground(world, known, level, x, z).is_some_and(|g| !is_wall(g))
                };
                for (i, (x, z)) in Area::whole(size).columns().enumerate() {
                    let p = Pos::new(x, level, z);
                    let g = ground(world, known, level, x, z);
                    let wall = g.is_some_and(is_wall);
                    let want = (EDGES.iter())
                        .filter(|&&(_, dx, dz)| wall && open(x + dx, z + dz))
                        .fold(0, |m, &(bit, _, _)| m | bit);
                    seen += usize::from(want != 0);
                    let at = whole[i];
                    assert_eq!(at.edges, want, "{p:?}, caverns {caverns}");
                    if wall && buried(world, false, p) {
                        assert_eq!(at.edges, 0, "buried {p:?}");
                    }
                    if wall {
                        assert_eq!(at.glyph.ch, ' ', "no sign on a wall, {p:?}");
                    }
                    assert_eq!(at.hatch, g.is_none(), "{p:?}");
                    if tile.contains(x, z) {
                        let j = ((z - tile.z0) * tile.width() + x - tile.x0) as usize;
                        assert_eq!(part[j], whole[i], "{p:?} in a tile");
                    }
                }
            }
            assert!(seen > 0, "caverns {caverns}: no wall lined");
        }
    }

    /// `map_paint_timing` against the world's size (`--world`), on the dwarves' level.
    #[test]
    #[ignore = "timing, run on demand"]
    fn world_size_map_paint_timing() {
        for side in [48, 96, 128, 192, 256] {
            let size = Pos::new(side, terrier_sim::worldgen::DEFAULT_SIZE.y, side);
            let rounds = 20;
            // With caverns and without (the game's default: all known, the solid ground
            // `Cell::buried`'s most checks). The dwarves' level, and the one under it: the ground they
            // walk on, all walls with the open air over them (`open_above`'s most checks); and
            // three under it, nearly all solid ground.
            for caverns in [true, false] {
                let sim = Sim::with_size(42, size, 3, caverns);
                for level in [0, -1, -3].map(|k| sim.dwarves()[0].pos.y + k) {
                    let start = std::time::Instant::now();
                    for _ in 0..rounds {
                        std::hint::black_box(paint(
                            sim.world(),
                            sim.known(),
                            caverns,
                            level,
                            [],
                            Area::whole(sim.world().size()),
                        ));
                    }
                    let glyphs = paint(
                        sim.world(),
                        sim.known(),
                        caverns,
                        level,
                        [],
                        Area::whole(size),
                    );
                    println!(
                        "{side} x {side}, caverns {caverns}, level {level}: {:?} per full map \
                         repaint, {} signs or lines drawn",
                        start.elapsed() / rounds,
                        glyphs
                            .iter()
                            .filter(|g| g.glyph.ch != ' ' || g.edges != 0)
                            .count()
                    );
                }
            }
            // A frame's orders off the level (`off_level_orders`): 400 stair steps down.
            let down = OrderKind::RampDown(terrier_sim::Dir::MinusX);
            let tasks: Vec<(Pos, OrderKind)> = (0..400)
                .map(|i| (Pos::new(i % side, 8 - i % 8, i / side), down))
                .collect();
            let start = std::time::Instant::now();
            for _ in 0..rounds {
                std::hint::black_box(off_level_orders(8, tasks.iter().copied(), &[]));
            }
            println!(
                "{side} x {side}: {:?} per frame for 400 orders off the level",
                start.elapsed() / rounds
            );
        }
    }
}
