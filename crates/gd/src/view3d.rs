//! The 3D view: one mesh per 16³ chunk, rebuilt only for chunks the sim changed, and ray
//! picking. Reads the world from the shared `TerrierSim`; does nothing while not synced.
//!
//! Level mode (the level cutaway) shows the world up to the shared view level only, cut
//! `mesher::CUT_HEIGHT` into it, as the 2D map shows it. A level change rebuilds nothing but one
//! small mesh: the chunk meshes switch to a shader that drops the faces of blocks above the level
//! (each vertex carries its block's level) and cuts the level's own blocks at the cut height,
//! and cap meshes close the cut blocks with a dark top (`mesher::build_caps`), one per tile of
//! columns (`tiles`), rebuilt only when a change can show in it (all of them on a level change).
//! Whole-world mode (the default) is the plain material, as before.
//! The cut style (`cut_style.rs`, `set_cut_style`) picks the caps' colour and contour, the floor
//! grid and depth fade of the cut shader, and the depth marks written over
//! narrow deep openings (`mesher::deep_openings`, one `Label3D` each).
//!
//! The ramp tools' hover preview (`set_ramp_preview`): the chunks around the hovered block and
//! the caps are meshed from a copy of the world with the order done (`sim::world_after`), so the
//! future ramp stands in the space it will occupy, with the walls the order would bare around it,
//! cut by the level like any ramp; main.gd lays a translucent yellow wedge over it (`ramp_wedge`,
//! as over its queued ramp orders). Queued orders do not change the terrain: it shows the world as
//! it is (main.gd marks them).

use std::collections::{BTreeSet, HashMap};
use std::time::Instant;

use godot::classes::base_material_3d::{BillboardMode, Flags, ShadingMode, Transparency};
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::label_3d::DrawFlags;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, INode3D, Label3D, Material, MeshInstance3D, Node3D, QuadMesh, Shader,
    ShaderMaterial, StandardMaterial3D,
};
use godot::prelude::*;
use terrier_sim::sim::world_after;
use terrier_sim::{ChunkPos, Dir, Known, OrderKind, Pos, World};

use crate::bridge::TerrierSim;
use crate::cut_style::{self, CutStyle};
use crate::mesher::{self, CUT_HEIGHT, TreeClip};
use crate::slice;
use crate::tiles::TileStamps;
use crate::{dict, pick_dict, to_v3i};

/// The chunk material in level mode: `StandardMaterial3D` with sRGB vertex colours and roughness
/// 0.95 (the whole-world material), plus the cut, and the cut style's floor grid and depth fade
/// (`CutStyle::grid`, `CutStyle::depth_fade`; both off in the current style). `UV.x` is the
/// vertex's block level, `UV.y` 1 on a ramp's faces (`mesher::MeshData::ramps`).
const CUT_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;

// Blocks above `level` are dropped whole: their faces collapse to a point, so they cost no
// fragments and cast no shadow. The faces left are cut at the height `cut_y`, but for those of
// the level's own ramps: their low end is on the level's floor, they lead up out of it, so they
// stay whole (the caps add their sides that cut blocks hid, `mesher::build_caps`).
uniform float level = 0.0;
uniform float cut_y = 0.4;
// Tile lines on the floors (the tops of the blocks one level down and lower): how much they
// darken.
uniform float grid = 0.0;
// Under the level's floor, the depth fade (`cut_style::depth_factor`, which sets `steps` and
// `cool`): by steps, so one, two and three or more levels down read apart (the tops of blocks are
// whole levels down, walls go from step to step). Each step keeps that much of the perceived
// brightness (sRGB), cooled with depth. Every factor is at most 1 and the specular reflection
// fades as much (the sky's reflection would otherwise lift the dark floors to a pale haze): the
// fade only ever darkens.
uniform bool depth_fade = false;
uniform vec3 steps = vec3(1.0);
uniform vec3 cool = vec3(1.0);

varying vec3 world_pos;
varying float floor_top;
varying float whole;

void vertex() {
	if (UV.x > level + 0.5) {
		VERTEX = vec3(0.0);
	}
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	floor_top = (UV.x < level - 0.5 && NORMAL.y > 0.9) ? 1.0 : 0.0;
	whole = (UV.y > 0.5 && abs(UV.x - level) < 0.5) ? 1.0 : 0.0;
	if (!OUTPUT_IS_SRGB) {
		COLOR.rgb = mix(pow((COLOR.rgb + vec3(0.055)) * (1.0 / (1.0 + 0.055)), vec3(2.4)),
				COLOR.rgb * (1.0 / 12.92), lessThan(COLOR.rgb, vec3(0.04045)));
	}
}

void fragment() {
	if (world_pos.y > cut_y && whole < 0.5) {
		discard;
	}
	vec3 albedo = COLOR.rgb;
	// Derivatives outside the branches (they are undefined in non-uniform control flow).
	vec2 px = abs(fract(world_pos.xz + 0.5) - 0.5) / max(fwidth(world_pos.xz), vec2(1e-5));
	if (grid > 0.0 && floor_top > 0.5) {
		albedo *= 1.0 - grid * (1.0 - clamp(min(px.x, px.y) - 0.5, 0.0, 1.0));
	}
	float keep = 1.0;
	float depth = clamp(level - world_pos.y, 0.0, 3.0);
	if (depth_fade && depth > 0.0) {
		float b = depth < 1.0 ? mix(1.0, steps.x, depth)
				: depth < 2.0 ? mix(steps.x, steps.y, depth - 1.0)
				: mix(steps.y, steps.z, depth - 2.0);
		keep = pow(b, 2.2);
		albedo *= keep * mix(vec3(1.0), cool, depth / 3.0);
	}
	ALBEDO = albedo;
	ROUGHNESS = 0.95;
	SPECULAR = 0.5 * keep;
}
"#;

/// Ramp orders shown done, as (target, rise): the hover preview's, if any.
type Carves = Vec<(Pos, Dir)>;

/// What the caps show in level mode: (level, cut style, carves). Each tile shows it as the world
/// was at its stamp (`TerrierSim::tile_stamps`).
type Cut = (i32, CutStyle, Carves);

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct TerrierView {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    chunk_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    material: Gd<StandardMaterial3D>,
    cut_material: Gd<ShaderMaterial>,
    /// The caps' material in A and B: `material`, but receiving no shadow. Nothing above the cut
    /// is left to cast one; the caps' own (they cast onto the floor) banded them across the screen
    /// at a shadow split.
    cap_material: Gd<StandardMaterial3D>,
    /// The caps, one mesh per tile, with each one's cap count and stamp as built.
    cap_tiles: Vec<(Gd<MeshInstance3D>, i64, u64)>,
    /// The depth badges over deep hollows (`CutStyle::depth_marks`), kept for reuse; the unused
    /// ones hidden.
    depth_marks: Vec<DepthBadge>,
    level_mode: bool,
    cut_style: CutStyle,
    /// What the caps show: `None` the whole world, else the cut.
    shown_cut: Option<Cut>,
    /// The ramp preview asked for (`set_ramp_preview`): the block a ramp order would carve and
    /// the direction the ramp would rise towards.
    preview: Option<(Pos, Dir)>,
    /// The carves the chunk meshes show, with the world version they were made for, and the
    /// chunks meshed for them (to mesh again when they go).
    shown_carves: (Carves, u64),
    preview_chunks: Vec<ChunkPos>,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for TerrierView {
    fn init(base: Base<Node3D>) -> Self {
        let plain = || {
            let mut material = StandardMaterial3D::new_gd();
            material.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
            material.set_flag(Flags::SRGB_VERTEX_COLOR, true);
            material.set_roughness(0.95);
            material
        };
        let material = plain();
        let mut cap_material = plain();
        cap_material.set_flag(Flags::DONT_RECEIVE_SHADOWS, true);
        let mut shader = Shader::new_gd();
        shader.set_code(CUT_SHADER);
        let mut cut_material = ShaderMaterial::new_gd();
        cut_material.set_shader(&shader);
        for (name, value) in [
            ("steps", cut_style::DEPTH_STEPS),
            ("cool", cut_style::DEPTH_COOL),
        ] {
            cut_material.set_shader_parameter(name, &Vector3::from_array(value).to_variant());
        }
        Self {
            sim: OnEditor::default(),
            chunk_nodes: HashMap::new(),
            material,
            cut_material,
            cap_material,
            cap_tiles: Vec::new(),
            depth_marks: Vec::new(),
            level_mode: false,
            cut_style: CutStyle::default(),
            shown_cut: None,
            preview: None,
            shown_carves: (Vec::new(), 0),
            preview_chunks: Vec::new(),
            base,
        }
    }
}

#[godot_api]
impl TerrierView {
    /// Rebuilds the meshes of every chunk changed since the last call (all of them the first
    /// time), then brings the cutaway up to date (the shared level and level mode). Returns
    /// `{chunks, usec, cut_usec, caps}`: `cut_usec` is the cutaway's update, -1 when it had
    /// nothing to do, `caps` its cap count. Call each frame while the 3D view is shown; changes
    /// made while it is hidden wait here until then.
    #[func]
    fn sync_terrain(&mut self) -> VarDictionary {
        let start = Instant::now();
        let mut sim = self.sim.clone();
        let mut bridge = sim.bind_mut();
        let mut chunks = bridge.take_changed_chunks();
        let version = bridge.world_version();
        let carves: Carves = self.preview.into_iter().collect();
        let wanted_cut = self
            .level_mode
            .then(|| (bridge.view_level(), self.cut_style, carves.clone()));
        let carves_changed = (&carves, version) != (&self.shown_carves.0, self.shown_carves.1);
        let cut_tiles = self.stale_cut_tiles(bridge.tile_stamps(), &wanted_cut);
        // The world as the chunks and caps show it: with the carves done. Copied only when
        // something is to be meshed.
        let needed = !chunks.is_empty() || carves_changed || !cut_tiles.is_empty();
        // A ramp up and a ramp down rising the same way carve the same blocks.
        let after = (needed && !carves.is_empty()).then(|| {
            let orders: Vec<(Pos, OrderKind)> = (carves.iter())
                .map(|&(p, rise)| (p, OrderKind::RampUp(rise)))
                .collect();
            world_after(bridge.sim().world(), &orders).0
        });
        let world = after.as_ref().unwrap_or(bridge.sim().world());
        if carves_changed {
            chunks.extend(self.preview_chunks.drain(..));
            let cells: Vec<Pos> = carves.iter().flat_map(|&(p, _)| [p, p.up()]).collect();
            self.preview_chunks = chunks_around(world, &cells);
            chunks.extend(self.preview_chunks.iter().copied());
            self.shown_carves = (carves, version);
        }
        let override_material = self.override_material();
        for &chunk in &chunks {
            let data = mesher::build_chunk(world, chunk);
            let mesh = to_array_mesh(&data, &self.material.clone().upcast());
            let mut node = match self.chunk_nodes.get(&chunk) {
                Some(node) => node.clone(),
                None => {
                    let mut node = MeshInstance3D::new_alloc();
                    node.set_name(&format!("chunk_{}_{}_{}", chunk.x, chunk.y, chunk.z));
                    node.set_material_override(override_material.as_ref());
                    self.base_mut().add_child(&node);
                    self.chunk_nodes.insert(chunk, node.clone());
                    node
                }
            };
            match mesh {
                Some(mesh) => node.set_mesh(&mesh),
                None => node.set_mesh(Option::<&Gd<ArrayMesh>>::None),
            }
        }
        let usec = start.elapsed().as_micros() as i64;
        let (mut cut_usec, mut caps) = (-1, 0);
        if !cut_tiles.is_empty() {
            let start = Instant::now();
            let stamps = bridge.tile_stamps();
            caps = self.show_cut(world, bridge.sim().known(), stamps, wanted_cut, &cut_tiles);
            cut_usec = start.elapsed().as_micros() as i64;
        }
        dict(&[
            ("chunks", (chunks.len() as i64).to_variant()),
            ("usec", usec.to_variant()),
            ("cut_usec", cut_usec.to_variant()),
            ("caps", caps.to_variant()),
        ])
    }

    /// The ramp tools' hover preview: with `on`, the chunks around `block` and the caps show the
    /// world as a ramp order there would leave it, the ramp rising towards `rise` (a unit
    /// horizontal Vector3i) and the block above cleared when solid; off, the world as it is.
    /// Applied at the next `sync_terrain`. Nothing shows where the order could not be done.
    #[func]
    fn set_ramp_preview(&mut self, on: bool, block: Vector3i, rise: Vector3i) {
        let dir = Dir::ALL.into_iter().find(|d| d.delta() == (rise.x, rise.z));
        self.preview = match dir {
            Some(d) if on => Some((Pos::new(block.x, block.y, block.z), d)),
            _ => None,
        };
    }

    /// Level mode: the world cut at the shared level (`TerrierSim.view_level`), or the whole
    /// world. Applied at the next `sync_terrain`.
    #[func]
    fn set_level_mode(&mut self, on: bool) {
        self.level_mode = on;
    }

    #[func]
    fn level_mode(&self) -> bool {
        self.level_mode
    }

    /// How level mode draws the cut (`cut_style.rs`): "B" (the default), "A" or "current", any
    /// case. Applied at the next `sync_terrain`. False, and nothing changes, for another name.
    #[func]
    fn set_cut_style(&mut self, name: GString) -> bool {
        match CutStyle::parse(&name.to_string()) {
            Some(style) => {
                self.cut_style = style;
                true
            }
            None => false,
        }
    }

    /// The cut style's name (see `set_cut_style`).
    #[func]
    fn cut_style(&self) -> GString {
        self.cut_style.name().into()
    }

    /// The depth fade's factor `depth` whole levels under the shown level's floor, in the current
    /// style (`cut_style::depth_factor`; white without a fade, 0 and less at the floor), as a
    /// linear colour to multiply by: main.gd darkens the props standing there with it.
    #[func]
    fn depth_fade_color(&self, depth: i32) -> Color {
        if !self.cut_style.depth_fade() {
            return Color::WHITE;
        }
        let [r, g, b] = cut_style::depth_factor(depth as f32);
        Color::from_rgb(r, g, b)
    }

    /// The name of the style after the current one (the F5 cycle).
    #[func]
    fn next_cut_style(&self) -> GString {
        self.cut_style.next().name().into()
    }

    /// Height of the cut in level mode, in world units; the world's height otherwise.
    #[func]
    fn cut_height(&self) -> f32 {
        let bridge = self.sim.bind();
        if self.level_mode {
            bridge.view_level() as f32 + CUT_HEIGHT
        } else {
            bridge.sim().world().size().y as f32
        }
    }

    /// How the level cut draws a tree standing on `base`, `height` levels tall
    /// (`mesher::tree_clip`): -INF when it is hidden, INF when it is whole, else the height
    /// above which it is greyed (the cut's).
    #[func]
    fn tree_clip(&self, base: Vector3i, height: i32) -> f32 {
        let level = self.level_mode.then(|| self.sim.bind().view_level());
        match mesher::tree_clip(base.y, height, level) {
            TreeClip::Hidden => f32::NEG_INFINITY,
            TreeClip::Whole => f32::INFINITY,
            TreeClip::GreyedAbove(y) => y,
        }
    }

    /// The ghost terrain (main.gd `_update_ghost`): `material` drawn over the chunks as a second
    /// pass in level mode (the cut material's next pass), or none.
    #[func]
    fn set_ghost(&mut self, material: Option<Gd<Material>>) {
        self.cut_material.set_next_pass(material.as_ref());
    }

    /// The wedge main.gd lays over the ramp on `block` rising towards `rise` (a unit horizontal
    /// Vector3i), or over the ramp an order there carves: `mesher::ramp_wedge`, every face moved
    /// out by `margin`, in `material`. In level mode it follows the ramps' cut rule: a ramp of
    /// the shown level is whole (it leads up out of the level), one above it is cut `cut_margin`
    /// over the level cut (its slope below the cut, flat at the cut above it; empty when the cut
    /// is under the block). An empty mesh for another `rise`.
    #[func]
    fn ramp_wedge(
        &self,
        block: Vector3i,
        rise: Vector3i,
        margin: f32,
        cut_margin: f32,
        material: Gd<Material>,
    ) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(d) = Dir::ALL.into_iter().find(|d| d.delta() == (rise.x, rise.z)) else {
            return mesh;
        };
        let mut top = block.y as f32 + 1.0 + margin;
        if self.level_mode && block.y != self.sim.bind().view_level() {
            top = top.min(self.cut_height() + cut_margin);
        }
        let p = Pos::new(block.x, block.y, block.z);
        let (positions, normals) = mesher::ramp_wedge(p, d, margin, top);
        if positions.is_empty() {
            return mesh;
        }
        let v3 = |v: Vec<[f32; 3]>| {
            PackedVector3Array::from(
                v.into_iter()
                    .map(|p| Vector3::new(p[0], p[1], p[2]))
                    .collect::<Vec<_>>(),
            )
        };
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(
            ArrayType::VERTEX.ord() as usize,
            &v3(positions).to_variant(),
        );
        arrays.set(ArrayType::NORMAL.ord() as usize, &v3(normals).to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh.surface_set_material(0, &material);
        mesh
    }

    /// First block under a ray (in level mode, the first one not cut away), with what the current
    /// tool would do there: `{hit, block: Vector3i, normal: Vector3i, kind, ramp, order_rise,
    /// dig_error}`. `ramp`: the direction the block rises towards if it is a ramp, as a unit
    /// Vector3i, zero for a cube. `order_rise`: for the ramp tools, the direction the ramp the
    /// order carves would rise towards (proposed by `TerrierSim::tool_order`, turned by R), zero
    /// otherwise. `dig_error`: empty if the order can be given. Cheap enough to call every frame:
    /// the checks are cached until the world, the orders or a dwarf's cell change. Picks the
    /// world as it is, not the preview.
    #[func]
    fn pick(&mut self, origin: Vector3, direction: Vector3) -> VarDictionary {
        let dir = direction.normalized();
        let ceiling = self.cut_height();
        let mut bridge = self.sim.bind_mut();
        let o = [origin.x, origin.y, origin.z];
        let d = [dir.x, dir.y, dir.z];
        let Some(hit) = bridge.sim().world().raycast_below(o, d, 1000.0, ceiling) else {
            return dict(&[("hit", false.to_variant())]);
        };
        pick_dict(
            &mut bridge,
            hit.block,
            &[("normal", to_v3i(hit.normal).to_variant())],
        )
    }
}

impl TerrierView {
    fn override_material(&self) -> Option<Gd<ShaderMaterial>> {
        self.level_mode.then(|| self.cut_material.clone())
    }

    /// The tiles of the cut to build again for `wanted` (see `shown_cut`): those whose stamp moved
    /// since they were built and those around the carves shown or to show, or all of them for
    /// another level, cut style or world; any, to hide them, when the cut goes. None when the cut
    /// shown is up to date.
    fn stale_cut_tiles(&self, stamps: &TileStamps, wanted: &Option<Cut>) -> Vec<usize> {
        let all = || (0..stamps.stamps().len()).collect();
        let (Some(w), Some(shown)) = (wanted, &self.shown_cut) else {
            return if wanted.is_some() != self.shown_cut.is_some() {
                all()
            } else {
                Vec::new()
            };
        };
        if (w.0, w.1) != (shown.0, shown.1) || self.cap_tiles.len() != stamps.stamps().len() {
            return all();
        }
        let mut stale: BTreeSet<usize> = (self.cap_tiles.iter().zip(stamps.stamps()))
            .enumerate()
            .filter(|(_, ((_, _, built), stamp))| built != *stamp)
            .map(|(i, _)| i)
            .collect();
        if w.2 != shown.2 {
            for &(p, _) in w.2.iter().chain(&shown.2) {
                stale.extend(stamps.near(p.x, p.z));
            }
        }
        stale.into_iter().collect()
    }

    /// Shows `cut` (see `shown_cut`) of `world`, building the caps of its `tiles` again (all of
    /// them when it changes level or style); returns the number of caps.
    fn show_cut(
        &mut self,
        world: &World,
        known: &Known,
        stamps: &TileStamps,
        cut: Option<Cut>,
        tiles: &[usize],
    ) -> i64 {
        if cut.is_some() != self.shown_cut.is_some() {
            let material = self.override_material();
            for node in self.chunk_nodes.values_mut() {
                node.set_material_override(material.as_ref());
            }
        }
        self.shown_cut = cut.clone();
        let Some((level, style, _)) = cut else {
            for (node, _, _) in &mut self.cap_tiles {
                node.set_visible(false);
            }
            self.show_depth_marks(&[], 0);
            return 0;
        };
        for (name, value) in [
            ("level", (level as f32).to_variant()),
            ("cut_y", (level as f32 + CUT_HEIGHT).to_variant()),
            ("grid", style.grid().to_variant()),
            ("depth_fade", style.depth_fade().to_variant()),
        ] {
            self.cut_material.set_shader_parameter(name, &value);
        }
        let count = stamps.stamps().len();
        while self.cap_tiles.len() < count {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name(&format!("level_caps_{}", self.cap_tiles.len()));
            self.base_mut().add_child(&node);
            self.cap_tiles.push((node, 0, 0));
        }
        for (mut node, _, _) in self.cap_tiles.drain(count..) {
            node.queue_free();
        }
        let material: Gd<Material> = if style == CutStyle::Current {
            self.material.clone().upcast()
        } else {
            self.cap_material.clone().upcast()
        };
        let open = |x, z| slice::open_above(world, known, level, x, z);
        for &i in tiles {
            let area = stamps.area(i);
            let mut data = mesher::build_caps(world, level, style, area);
            // Every item is a quad; caps have alpha 1, the contour 0.
            let caps = (data.colors.iter().step_by(4))
                .filter(|c| c[3] == 1.0)
                .count() as i64;
            data.append(mesher::build_ramp_walls(world, level, area));
            data.append(mesher::build_open_above(world, level, area, open));
            let (node, built_caps, built) = &mut self.cap_tiles[i];
            match to_array_mesh(&data, &material) {
                Some(mesh) => node.set_mesh(&mesh),
                None => node.set_mesh(Option::<&Gd<ArrayMesh>>::None),
            }
            node.set_visible(true);
            (*built_caps, *built) = (caps, stamps.stamps()[i]);
        }
        let openings = if style.depth_marks() {
            mesher::deep_openings(world, level)
        } else {
            Vec::new()
        };
        self.show_depth_marks(&openings, level);
        self.cap_tiles.iter().map(|&(_, caps, _)| caps).sum()
    }

    /// Puts a depth badge ("↓3": three levels down) on each hollow, just over the cut at `level`:
    /// white text on a dark backing, drawn over everything; hides the badges left over.
    fn show_depth_marks(&mut self, openings: &[mesher::DeepOpening], level: i32) {
        while self.depth_marks.len() < openings.len() {
            let badge = DepthBadge::new(self.depth_marks.len());
            self.base_mut().add_child(&badge.node);
            self.depth_marks.push(badge);
        }
        for (i, badge) in self.depth_marks.iter_mut().enumerate() {
            let Some(o) = openings.get(i) else {
                badge.node.set_visible(false);
                continue;
            };
            let at = Vector3::new(o.x, level as f32 + CUT_HEIGHT + 0.05, o.z);
            badge.show(at, &format!("\u{2193}{}", o.depth));
        }
    }
}

/// A depth badge: a label over a dark backing, both billboards drawn over everything
/// (the label after the backing), casting no shadow.
struct DepthBadge {
    node: Gd<Node3D>,
    label: Gd<Label3D>,
    backing: Gd<QuadMesh>,
}

impl DepthBadge {
    /// World units per pixel of the label's font; its size in pixels.
    const PIXEL: f32 = 0.01;
    const FONT_SIZE: i32 = 60;

    fn new(index: usize) -> DepthBadge {
        let mut node = Node3D::new_alloc();
        node.set_name(&format!("depth_badge_{index}"));
        let mut backing_material = StandardMaterial3D::new_gd();
        backing_material.set_shading_mode(ShadingMode::UNSHADED);
        backing_material.set_transparency(Transparency::ALPHA);
        backing_material.set_billboard_mode(BillboardMode::ENABLED);
        backing_material.set_flag(Flags::DISABLE_DEPTH_TEST, true);
        backing_material.set_albedo(Color::from_rgba(0.08, 0.1, 0.13, 0.88));
        backing_material.set_render_priority(9);
        let mut backing = QuadMesh::new_gd();
        backing.set_material(&backing_material);
        let mut quad = MeshInstance3D::new_alloc();
        quad.set_mesh(&backing);
        quad.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        node.add_child(&quad);
        let mut label = Label3D::new_alloc();
        label.set_billboard_mode(BillboardMode::ENABLED);
        label.set_draw_flag(DrawFlags::DISABLE_DEPTH_TEST, true);
        label.set_draw_flag(DrawFlags::SHADED, false);
        label.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        label.set_render_priority(11);
        label.set_outline_render_priority(10);
        label.set_font_size(Self::FONT_SIZE);
        label.set_outline_size(0);
        label.set_pixel_size(Self::PIXEL);
        label.set_modulate(Color::from_rgb(1.0, 1.0, 1.0));
        node.add_child(&label);
        DepthBadge {
            node,
            label,
            backing,
        }
    }

    fn show(&mut self, at: Vector3, text: &str) {
        self.label.set_text(text);
        // About a digit's width per character, plus a margin.
        let em = Self::FONT_SIZE as f32 * Self::PIXEL;
        let chars = text.chars().count() as f32;
        self.backing
            .set_size(Vector2::new(em * (0.55 * chars + 0.5), em * 1.15));
        self.node.set_position(at);
        self.node.set_visible(true);
    }
}

/// The chunks whose meshes change when `cells` change: theirs and their neighbours' (faces and
/// ambient occlusion), as the sim reports changed chunks.
fn chunks_around(world: &World, cells: &[Pos]) -> Vec<ChunkPos> {
    let mut chunks = Vec::new();
    for &c in cells {
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let p = c.offset(dx, dy, dz);
                    if world.in_bounds(p) && !chunks.contains(&World::chunk_of(p)) {
                        chunks.push(World::chunk_of(p));
                    }
                }
            }
        }
    }
    chunks
}

fn to_array_mesh(data: &mesher::MeshData, material: &Gd<Material>) -> Option<Gd<ArrayMesh>> {
    if data.indices.is_empty() {
        return None;
    }
    let v3 = |v: &[[f32; 3]]| {
        PackedVector3Array::from(
            v.iter()
                .map(|p| Vector3::new(p[0], p[1], p[2]))
                .collect::<Vec<_>>(),
        )
    };
    let colors = PackedColorArray::from(
        data.colors
            .iter()
            .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
            .collect::<Vec<_>>(),
    );
    let levels = PackedVector2Array::from(
        data.levels
            .iter()
            .zip(&data.ramps)
            .map(|(&l, &r)| Vector2::new(l, r))
            .collect::<Vec<_>>(),
    );
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(
        ArrayType::VERTEX.ord() as usize,
        &v3(&data.positions).to_variant(),
    );
    arrays.set(
        ArrayType::NORMAL.ord() as usize,
        &v3(&data.normals).to_variant(),
    );
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &levels.to_variant());
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(data.indices.clone()).to_variant(),
    );
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh.surface_set_material(0, material);
    Some(mesh)
}
