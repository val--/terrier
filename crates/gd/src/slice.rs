//! One horizontal level of the world seen from above as a Dwarf Fortress-style character map,
//! engine-free: what each cell shows, which block a click on it digs, what can be seen standing
//! where, and the glyph table that turns a cell into a character and two colours.
//!
//! Level `l` is what a dwarf standing at height `l` sees. A solid block at `l` is a wall cut by
//! the level. An open cell shows the first solid block below it: one level down, that is the
//! floor a dwarf on this level walks on; further down it is a drop, shown as that floor, darker the
//! deeper. A ramp is
//! not a wall: on the level it is a ramp going up, one level down a ramp going down.

use terrier_sim::{BlockKind, Known, ObjectKind, Pos, World};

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
const BOULDER: Rgb = [222, 222, 216];
/// How much brighter than the floor a wall's and a ramp's glyph are.
const WALL_LIFT: f32 = 1.15;
const RAMP_LIFT: f32 = 1.08;
/// A ramp down is seen over whole hillsides, so it is only a little brighter than the floor.
const RAMP_DOWN_LIFT: f32 = 1.03;
/// Ground seen below an open cell keeps this share of its colour per level past the first, and
/// never less than the floor share (so it never vanishes on the near-black background).
const GROUND_STEP: f32 = 0.8;
const GROUND_MIN: f32 = 0.35;
/// Queued orders: the only orange on the map.
const ORDER_BG: Rgb = [205, 100, 20];
const ORDER_FG: Rgb = [24, 10, 0];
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
}

/// Everything the glyph table reads for one cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    /// `None` when the colony does not know the block (or the column is open to the bottom).
    pub ground: Option<Ground>,
    pub thing: Option<Thing>,
    /// A queued order targets the block the cell shows.
    pub order: bool,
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
        return Glyph {
            ch: ' ',
            fg: UNKNOWN_BG,
            bg: UNKNOWN_BG,
        };
    };
    let wall = ground.depth == 0 && !ground.ramp && cell.preview.is_none();
    let bg = if cell.order {
        ORDER_BG
    } else if wall {
        wall_bg(ground.kind)
    } else {
        OPEN_BG
    };
    let (ch, fg) = match (cell.preview, cell.thing) {
        (Some(color), _) => (
            ground_char(Ground {
                ramp: true,
                ..ground
            }),
            color,
        ),
        (None, Some(Thing::Dwarf(i))) => ('☺', DWARVES[i % DWARVES.len()]),
        (None, thing) => {
            let (ch, fg) = match thing {
                Some(Thing::Object(ObjectKind::Tree)) => ('♣', dim(TREE, ground.depth)),
                Some(Thing::Object(ObjectKind::Boulder)) => ('•', dim(BOULDER, ground.depth)),
                _ => (ground_char(ground), ground_color(ground)),
            };
            (ch, if cell.order { ORDER_FG } else { fg })
        }
    };
    Glyph { ch, fg, bg }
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
    let base = match g.kind {
        BlockKind::Rock => ROCK,
        BlockKind::Grass if g.depth > 0 || g.ramp => GRASS,
        BlockKind::Grass | BlockKind::Dirt => DIRT,
        BlockKind::Air => unreachable!("air is never the ground a cell shows"),
    };
    let k = match (g.depth, g.ramp) {
        (0, false) => WALL_LIFT,
        (0, true) => RAMP_LIFT,
        (1, true) => RAMP_DOWN_LIFT,
        _ => 1.0,
    };
    scale(base, k * ground_share(g.depth))
}

/// Full colour on the level and one level down, then `GROUND_STEP` times less per level, down to
/// `GROUND_MIN`: 0.80, 0.64, 0.51, 0.41, then 0.35.
fn ground_share(depth: i32) -> f32 {
    GROUND_STEP.powi((depth - 1).max(0)).max(GROUND_MIN)
}

fn wall_bg(kind: BlockKind) -> Rgb {
    if kind == BlockKind::Rock {
        ROCK_WALL_BG
    } else {
        DIRT_WALL_BG
    }
}

/// Full colour on the level and one level down, then darker step by step.
fn dim(c: Rgb, depth: i32) -> Rgb {
    if depth <= 1 {
        c
    } else {
        scale(c, (0.58 - 0.1 * (depth - 2) as f32).max(0.3))
    }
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

/// The glyph of every cell of `level` with what does not move (blocks, trees and boulders), row
/// by row: x to the right, z downward. Orders, dwarves and the hover are drawn over it.
pub fn paint(world: &World, known: &Known, level: i32) -> Vec<Glyph> {
    let size = world.size();
    let mut cells: Vec<Cell> = (0..size.z)
        .flat_map(|z| (0..size.x).map(move |x| (x, z)))
        .map(|(x, z)| Cell {
            ground: ground(world, known, level, x, z),
            ..Cell::default()
        })
        .collect();
    for o in world.objects() {
        if visible_depth(world, level, o.pos).is_some() {
            cells[(o.pos.z * size.x + o.pos.x) as usize].thing = Some(Thing::Object(o.kind));
        }
    }
    cells.into_iter().map(glyph).collect()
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
        (cell(at(BlockKind::Rock, 1, false), None), "rock floor"),
        (cell(at(BlockKind::Dirt, 1, false), None), "dirt floor"),
        (cell(at(BlockKind::Grass, 1, false), None), "grass"),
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
            cell(
                at(BlockKind::Grass, 1, false),
                Some(Thing::Object(ObjectKind::Boulder)),
            ),
            "boulder",
        ),
        (cell(None, None), "unknown"),
        (
            Cell {
                order: true,
                ..cell(at(BlockKind::Rock, 0, false), None)
            },
            "order queued",
        ),
    ]
    .into_iter()
    .map(|(c, name)| (glyph(c), name))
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
        assert_eq!((rock.ch, rock.fg, rock.bg), ('.', ROCK, OPEN_BG));
        assert_eq!((dirt.ch, dirt.fg, dirt.bg), ('.', DIRT, OPEN_BG));
        assert_eq!((grass.ch, grass.fg, grass.bg), (',', GRASS, OPEN_BG));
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
    fn deeper_ground_shows_its_depth_darker_each_level_without_a_tint() {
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
        assert_eq!(two.fg, scale(DIRT, 0.8));
        assert_eq!(three.fg, scale(DIRT, 0.64));
        assert_eq!(nine.fg, scale(DIRT, GROUND_MIN), "darkest step is a floor");
        assert_eq!(nine.fg, glyph(on(BlockKind::Dirt, 20, false)).fg);
        assert!(luma(one.fg) > luma(two.fg) && luma(two.fg) > luma(three.fg));
        assert!(luma(deep.fg) > 0, "still readable far down");
        for g in [two, three, nine, deep] {
            assert_eq!(g.bg, OPEN_BG, "no blue (or other) tint for depth");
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
    fn ramps_are_triangles_slightly_brighter_than_the_floor() {
        let floor = glyph(on(BlockKind::Grass, 1, false));
        let up = glyph(on(BlockKind::Grass, 0, true));
        let down = glyph(on(BlockKind::Grass, 1, true));
        assert_eq!((up.ch, down.ch), ('▲', '▼'));
        assert!(luma(down.fg) < luma(up.fg), "a ramp down is the quieter");
        assert!(
            luma(down.fg) > luma(floor.fg),
            "but still not the floor's colour"
        );
        assert_eq!((up.bg, down.bg), (OPEN_BG, OPEN_BG), "a ramp is no wall");
        assert!(luma(up.fg) > luma(floor.fg));
        assert!(luma(up.fg) < luma(floor.fg) * 3 / 2, "quiet: {:?}", up.fg);
        let rock_up = glyph(on(BlockKind::Rock, 0, true));
        assert!(rock_up.fg[2] > rock_up.fg[1], "a rock ramp stays grey-blue");
        let rock_wall = glyph(on(BlockKind::Rock, 0, false));
        assert!(luma(rock_up.fg) < luma(rock_wall.fg), "quieter than a wall");
        for loud in [DWARVES[0], ORDER_BG] {
            assert_ne!(up.fg, loud);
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
        assert!(dwarves.iter().all(|g| g.ch == '☺' && g.bg == OPEN_BG));
        for (i, a) in dwarves.iter().enumerate() {
            assert!(dwarves[i + 1..].iter().all(|b| b.fg != a.fg), "distinct");
            assert!(*a.fg.iter().max().unwrap() >= 250, "bright");
        }
        assert_eq!(
            glyph(with(Thing::Dwarf(3), 4)).fg,
            dwarves[3].fg,
            "not dimmed when seen lower"
        );
        let tree = glyph(with(Thing::Object(ObjectKind::Tree), 1));
        let boulder = glyph(with(Thing::Object(ObjectKind::Boulder), 1));
        assert_eq!((tree.ch, tree.fg), ('♣', TREE));
        assert_eq!((boulder.ch, boulder.fg), ('•', BOULDER));
        let low = glyph(with(Thing::Object(ObjectKind::Tree), 3));
        assert!(
            luma(low.fg) < luma(TREE),
            "a lower tree is darker, like its ground"
        );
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
    fn the_legend_lists_each_sign_once() {
        let legend = legend();
        let chars: String = legend.iter().map(|(g, _)| g.ch).collect();
        assert_eq!(chars, "##..,▲▼.☺♣• #");
        let floor = legend
            .iter()
            .find(|(_, n)| *n == "dirt floor")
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
        assert_eq!(legend.last().unwrap().0.bg, ORDER_BG);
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
        assert_eq!(paint(sim.world(), sim.known(), 2)[3 * 8 + 4].ch, '#');
        sim.order_dig(target)
            .expect("a wall next to the dwarf can be dug");
        for _ in 0..500 {
            sim.tick();
        }
        let now = seen_block(sim.world(), 2, 4, 3).expect("the ground");
        assert_eq!(2 - now.y, 1, "the cell now shows floor");
        assert!(sim.world().is_standable(now.up()));
        assert_eq!(paint(sim.world(), sim.known(), 2)[3 * 8 + 4].ch, '.');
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
            std::hint::black_box(paint(sim.world(), sim.known(), 4 + level % 12));
        }
        println!("{:?} per full map repaint", start.elapsed() / rounds as u32);
    }
}
