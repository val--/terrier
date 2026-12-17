//! One horizontal level of the world seen from above as a Dwarf Fortress-style character map,
//! engine-free: what each cell shows, which block a click on it digs, what can be seen standing
//! where, and the glyph table that turns a cell into a character and two colours.
//!
//! Level `l` is what a dwarf standing at height `l` sees. A solid block at `l` is a wall cut by
//! the level. An open cell shows the first solid block below it: one level down, that is the
//! floor a dwarf on this level walks on; further down it is a drop, shown as that floor, darker the
//! deeper. A ramp is
//! not a wall: on the level it is a ramp going up, one level down a ramp going down.

use std::collections::{BTreeMap, BTreeSet};

use terrier_sim::{Activity, BlockKind, ItemKind, Known, ObjectKind, Pos, Sim, World};

/// Map units per cell.
pub const CELL_PX: usize = 8;

/// sRGB colour, 8 bits a channel.
pub type Rgb = [u8; 3];

const UNKNOWN_BG: Rgb = [0, 0, 0];
const OPEN_BG: Rgb = [16, 16, 16];
const ROCK: Rgb = [140, 140, 150];
const ROCK_WALL_BG: Rgb = [38, 38, 44];
const DIRT: Rgb = [140, 114, 90];
const DIRT_WALL_BG: Rgb = [40, 33, 27];
const GRASS: Rgb = [92, 160, 70];
const TREE: Rgb = [40, 215, 70];
/// A tree's top on the level above its own (`seen_object`). The 3D prop (props.gd `tree`, both
/// variants) stands 1.45 to 1.53 m tall from its floor, its crown 0.84 to 0.88 m across: it
/// reaches into the `TREE_TOP_LEVELS` level above its base, inside its own cell, so that level
/// shows `♧` on the tree's cell: an outline, so lighter than the `♣`, in a paler green, brighter
/// than the `♣` seen from further up, dimmed like anything lower. One shape for both props.
const TREE_TOP_LEVELS: i32 = 1;
const TREE_TOP: Rgb = [100, 205, 125];
const BOULDER: Rgb = [222, 222, 216];
/// A loose stone: a quiet grey, dimmer than the boulder.
const STONE: Rgb = [168, 165, 158];
/// A log: a warm wood brown, its own sign (`=`, a log lying), apart from the stone's grey `▪`,
/// the dirt's greyer brown and the orders' orange fill.
const LOG: Rgb = [214, 146, 80];
/// How much brighter than the floor a wall's and a ramp's glyph are.
const WALL_LIFT: f32 = 1.15;
const RAMP_LIFT: f32 = 1.08;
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
/// dwarves' blue; lighter than the floors' fills, so an empty zone shows, still a background.
const STOCKPILE_BG: Rgb = [94, 60, 110];
/// The stockpile tool's drag on the map, (fill, outline): laying out, the zone's mauve and a light
/// mauve edge; taking out (a drag from a stockpile cell), a dark veil and a grey mauve edge.
pub const AREA_ADD: [Rgb; 2] = [STOCKPILE_BG, [214, 160, 240]];
pub const AREA_REMOVE: [Rgb; 2] = [[8, 6, 10], [150, 132, 158]];
/// A dig tool's drag on the map: the queued orders' orange and a light orange edge.
pub const AREA_ORDER: [Rgb; 2] = [ORDER_BG, [255, 196, 120]];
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
/// One bright colour per dwarf, by index, repeating past the last.
const DWARVES: [Rgb; 6] = [
    [255, 80, 80],
    [80, 205, 255],
    [255, 110, 255],
    [255, 255, 255],
    [255, 232, 50],
    [150, 255, 150],
];

/// The block a cell shows: its material, how many levels below the shown level it is (0 a wall
/// or a ramp on the level, 1 the floor, more a drop) and whether it is a ramp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ground {
    pub kind: BlockKind,
    pub depth: i32,
    pub ramp: bool,
}

/// Something standing on the ground a cell shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    /// The dwarf's index, which picks his colour.
    Dwarf(usize),
    Object(ObjectKind),
    /// The top of a tree standing lower in this column (`seen_object`).
    TreeTop,
    /// Items lying there (the first kind, if several).
    Item(ItemKind),
}

/// Everything the glyph table reads for one cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// `None` when the colony does not know the block (or the column is open to the bottom).
    pub ground: Option<Ground>,
    pub thing: Option<Thing>,
    /// A queued order targets the block the cell shows, or the tree standing there (`shown_order`).
    pub order: bool,
    /// The cell is a stockpile cell on the shown level (`on_level`).
    pub stockpile: bool,
    /// A ramp tool's hover preview in this colour: the block the cell shows, turned into a ramp.
    pub preview: Option<Rgb>,
}

/// What a cell looks like: a character in `fg` on `bg`. A space draws nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Glyph {
    pub ch: char,
    pub fg: Rgb,
    pub bg: Rgb,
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
    let wall = ground.depth == 0 && !ground.ramp && cell.preview.is_none();
    let bg = if cell.order {
        ORDER_BG
    } else if cell.stockpile {
        STOCKPILE_BG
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
                Some(Thing::TreeTop) => ('♧', TREE_TOP),
                Some(Thing::Item(kind)) => item_sign(kind, below),
                _ => (ground_char(ground), ground_color(ground)),
            };
            (ch, if cell.order { ORDER_FG } else { fg })
        }
    };
    Glyph { ch, fg, bg }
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
    }
}

/// A stack's count colours, (digit, plate), from its items' sign colour `sign`.
pub fn count_colors(sign: Rgb) -> (Rgb, Rgb) {
    (scale(sign, COUNT_LIFT), COUNT_PLATE)
}

/// Ground a dwarf walks on at this level: the floor one level down, or a ramp on the level or
/// one level down.
fn walkable(g: Ground) -> bool {
    g.depth == 1 || (g.ramp && g.depth == 0)
}

/// `#` a wall, `▲` a ramp on the level, `▼` a ramp one level down, `.` or `,` (grass) the floor,
/// the same floor sign for ground further down (its colour says how far).
fn ground_char(g: Ground) -> char {
    match (g.depth, g.ramp) {
        (0, false) => '#',
        (0, true) => '▲',
        (1, true) => '▼',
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
    })
}

/// For something standing in cell `p` (a dwarf, tree or boulder), how many levels below `level`
/// it stands if a viewer on `level` can see it: 0 on the level itself, more when it stands on
/// the ground seen through an open cell. `None` above the level or under a wall or overhang.
/// Standing on a ramp, it stands in the ramp's own cell.
pub fn visible_depth(world: &World, level: i32, p: Pos) -> Option<i32> {
    let ground = if world.ramp(p).is_some() { p } else { p.down() };
    (p.y <= level && seen_block(world, level, p.x, p.z) == Some(ground)).then_some(level - p.y)
}

/// The one dwarf each map cell shows (one `☺` a cell), among the dwarves seen on the level, each
/// given as (index, cell, digging) in index order: the one digging, else the lowest index. A map
/// cell is a column (x, z). `(dwarf index, cell)`, by column.
pub fn shown_dwarves(seen: impl IntoIterator<Item = (usize, Pos, bool)>) -> Vec<(usize, Pos)> {
    let mut shown: BTreeMap<(i32, i32), (usize, Pos, bool)> = BTreeMap::new();
    for (i, p, digging) in seen {
        let slot = shown.entry((p.x, p.z)).or_insert((i, p, digging));
        if digging && !slot.2 {
            *slot = (i, p, digging);
        }
    }
    shown.into_values().map(|(i, p, _)| (i, p)).collect()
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

/// The glyph of every cell of `level` with what does not move (blocks, trees, boulders and the
/// stockpile's cells), row by row: x to the right, z downward. Orders, items, dwarves and the
/// hover are drawn over it.
pub fn paint(
    world: &World,
    known: &Known,
    level: i32,
    stockpile: impl IntoIterator<Item = Pos>,
) -> Vec<Glyph> {
    let size = world.size();
    let mut cells: Vec<Cell> = (0..size.z)
        .flat_map(|z| (0..size.x).map(move |x| (x, z)))
        .map(|(x, z)| Cell {
            ground: ground(world, known, level, x, z),
            ..Cell::default()
        })
        .collect();
    for (x, z) in on_level(level, stockpile) {
        cells[(z * size.x + x) as usize].stockpile = true;
    }
    for o in world.objects() {
        if let Some(below) = visible_depth(world, level, o.pos) {
            cells[(o.pos.z * size.x + o.pos.x) as usize].thing = Some(seen_object(o.kind, below));
        }
    }
    cells.into_iter().map(glyph).collect()
}

/// What a viewer sees of an object standing `below` levels under the shown one (`visible_depth`):
/// a tree's top on the `TREE_TOP_LEVELS` levels above its own, else the object. Only through
/// open air down to its floor, so never on a cell the level shows as its own (a wall, a ramp,
/// its floor, a stockpile cell); dwarves, items and orders are drawn over it each frame.
pub fn seen_object(kind: ObjectKind, below: i32) -> Thing {
    if kind == ObjectKind::Tree && (1..=TREE_TOP_LEVELS).contains(&below) {
        Thing::TreeTop
    } else {
        Thing::Object(kind)
    }
}

/// The map legend: each sign with its name, drawn by the glyph table.
pub fn legend() -> Vec<(Glyph, &'static str)> {
    let at = |kind, depth, ramp| Some(Ground { kind, depth, ramp });
    let cell = |ground, thing| Cell {
        ground,
        thing,
        ..Cell::default()
    };
    [
        (cell(at(BlockKind::Rock, 0, false), None), "rock wall"),
        (cell(at(BlockKind::Dirt, 0, false), None), "dirt wall"),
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
            cell(at(BlockKind::Grass, 2, false), Some(Thing::TreeTop)),
            "tree top: a tree's crown, one level above the tree",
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
            "stone (a small number: how many; small at a dwarf's side: carried)",
        ),
        (
            cell(
                at(BlockKind::Grass, 1, false),
                Some(Thing::Item(ItemKind::Log)),
            ),
            "log, from a felled tree (counted and carried as stones are)",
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
            ground: Some(Ground { kind, depth, ramp }),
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
    fn a_shared_cell_shows_the_digging_dwarf_else_the_lowest_index() {
        let (a, b, c) = (Pos::new(1, 2, 3), Pos::new(4, 2, 3), Pos::new(7, 2, 7));
        // Dwarf 0 alone; 1 and 2 share a cell, nobody digging: 1 shows.
        assert_eq!(
            shown_dwarves([(0, a, false), (1, b, false), (2, b, false)]),
            vec![(0, a), (1, b)]
        );
        // 2 digs there: 2 shows, whatever his index.
        assert_eq!(
            shown_dwarves([(0, b, false), (1, c, false), (2, b, true)]),
            vec![(2, b), (1, c)]
        );
        assert_eq!(
            shown_dwarves([(3, b, true), (5, b, false)]),
            vec![(3, b)],
            "the digger, listed first"
        );
        assert_eq!(shown_dwarves([]), vec![]);
    }

    #[test]
    fn a_queued_order_is_orange_under_the_glyph_of_its_target() {
        let order = |cell: Cell| {
            glyph(Cell {
                order: true,
                ..cell
            })
        };
        let wall = order(on(BlockKind::Rock, 0, false));
        let floor = order(on(BlockKind::Dirt, 1, false));
        assert_eq!((wall.ch, wall.fg, wall.bg), ('#', ORDER_FG, ORDER_BG));
        assert_eq!((floor.ch, floor.bg), ('.', ORDER_BG));
        let dwarf = order(Cell {
            thing: Some(Thing::Dwarf(1)),
            ..on(BlockKind::Dirt, 1, false)
        });
        assert_eq!((dwarf.ch, dwarf.fg, dwarf.bg), ('☺', DWARVES[1], ORDER_BG));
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
        let legend = legend();
        let chars: String = legend.iter().map(|(g, _)| g.ch).collect();
        assert_eq!(chars, "##..,▲▼.☺♣♧•▪=. #♣#");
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
        let [.., queued, tree, taken] = legend.as_slice() else {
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
        for other in [STONE, DIRT, ORDER_BG, TREE] {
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
            Some(&(ItemKind::Log, 2)),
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
        let at = |kind, depth, ramp| Some(Ground { kind, depth, ramp });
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
        assert_eq!(paint(sim.world(), sim.known(), 2, [])[3 * 8 + 4].ch, '#');
        sim.order_dig(target)
            .expect("a wall next to the dwarf can be dug");
        for _ in 0..500 {
            sim.tick();
        }
        let now = seen_block(sim.world(), 2, 4, 3).expect("the ground");
        assert_eq!(2 - now.y, 1, "the cell now shows floor");
        assert!(sim.world().is_standable(now.up()));
        assert_eq!(paint(sim.world(), sim.known(), 2, [])[3 * 8 + 4].ch, '.');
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

    /// A tree shows `♣` on its own level, its top `♧` one level up (where the 3D prop's crown
    /// reaches), and from higher up the `♣` dimmed like anything lower; terrain over it wins, and
    /// once felled it is gone from every level.
    #[test]
    fn a_tree_shows_its_top_one_level_above_it_and_terrain_wins() {
        // Dirt ground at y = 1; trees stand at y = 2. Over (5, 5) a rock block at y = 3.
        let mut w = world(&[(5, 3, 5)]);
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 1, z), BlockKind::Dirt);
            }
        }
        let known = Known::at_start(&w, &[]);
        let (open, roofed) = (Pos::new(2, 2, 2), Pos::new(5, 2, 5));
        w.add_object(ObjectKind::Tree, open);
        w.add_object(ObjectKind::Tree, roofed);
        let at = |w: &World, level, p: Pos| paint(w, &known, level, [])[(p.z * 8 + p.x) as usize];
        let base = at(&w, 2, open);
        assert_eq!((base.ch, base.fg), ('♣', TREE), "its own level: as before");
        assert_eq!(base.bg, scale(DIRT, FLOOR_FILL));
        let top = at(&w, 3, open);
        assert_eq!((top.ch, top.fg, top.bg), ('♧', TREE_TOP, OPEN_BG));
        let above = at(&w, 4, open);
        let seen = scale(TREE, thing_share(2, THING_FIRST, THING_MIN));
        assert_eq!((above.ch, above.fg), ('♣', seen), "seen from above");
        assert!(luma(TREE_TOP) > luma(seen) && TREE_TOP != TREE && TREE_TOP != GRASS);
        assert_eq!(at(&w, 3, roofed).ch, '#', "the block over it wins");
        assert_eq!(at(&w, 4, roofed), glyph(on(BlockKind::Rock, 1, false)));
        assert_eq!(at(&w, 2, roofed).ch, '♣', "under the roof, on its level");
        w.remove_object(open);
        for level in 2..8 {
            let g = at(&w, level, open);
            assert!(g.ch == '.', "felled: gone on level {level}, {g:?}");
        }
    }

    /// The tree top is only ever drawn over open air seen down to its tree: never on a wall, a
    /// ramp, the level's own floor or a stockpile cell; and a dwarf or an item, drawn over it each
    /// frame from their own `Cell`, is never a tree top.
    #[test]
    fn a_tree_top_never_takes_a_cell_the_level_shows_as_its_own() {
        let sim = Sim::new(42);
        let (w, known) = (sim.world(), sim.known());
        let mut tops = 0;
        for level in 0..w.size().y {
            for (i, g) in paint(w, known, level, []).into_iter().enumerate() {
                if g.ch == '♧' {
                    let (x, z) = (i as i32 % w.size().x, i as i32 / w.size().x);
                    let below = ground(w, known, level, x, z).expect("known ground");
                    assert!(
                        below.depth >= 2 && !below.ramp,
                        "{level} {x} {z}: {below:?}"
                    );
                    tops += 1;
                }
            }
        }
        assert!(tops > 0, "seed 42 has trees");
        let trees = (w.objects().iter()).filter(|o| o.kind == ObjectKind::Tree);
        assert!(tops <= trees.count(), "one level, one cell a tree");
        for thing in [Thing::Dwarf(0), Thing::Item(ItemKind::Stone)] {
            let c = Cell {
                thing: Some(thing),
                ..on(BlockKind::Grass, 2, false)
            };
            assert_ne!(glyph(c).ch, '♧');
        }
        assert_eq!(
            seen_object(ObjectKind::Boulder, 1),
            Thing::Object(ObjectKind::Boulder)
        );
    }

    /// Cost of a full map repaint's glyph table pass (on a level change or a dug block), in the
    /// build profile used:
    /// `cargo test --release -p terrier-gd map_paint_timing -- --ignored --nocapture`
    #[test]
    #[ignore = "timing, run on demand"]
    fn map_paint_timing() {
        let sim = Sim::new(42);
        let rounds = 200;
        let start = std::time::Instant::now();
        for level in 0..rounds {
            std::hint::black_box(paint(sim.world(), sim.known(), 4 + level % 12, []));
        }
        println!("{:?} per full map repaint", start.elapsed() / rounds as u32);
    }

    /// `map_paint_timing` against the world's size (`--world`), on the dwarves' level.
    #[test]
    #[ignore = "timing, run on demand"]
    fn world_size_map_paint_timing() {
        for side in [48, 96, 128, 192, 256] {
            let size = Pos::new(side, terrier_sim::worldgen::DEFAULT_SIZE.y, side);
            let sim = Sim::with_size(42, size, 3);
            let level = sim.dwarves()[0].pos.y;
            let rounds = 20;
            let start = std::time::Instant::now();
            for _ in 0..rounds {
                std::hint::black_box(paint(sim.world(), sim.known(), level, []));
            }
            println!(
                "{side} x {side}: {:?} per full map repaint",
                start.elapsed() / rounds
            );
        }
    }
}
