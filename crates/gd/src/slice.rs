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

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::walls::Cut;
use terrier_sim::{
    Activity, BlockKind, CROWN_LEVELS, Dwarf, ItemKind, Known, ObjectKind, OrderKind, Pos, Sim,
    TREE_HEIGHTS, Why, World, tree_height,
};

use crate::tiles::Area;

/// Map units per cell.
pub const CELL_PX: usize = 8;

/// sRGB colour, 8 bits a channel.
pub type Rgb = [u8; 3];

const UNKNOWN_BG: Rgb = [0, 0, 0];
const OPEN_BG: Rgb = [16, 16, 16];
/// Outside the world, round the map (`view2d`): a mid slate grey, lighter than every background
/// the map draws but the orders' orange, so the world's edge reads as an edge against the rock's
/// fill, the unknown's black and the lower ground's near-black alike.
pub const OUTSIDE: Rgb = [96, 104, 118];
const ROCK: Rgb = [140, 140, 150];
const ROCK_WALL_BG: Rgb = [38, 38, 44];
const DIRT: Rgb = [140, 114, 90];
const DIRT_WALL_BG: Rgb = [40, 33, 27];
const GRASS: Rgb = [92, 160, 70];
const TREE: Rgb = [40, 215, 70];
/// A tree's trunk on the levels above its base (`Thing::Trunk`): `○`, a ring as a trunk seen from
/// above (the font's `O` reads as a zero), in a bark brown, apart from
/// the logs' warmer, lighter brown `=`, the dirt's greyer one and the orders' orange.
const TRUNK: Rgb = [176, 112, 58];
/// A tree's crown (`Thing::Leaves`): `♧`, an outline, so lighter than the `♣`, over the cells
/// around the trunk on its top levels (`World::crown`) at the crown's edge (`CROWN_EDGE`), in a
/// shaded green: dimmer than every sign of the level's own (its floors, walls, trunks, items), so
/// a grove recedes behind them, yet over the lower ground it covers.
const LEAVES: Rgb = [60, 125, 78];
const BOULDER: Rgb = [222, 222, 216];
/// A loose stone: a quiet grey, dimmer than the boulder.
const STONE: Rgb = [168, 165, 158];
/// A log: a warm wood brown, its own sign (`=`, a log lying), apart from the stone's grey `▪`,
/// the dirt's greyer brown and the orders' orange fill.
const LOG: Rgb = [214, 146, 80];
/// A ration: `%`, food as Dwarf Fortress draws it, in a pale crust pink, apart from the stone's
/// grey, the log's brown, the orders' orange and the hover's yellow.
const RATION: Rgb = [236, 180, 168];
/// A sleeping dwarf's small `z` beside his glyph (`view2d`): a pale night blue, apart from the
/// hover's yellow and the orders' orange.
pub const SLEEP_Z: Rgb = [200, 214, 255];
/// How much brighter than the floor a wall's and a ramp's glyph are.
const WALL_LIFT: f32 = 1.15;
const RAMP_LIFT: f32 = 1.08;
/// A ladder's fill on the map, under its `↓ ↕ ↑`: a grey-blue, apart from the floors' material
/// tints, the mass's cool grey (`ROCK_MASS`), the orders' orange and the stockpile's mauve.
pub const LADDER_BG: Rgb = [60, 78, 114];
/// A ladder's sign on its fill.
pub const LADDER_FG: Rgb = [196, 212, 240];
/// A ramp down is seen over whole hillsides, so it is only a little brighter than the floor.
const RAMP_DOWN_LIFT: f32 = 1.03;
/// The floor a dwarf walks on at this level (and a ramp on or just under it) gets a faint fill
/// in its material's colour: this share of it.
const FLOOR_FILL: f32 = 0.22;
/// Lower ground (2 or more levels down) has no fill and a dim glyph: a big first step, then
/// `GROUND_STEP` times less per level, never below `GROUND_MIN` (still visible on near-black).
const GROUND_FIRST: f32 = 0.45;
const GROUND_STEP: f32 = 0.8;
const GROUND_MIN: f32 = 0.2;
/// Something standing below the viewed level: its share of full brightness one level down, the
/// step per further level and the floor. Dwarves dim less, so they can still be found.
const THING_FIRST: f32 = 0.6;
const THING_STEP: f32 = 0.1;
const THING_MIN: f32 = 0.3;
const DWARF_FIRST: f32 = 0.7;
const DWARF_MIN: f32 = 0.5;
/// A stockpile cell's fill: a mauve, apart from the floors' fills, the orders' orange and the
/// dwarves' colours; lighter than the floors' fills, so an empty zone shows, still a background.
const STOCKPILE_BG: Rgb = [94, 60, 110];
/// The stockpile tool's drag on the map, (fill, outline): laying out, the zone's mauve and a light
/// mauve edge; taking out (a drag from a stockpile cell), a dark veil and a grey mauve edge.
pub const AREA_ADD: [Rgb; 2] = [STOCKPILE_BG, [214, 160, 240]];
pub const AREA_REMOVE: [Rgb; 2] = [[8, 6, 10], [150, 132, 158]];
/// A dig tool's drag on the map: the queued orders' orange and a light orange edge.
pub const AREA_ORDER: [Rgb; 2] = [ORDER_BG, [255, 196, 120]];
/// A block a dig tool's drag leaves out because something stands on it (`blocked::Obstacle`): the
/// fill, and the thing's sign on it.
pub const AREA_BLOCKED: [Rgb; 2] = [[170, 16, 26], [255, 240, 235]];
/// A wall with dug-out space just over it, under cover (`open_above`): its dark tint this much
/// lighter, faint, so a tunnel or stair one level up shows through from below.
const OPEN_ABOVE_LIFT: f32 = 1.6;
/// Solid ground with no open space beside it (`Cell::buried`), the mass of the ground: a quiet
/// flat fill with no sign, rock a cool grey, dirt a brown, a little lighter than the floors' faint
/// fills (and than the unknown's black), far darker than a wall's band (`ROCK_BAND`), so the dug
/// rooms and corridors read as dark holes ringed by their light walls.
const ROCK_MASS: Rgb = [44, 44, 52];
const DIRT_MASS: Rgb = [48, 39, 30];
/// Solid ground with no open space beside it but dug-out space just over it, under cover
/// (`Cell::buried` and `open_above`: a room or tunnel one level up): its fill this much lighter,
/// so the outline of what lies just above can be made out, still a fill with no sign, darker
/// than every wall.
const BURIED_OPEN_ABOVE_LIFT: f32 = 1.3;
/// A wall facing open space under cover on its level (`Cell::indoor`: a room's, a corridor's), the
/// structure of what is dug: a band lighter than the floors and the mass, tinted by its material,
/// so that at a small zoom a room's ring reads as a light band; its `#` bold, near white in the
/// material's tint, so that at a large zoom it is still an ASCII wall. Rock's band a warm stone
/// grey, apart from the cool slate outside the world (`OUTSIDE`) it may border. A wall facing only
/// the open sky (a hillside's face, `indoor` false) keeps the dark tint and plain `#` of the
/// outdoors.
const ROCK_BAND: Rgb = [112, 111, 108];
const DIRT_BAND: Rgb = [124, 102, 80];
const ROCK_HASH: Rgb = [244, 243, 238];
const DIRT_HASH: Rgb = [255, 240, 218];
/// A floor's sign under cover (`Cell::indoor`): this share of its material's colour, discreet, so
/// the floor reads as a dark ground and what lies on it stands out. Outdoors it keeps its colour.
const FLOOR_DOT: f32 = 0.6;
/// A stone lying loose under cover (`loose`: on a floor under cover, outside a stockpile): a dim
/// grey, drawn small (`item_size`); stacked on a stockpile or outdoors, the stone's own grey,
/// drawn whole.
const LOOSE_STONE: Rgb = [118, 116, 110];
/// A loose item's size, its share of a stack's.
const LOOSE_SIZE: f32 = 0.6;
/// How many levels up or down the map still hints at a queued order off the shown level
/// (`off_level_orders`, `off_level_tint`): the level just above and the one just below, so a dig
/// planned further off never covers the shown level's own signs.
pub const ORDER_REACH: i32 = 1;
/// An order on the level just above or below (`off_level_tint`): this share of the orders' orange
/// over the cell's own fill, its sign kept on top; well under the plain orange of an order on the
/// shown level, yet seen on the ground's fill, a floor and the grass alike.
const OFF_LEVEL_TINT: f32 = 0.5;
/// A stack's count: a digit this much brighter than the items' sign (so dimmed with it below
/// the level), on a near-black plate that reads over the sign and over any fill.
const COUNT_LIFT: f32 = 1.4;
const COUNT_PLATE: Rgb = [12, 10, 14];
/// Queued orders: the only orange on the map.
const ORDER_BG: Rgb = [205, 100, 20];
const ORDER_FG: Rgb = [24, 10, 0];
/// A target a dwarf has taken (`taken`) blinks between its colours and this share of their
/// brightness (`blink`), in both looks; its rhythm is `lively::BLINK_PERIOD` and
/// `BLINK_PLAIN_PERIOD`.
const TAKEN_DIM: f32 = 0.45;
/// One bright colour per dwarf, by index, repeating past the last: apart from each other and from
/// every other colour that means something, on the map and on the 3D view's grass (his ring):
/// no yellow (hover, selection), orange or red (orders), white or cream (signs, boulders, the old
/// ring), green (grass, trees) or brown (dirt, trunks, logs).
const DWARVES: [Rgb; 6] = [
    [70, 200, 255],  // cyan
    [255, 90, 240],  // magenta
    [100, 130, 255], // blue
    [60, 250, 200],  // aquamarine
    [175, 120, 255], // violet
    [255, 150, 200], // pink
];

/// A torch on a smooth wall: its flame's yellow.
const TORCH_FG: Rgb = [0xff, 0xd2, 0x4a];

/// The block a cell shows: its material, how many levels below the shown level it is (0 a wall
/// or a ramp on the level, 1 the floor, more a drop), whether it is a ramp, and whether it is a
/// ladder block (`Some`, with whether the ladder goes on down under it). `smooth`: what the cell shows of
/// it, a wall's sides or a floor's top, is worked smooth (`Some`, with whether a torch hangs there).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    pub kind: BlockKind,
    pub depth: i32,
    pub ramp: bool,
    pub ladder: Option<bool>,
    pub smooth: Option<bool>,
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
    /// The cell's wall has dug-out space just over it, under cover (`open_above`).
    pub open_above: bool,
    /// The cell's wall is solid ground with no open space beside it (`paint`), outside the world
    /// counting as full. In a world that hides nothing (the default), beside it on the level: the
    /// 8 blocks round it on the level are full cubes, whatever lies over or under it, so only the
    /// walls of what is open on the level keep their `#`. In a world with hidden caverns, beside
    /// it in any direction: its block and the 26 around it are full cubes, so every known wall
    /// keeps its `#` (the colony knows a wall only next to open space it has seen) but those an
    /// order's first swing made known, and the legend lists the unknown in place of the fill.
    pub buried: bool,
    /// The cell is under cover on the shown level (`paint`): a wall facing open space under cover
    /// (one of the 8 columns round it open there and known, with solid ground over it: a room, a
    /// tunnel), drawn as the light band (`ROCK_BAND`), where one facing only the open sky keeps the
    /// dark tint; or a floor with solid ground over it, its sign discreet (`FLOOR_DOT`).
    pub indoor: bool,
}

/// What a cell looks like: a character in `fg` on `bg`, in the map's bold font when `bold` (an
/// indoor wall's `#`). A space draws nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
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
            bold: false,
        };
    };
    let wall =
        ground.depth == 0 && !ground.ramp && ground.ladder.is_none() && cell.preview.is_none();
    // Solid ground with no open space beside it: the mass's flat fill, no sign (the colony
    // knows it all when the world hides nothing), a little lighter under dug-out space just over
    // it (`BURIED_OPEN_ABOVE_LIFT`).
    if wall && cell.buried && !cell.order && !cell.stockpile && cell.thing.is_none() {
        let lift = if cell.open_above {
            BURIED_OPEN_ABOVE_LIFT
        } else {
            1.0
        };
        let bg = scale(mass(ground.kind), lift);
        return Glyph {
            ch: ' ',
            fg: bg,
            bg,
            bold: false,
        };
    }
    let band = wall && cell.indoor;
    let bg = if cell.order {
        ORDER_BG
    } else if cell.stockpile {
        STOCKPILE_BG
    } else if ladder_sign(ground).is_some() && cell.preview.is_none() {
        LADDER_BG
    } else if band {
        // No lift under dug-out space just over it (`open_above`): a lighter band washes its `#`
        // out; the mass and the walls open to the sky show it.
        wall_band(ground.kind).0
    } else if wall && cell.open_above {
        scale(wall_bg(ground.kind), OPEN_ABOVE_LIFT)
    } else if wall {
        wall_bg(ground.kind)
    } else if walkable(ground) && cell.preview.is_none() {
        scale(material(ground), FLOOR_FILL)
    } else {
        OPEN_BG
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
                Some(Thing::Item(kind)) => lying_sign(kind, below, loose(cell)),
                // An order on the block hides its own sign (a wall's `#`, a floor's): the cell
                // reads as the order alone, the same on a known block as on an unknown one.
                _ if cell.order => (' ', ORDER_FG),
                _ if ladder_sign(ground).is_some() => (ground_char(ground), LADDER_FG),
                _ if ground.smooth == Some(true) => (ground_char(ground), TORCH_FG),
                _ if band => (ground_char(ground), wall_band(ground.kind).1),
                // A floor under cover: its sign discreet.
                _ if cell.indoor && ground.depth == 1 && !ground.ramp => {
                    (ground_char(ground), scale(material(ground), FLOOR_DOT))
                }
                _ => (ground_char(ground), ground_color(ground)),
            };
            (ch, if cell.order { ORDER_FG } else { fg })
        }
    };
    let bold = band && matches!(ch, '#' | '□' | '☼');
    Glyph { ch, fg, bg, bold }
}

/// A sign `ch` dark on the orders' orange, as a queued order: a ladder's preview or queued level.
pub fn order_sign(ch: char) -> Glyph {
    Glyph {
        ch,
        fg: ORDER_FG,
        bg: ORDER_BG,
        bold: false,
    }
}

/// How many levels above `level` (below when negative) a ramp order on block `p` is given from:
/// one level over a ramp down's block, a ramp up's own. 0: on `level`.
pub fn stair_offset(down: bool, p: Pos, level: i32) -> i32 {
    p.y + i32::from(down) - level
}

/// How many levels above `level` (below when negative) an order of `kind` on block `p` reads on
/// the map: where it is given from. A dig's wall, a ramp up's `▲` and a tree to fell on the
/// block's own level, a dig down's or a smoothing's floor and a ramp down's `▼` one level over it (`stair_offset`).
pub fn order_offset(kind: OrderKind, p: Pos, level: i32) -> i32 {
    stair_offset(
        matches!(
            kind,
            OrderKind::DigDown | OrderKind::RampDown(_) | OrderKind::SmoothFloor
        ),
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

/// The fill `bg` of a cell over which an order is given from the level just above or below
/// (`off_level_orders`): tinted with the orders' orange (`OFF_LEVEL_TINT`), no number, no frame.
/// The map draws it under the cell's sign, so the ground's own sign and what stands there stay
/// readable; the hover names the order and its level (`off_level_text`).
pub fn off_level_tint(bg: Rgb) -> Rgb {
    std::array::from_fn(|i| {
        let (a, b) = (f32::from(bg[i]), f32::from(ORDER_BG[i]));
        (a + (b - a) * OFF_LEVEL_TINT).round() as u8
    })
}

/// The hover's words for an order of `kind` given `offset` levels off the shown one
/// (`off_level_orders`): "dig ordered 1 level below", "ramp up ordered 1 level above".
pub fn off_level_text(offset: i32, kind: OrderKind) -> String {
    let name = match kind {
        OrderKind::Dig | OrderKind::BringDown => "dig",
        OrderKind::DigDown => "dig down",
        OrderKind::RampUp(_) => "ramp up",
        OrderKind::RampDown(_) => "ramp down",
        OrderKind::Ladder(_) => "ladder",
        OrderKind::Step(_) | OrderKind::Build(_) | OrderKind::Wind(_) | OrderKind::BuildWind(_) => {
            "stairs"
        }
        OrderKind::Fill => "stone to lay",
        OrderKind::TakeLadder => "ladder to take down",
        OrderKind::Fell => "felling",
        OrderKind::Smooth => "smoothing",
        OrderKind::SmoothFloor => "floor smoothing",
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
        (world.is_air(above) || world.wind(above).is_some())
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
/// on `level` sees it (`visible_depth`), its sign on the order's orange, or a stone to be laid in the open there or in a hole of its floor.
pub fn shown_order(world: &World, level: i32, p: Pos) -> bool {
    seen_block(world, level, p.x, p.z) == Some(p)
        || (world.is_air(p)
            && (p.y == level || p.y == level - 1 || world.object_at(p).is_some())
            && visible_depth(world, level, p).is_some())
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
    match kind {
        ItemKind::Stone => (
            '▪',
            scale(STONE, thing_share(below, THING_FIRST, THING_MIN)),
        ),
        ItemKind::Log => ('=', scale(LOG, thing_share(below, THING_FIRST, THING_MIN))),
        ItemKind::Ration => (
            '%',
            scale(RATION, thing_share(below, THING_FIRST, THING_MIN)),
        ),
    }
}

/// Whether what lies on `cell` lies loose under cover: on no stockpile cell, the cell under
/// cover (`Cell::indoor`, `under_cover`). A stone lying so is small and dim (`lying_sign`,
/// `item_size`); outdoors it is drawn as a stack is.
pub fn loose(cell: Cell) -> bool {
    cell.indoor && !cell.stockpile
}

/// Whether column (x, z) has solid ground over `level` (`World::surface_level` past it): what
/// is open on the level there is under cover (`Cell::indoor`).
pub fn under_cover(world: &World, level: i32, x: i32, z: i32) -> bool {
    world.surface_level(x, z).is_some_and(|top| top > level + 1)
}

/// The height of the ground's top over column (x, z), `None` outside the world: its highest block's,
/// or its floor's when that is a ramp or a ladder, on which one stands in the open.
pub fn roof(world: &World, x: i32, z: i32) -> Option<i32> {
    let top = world.surface_level(x, z)?;
    let open = top > 0 && !world.is_full(Pos::new(x, top - 1, z));
    Some(top - i32::from(open))
}

/// Whether the ground, `roof` high there, covers something whose origin is at height `y`: a dwarf's
/// feet, what he carries, a stone, the middle of an ordered block, whose own top does not count.
/// xray.gdshader's BURIED is the same.
pub fn buried(roof: i32, y: f32) -> bool {
    roof as f32 - y > 0.6
}

/// Whether the level cut at `level` hides something in `cell` (a dwarf's or an item's cell, an
/// ordered block): it is above the level, cut away, or lower down under a block at or below the
/// shown floor (a ladder's hole hides nothing).
pub fn cut_hides(world: &World, level: i32, cell: Pos) -> bool {
    cell.y > level
        || (cell.y + 1..level).any(|y| {
            let over = Pos::new(cell.x, y, cell.z);
            world.get(over).is_solid() && !world.is_ladder(over) && world.wind(over).is_none()
        })
}

/// An item's sign and colour lying on the ground `below` levels under the viewed one: a stone
/// lying loose under cover (`loose`) in a dim grey (`LOOSE_STONE`), any other stone, a log and a
/// ration as `item_sign`.
pub fn lying_sign(kind: ItemKind, below: i32, loose: bool) -> (char, Rgb) {
    match kind {
        ItemKind::Stone if loose => (
            '▪',
            scale(LOOSE_STONE, thing_share(below, THING_FIRST, THING_MIN)),
        ),
        _ => item_sign(kind, below),
    }
}

/// The size an item's sign lying on the ground is drawn at, its share of the cell's glyph: a stone
/// lying loose under cover (`loose`) small (`LOOSE_SIZE`), every other item whole.
pub fn item_size(kind: ItemKind, loose: bool) -> f32 {
    if kind == ItemKind::Stone && loose {
        LOOSE_SIZE
    } else {
        1.0
    }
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
        bold: false,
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

/// `#` a wall, `□` one worked smooth and `☼` one with a torch, `▲` a ramp on the level, `▼` a ramp one level down, `.` or `,` (grass) the floor, `+` one worked smooth,
/// the same floor sign for ground further down (its colour says how far).
fn ground_char(g: Ground) -> char {
    if let Some(sign) = ladder_sign(g) {
        return sign;
    }
    match (g.depth, g.ramp) {
        (0, false) => match g.smooth {
            None => '#',
            Some(false) => '□',
            Some(true) => '☼',
        },
        (0, true) => '▲',
        (1, true) => '▼',
        (_, _) if g.smooth.is_some() => '+',
        (_, _) if g.kind == BlockKind::Grass => ',',
        _ => '.',
    }
}

/// The material's colour, darker for each level of a drop; a ramp a little brighter than the
/// floor, a wall brighter still (on its dark tint, the loudest ground). A grass block cut by the
/// level is a dirt wall.
fn ground_color(g: Ground) -> Rgb {
    let base = material(g);
    let k = match (g.depth, g.ramp) {
        (0, false) => WALL_LIFT,
        (0, true) => RAMP_LIFT,
        (1, true) => RAMP_DOWN_LIFT,
        _ => 1.0,
    };
    scale(base, k * ground_share(g.depth))
}

/// The material's full colour. A grass block cut by the level is dirt.
fn material(g: Ground) -> Rgb {
    match g.kind {
        BlockKind::Rock => ROCK,
        BlockKind::Grass if g.depth > 0 || g.ramp => GRASS,
        BlockKind::Grass | BlockKind::Dirt => DIRT,
        BlockKind::Air => unreachable!("air is never the ground a cell shows"),
    }
}

/// Full colour on the level and one level down, then `GROUND_FIRST` two levels down and
/// `GROUND_STEP` times less per level after, down to `GROUND_MIN`: 0.45, 0.36, 0.29, 0.23, 0.20.
fn ground_share(depth: i32) -> f32 {
    if depth <= 1 {
        1.0
    } else {
        (GROUND_FIRST * GROUND_STEP.powi(depth - 2)).max(GROUND_MIN)
    }
}

fn wall_bg(kind: BlockKind) -> Rgb {
    if kind == BlockKind::Rock {
        ROCK_WALL_BG
    } else {
        DIRT_WALL_BG
    }
}

/// An indoor wall's (band, `#`) colours (`Cell::indoor`): rock's, else dirt's (a grass block cut
/// by the level is dirt).
fn wall_band(kind: BlockKind) -> (Rgb, Rgb) {
    if kind == BlockKind::Rock {
        (ROCK_BAND, ROCK_HASH)
    } else {
        (DIRT_BAND, DIRT_HASH)
    }
}

/// The mass's fill (`Cell::buried`): rock's, else dirt's.
fn mass(kind: BlockKind) -> Rgb {
    if kind == BlockKind::Rock {
        ROCK_MASS
    } else {
        DIRT_MASS
    }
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

/// The column (x, z) a ray of the 3D view cut at `level` points at, for the tools there: what a
/// click on the map's cell of that column would be given on. A wall by its cut top, a floor or a
/// ramp by itself, and the side of a wall by the open cell at its foot, never the wall: seen
/// tilted, the near wall hides the floor of a one-cell corridor and the far wall's side fills its
/// opening. An open cell of the level the colony does not know is the rock it looks like.
pub fn pointed_column(
    world: &World,
    known: &Known,
    cut: Cut,
    origin: [f32; 3],
    dir: [f32; 3],
) -> Option<(i32, i32)> {
    if let Some((x, z)) = column_at_height(world, cut.top(), origin, dir) {
        let p = Pos::new(x, cut.level, z);
        if world.is_air(p) && !known.contains(p) {
            return Some((x, z));
        }
    }
    let hit = cut.raycast(world, origin, dir)?;
    let (b, n) = (hit.block, hit.normal);
    let foot = b.offset(n.x, 0, n.z);
    // The world's own edge has no cell in front of it.
    let at = if world.ramp(b).is_none() && world.in_bounds(foot) {
        foot
    } else {
        b
    };
    Some((at.x, at.z))
}

/// The block whose side a ray of the 3D view cut at `cut` meets, on the shown level or any under it in sight: what the dig tool takes, which
/// has nothing to do with the floor at its foot (`pointed_column`). `None` on a top, a ramp, and where the colony does not know the open
/// space before it.
pub fn pointed_side(
    world: &World,
    known: &Known,
    cut: Cut,
    origin: [f32; 3],
    dir: [f32; 3],
) -> Option<Pos> {
    if let Some((x, z)) = column_at_height(world, cut.top(), origin, dir) {
        let p = Pos::new(x, cut.level, z);
        if world.is_air(p) && !known.contains(p) {
            return None; // it looks like rock, by its top
        }
    }
    let hit = cut.raycast(world, origin, dir)?;
    let before = hit.block.offset(hit.normal.x, 0, hit.normal.z);
    (hit.normal.y == 0 && world.is_full(hit.block) && known.contains(before)).then_some(hit.block)
}

/// The hole in the floor of the level a ray of the 3D view cut there goes in by, for the fill tool: where it crosses the floor, not
/// what it meets down there, a cell or more further. `None` where it meets something before, or the floor is whole.
pub fn pointed_hole(
    world: &World,
    cut: Cut,
    origin: [f32; 3],
    dir: [f32; 3],
) -> Option<(i32, i32)> {
    let (x, z) = column_at_height(world, cut.level as f32, origin, dir)?;
    let over = (cut.raycast(world, origin, dir)).is_some_and(|hit| hit.block.y >= cut.level);
    let floor = Pos::new(x, cut.level - 1, z);
    (!over && world.in_bounds(floor) && !world.get(floor).is_solid()).then_some((x, z))
}

/// The column (x, z) where a descending ray crosses `height`; `None` outside the world.
pub fn column_at_height(
    world: &World,
    height: f32,
    origin: [f32; 3],
    dir: [f32; 3],
) -> Option<(i32, i32)> {
    if dir[1] >= -1e-6 {
        return None;
    }
    let t = (height - origin[1]) / dir[1];
    let at = |a: usize| (origin[a] + dir[a] * t).floor() as i32;
    let (x, z) = (at(0), at(2));
    world.in_bounds(Pos::new(x, 0, z)).then_some((x, z))
}

/// The base of the first tree a ray of the 3D view cut at `level` meets, by its trunk or its
/// crown, before the terrain: the felling tool points at a tree by any part of it. Trees standing
/// on the level or under it show whole, over the cut too (`mesher::tree_clip`).
pub fn pointed_tree(world: &World, cut: Cut, origin: [f32; 3], dir: [f32; 3]) -> Option<Pos> {
    /// Finer than any part of a tree, in world units.
    const STEP: f32 = 0.1;
    if dir[1] >= -1e-6 {
        return None;
    }
    let level = cut.level;
    let tallest = TREE_HEIGHTS.iter().max().copied().unwrap_or(1);
    let mut t = ((level + tallest) as f32 - origin[1]) / dir[1];
    loop {
        let q: [f32; 3] = std::array::from_fn(|a| origin[a] + dir[a] * t);
        let p = Pos::new(
            q[0].floor() as i32,
            q[1].floor() as i32,
            q[2].floor() as i32,
        );
        let ground = || match p.y.cmp(&level) {
            Ordering::Greater => false,
            Ordering::Equal => world.is_full(p) && q[1] < cut.top(),
            Ordering::Less => world.is_full(p),
        };
        if p.y < 0 || (world.in_bounds(p) && ground()) {
            return None;
        }
        let trunk =
            |x: i32, z: i32| (world.trunk_at(Pos::new(x, p.y, z))).filter(|base| base.y <= level);
        let crown = || {
            (-1..=1)
                .flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
                .filter_map(|(dx, dz)| trunk(p.x + dx, p.z + dz))
                .find(|&base| world.crown(base).any(|c| c == p))
        };
        if let Some(base) = trunk(p.x, p.z).or_else(crown) {
            return Some(base);
        }
        t += STEP;
    }
}

/// The ground cell `(x, z)` shows on `level` (its `seen_block`), `None` when the colony does not
/// know it.
pub fn ground(world: &World, known: &Known, level: i32, x: i32, z: i32) -> Option<Ground> {
    let b = seen_block(world, level, x, z)?;
    known.contains(b).then(|| Ground {
        kind: world.get(b),
        depth: level - b.y,
        ramp: world.ramp(b).is_some() || world.wind(b).is_some(),
        ladder: world.is_ladder(b).then(|| world.is_ladder(b.down())),
        smooth: if b.y == level {
            (world.is_smooth(b)).then(|| world.block(b).hung_torch().is_some_and(|t| t.lit))
        } else {
            world.is_smooth_floor(b).then_some(false)
        },
    })
}

/// For something standing in cell `p` (a dwarf, tree or boulder), how many levels below `level`
/// it stands if a viewer on `level` can see it: 0 on the level itself, more when it stands on
/// the ground seen through an open cell. `None` above the level or under a wall or overhang.
/// Standing on a ramp or in a ladder block, it stands in that block's own cell.
pub fn visible_depth(world: &World, level: i32, p: Pos) -> Option<i32> {
    let ground = if world.ramp(p).is_some() || world.is_ladder(p) || world.wind(p).is_some() {
        p
    } else {
        p.down()
    };
    (p.y <= level && seen_block(world, level, p.x, p.z) == Some(ground)).then_some(level - p.y)
}

/// The dwarves each map cell shows, among the dwarves seen on the level, each given as (index,
/// cell): by column (x, z), every one standing there, in index order, so each keeps his place in
/// the cell. The plain look draws them side by side (`lively::shared_layout`).
pub fn shared_cells(
    seen: impl IntoIterator<Item = (usize, Pos)>,
) -> BTreeMap<(i32, i32), Vec<(usize, Pos)>> {
    let mut cells: BTreeMap<(i32, i32), Vec<(usize, Pos)>> = BTreeMap::new();
    for (i, p) in seen {
        cells.entry((p.x, p.z)).or_default().push((i, p));
    }
    for all in cells.values_mut() {
        all.sort_by_key(|&(i, _)| i);
    }
    cells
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

/// The glyph of every cell of `area` (a tile of the map, or all of it) on `level` with what does
/// not move (blocks, trees, boulders and the stockpile's cells), row by row: x to the right, z
/// downward. Orders, items, dwarves and the hover are drawn over it. A cell's glyph is the same
/// whatever area it is painted in. `hidden`: the world hides something from the colony (hidden
/// caverns, `TerrierSim.caverns`), which `Cell::buried` reads.
pub fn paint(
    world: &World,
    known: &Known,
    hidden: bool,
    level: i32,
    stockpile: impl IntoIterator<Item = Pos>,
    area: Area,
) -> Vec<Glyph> {
    let size = world.size();
    // `Cell::buried`, one lookup a column (three with `hidden`): the columns of the area and one
    // round it with an open block on the level (or one level up or down); a wall is buried when
    // none of the 9 columns round it has one (outside the world: none). Its 8 neighbours, not 4:
    // the cell diagonal to a room's corner keeps its `#`, so outlines close round corners and
    // follow a diagonal corridor without gaps.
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
    let open_at = |x: i32, z: i32| {
        around.contains(x, z) && open[((z - around.z0) * around.width() + x - around.x0) as usize]
    };
    let buried_at = |x: i32, z: i32| (-1..=1).all(|dz| (-1..=1).all(|dx| !open_at(x + dx, z + dz)));
    // `Cell::indoor`, one lookup a column: the columns of the area and one round it open on the
    // level itself, known, with solid ground over them (`World::surface_level` past the level).
    let covered: Vec<bool> = (around.columns())
        .map(|(x, z)| {
            let p = Pos::new(x, level, z);
            world.in_bounds(p)
                && !world.is_full(p)
                && known.contains(p)
                && under_cover(world, level, x, z)
        })
        .collect();
    let covered_at = |x: i32, z: i32| {
        around.contains(x, z)
            && covered[((z - around.z0) * around.width() + x - around.x0) as usize]
    };
    let indoor_at =
        |x: i32, z: i32| (-1..=1).any(|dz| (-1..=1).any(|dx| covered_at(x + dx, z + dz)));
    let mut cells: Vec<Cell> = area
        .columns()
        .map(|(x, z)| {
            let ground = ground(world, known, level, x, z);
            let wall = ground.is_some_and(|g| g.depth == 0 && !g.ramp && g.ladder.is_none());
            Cell {
                ground,
                open_above: wall && open_above(world, known, level, x, z),
                buried: wall && buried_at(x, z),
                indoor: if wall {
                    indoor_at(x, z)
                } else {
                    ground.is_some_and(walkable) && covered_at(x, z)
                },
                ..Cell::default()
            }
        })
        .collect();
    let at = |x: i32, z: i32| ((z - area.z0) * area.width() + x - area.x0) as usize;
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
    cells.into_iter().map(glyph).collect()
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

/// The map legend: each sign with its name, drawn by the glyph table. A world that hides something
/// (`hidden`: a world with caverns) lists the unknown in place of the buried wall, which it shows
/// only for a block an order's first swing made known (`Cell::buried`), until the dig opens it: the
/// legend keeps one height, the one the map-first layout makes room for.
pub fn legend(hidden: bool) -> Vec<(Glyph, &'static str)> {
    let at = |kind, depth, ramp| {
        Some(Ground {
            kind,
            depth,
            ramp,
            ladder: None,
            smooth: None,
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
        smooth: None,
    });
    let indoor = |kind| Cell {
        indoor: true,
        ..cell(at(kind, 0, false), None)
    };
    let smooth = Cell {
        ground: at(BlockKind::Rock, 0, false).map(|g| Ground {
            smooth: Some(false),
            ..g
        }),
        ..indoor(BlockKind::Rock)
    };
    [
        (indoor(BlockKind::Rock), "rock wall (dirt: brown)"),
        (smooth, "wall worked smooth (☼: a torch on it; +: floor)"),
        (
            cell(at(BlockKind::Dirt, 0, false), None),
            "wall open to the sky only (a hillside's face)",
        ),
        (
            Cell {
                buried: true,
                ..cell(at(BlockKind::Rock, 0, false), None)
            },
            "solid rock, no open cell beside it (dirt: brown)",
        ),
        (
            cell(at(BlockKind::Rock, 1, false), None),
            "rock floor on this level",
        ),
        (
            cell(at(BlockKind::Dirt, 1, false), None),
            "dirt floor on this level",
        ),
        (
            cell(at(BlockKind::Grass, 1, false), None),
            "grass floor on this level",
        ),
        (
            cell(at(BlockKind::Grass, 0, true), None),
            "ramp up from this level",
        ),
        (
            cell(at(BlockKind::Grass, 1, true), None),
            "ramp down from this level",
        ),
        (
            cell(at(BlockKind::Dirt, 3, false), None),
            "lower ground (darker = deeper)",
        ),
        (
            cell(ladder, None),
            "ladder, up and down (↓ its top, ↑ its foot)",
        ),
        (
            cell(at(BlockKind::Dirt, 1, false), Some(Thing::Dwarf(0))),
            "dwarf (a colour each)",
        ),
        (
            cell(
                at(BlockKind::Grass, 1, false),
                Some(Thing::Object(ObjectKind::Tree)),
            ),
            "tree",
        ),
        (
            cell(at(BlockKind::Grass, 2, false), Some(Thing::Trunk(0))),
            "tree trunk, on the levels above the tree (dimmed: its top, seen from above)",
        ),
        (
            cell(at(BlockKind::Grass, 3, false), Some(Thing::Leaves(0))),
            "leaves: a tree's crown edge, around its trunk on its top two levels",
        ),
        (
            cell(
                at(BlockKind::Grass, 1, false),
                Some(Thing::Object(ObjectKind::Boulder)),
            ),
            "boulder",
        ),
        (
            cell(
                at(BlockKind::Rock, 1, false),
                Some(Thing::Item(ItemKind::Stone)),
            ),
            "stone (small: loose under cover; a number: how many; by a dwarf: carried)",
        ),
        (
            cell(
                at(BlockKind::Grass, 1, false),
                Some(Thing::Item(ItemKind::Log)),
            ),
            "log, from a felled tree (counted and carried as stones are)",
        ),
        (
            cell(
                at(BlockKind::Grass, 1, false),
                Some(Thing::Item(ItemKind::Ration)),
            ),
            "ration, food (counted and carried as stones are; a z by a dwarf: asleep)",
        ),
        (
            Cell {
                stockpile: true,
                ..cell(at(BlockKind::Rock, 1, false), None)
            },
            "stockpile",
        ),
        (cell(None, None), "unknown"),
        (
            Cell {
                order: true,
                ..cell(at(BlockKind::Rock, 0, false), None)
            },
            "order queued",
        ),
        (
            Cell {
                order: true,
                ..cell(
                    at(BlockKind::Grass, 1, false),
                    Some(Thing::Object(ObjectKind::Tree)),
                )
            },
            "tree to fell",
        ),
    ]
    .into_iter()
    .filter(|&(c, _)| {
        if c.ground.is_none() {
            hidden
        } else {
            !(hidden && c.buried)
        }
    })
    .map(|(c, name)| (glyph(c), name))
    .chain([(
        blink(
            Cell {
                order: true,
                ..cell(at(BlockKind::Rock, 0, false), None)
            },
            1.0,
        ),
        "blinking: a dwarf is on his way to it",
    )])
    .chain([(order_sign('↕'), "ladder to dig")])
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

    /// The 3D view's tilt, looking towards -z: a ray through `at`, from far above.
    fn ray(at: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let dir = [0.0, -0.57735, -0.8165];
        (std::array::from_fn(|a| at[a] - dir[a] * 50.0), dir)
    }

    fn pointed(w: &World, known: &Known, at: [f32; 3]) -> Option<(i32, i32)> {
        let (o, d) = ray(at);
        pointed_column(
            w,
            known,
            Cut {
                level: 1,
                low: false,
            },
            o,
            d,
        )
    }

    #[test]
    fn a_3d_ray_points_at_wall_tops_floors_and_the_foot_of_wall_sides() {
        // Level 1: rock but for a one-cell corridor along x at z = 4.
        let blocks: Vec<_> = (0..8)
            .flat_map(|x| (0..8).map(move |z| (x, 1, z)))
            .filter(|&(_, _, z)| z != 4)
            .collect();
        let w = world(&blocks);
        let known = Known::all(w.size());
        assert_eq!(
            pointed(&w, &known, [2.5, 1.999, 6.5]),
            Some((2, 6)),
            "a wall's cut top"
        );
        for y in [1.95, 1.5, 1.35] {
            let seen = pointed(&w, &known, [2.5, y, 4.0]);
            assert_eq!(
                seen,
                Some((2, 4)),
                "the far wall's side at {y}: the corridor"
            );
        }
        let open = world(&[(2, 1, 1)]);
        assert_eq!(
            pointed(&open, &known, [2.5, 1.0, 5.5]),
            Some((2, 5)),
            "a floor"
        );
        assert_eq!(
            pointed(&open, &known, [2.5, 1.5, 2.0]),
            Some((2, 2)),
            "a wall's foot"
        );
        assert_eq!(
            pointed(&open, &known, [2.5, 1.0, 40.0]),
            None,
            "outside the world"
        );
        let edge = world(&[(2, 1, 7)]);
        assert_eq!(
            pointed(&edge, &known, [2.5, 1.5, 8.0]),
            Some((2, 7)),
            "the world's edge"
        );
    }

    #[test]
    fn a_3d_ray_points_at_the_side_of_any_block_in_sight() {
        // A cliff three high at z = 2, seen from the level of its top and from those under.
        let blocks: Vec<_> = (0..8)
            .flat_map(|x| (1..4).map(move |y| (x, y, 2)))
            .collect();
        let w = world(&blocks);
        let known = Known::all(w.size());
        let side = |known: &Known, level: i32, at: [f32; 3]| {
            let (o, d) = ray(at);
            pointed_side(&w, known, Cut { level, low: false }, o, d)
        };
        for level in 1..4 {
            for y in 1..=level {
                let at = [2.5, y as f32 + 0.5, 3.0];
                let seen = side(&known, level, at);
                assert_eq!(seen, Some(Pos::new(2, y, 2)), "{y} from level {level}");
            }
            let top = [2.5, level as f32 + 0.999, 2.5];
            assert_eq!(side(&known, level, top), None, "its cut top");
            assert_eq!(side(&known, level, [2.5, 1.0, 5.5]), None, "a floor");
        }
        assert_eq!(side(&Known::new(w.size()), 2, [2.5, 1.5, 3.0]), None);
    }

    #[test]
    fn a_3d_ray_into_open_space_nobody_knows_points_at_the_rock_it_looks_like() {
        let w = world(&[]);
        let at = [2.5, 1.999, 5.5];
        assert_eq!(pointed(&w, &Known::new(w.size()), at), Some((2, 5)));
        assert_eq!(
            pointed(&w, &Known::all(w.size()), at),
            Some((2, 4)),
            "known: its floor"
        );
    }

    #[test]
    fn a_3d_ray_crosses_a_height_whatever_stands_in_the_way() {
        let w = world(&[(2, 1, 5), (2, 1, 4)]);
        let (o, d) = ray([2.5, 1.0, 3.5]);
        assert_eq!(column_at_height(&w, 1.0, o, d), Some((2, 3)));
        assert_eq!(column_at_height(&w, 1.0, o, [0.0, 1.0, 0.0]), None);
    }

    #[test]
    fn what_the_ground_covers_is_buried() {
        // Ground three high; a tunnel under (2, 2), a pit at (4, 2) and a ramp at (6, 2).
        let mut w = world(&[]);
        for x in 0..8 {
            for z in 0..8 {
                for y in 0..3 {
                    w.set(Pos::new(x, y, z), BlockKind::Dirt);
                }
            }
        }
        w.set(Pos::new(2, 1, 2), BlockKind::Air);
        w.set(Pos::new(4, 1, 2), BlockKind::Air);
        w.set(Pos::new(4, 2, 2), BlockKind::Air);
        w.set_ramp(Pos::new(6, 2, 2), BlockKind::Dirt, terrier_sim::Dir::PlusX);
        let at = |x: i32, y: f32, z: i32| super::buried(roof(&w, x, z).unwrap(), y);
        assert!(
            at(2, 1.0, 2) && at(2, 2.0, 2),
            "a dwarf in a tunnel, and what he carries"
        );
        assert!(at(2, 1.5, 3), "an order under another block");
        assert!(!at(2, 2.5, 3), "an order on the top block");
        assert!(!at(3, 3.0, 3) && !at(4, 1.0, 2), "on the ground, in a pit");
        assert!(!at(6, 2.0, 2), "at a ramp's foot");
        assert_eq!(roof(&w, -1, 0), None);
    }

    #[test]
    fn the_level_cut_hides_what_is_above_it_or_under_its_floor() {
        // Ground five high, seen at level 5: a tunnel on level 1 under (2, 2), an open pit down to
        // level 3 at (4, 2), a ladder from level 1 up to the floor at (6, 2).
        let mut w = world(&[]);
        for x in 0..8 {
            for z in 0..8 {
                for y in 0..5 {
                    w.set(Pos::new(x, y, z), BlockKind::Dirt);
                }
            }
        }
        w.set(Pos::new(2, 1, 2), BlockKind::Air);
        for y in 3..5 {
            w.set(Pos::new(4, y, 2), BlockKind::Air);
        }
        for y in 1..5 {
            w.set_ladder(Pos::new(6, y, 2), BlockKind::Dirt, terrier_sim::Dir::PlusX);
        }
        let hidden = |level: i32, x: i32, y: i32| cut_hides(&w, level, Pos::new(x, y, 2));
        assert!(hidden(5, 2, 1), "in a tunnel under the shown floor");
        assert!(hidden(5, 3, 1), "an order deep in the ground");
        assert!(!hidden(1, 2, 1), "the same tunnel on its own level");
        assert!(!hidden(5, 3, 4), "an order on the shown floor");
        assert!(
            !hidden(5, 3, 5) && !hidden(5, 4, 3),
            "on the ground, in a pit"
        );
        assert!(!hidden(5, 6, 1), "down a ladder's hole");
        assert!(hidden(5, 3, 6), "above the level");
    }

    #[test]
    fn a_3d_ray_meets_a_tree_by_its_trunk_or_its_crown() {
        let mut w = world(&[]);
        let base = Pos::new(4, 1, 3);
        w.add_object(ObjectKind::Tree, base);
        let top = (base.y + tree_height(base)) as f32 - 0.5;
        let tree = |level: i32, at: [f32; 3]| {
            let (o, d) = ray(at);
            pointed_tree(&w, Cut { level, low: false }, o, d)
        };
        assert_eq!(tree(1, [4.5, 1.5, 3.9]), Some(base), "its trunk");
        assert_eq!(
            tree(1, [5.5, top, 3.5]),
            Some(base),
            "its crown, over the cut"
        );
        assert_eq!(tree(1, [6.5, 1.0, 3.5]), None, "beside it");
        assert_eq!(
            tree(0, [4.5, 1.5, 3.9]),
            None,
            "hidden: it stands above the level"
        );
    }

    fn on(kind: BlockKind, depth: i32, ramp: bool) -> Cell {
        Cell {
            ground: Some(Ground {
                kind,
                depth,
                ramp,
                ladder: None,
                smooth: None,
            }),
            ..Cell::default()
        }
    }

    fn luma(c: Rgb) -> u32 {
        c.iter().map(|&v| v as u32).sum()
    }

    #[test]
    fn walls_are_hashes_in_their_material_colour_on_a_dark_tint() {
        let rock = glyph(on(BlockKind::Rock, 0, false));
        let dirt = glyph(on(BlockKind::Dirt, 0, false));
        assert_eq!((rock.ch, rock.bg), ('#', ROCK_WALL_BG));
        assert_eq!(rock.fg, scale(ROCK, WALL_LIFT));
        assert_eq!((dirt.ch, dirt.bg), ('#', DIRT_WALL_BG));
        assert_eq!(dirt.fg, scale(DIRT, WALL_LIFT));
        assert_eq!(
            glyph(on(BlockKind::Grass, 0, false)),
            dirt,
            "a grass block cut by the level is a dirt wall"
        );
        let open = glyph(on(BlockKind::Rock, 1, false)).bg;
        assert!(luma(rock.bg) > luma(open) && luma(dirt.bg) > luma(open));
    }

    #[test]
    fn floors_are_dots_and_grass_is_a_comma_one_level_down() {
        let rock = glyph(on(BlockKind::Rock, 1, false));
        let dirt = glyph(on(BlockKind::Dirt, 1, false));
        let grass = glyph(on(BlockKind::Grass, 1, false));
        let fill = |c| scale(c, FLOOR_FILL);
        assert_eq!((rock.ch, rock.fg, rock.bg), ('.', ROCK, fill(ROCK)));
        assert_eq!((dirt.ch, dirt.fg, dirt.bg), ('.', DIRT, fill(DIRT)));
        assert_eq!((grass.ch, grass.fg, grass.bg), (',', GRASS, fill(GRASS)));
    }

    #[test]
    fn dirt_is_a_neutral_brown_never_the_orders_orange() {
        // Saturation (max - min) / max, and the hue's distance from the order orange.
        let sat = |c: Rgb| {
            let (max, min) = (*c.iter().max().unwrap(), *c.iter().min().unwrap());
            (max - min) as f32 / max as f32
        };
        assert!(sat(DIRT) < 0.4, "{}", sat(DIRT));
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
    fn deeper_ground_shows_its_depth_darker_each_level_without_a_fill() {
        let one = glyph(on(BlockKind::Dirt, 1, false));
        let two = glyph(on(BlockKind::Dirt, 2, false));
        let three = glyph(on(BlockKind::Dirt, 3, false));
        let nine = glyph(on(BlockKind::Dirt, 9, false));
        let deep = glyph(on(BlockKind::Rock, 12, false));
        assert_eq!(one.ch, '.', "one level down is the floor, at full colour");
        assert_eq!(one.fg, DIRT);
        for g in [two, three, nine, deep] {
            assert_eq!(g.ch, '.', "the floor's own sign, no digit");
        }
        assert_eq!(two.fg, scale(DIRT, GROUND_FIRST), "a big first step");
        assert_eq!(three.fg, scale(DIRT, GROUND_FIRST * GROUND_STEP));
        assert_eq!(nine.fg, scale(DIRT, GROUND_MIN), "darkest step is a floor");
        assert_eq!(nine.fg, glyph(on(BlockKind::Dirt, 20, false)).fg);
        assert!(luma(one.fg) > luma(two.fg) && luma(two.fg) > luma(three.fg));
        assert!(
            luma(deep.fg) > luma(OPEN_BG) * 3 / 2,
            "still readable far down"
        );
        for g in [two, three, nine, deep] {
            assert_eq!(g.bg, OPEN_BG, "only the floor on this level is filled");
        }
        // The same hue, only darker: the channels keep the material's order.
        assert!(three.fg[0] > three.fg[1] && three.fg[1] > three.fg[2]);
        assert_eq!(
            glyph(on(BlockKind::Grass, 2, true)).ch,
            ',',
            "a ramp further down is a drop, seen as its floor"
        );
    }

    #[test]
    fn the_floor_on_this_level_is_filled_in_its_material_and_lower_ground_is_not() {
        for (kind, base) in [
            (BlockKind::Grass, GRASS),
            (BlockKind::Dirt, DIRT),
            (BlockKind::Rock, ROCK),
        ] {
            let floor = glyph(on(kind, 1, false));
            assert_eq!(floor.bg, scale(base, FLOOR_FILL));
            assert!(
                luma(floor.bg) > luma(OPEN_BG) + 8,
                "visible, {:?}",
                floor.bg
            );
            assert!(luma(floor.bg) < luma(floor.fg) / 3, "faint");
            let lower = glyph(on(kind, 2, false));
            assert_eq!(lower.bg, OPEN_BG);
            assert!(luma(floor.fg) > luma(lower.fg) * 2, "a clear step down");
            assert_eq!(
                glyph(on(kind, 1, true)).bg,
                floor.bg,
                "a ramp down is walked on"
            );
            assert_eq!(glyph(on(kind, 0, true)).bg, floor.bg, "so is a ramp up");
        }
    }

    #[test]
    fn unknown_is_blank_on_black() {
        assert_eq!(
            glyph(Cell::default()),
            Glyph {
                ch: ' ',
                fg: UNKNOWN_BG,
                bg: [0, 0, 0],
                bold: false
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
                bg: ORDER_BG,
                bold: false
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
    fn buried_ground_is_the_mass_with_no_sign() {
        let buried = |kind| Cell {
            buried: true,
            ..on(kind, 0, false)
        };
        for (kind, bg) in [(BlockKind::Rock, ROCK_MASS), (BlockKind::Dirt, DIRT_MASS)] {
            assert_eq!(
                glyph(buried(kind)),
                Glyph {
                    ch: ' ',
                    fg: bg,
                    bg,
                    bold: false
                }
            );
            let floor = glyph(on(kind, 1, false)).bg;
            assert!(
                luma(bg) > luma(floor) + 40,
                "lighter than a dug floor: {bg:?}, {floor:?}"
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

    /// Outside the world (`OUTSIDE`) is lighter than every background the legend shows but the
    /// orders' orange (a hue of its own) and the walls' light bands, with caverns and without; a
    /// band, which may border it, of another colour (`DISTINCT_FROM_OUTSIDE`, CIE76).
    #[test]
    fn outside_the_world_is_lighter_than_every_ground_background() {
        const DISTINCT_FROM_OUTSIDE: f32 = 10.0;
        for hidden in [false, true] {
            for (g, name) in legend(hidden) {
                if g.bg == ORDER_BG || name.starts_with("blinking") {
                    continue;
                }
                if g.bg == ROCK_BAND || g.bg == DIRT_BAND {
                    let d = delta_e(OUTSIDE, g.bg);
                    assert!(
                        d >= DISTINCT_FROM_OUTSIDE,
                        "{name}: dE {d} from {OUTSIDE:?}"
                    );
                    continue;
                }
                assert!(
                    luma(OUTSIDE) >= luma(g.bg) + 50,
                    "{name}: {:?} against {OUTSIDE:?}",
                    g.bg
                );
            }
        }
    }

    /// WCAG 2 relative luminance of an sRGB colour.
    fn luminance(c: Rgb) -> f32 {
        let l = c.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
    }

    /// WCAG 2 contrast ratio of two sRGB colours (1 to 21).
    fn wcag(a: Rgb, b: Rgb) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// CIE76 colour difference of two sRGB colours (CIE L*a*b*, D65).
    fn delta_e(a: Rgb, b: Rgb) -> f32 {
        let lab = |c: Rgb| {
            let l = c.map(|v| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            let xyz = [
                (0.4124 * l[0] + 0.3576 * l[1] + 0.1805 * l[2]) / 0.95047,
                0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2],
                (0.0193 * l[0] + 0.1192 * l[1] + 0.9505 * l[2]) / 1.08883,
            ];
            let f = xyz.map(|t| {
                if t > 0.008856 {
                    t.cbrt()
                } else {
                    7.787 * t + 16.0 / 116.0
                }
            });
            [
                116.0 * f[1] - 16.0,
                500.0 * (f[0] - f[1]),
                200.0 * (f[1] - f[2]),
            ]
        };
        let (a, b) = (lab(a), lab(b));
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    /// A wall facing open space under cover (`Cell::indoor`) is a light band in its material's
    /// tint with a bold near-white `#`: the band 2.5 times (WCAG) the floor and the mass of its
    /// material at least, the `#` 4.5 times its band; the floor and the mass apart; no lighter under
    /// dug-out space just over it. A wall facing only the sky keeps the dark tint and plain `#`. A
    /// floor under cover keeps its fill, its dot discreet.
    #[test]
    fn indoor_walls_are_a_light_band_with_a_bold_hash() {
        let indoor = |kind| Cell {
            indoor: true,
            ..on(kind, 0, false)
        };
        for (kind, band, hash, mass) in [
            (BlockKind::Rock, ROCK_BAND, ROCK_HASH, ROCK_MASS),
            (BlockKind::Dirt, DIRT_BAND, DIRT_HASH, DIRT_MASS),
        ] {
            let g = glyph(indoor(kind));
            assert_eq!(
                (g.ch, g.fg, g.bg, g.bold),
                ('#', hash, band, true),
                "{kind:?}"
            );
            let floor = glyph(on(kind, 1, false)).bg;
            assert!(
                wcag(band, floor) >= 2.5,
                "{kind:?} band / floor {}",
                wcag(band, floor)
            );
            assert!(
                wcag(band, mass) >= 2.5,
                "{kind:?} band / mass {}",
                wcag(band, mass)
            );
            assert!(
                wcag(hash, band) >= 4.5,
                "{kind:?} # / band {}",
                wcag(hash, band)
            );
            assert!(
                delta_e(floor, mass) >= 5.0,
                "{kind:?} floor / mass {}",
                delta_e(floor, mass)
            );
            let under = glyph(Cell {
                open_above: true,
                ..indoor(kind)
            });
            assert_eq!(
                under.bg, band,
                "no lift under dug-out space: the # would wash out"
            );
            let lit = glyph(on(kind, 1, false));
            let dim = glyph(Cell {
                indoor: true,
                ..on(kind, 1, false)
            });
            assert_eq!((dim.ch, dim.bg), (lit.ch, lit.bg), "a floor under cover");
            assert_eq!(dim.fg, scale(lit.fg, FLOOR_DOT), "its dot discreet");
            let sky = glyph(on(kind, 0, false));
            assert_eq!((sky.bg, sky.bold), (wall_bg(kind), false));
        }
        assert_eq!(
            glyph(indoor(BlockKind::Grass)),
            glyph(indoor(BlockKind::Dirt)),
            "a grass block cut by the level is a dirt wall"
        );
    }

    /// A hill under the open sky beside a dug tunnel: the walls round the tunnel (under cover) are
    /// bands, the hill's face to the meadow (open to the sky) is not, nor the solid ground.
    #[test]
    fn walls_round_covered_open_space_are_indoor_and_a_hillside_face_is_not() {
        // Dirt up to y = 2 everywhere (the meadow stands on level 3); a hill x 4..8 up to y = 5;
        // a tunnel through it at level 3, z = 4, x 5..8.
        let mut w = World::new(Pos::new(8, 8, 8));
        for z in 0..8 {
            for x in 0..8 {
                let top = if x >= 4 { 5 } else { 2 };
                for y in 0..=top {
                    w.set(Pos::new(x, y, z), BlockKind::Dirt);
                }
            }
        }
        for x in 5..8 {
            w.set(Pos::new(x, 3, 4), BlockKind::Air);
        }
        let known = Known::all(w.size());
        let three = paint(&w, &known, false, 3, [], Area::whole(w.size()));
        let at = |x: i32, z: i32| three[(z * 8 + x) as usize];
        for (x, z) in [(6, 3), (6, 5), (5, 3)] {
            assert_eq!(
                (at(x, z).ch, at(x, z).bg, at(x, z).bold),
                ('#', DIRT_BAND, true),
                "the tunnel's wall at ({x}, {z})"
            );
        }
        for z in [0, 2, 6, 7] {
            assert_eq!(
                (at(4, z).ch, at(4, z).bg, at(4, z).bold),
                ('#', DIRT_WALL_BG, false),
                "the hill's face to the meadow at (4, {z})"
            );
        }
        assert_eq!(at(7, 0).bg, DIRT_MASS, "inside the hill");
        assert_eq!(at(1, 1).ch, '.', "the meadow's bare dirt");
        assert_eq!(at(1, 1).fg, DIRT, "under the sky, its dot whole");
        assert_eq!(at(6, 4).ch, '.', "the tunnel's floor");
        assert_eq!(
            at(6, 4).fg,
            scale(DIRT, FLOOR_DOT),
            "under cover, its dot discreet"
        );
    }

    /// A stone lying loose under cover is dim and small; a stack on the stockpile, a stone
    /// outdoors, a log and a ration keep their colour and size.
    #[test]
    fn a_loose_stone_is_small_and_dim_and_a_stack_whole() {
        let stone = |indoor, stockpile| Cell {
            thing: Some(Thing::Item(ItemKind::Stone)),
            stockpile,
            indoor,
            ..on(BlockKind::Rock, 1, false)
        };
        assert!(loose(stone(true, false)));
        assert!(!loose(stone(true, true)) && !loose(stone(false, false)));
        assert_eq!(glyph(stone(true, false)).fg, LOOSE_STONE);
        assert_eq!(glyph(stone(true, true)).fg, STONE, "stacked");
        assert_eq!(glyph(stone(false, false)).fg, STONE, "outdoors");
        assert!(luma(LOOSE_STONE) < luma(STONE));
        assert!(
            luma(LOOSE_STONE) > luma(scale(ROCK, FLOOR_FILL)) + 150,
            "still seen"
        );
        assert_eq!(item_size(ItemKind::Stone, true), LOOSE_SIZE);
        const { assert!(LOOSE_SIZE < 1.0) };
        for kind in ItemKind::ALL {
            assert_eq!(item_size(kind, false), 1.0);
            assert_eq!(lying_sign(kind, 0, false), item_sign(kind, 0));
            if kind != ItemKind::Stone {
                assert_eq!(item_size(kind, true), 1.0, "{kind:?}");
                assert_eq!(lying_sign(kind, 0, true), item_sign(kind, 0));
            }
        }
    }

    /// Rock up to y = 5, all known, one room dug at level 4 ((2..=4, 4, 3)): on level 4 its
    /// walls (the cells around it, the corners diagonal to it too) are `#`, the rock further out
    /// its tint alone, in a world that hides nothing as in one with caverns. On level 5, the top
    /// under the open sky, over the room: in a world that hides nothing no block has open space
    /// beside it on the level, so all of it is the tint alone; with caverns, every block touches
    /// the sky or the room, and is `#`.
    #[test]
    fn the_map_draws_rock_no_open_space_touches_without_its_sign() {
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
        let at = |cells: &[Glyph], x: i32, z: i32| cells[(z * 8 + x) as usize];
        let fill = ROCK_MASS;
        for hidden in [false, true] {
            let four = paint(&w, &known, hidden, 4, [], whole);
            assert_eq!(at(&four, 3, 3).ch, '.', "the room's floor");
            for (x, z) in [(1, 2), (5, 4), (3, 2), (3, 4)] {
                assert_eq!(
                    at(&four, x, z).ch,
                    '#',
                    "a wall round the room at ({x}, {z}), hidden {hidden}"
                );
            }
            for (x, z) in [(0, 0), (6, 3), (3, 5), (7, 7)] {
                let g = at(&four, x, z);
                assert_eq!((g.ch, g.bg), (' ', fill), "buried rock at ({x}, {z})");
            }
            let five = paint(&w, &known, hidden, 5, [], whole);
            for (x, z, what) in [
                (3, 3, "over the room"),
                (5, 4, "over the room's corner"),
                (6, 6, "under the open sky"),
            ] {
                let g = at(&five, x, z);
                if hidden {
                    assert_eq!(g.ch, '#', "{what}, with caverns: a face open");
                } else {
                    assert_eq!((g.ch, g.bg), (' ', fill), "{what}: nothing open beside it");
                }
            }
        }
        // Level 3, under the room: without caverns, solid ground with the room just over it, under
        // the rock (`open_above`), a lighter fill than the rest, still no sign and darker than a
        // wall's `#`; under the open sky (level 5 above) the fill stays plain. With caverns those
        // cells face the room, and are `#`.
        let under = scale(ROCK_MASS, BURIED_OPEN_ABOVE_LIFT);
        for hidden in [false, true] {
            let three = paint(&w, &known, hidden, 3, [], whole);
            for x in 2..=4 {
                let g = at(&three, x, 3);
                if hidden {
                    assert_eq!(g.ch, '#', "under the room at {x}, with caverns");
                } else {
                    assert_eq!((g.ch, g.bg), (' ', under), "under the room at {x}");
                }
            }
            if !hidden {
                for (x, z) in [(1, 3), (5, 3), (3, 2), (0, 0)] {
                    assert_eq!(
                        at(&three, x, z).bg,
                        fill,
                        "beside the room's column ({x}, {z})"
                    );
                }
            }
        }
        let sign = glyph(on(BlockKind::Rock, 0, false)).fg;
        assert!(luma(under) >= luma(fill) + 40 && luma(under) + 150 < luma(sign));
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
        let fill = scale(GRASS, FLOOR_FILL);
        assert!(dwarves.iter().all(|g| g.ch == '☺' && g.bg == fill));
        for (i, a) in dwarves.iter().enumerate() {
            assert!(dwarves[i + 1..].iter().all(|b| b.fg != a.fg), "distinct");
            assert!(*a.fg.iter().max().unwrap() >= 250, "bright");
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
        for grey in [STONE, LOOSE_STONE] {
            let (sat_max, sat_min) = (*grey.iter().max().unwrap(), *grey.iter().min().unwrap());
            assert!(sat_max - sat_min < 16, "a grey");
        }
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
    fn a_shared_cell_shows_every_dwarf_in_it_in_index_order() {
        let (a, b, c) = (Pos::new(1, 2, 3), Pos::new(4, 2, 3), Pos::new(7, 2, 7));
        let cells = |seen: &[(usize, Pos)]| shared_cells(seen.iter().copied());
        // Dwarf 0 alone; 1 and 2 share a cell: both show, 1 first.
        assert_eq!(
            cells(&[(0, a), (2, b), (1, b)]),
            BTreeMap::from([((1, 3), vec![(0, a)]), ((4, 3), vec![(1, b), (2, b)])])
        );
        assert_eq!(
            cells(&[(5, b), (3, b), (1, c)]),
            BTreeMap::from([((4, 3), vec![(3, b), (5, b)]), ((7, 7), vec![(1, c)])]),
            "whatever the order they come in"
        );
        assert_eq!(cells(&[]), BTreeMap::new());
    }

    /// An ordered cell is the orders' orange with no sign of its block (no wall's `#` to read as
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
    /// a tie), only from the level just above or below (`ORDER_REACH`). The hint is a tint of the
    /// cell's own fill, plainly weaker than an order on the level, and the hover names it.
    #[test]
    fn orders_one_level_off_tint_their_cell() {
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
        // On every background the map draws but the orders' own: more orange than the fill
        // (red over blue up), and far from the plain orange of an order on the level.
        for hidden in [false, true] {
            for (g, name) in legend(hidden) {
                if g.bg == ORDER_BG || name.starts_with("blinking") {
                    continue;
                }
                let t = off_level_tint(g.bg);
                let warm = |c: Rgb| i32::from(c[0]) - i32::from(c[2]);
                assert!(warm(t) >= warm(g.bg) + 40, "{name}: {t:?} on {:?}", g.bg);
                let far: i32 = (t.iter().zip(ORDER_BG))
                    .map(|(&a, b)| (i32::from(a) - i32::from(b)).pow(2))
                    .sum();
                // On a wall's light band the tint comes nearer the orange, but its `#` stays on it
                // (an order hides it), readable.
                if g.bg == ROCK_BAND || g.bg == DIRT_BAND {
                    assert!(far >= 45 * 45 && wcag(g.fg, t) >= 4.0, "{name}: {t:?}");
                    continue;
                }
                assert!(far >= 70 * 70 && luma(t) < luma(ORDER_BG), "{name}: {t:?}");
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
        let marked = |level| -> Vec<(usize, Rgb)> {
            let cells = paint(&w, &known, true, level, [], Area::whole(w.size()));
            (cells.iter().enumerate())
                .filter(|(_, g)| g.ch == '#' && ![ROCK_WALL_BG, ROCK_BAND].contains(&g.bg))
                .map(|(i, g)| (i, g.bg))
                .collect()
        };
        let lighter = scale(ROCK_WALL_BG, OPEN_ABOVE_LIFT);
        assert_eq!(marked(3), [(3 * 8 + 3, lighter)]);
        assert_eq!(marked(2), [(5 * 8 + 5, lighter)]);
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
        assert_eq!((up.ch, up.fg, up.bg), ('▲', yellow, OPEN_BG));
        assert_eq!((down.ch, down.fg, down.bg), ('▼', yellow, OPEN_BG));
        let ordered = preview(Cell {
            order: true,
            ..on(BlockKind::Rock, 0, false)
        });
        assert_eq!((ordered.ch, ordered.fg), ('▲', yellow));
    }

    #[test]
    fn a_stockpile_cell_keeps_its_floor_sign_on_a_quiet_fill_of_its_own() {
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
        let [r, _, b] = STOCKPILE_BG.map(u32::from);
        assert!(b < r + 20, "not blue");
        let brightest_fill = fills.map(luma).into_iter().max().unwrap();
        assert!(luma(STOCKPILE_BG) >= 2 * brightest_fill, "zone shows");
        assert!(luma(STOCKPILE_BG) < luma(ORDER_BG), "quieter than an order");
        let stacked = Cell {
            thing: Some(Thing::Item(ItemKind::Stone)),
            ..zoned
        };
        assert_eq!((glyph(stacked).ch, glyph(stacked).bg), ('▪', STOCKPILE_BG));
        let (digit, plate) = count_colors(glyph(stacked).fg);
        assert!(luma(digit) > luma(glyph(stacked).fg), "over its sign");
        assert!(luma(digit) > 2 * luma(STOCKPILE_BG) && luma(plate) < luma(digit) / 10);
        let ordered = Cell {
            order: true,
            ..zoned
        };
        assert_eq!(glyph(ordered).bg, ORDER_BG, "an order on its floor shows");
        let cells = [Pos::new(1, 3, 2), Pos::new(4, 2, 5)];
        assert_eq!(on_level(3, cells), BTreeSet::from([(1, 2)]));
    }

    #[test]
    fn the_legend_lists_each_sign_once() {
        let legend = legend(true);
        let chars: String = legend.iter().map(|(g, _)| g.ch).collect();
        assert_eq!(chars, "#□#..,▲▼.↕☺♣○♧•▪=%.  ♣ ↕");
        let names = |hidden| {
            super::legend(hidden)
                .into_iter()
                .map(|(_, n)| n)
                .collect::<Vec<_>>()
        };
        let buried = "solid rock, no open cell beside it (dirt: brown)";
        let swapped: Vec<_> = names(true)
            .into_iter()
            .filter(|&n| n != "unknown")
            .collect();
        let mut plain = names(false);
        assert_eq!(plain.iter().position(|&n| n == buried), Some(3));
        plain.retain(|&n| n != buried);
        assert_eq!(
            (plain, names(true).len()),
            (swapped, names(false).len()),
            "the unknown in place of the buried wall, one height either way"
        );
        let to_dig = legend.last().unwrap().0;
        assert_eq!(
            (to_dig.fg, to_dig.bg),
            (ORDER_FG, ORDER_BG),
            "a ladder to dig: an order"
        );
        let floor = legend
            .iter()
            .find(|(_, n)| *n == "dirt floor on this level")
            .unwrap()
            .0
            .fg;
        let lower = legend
            .iter()
            .find(|(_, n)| n.starts_with("lower"))
            .unwrap()
            .0
            .fg;
        assert!(luma(lower) < luma(floor), "same sign, darker");
        assert_eq!(
            legend
                .iter()
                .find(|(_, n)| n.starts_with("lower"))
                .unwrap()
                .0
                .bg,
            OPEN_BG,
            "no fill"
        );
        let [.., queued, tree, taken, _] = legend.as_slice() else {
            unreachable!("more than three signs")
        };
        assert_eq!(queued.0.bg, ORDER_BG);
        assert_eq!((tree.0.ch, tree.0.fg, tree.0.bg), ('♣', ORDER_FG, ORDER_BG));
        assert_eq!(
            taken.0.bg,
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
        let fill = scale(GRASS, FLOOR_FILL);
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
        for other in [STONE, DIRT, ORDER_BG, TREE, TRUNK] {
            assert!(apart(LOG, other) >= 60, "{LOG:?} too near {other:?}");
        }
        for bg in [
            fill,
            STOCKPILE_BG,
            scale(DIRT, FLOOR_FILL),
            scale(ROCK, FLOOR_FILL),
        ] {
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
        let fill = scale(GRASS, FLOOR_FILL);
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
        for other in [STONE, LOG, ORDER_BG, TREE, DIRT] {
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
            !shown_order(&w, 3, Pos::new(2, 1, 2)),
            "no tree: an open cell, seen from high above"
        );
        assert!(
            shown_order(&w, 1, Pos::new(2, 1, 2)),
            "a stone to be laid there"
        );
        assert!(
            shown_order(&w, 2, Pos::new(2, 1, 2)),
            "or in a hole of the floor"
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
                smooth: None,
            })
        };
        assert_eq!(ground(&w, &known, 2, 1, 1), at(BlockKind::Rock, 0, false));
        assert_eq!(ground(&w, &known, 4, 1, 1), at(BlockKind::Rock, 2, false));
        assert_eq!(ground(&w, &known, 1, 3, 3), at(BlockKind::Dirt, 0, true));
        assert_eq!(ground(&w, &known, 2, 3, 3), at(BlockKind::Dirt, 1, true));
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
            )[3 * 8 + 4]
                .ch,
            '#'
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
            )[3 * 8 + 4]
                .ch,
            '.'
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
                paint(w, &known, true, level, [], Area::whole(w.size()))[(z * 8 + x) as usize]
            };
            let base_glyph = at(&w, 2, base.x, base.z);
            assert_eq!(
                (base_glyph.ch, base_glyph.fg),
                ('♣', TREE),
                "its own level: as before"
            );
            let west = (base.x - 1, base.z);
            assert_eq!(at(&w, 2, west.0, west.1).ch, '.', "around it, the floor");
            for level in 3..=top {
                let g = at(&w, level, base.x, base.z);
                assert_eq!(
                    (g.ch, g.fg, g.bg),
                    ('○', TRUNK, OPEN_BG),
                    "h {h}, level {level}"
                );
                let leaf = at(&w, level, west.0, west.1);
                if level > top - CROWN_LEVELS {
                    assert_eq!(
                        (leaf.ch, leaf.fg, leaf.bg),
                        ('♧', LEAVES, OPEN_BG),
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
                at(&w, top, side.x, side.z).ch,
                '#',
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
                    assert!(
                        g.ch == '.',
                        "felled: gone on level {level} at {x} {z}, {g:?}"
                    );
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
            assert_eq!(lone[at(2 + dx, 3 + dz)].ch, '♧', "lone tree, {dx} {dz}");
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
            grove[at(3, 3)],
            glyph(on(BlockKind::Dirt, 3, false)),
            "inside the grove: the ground under it"
        );
        for (x, z) in [(1, 3), (3, 2), (3, 4), (5, 3), (1, 2), (5, 4)] {
            assert_eq!(grove[at(x, z)].ch, '♧', "the grove's rim, {x} {z}");
        }
    }

    /// Leaves recede: on the level itself (the brightest they get) they are dimmer than any sign
    /// of the level's own ground (floor, wall, ramp, of every material), a trunk, an item or a
    /// dwarf, and brighter than the lower ground they cover.
    #[test]
    fn leaves_are_dimmer_than_the_levels_own_signs() {
        let leaves = glyph(Cell {
            thing: Some(Thing::Leaves(0)),
            ..on(BlockKind::Grass, 2, false)
        });
        assert_eq!(leaves.ch, '♧');
        let kinds = [BlockKind::Rock, BlockKind::Dirt, BlockKind::Grass];
        let own = (kinds.iter())
            .flat_map(|&k| {
                [
                    on(k, 0, false),
                    on(k, 0, true),
                    on(k, 1, false),
                    on(k, 1, true),
                ]
            })
            .chain(
                [
                    Thing::Trunk(0),
                    Thing::Item(ItemKind::Stone),
                    Thing::Item(ItemKind::Log),
                ]
                .map(|t| Cell {
                    thing: Some(t),
                    ..on(BlockKind::Grass, 2, false)
                }),
            )
            .chain((0..DWARVES.len()).map(|i| Cell {
                thing: Some(Thing::Dwarf(i)),
                ..on(BlockKind::Grass, 1, false)
            }));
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
    /// whole map, a wall cell shows no sign exactly when `buried` says its block is buried; with
    /// caverns, none at the start.
    #[test]
    fn the_map_drops_the_sign_of_exactly_the_buried_walls() {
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
                for (i, (x, z)) in Area::whole(size).columns().enumerate() {
                    let p = Pos::new(x, level, z);
                    let g = ground(world, known, level, x, z);
                    let wall = g.is_some_and(|g| g.depth == 0 && !g.ramp && g.ladder.is_none());
                    let want = wall && buried(world, caverns, p);
                    seen += usize::from(want);
                    let blank = |g: Glyph| g.ch == ' ' && g.bg != UNKNOWN_BG;
                    assert_eq!(blank(whole[i]), want, "{p:?}, caverns {caverns}");
                    if tile.contains(x, z) {
                        let j = ((z - tile.z0) * tile.width() + x - tile.x0) as usize;
                        assert_eq!(part[j], whole[i], "{p:?} in a tile");
                    }
                }
            }
            // With caverns, every wall the colony knows at the start touches open space: the
            // map shows what it showed before buried walls lost their sign.
            assert_eq!(seen == 0, caverns, "caverns {caverns}: {seen} buried walls");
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
                         repaint, {} signs drawn",
                        start.elapsed() / rounds,
                        glyphs.iter().filter(|g| g.ch != ' ').count()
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
