//! The 3D view: one mesh per 16³ chunk, rebuilt only for chunks the sim changed, and ray
//! picking. Reads the world from the shared `TerrierSim`; does nothing while not synced.
//!
//! Level mode (the level cutaway) shows the world up to the shared view level only, cut
//! `mesher::CUT_HEIGHT` into it, as the 2D map shows it. A level change rebuilds nothing but one
//! small mesh: the chunk meshes switch to a shader that drops the faces of blocks above the level
//! (each vertex carries its block's level) and cuts the level's own blocks at the cut height,
//! and cap meshes close the cut blocks with a dark top (`mesher::build_caps`), one per tile of
//! columns (`tiles`), rebuilt only when a change can show in it (all of them on a level change).
//! Whole-world mode (the default) is `WHOLE_SHADER`: the blocks as they are, the meadow shaded to
//! show its relief (`meadow_style.rs`).
//! The cut's look (`cut_style.rs`): the caps' colour and contour, the floor grid and depth fade of
//! the cut shader, and the depth marks written over narrow deep openings
//! (`mesher::deep_openings`, one `Label3D` each).
//!
//! The ramp tools' hover preview (`set_ramp_preview`): the chunks around the hovered block and
//! the caps are meshed from a copy of the world with the order done (`sim::world_after`), so the
//! future ramp stands in the space it will occupy, with the walls the order would bare around it,
//! cut by the level like any ramp; main.gd lays a translucent yellow wedge over it (`ramp_wedge`,
//! as over its queued ramp orders). Queued orders do not change the terrain: it shows the world as
//! it is (main.gd marks them).

mod badge;
mod cut_caps;
mod shaders;

use std::collections::{BTreeSet, HashMap};
use std::time::Instant;

use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::image::Format;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, Camera3D, INode3D, Image, ImageTexture, ImageTexture3D, Material, Mesh,
    MeshInstance3D, MultiMesh, Node3D, Shader, ShaderMaterial,
};
use godot::obj::GdRef;
use godot::prelude::*;
use terrier_sim::sim::world_after;
use terrier_sim::world::CHUNK_SIZE;
use terrier_sim::{BlockKind, ChunkPos, Dir, OrderKind, Pos, Sim, Wind, World, in_sight};

use crate::backrest::backrest;
use crate::bridge::TerrierSim;
use crate::cut_style;
use crate::daylight::Daylight;
use crate::eyes;
use crate::grass::{self, Growth};
use crate::hills::{Ground, Hills};
use crate::mesher::{self, TreeClip};
use crate::model_cells::ModelCells;
use crate::palette::{block_color, linear, wall_color};
use crate::pit::Pit;
use crate::slice;
use crate::tall;
use crate::tiles::TileStamps;
use crate::torch_room;
use crate::walls::Cut;
use crate::wild;
use crate::{dict, meadow_style, pick_cell, pick_dict, to_pos, to_v3i};
use badge::{BADGE_SHADER, Badge};
pub use shaders::SHARED;
use shaders::{
    CAP_SHADER, CUT_SHADER, EYE_ROOFS, EYE_SHADE, GLASS_SHADER, MODEL_ONLY, MODEL_SHADE,
    WHOLE_SHADER,
};

/// The layer of what a dwarf sees, and he alone where nothing else is said (`main.gd` `EYE`).
const EYE_LAYER: u32 = 1 << 18;

/// Ramp orders shown done, as (target, rise): the hover preview's, if any.
type Carves = Vec<(Pos, Dir)>;

/// What the caps show in level mode: (level, carves). Each tile shows it as the world was at its
/// stamp (`TerrierSim::tile_stamps`).
type ShownCut = (i32, Carves);

/// What the terrain's shaders add for the tufts and what else is wild: they write the stencil, so no see-through
/// silhouette is drawn over them (`xray.gd`, `keep_clear`): a dwarf's boots behind a blade of grass were
/// bright splinters in his colour.
const WILD_STENCIL: &str = "stencil_mode write, compare_always, 1;\n";

/// A material of the terrain, and its twin for what grows on it (`WILD_STENCIL`): the same parameters.
struct Paint {
    ground: Gd<ShaderMaterial>,
    wild: Gd<ShaderMaterial>,
    /// Of the whole world's: as a dwarf sees it (`EYE_SHADE`).
    eye: Option<Gd<ShaderMaterial>>,
}

/// The caps of a level left (`TerrierView::turn_cut`): per tile its mesh, its cap count and its
/// stamp, as built.
struct KeptCut {
    level: i32,
    hills: Hills,
    tiles: Vec<(Option<Gd<Mesh>>, i64, u64)>,
}

impl Paint {
    fn set_shader_parameter(&mut self, name: &str, value: &Variant) {
        self.ground.set_shader_parameter(name, value);
        self.wild.set_shader_parameter(name, value);
        if let Some(eye) = &mut self.eye {
            eye.set_shader_parameter(name, value);
        }
    }
}

/// The ground of a world as a `TerrierView` draws it.
pub struct Drawn<'a> {
    sim: GdRef<'a, TerrierSim>,
    /// How the shown level is drawn, in level mode.
    cut: Option<Cut>,
}

impl Drawn<'_> {
    /// `TerrierSim::ground_height`, as drawn.
    pub fn ground(&self, x: f32, z: f32, near: f32) -> f32 {
        match self.cut {
            None => self.sim.ground_height(x, z, near),
            Some(cut) => cut.drawn(self.sim.ground_height(x, z, cut.real(near))),
        }
    }

    /// `TerrierSim::tread_height`, as drawn; none where it finds none.
    pub fn tread(&self, x: f32, z: f32, near: f32) -> Option<f32> {
        let near = self.cut.map_or(near, |cut| cut.real(near));
        let height = self.sim.tread_height(x, z, near);
        (!height.is_nan()).then(|| self.cut.map_or(height, |cut| cut.drawn(height)))
    }
}

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct TerrierView {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    chunk_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    /// The chunks' tufts of grass and what else is wild (`grass::build_tufts`), where they have some.
    tuft_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    /// The same ground and tufts, never cut, for a dwarf's eyes alone (`set_eye`).
    eye_nodes: Option<HashMap<(ChunkPos, bool), Gd<MeshInstance3D>>>,
    /// What `tuft_nodes` show (`grass::growth`).
    growth: HashMap<ChunkPos, Vec<Growth>>,
    /// The columns whose tufts do not show, and as a texture (`update_mown`).
    mown: BTreeSet<(i32, i32)>,
    /// What `mown` was found from: the world version, and the cells over the blocks ordered, stored and lying.
    mown_of: (u64, Vec<Pos>),
    mown_map: Option<Gd<ImageTexture>>,
    /// The blocks that stop the lamps' light on a level, a texel a column, and what it was made for:
    /// (world version, level) (`update_solid`).
    solid_map: Option<Gd<ImageTexture>>,
    solid_of: Option<(u64, i32)>,
    /// The same for `daylight`.
    day_of: Option<(u64, i32)>,
    day_waits: bool,
    /// The torches that burn on that level: their walls and the sides they hang on; and all that hang there.
    torches: Vec<(Pos, Dir)>,
    hung: Vec<(Pos, Dir)>,
    /// How far each cell of the level is from a burning torch of its room (`torch_room::steps`).
    from_torch: Vec<u8>,
    /// The lamps and torches that shine now, and the way each points (`set_lamps`), for `lamplight_at`.
    shining: Vec<(Vector4, Vector2)>,
    /// The lamps and the torches shine (`set_lamplight`).
    lamplight: bool,
    whole_material: Paint,
    cut_material: Paint,
    /// The caps' material (`CAP_SHADER`), receiving no shadow. Nothing above the cut is left to
    /// cast one; the caps' own (they cast onto the floor) banded them across the screen
    /// at a shadow split.
    cap_material: Gd<ShaderMaterial>,
    /// The caps, one mesh per tile, with each one's cap count and stamp as built.
    cap_tiles: Vec<(Gd<MeshInstance3D>, i64, u64)>,
    /// The caps of the levels shown before, the last left last.
    kept_cuts: Vec<KeptCut>,
    /// The depth badges over deep hollows (`mesher::deep_openings`), kept for reuse; the unused
    /// ones hidden.
    depth_marks: Vec<Badge>,
    /// The ladders' signs (`mesher::ladder_marks`), kept and hidden the same way, and what they show.
    ladder_badges: Vec<Badge>,
    ladder_marks: Vec<mesher::LadderMark>,
    /// `BADGE_SHADER`, which all the badges share.
    badge_shader: Gd<Shader>,
    level_mode: bool,
    /// The whole world as a model of what is dug (`set_model`): its material, and which cells are of it, as of a version of the world.
    model: bool,
    model_material: Gd<ShaderMaterial>,
    glass_material: Gd<ShaderMaterial>,
    model_map: Option<Gd<ImageTexture3D>>,
    model_of: Option<u64>,
    model_cells: ModelCells,
    /// `model_map`'s images, one per row of the world.
    model_layers: Array<Gd<Image>>,
    /// The box round what is dug of it.
    model_box: Aabb,
    /// The planning view's hole in the land (`set_pit`).
    pit: Pit,
    /// The shown level drawn low (`walls::Cut`).
    low_walls: bool,
    /// What the caps show: `None` the whole world, else the cut.
    shown_cut: Option<ShownCut>,
    /// What of the level shown is a hill's top, as the caps were built.
    hills: Hills,
    ground: Ground,
    /// The ramp preview asked for (`set_ramp_preview`): the block a ramp order would carve and
    /// the direction the ramp would rise towards.
    preview: Option<(Pos, Dir)>,
    /// The carves the chunk meshes show, with the world version they were made for, and the
    /// chunks meshed for them (to mesh again when they go).
    shown_carves: (Carves, u64),
    preview_chunks: Vec<ChunkPos>,
    /// The ground's top over each column (`slice::roof`) and 1 where nobody dug it lower, row by row,
    /// and as a texture (`roofs`).
    roofs: Vec<u8>,
    roof_map: Option<Gd<ImageTexture>>,
    /// `set_sky`: what the light of what is under the sky and under cover is made of, and how light the sky is.
    outdoors: [f32; 3],
    night: f32,
    /// The day's light under ground, and the shown level's as a texture (`day`), as of `day_of`.
    daylight: Daylight,
    day_map: Option<Gd<ImageTexture>>,
    /// The shown level's tall rooms (`tall::heights`), as of `solid_of`, and as a texture (`rooms`).
    tall: tall::Tall,
    /// The rooms being dug then (`Sim::rooms_at_work`).
    works: Vec<(Pos, Pos)>,
    tall_map: Option<Gd<ImageTexture>>,
    columns: tall::Columns,
    sunk_map: Option<Gd<ImageTexture>>,
    /// How many levels its highest shows, from the shown one: 1 without any.
    highest: i32,
    /// The ghost terrain shows (`set_ghost`).
    ghost: bool,
    /// The highest level the chunks were last shown for (`show_chunks`).
    chunks_to: Option<i32>,
    /// The chunks so far that nothing of what grows there shows (`fit_plants`).
    bare: BTreeSet<ChunkPos>,
    /// What closes its spirals at its ceiling (`mesher::build_lids`).
    lids: Option<Gd<MeshInstance3D>>,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for TerrierView {
    fn init(base: Base<Node3D>) -> Self {
        let shaded = |code: &str| {
            let mut shader = Shader::new_gd();
            let code = code.replace("void vertex()", &format!("{SHARED}void vertex()"));
            let code = [
                ("LAMPS", cut_style::LAMPS.to_string()),
                ("TURF", format!("{:?}", mesher::TURF)),
                ("EARTH", {
                    let [r, g, b] = wall_color(BlockKind::Grass).map(linear);
                    format!("vec3({r:?}, {g:?}, {b:?})")
                }),
                (
                    "GREEN",
                    format!("{:?}", linear(block_color(BlockKind::Grass, false)[1])),
                ),
                ("FIGURES", cut_style::FIGURES.to_string()),
                ("POINTS", cut_style::FIGURE_POINTS.to_string()),
                ("SHADOW_FROM", format!("{:?}", cut_style::SHADOW_FROM)),
                ("SHADE", format!("{:?}", cut_style::SHADOW)),
            ]
            .iter()
            .fold(code, |code, (name, value)| code.replace(name, value));
            shader.set_code(&code);
            let mut material = ShaderMaterial::new_gd();
            material.set_shader(&shader);
            material
        };
        let paint = |code: &str| Paint {
            ground: shaded(code),
            wild: shaded(&code.replacen("render_mode", &format!("{WILD_STENCIL}render_mode"), 1)),
            eye: None,
        };
        let mut whole_material = paint(WHOLE_SHADER);
        whole_material.eye = Some(shaded(
            &WHOLE_SHADER
                .replace("void fragment() {", EYE_ROOFS)
                .replace("\tSPECULAR = 0.5 * (1.0 - gone);", EYE_SHADE)
                // The tile lines help the player place his orders.
                .replace("1.0 - grid * (", "1.0 - 0.0 * ("),
        ));
        let mut model_material = shaded(
            &WHOLE_SHADER
                .replace("void fragment() {", MODEL_ONLY)
                .replace("\tALBEDO = albedo * (1.0 - gone);", MODEL_SHADE)
                .replacen(
                    "render_mode",
                    "stencil_mode write, compare_always, 2;\nrender_mode",
                    1,
                ),
        );
        let mut glass_material = ShaderMaterial::new_gd();
        let mut glass = Shader::new_gd();
        glass.set_code(GLASS_SHADER);
        glass_material.set_shader(&glass);
        model_material.set_next_pass(&glass_material);
        let ([r, g, b], hue) = meadow_style::MEADOW;
        let [cool, warm] = meadow_style::TINTS.map(Vector3::from_array);
        for (name, value) in [
            ("meadow", Vector4::new(r, g, b, hue).to_variant()),
            (
                "slope",
                Vector3::from_array(meadow_style::SLOPE).to_variant(),
            ),
            ("rise", meadow_style::RISE.to_variant()),
            (
                "rise_reach",
                Vector2::from_array(meadow_style::RISE_REACH).to_variant(),
            ),
            ("lee", Vector3::from_array(meadow_style::LEE).to_variant()),
            (
                "to_sun",
                Vector3::from_array(meadow_style::TO_SUN).to_variant(),
            ),
            ("grid", meadow_style::GRID.to_variant()),
            ("tint_cool", cool.to_variant()),
            ("tint_warm", warm.to_variant()),
            (
                "patches",
                Vector2::from_array(meadow_style::TINT_PATCHES).to_variant(),
            ),
        ] {
            whole_material.set_shader_parameter(name, &value);
            model_material.set_shader_parameter(name, &value);
        }
        let mut cap_material = shaded(CAP_SHADER);
        cap_material.set_shader_parameter("grid", &cut_style::CAP_GRID.to_variant());
        cap_material.set_shader_parameter("grain", &cut_style::CAP_GRAIN.to_variant());
        cap_material.set_shader_parameter("turf_grid", &cut_style::GRID.to_variant());
        cap_material.set_shader_parameter(
            "hollow",
            &Vector3::from_array(cut_style::HOLLOW).to_variant(),
        );
        cap_material.set_shader_parameter(
            "hollow_reach",
            &Vector2::from_array(cut_style::HOLLOW_REACH).to_variant(),
        );
        let mut cut_material = paint(CUT_SHADER);
        for (name, ([r, g, b], hue)) in [("meadow", cut_style::MEADOW), ("hill", cut_style::HILL)] {
            cut_material.set_shader_parameter(name, &Vector4::new(r, g, b, hue).to_variant());
        }
        for (name, value) in [
            ("steps", cut_style::DEPTH_STEPS),
            ("open_steps", cut_style::OPEN_STEPS),
            ("open_cool", cut_style::OPEN_COOL),
            ("cool", cut_style::DEPTH_COOL),
        ] {
            cut_material.set_shader_parameter(name, &Vector3::from_array(value).to_variant());
        }
        for (name, value) in [
            (
                "lamp_color",
                Vector3::from_array(cut_style::LAMP).to_variant(),
            ),
            ("lamp_reach", cut_style::LAMP_REACH.to_variant()),
            ("lamp_behind", cut_style::LAMP_BEHIND.to_variant()),
            (
                "to_sun",
                Vector3::from_array(meadow_style::TO_SUN).to_variant(),
            ),
        ] {
            cut_material.set_shader_parameter(name, &value);
            whole_material.set_shader_parameter(name, &value);
        }
        cut_material.set_shader_parameter("grid", &cut_style::GRID.to_variant());
        cut_material.set_shader_parameter("block_edge", &cut_style::BLOCK_EDGE.to_variant());
        cut_material.set_shader_parameter("meadow_grid", &cut_style::MEADOW_GRID.to_variant());
        for material in [
            &mut cut_material.ground,
            &mut cut_material.wild,
            &mut cap_material,
        ] {
            let [cool, warm] = cut_style::TINTS.map(Vector3::from_array);
            let [near, far] = cut_style::POINTER_REACH;
            let [broad, small] = cut_style::TINT_PATCHES;
            for (name, value) in [
                ("tint_cool", cool.to_variant()),
                ("tint_warm", warm.to_variant()),
                ("patches", Vector2::new(broad, small).to_variant()),
                ("pointer_reach", Vector2::new(near, far).to_variant()),
                ("pointer_grid", cut_style::POINTER_GRID.to_variant()),
            ] {
                material.set_shader_parameter(name, &value);
            }
        }
        let mut badge_shader = Shader::new_gd();
        badge_shader.set_code(BADGE_SHADER);
        Self {
            sim: OnEditor::default(),
            chunk_nodes: HashMap::new(),
            tuft_nodes: HashMap::new(),
            eye_nodes: None,
            growth: HashMap::new(),
            mown: BTreeSet::new(),
            mown_of: (0, Vec::new()),
            mown_map: None,
            solid_map: None,
            solid_of: None,
            day_of: None,
            day_waits: false,
            torches: Vec::new(),
            hung: Vec::new(),
            from_torch: Vec::new(),
            shining: Vec::new(),
            lamplight: true,
            whole_material,
            cut_material,
            cap_material,
            cap_tiles: Vec::new(),
            kept_cuts: Vec::new(),
            depth_marks: Vec::new(),
            ladder_badges: Vec::new(),
            ladder_marks: Vec::new(),
            badge_shader,
            level_mode: false,
            model: false,
            model_material,
            glass_material,
            model_map: None,
            model_of: None,
            model_cells: ModelCells::default(),
            model_layers: Array::new(),
            model_box: Aabb::default(),
            pit: Pit::default(),
            low_walls: false,
            shown_cut: None,
            hills: Hills::default(),
            ground: Ground::default(),
            preview: None,
            shown_carves: (Vec::new(), 0),
            preview_chunks: Vec::new(),
            roofs: Vec::new(),
            roof_map: None,
            outdoors: [1.0; 3],
            night: 0.0,
            daylight: Daylight::default(),
            day_map: None,
            tall: tall::Tall::default(),
            works: Vec::new(),
            tall_map: None,
            columns: tall::Columns::default(),
            sunk_map: None,
            highest: 1,
            ghost: false,
            chunks_to: None,
            bare: BTreeSet::new(),
            lids: None,
            base,
        }
    }
}

#[godot_api]
impl TerrierView {
    /// Whether what is wild on `block` shows: open grass no order nor stockpile has cleared, off the ways up and down.
    fn grows_wild(&self, block: Pos) -> bool {
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        world.in_bounds(block)
            && !self.mown.contains(&(block.x, block.z))
            && grass::is_open_grass(world, block)
            && !wild::on_a_way(world, block)
    }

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
        let bushes = bridge.take_changed_bushes();
        self.update_roofs(bridge.sim().world(), bridge.grounds(), &chunks);
        let version = bridge.world_version();
        self.update_mown(bridge.sim(), version);
        if self.level_mode {
            let level = bridge.view_level();
            // The light under ground waits for the frame after a chunk is meshed: with it, digging a block took too long to go unseen.
            let same = self.day_of.is_some_and(|(_, of)| of == level);
            self.day_waits = !self.day_waits && same && !chunks.is_empty();
            if !self.day_waits {
                let stamps = bridge.tile_stamps();
                self.update_daylight(
                    bridge.sim().world(),
                    bridge.grounds(),
                    stamps,
                    version,
                    level,
                );
            }
            self.update_tall(bridge.sim(), bridge.tile_stamps(), version, level);
            self.update_solid(bridge.sim().world(), version, level);
        }
        if self.model && self.model_of != Some(version) {
            let stamps = bridge.tile_stamps();
            self.update_model(bridge.sim(), bridge.grounds(), stamps, version);
        }
        let carves: Carves = self.preview.into_iter().collect();
        let wanted_cut = (self.level_mode).then(|| (bridge.view_level(), carves.clone()));
        let carves_changed = (&carves, version) != (&self.shown_carves.0, self.shown_carves.1);
        let turned = self.turn_cut(bridge.tile_stamps(), &wanted_cut);
        let mut cut_tiles = self.stale_cut_tiles(bridge.tile_stamps(), &wanted_cut, turned);
        // The world as the chunks and caps show it: with the carves done. Copied only when
        // something is to be meshed.
        let needed = !chunks.is_empty() || carves_changed || !cut_tiles.is_empty();
        // A ramp up and a ramp down rising the same way carve the same blocks.
        let after = (needed && !carves.is_empty()).then(|| {
            let orders: Vec<(Pos, OrderKind)> = (carves.iter())
                .map(|&(p, rise)| {
                    let open = bridge.sim().world().is_air(p);
                    let laid = OrderKind::Build(rise);
                    (p, if open { laid } else { OrderKind::RampUp(rise) })
                })
                .collect();
            world_after(bridge.sim().world(), &orders).0
        });
        let world = after.as_ref().unwrap_or(bridge.sim().world());
        if let (false, Some((level, _))) = (cut_tiles.is_empty(), &wanted_cut) {
            // Digging may leave a hill of the country, or the other way: seen in tiles nothing else changed in.
            let stamps = bridge.tile_stamps();
            let hills = match &after {
                Some(carved) => Hills::of(carved, *level), // the stamps are not this world's
                None => (self.ground).hills(world, *level, stamps),
            };
            let turned: BTreeSet<usize> = (hills.changed(&self.hills))
                .flat_map(|(x, z)| stamps.near(x, z))
                .chain(cut_tiles)
                .collect();
            cut_tiles = turned.into_iter().collect();
            self.hills = hills;
        }
        if carves_changed {
            chunks.extend(self.preview_chunks.drain(..));
            let cells: Vec<Pos> = carves.iter().flat_map(|&(p, _)| [p, p.up()]).collect();
            self.preview_chunks = chunks_around(world, &cells);
            chunks.extend(self.preview_chunks.iter().copied());
            self.shown_carves = (carves, version);
        }
        let override_material = self.override_material();
        let (width, grounds) = (world.size().x, bridge.grounds());
        let undug = |x: i32, z: i32| {
            slice::roof(world, x, z).unwrap_or(0) >= grounds[(z * width + x) as usize]
        };
        let picked = |cell: Pos| bridge.sim().picked(cell);
        for &chunk in &chunks {
            let data = mesher::build_chunk_over(world, chunk, &undug);
            let mesh = to_array_mesh(&data, &self.whole_material.ground.clone().upcast());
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
            node.set_mesh(mesh.as_ref());
            self.show_tufts(chunk, grass::growth(world, chunk, picked));
            self.show_to_eye(chunk);
        }
        for chunk in bushes.into_iter().filter(|c| !chunks.contains(c)) {
            self.show_tufts(chunk, grass::growth(world, chunk, picked));
            self.show_to_eye(chunk);
        }
        let usec = start.elapsed().as_micros() as i64;
        let (mut cut_usec, mut caps) = (-1, 0);
        if !cut_tiles.is_empty() || turned {
            let start = Instant::now();
            let stamps = bridge.tile_stamps();
            caps = self.show_cut(world, bridge.sim().known(), stamps, wanted_cut, &cut_tiles);
            cut_usec = start.elapsed().as_micros() as i64;
        }
        if !chunks.is_empty() || self.chunks_to != self.highest_drawn() {
            self.show_chunks();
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
        let dir = flat_dir(rise);
        self.preview = match dir {
            Some(d) if on => Some((to_pos(block), d)),
            _ => None,
        };
    }

    /// The height of the ground over each column, a texel each, in levels (red), and whether nobody
    /// dug it lower (green, 0 or 1), for the see-through pass (xray.gd) and the cut's depth fade. The same texture from one `sync_terrain` to the next, but for a world of
    /// another size.
    #[func]
    fn roofs(&self) -> Option<Gd<ImageTexture>> {
        self.roof_map.clone()
    }

    /// Whether ground covers something at `at`, in the whole world: hidden, it does not show through
    /// (xray.gdshader, the same rule). False in level mode, which has its own rule, and in the model, which shows it.
    #[func]
    fn is_buried(&self, at: Vector3) -> bool {
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        let bridge = self.sim.bind();
        !self.level_mode
            && !self.model
            && (slice::roof(bridge.sim().world(), x, z)).is_some_and(|top| slice::buried(top, at.y))
    }

    /// Whether something at `at` (a dwarf's feet, an item, the middle of an ordered block) is out of
    /// sight, so that no crown in front of it gives way: buried in the whole world (`is_buried`), in
    /// level mode above the cut or under the shown floor (`slice::cut_hides`).
    #[func]
    fn is_out_of_sight(&self, at: Vector3) -> bool {
        if !self.level_mode {
            return self.is_buried(at);
        }
        let cell = Pos::new(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        let bridge = self.sim.bind();
        slice::cut_hides(bridge.sim().world(), bridge.view_level(), cell)
    }

    /// Where the pointer is on the ground, in level mode: the tile lines are sharper round it
    /// (`cut_style::POINTER_GRID`). With `on` false, nowhere.
    #[func]
    fn set_pointer(&mut self, on: bool, at: Vector3) {
        let pointer = Vector3::new(at.x, at.z, f32::from(u8::from(on))).to_variant();
        self.cut_material.set_shader_parameter("pointer", &pointer);
        self.cap_material.set_shader_parameter("pointer", &pointer);
    }

    /// Whether the blocks are told apart, in level mode: their edges on the walls, and sharper tile lines on every ground
    /// (`cut_style::BLOCK_GRID`). For the tools that dig.
    #[func]
    fn set_block_lines(&mut self, on: bool) {
        let much = |value: f32| if on { value } else { 0.0 }.to_variant();
        let (ground, wall) = (much(cut_style::BLOCK_GRID), much(cut_style::WALL_GRID));
        self.cut_material
            .set_shader_parameter("block_grid", &ground);
        self.cap_material
            .set_shader_parameter("block_grid", &ground);
        self.cut_material.set_shader_parameter("wall_grid", &wall);
    }

    /// The hats' lamps in level mode, or the even light of before: with `on`, what is dug under cover
    /// keeps `cut_style::GLOOM` of the day's light, and `set_lamps`'s shine there.
    #[func]
    fn set_lamplight(&mut self, on: bool) {
        self.lamplight = on;
        let gloom = if on { cut_style::GLOOM } else { [1.0; 3] };
        self.cut_material
            .set_shader_parameter("gloom", &Vector3::from_array(gloom).to_variant());
        let cool = if on { cut_style::DAY_COOL } else { [1.0; 3] };
        self.cut_material
            .set_shader_parameter("day_cool", &Vector3::from_array(cool).to_variant());
        let lee = if on { cut_style::GLOOM_LEE } else { 1.0 };
        self.cut_material
            .set_shader_parameter("gloom_lee", &lee.to_variant());
        if !on {
            self.set_lamps(
                PackedVector4Array::new(),
                PackedVector2Array::new(),
                Vector3::ZERO,
                0.0,
            );
        }
    }

    /// The light of the hour (daylight.gd): `outdoors`, what to multiply the engine's light by for what lies under the sky (linear, per
    /// channel); `share`, how much of noon's that is lit by already; `night`, how dark the sky is, 0 to 1; `mist`, what the world ends in; `to_sun`, the way to the sun
    /// or the moon; `dew`, how much of it the grass has.
    #[func]
    fn set_sky(
        &mut self,
        outdoors: Vector3,
        share: Vector3,
        night: f32,
        mist: Color,
        to_sun: Vector3,
        dew: f32,
    ) {
        self.outdoors = outdoors.to_array();
        self.night = night;
        let values = [
            ("sky_share", share.to_variant()),
            ("outdoors", outdoors.to_variant()),
            ("to_sun", to_sun.to_variant()),
            ("mist", mist.to_variant()),
            ("night", self.night.to_variant()),
            ("dew", dew.to_variant()),
        ];
        for (name, value) in values {
            self.whole_material.set_shader_parameter(name, &value);
            self.cut_material.set_shader_parameter(name, &value);
        }
        // Half way to the day's: what is shown there is laid out by hand.
        let of = |power: f32| Vector3::from_array(outdoors.to_array().map(|c| c.powf(power)));
        (self.cap_material).set_shader_parameter("outdoors", &outdoors.to_variant());
        (self.cap_material).set_shader_parameter("mass_light", &of(0.3).to_variant());
        (self.model_material).set_shader_parameter("outdoors", &of(0.3).to_variant());
    }

    /// How dark the sky is, 0 by day to 1 at night.
    #[func]
    fn night(&self) -> f32 {
        self.night
    }

    /// Whether nothing is over what stands at `at`.
    #[func]
    fn is_outdoors(&self, at: Vector3) -> bool {
        let width = self.roof_map.as_ref().map_or(0, |map| map.get_width());
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        x >= 0
            && z >= 0
            && x < width
            && (self.roofs.get(2 * (z * width + x) as usize))
                .is_some_and(|&roof| at.y > f32::from(roof) - 0.3)
    }

    /// Whether a bush grows in `cell`, as drawn.
    #[func]
    fn bush_at(&self, cell: Vector3i) -> bool {
        let block = Pos::new(cell.x, cell.y - 1, cell.z);
        self.grows_wild(block) && wild::wild(block) == Some(wild::Wild::Bush)
    }

    /// Where a dwarf standing in `cell` can rest a foot on a wild stone or stump (`wild::footrest`), as drawn: the
    /// point under his sole; `Vector3.INF` for none.
    #[func]
    fn footrest(&self, cell: Vector3i) -> Vector3 {
        let block = Pos::new(cell.x, cell.y - 1, cell.z);
        if !self.grows_wild(block) {
            return Vector3::INF;
        }
        wild::footrest(block).map_or(Vector3::INF, |[x, high, z]| {
            let floor = self.drawn_height(cell.y as f32);
            Vector3::new(cell.x as f32 + x, floor + high, cell.z as f32 + z)
        })
    }

    /// How far from the middle of `cell` a dwarf standing there finds something to lean his back on towards `way` (a
    /// horizontal unit vector), a wall or a tree, as drawn; -1 for nothing (`backrest`).
    #[func]
    fn backrest(&self, cell: Vector3i, way: Vector3i) -> f32 {
        let bridge = self.sim.bind();
        flat_dir(way)
            .and_then(|d| backrest(bridge.sim(), to_pos(cell), d))
            .unwrap_or(-1.0)
    }

    /// Whether the tufts of grass and what else is wild (`grass.rs`, `wild.rs`) show, for the shots.
    #[func]
    fn set_wild(&mut self, on: bool) {
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("grown", &on.to_variant());
        }
    }

    /// How much the matter of rock and earth shows (`SHARED`'s `matter`), 0 to 1, for the shots.
    #[func]
    fn set_matter(&mut self, share: f32) {
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("relief", &share.to_variant());
        }
        (self.model_material).set_shader_parameter("relief", &share.to_variant());
    }

    /// The lamps lit on the shown level: where each is and its strength (0 to 1, `w`), and the way it
    /// points (x, z). The level's torches shine after them, those nearest `focus` first, all around: no
    /// way they point, but how far their flame leans, under 0.1. They dance with `time`, the game's in seconds. The first
    /// `cut_style::LAMPS` of all shine.
    #[func]
    fn set_lamps(
        &mut self,
        mut at: PackedVector4Array,
        mut pointing: PackedVector2Array,
        focus: Vector3,
        time: f64,
    ) {
        let mut torches = match self.lamplight {
            true if self.level_mode => self.torch_flames(),
            _ => Vec::new(),
        };
        let far = |t: &Vector3| (t.x - focus.x).powi(2) + (t.z - focus.z).powi(2);
        torches.sort_by(|a, b| far(a).total_cmp(&far(b)));
        torches.truncate(cut_style::LAMPS.saturating_sub(at.len()));
        for t in torches {
            let (strength, lean) = cut_style::dance(t.x, t.z, time);
            at.push(Vector4::new(t.x, t.y, t.z, cut_style::TORCH * strength));
            pointing.push(Vector2::new(lean[0], lean[1]));
        }
        let count = at.len().min(pointing.len()).min(cut_style::LAMPS);
        self.shining.clear();
        (self.shining).extend(
            at.as_slice()
                .iter()
                .copied()
                .zip(pointing.as_slice().iter().copied()),
        );
        if count > 0 {
            for material in [&mut self.whole_material, &mut self.cut_material] {
                material.set_shader_parameter("lamps", &at.to_variant());
                material.set_shader_parameter("beams", &pointing.to_variant());
            }
        }
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("lamp_count", &(count as i32).to_variant());
        }
    }

    /// The dwarves the torches cast the shadows of (`cut_style::FIGURE_POINTS` points each, in the world:
    /// waist, head, hands, feet, the ends of two bars he holds, `w` their half thickness), the first `cut_style::FIGURES` of them.
    #[func]
    fn set_figures(&mut self, points: PackedVector4Array) {
        let count = (points.len() / cut_style::FIGURE_POINTS).min(cut_style::FIGURES);
        if count > 0 {
            (self.cut_material).set_shader_parameter("figures", &points.to_variant());
        }
        (self.cut_material).set_shader_parameter("figure_count", &(count as i32).to_variant());
    }

    /// Whether a torch of the shown level lights the cell `at` is in (`cut_style::TORCH_LIT`), or the day
    /// (`cut_style::DAY_LIT`), or whether he is in a room with torches (`torch_room`): a dwarf needs no lamp there. `already`: it was so for him just before.
    #[func]
    fn torch_lit(&self, at: Vector3, already: bool) -> bool {
        let Some((_, level)) = self.solid_of else {
            return false;
        };
        let reach = cut_style::TORCH_LIT[usize::from(already)];
        if self.day_at(at) * (1.0 - self.night) > cut_style::DAY_LIT[usize::from(already)] {
            return true;
        }
        let cell = |x: f32, z: f32| Pos::new(x.floor() as i32, level, z.floor() as i32);
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        let here = cell(at.x, at.z);
        let far = (world.in_bounds(here))
            .then(|| {
                self.from_torch
                    .get((here.z * world.size().x + here.x) as usize)
            })
            .flatten();
        if far.is_some_and(|&far| far <= torch_room::ROOM_LIT[usize::from(already)])
            && !self.is_outdoors(at)
        {
            return true;
        }
        self.torches.iter().any(|&(p, side)| {
            let front = Pos::new(p.x, level, p.z);
            let front = side.step(front, 0);
            let (dx, dz) = (front.x as f32 + 0.5 - at.x, front.z as f32 + 0.5 - at.z);
            dx * dx + dz * dz < reach * reach && in_sight(world, cell(at.x, at.z), front)
        })
    }

    /// The torches that hang on the shown level, burning or not: `{wall, side, flame}`, the wall's block, the way out of it and where the
    /// flame is drawn.
    #[func]
    fn hung_torches(&self) -> Array<VarDictionary> {
        (self.hung.iter().zip(self.flames_of(&self.hung)))
            .map(|(&(p, side), flame)| {
                let (dx, dz) = side.delta();
                dict(&[
                    ("wall", Vector3i::new(p.x, p.y, p.z).to_variant()),
                    ("side", Vector3::new(dx as f32, 0.0, dz as f32).to_variant()),
                    ("flame", flame.to_variant()),
                ])
            })
            .collect()
    }

    /// How many torches burn on the shown level, for the shots.
    #[func]
    fn torch_count(&self) -> i32 {
        self.torches.len() as i32
    }

    #[func]
    fn most_lamps(&self) -> i32 {
        cut_style::LAMPS as i32
    }

    /// Level mode: whether a block of the shown level lies right over the cell `at` is in.
    #[func]
    fn is_under_cut(&self, at: Vector3) -> bool {
        let over = Pos::new(
            at.x.floor() as i32,
            at.y.floor() as i32 + 1,
            at.z.floor() as i32,
        );
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        self.level_mode
            && over.y == bridge.view_level()
            && world.in_bounds(over)
            && world.get(over).is_solid()
    }

    /// Level mode: whether `at` is in a tall room whose floor is the shown level, which shows whole
    /// (`tall::heights`): who climbs its ladder or stands high in it does too.
    #[func]
    fn is_in_tall_room(&self, at: Vector3) -> bool {
        let width = self.tall_map.as_ref().map_or(0, |map| map.get_width());
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        if !self.level_mode || x < 0 || z < 0 || x >= width {
            return false;
        }
        let high = self.tall.heights.get((z * width + x) as usize).copied();
        let over = at.y - self.sim.bind().view_level() as f32;
        over >= 0.0 && over < f32::from(high.unwrap_or(0)) - 0.05
    }

    /// Level mode: the world cut at the shared level (`TerrierSim.view_level`), or the whole
    /// world. Applied at the next `sync_terrain`.
    #[func]
    fn set_level_mode(&mut self, on: bool) {
        self.level_mode = on;
    }

    /// The ground for a dwarf's eyes (dwarf_eye.gd): the whole of it, ceilings and all, on a layer of its own (`EYE_LAYER`), however the main
    /// view is cut. It is kept while `on`.
    #[func]
    fn set_eye(&mut self, on: bool) {
        if on == self.eye_nodes.is_some() {
            return;
        }
        if let Some(nodes) = self.eye_nodes.take() {
            for mut node in nodes.into_values() {
                node.queue_free();
            }
            return;
        }
        self.eye_nodes = Some(HashMap::new());
        let mut chunks: Vec<ChunkPos> = self.chunk_nodes.keys().copied().collect();
        chunks.sort_unstable(); // drawn in the same order in every run
        for chunk in chunks {
            self.show_to_eye(chunk);
        }
    }

    /// Where the eyes of a dwarf whose feet are at `feet` may be, nearest to `at`: out of the rock (`eyes::clear`).
    #[func]
    fn clear_eyes(&self, at: Vector3, feet: Vector3) -> Vector3 {
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        let body = Pos::new(
            feet.x.floor() as i32,
            (feet.y + 0.5).floor() as i32,
            feet.z.floor() as i32,
        );
        Vector3::from_array(eyes::clear(|p| world.is_full(p), at.to_array(), body))
    }

    /// The whole world as it is, or as a model: what the colony knows underground, seen through the ground, which is left as glass. Applied at
    /// the next `sync_terrain`; the level mode comes first.
    #[func]
    fn set_model(&mut self, on: bool) {
        self.model = on;
        let material = self.override_material();
        for node in self.chunk_nodes.values_mut() {
            node.set_material_override(material.as_ref());
        }
        self.show_chunks();
    }

    /// Hides what grows where `camera`, in a view `height` pixels high, sees it too small (`wild::is_too_small`): the shaders folded it
    /// all, blade after blade, but the ghost terrain's. Call it right before each frame is drawn, the camera in its place.
    #[func]
    fn fit_plants(&mut self, camera: Gd<Camera3D>, height: f32) {
        let eye = camera.get_camera_transform();
        let back = eye.basis.col_c().to_array();
        let scale = 0.5 * camera.get_camera_projection().cols[1].y.abs() * height;
        let bare: BTreeSet<ChunkPos> = (self.tuft_nodes.keys().copied())
            .filter(|&chunk| {
                let low = World::chunk_origin(chunk);
                let low = [low.x, low.y, low.z].map(|a| a as f32);
                wild::is_too_small(low, eye.origin.to_array(), back, scale)
            })
            .collect();
        if bare != self.bare {
            self.bare = bare;
            self.show_chunks();
        }
    }

    /// The model with the land as it is round it, not of glass, and open over a pit (`set_pit`): the planning view (planning.gd).
    #[func]
    fn set_planning(&mut self, on: bool) {
        self.model_material
            .set_shader_parameter("planned", &on.to_variant());
        if on {
            self.model_material.set_next_pass(Gd::null_arg());
        } else {
            self.model_material.set_next_pass(&self.glass_material);
        }
        self.set_model(on);
    }

    /// The planning view's pit over the columns from `low` to `high` (excluded), its bottom at `low`: the ground is not drawn where one looks
    /// into it, nor what is dug from the height `lid` up. Returns how high the ground goes there.
    #[func]
    fn set_pit(&mut self, low: Vector3, high: Vector3, lid: f32) -> f32 {
        let top = {
            let bridge = self.sim.bind();
            let world = bridge.sim().world();
            (low.z as i32..high.z as i32)
                .flat_map(|z| (low.x as i32..high.x as i32).map(move |x| (x, z)))
                .filter_map(|(x, z)| world.surface_level(x, z))
                .max()
                .unwrap_or(0) as f32
        };
        self.pit = Pit {
            low,
            high: Vector3 { y: top, ..high },
        };
        for (name, value) in [
            ("pit_low", self.pit.low.to_variant()),
            ("pit_high", self.pit.high.to_variant()),
            ("lid", lid.to_variant()),
        ] {
            self.model_material.set_shader_parameter(name, &value);
        }
        top
    }

    /// Which of the things standing on the land, their feet at `feet`, `tall` metres each, stand before the pit seen from `eye`.
    #[func]
    fn before_pit(
        &self,
        eye: Vector3,
        feet: PackedVector3Array,
        tall: PackedFloat32Array,
    ) -> PackedByteArray {
        (feet.as_slice().iter().zip(tall.as_slice()))
            .map(|(&foot, &tall)| u8::from(self.pit.hidden_by(eye, foot, tall)))
            .collect()
    }

    /// The box round what is dug under the ground and known, as of the last `sync_terrain` with the model on; empty for nothing.
    #[func]
    fn dug_box(&self) -> Aabb {
        self.model_box
    }

    /// Has the model told what is dug anew at the next `sync_terrain`, for the shots to time it.
    #[func]
    fn forget_model(&mut self) {
        self.model_of = None;
    }

    /// Whether `set_model` is on.
    #[func]
    fn is_model(&self) -> bool {
        self.model
    }

    /// Fits the badges to a view `height` blocks high (`Badge::FULL_FROM`), each frame.
    #[func]
    fn size_badges(&mut self, height: f32) {
        let scale = Vector3::ONE * (height / Badge::FULL_FROM).clamp(Badge::LEAST, 1.0);
        for badge in self.depth_marks.iter_mut().chain(&mut self.ladder_badges) {
            if badge.node.get_scale() != scale {
                badge.node.set_scale(scale);
            }
        }
    }

    /// The ladders' signs the cut shows (`mesher::ladder_marks`), for the shots: each `{cell,
    /// at, sign}`, `at` the middle of its badge. Up to date after `sync_terrain`.
    #[func]
    fn ladder_signs(&self) -> Array<VarDictionary> {
        (self.ladder_marks.iter().zip(&self.ladder_badges))
            .map(|(m, badge)| {
                dict(&[
                    ("cell", Vector2i::new(m.cell.0, m.cell.1).to_variant()),
                    ("at", badge.node.get_position().to_variant()),
                    ("sign", m.sign.to_string().to_variant()),
                ])
            })
            .collect()
    }

    #[func]
    fn level_mode(&self) -> bool {
        self.level_mode
    }

    /// The depth fade's factor `depth` whole levels under the shown level's floor, under the open sky
    /// (`cut_style::open_factor`; white at the floor and above), as a linear colour to multiply by: the
    /// trees', which stand nowhere else.
    #[func]
    fn open_fade_color(&self, depth: i32) -> Color {
        let [r, g, b] = cut_style::open_factor(depth as f32);
        Color::from_rgb(r, g, b)
    }

    /// `fade_at` for a dwarf or an item, by the light of the lamps and torches under cover
    /// (`cut_style::figure_light`); it never gets as dark as the ground (`cut_style::FIGURE_MIN`).
    #[func]
    fn figure_fade_at(&self, at: Vector3) -> Color {
        let c = self.fade_at(at);
        let day = match self.level_mode && self.lamplight {
            true => self.day_at(at),
            false => 1.0,
        };
        let near = self.lamplight_at(at).unwrap_or(0.0);
        let lamps = cut_style::figure_light(near);
        // In the open, the hour's light, or that of the lamps at night.
        let open = self.outdoors.map(|sky| {
            let sky = sky.max(cut_style::FIGURE_NIGHT.min(sky * 2.0));
            sky + (1.0 - sky).max(0.0) * near * self.night
        });
        let own = [c.r, c.g, c.b];
        let [r, g, b] = std::array::from_fn(|i| {
            let covered = lamps[i] * (1.0 - day);
            let whole = covered + day;
            // Never as dark as the ground, but for the night.
            let kept = (own[i] * whole).max(cut_style::FIGURE_MIN) / whole;
            let light = kept * (covered + day * open[i]);
            light.min(1.0)
        });
        Color::from_rgb(r, g, b)
    }

    /// Colours the items of `shown`, whose feet are at `feet`, by `figure_fade_at`: the lamps move.
    #[func]
    fn light_items(&self, mut shown: Gd<MultiMesh>, feet: PackedVector3Array) {
        for (i, &at) in feet.as_slice().iter().enumerate() {
            let color = self.figure_fade_at(at).linear_to_srgb();
            shown.set_instance_color(i as i32, color);
        }
    }

    /// How much of the day's light reaches what stands at `at`, 0 to 1 (`daylight.rs`).
    fn day_at(&self, at: Vector3) -> f32 {
        let bridge = self.sim.bind();
        // A foot may be a little in the ground.
        let y = (at.y + 0.3).floor() as i32;
        self.daylight.between(bridge.sim().world(), at.x, y, at.z)
    }

    /// How lit by the lamps and torches what stands at `at` is, 0 to 1, as the cut shader's `lamplight` has
    /// it for the ground; `None` in the open by day, or with the lamps off.
    fn lamplight_at(&self, at: Vector3) -> Option<f32> {
        if !self.lamplight || !self.level_mode && self.night == 0.0 {
            return None;
        }
        // The whole world's lamps are those of the open country, where nothing much stands in their way.
        let level = match self.level_mode {
            true => Some(self.solid_of?.1),
            false => None,
        };
        let width = self.roof_map.as_ref()?.get_width();
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        if x < 0 || z < 0 || x >= width {
            return None;
        }
        let roof = *self.roofs.get(2 * (z * width + x) as usize)?;
        if at.y > f32::from(roof) - 0.3 && self.night == 0.0 {
            return None;
        }
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        let sum: f32 = (self.shining.iter())
            .map(|&(lamp, beam)| {
                let (dx, dz) = (lamp.x - at.x, lamp.z - at.z);
                let far = dx.hypot(dz);
                if far >= cut_style::LAMP_REACH {
                    return 0.0;
                }
                let near = 1.0 - (far / cut_style::LAMP_REACH).powi(2);
                let ahead = match beam.length() < 0.1 {
                    true => 1.0,
                    false => {
                        let along = -(dx * beam.x + dz * beam.y) / far.max(0.6);
                        let t = ((along + 0.1) / 0.9).clamp(0.0, 1.0);
                        cut_style::LAMP_BEHIND
                            + (1.0 - cut_style::LAMP_BEHIND) * t * t * (3.0 - 2.0 * t)
                    }
                };
                let shine = 0.8 * lamp.w * near * near * ahead;
                let seen = |level: i32| {
                    let from = Pos::new(lamp.x.floor() as i32, level, lamp.z.floor() as i32);
                    in_sight(world, Pos::new(x, level, z), from)
                };
                match shine > 0.01 && level.is_none_or(seen) {
                    true => shine,
                    false => 0.0,
                }
            })
            .sum();
        Some(1.0 - (-1.6 * sum).exp())
    }

    /// How many levels under the shown one the floor of the room `at` is in is, seen from one of its upper levels
    /// (`tall::sunk`): the room is lit as from its floor. 0 elsewhere.
    #[func]
    fn sunk_under(&self, at: Vector3) -> i32 {
        let at = Pos::new(at.x.floor() as i32, 0, at.z.floor() as i32);
        self.tall.sunk_at(self.sim.bind().sim().world().size(), at)
    }

    /// The depth fade's factor, the same way, for what stands at `at` (its real height, whatever it is
    /// drawn at): that of the ground there, as the cut shader has it. White in the whole world.
    #[func]
    fn fade_at(&self, at: Vector3) -> Color {
        if !self.level_mode {
            return Color::WHITE;
        }
        let mut depth = self.sim.bind().view_level() as f32 - at.y;
        let width = self.roof_map.as_ref().map_or(0, |map| map.get_width());
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        let inside = x >= 0 && z >= 0 && x < width;
        if inside {
            depth -= self.sunk_under(at) as f32;
        }
        let column =
            (inside.then(|| 2 * (z * width + x) as usize)).and_then(|i| self.roofs.get(i..i + 2));
        // A foot may be a little in the ground.
        let open = column.is_some_and(|c| c[1] == 1 && at.y > f32::from(c[0]) - 0.3);
        let [r, g, b] = if open {
            cut_style::open_factor(depth)
        } else {
            cut_style::depth_factor(depth)
        };
        Color::from_rgb(r, g, b)
    }

    /// Draws the shown level's walls and hills this high, in blocks, for a level step to be seen as a move (main.gd `_move_rim`): from 0,
    /// where the last level's stood, up to the cut's own, or down to it. Picking goes by the cut's own.
    #[func]
    fn set_rim(&mut self, height: f32) {
        let share = height.max(0.0).to_variant();
        self.cut_material.set_shader_parameter("share", &share);
        self.cap_material.set_shader_parameter("share", &share);
        let lag = height - self.cut(0).share();
        (self.cut_material).set_shader_parameter("lag", &lag.to_variant());
    }

    /// The shown level drawn low in level mode, walls, hills and slopes alike, or at its full height
    /// (`walls::Cut`). At once: nothing is meshed again.
    #[func]
    fn set_low_walls(&mut self, on: bool) {
        self.low_walls = on;
        self.set_rim(self.cut(0).share());
        if let Some(cut) = self.shown() {
            self.lift_badges(cut.level);
        }
    }

    #[func]
    fn low_walls(&self) -> bool {
        self.low_walls
    }

    /// Where something at height `y` of the world is drawn: lower on a low level (`walls::Cut::drawn`),
    /// the same outside level mode.
    #[func]
    fn drawn_height(&self, y: f32) -> f32 {
        self.shown().map_or(y, |cut| cut.drawn(y))
    }

    /// Whether what is at height `y` of the world, not as drawn, is under the cut (`walls::Cut::keeps`); all is in the whole world.
    #[func]
    fn cut_keeps(&self, y: f32) -> bool {
        self.shown().is_none_or(|cut| cut.keeps(y))
    }

    /// Whether `block`, cut, shows the turf of a hill's top, not the mass (`mesher::is_turf`), for the
    /// shots.
    #[func]
    fn is_turf(&self, block: Vector3i) -> bool {
        let p = to_pos(block);
        self.shown().is_some_and(|cut| cut.level == p.y) && self.hills.top(p.x, p.z)
    }

    /// Height of the cut in level mode as it is drawn, in world units; the world's height otherwise.
    #[func]
    fn cut_height(&self) -> f32 {
        match self.shown() {
            Some(cut) => cut.top(),
            None => self.sim.bind().sim().world().size().y as f32,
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
        self.cut_material.ground.set_next_pass(material.as_ref());
        self.cut_material.wild.set_next_pass(material.as_ref());
        self.ghost = material.is_some();
        self.show_chunks();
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
        let Some(d) = flat_dir(rise) else {
            return mesh;
        };
        let mut top = block.y as f32 + 1.0 + margin;
        let cut = self.shown();
        if let Some(cut) = cut.filter(|cut| block.y != cut.level) {
            top = top.min(cut.top() + cut_margin);
        }
        let p = to_pos(block);
        let (mut positions, normals) = mesher::ramp_wedge(p, d, margin, top);
        if let Some(cut) = cut.filter(|cut| block.y == cut.level) {
            for p in &mut positions {
                p[1] = cut.drawn(p[1]);
            }
        }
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

    /// A queued ladder order's ghost (order_markers.gd `_refresh_markers`): the ladder it carves in `block`
    /// against `wall` (a unit vector), its level's rails and rungs as they will stand once dug
    /// (`mesher::ladder_level`), in `material` (the ramp orders' wedge material: seen through the
    /// block it is carved in, not through the terrain in front). Empty in level mode when the block
    /// is above the shown level (cut away), or for another `wall`.
    #[func]
    fn ladder_ghost(
        &self,
        block: Vector3i,
        wall: Vector3i,
        material: Gd<Material>,
    ) -> Gd<ArrayMesh> {
        let wall = flat_dir(wall);
        let above = self.level_mode && block.y > self.sim.bind().view_level();
        match wall.filter(|_| !above) {
            Some(d) => {
                let data = mesher::ladder_level(to_pos(block), d);
                to_array_mesh(&data, &material).unwrap_or_else(ArrayMesh::new_gd)
            }
            None => ArrayMesh::new_gd(),
        }
    }

    /// A spiral staircase of these `blocks` from the lowest, each left towards its one of `ways` (unit vectors), the first the upper half of its level
    /// if `high`, as it will stand (`mesher::spiral`), in `material`: with its post's end when `whole`, for the room tool's preview; an
    /// order's ghost otherwise, empty in level mode over the shown level.
    #[func]
    fn spiral_ghost(
        &self,
        blocks: Array<Vector3i>,
        ways: Array<Vector3i>,
        high: bool,
        whole: bool,
        material: Gd<Material>,
    ) -> Gd<ArrayMesh> {
        let level = self.sim.bind().view_level();
        let shown = |y: i32| whole || !self.level_mode || y <= level;
        let treads = (blocks.iter_shared().zip(ways.iter_shared()).enumerate())
            .filter_map(|(i, (b, way))| {
                let way = flat_dir(way)?;
                let high = high != (i % 2 == 1);
                Some((to_pos(b), Wind { way, high }))
            })
            .filter(|(p, _)| shown(p.y));
        to_array_mesh(&mesher::spiral(treads, whole), &material).unwrap_or_else(ArrayMesh::new_gd)
    }

    /// First block under a ray (in level mode, the first one not cut away), with what the current
    /// tool would do there: `{hit, block: Vector3i, normal: Vector3i, kind, ramp, order_rise,
    /// dig_error, waits}`. `ramp`: the direction the block rises towards if it is a ramp, as a
    /// unit Vector3i, zero for a cube. `order_rise`: for the ramp tools, the direction the ramp the
    /// order carves would rise towards (proposed by `TerrierSim::tool_order`, turned by R), zero
    /// otherwise. `dig_error`: empty if the order can be given (also when no dwarf can reach it
    /// yet: it waits). `waits`: the order would wait for a way in (no dwarf can reach it yet), or one given there
    /// does (`TerrierSim::order_waits`).
    /// Cheap enough to call every frame:
    /// the checks are cached until the world, the orders or a dwarf's cell change. Picks the
    /// world as it is, not the preview.
    #[func]
    fn pick(&mut self, origin: Vector3, direction: Vector3) -> VarDictionary {
        let dir = direction.normalized();
        let cut = self.shown();
        let mut bridge = self.sim.bind_mut();
        let (o, d) = (origin.to_array(), dir.to_array());
        let world = bridge.sim().world();
        let hit = match cut {
            Some(cut) => cut.raycast(world, o, d),
            None => world.raycast_below(o, d, 1000.0, world.size().y as f32),
        };
        let Some(hit) = hit else {
            return dict(&[("hit", false.to_variant())]);
        };
        pick_dict(
            &mut bridge,
            hit.block,
            &[("normal", to_v3i(hit.normal).to_variant())],
        )
    }

    /// In level mode, what the current tool points at along a ray, as `TerrierSlice.pick` gives it
    /// for the cell of the map: the shown level's cell `slice::pointed_column` finds, or, felling,
    /// the one of the tree the ray meets (`slice::pointed_tree`). `{hit: false}` outside level mode.
    #[func]
    fn pick_level(&mut self, origin: Vector3, direction: Vector3) -> VarDictionary {
        let cut = self.shown();
        let tall = std::mem::take(&mut self.tall);
        if let Some(wall) = self.picked_wall(&tall, origin, direction) {
            self.tall = tall;
            return wall;
        }
        let picked = self.pick_column(origin, direction, |bridge, o, d| {
            let (cut, world) = (cut?, bridge.sim().world());
            // The smooth tool works the wall whose side it points at, not the floor at its foot.
            if bridge.smooths() {
                let side = || {
                    let hit = cut.raycast(world, o, d)?;
                    let wall =
                        hit.normal.y == 0 && hit.block.y == cut.level && world.is_full(hit.block);
                    wall.then_some((hit.block.x, hit.block.z))
                };
                let wall = (tall.pointed_wall(world, cut, o, d))
                    .filter(|p| p.y >= cut.level)
                    .filter(|p| world.is_full(Pos { y: cut.level, ..*p }))
                    .map(|p| (p.x, p.z));
                if let Some(wall) = wall.or_else(side) {
                    return Some(wall);
                }
            }
            let tree = (bridge.fells())
                .then(|| slice::pointed_tree(world, cut, o, d))
                .flatten();
            match tree {
                Some(base) => Some((base.x, base.z)),
                None => (bridge.fills())
                    .then(|| slice::pointed_hole(world, cut, o, d))
                    .flatten()
                    // What rises over the level hides what is behind: not that, but the wall, or the floor at its foot.
                    .or_else(|| {
                        let wall =
                            (tall.pointed_wall(world, cut, o, d)).filter(|p| p.y > cut.level)?;
                        let (_, (dx, dz)) =
                            tall.wall_height(world, cut.level, (wall.x, wall.z), d.map(|way| -way));
                        Some(if bridge.goes_in_walls() {
                            (wall.x, wall.z)
                        } else {
                            (wall.x + dx, wall.z + dz)
                        })
                    })
                    .or_else(|| slice::pointed_column(world, bridge.sim().known(), cut, o, d)),
            }
        });
        self.tall = tall;
        picked
    }

    /// Whether `block` stands on rock down to the shown level: a wall's block does, one left at a room's ceiling hangs over it.
    #[func]
    fn rests(&self, block: Vector3i) -> bool {
        let bridge = self.sim.bind();
        (bridge.view_level()..=block.y)
            .all(|y| (bridge.sim().world()).is_full(Pos::new(block.x, y, block.z)))
    }

    /// Level mode: `(dx, levels, dz)` for the wall `block`, on any level of the room before it, how many levels of that wall show and the way to the
    /// tall room before it (`tall::Tall`), in the direction `toward` the camera; `levels` 0 when it is cut as any.
    #[func]
    fn wall_shown(&self, block: Vector3i, toward: Vector3) -> Vector3i {
        let bridge = self.sim.bind();
        let (world, level) = (bridge.sim().world(), bridge.view_level());
        let p = to_pos(block);
        if !self.level_mode || !world.is_full(p) {
            return Vector3i::ZERO;
        }
        let (high, (dx, dz)) = self
            .tall
            .wall_height(world, level, (p.x, p.z), toward.to_array());
        let under = self.tall.sunk_at(world.size(), p.offset(dx, 0, dz));
        let shows = p.y >= level - under && p.y < level + high;
        Vector3i::new(dx, if shows { high } else { 0 }, dz)
    }

    /// `pick_level` for a drag under way: the cell where the ray crosses `height`, the one its
    /// rectangle is drawn at, so the rectangle's corner stays under the pointer over walls and
    /// lower ground. Begun on the wall of a tall room, at `from`: the block pointed at while it is of that same wall.
    #[func]
    fn pick_level_at(
        &mut self,
        origin: Vector3,
        direction: Vector3,
        height: f32,
        from: Vector3i,
        on_wall: bool,
    ) -> VarDictionary {
        if on_wall {
            let tall = std::mem::take(&mut self.tall);
            let wall = self.picked_wall(&tall, origin, direction);
            self.tall = tall;
            let same = |d: &VarDictionary| {
                let at: Vector3i = d.at("block").to();
                at.x == from.x || at.z == from.z
            };
            if let Some(wall) = wall.filter(same) {
                return wall;
            }
        }
        self.pick_column(origin, direction, |bridge, o, d| {
            slice::column_at_height(bridge.sim().world(), height, o, d)
        })
    }
}

impl TerrierView {
    /// Digging or cancelling, the block of a wall the ray points at by its side, on any level in sight, a tall room's over the shown level too:
    /// as `pick_level`, `wall` true. Cancelling, one with an order on it: else the floor at its foot, whose own may be out of sight in a corridor.
    fn picked_wall(
        &mut self,
        tall: &tall::Tall,
        origin: Vector3,
        direction: Vector3,
    ) -> Option<VarDictionary> {
        let cut = self.shown()?;
        let mut bridge = self.sim.bind_mut();
        if !bridge.takes_walls() {
            return None;
        }
        let (o, d) = (origin.to_array(), direction.normalized().to_array());
        let sim = bridge.sim();
        let side = || {
            slice::pointed_side(sim.world(), sim.known(), cut, o, d)
                .filter(|&p| bridge.digs() || sim.designated_blocks().any(|at| at == p))
        };
        let block = (tall.pointed_wall(sim.world(), cut, o, d)).or_else(side)?;
        let cell = Vector2i::new(block.x, block.z);
        // Under the shown level it is a wall still, not a floor: told as from its own level.
        let shown = bridge.view_level();
        bridge.set_view_level(shown.min(block.y));
        let picked = pick_dict(
            &mut bridge,
            block,
            &[
                ("cell", cell.to_variant()),
                ("depth", 0.to_variant()),
                ("wall", true.to_variant()),
            ],
        );
        bridge.set_view_level(shown);
        Some(picked)
    }

    /// Brings `roofs` up to date over the columns of `chunks`, changed since the last call (all of
    /// them for a world of another size).
    fn update_roofs(&mut self, world: &World, grounds: &[i32], chunks: &BTreeSet<ChunkPos>) {
        let size = world.size();
        let columns = (size.x * size.z) as usize;
        let mut stale: BTreeSet<(i32, i32)> = chunks.iter().map(|c| (c.x, c.z)).collect();
        let same_size = (self.roof_map.as_ref())
            .is_some_and(|map| (map.get_width(), map.get_height()) == (size.x, size.z));
        if !same_size {
            self.roofs = vec![0; 2 * columns];
            let n = |v: i32| (v + CHUNK_SIZE - 1) / CHUNK_SIZE;
            stale = (0..n(size.z))
                .flat_map(|z| (0..n(size.x)).map(move |x| (x, z)))
                .collect();
        }
        let mut changed = !same_size;
        for (cx, cz) in stale {
            for z in cz * CHUNK_SIZE..((cz + 1) * CHUNK_SIZE).min(size.z) {
                for x in cx * CHUNK_SIZE..((cx + 1) * CHUNK_SIZE).min(size.x) {
                    let (i, top) = (
                        (z * size.x + x) as usize,
                        slice::roof(world, x, z).unwrap_or(0),
                    );
                    let column = [top.clamp(0, 255) as u8, u8::from(top >= grounds[i])];
                    let kept = &mut self.roofs[2 * i..2 * i + 2];
                    changed |= *kept != column;
                    kept.copy_from_slice(&column);
                }
            }
        }
        if !changed {
            return;
        }
        // The median: a plateau on one side of the map does not darken the plain.
        let mut heights: Vec<u8> = self.roofs.iter().step_by(2).copied().collect();
        let half = heights.len() / 2;
        let middle = f32::from(*heights.select_nth_unstable(half).1);
        self.whole_material
            .set_shader_parameter("middle", &middle.to_variant());
        self.cap_material
            .set_shader_parameter("middle", &middle.to_variant());
        let bytes = PackedByteArray::from(self.roofs.as_slice());
        if !put_map(&mut self.roof_map, size, Format::RG8, &bytes) {
            return;
        }
        self.cut_material
            .set_shader_parameter("roofs", &self.roof_map.to_variant());
        (self.glass_material).set_shader_parameter("roofs", &self.roof_map.to_variant());
        if let Some(eye) = &mut self.whole_material.eye {
            eye.set_shader_parameter("roofs", &self.roof_map.to_variant());
        }
        (self.model_material).set_shader_parameter("roofs", &self.roof_map.to_variant());
    }

    /// Tells the model's shader its cells: open, known, and under a roof or lower than the ground nobody dug. Only the tiles where something changed
    /// are looked through (`ModelCells`).
    fn update_model(&mut self, sim: &Sim, grounds: &[i32], stamps: &TileStamps, version: u64) {
        let size = sim.world().size();
        let layer = |cells: &ModelCells, z: i32| {
            let bytes = PackedByteArray::from(cells.layer(z));
            Image::create_from_data(size.x, size.y, false, Format::R8, &bytes)
        };
        let forgotten = self.model_of.is_none();
        self.model_of = Some(version);
        let rows = (self.model_cells).sync(sim.world(), sim.known(), grounds, stamps, forgotten);
        if rows.is_empty() {
            return;
        }
        if self.model_layers.len() != size.z as usize {
            self.model_layers = (0..size.z)
                .filter_map(|z| layer(&self.model_cells, z))
                .collect();
        } else {
            for z in rows {
                if let Some(image) = layer(&self.model_cells, z) {
                    self.model_layers.set(z as usize, &image);
                }
            }
        }
        let fits = |map: &Gd<ImageTexture3D>| {
            (map.get_width(), map.get_height(), map.get_depth()) == (size.x, size.y, size.z)
        };
        match &mut self.model_map {
            Some(map) if fits(map) => map.update(&self.model_layers),
            map => {
                let mut new = ImageTexture3D::new_gd();
                new.create(
                    Format::R8,
                    size.x,
                    size.y,
                    size.z,
                    false,
                    &self.model_layers,
                );
                self.model_material
                    .set_shader_parameter("inside", &new.to_variant());
                *map = Some(new);
            }
        }
        let top = self.model_cells.top();
        self.model_material
            .set_shader_parameter("top_cell", &(top as f32).to_variant());
        self.model_box = self
            .model_cells
            .dug()
            .map_or(Aabb::default(), |(low, high)| {
                let of = |p: Pos| Vector3::new(p.x as f32, p.y as f32, p.z as f32);
                Aabb::new(of(low), of(high) - of(low) + Vector3::ONE)
            });
    }

    /// Shows `growth` in `chunk`, its node made with the first ones. Nothing is meshed when it is what
    /// already grows there: most digs touch no grass, and its mesh costs more than the ground's.
    fn show_tufts(&mut self, chunk: ChunkPos, growth: Vec<Growth>) {
        if self.growth.get(&chunk) == Some(&growth) {
            return;
        }
        let tufts = grass::build_tufts(&growth);
        self.growth.insert(chunk, growth);
        let mesh = to_array_mesh(&tufts, &self.whole_material.wild.clone().upcast());
        if let Some(node) = self.tuft_nodes.get_mut(&chunk) {
            node.set_mesh(mesh.as_ref());
        } else if mesh.is_some() {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name(&format!("tufts_{}_{}_{}", chunk.x, chunk.y, chunk.z));
            node.set_mesh(mesh.as_ref());
            node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            node.set_material_override(self.wild_override().as_ref());
            node.set_visible(!self.model);
            self.base_mut().add_child(&node);
            self.tuft_nodes.insert(chunk, node);
        }
    }

    /// The highest level the cut draws anything of (`CUT_SHADER`'s `level` and `tallest`); none when all may be drawn: in the
    /// whole world, and with the ghost terrain, which is what is over the cut.
    fn highest_drawn(&self) -> Option<i32> {
        let (level, _) = self.shown_cut.as_ref()?;
        (self.level_mode && !self.ghost).then(|| mesher::highest_drawn(*level, self.highest))
    }

    /// Hides the chunks, and their tufts, that are wholly over the cut: their vertices went through two passes to draw nothing.
    fn show_chunks(&mut self) {
        let highest = self.highest_drawn();
        self.chunks_to = highest;
        let over = |chunk: &ChunkPos| highest.is_some_and(|top| mesher::is_over_cut(*chunk, top));
        for (chunk, node) in &mut self.chunk_nodes {
            node.set_visible(!over(chunk));
        }
        for (chunk, node) in &mut self.tuft_nodes {
            let small = self.bare.contains(chunk) && !self.ghost; // the ghost shows them from any distance
            node.set_visible(!over(chunk) && !self.model && !small);
        }
    }

    /// Gives the eye the ground and the tufts `chunk` has now (`set_eye`).
    fn show_to_eye(&mut self, chunk: ChunkPos) {
        let Some(mut nodes) = self.eye_nodes.take() else {
            return;
        };
        for tufts in [false, true] {
            let shown = if tufts {
                &self.tuft_nodes
            } else {
                &self.chunk_nodes
            };
            let mesh = shown.get(&chunk).and_then(|node| node.get_mesh());
            if let Some(node) = nodes.get_mut(&(chunk, tufts)) {
                node.set_mesh(mesh.as_ref());
            } else if mesh.is_some() {
                let mut node = MeshInstance3D::new_alloc();
                node.set_mesh(mesh.as_ref());
                node.set_layer_mask(EYE_LAYER);
                node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                node.set_material_override(self.whole_material.eye.as_ref());
                self.base_mut().add_child(&node);
                nodes.insert((chunk, tufts), node);
            }
        }
        self.eye_nodes = Some(nodes);
    }

    /// Brings `mown` up to date: the columns with something ordered, stored or lying on the ground's
    /// top. Its cells must read plainly, without blades through them.
    fn update_mown(&mut self, sim: &Sim, version: u64) {
        let world = sim.world();
        let cells = || {
            (sim.designated_blocks().map(Pos::up))
                .chain(sim.stockpile().map(|(cell, _)| cell))
                .chain(sim.items_on_ground().map(|(cell, _, _)| cell))
        };
        let size = world.size();
        let same_size = (self.mown_map.as_ref())
            .is_some_and(|map| (map.get_width(), map.get_height()) == (size.x, size.z));
        let (of, from) = &self.mown_of;
        if same_size && *of == version && cells().eq(from.iter().copied()) {
            return;
        }
        self.mown_of = (version, cells().collect());
        let on_top = |x: i32, z: i32, y: i32| slice::roof(world, x, z).is_some_and(|top| y >= top);
        let mown: BTreeSet<(i32, i32)> = (self.mown_of.1.iter())
            .filter(|p| on_top(p.x, p.z, p.y))
            .map(|p| (p.x, p.z))
            .collect();
        if same_size && mown == self.mown {
            return;
        }
        let mut bytes = vec![0; (size.x * size.z) as usize];
        for &(x, z) in &mown {
            bytes[(z * size.x + x) as usize] = 255;
        }
        self.mown = mown;
        let bytes = PackedByteArray::from(bytes);
        if !put_map(&mut self.mown_map, size, Format::R8, &bytes) {
            return;
        }
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("mown", &self.mown_map.to_variant());
        }
        (self.model_material).set_shader_parameter("mown", &self.mown_map.to_variant());
    }

    /// Brings `daylight` up to date, and what the shader is shown of it: `level`'s.
    fn update_daylight(
        &mut self,
        world: &World,
        grounds: &[i32],
        stamps: &TileStamps,
        version: u64,
        level: i32,
    ) {
        if self.day_of == Some((version, level)) {
            return;
        }
        let shown = self.day_of.is_some_and(|(_, of)| of == level);
        let changed = self.daylight.sync(world, grounds, stamps);
        self.day_of = Some((version, level));
        if shown && !changed {
            return;
        }
        let size = world.size();
        let bytes = PackedByteArray::from(self.daylight.level(level));
        if !put_map(&mut self.day_map, size, Format::R8, &bytes) {
            return;
        }
        self.cut_material
            .set_shader_parameter("day", &self.day_map.to_variant());
    }

    /// Brings `tall` up to date, and what the shaders are shown of it: before `update_solid`, whose
    /// `solid_of` tells for what both were last made.
    fn update_tall(&mut self, sim: &Sim, stamps: &TileStamps, version: u64, level: i32) {
        let works = sim.rooms_at_work();
        if self.works != works {
            self.works = works;
            self.solid_of = None;
        }
        if self.solid_of == Some((version, level)) {
            return;
        }
        let (world, known) = (sim.world(), sim.known());
        self.tall = (self.columns).heights(world, known, level, &self.works, stamps);
        let has_stairs = self.tall.has_stairs().to_variant();
        (self.cut_material).set_shader_parameter("has_stairs", &has_stairs);
        (self.cap_material).set_shader_parameter("has_stairs", &has_stairs);
        let size = world.size();
        let cells = self.tall.heights.iter().zip(&self.tall.stairs);
        let bytes: Vec<u8> = (cells.zip(self.columns.blocks()))
            .flat_map(|((&high, &stairs), block)| {
                // Its own stairs are seen through their door: the wall beside them opened on them, notched, its foot's contour bare.
                let open = block.open && !(block.step && stairs == tall::STAIRS);
                let on = |yes: bool| 255 * u8::from(yes);
                [high, on(block.ladder), on(open), stairs]
            })
            .collect();
        let bytes = PackedByteArray::from(bytes);
        if !put_map(&mut self.tall_map, size, Format::RGBA8, &bytes) {
            return;
        }
        let sunk = PackedByteArray::from(self.tall.sunk.as_slice());
        put_map(&mut self.sunk_map, size, Format::R8, &sunk);
        self.cut_material
            .set_shader_parameter("sunk", &self.sunk_map.to_variant());
        let highest = self.tall.heights.iter().copied().max().unwrap_or(0).max(1);
        self.highest = i32::from(highest);
        let tallest = (level as f32 + f32::from(highest)).to_variant();
        self.cut_material
            .set_shader_parameter("rooms", &self.tall_map.to_variant());
        self.cut_material.set_shader_parameter("tallest", &tallest);
        self.cap_material
            .set_shader_parameter("rooms", &self.tall_map.to_variant());
        let lids = mesher::build_lids(world, level, &self.tall);
        let material: Gd<Material> = self.cap_material.clone().upcast();
        let mesh = to_array_mesh(&lids, &material);
        if mesh.is_some() && self.lids.is_none() {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name("spiral_lids");
            self.base_mut().add_child(&node);
            self.lids = Some(node);
        }
        if let Some(node) = &mut self.lids {
            node.set_mesh(mesh.as_ref());
        }
    }

    /// Brings `solid` up to date: the full blocks of `level` (a ramp or a ladder lets light by), and
    /// `torches`. After `update_tall`, which looked through `columns`.
    fn update_solid(&mut self, world: &World, version: u64, level: i32) {
        let size = world.size();
        let same_size = (self.solid_map.as_ref())
            .is_some_and(|map| (map.get_width(), map.get_height()) == (size.x, size.z));
        if same_size && self.solid_of == Some((version, level)) {
            return;
        }
        self.solid_of = Some((version, level));
        // Those of the level, and of the rooms whose floor is lower, down to it (`tall::sunk`).
        let down = i32::from(self.tall.sunk.iter().copied().max().unwrap_or(0));
        let lower = (level - down..level)
            .flat_map(|y| (0..size.z).map(move |z| (y, z)))
            .flat_map(|(y, z)| (0..size.x).map(move |x| Pos::new(x, y, z)));
        let place = |i: usize| Pos::new(i as i32 % size.x, level, i as i32 / size.x);
        let here = (self.columns.blocks().enumerate())
            .filter(|(_, block)| block.torch)
            .map(|(i, _)| place(i));
        self.hung = (lower.chain(here))
            .filter_map(|p| Some((p, world.block(p).torch()?)))
            .filter(|&(p, side)| {
                p.y == level || level - p.y <= self.tall.sunk_at(size, side.step(p, 0))
            })
            .collect();
        self.torches = (self.hung.iter().copied())
            .filter(|&(p, _)| world.block(p).hung_torch().is_some_and(|t| t.lit))
            .collect();
        // The stairs of a tall room stand in its light, and so does their door (`update_tall`).
        let bytes: Vec<u8> = (self.columns.blocks().zip(&self.tall.stairs))
            .map(|(block, &stairs)| 255 * u8::from(stairs == 0 && block.full))
            .collect();
        let fronts: Vec<(i32, i32)> = (self.torches.iter())
            .map(|&(p, side)| side.step(p, 0))
            .map(|front| (front.x, front.z))
            .collect();
        let full = |x: i32, z: i32| bytes[(z * size.x + x) as usize] > 0;
        self.from_torch = torch_room::steps(size.x, size.z, full, &fronts);
        let bytes = PackedByteArray::from(bytes);
        if !put_map(&mut self.solid_map, size, Format::R8, &bytes) {
            return;
        }
        self.cut_material
            .set_shader_parameter("solid", &self.solid_map.to_variant());
    }

    /// Where the flames of the shown level's torches are drawn, in level mode.
    fn torch_flames(&self) -> Vec<Vector3> {
        self.flames_of(&self.torches)
    }

    /// The same of the torches `of`, burning or not.
    fn flames_of(&self, of: &[(Pos, Dir)]) -> Vec<Vector3> {
        let Some(cut) = self.shown() else {
            return Vec::new();
        };
        let [out, up] = mesher::FLAME_AT;
        (of.iter())
            .map(|&(p, side)| {
                let (dx, dz) = side.delta();
                let from = |c: i32, d: i32| c as f32 + 0.5 + d as f32 * (0.5 + out);
                let y = cut.drawn(p.y as f32 + up);
                Vector3::new(from(p.x, dx), y, from(p.z, dz))
            })
            .collect()
    }

    /// How `level` is drawn in level mode.
    fn cut(&self, level: i32) -> Cut {
        Cut {
            level,
            low: self.low_walls,
        }
    }

    /// `TerrierSim::ground_height` and `tread_height` (none where it finds none), `near` and what they give as it is drawn.
    /// The ground as it is drawn, to be asked many times over (`FootPlacement`).
    pub fn drawn(&self) -> Drawn<'_> {
        Drawn {
            cut: self.shown(),
            sim: self.sim.bind(),
        }
    }

    /// How the shown level is drawn, in level mode.
    fn shown(&self) -> Option<Cut> {
        (self.level_mode).then(|| self.cut(self.sim.bind().view_level()))
    }

    /// Puts the badges just over the cut at `level`, as it is drawn.
    fn lift_badges(&mut self, level: i32) {
        let y = self.cut(level).top() + 0.05;
        for badge in self.depth_marks.iter_mut().chain(&mut self.ladder_badges) {
            let mut at = badge.node.get_position();
            at.y = y;
            badge.node.set_position(at);
        }
    }

    fn pick_column(
        &mut self,
        origin: Vector3,
        direction: Vector3,
        column: impl Fn(&TerrierSim, [f32; 3], [f32; 3]) -> Option<(i32, i32)>,
    ) -> VarDictionary {
        let dir = direction.normalized();
        let mut bridge = self.sim.bind_mut();
        let (o, d) = (origin.to_array(), dir.to_array());
        match column(&bridge, o, d) {
            Some((x, z)) => pick_cell(&mut bridge, Vector2i::new(x, z)),
            None => dict(&[("hit", false.to_variant())]),
        }
    }

    fn override_material(&self) -> Option<Gd<ShaderMaterial>> {
        let model = self.model.then(|| self.model_material.clone());
        (self.level_mode.then(|| self.cut_material.ground.clone())).or(model)
    }

    /// The same for the tufts and what else is wild.
    fn wild_override(&self) -> Option<Gd<ShaderMaterial>> {
        self.level_mode.then(|| self.cut_material.wild.clone())
    }
}

/// The direction `v` points in along the ground, its height aside, when it is a unit vector there.
fn flat_dir(v: Vector3i) -> Option<Dir> {
    Dir::ALL.into_iter().find(|d| d.delta() == (v.x, v.z))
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

/// Shows `bytes`, a texel a column of a world of `size`, in `map`: updated when it has that size, else made again. False,
/// `map` left as it was, when they make no image.
fn put_map(
    map: &mut Option<Gd<ImageTexture>>,
    size: Pos,
    format: Format,
    bytes: &PackedByteArray,
) -> bool {
    let Some(image) = Image::create_from_data(size.x, size.z, false, format, bytes) else {
        return false;
    };
    match map {
        Some(map) if (map.get_width(), map.get_height()) == (size.x, size.z) => map.update(&image),
        map => *map = ImageTexture::create_from_image(&image),
    }
    true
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
        &PackedInt32Array::from(data.indices.as_slice()).to_variant(),
    );
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh.surface_set_material(0, material);
    Some(mesh)
}
