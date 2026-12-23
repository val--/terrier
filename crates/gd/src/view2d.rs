//! The 2D view: one horizontal level of the world as a Dwarf Fortress-style map. The glyph table
//! (`slice::glyph`) decides each cell's fill, character and colours and `slice::paint` its walls'
//! edge lines; this is their painter. The terrain layer (blocks, trees, boulders, the stockpile's
//! cells, the edge lines) is kept between frames, in tiles (`tiles`): a tile is repainted only
//! when a change of the blocks or the stockpile can show in it, all of them when the level
//! changes; queued orders, items, dwarves (discs) and the hover are drawn over it every frame. Reads the shared `TerrierSim`, including the level it shows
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
    CanvasItemMaterial, CanvasTexture, Font, INode2D, Image, ImageTexture, Node2D, RenderingServer,
    Shader, ShaderMaterial,
};
use godot::prelude::*;
use terrier_sim::{Activity, BlockKind, ItemKind, OrderKind, Pos};

use crate::bridge::TerrierSim;
use crate::lively::{
    self, Cover, DWARF_GLOW, DwarfNow, GLOW_RADIUS, HOVER_GLOW, Lively, ORDER_GLOW,
};
use crate::slice::{self, CELL_PX, Cell, Glyph, Rgb, Thing};
use crate::tiles::Area;
use crate::{dict, pick_dict};

const CELL: f32 = CELL_PX as f32;
/// Glyph size in map units (a cell is `CELL` units square).
const FONT_SIZE: i32 = 8;
/// A label's plate and character (`draw_label`), in cells from the cell's centre, at scale
/// `COUNT_SCALE`: its plate's corners (bottom right, beside the item's sign and wholly inside the
/// cell, so it belongs to no neighbour), its character's centre (a digit's ink sits a little
/// above its glyph's centre); a larger scale grows them up and left from the corner.
const COUNT_PLATE: [Vector2; 2] = [Vector2::new(0.21, 0.09), Vector2::new(0.45, 0.45)];
const COUNT_AT: Vector2 = Vector2::new(0.33, 0.31);
const COUNT_SCALE: f32 = 0.36;
/// A stack's count (`draw_count`): its scale, and the least size of a cell on screen (pixels) it
/// shows at: on smaller cells a digit is a speck.
const COUNT_SIZE: f32 = 0.42;
const COUNT_MIN_PX: f32 = 20.0;
/// A dwarf's disc (`draw_disc`): its ring's width and its face (two eyes and a smile, in the ring's
/// colour), as shares of its diameter; the face only when the disc's cell (a lone dwarf's, scaled as
/// the disc is) is this many pixels or more: a disc of about 14 pixels across.
const RING: f32 = 0.11;
const EYES: [Vector2; 2] = [Vector2::new(-0.14, -0.1), Vector2::new(0.14, -0.1)];
const EYE: f32 = 0.085;
const SMILE_AT: Vector2 = Vector2::new(0.0, 0.01);
const SMILE: f32 = 0.22;
const SMILE_WIDTH: f32 = 0.06;
const FACE_MIN_PX: f32 = 18.0;
/// The terrain layer's edge lines (`slice::Painted`), from a texture of one texel a cell
/// (`edge_rgba`): the line's colour, and in alpha the wall's `slice::EDGE_*` bits. A line is
/// `share` of a cell wide on screen, rounded to whole pixels, `min_px` at least (seen at the
/// widest zoom) and `max_px` at most (thin at the closest), along the wall's side, so the lines of
/// a room close round its corners. Drawn in screen pixels, they cost no repaint when the zoom
/// changes.
const EDGE_SHADER: &str = "shader_type canvas_item;
uniform float share = 0.11;
uniform float min_px = 1.0;
uniform float max_px = 5.0;
void fragment() {
\tvec2 cells = UV / TEXTURE_PIXEL_SIZE;
\tvec4 e = texelFetch(TEXTURE, ivec2(floor(cells)), 0);
\tint mask = int(round(e.a * 255.0));
\tfloat px = 1.0 / max(fwidth(cells.x), 1e-6);
\tvec2 f = fract(cells);
\tbool on = false;
\tif (mask != 0) {
\t\tfloat w = clamp(floor(px * share + 0.5), min_px, max_px) / px;
\t\tbool n = f.y < w;
\t\tbool s = f.y >= 1.0 - w;
\t\tbool west = f.x < w;
\t\tbool east = f.x >= 1.0 - w;
\t\ton = ((mask & 1) != 0 && n) || ((mask & 2) != 0 && east) || ((mask & 4) != 0 && s)
\t\t\t|| ((mask & 8) != 0 && west) || ((mask & 16) != 0 && n && east)
\t\t\t|| ((mask & 32) != 0 && s && east) || ((mask & 64) != 0 && s && west)
\t\t\t|| ((mask & 128) != 0 && n && west);
\t}
\tCOLOR = on ? vec4(e.rgb, 1.0) : vec4(0.0);
}
";
/// The map's patterns (`slice::Pattern`: lines `width` pixels wide every `period` on screen, down
/// or up to the right, the same at every zoom, anchored to the map so they never slide over it),
/// uniforms `a` and `b` each (period, width, phase, down). With `from_texture`, the terrain's
/// patterns (`pattern_rgba`, one texel a cell: the lines' colour, and in alpha 1 for pattern `a`,
/// the unknown's hatch, or 2 for `b`, the pale stripes of dug-out space just above); without, the
/// drawn rectangles' own colour in pattern `a` (the stripes of orders on the next levels).
const PATTERN_SHADER: &str = "shader_type canvas_item;
uniform vec4 a;
uniform vec4 b;
uniform bool from_texture = true;
varying vec2 map_pos;
void vertex() {
\tmap_pos = VERTEX;
}
bool lined(vec4 p, vec2 at) {
\tfloat along = p.w > 0.5 ? at.x - at.y : at.x + at.y;
\treturn mod(along - p.z, p.x) < p.y;
}
void fragment() {
\tfloat px = 1.0 / max(fwidth(map_pos.x), 1e-6);
\tvec2 at = floor(map_pos * px);
\tif (from_texture) {
\t\tvec4 e = texelFetch(TEXTURE, ivec2(floor(UV / TEXTURE_PIXEL_SIZE)), 0);
\t\tint kind = int(round(e.a * 255.0));
\t\tbool on = (kind == 1 && lined(a, at)) || (kind == 2 && lined(b, at));
\t\tCOLOR = on ? vec4(e.rgb, 1.0) : vec4(0.0);
\t} else {
\t\tCOLOR.a *= lined(a, at) ? 1.0 : 0.0;
\t}
}
";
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
    /// The map's monospace font (godot/fonts/, DejaVu Sans Mono, emboldened in main.tscn).
    #[export]
    font: OnEditor<Gd<Font>>,
    /// The terrain layer: a canvas item drawn behind this node's own drawing, with the cells'
    /// backgrounds, and one child canvas item per tile with its glyphs.
    terrain: Rid,
    tile_items: Vec<Rid>,
    /// The stripes of the orders given from the level just above or below (`slice::HINT`,
    /// `PATTERN_SHADER`): a child of the terrain layer under its patterns, edge lines and tiles'
    /// glyphs, over the backgrounds, redrawn each frame with the orders.
    hints: Rid,
    hints_material: Option<Gd<ShaderMaterial>>,
    /// The terrain's patterns, the unknown's hatch and the pale stripes of dug-out space just
    /// above (`PATTERN_SHADER`): a child of the terrain layer over the orders' stripes, under the
    /// edge lines, drawing `pattern_texture` (`pattern_rgba`, one texel a cell).
    patterns: Rid,
    pattern_rgba: Vec<u8>,
    pattern_texture: Option<Gd<ImageTexture>>,
    pattern_material: Option<Gd<ShaderMaterial>>,
    /// The cells' backgrounds, one pixel per cell (`rgba`, row by row), drawn stretched without
    /// filtering.
    backgrounds: Option<Gd<CanvasTexture>>,
    rgba: Vec<u8>,
    /// The walls' edge lines (`EDGE_SHADER`): a child of the terrain layer over the patterns,
    /// under the tiles' glyphs, drawing `edge_texture` (`edge_rgba`, one texel a cell) through its
    /// shader.
    edges: Rid,
    edge_rgba: Vec<u8>,
    edge_texture: Option<Gd<ImageTexture>>,
    edge_material: Option<Gd<ShaderMaterial>>,
    /// The level the terrain layer shows, and the stamp (`TerrierSim::tile_stamps`) of each tile
    /// as painted.
    painted_level: Option<i32>,
    painted: Vec<u64>,
    /// The hovered cell, its colour, and whether a ramp tool previews its ramp there.
    highlight: Option<(Vector2i, Color, bool)>,
    /// A drag under way: the rectangle between two cells, and its (fill, edge) colours.
    area: Option<(Vector2i, Vector2i, [Rgb; 2])>,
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
    /// The part of the viewport the map is seen in, in screen pixels (the map-first layout's
    /// split gives it the left half); empty: the whole viewport. The lively look keeps its chat
    /// signs inside it, and the scanlines and vignette cover it.
    #[var]
    view_rect: Rect2,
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
            terrain: Rid::Invalid,
            tile_items: Vec::new(),
            hints: Rid::Invalid,
            hints_material: None,
            patterns: Rid::Invalid,
            pattern_rgba: Vec::new(),
            pattern_texture: None,
            pattern_material: None,
            backgrounds: None,
            rgba: Vec::new(),
            edges: Rid::Invalid,
            edge_rgba: Vec::new(),
            edge_texture: None,
            edge_material: None,
            painted_level: None,
            painted: Vec::new(),
            highlight: None,
            area: None,
            ladder: None,
            ladder_hover: Vec::new(),
            lively: true,
            scanlines: false,
            view_rect: Rect2::default(),
            draw_usec: 0,
            blink_clock: 0.0,
            fx: Lively::default(),
            dt: 0.0,
            glow: Rid::Invalid,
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
        let mut rs = RenderingServer::singleton();
        self.terrain = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.terrain, self.base().get_canvas_item());
        rs.canvas_item_set_draw_behind_parent(self.terrain, true);
        // Created before the tiles and sorted first: drawn over the backgrounds, under the signs:
        // the orders' stripes, the terrain's patterns, the edge lines.
        let pattern_material = |from_texture: bool| {
            let mut shader = Shader::new_gd();
            shader.set_code(PATTERN_SHADER);
            let mut m = ShaderMaterial::new_gd();
            m.set_shader(&shader);
            let (a, b) = if from_texture {
                (slice::UNKNOWN, slice::ABOVE)
            } else {
                (slice::HINT, slice::HINT)
            };
            m.set_shader_parameter("a", &pattern_uniform(a).to_variant());
            m.set_shader_parameter("b", &pattern_uniform(b).to_variant());
            m.set_shader_parameter("from_texture", &from_texture.to_variant());
            m
        };
        self.hints = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.hints, self.terrain);
        rs.canvas_item_set_draw_index(self.hints, -3);
        let hints = pattern_material(false);
        rs.canvas_item_set_material(self.hints, hints.get_rid());
        self.hints_material = Some(hints);
        self.patterns = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.patterns, self.terrain);
        rs.canvas_item_set_draw_index(self.patterns, -2);
        let patterns = pattern_material(true);
        rs.canvas_item_set_material(self.patterns, patterns.get_rid());
        self.pattern_material = Some(patterns);
        self.edges = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.edges, self.terrain);
        rs.canvas_item_set_draw_index(self.edges, -1);
        let mut shader = Shader::new_gd();
        shader.set_code(EDGE_SHADER);
        let mut edges = ShaderMaterial::new_gd();
        edges.set_shader(&shader);
        rs.canvas_item_set_material(self.edges, edges.get_rid());
        self.edge_material = Some(edges);

        // Over the map's own drawing: the glow, added, then the scanlines.
        let parent = self.base().get_canvas_item();
        self.glow = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.glow, parent);
        rs.canvas_item_set_z_index(self.glow, 1);
        rs.canvas_item_set_default_texture_filter(self.glow, CanvasItemTextureFilter::LINEAR);
        let mut add = CanvasItemMaterial::new_gd();
        add.set_blend_mode(BlendMode::ADD);
        rs.canvas_item_set_material(self.glow, add.get_rid());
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
        let (world, known) = (bridge.sim().world(), bridge.sim().known());
        let level = bridge.view_level();
        let size = world.size();
        let font = self.font.clone();
        let item = self.base().get_canvas_item();
        let highlight = self.highlight;
        let lively = self.lively;
        // A cell's size on screen, pixels: small cells drop a stack's count and a dwarf's face.
        let px = (self.base().get_global_transform_with_canvas().a.length() * CELL).abs();
        let counts = px >= COUNT_MIN_PX;
        let mut rs = RenderingServer::singleton();
        let origin = glyph_origin(&font);
        let zoned = slice::on_level(level, bridge.sim().stockpile().map(|(c, _)| c));
        let cell = |x, z, thing, order| Cell {
            ground: slice::ground(world, known, level, x, z),
            thing,
            order,
            stockpile: zoned.contains(&(x, z)),
            ..Cell::default()
        };

        let map = Rect2::new(
            Vector2::ZERO,
            Vector2::new(size.x as f32 * CELL, size.z as f32 * CELL),
        );
        self.base_mut()
            .draw_rect_ex(map.grow(1.0), Color::from_rgba(0.3, 0.3, 0.34, 1.0))
            .filled(false)
            .width(1.0)
            .done();

        let orders: Vec<(i32, i32)> = bridge
            .sim()
            .designations()
            .filter(|&(p, _)| slice::shown_order(world, level, p))
            .map(|(p, _)| (p.x, p.z))
            .collect();
        // Trees to fell: their sign on this level (`♣` on its own, the trunk above) stays on the
        // order's orange.
        let felling: BTreeMap<(i32, i32), Thing> = (bridge.sim().tasks().iter())
            .filter(|t| t.kind == OrderKind::Fell && orders.contains(&(t.target.x, t.target.z)))
            .map(|t| ((t.target.x, t.target.z), slice::tree_sign(t.target, level)))
            .collect();
        // Items on the ground (loose or stacked), an order's orange under them: over the terrain,
        // under the dwarves. With more than one there, how many, small in the cell's bottom right
        // corner.
        // A target a dwarf has taken blinks (the queued block, the stone he fetches): drawn here
        // each frame anyway, so the blink costs no repaint of the terrain layer.
        let items = slice::shown_items(world, level, bridge.sim().items_on_ground());
        let lying = |x, z| items.get(&(x, z)).map(|&(kind, _)| Thing::Item(kind));
        let taken = slice::taken(bridge.sim(), level);
        let k = lively::blink(self.blink_clock, lively);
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
        for &(x, z) in &orders {
            let tree = felling.get(&(x, z)).copied();
            let mut g = look(cell(x, z, lying(x, z).or(tree), true), x, z);
            if ladder_columns.contains(&(x, z))
                && let Some(s) = slice::queued_ladder_sign(bridge.sim(), level, x, z)
            {
                g.ch = s.ch;
            }
            // An item lying there is drawn with the items, below.
            if lying(x, z).is_some() {
                rs.canvas_item_add_rect(item, cell_rect(x, z), color(g.bg));
            } else {
                put(&mut rs, item, &font, origin, x, z, g);
            }
        }
        // Orders given from the level just above or below: thin orange stripes over their cell's
        // fill (`hints`, in the terrain layer, `slice::HINT`), under its edge lines and its sign,
        // so the ground and whatever stands there stay on top; the hover names them (`pick`).
        rs.canvas_item_clear(self.hints);
        let tasks = (bridge.sim().tasks().iter()).map(|t| (t.target, t.kind));
        for (x, z) in slice::off_level_orders(level, tasks, &orders).into_keys() {
            rs.canvas_item_add_rect(self.hints, cell_rect(x, z), color(slice::OFF_LEVEL_STRIPE));
        }
        // The dug ladder a dwarf on a cell stands on: he hides its sign, as he does a ramp's or an
        // item's, and his cell keeps its fill, the ladder's grey-blue.
        let ladder_under = |p: Pos| -> Option<Glyph> {
            if orders.contains(&(p.x, p.z)) {
                return None;
            }
            slice::ladder_glyph(slice::ground(world, known, level, p.x, p.z))
        };
        // Loose items small and quiet, a stockpile's stacks larger and lighter (`slice::LOOSE_SIZE`,
        // `STACK_SIZE`, `stack_color`); a count on large enough cells (`COUNT_MIN_PX`).
        for (&(x, z), &(kind, n)) in &items {
            let ordered = orders.contains(&(x, z));
            let g = look(cell(x, z, Some(Thing::Item(kind)), ordered), x, z);
            let stacked = zoned.contains(&(x, z)) && !ordered;
            let (fg, size) = if stacked {
                (slice::stack_color(g.fg), slice::STACK_SIZE)
            } else {
                (g.fg, slice::LOOSE_SIZE)
            };
            if !ordered {
                rs.canvas_item_add_rect(item, cell_rect(x, z), color(g.bg));
            }
            let xf = Transform2D::from_angle_scale_skew_origin(
                0.0,
                Vector2::splat(size),
                0.0,
                cell_rect(x, z).center(),
            );
            draw_glyph_xf(&mut rs, item, &font, origin, g.ch, xf, color(fg));
            if n > 1 && counts {
                draw_count(&mut rs, item, &font, origin, x, z, n, fg);
            }
        }
        let mut glows = Vec::new();
        if lively {
            self.draw_lively_dwarves(
                &bridge,
                &font,
                origin,
                &orders,
                &zoned,
                &ladder_under,
                &mut glows,
            );
        }
        // Every dwarf of a cell, the digger first (`slice::shared_spots`: side by side when two
        // share it). On a ladder, on the ladder's fill.
        let seen = (bridge.sim().dwarves().iter().enumerate())
            .filter(|_| !lively)
            .filter(|(_, d)| slice::visible_depth(world, level, d.pos).is_some())
            .map(|(i, d)| (i, d.pos, d.activity() == Activity::Digging));
        for (p, here) in slice::shown_dwarves(seen) {
            let ordered = orders.contains(&(p.x, p.z));
            let g = slice::glyph(cell(p.x, p.z, Some(Thing::Dwarf(here[0])), ordered));
            let bg = ladder_under(p).map_or(g.bg, |s| s.bg);
            rs.canvas_item_add_rect(item, cell_rect(p.x, p.z), color(bg));
            let below = slice::visible_depth(world, level, p).unwrap_or(0);
            let size = if below > 0 {
                slice::dwarf_size(below)
            } else {
                1.0
            };
            for (&i, ([dx, dz], k)) in here.iter().zip(slice::shared_spots(here.len())) {
                let fg = slice::glyph(cell(p.x, p.z, Some(Thing::Dwarf(i)), ordered)).fg;
                // Never under `slice::DISC_MIN_PX` on screen: on small cells the disc and its
                // place in a shared cell grow alike, so two sharing it still touch.
                let size = size * slice::disc_grow(px, k);
                let centre = cell_rect(p.x, p.z).center() + Vector2::new(dx, dz) * CELL * size;
                let size = size * k;
                let diameter = slice::DISC_SIZE * CELL * size;
                draw_disc(
                    &mut rs,
                    item,
                    centre,
                    diameter,
                    ring_width(diameter, px),
                    color(fg),
                    px * k >= FACE_MIN_PX,
                );
                let dwarf = &bridge.sim().dwarves()[i];
                if let Some(kind) = dwarf.carrying() {
                    draw_carried(&mut rs, item, &font, origin, kind, below, centre, size, 1.0);
                }
                if slice::asleep(dwarf) {
                    draw_sleep_z(&mut rs, item, &font, origin, centre, size, 1.0);
                }
            }
        }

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
        if let Some((x, z, low, high, stop)) = self.ladder {
            // The ladder tool armed: on each level, the sign the ladder will have there on the
            // orders' orange (its nearest level's, with how far, off its levels); a level where it
            // stops, veiled with a cross.
            if low <= high {
                let y = level.clamp(low, high + 1);
                let g = slice::order_sign(slice::ladder_level_sign(low, high, y));
                let fill = slice::AREA_ORDER[0];
                rs.canvas_item_add_rect(item, cell_rect(x, z), color(fill).with_alpha(AREA_ALPHA));
                draw_glyph(item, &font, origin, x, z, g);
                draw_offset(&mut rs, item, &font, origin, (x, z), y - level);
            }
            if stop.is_some_and(|s| (low > high || s < low || s > high + 1) && s == level) {
                let [veil, rim] = slice::AREA_REMOVE;
                rs.canvas_item_add_rect(item, cell_rect(x, z), color(veil).with_alpha(AREA_ALPHA));
                let cross = Glyph {
                    ch: '×',
                    fg: rim,
                    bg: veil,
                };
                draw_glyph(item, &font, origin, x, z, cross);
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
            draw_offset(&mut rs, item, &font, origin, (low.x, low.z), offset);
        }
        if let Some((at, tint, preview)) = highlight {
            // A ramp preview: the cell's background, the highlight, then the ramp glyph on top.
            let ramp = preview.then(|| {
                slice::glyph(Cell {
                    preview: Some(rgb8(tint)),
                    ..cell(at.x, at.y, None, orders.contains(&(at.x, at.y)))
                })
            });
            let r = cell_rect(at.x, at.y);
            if let Some(g) = ramp {
                rs.canvas_item_add_rect(item, r, color(g.bg));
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
                draw_glyph(item, &font, origin, at.x, at.y, g);
            }
            if lively {
                glows.push((cell_rect(at.x, at.y).center(), tint, HOVER_GLOW));
            }
        }
        if lively {
            for &(x, z) in &orders {
                let order = color(slice::glyph(cell(x, z, None, true)).bg);
                glows.push((cell_rect(x, z).center(), order, ORDER_GLOW));
            }
        } else {
            self.fx.clear();
        }
        drop(bridge);
        self.light(&glows);
        self.draw_usec = start.elapsed().as_micros() as i64;
    }
}

impl Drop for TerrierSlice {
    fn drop(&mut self) {
        for &rid in self.tile_items.iter().chain(&[
            self.hints,
            self.patterns,
            self.edges,
            self.terrain,
            self.glow,
            self.crt,
        ]) {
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
        let level = bridge.view_level();
        let Some(block) = slice::seen_block(bridge.sim().world(), level, cell.x, cell.y) else {
            return dict(&[("hit", false.to_variant())]);
        };
        let column = (cell.x, cell.y);
        let off_order = {
            let (sim, world) = (bridge.sim(), bridge.sim().world());
            let in_column = |p: Pos| (p.x, p.z) == column;
            let shown: Vec<(i32, i32)> = (sim.designations())
                .filter(|&(p, _)| in_column(p) && slice::shown_order(world, level, p))
                .map(|(p, _)| (p.x, p.z))
                .collect();
            let tasks = (sim.tasks().iter())
                .filter(|t| in_column(t.target))
                .map(|t| (t.target, t.kind));
            (slice::off_level_orders(level, tasks, &shown).get(&column))
                .map_or_else(String::new, |&(offset, kind)| {
                    slice::off_level_text(offset, kind)
                })
        };
        pick_dict(
            &mut bridge,
            block,
            &[
                ("cell", cell.to_variant()),
                ("depth", (level - block.y).to_variant()),
                ("off_order", off_order.to_variant()),
            ],
        )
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
    /// `{signs: PackedInt32Array, bg: PackedColorArray, edges: PackedByteArray, full:
    /// PackedByteArray}`, each cell as the terrain layer paints it (`slice::paint`, no order, item
    /// or dwarf over it): its sign (a character code), its fill and its edge lines
    /// (`slice::EDGE_*` bits); and 1 when the block at the level is a full cube (`World::is_full`).
    #[func]
    fn level_cells(&self) -> VarDictionary {
        let bridge = self.sim.bind();
        let (sim, level) = (bridge.sim(), bridge.view_level());
        let world = sim.world();
        let area = Area::whole(world.size());
        let stockpile = sim.stockpile().map(|(c, _)| c);
        let cells = slice::paint(world, sim.known(), bridge.caverns(), level, stockpile, area);
        let signs: PackedInt32Array = cells.iter().map(|c| c.glyph.ch as i32).collect();
        let bg: PackedColorArray = cells.iter().map(|c| color(c.glyph.bg)).collect();
        let edges: PackedByteArray = cells.iter().map(|c| c.edges).collect();
        let full: PackedByteArray = (area.columns())
            .map(|(x, z)| u8::from(world.is_full(Pos::new(x, level, z))))
            .collect();
        dict(&[
            ("signs", signs.to_variant()),
            ("bg", bg.to_variant()),
            ("edges", edges.to_variant()),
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
        self.ladder_hover = (cells.iter_shared())
            .map(|v| Pos::new(v.x, v.y, v.z))
            .collect();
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

    /// Dwarf `index`'s colour on the map (sRGB), his see-through colour in 3D (xray.gd).
    #[func]
    fn dwarf_color(index: i64) -> Color {
        color(slice::dwarf_color(index.max(0) as usize))
    }

    /// The map legend, one entry per sign (`slice::LegendRow`): `{glyph: String, fg: Color, bg:
    /// Color, name, edge: Color (a wall's line along its sample's open side) or null, disc: bool (a
    /// dwarf's disc in `fg`, `draw_dwarf`), hatch: bool (the unknown's), hints: bool (the stripes
    /// of an order and of dug-out space on the next levels, `pattern`), size: float (the sign's,
    /// against the cell's)}`; the unknown's only when the world hides something (`hidden`,
    /// `TerrierSim.caverns`).
    #[func]
    fn legend(hidden: bool) -> Array<VarDictionary> {
        slice::legend(hidden)
            .into_iter()
            .map(|r| {
                dict(&[
                    ("glyph", r.glyph.ch.to_string().to_variant()),
                    ("fg", color(r.glyph.fg).to_variant()),
                    ("bg", color(r.glyph.bg).to_variant()),
                    ("name", r.name.to_variant()),
                    (
                        "edge",
                        r.edge.map_or(Variant::nil(), |c| color(c).to_variant()),
                    ),
                    ("disc", r.disc.to_variant()),
                    ("hatch", r.hatch.to_variant()),
                    ("hints", r.hints.to_variant()),
                    ("size", r.size.to_variant()),
                ])
            })
            .collect()
    }

    /// A dwarf's disc in `color`, `diameter` across, centred on `centre`, added to canvas item
    /// `item` (the legend draws its sample with it); his face only when `face`.
    #[func]
    fn draw_dwarf(item: Rid, centre: Vector2, diameter: f32, color: Color, face: bool) {
        draw_disc(
            &mut RenderingServer::singleton(),
            item,
            centre,
            diameter,
            ring_width(diameter, CELL),
            color,
            face,
        );
    }

    /// One of the map's patterns (`slice::Pattern`), for the legend and the shots: "unknown" (its
    /// hatch), "order" (the stripes of an order on the level just above or below), "above rock"
    /// or "above dirt" (the pale stripes of dug-out space just over solid ground): `{color, period,
    /// width, phase, down}` (pixels on screen; `down`: the lines run down to the right).
    #[func]
    fn pattern(name: GString) -> VarDictionary {
        let (c, p) = match name.to_string().as_str() {
            "unknown" => (slice::UNKNOWN_HATCH, slice::UNKNOWN),
            "order" => (slice::OFF_LEVEL_STRIPE, slice::HINT),
            "above rock" => (slice::above_stripe(BlockKind::Rock), slice::ABOVE),
            "above dirt" => (slice::above_stripe(BlockKind::Dirt), slice::ABOVE),
            other => {
                godot_error!("no pattern '{other}': unknown, order, above rock or above dirt");
                return VarDictionary::new();
            }
        };
        dict(&[
            ("color", color(c).to_variant()),
            ("period", p.period.to_variant()),
            ("width", p.width.to_variant()),
            ("phase", p.phase.to_variant()),
            ("down", p.down.to_variant()),
        ])
    }

    /// A dwarf's disc's least size on screen, pixels, and its ring's (`slice::DISC_MIN_PX`,
    /// `RING_MIN_PX`), for the shots: `Vector2(disc, ring)`.
    #[func]
    fn disc_min_px() -> Vector2 {
        Vector2::new(slice::DISC_MIN_PX, slice::RING_MIN_PX)
    }
}

impl TerrierSlice {
    /// The part of the viewport the map is seen in (`view_rect`, or the whole viewport).
    fn map_view(&self) -> Rect2 {
        if self.view_rect.size.x > 0.0 && self.view_rect.size.y > 0.0 {
            self.view_rect
        } else {
            self.base().get_viewport_rect()
        }
    }

    /// The lively look's dwarves (see lively.rs): every one the map shows, gliding between cells
    /// over their backgrounds (a dug ladder's fill on its cell, `ladder_under`, its sign small in a
    /// corner over him: `draw_under_dwarf`), fading as he leaves or reaches the level; diggers on top. Under
    /// them the reveal covers, sparks and dust; over them the chat signs.
    /// Adds the glow of those on the shown level to `glows`.
    #[allow(clippy::too_many_arguments)]
    fn draw_lively_dwarves(
        &mut self,
        bridge: &TerrierSim,
        font: &Gd<Font>,
        origin: Vector2,
        orders: &[(i32, i32)],
        zoned: &BTreeSet<(i32, i32)>,
        ladder_under: &dyn Fn(Pos) -> Option<Glyph>,
        glows: &mut Vec<(Vector2, Color, f32)>,
    ) {
        let (world, known) = (bridge.sim().world(), bridge.sim().known());
        let level = bridge.view_level();
        let dwarves = bridge.sim().dwarves();
        let item = self.base().get_canvas_item();
        let mut rs = RenderingServer::singleton();
        let dt = self.dt;
        // A cell's size on screen, pixels: a disc drawn smaller than FACE_MIN_PX has no face.
        let px = (self.base().get_global_transform_with_canvas().a.length() * CELL).abs();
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
        let side = bridge.dwarf_offsets();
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
                partner: d.chatting_with().map_or(i, |id| id.0 as usize),
            };
            let pose = self.fx.pose(i, &now, dt);
            if pose.alpha > 0.0 {
                let glyph = |p: Pos| {
                    let g = slice::glyph(Cell {
                        ground: slice::ground(world, known, level, p.x, p.z),
                        thing: Some(Thing::Dwarf(i)),
                        order: orders.contains(&(p.x, p.z)),
                        stockpile: zoned.contains(&(p.x, p.z)),
                        ..Cell::default()
                    });
                    let bg = ladder_under(p).map_or(g.bg, |s| s.bg);
                    Glyph { bg, ..g }
                };
                let (a, b) = (glyph(from), glyph(to));
                let digging = d.activity() == Activity::Digging;
                let fg = mix(a.fg, b.fg, pose.mix).with_alpha(pose.alpha);
                let tiles = [(from, a.bg, pose.tiles[0]), (to, b.bg, pose.tiles[1])];
                let below = now.below[usize::from(pose.mix >= 0.5)];
                let carried = d.carrying().map(|kind| (kind, below));
                shown.push((digging, i, pose, fg, tiles, carried, now.side));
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
        for &(_, i, pose, fg, _, carried, side) in &shown {
            // Never under `slice::DISC_MIN_PX` on screen (the shape's mean size, so a squash or a
            // stretch does not make him pulse): on small cells he grows, and a push aside with
            // him, so two sharing a cell still touch.
            let [sx, sy] = pose.scale;
            let grow = slice::disc_grow(px, (sx * sy).sqrt());
            let [sx, sy] = [sx * grow, sy * grow];
            let push = Vector2::new(side[0], side[1]) * (grow - 1.0);
            let at = Vector2::new(pose.glyph[0], pose.glyph[1]) + push;
            let xf =
                Transform2D::from_angle_scale_skew_origin(0.0, Vector2::new(sx, sy), pose.skew, at);
            rs.canvas_item_add_set_transform(item, xf);
            let face = px * sx.min(sy) >= FACE_MIN_PX;
            let diameter = slice::DISC_SIZE * CELL;
            draw_disc(
                &mut rs,
                item,
                Vector2::ZERO,
                diameter,
                ring_width(diameter, px * sx.min(sy)),
                fg,
                face,
            );
            rs.canvas_item_add_set_transform(item, Transform2D::IDENTITY);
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
        rs.canvas_item_clear(self.glow);
        rs.canvas_item_clear(self.crt);
        let sprite = self.glow_sprite.as_ref().map(|t| t.get_rid());
        if let Some(sprite) = sprite {
            let half = Vector2::splat(GLOW_RADIUS * CELL);
            for &(at, c, strength) in glows {
                rs.canvas_item_add_texture_rect_ex(
                    self.glow,
                    Rect2::new(at - half, half * 2.0),
                    sprite,
                )
                .modulate(c.with_alpha(strength))
                .done();
            }
        }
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
            self.edge_rgba.resize(cells * 4, 0);
            self.pattern_rgba.resize(cells * 4, 0);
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
        let origin = glyph_origin(&font);
        for &i in &stale {
            let area = stamps.area(i);
            let painted = slice::paint(
                world,
                bridge.sim().known(),
                bridge.caverns(),
                level,
                stockpile.iter().copied(),
                area,
            );
            let item = self.tile_items[i];
            rs.canvas_item_clear(item);
            for ((x, z), p) in area.columns().zip(painted) {
                let at = (z * size.x + x) as usize;
                let g = p.glyph;
                self.rgba[at * 4..at * 4 + 4].copy_from_slice(&[g.bg[0], g.bg[1], g.bg[2], 255]);
                // The line's colour and its bits; the pattern's colour and which (PATTERN_SHADER).
                let [r, gr, b] = p.line;
                self.edge_rgba[at * 4..at * 4 + 4].copy_from_slice(&[r, gr, b, p.edges]);
                let ([r, gr, b], which) = match (p.hatch, p.above) {
                    (true, _) => (slice::UNKNOWN_HATCH, 1),
                    (false, Some(pale)) => (pale, 2),
                    (false, None) => ([0; 3], 0),
                };
                self.pattern_rgba[at * 4..at * 4 + 4].copy_from_slice(&[r, gr, b, which]);
                let shown = !p.hatch;
                if shown && !self.known_cells[at] {
                    revealed.push([x, z]);
                }
                self.known_cells[at] = shown;
                draw_glyph(item, &font, origin, x, z, g);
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
        let edge_image = Image::create_from_data(
            size.x,
            size.z,
            false,
            Format::RGBA8,
            &PackedByteArray::from(self.edge_rgba.as_slice()),
        )
        .expect("edge image from matching size and format");
        match self.edge_texture.as_mut() {
            Some(t) if !resized => t.update(&edge_image),
            _ => self.edge_texture = ImageTexture::create_from_image(&edge_image),
        }
        let pattern_image = Image::create_from_data(
            size.x,
            size.z,
            false,
            Format::RGBA8,
            &PackedByteArray::from(self.pattern_rgba.as_slice()),
        )
        .expect("pattern image from matching size and format");
        match self.pattern_texture.as_mut() {
            Some(t) if !resized => t.update(&pattern_image),
            _ => self.pattern_texture = ImageTexture::create_from_image(&pattern_image),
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
            rs.canvas_item_clear(self.edges);
            if let Some(t) = &self.edge_texture {
                rs.canvas_item_add_texture_rect(self.edges, map, t.get_rid());
            }
            rs.canvas_item_clear(self.patterns);
            if let Some(t) = &self.pattern_texture {
                rs.canvas_item_add_texture_rect(self.patterns, map, t.get_rid());
            }
        }
        self.painted_level = Some(level);
        godot_print!(
            "map_repainted level={} tiles={} usec={}",
            level,
            stale.len(),
            start.elapsed().as_micros()
        );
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
        COUNT_SIZE,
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

/// A disc's dark ring, in map units, for a disc `diameter` map units across on cells of `px`
/// pixels: `RING` of it, `slice::RING_MIN_PX` on screen at least.
fn ring_width(diameter: f32, px: f32) -> f32 {
    (RING * diameter).max(slice::RING_MIN_PX * CELL / px.max(1e-3))
}

/// A dwarf's disc (`slice::DISC_SIZE`), `diameter` map units across, centred on `centre`: a dark
/// ring (`slice::DWARF_RING`, `ring` wide, `ring_width`) round his colour `fill`, and with `face`
/// two eyes and a smile in the ring's colour; `fill`'s alpha for all of it (a dwarf fading in or
/// out).
fn draw_disc(
    rs: &mut Gd<RenderingServer>,
    item: Rid,
    centre: Vector2,
    diameter: f32,
    ring: f32,
    fill: Color,
    face: bool,
) {
    let ink = color(slice::DWARF_RING).with_alpha(fill.a);
    let r = diameter / 2.0;
    rs.canvas_item_add_circle_ex(item, centre, r, ink)
        .antialiased(true)
        .done();
    rs.canvas_item_add_circle_ex(item, centre, r - ring, fill)
        .antialiased(true)
        .done();
    if !face {
        return;
    }
    for eye in EYES {
        rs.canvas_item_add_circle_ex(item, centre + eye * diameter, EYE * diameter, ink)
            .antialiased(true)
            .done();
    }
    let at = centre + SMILE_AT * diameter;
    let smile: PackedVector2Array = (0..=8)
        .map(|i| {
            let a = (25.0 + 130.0 * i as f32 / 8.0).to_radians();
            at + Vector2::new(a.cos(), a.sin()) * SMILE * diameter
        })
        .collect();
    rs.canvas_item_add_polyline_ex(item, &smile, &PackedColorArray::from(&[ink][..]))
        .width(SMILE_WIDTH * diameter)
        .antialiased(true)
        .done();
}

/// A pattern (`slice::Pattern`) as `PATTERN_SHADER`'s uniforms take it: (period, width, phase,
/// down).
fn pattern_uniform(p: slice::Pattern) -> Vector4 {
    Vector4::new(p.period, p.width, p.phase, f32::from(u8::from(p.down)))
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
