//! The 2D view: one horizontal level of the world as a Dwarf Fortress-style character map. The
//! glyph table (`slice::glyph`) decides each cell's character and colours; this is its painter.
//! The terrain layer (blocks, trees, boulders, the stockpile's cells) is kept between frames, in
//! tiles (`tiles`): a tile is repainted only when a change of the blocks or the stockpile can show
//! in it, all of them when the level changes; queued orders, items, dwarves and the hover are
//! drawn over it every frame. Reads the shared `TerrierSim`, including the level it shows
//! (`TerrierSim.view_level`, shared with the 3D cutaway).
//! In the lively look (`lively`, on by default; F6 in main.gd) dwarves glide, hop and squash, dig
//! hits spark, a found cavern shows in a wave (lively.rs keeps that state), and bright things
//! glow: soft additive sprites on a canvas item over the map. In both looks a target a dwarf
//! has taken blinks (`slice::taken`, `lively::blink`). With `scanlines` (F7) a shader adds
//! scanlines and a vignette over the view. Off (the plain look), the map is drawn as before.
//! Node units: one cell is `CELL_PX` units, x to the right, z downward.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use godot::classes::canvas_item::TextureFilter;
use godot::classes::canvas_item_material::BlendMode;
use godot::classes::image::Format;
use godot::classes::rendering_server::CanvasItemTextureFilter;
use godot::classes::{
    CanvasItemMaterial, CanvasTexture, Font, FontVariation, INode2D, Image, ImageTexture, Node2D,
    RenderingServer, Shader, ShaderMaterial,
};
use godot::prelude::*;
use terrier_sim::{Activity, ItemKind, OrderKind, Pos, World};

use crate::blocked::Obstacle;
use crate::bridge::{TerrierSim, index_of};
use crate::lively::{
    self, Cover, DWARF_GLOW, DwarfNow, GLOW_RADIUS, HOVER_GLOW, Lively, ORDER_GLOW,
};
use crate::slice::{self, CELL_PX, Cell, Glyph, Rgb, Thing};
use crate::tiles::Area;
use crate::{dict, pick_cell, to_pos};

const CELL: f32 = CELL_PX as f32;
/// Glyph size in map units (a cell is `CELL` units square).
const FONT_SIZE: i32 = 8;
/// A stack's count, in cells from the cell's centre: its plate's corners (bottom right, beside
/// the item's sign and wholly inside the cell, so it belongs to no neighbour), its digit's centre
/// (a digit's ink sits a little above its glyph's centre) and scale.
const COUNT_PLATE: [Vector2; 2] = [Vector2::new(0.21, 0.09), Vector2::new(0.45, 0.45)];
const COUNT_AT: Vector2 = Vector2::new(0.33, 0.31);
const COUNT_SCALE: f32 = 0.36;
/// A stack's count shows from cells this many screen pixels wide: on smaller ones its digit is
/// illegible, and only the item's sign shows.
const COUNT_MIN_PX: f32 = 20.0;
/// The least size of a dwarf's glyph on screen, in pixels (the cell's size it is drawn for): at
/// smaller zooms he is drawn larger than his cell, in the bold font (`bold`), and two sharing a
/// cell further apart, so each stays a smiley of his own.
const DWARF_MIN_PX: f32 = 12.0;
/// How much bolder than the map's font an indoor wall's `#` is drawn (`slice::Glyph::bold`).
const WALL_EMBOLDEN: f32 = 0.5;
/// A ladder's level offset (`draw_offset`): larger than a count, light on a dark plate.
const OFFSET_SCALE: f32 = 0.5;
const OFFSET_INK: Rgb = [255, 236, 205];
const OFFSET_PLATE: Rgb = [22, 14, 8];
/// A label of several characters (`draw_label`): each this far left of the next, in cells.
const LABEL_ADVANCE: f32 = 0.2;
/// A drag's fill opacity on the map (its colours: `slice::AREA_ADD`, `AREA_REMOVE`, `AREA_ORDER`).
const AREA_ALPHA: f32 = 0.75;
/// The ladder tool armed (`TerrierSlice::set_ladder`): its column (x, z), the lowest and highest
/// ladder block it would have, and the level where it stops, if it does.
type LadderPreview = (i32, i32, i32, i32, Option<i32>);
/// The hovered ladder's outline on the map (`TerrierSlice::set_ladder_hover`).
const LADDER_HOVER: Color = Color::from_rgba(0.75, 0.84, 1.0, 1.0);
/// How far, in cells, outside the world's grey (`slice::OUTSIDE`) reaches past its edges: a pan
/// that far takes minutes of a held key at the widest zoom (map_camera.gd), so the window's
/// background never shows.
const OUTSIDE_REACH: f32 = 100_000.0;
/// A found cavern's cells flash this colour as its wave reaches them.
const WAVE_FLASH: Color = Color::from_rgba(1.0, 0.93, 0.75, 1.0);
/// Scanlines (one screen row in three darkened this much) and the vignette's darkest corner.
const CRT_SHADER: &str = "shader_type canvas_item;
uniform float scan = 0.22;
uniform float vignette = 0.5;
void fragment() {
\tfloat line = mod(floor(FRAGCOORD.y), 3.0) < 1.0 ? scan : 0.0;
\tfloat edge = smoothstep(0.3, 0.8, length((UV - 0.5) * vec2(1.0, 0.8))) * vignette;
\tCOLOR = vec4(0.0, 0.0, 0.0, 1.0 - (1.0 - line) * (1.0 - edge));
}
";

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct TerrierSlice {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    /// The map's monospace font (godot/fonts/, DejaVu Sans Mono).
    #[export]
    font: OnEditor<Gd<Font>>,
    /// The same font emboldened (`WALL_EMBOLDEN`), for an indoor wall's `#`.
    bold: Option<Gd<Font>>,
    /// The terrain layer: a canvas item drawn behind this node's own drawing, with the cells'
    /// backgrounds, and one child canvas item per tile with its glyphs.
    terrain: Rid,
    tile_items: Vec<Rid>,
    /// The tints of the orders given from the level just above or below (`slice::off_level_tint`):
    /// a child of the terrain layer under its tiles' glyphs, over the backgrounds, redrawn each
    /// frame with the orders.
    hints: Rid,
    /// The signs of the orders and the items that do not blink, over the tiles' glyphs; drawn again only when they change (`signs`, and the
    /// pixels a cell has on screen). `tints`: what `hints` shows.
    still: Rid,
    signs: (f32, Vec<Sign>),
    tints: Vec<((i32, i32), Rgb)>,
    /// The cells' backgrounds, one pixel per cell (`rgba`, row by row), drawn stretched without
    /// filtering.
    backgrounds: Option<Gd<CanvasTexture>>,
    rgba: Vec<u8>,
    /// The level the terrain layer shows, and the stamp (`TerrierSim::tile_stamps`) of each tile
    /// as painted.
    painted_level: Option<i32>,
    painted: Vec<u64>,
    /// The hovered cell, its colour, and whether a ramp tool previews its ramp there.
    highlight: Option<(Vector2i, Color, bool)>,
    /// A drag under way: the rectangle between two cells, and its (fill, edge) colours.
    area: Option<(Vector2i, Vector2i, [Rgb; 2])>,
    /// The cells of the blocks an area order leaves out (`set_blocked`), and the sign of what
    /// stands on each.
    blocked: Vec<(Vector2i, char)>,
    /// The ladder tool armed (`set_ladder`), and the blocks of the ladder under the cursor
    /// (`set_ladder_hover`).
    ladder: Option<LadderPreview>,
    ladder_hover: Vec<Pos>,
    /// The lively look (on by default) or the plain one; scanlines and vignette over the lively
    /// look (off by default).
    #[var]
    lively: bool,
    #[var]
    scanlines: bool,
    /// Whether each repaint is told on the console, for the benches and the shots: a line there can hold a player's frame up.
    #[var]
    tells: bool,
    /// Microseconds the last `draw` took, for the F3 readout.
    #[var]
    draw_usec: i64,
    /// Seconds of game time (stopped with `Engine.time_scale` 0) the taken targets' blink is at
    /// (`lively::blink`); the shots set it to catch a phase.
    #[var]
    blink_clock: f64,
    /// The lively look's effects, and the seconds of the frame they are drawn for.
    fx: Lively,
    dt: f32,
    /// Canvas items over the map: the glow (added light) and the scanlines; whether either holds
    /// anything; their material, the glow's sprite.
    glow: Rid,
    /// The glow of the orders, apart: they are many and stay put (`glowing`, where and in what colour).
    order_glow: Rid,
    glowing: Vec<(Vector2, Color, f32)>,
    crt: Rid,
    lit: bool,
    glow_material: Option<Gd<CanvasItemMaterial>>,
    crt_material: Option<Gd<ShaderMaterial>>,
    glow_sprite: Option<Gd<ImageTexture>>,
    /// Which cells of the painted level show known ground, and where a cavern was just found
    /// (x, z), for its wave at the next repaint.
    known_cells: Vec<bool>,
    cavern_at: Option<[i32; 2]>,
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for TerrierSlice {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            sim: OnEditor::default(),
            font: OnEditor::default(),
            bold: None,
            terrain: Rid::Invalid,
            tile_items: Vec::new(),
            hints: Rid::Invalid,
            still: Rid::Invalid,
            signs: Default::default(),
            tints: Vec::new(),
            backgrounds: None,
            rgba: Vec::new(),
            painted_level: None,
            painted: Vec::new(),
            highlight: None,
            area: None,
            blocked: Vec::new(),
            ladder: None,
            ladder_hover: Vec::new(),
            lively: true,
            scanlines: false,
            tells: false,
            draw_usec: 0,
            blink_clock: 0.0,
            fx: Lively::default(),
            dt: 0.0,
            glow: Rid::Invalid,
            order_glow: Rid::Invalid,
            glowing: Vec::new(),
            crt: Rid::Invalid,
            lit: false,
            glow_material: None,
            crt_material: None,
            glow_sprite: None,
            known_cells: Vec::new(),
            cavern_at: None,
            base,
        }
    }

    fn ready(&mut self) {
        let mut bold = FontVariation::new_gd();
        bold.set_base_font(&self.font.clone());
        bold.set_variation_embolden(WALL_EMBOLDEN);
        self.bold = Some(bold.upcast());
        let mut rs = RenderingServer::singleton();
        self.terrain = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.terrain, self.base().get_canvas_item());
        rs.canvas_item_set_draw_behind_parent(self.terrain, true);
        // Created before the tiles and sorted first: drawn over the backgrounds, under the signs.
        self.hints = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.hints, self.terrain);
        rs.canvas_item_set_draw_index(self.hints, -1);
        self.still = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.still, self.terrain);
        rs.canvas_item_set_draw_index(self.still, 1);

        // Over the map's own drawing: the glow, added, then the scanlines.
        let parent = self.base().get_canvas_item();
        let mut add = CanvasItemMaterial::new_gd();
        add.set_blend_mode(BlendMode::ADD);
        [self.glow, self.order_glow] = std::array::from_fn(|_| {
            let glow = rs.canvas_item_create();
            rs.canvas_item_set_parent(glow, parent);
            rs.canvas_item_set_z_index(glow, 1);
            rs.canvas_item_set_default_texture_filter(glow, CanvasItemTextureFilter::LINEAR);
            rs.canvas_item_set_material(glow, add.get_rid());
            glow
        });
        self.glow_material = Some(add);
        self.glow_sprite = ImageTexture::create_from_image(&glow_image());
        self.crt = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.crt, parent);
        rs.canvas_item_set_z_index(self.crt, 2);
        let mut shader = Shader::new_gd();
        shader.set_code(CRT_SHADER);
        let mut crt = ShaderMaterial::new_gd();
        crt.set_shader(&shader);
        rs.canvas_item_set_material(self.crt, crt.get_rid());
        self.crt_material = Some(crt);
    }

    fn process(&mut self, delta: f64) {
        self.dt = delta as f32;
        self.blink_clock += delta;
        // Dwarves and orders change every tick; the terrain layer is kept.
        if self.base().is_visible_in_tree() {
            self.base_mut().queue_redraw();
        }
    }

    fn draw(&mut self) {
        let start = Instant::now();
        self.repaint_if_stale();
        let sim = self.sim.clone();
        let bridge = sim.bind();
        let map = self.shown(&bridge);
        let size = map.world().size();
        let edge = Rect2::new(
            Vector2::ZERO,
            Vector2::new(size.x as f32 * CELL, size.z as f32 * CELL),
        );
        self.base_mut()
            .draw_rect_ex(edge.grow(1.0), Color::from_rgba(0.3, 0.3, 0.34, 1.0))
            .filled(false)
            .width(1.0)
            .done();
        self.draw_orders_and_items(&map);
        let mut glows = Vec::new();
        if self.lively {
            self.draw_lively_dwarves(&map, &mut glows);
        } else {
            map.draw_plain_dwarves();
        }
        self.draw_area(&map);
        self.draw_ladders(&map);
        self.draw_highlight(&map, &mut glows);
        let mut glowing = Vec::new();
        if self.lively {
            for &(x, z) in &map.orders {
                let order = color(slice::glyph(map.cell(x, z, None, true)).bg);
                glowing.push((cell_rect(x, z).center(), order, ORDER_GLOW));
            }
        } else {
            self.fx.clear();
        }
        drop(map);
        drop(bridge);
        if glowing != self.glowing {
            self.add_glows(self.order_glow, &glowing);
            self.glowing = glowing;
        }
        self.light(&glows);
        self.draw_usec = start.elapsed().as_micros() as i64;
    }
}

/// What is drawn on a cell for an order or the items there: its sign, `size` of a whole one, and how many lie there, in the colour of theirs.
#[derive(Clone, Copy, PartialEq)]
struct Sign {
    at: (i32, i32),
    sign: Option<(Glyph, f32)>,
    count: Option<(u32, Rgb)>,
}

/// The cells from `low` to `high` that may be on screen: nothing is drawn for the orders and the items of the others.
#[derive(Clone, Copy)]
struct Near {
    low: [i32; 2],
    high: [i32; 2],
}

/// By how many cells `Near` moves, and how far past the view it goes at least: a glow reaches out of its cell.
const NEAR_STEP: f32 = 16.0;
const NEAR_MARGIN: f32 = 4.0;

impl Near {
    /// The view from `min` to `max`, in cells.
    fn of(min: Vector2, max: Vector2) -> Self {
        let low = |v: f32| (((v - NEAR_MARGIN) / NEAR_STEP).floor() * NEAR_STEP) as i32;
        let high = |v: f32| (((v + NEAR_MARGIN) / NEAR_STEP).ceil() * NEAR_STEP) as i32;
        Self {
            low: [low(min.x), low(min.y)],
            high: [high(max.x), high(max.y)],
        }
    }

    fn has(&self, x: i32, z: i32) -> bool {
        (self.low[0]..=self.high[0]).contains(&x) && (self.low[1]..=self.high[1]).contains(&z)
    }
}

/// The map as it is drawn in a frame: what is shown, and what its signs are drawn with.
struct Shown<'a> {
    bridge: &'a TerrierSim,
    level: i32,
    item: Rid,
    font: Gd<Font>,
    bold: Gd<Font>,
    origin: Vector2,
    /// A cell's size on screen, in pixels.
    cell_px: f32,
    near: Near,
    /// The stockpile's cells on the level.
    zoned: BTreeSet<(i32, i32)>,
    /// The cells of the orders shown, in `near`, in the order given, and the same to look one up.
    orders: Vec<(i32, i32)>,
    ordered: BTreeSet<(i32, i32)>,
}

impl Shown<'_> {
    fn world(&self) -> &World {
        self.bridge.sim().world()
    }

    fn cell(&self, x: i32, z: i32, thing: Option<Thing>, order: bool) -> Cell {
        let (world, known) = (self.world(), self.bridge.sim().known());
        Cell {
            ground: slice::ground(world, known, self.level, x, z),
            thing,
            order,
            stockpile: self.zoned.contains(&(x, z)),
            indoor: slice::under_cover(world, self.level, x, z),
            ..Cell::default()
        }
    }

    /// The dug ladder a dwarf on a cell stands on: he hides its sign, as he does a ramp's or an
    /// item's, and his cell keeps its fill, the ladder's grey-blue.
    fn ladder_under(&self, p: Pos) -> Option<Glyph> {
        if self.ordered.contains(&(p.x, p.z)) {
            return None;
        }
        let known = self.bridge.sim().known();
        slice::ladder_glyph(slice::ground(self.world(), known, self.level, p.x, p.z))
    }

    /// Every dwarf seen, his `☺` in his cell, on its fill (a ladder's grey-blue on a ladder);
    /// two or more in a cell side by side (`lively::shared_layout`). Never smaller on screen than
    /// `DWARF_MIN_PX` (`min_scale`).
    fn draw_plain_dwarves(&self) {
        let map = self;
        let (bridge, world, level) = (map.bridge, map.world(), map.level);
        let mut rs = RenderingServer::singleton();
        let seen = (bridge.sim().dwarves().iter().enumerate())
            .filter(|(_, d)| slice::visible_depth(world, level, d.pos).is_some())
            .map(|(i, d)| (i, d.pos));
        for ((x, z), group) in slice::shared_cells(seen) {
            let p = group[0].1;
            let ladder = map.ladder_under(p);
            let fill = slice::glyph(map.cell(
                x,
                z,
                Some(Thing::Dwarf(group[0].0)),
                map.ordered.contains(&(x, z)),
            ));
            rs.canvas_item_add_rect(
                map.item,
                cell_rect(x, z),
                color(ladder.map_or(fill.bg, |s| s.bg)),
            );
            let n = group.len();
            for (k, &(i, p)) in group.iter().enumerate() {
                let g = slice::glyph(map.cell(
                    x,
                    z,
                    Some(Thing::Dwarf(i)),
                    map.ordered.contains(&(x, z)),
                ));
                let below = slice::visible_depth(world, level, p).unwrap_or(0);
                let ([dx, dz], share) = lively::shared_layout(n, k);
                let mut size = share * slice::dwarf_size(below);
                let m = min_scale(map.cell_px, size);
                size *= m;
                let centre = cell_rect(x, z).center() + Vector2::new(dx, dz) * m;
                let xf = Transform2D::from_angle_scale_skew_origin(
                    0.0,
                    Vector2::splat(size),
                    0.0,
                    centre,
                );
                let face = if m > 1.0 { &map.bold } else { &map.font };
                draw_glyph_xf(&mut rs, map.item, face, map.origin, g.ch, xf, color(g.fg));
                if let Some(kind) = bridge.sim().dwarves()[i].carrying() {
                    draw_carried(
                        &mut rs, map.item, &map.font, map.origin, kind, below, centre, size, 1.0,
                    );
                }
                if slice::asleep(&bridge.sim().dwarves()[i]) {
                    draw_sleep_z(&mut rs, map.item, &map.font, map.origin, centre, size, 1.0);
                }
            }
        }
    }
}

impl TerrierSlice {
    fn shown<'a>(&self, bridge: &'a TerrierSim) -> Shown<'a> {
        let level = bridge.view_level();
        let near = self.near();
        let orders: Vec<(i32, i32)> = bridge
            .sim()
            .designations()
            .filter(|&(p, _)| near.has(p.x, p.z))
            .filter(|&(p, _)| slice::shown_order(bridge.sim().world(), level, p))
            .map(|(p, _)| (p.x, p.z))
            .collect();
        let font = self.font.clone();
        Shown {
            bridge,
            level,
            item: self.base().get_canvas_item(),
            bold: self.bold.clone().unwrap_or_else(|| font.clone()),
            origin: glyph_origin(&font),
            font,
            cell_px: self.cell_px(),
            near,
            zoned: slice::on_level(level, bridge.sim().stockpile().map(|(c, _)| c)),
            ordered: orders.iter().copied().collect(),
            orders,
        }
    }

    /// The orders and the items on the ground, and the tint of the orders just off the level.
    fn draw_orders_and_items(&mut self, map: &Shown) {
        let (bridge, world, level) = (map.bridge, map.world(), map.level);
        let mut rs = RenderingServer::singleton();
        // Trees to fell: their sign on this level (`♣` on its own, the trunk above) stays on the
        // order's orange.
        let felling: BTreeMap<(i32, i32), Thing> = (bridge.sim().tasks().iter())
            .filter(|t| {
                t.kind == OrderKind::Fell && map.ordered.contains(&(t.target.x, t.target.z))
            })
            .map(|t| ((t.target.x, t.target.z), slice::tree_sign(t.target, level)))
            .collect();
        // Items on the ground (loose or stacked), an order's orange under them: over the terrain,
        // under the dwarves. With more than one there, how many, small in the cell's bottom right
        // corner.
        // A target a dwarf has taken blinks (the queued block, the stone he fetches): drawn here
        // each frame, apart from those that stay as they are (`still`).
        let lie = (bridge.sim().items_on_ground()).filter(|(p, ..)| map.near.has(p.x, p.z));
        let items = slice::shown_items(world, level, lie);
        let lying = |x, z| items.get(&(x, z)).map(|&(kind, _)| Thing::Item(kind));
        let taken = slice::taken(bridge.sim(), level);
        let k = lively::blink(self.blink_clock, self.lively);
        let look = |c: Cell, x, z| {
            if taken.contains(&(x, z)) {
                slice::blink(c, k)
            } else {
                slice::glyph(c)
            }
        };
        // A ladder still to dig shows, on each level it will link, the sign it will have there
        // once dug, as a queued order (`slice::queued_ladder_sign`).
        let ladder_columns: BTreeSet<(i32, i32)> = (bridge.sim().tasks().iter())
            .filter(|t| t.kind.is_ladder())
            .map(|t| (t.target.x, t.target.z))
            .collect();
        // A stone lying loose under cover is drawn small (`slice::item_size`), a stack whole.
        let size_at = |x, z| {
            (items.get(&(x, z))).map_or(1.0, |&(kind, _)| {
                slice::item_size(kind, slice::loose(map.cell(x, z, None, false)))
            })
        };
        let mut still = Vec::new();
        let mut show = |sign: Sign| {
            if taken.contains(&sign.at) {
                draw_sign(&mut rs, map.item, map, sign);
            } else {
                still.push(sign);
            }
        };
        for &(x, z) in &map.orders {
            let tree = felling.get(&(x, z)).copied();
            let mut g = look(map.cell(x, z, lying(x, z).or(tree), true), x, z);
            let mut size = size_at(x, z);
            if ladder_columns.contains(&(x, z))
                && let Some(s) = slice::queued_ladder_sign(bridge.sim(), level, x, z)
            {
                g.ch = s.ch;
                size = 1.0;
            }
            show(Sign {
                at: (x, z),
                sign: Some((g, size)),
                count: None,
            });
        }
        for (&(x, z), &(kind, n)) in &items {
            let on_order = map.ordered.contains(&(x, z));
            let g = look(map.cell(x, z, Some(Thing::Item(kind)), on_order), x, z);
            show(Sign {
                at: (x, z),
                sign: (!on_order).then(|| (g, size_at(x, z))),
                count: (n > 1 && map.cell_px >= COUNT_MIN_PX).then_some((n, g.fg)),
            });
        }
        let still = (map.cell_px, still); // the glyphs are drawn for that size
        if still != self.signs {
            rs.canvas_item_clear(self.still);
            for &sign in &still.1 {
                draw_sign(&mut rs, self.still, map, sign);
            }
            self.signs = still;
        }
        // Orders given from the level just above or below: their cell's own fill tinted orange,
        // under its sign (`hints`, in the terrain layer), so the ground's sign and whatever stands
        // there stay on top; the hover names them (`pick`).
        let tasks = (bridge.sim().tasks().iter())
            .map(|t| (t.target, t.kind))
            .filter(|(p, _)| map.near.has(p.x, p.z));
        let mut tints = Vec::new();
        for (x, z) in slice::off_level_orders(level, tasks, &map.orders).into_keys() {
            let at = (z * world.size().x + x) as usize * 4;
            let Some(&[r, g, b, _]) = self.rgba.get(at..at + 4) else {
                continue;
            };
            tints.push(((x, z), slice::off_level_tint([r, g, b])));
        }
        if tints != self.tints {
            rs.canvas_item_clear(self.hints);
            for &((x, z), tint) in &tints {
                rs.canvas_item_add_rect(self.hints, cell_rect(x, z), color(tint));
            }
            self.tints = tints;
        }
    }

    /// A drag's rectangle, and the blocks it leaves out.
    fn draw_area(&mut self, map: &Shown) {
        let mut rs = RenderingServer::singleton();
        if let Some((a, b, [fill, edge])) = self.area {
            let r =
                cell_rect(a.x.min(b.x), a.y.min(b.y)).merge(cell_rect(a.x.max(b.x), a.y.max(b.y)));
            let mut canvas = self.base_mut();
            canvas.draw_rect(r, color(fill).with_alpha(AREA_ALPHA));
            canvas
                .draw_rect_ex(r, color(edge))
                .filled(false)
                .width(1.0)
                .done();
        }
        for &(at, ch) in &self.blocked {
            let [bg, fg] = slice::AREA_BLOCKED;
            rs.canvas_item_add_rect(map.item, cell_rect(at.x, at.y), color(bg));
            let g = Glyph {
                ch,
                fg,
                bg,
                bold: false,
            };
            draw_glyph(map.item, &map.font, map.origin, at.x, at.y, g);
        }
    }

    /// The ladder tool's ladder, and the one under the cursor.
    fn draw_ladders(&mut self, map: &Shown) {
        let level = map.level;
        let mut rs = RenderingServer::singleton();
        if let Some((x, z, low, high, stop)) = self.ladder {
            // The ladder tool armed: on each level, the sign the ladder will have there on the
            // orders' orange (its nearest level's, with how far, off its levels); a level where it
            // stops, veiled with a cross.
            if low <= high {
                let y = level.clamp(low, high + 1);
                let g = slice::order_sign(slice::ladder_level_sign(low, high, y));
                let fill = slice::AREA_ORDER[0];
                rs.canvas_item_add_rect(
                    map.item,
                    cell_rect(x, z),
                    color(fill).with_alpha(AREA_ALPHA),
                );
                draw_glyph(map.item, &map.font, map.origin, x, z, g);
                draw_offset(&mut rs, map.item, &map.font, map.origin, (x, z), y - level);
            }
            if stop.is_some_and(|s| (low > high || s < low || s > high + 1) && s == level) {
                let [veil, rim] = slice::AREA_REMOVE;
                rs.canvas_item_add_rect(
                    map.item,
                    cell_rect(x, z),
                    color(veil).with_alpha(AREA_ALPHA),
                );
                let cross = Glyph {
                    ch: '×',
                    fg: rim,
                    bg: veil,
                    bold: false,
                };
                draw_glyph(map.item, &map.font, map.origin, x, z, cross);
            }
        }
        // The ladder under the cursor (one column, lowest block first): outlined, with how far
        // its nearest linked level is when not this one.
        if let (Some(&low), Some(&high)) = (self.ladder_hover.first(), self.ladder_hover.last()) {
            let r = cell_rect(low.x, low.z);
            self.base_mut()
                .draw_rect_ex(r.grow(-0.5), LADDER_HOVER)
                .filled(false)
                .width(1.0)
                .done();
            let offset = slice::ladder_offset_from(low.y, high.y, level);
            draw_offset(
                &mut rs,
                map.item,
                &map.font,
                map.origin,
                (low.x, low.z),
                offset,
            );
        }
    }

    /// The highlighted cell, its ramp too; its glow goes to `glows` in the lively look.
    fn draw_highlight(&mut self, map: &Shown, glows: &mut Vec<(Vector2, Color, f32)>) {
        let Some((at, tint, preview)) = self.highlight else {
            return;
        };
        let mut rs = RenderingServer::singleton();
        // A ramp preview: the cell's background, the highlight, then the ramp glyph on top.
        let ramp = preview.then(|| {
            slice::glyph(Cell {
                preview: Some(rgb8(tint)),
                ..map.cell(at.x, at.y, None, map.ordered.contains(&(at.x, at.y)))
            })
        });
        let r = cell_rect(at.x, at.y);
        if let Some(g) = ramp {
            rs.canvas_item_add_rect(map.item, r, color(g.bg));
        }
        let mut canvas = self.base_mut();
        canvas.draw_rect(r, tint);
        canvas
            .draw_rect_ex(r, tint.with_alpha(1.0))
            .filled(false)
            .width(1.0)
            .done();
        drop(canvas);
        if let Some(g) = ramp {
            draw_glyph(map.item, &map.font, map.origin, at.x, at.y, g);
        }
        if self.lively {
            glows.push((cell_rect(at.x, at.y).center(), tint, HOVER_GLOW));
        }
    }
}

impl Drop for TerrierSlice {
    fn drop(&mut self) {
        for &rid in self
            .tile_items
            .iter()
            .chain(&[self.hints, self.still, self.terrain])
            .chain(&[self.glow, self.order_glow, self.crt])
        {
            if rid.is_valid() {
                RenderingServer::singleton().free_rid(rid);
            }
        }
    }
}

#[godot_api]
impl TerrierSlice {
    /// Map units per cell.
    #[func]
    fn cell_size() -> f32 {
        CELL
    }

    /// The cell under a point in this node's coordinates and what the current tool would do
    /// there: `{hit, cell: Vector2i, block: Vector3i, kind, ramp, order_rise, depth, dig_error,
    /// waits, off_order}`.
    /// The block is the one a click there orders on: the cell's wall, else the block below it.
    /// `depth` is how many levels below the shown level the block is: 0 a wall (or a ramp on the
    /// level), 1 the floor, more a drop. `ramp`, `order_rise`, `dig_error` and `waits` as in
    /// `TerrierView.pick`. `off_order`: the order the cell's orange tint stands for, given from the
    /// level just above or below ("dig ordered 1 level below", `slice::off_level_text`), "" for none.
    #[func]
    fn pick(&mut self, local: Vector2) -> VarDictionary {
        let at = local / CELL;
        let cell = Vector2i::new(at.x.floor() as i32, at.y.floor() as i32);
        let mut bridge = self.sim.bind_mut();
        pick_cell(&mut bridge, cell)
    }

    /// Highlights a cell in `color`, or nothing when `on` is false. When `rise` (a pick's
    /// `order_rise`) is not zero, a ramp tool's order there would carve a ramp: the cell shows
    /// it, `▲` or `▼` in `color`.
    #[func]
    fn set_highlight(&mut self, on: bool, cell: Vector2i, color: Color, rise: Vector3i) {
        self.highlight = on.then_some((cell, color, rise != Vector3i::ZERO));
    }

    /// A drag: the rectangle from cell `from` to cell `to`, or nothing when `on` is false. `look`
    /// is what it does: "add" lays stockpile cells out, "remove" takes them out, "orders" gives a
    /// dig tool's orders, "nothing" gives none (a dig tool's over nothing its order would take:
    /// veiled as "remove").
    #[func]
    fn set_area(&mut self, on: bool, from: Vector2i, to: Vector2i, look: GString) {
        let colours = match look.to_string().as_str() {
            "add" => slice::AREA_ADD,
            "remove" | "nothing" => slice::AREA_REMOVE,
            "orders" => slice::AREA_ORDER,
            other => {
                godot_error!("no area look '{other}': add, remove, orders or nothing");
                self.area = None;
                return;
            }
        };
        self.area = on.then_some((from, to, colours));
    }

    /// The blocks an area order leaves out because something stands on them (`TerrierSim::check_area`
    /// `blocked`): red cells with the thing's sign, over the drag's rectangle.
    #[func]
    fn set_blocked(&mut self, marks: Array<VarDictionary>) {
        self.blocked = (marks.iter_shared())
            .filter_map(|m| {
                let block = m.get("block")?.to::<Vector3i>();
                let what = m.get("what")?.to::<GString>().to_string();
                let thing = Obstacle::ALL.into_iter().find(|o| o.name() == what)?;
                Some((Vector2i::new(block.x, block.z), thing.sign()))
            })
            .collect();
    }

    /// The ladder sign the map shows on column `cell` of the shown level: a dug ladder's, or a
    /// ladder's still to dig where the cell shows its queued order (`slice::queued_ladder_sign`);
    /// "" for none (for the shots).
    #[func]
    fn ladder_sign(&self, cell: Vector2i) -> GString {
        let bridge = self.sim.bind();
        let (sim, level) = (bridge.sim(), bridge.view_level());
        let (world, (x, z)) = (sim.world(), (cell.x, cell.y));
        let ordered = (sim.designations())
            .any(|(p, _)| (p.x, p.z) == (x, z) && slice::shown_order(world, level, p));
        let sign = if ordered {
            slice::queued_ladder_sign(sim, level, x, z)
        } else {
            slice::ladder_glyph(slice::ground(world, sim.known(), level, x, z))
        };
        sign.map_or_else(GString::new, |g| GString::from(&g.ch.to_string()))
    }

    /// The cells of the shown level, row by row (x to the right, z downward), for the shots:
    /// `{signs: PackedInt32Array, fg: PackedColorArray, bg: PackedColorArray, full:
    /// PackedByteArray}`, each cell's sign (a character code) and its colours as the terrain layer
    /// paints it (`slice::paint`, no order, item or dwarf over it) and 1 when the block at the
    /// level is a full cube (`World::is_full`).
    #[func]
    fn level_cells(&self) -> VarDictionary {
        let bridge = self.sim.bind();
        let (sim, level) = (bridge.sim(), bridge.view_level());
        let world = sim.world();
        let area = Area::whole(world.size());
        let stockpile = sim.stockpile().map(|(c, _)| c);
        let glyphs = slice::paint(world, sim.known(), bridge.caverns(), level, stockpile, area);
        let signs: PackedInt32Array = glyphs.iter().map(|g| g.ch as i32).collect();
        let fg: PackedColorArray = glyphs.iter().map(|g| color(g.fg)).collect();
        let bg: PackedColorArray = glyphs.iter().map(|g| color(g.bg)).collect();
        let full: PackedByteArray = (area.columns())
            .map(|(x, z)| u8::from(world.is_full(Pos::new(x, level, z))))
            .collect();
        dict(&[
            ("signs", signs.to_variant()),
            ("fg", fg.to_variant()),
            ("bg", bg.to_variant()),
            ("full", full.to_variant()),
        ])
    }

    /// The ladder tool armed on the map cell `cell` (`TerrierSim.check_ladder`'s `ladder`), or
    /// nothing when `on` is false: on each level, the sign the ladder will have there.
    #[func]
    fn set_ladder(&mut self, on: bool, cell: Vector3i, ladder: VarDictionary) {
        let get = |key: &str| ladder.get(key).and_then(|v| v.try_to::<i32>().ok());
        let stop = ladder.get("stop").and_then(|v| v.try_to::<Vector3i>().ok());
        self.ladder = on.then(|| {
            (
                cell.x,
                cell.z,
                get("low").unwrap_or(1),
                get("high").unwrap_or(0),
                stop.map(|p| p.y),
            )
        });
    }

    /// Outlines the ladder whose blocks are `cells` (a pick's `ladder_cells`, one column, lowest
    /// first); none when empty.
    #[func]
    fn set_ladder_hover(&mut self, cells: Array<Vector3i>) {
        self.ladder_hover = (cells.iter_shared()).map(to_pos).collect();
    }

    /// A dig hit the map shows (dig_feel.gd): in the lively look, dwarf `dwarf` jolts and sparks
    /// fly from `target`'s cell; on the breaking hit (`broke`) dust puffs. `color`: the block's.
    #[func]
    fn dig_ack(&mut self, dwarf: i64, target: Vector3i, broke: bool, color: Color) {
        if !self.lively {
            return;
        }
        let sim = self.sim.clone();
        let bridge = sim.bind();
        let Ok(i) = usize::try_from(dwarf) else {
            return;
        };
        if i < bridge.sim().dwarves().len() {
            let feet = bridge.dwarf_position(dwarf);
            let block = cell_rect(target.x, target.z).center();
            self.fx.dig_hit(
                i,
                [feet.x * CELL, feet.z * CELL],
                [block.x, block.y],
                broke,
                rgb8(color),
            );
        }
    }

    /// A cavern was found from `at` (the `cavern_found` event) while the map is shown: in the
    /// lively look, the cells it reveals on the level show in a wave from there.
    #[func]
    fn cavern_found(&mut self, at: Vector3i) {
        if self.lively {
            self.cavern_at = Some([at.x, at.z]);
        }
    }

    /// The lively look's live effects, for the scripted shots: `{sparks, dust, signs, waves}`
    /// counts and `signs_over`, the dwarves with a chat sign up.
    #[func]
    fn effect_counts(&self) -> VarDictionary {
        let ([sparks, dust, signs, waves], over) = self.fx.counts();
        let over: PackedInt32Array = over.into_iter().map(|i| i as i32).collect();
        dict(&[
            ("sparks", (sparks as i64).to_variant()),
            ("dust", (dust as i64).to_variant()),
            ("signs", (signs as i64).to_variant()),
            ("waves", (waves as i64).to_variant()),
            ("signs_over", over.to_variant()),
        ])
    }

    /// The cells (x, z) blinking now on the shown level: targets dwarves have taken
    /// (`slice::taken`).
    #[func]
    fn taken_cells(&self) -> Array<Vector2i> {
        let bridge = self.sim.bind();
        slice::taken(bridge.sim(), bridge.view_level())
            .into_iter()
            .map(|(x, z)| Vector2i::new(x, z))
            .collect()
    }

    /// The font an indoor wall's `#` is drawn in (the map's font, emboldened), for the legend.
    #[func]
    fn wall_font(&self) -> Option<Gd<Font>> {
        self.bold.clone()
    }

    /// The least size of a dwarf's glyph on screen, in pixels (`DWARF_MIN_PX`), for the shots.
    #[func]
    fn dwarf_min_px() -> f32 {
        DWARF_MIN_PX
    }

    /// Dwarf `index`'s colour on the map (sRGB), his see-through colour in 3D (xray.gd).
    #[func]
    fn dwarf_color(index: i64) -> Color {
        color(slice::dwarf_color(index.max(0) as usize))
    }

    /// The map legend, one entry per sign: `{glyph: String, fg: Color, bg: Color, bold: bool,
    /// name}` (`bold`: drawn in `wall_font`); the unknown's only when the world hides something
    /// (`hidden`, `TerrierSim.caverns`).
    #[func]
    fn legend(hidden: bool) -> Array<VarDictionary> {
        slice::legend(hidden)
            .into_iter()
            .map(|(g, name)| {
                dict(&[
                    ("glyph", g.ch.to_string().to_variant()),
                    ("fg", color(g.fg).to_variant()),
                    ("bg", color(g.bg).to_variant()),
                    ("bold", g.bold.to_variant()),
                    ("name", name.to_variant()),
                ])
            })
            .collect()
    }
}

impl TerrierSlice {
    /// A cell's size on screen, in pixels, at the map's zoom now.
    fn cell_px(&self) -> f32 {
        self.base().get_global_transform_with_canvas().a.length() * CELL
    }

    /// The cells that may be on screen: round where the camera is and where it was when the view was last moved, as it is moved before it moves it.
    fn near(&self) -> Near {
        let to_local = (self.base())
            .get_global_transform_with_canvas()
            .affine_inverse();
        let view = self.map_view();
        let (a, b) = (to_local * view.position, to_local * view.end());
        let (mut min, mut max) = (a.coord_min(b), a.coord_max(b));
        let camera = self.base().get_viewport().and_then(|v| v.get_camera_2d());
        if let Some(camera) = camera {
            let at = self.base().to_local(camera.get_global_position());
            let half = view.size / 2.0 / camera.get_zoom();
            (min, max) = (min.coord_min(at - half), max.coord_max(at + half));
        }
        Near::of(min / CELL, max / CELL)
    }

    /// Draws `item` anew with the light of `glows`: where, in what colour, how strong.
    fn add_glows(&self, item: Rid, glows: &[(Vector2, Color, f32)]) {
        let mut rs = RenderingServer::singleton();
        rs.canvas_item_clear(item);
        let Some(sprite) = self.glow_sprite.as_ref().map(|t| t.get_rid()) else {
            return;
        };
        let half = Vector2::splat(GLOW_RADIUS * CELL);
        for &(at, c, strength) in glows {
            rs.canvas_item_add_texture_rect_ex(item, Rect2::new(at - half, half * 2.0), sprite)
                .modulate(c.with_alpha(strength))
                .done();
        }
    }

    /// The viewport the map is seen in: the mini-map's, or the window. The lively look keeps its chat
    /// signs inside it, and the scanlines and vignette cover it.
    fn map_view(&self) -> Rect2 {
        self.base().get_viewport_rect()
    }

    /// The lively look's dwarves (see lively.rs): every one the map shows, gliding between cells
    /// over their backgrounds (a dug ladder's fill on its cell, `Shown::ladder_under`), fading as he leaves
    /// or reaches the level; diggers on top. Under them the reveal covers, sparks and dust; over them the chat signs.
    /// Adds the glow of those on the shown level to `glows`.
    fn draw_lively_dwarves(&mut self, map: &Shown, glows: &mut Vec<(Vector2, Color, f32)>) {
        let (bridge, level, item) = (map.bridge, map.level, map.item);
        let (font, origin) = (&map.font, map.origin);
        let (world, known) = (bridge.sim().world(), bridge.sim().known());
        let dwarves = bridge.sim().dwarves();
        let mut rs = RenderingServer::singleton();
        let dt = self.dt;
        self.fx.set_map_size([world.size().x, world.size().z]);
        // The part of the map on screen, in this node's units (map units).
        let to_local = (self.base())
            .get_global_transform_with_canvas()
            .affine_inverse();
        let view = self.map_view();
        let (a, b) = (to_local * view.position, to_local * view.end());
        let (min, max) = (a.coord_min(b), a.coord_max(b));
        self.fx.set_view([min.x, min.y], [max.x, max.y]);
        self.fx.step(dwarves.len(), dt);
        for (c, cover) in self.fx.covers() {
            let tint = match cover {
                Cover::Hidden => color(slice::glyph(Cell::default()).bg),
                Cover::Flash(k) => WAVE_FLASH.with_alpha(k * lively::WAVE_FLASH_ALPHA),
            };
            rs.canvas_item_add_rect(item, cell_rect(c[0], c[1]), tint);
        }
        let side = bridge.dwarf_offsets(PackedVector3Array::new());
        let centre = |p: Pos| [(p.x as f32 + 0.5) * CELL, (p.z as f32 + 0.5) * CELL];
        let mut shown = Vec::new();
        for (i, d) in dwarves.iter().enumerate() {
            let (from, to, progress) = match bridge.shown_move_now(d) {
                Some((m, p)) => (m.from, m.to, Some(p)),
                None => (d.pos, d.pos, None),
            };
            let depth = [from, to].map(|p| slice::visible_depth(world, level, p));
            let now = DwarfNow {
                from: centre(from),
                to: centre(to),
                progress,
                seen: depth.map(|b| b.is_some()),
                below: depth.map(|b| b.unwrap_or(0)),
                side: side.get(i).map_or([0.0; 2], |v| [v.x * CELL, v.z * CELL]),
                look: d.chat_pose().map(|(_, look)| {
                    let (dx, dz) = look.delta();
                    [dx as f32, dz as f32]
                }),
                partner: (d.chatting_with())
                    .and_then(|id| index_of(dwarves, id))
                    .unwrap_or(i),
            };
            let pose = self.fx.pose(i, &now, dt);
            if pose.alpha > 0.0 {
                let glyph = |p: Pos| {
                    let g = slice::glyph(Cell {
                        ground: slice::ground(world, known, level, p.x, p.z),
                        thing: Some(Thing::Dwarf(i)),
                        order: map.ordered.contains(&(p.x, p.z)),
                        stockpile: map.zoned.contains(&(p.x, p.z)),
                        ..Cell::default()
                    });
                    let bg = map.ladder_under(p).map_or(g.bg, |s| s.bg);
                    Glyph { bg, ..g }
                };
                let (a, b) = (glyph(from), glyph(to));
                let digging = d.activity() == Activity::Digging;
                let fg = mix(a.fg, b.fg, pose.mix).with_alpha(pose.alpha);
                let tiles = [(from, a.bg, pose.tiles[0]), (to, b.bg, pose.tiles[1])];
                let below = now.below[usize::from(pose.mix >= 0.5)];
                let carried = d.carrying().map(|kind| (kind, below));
                let size = lively::share_size(now.side) * slice::dwarf_size(below);
                shown.push((digging, i, pose, fg, tiles, carried, (now.side, size)));
            }
        }
        shown.sort_by_key(|&(digging, i, ..)| (digging, i));
        for (_, _, _, _, tiles, _, _) in &shown {
            for &(p, bg, alpha) in tiles {
                if alpha > 0.0 {
                    rs.canvas_item_add_rect(item, cell_rect(p.x, p.z), color(bg).with_alpha(alpha));
                }
            }
        }
        // Sparks and dust under the dwarves, so they never hide one; chat signs over them.
        let (signs, under): (Vec<_>, Vec<_>) =
            (self.fx.bits()).partition(|b| lively::SIGN_GLYPHS.contains(&b.ch));
        let draw_bit = |rs: &mut Gd<RenderingServer>, b: &lively::BitDraw| {
            let c = color(b.color).with_alpha(b.alpha);
            let at = Vector2::new(b.at[0], b.at[1]);
            if b.ch == '…' {
                // Round dots: the font's are square.
                for k in [-1.0, 0.0, 1.0] {
                    let dot = at + Vector2::new(k * lively::DOTS_GAP * b.scale, 0.0);
                    rs.canvas_item_add_circle(item, dot, lively::DOTS_RADIUS * b.scale, c);
                }
                return;
            }
            let xf =
                Transform2D::from_angle_scale_skew_origin(0.0, Vector2::splat(b.scale), 0.0, at);
            draw_glyph_xf(rs, item, font, origin, b.ch, xf, c);
        };
        for b in &under {
            draw_bit(&mut rs, b);
        }
        for &(_, i, pose, fg, _, carried, (side, size)) in &shown {
            // Never smaller on screen than `DWARF_MIN_PX`: larger, and pushed further aside.
            let m = min_scale(map.cell_px, size);
            let [sx, sy] = pose.scale.map(|s| s * m);
            let at = Vector2::new(pose.glyph[0], pose.glyph[1])
                + Vector2::new(side[0], side[1]) * (m - 1.0);
            let xf =
                Transform2D::from_angle_scale_skew_origin(0.0, Vector2::new(sx, sy), pose.skew, at);
            let face = if m > 1.0 { &map.bold } else { font };
            draw_glyph_xf(&mut rs, item, face, origin, '☺', xf, fg);
            if let Some((kind, below)) = carried {
                draw_carried(&mut rs, item, font, origin, kind, below, at, sy, pose.alpha);
            }
            if slice::asleep(&dwarves[i]) {
                draw_sleep_z(&mut rs, item, font, origin, at, sy, pose.alpha);
            }
            if pose.glow > 0.0 {
                glows.push((at, fg.with_alpha(1.0), DWARF_GLOW * pose.glow));
            }
        }
        for b in &signs {
            draw_bit(&mut rs, b);
        }
    }

    /// The glow (soft sprites of added light, `(centre, colour, strength)`) and the scanlines,
    /// redrawn each frame they show; emptied once when they stop.
    fn light(&mut self, glows: &[(Vector2, Color, f32)]) {
        let crt = self.lively && self.scanlines;
        if !self.lit && glows.is_empty() && !crt {
            return;
        }
        let mut rs = RenderingServer::singleton();
        self.add_glows(self.glow, glows);
        rs.canvas_item_clear(self.crt);
        if crt {
            // The map's view (map_view), in this node's units.
            let to_local = self
                .base()
                .get_global_transform_with_canvas()
                .affine_inverse();
            let view = self.map_view();
            let (a, b) = (to_local * view.position, to_local * view.end());
            rs.canvas_item_add_rect(
                self.crt,
                Rect2::from_position_end(a.coord_min(b), a.coord_max(b)),
                Color::WHITE,
            );
        }
        self.lit = !glows.is_empty() || crt;
    }

    /// Repaints the tiles of the terrain layer whose stamp moved since they were painted, every
    /// tile on another level or a new world.
    fn repaint_if_stale(&mut self) {
        let sim = self.sim.clone();
        let bridge = sim.bind();
        let level = bridge.view_level();
        let stamps = bridge.tile_stamps();
        let world = bridge.sim().world();
        let size = world.size();
        let cells = (size.x * size.z) as usize;
        let whole = self.painted_level != Some(level)
            || self.painted.len() != stamps.stamps().len()
            || self.known_cells.len() != cells;
        let stale: Vec<usize> = (0..stamps.stamps().len())
            .filter(|&i| whole || self.painted[i] != stamps.stamps()[i])
            .collect();
        if stale.is_empty() {
            return;
        }
        let start = Instant::now();
        let mut rs = RenderingServer::singleton();
        let resized = self.rgba.len() != cells * 4;
        if whole {
            self.rgba.resize(cells * 4, 0);
            self.known_cells = vec![false; cells];
            self.painted = vec![0; stale.len()];
            while self.tile_items.len() < stale.len() {
                let item = rs.canvas_item_create();
                rs.canvas_item_set_parent(item, self.terrain);
                self.tile_items.push(item);
            }
            for item in self.tile_items.drain(stale.len()..) {
                rs.free_rid(item);
            }
        }
        // A cavern just found: the cells shown for the first time on this level show in a wave.
        let cavern = self.cavern_at.take().filter(|_| !whole);
        let mut revealed = Vec::new();
        let stockpile: Vec<Pos> = bridge.sim().stockpile().map(|(c, _)| c).collect();
        let font = self.font.clone();
        let bold = self.bold.clone().unwrap_or_else(|| font.clone());
        let origin = glyph_origin(&font);
        for &i in &stale {
            let area = stamps.area(i);
            let glyphs = slice::paint(
                world,
                bridge.sim().known(),
                bridge.caverns(),
                level,
                stockpile.iter().copied(),
                area,
            );
            let item = self.tile_items[i];
            rs.canvas_item_clear(item);
            for ((x, z), g) in area.columns().zip(glyphs) {
                let at = (z * size.x + x) as usize;
                self.rgba[at * 4..at * 4 + 4].copy_from_slice(&[g.bg[0], g.bg[1], g.bg[2], 255]);
                let shown = g.ch != ' ';
                if shown && !self.known_cells[at] {
                    revealed.push([x, z]);
                }
                self.known_cells[at] = shown;
                draw_glyph(item, if g.bold { &bold } else { &font }, origin, x, z, g);
            }
            self.painted[i] = stamps.stamps()[i];
        }
        if let Some(origin) = cavern {
            revealed.sort_by_key(|c| (c[1], c[0])); // row by row, as the map
            self.fx.reveal(origin, &revealed);
        }
        let image = Image::create_from_data(
            size.x,
            size.z,
            false,
            Format::RGBA8,
            &PackedByteArray::from(self.rgba.as_slice()),
        )
        .expect("background image from matching size and format");
        let backgrounds = self.backgrounds.get_or_insert_with(|| {
            let mut t = CanvasTexture::new_gd();
            t.set_texture_filter(TextureFilter::NEAREST);
            t
        });
        match backgrounds.get_diffuse_texture() {
            Some(t) if !resized => t.cast::<ImageTexture>().update(&image),
            _ => backgrounds.set_diffuse_texture(ImageTexture::create_from_image(&image).as_ref()),
        }
        if whole {
            rs.canvas_item_clear(self.terrain);
            let map = Rect2::new(
                Vector2::ZERO,
                Vector2::new(size.x as f32 * CELL, size.z as f32 * CELL),
            );
            // Outside the world, under it: its own grey (`slice::OUTSIDE`) as far as any pan goes.
            let outside = map.grow(OUTSIDE_REACH * CELL);
            rs.canvas_item_add_rect(self.terrain, outside, color(slice::OUTSIDE));
            rs.canvas_item_add_texture_rect(self.terrain, map, backgrounds.get_rid());
        }
        self.painted_level = Some(level);
        if self.tells {
            godot_print!(
                "map_repainted level={} tiles={} usec={}",
                level,
                stale.len(),
                start.elapsed().as_micros()
            );
        }
    }
}

/// A cell's background and glyph.
fn put(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    x: i32,
    z: i32,
    g: Glyph,
) {
    rs.canvas_item_add_rect(item, cell_rect(x, z), color(g.bg));
    draw_glyph(item, font, origin, x, z, g);
}

fn draw_sign(rs: &mut Gd<RenderingServer>, item: Rid, map: &Shown, sign: Sign) {
    let (x, z) = sign.at;
    if let Some((g, size)) = sign.sign {
        put_sized(rs, item, &map.font, map.origin, x, z, g, size);
    }
    if let Some((n, fg)) = sign.count {
        draw_count(rs, item, &map.font, map.origin, x, z, n, fg);
    }
}

/// A cell's background and glyph, the glyph drawn at `size` (its share of a whole one), centred.
#[allow(clippy::too_many_arguments)]
fn put_sized(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    x: i32,
    z: i32,
    g: Glyph,
    size: f32,
) {
    if size >= 1.0 || g.ch == ' ' {
        put(rs, item, font, origin, x, z, g);
        return;
    }
    rs.canvas_item_add_rect(item, cell_rect(x, z), color(g.bg));
    let centre = cell_rect(x, z).center();
    let xf = Transform2D::from_angle_scale_skew_origin(0.0, Vector2::splat(size), 0.0, centre);
    draw_glyph_xf(rs, item, font, origin, g.ch, xf, color(g.fg));
}

/// How much larger than `size` (a dwarf's share of a whole glyph) a dwarf is drawn on cells
/// `cell_px` screen pixels wide, so that his glyph is `DWARF_MIN_PX` wide at least: 1 when it is.
fn min_scale(cell_px: f32, size: f32) -> f32 {
    (DWARF_MIN_PX / (cell_px * size).max(f32::EPSILON)).max(1.0)
}

fn draw_glyph(item: Rid, font: &Gd<Font>, origin: Vector2, x: i32, z: i32, g: Glyph) {
    if g.ch != ' ' {
        let at = cell_rect(x, z).position + origin;
        font.draw_char_ex(item, at, g.ch as u32, FONT_SIZE)
            .modulate(color(g.fg))
            .done();
    }
}

/// How many items lie in a cell, `n` (more than one; `+` past 9), small on a plate in its bottom
/// right corner (`COUNT_PLATE`), in colours from the items' sign colour `fg`.
#[allow(clippy::too_many_arguments)]
fn draw_count(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    x: i32,
    z: i32,
    n: u32,
    fg: Rgb,
) {
    let ch = char::from_digit(n, 10).unwrap_or('+');
    draw_label(
        rs,
        item,
        font,
        origin,
        (x, z),
        &[ch],
        slice::count_colors(fg),
        COUNT_SCALE,
    );
}

/// A ladder's level offset, `-2` or `+1`, on its cell (`draw_label`), pale on a dark plate so it
/// reads on the orders' orange and on the dark map alike; nothing for 0 (on the shown level).
fn draw_offset(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    at: (i32, i32),
    offset: i32,
) {
    if offset == 0 {
        return;
    }
    let digit = char::from_digit(offset.unsigned_abs(), 10).unwrap_or('+');
    let label = [if offset < 0 { '-' } else { '+' }, digit];
    draw_label(
        rs,
        item,
        font,
        origin,
        at,
        &label,
        (OFFSET_INK, OFFSET_PLATE),
        OFFSET_SCALE,
    );
}

/// Small characters on a plate in a cell's bottom right corner, (character, plate) colours: a
/// stack's count (`COUNT_PLATE` for one), a ladder's level offset (the plate grows left and
/// up); `scale` sizes the characters, the plate and their spacing alike.
#[allow(clippy::too_many_arguments)]
fn draw_label(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    (x, z): (i32, i32),
    label: &[char],
    (ink, plate): (Rgb, Rgb),
    scale: f32,
) {
    let k = scale / COUNT_SCALE;
    let advance = LABEL_ADVANCE * k;
    let centre = cell_rect(x, z).center();
    let wider = Vector2::new(advance * (label.len() as f32 - 1.0), 0.0);
    let [a, b] = COUNT_PLATE.map(|c| centre + c * CELL);
    let a = b - (b - a) * k - wider * CELL;
    rs.canvas_item_add_rect(item, Rect2::from_position_end(a, b), color(plate));
    for (i, &ch) in label.iter().rev().enumerate() {
        let at = COUNT_PLATE[1] - (COUNT_PLATE[1] - COUNT_AT) * k;
        let corner = centre + (at - Vector2::new(advance * i as f32, 0.0)) * CELL;
        let xf = Transform2D::from_angle_scale_skew_origin(0.0, Vector2::splat(scale), 0.0, corner);
        draw_glyph_xf(rs, item, font, origin, ch, xf, color(ink));
    }
}

/// The item a dwarf carries: its sign, small at the bottom right of his glyph centred on `at` and
/// drawn at `size`.
#[allow(clippy::too_many_arguments)]
fn draw_carried(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    kind: ItemKind,
    below: i32,
    at: Vector2,
    size: f32,
    alpha: f32,
) {
    let (ch, fg) = slice::item_sign(kind, below);
    let side = at + Vector2::new(0.32, 0.3) * CELL * size;
    let xf = Transform2D::from_angle_scale_skew_origin(0.0, Vector2::splat(0.6 * size), 0.0, side);
    draw_glyph_xf(rs, item, font, origin, ch, xf, color(fg).with_alpha(alpha));
}

/// A sleeping dwarf's `z`: small and pale at the top right of his glyph centred on `at`, drawn
/// at `size` (what he carries sits at the bottom right).
fn draw_sleep_z(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    at: Vector2,
    size: f32,
    alpha: f32,
) {
    let side = at + Vector2::new(0.34, -0.32) * CELL * size;
    let xf = Transform2D::from_angle_scale_skew_origin(0.0, Vector2::splat(0.55 * size), 0.0, side);
    let fg = color(slice::SLEEP_Z).with_alpha(alpha);
    draw_glyph_xf(rs, item, font, origin, 'z', xf, fg);
}

/// A glyph drawn through `xf` from its cell's centre (scaled, turned, moved).
fn draw_glyph_xf(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    font: &Gd<Font>,
    origin: Vector2,
    ch: char,
    xf: Transform2D,
    fg: Color,
) {
    rs.canvas_item_add_set_transform(item, xf);
    font.draw_char_ex(
        item,
        origin - Vector2::splat(CELL / 2.0),
        ch as u32,
        FONT_SIZE,
    )
    .modulate(fg)
    .done();
    rs.canvas_item_add_set_transform(item, Transform2D::IDENTITY);
}

/// The glow's sprite: white, its opacity falling from the centre to nothing at the edge.
fn glow_image() -> Gd<Image> {
    const SIZE: i32 = 32;
    let mut image = Image::create_empty(SIZE, SIZE, false, Format::RGBA8).expect("glow image");
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d =
                Vector2::new(x as f32 + 0.5, y as f32 + 0.5) - Vector2::splat(SIZE as f32 / 2.0);
            let k = (1.0 - d.length() / (SIZE as f32 / 2.0)).max(0.0);
            image.set_pixel(x, y, Color::from_rgba(1.0, 1.0, 1.0, k * k));
        }
    }
    image
}

/// `k` of the way from `a` to `b`.
fn mix(a: Rgb, b: Rgb, k: f32) -> Color {
    color(a).lerp(color(b), k as f64)
}

/// Where a glyph's origin (left end of its baseline) sits in its cell to be centred: the font is
/// monospace, so one offset serves every glyph.
fn glyph_origin(font: &Gd<Font>) -> Vector2 {
    let width = font.get_char_size('#' as u32, FONT_SIZE).x;
    let ascent = font.get_ascent_ex().font_size(FONT_SIZE).done();
    let descent = font.get_descent_ex().font_size(FONT_SIZE).done();
    Vector2::new(
        (CELL - width) / 2.0,
        (CELL - ascent - descent) / 2.0 + ascent,
    )
}

fn cell_rect(x: i32, z: i32) -> Rect2 {
    Rect2::new(
        Vector2::new(x as f32 * CELL, z as f32 * CELL),
        Vector2::new(CELL, CELL),
    )
}

fn color(c: Rgb) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], 255)
}

fn rgb8(c: Color) -> Rgb {
    [c.r8(), c.g8(), c.b8()]
}
