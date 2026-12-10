//! The 2D view: one horizontal level of the world as a flat map (see `slice`), with dig
//! markers, trees, boulders, the dwarf and the hover highlight drawn on top. Reads the shared
//! `TerrierSim`, including the level it shows (`TerrierSim.view_level`, shared with the 3D
//! cutaway); the terrain image is repainted only when the level or the blocks change.
//! Node units: one cell is `CELL_PX` units, x to the right, z downward.

use std::time::Instant;

use godot::classes::canvas_item::TextureFilter;
use godot::classes::image::Format;
use godot::classes::{INode2D, Image, ImageTexture, Node2D};
use godot::prelude::*;
use terrier_sim::{Activity, Dir, ObjectKind, Pos};

use crate::bridge::TerrierSim;
use crate::slice::{self, CELL_PX};
use crate::tool::nearest_side;
use crate::{dict, dir_vector, ramp_vector, to_v3i};

const CELL: f32 = CELL_PX as f32;
const MARKER: Color = Color::from_rgba(1.0, 0.5, 0.05, 0.55);

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct TerrierSlice {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    texture: Option<Gd<ImageTexture>>,
    /// (level, world version) the texture shows.
    painted: Option<(i32, u64)>,
    /// Trees and boulders seen from the painted level: kind, cell, depth below the level, variant.
    visible_objects: Vec<(ObjectKind, Pos, i32, usize)>,
    /// The hovered cell, its colour, and the direction of the ramp an order there would carve.
    highlight: Option<(Vector2i, Color, Option<Dir>)>,
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for TerrierSlice {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            sim: OnEditor::default(),
            texture: None,
            painted: None,
            visible_objects: Vec::new(),
            highlight: None,
            base,
        }
    }

    fn ready(&mut self) {
        self.base_mut().set_texture_filter(TextureFilter::NEAREST);
    }

    fn process(&mut self, _delta: f64) {
        // The dwarf moves every frame; the terrain itself is one cached texture.
        if self.base().is_visible_in_tree() {
            self.base_mut().queue_redraw();
        }
    }

    fn draw(&mut self) {
        self.repaint_if_stale();
        let sim = self.sim.clone();
        let bridge = sim.bind();
        let world = bridge.sim().world();
        let size = world.size();
        let map = Rect2::new(
            Vector2::ZERO,
            Vector2::new(size.x as f32 * CELL, size.z as f32 * CELL),
        );
        let level = bridge.view_level();
        let texture = self.texture.clone();
        let objects = self.visible_objects.clone();
        let highlight = self.highlight;
        let mut canvas = self.base_mut();
        if let Some(texture) = &texture {
            canvas.draw_texture_rect(texture, map, false);
        }
        canvas
            .draw_rect_ex(map.grow(1.0), Color::from_rgba(0.06, 0.08, 0.1, 1.0))
            .filled(false)
            .width(2.0)
            .done();

        for (p, carve) in bridge.sim().designations() {
            if slice::seen_block(world, level, p.x, p.z) == Some(p) {
                let r = cell_rect(p.x, p.z).grow(-0.5);
                canvas.draw_rect(r, MARKER);
                canvas
                    .draw_rect_ex(r, MARKER.with_alpha(1.0))
                    .filled(false)
                    .width(1.0)
                    .done();
                if let Some(rise) = carve {
                    wedge(&mut canvas, p.x, p.z, rise, MARKER.with_alpha(1.0));
                }
            }
        }

        for &(kind, p, depth, variant) in &objects {
            let c = cell_centre(p.x as f32 + 0.5, p.z as f32 + 0.5);
            let k = 1.0 - 0.06 * depth.min(5) as f32; // further down looks a little smaller
            match kind {
                ObjectKind::Tree if variant % 2 == 0 => {
                    blob(
                        &mut canvas,
                        c,
                        0.42 * k,
                        rgb(0x4f9a43, depth),
                        rgb(0x2f5f2a, depth),
                    );
                    dot(
                        &mut canvas,
                        c + offset(0.12, -0.12),
                        0.2 * k,
                        0x5fae4e,
                        depth,
                    );
                }
                ObjectKind::Tree => {
                    blob(
                        &mut canvas,
                        c,
                        0.4 * k,
                        rgb(0x3f7f4a, depth),
                        rgb(0x24502d, depth),
                    );
                    dot(&mut canvas, c, 0.24 * k, 0x4a8f55, depth);
                    dot(&mut canvas, c, 0.09 * k, 0x5fae4e, depth);
                }
                ObjectKind::Boulder => {
                    blob(
                        &mut canvas,
                        c,
                        0.32 * k,
                        rgb(0x9a9a96, depth),
                        rgb(0x5c5c58, depth),
                    );
                    dot(
                        &mut canvas,
                        c + offset(0.08, -0.08),
                        0.15 * k,
                        0xb4b4ae,
                        depth,
                    );
                }
            }
        }

        for (i, d) in bridge.sim().dwarves().iter().enumerate() {
            let Some(depth) = slice::visible_depth(world, level, d.pos) else {
                continue;
            };
            let at = bridge.dwarf_position(i as i64);
            let look = bridge.dwarf_facing(i as i64);
            let f = Vector2::new(look.x, look.z);
            let c = cell_centre(at.x, at.z);
            if d.activity() == Activity::Digging {
                canvas
                    .draw_line_ex(c, c + f * 0.62 * CELL, rgb(0x8a6440, depth))
                    .width(0.12 * CELL)
                    .done();
                dot(&mut canvas, c + f * 0.62 * CELL, 0.1, 0xc8ccd4, depth);
            }
            // Bigger than a tree trunk's footprint so the one dwarf is easy to spot.
            blob(
                &mut canvas,
                c,
                0.46,
                rgb(0x3d6fb6, depth),
                rgb(0xf4f1ea, depth),
            );
            dot(&mut canvas, c, 0.26, 0xf2c9a0, depth);
            dot(&mut canvas, c + f * 0.18 * CELL, 0.15, 0xf4f1ea, depth);
            dot(&mut canvas, c - f * 0.06 * CELL, 0.14, 0xd9473b, depth);
        }

        if let Some((cell, color, rise)) = highlight {
            let r = cell_rect(cell.x, cell.y);
            canvas.draw_rect(r, color);
            canvas
                .draw_rect_ex(r, color.with_alpha(1.0))
                .filled(false)
                .width(1.0)
                .done();
            if let Some(rise) = rise {
                wedge(&mut canvas, cell.x, cell.y, rise, color.with_alpha(1.0));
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

    /// The shown level: `TerrierSim.view_level`, which both views share.
    #[func]
    fn level(&self) -> i32 {
        self.sim.bind().view_level()
    }

    /// Shows another level (in both views), clamped to the world's height.
    #[func]
    fn set_level(&mut self, level: i32) {
        self.sim.bind_mut().set_view_level(level);
    }

    /// The cell under a point in this node's coordinates and what the current tool would do
    /// there: `{hit, cell: Vector2i, block: Vector3i, kind, ramp, order_rise, depth, dig_error}`.
    /// The block is the one a click there orders on: the cell's wall, else the block below it.
    /// `depth` is how many levels below the shown level the block is: 0 a wall (or a ramp on the
    /// level), 1 the floor, more a drop. `ramp` and `order_rise` as in `TerrierView.pick`; for
    /// `order_rise` the side pointed at is the edge of the cell nearest to the point.
    #[func]
    fn pick(&mut self, local: Vector2) -> VarDictionary {
        let at = local / CELL;
        let cell = Vector2i::new(at.x.floor() as i32, at.y.floor() as i32);
        let mut bridge = self.sim.bind_mut();
        let level = bridge.view_level();
        let Some(block) = slice::seen_block(bridge.sim().world(), level, cell.x, cell.y) else {
            return dict(&[("hit", false.to_variant())]);
        };
        let side = nearest_side(at.x - cell.x as f32, at.y - cell.y as f32);
        let order = bridge.tool_kind().order(side);
        let kind = format!("{:?}", bridge.sim().world().get(block));
        let ramp = ramp_vector(bridge.sim().world(), block);
        let error = bridge.check_order(block, order).err();
        dict(&[
            ("hit", true.to_variant()),
            ("cell", cell.to_variant()),
            ("block", to_v3i(block).to_variant()),
            ("kind", kind.to_variant()),
            ("ramp", ramp.to_variant()),
            (
                "order_rise",
                order.ramp().map_or(Vector3i::ZERO, dir_vector).to_variant(),
            ),
            ("depth", (level - block.y).to_variant()),
            (
                "dig_error",
                error.map_or(String::new(), |e| e.to_string()).to_variant(),
            ),
        ])
    }

    /// Highlights a cell in `color`, or nothing when `on` is false; with a wedge pointing up the
    /// ramp an order there would carve when `rise` (a pick's `order_rise`) is not zero.
    #[func]
    fn set_highlight(&mut self, on: bool, cell: Vector2i, color: Color, rise: Vector3i) {
        let rise = Dir::ALL
            .into_iter()
            .find(|d| rise.y == 0 && d.delta() == (rise.x, rise.z));
        self.highlight = on.then_some((cell, color, rise));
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
        let img = slice::paint(world, level);
        let image = Image::create_from_data(
            img.width as i32,
            img.height as i32,
            false,
            Format::RGBA8,
            &PackedByteArray::from(img.rgba),
        )
        .expect("map image from matching size and format");
        match &mut self.texture {
            Some(texture) => texture.update(&image),
            None => self.texture = ImageTexture::create_from_image(&image),
        }
        self.visible_objects = world
            .objects()
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                slice::visible_depth(world, level, o.pos).map(|d| (o.kind, o.pos, d, i))
            })
            .collect();
        self.painted = Some(state);
        godot_print!(
            "map_repainted level={} usec={}",
            level,
            start.elapsed().as_micros()
        );
    }
}

fn cell_rect(x: i32, z: i32) -> Rect2 {
    Rect2::new(
        Vector2::new(x as f32 * CELL, z as f32 * CELL),
        Vector2::new(CELL, CELL),
    )
}

/// Map point of a world (x, z) position.
fn cell_centre(x: f32, z: f32) -> Vector2 {
    Vector2::new(x * CELL, z * CELL)
}

/// A wedge seen from above in cell `(x, z)`: a triangle from the cell's low side up to a point at
/// its high side, the side `rise` points to (like the map's ramp chevrons, pointing uphill).
fn wedge(canvas: &mut Node2D, x: i32, z: i32, rise: Dir, color: Color) {
    let c = cell_centre(x as f32 + 0.5, z as f32 + 0.5);
    let (dx, dz) = rise.delta();
    let up = Vector2::new(dx as f32, dz as f32) * (0.38 * CELL);
    let across = Vector2::new(-up.y, up.x);
    let points = PackedVector2Array::from(&[c + up, c - up + across, c - up - across][..]);
    canvas.draw_colored_polygon(&points, color.with_alpha(color.a * 0.85));
}

fn offset(dx: f32, dz: f32) -> Vector2 {
    Vector2::new(dx * CELL, dz * CELL)
}

/// sRGB colour, faded like the ground it stands on (`depth` levels below the shown level
/// stands on ground `depth + 1` down).
fn rgb(hex: u32, depth: i32) -> Color {
    let c = [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    ];
    let c = slice::fogged(c, depth + 1);
    Color::from_rgba(c[0], c[1], c[2], 1.0)
}

/// Filled circle with an outline ring; radius in cells.
fn blob(canvas: &mut Node2D, c: Vector2, radius: f32, fill: Color, ring: Color) {
    canvas.draw_circle(c, radius * CELL, fill);
    canvas
        .draw_circle_ex(c, radius * CELL, ring)
        .filled(false)
        .width(0.07 * CELL)
        .antialiased(true)
        .done();
}

fn dot(canvas: &mut Node2D, c: Vector2, radius: f32, hex: u32, depth: i32) {
    canvas.draw_circle(c, radius * CELL, rgb(hex, depth));
}
