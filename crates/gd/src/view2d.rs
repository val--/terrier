//! The 2D view: one horizontal level of the world as a Dwarf Fortress-style character map. The
//! glyph table (`slice::glyph`) decides each cell's character and colours; this is its painter.
//! The terrain layer (blocks, trees, boulders) is a canvas item kept between frames and repainted
//! only when the level or the blocks change; queued orders, dwarves and the hover are drawn over
//! it every frame. Reads the shared `TerrierSim`, including the level it shows
//! (`TerrierSim.view_level`, shared with the 3D cutaway).
//! Node units: one cell is `CELL_PX` units, x to the right, z downward.

use std::time::Instant;

use godot::classes::canvas_item::TextureFilter;
use godot::classes::image::Format;
use godot::classes::{CanvasTexture, Font, INode2D, Image, ImageTexture, Node2D, RenderingServer};
use godot::prelude::*;
use terrier_sim::Activity;

use crate::bridge::TerrierSim;
use crate::slice::{self, CELL_PX, Cell, Glyph, Rgb, Thing};
use crate::{dict, pick_dict};

const CELL: f32 = CELL_PX as f32;
/// Glyph size in map units (a cell is `CELL` units square).
const FONT_SIZE: i32 = 8;

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct TerrierSlice {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    /// The map's monospace font (godot/fonts/, DejaVu Sans Mono).
    #[export]
    font: OnEditor<Gd<Font>>,
    /// The terrain layer: a canvas item drawn behind this node's own drawing.
    terrain: Rid,
    /// The cells' backgrounds, one pixel per cell, drawn stretched without filtering.
    backgrounds: Option<Gd<CanvasTexture>>,
    /// (level, world version) the terrain layer shows.
    painted: Option<(i32, u64)>,
    /// The hovered cell, its colour, and whether a ramp tool previews its ramp there.
    highlight: Option<(Vector2i, Color, bool)>,
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for TerrierSlice {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            sim: OnEditor::default(),
            font: OnEditor::default(),
            terrain: Rid::Invalid,
            backgrounds: None,
            painted: None,
            highlight: None,
            base,
        }
    }

    fn ready(&mut self) {
        let mut rs = RenderingServer::singleton();
        self.terrain = rs.canvas_item_create();
        rs.canvas_item_set_parent(self.terrain, self.base().get_canvas_item());
        rs.canvas_item_set_draw_behind_parent(self.terrain, true);
    }

    fn process(&mut self, _delta: f64) {
        // Dwarves and orders change every tick; the terrain layer is kept.
        if self.base().is_visible_in_tree() {
            self.base_mut().queue_redraw();
        }
    }

    fn draw(&mut self) {
        self.repaint_if_stale();
        let sim = self.sim.clone();
        let bridge = sim.bind();
        let (world, known) = (bridge.sim().world(), bridge.sim().known());
        let level = bridge.view_level();
        let size = world.size();
        let font = self.font.clone();
        let item = self.base().get_canvas_item();
        let highlight = self.highlight;
        let mut rs = RenderingServer::singleton();
        let origin = glyph_origin(&font);
        let cell = |x, z, thing, order| Cell {
            ground: slice::ground(world, known, level, x, z),
            thing,
            order,
            preview: None,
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
            .filter(|&(p, _)| slice::seen_block(world, level, p.x, p.z) == Some(p))
            .map(|(p, _)| (p.x, p.z))
            .collect();
        for &(x, z) in &orders {
            put(
                &mut rs,
                item,
                &font,
                origin,
                x,
                z,
                slice::glyph(cell(x, z, None, true)),
            );
        }
        // One `☺` a cell: the dwarf digging there, else the lowest index.
        let seen = (bridge.sim().dwarves().iter().enumerate())
            .filter(|(_, d)| slice::visible_depth(world, level, d.pos).is_some())
            .map(|(i, d)| (i, d.pos, d.activity() == Activity::Digging));
        for (i, p) in slice::shown_dwarves(seen) {
            let on = cell(
                p.x,
                p.z,
                Some(Thing::Dwarf(i)),
                orders.contains(&(p.x, p.z)),
            );
            put(&mut rs, item, &font, origin, p.x, p.z, slice::glyph(on));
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
        }
    }
}

impl Drop for TerrierSlice {
    fn drop(&mut self) {
        if self.terrain.is_valid() {
            RenderingServer::singleton().free_rid(self.terrain);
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
    /// there: `{hit, cell: Vector2i, block: Vector3i, kind, ramp, order_rise, depth, dig_error}`.
    /// The block is the one a click there orders on: the cell's wall, else the block below it.
    /// `depth` is how many levels below the shown level the block is: 0 a wall (or a ramp on the
    /// level), 1 the floor, more a drop. `ramp` and `order_rise` as in `TerrierView.pick`.
    #[func]
    fn pick(&mut self, local: Vector2) -> VarDictionary {
        let at = local / CELL;
        let cell = Vector2i::new(at.x.floor() as i32, at.y.floor() as i32);
        let mut bridge = self.sim.bind_mut();
        let level = bridge.view_level();
        let Some(block) = slice::seen_block(bridge.sim().world(), level, cell.x, cell.y) else {
            return dict(&[("hit", false.to_variant())]);
        };
        pick_dict(
            &mut bridge,
            block,
            &[
                ("cell", cell.to_variant()),
                ("depth", (level - block.y).to_variant()),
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

    /// The map legend, one entry per sign: `{glyph: String, fg: Color, bg: Color, name}`.
    #[func]
    fn legend() -> Array<VarDictionary> {
        slice::legend()
            .into_iter()
            .map(|(g, name)| {
                dict(&[
                    ("glyph", g.ch.to_string().to_variant()),
                    ("fg", color(g.fg).to_variant()),
                    ("bg", color(g.bg).to_variant()),
                    ("name", name.to_variant()),
                ])
            })
            .collect()
    }
}

impl TerrierSlice {
    fn repaint_if_stale(&mut self) {
        let sim = self.sim.clone();
        let bridge = sim.bind();
        let level = bridge.view_level();
        let state = (level, bridge.world_version());
        if self.painted == Some(state) {
            return;
        }
        let start = Instant::now();
        let world = bridge.sim().world();
        let size = world.size();
        let glyphs = slice::paint(world, bridge.sim().known(), level);
        let rgba: Vec<u8> = glyphs
            .iter()
            .flat_map(|g| [g.bg[0], g.bg[1], g.bg[2], 255])
            .collect();
        let image = Image::create_from_data(
            size.x,
            size.z,
            false,
            Format::RGBA8,
            &PackedByteArray::from(rgba),
        )
        .expect("background image from matching size and format");
        let backgrounds = self.backgrounds.get_or_insert_with(|| {
            let mut t = CanvasTexture::new_gd();
            t.set_texture_filter(TextureFilter::NEAREST);
            t
        });
        match backgrounds.get_diffuse_texture() {
            Some(t) => t.cast::<ImageTexture>().update(&image),
            None => {
                backgrounds.set_diffuse_texture(ImageTexture::create_from_image(&image).as_ref())
            }
        }

        let font = self.font.clone();
        let origin = glyph_origin(&font);
        let mut rs = RenderingServer::singleton();
        rs.canvas_item_clear(self.terrain);
        let map = Rect2::new(
            Vector2::ZERO,
            Vector2::new(size.x as f32 * CELL, size.z as f32 * CELL),
        );
        rs.canvas_item_add_texture_rect(self.terrain, map, backgrounds.get_rid());
        for (i, g) in glyphs.into_iter().enumerate() {
            let (x, z) = (i as i32 % size.x, i as i32 / size.x);
            draw_glyph(self.terrain, &font, origin, x, z, g);
        }
        self.painted = Some(state);
        godot_print!(
            "map_repainted level={} usec={}",
            level,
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
