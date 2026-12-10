//! The 3D view: one mesh per 16³ chunk, rebuilt only for chunks the sim changed, and ray
//! picking. Reads the world from the shared `TerrierSim`; does nothing while not synced.
//!
//! Level mode (the level cutaway) shows the world up to the shared view level only, cut
//! `mesher::CUT_HEIGHT` into it, as the 2D map shows it. A level change rebuilds nothing but one
//! small mesh: the chunk meshes switch to a shader that drops the faces of blocks above the level
//! (each vertex carries its block's level) and cuts the level's own blocks at the cut height,
//! and a cap mesh closes the cut blocks with a dark top (`mesher::build_caps`). One extra draw
//! call (plus its shadow). Whole-world mode (the default) is the plain material, as before.

use std::collections::HashMap;
use std::time::Instant;

use godot::classes::base_material_3d::Flags;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, INode3D, MeshInstance3D, Node3D, Shader, ShaderMaterial, StandardMaterial3D,
};
use godot::prelude::*;
use terrier_sim::ChunkPos;

use crate::bridge::TerrierSim;
use crate::mesher::{self, CUT_HEIGHT};
use crate::tool::picked_side;
use crate::{dict, dir_vector, ramp_vector, to_v3i};

/// The chunk material in level mode: `StandardMaterial3D` with sRGB vertex colours and roughness
/// 0.95 (the whole-world material), plus the cut. `UV.x` is the vertex's block level.
const CUT_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;

// Blocks above `level` are dropped whole: their faces collapse to a point, so they cost no
// fragments and cast no shadow. The faces left are cut at the height `cut_y`.
uniform float level = 0.0;
uniform float cut_y = 0.4;

varying float world_y;

void vertex() {
	if (UV.x > level + 0.5) {
		VERTEX = vec3(0.0);
	}
	world_y = (MODEL_MATRIX * vec4(VERTEX, 1.0)).y;
	if (!OUTPUT_IS_SRGB) {
		COLOR.rgb = mix(pow((COLOR.rgb + vec3(0.055)) * (1.0 / (1.0 + 0.055)), vec3(2.4)),
				COLOR.rgb * (1.0 / 12.92), lessThan(COLOR.rgb, vec3(0.04045)));
	}
}

void fragment() {
	if (world_y > cut_y) {
		discard;
	}
	ALBEDO = COLOR.rgb;
	ROUGHNESS = 0.95;
}
"#;

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct TerrierView {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    chunk_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    material: Gd<StandardMaterial3D>,
    cut_material: Gd<ShaderMaterial>,
    caps: Option<Gd<MeshInstance3D>>,
    level_mode: bool,
    /// What the chunks and caps show: `None` the whole world, else (level, world version).
    shown_cut: Option<(i32, u64)>,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for TerrierView {
    fn init(base: Base<Node3D>) -> Self {
        let mut material = StandardMaterial3D::new_gd();
        material.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        material.set_flag(Flags::SRGB_VERTEX_COLOR, true);
        material.set_roughness(0.95);
        let mut shader = Shader::new_gd();
        shader.set_code(CUT_SHADER);
        let mut cut_material = ShaderMaterial::new_gd();
        cut_material.set_shader(&shader);
        Self {
            sim: OnEditor::default(),
            chunk_nodes: HashMap::new(),
            material,
            cut_material,
            caps: None,
            level_mode: false,
            shown_cut: None,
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
        let chunks = bridge.take_changed_chunks();
        let override_material = self.override_material();
        for &chunk in &chunks {
            let data = mesher::build_chunk(bridge.sim().world(), chunk);
            let mesh = to_array_mesh(&data, &self.material);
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
        let wanted = self
            .level_mode
            .then(|| (bridge.view_level(), bridge.world_version()));
        let (mut cut_usec, mut caps) = (-1, 0);
        if wanted != self.shown_cut {
            let start = Instant::now();
            caps = self.show_cut(bridge.sim().world(), wanted);
            cut_usec = start.elapsed().as_micros() as i64;
        }
        dict(&[
            ("chunks", (chunks.len() as i64).to_variant()),
            ("usec", usec.to_variant()),
            ("cut_usec", cut_usec.to_variant()),
            ("caps", caps.to_variant()),
        ])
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

    /// First block under a ray (in level mode, the first one not cut away), with what the current
    /// tool would do there: `{hit, block: Vector3i, normal: Vector3i, kind, ramp, order_rise,
    /// dig_error}`. `ramp`: the direction the block rises towards if it is a ramp, as a unit
    /// Vector3i, zero for a cube. `order_rise`: for the ramp tools, the direction the ramp the
    /// order carves would rise towards (from the side pointed at, see `tool`), zero otherwise.
    /// `dig_error`: empty if the order can be given. Cheap enough to call every frame: the check
    /// is cached until the world, the orders or a dwarf's cell change.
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
        let b = hit.block;
        // Where the ray meets the block's top (or the cut): the side it points at, if the hit
        // is not on a side face.
        let top = (b.y as f32 + 1.0).min(ceiling);
        let t = if d[1].abs() > 1e-6 {
            (top - o[1]) / d[1]
        } else {
            0.0
        };
        let side = picked_side(
            (hit.normal.x, hit.normal.y, hit.normal.z),
            o[0] + d[0] * t - b.x as f32,
            o[2] + d[2] * t - b.z as f32,
        );
        let order = bridge.tool_kind().order(side);
        let kind = format!("{:?}", bridge.sim().world().get(b));
        let ramp = ramp_vector(bridge.sim().world(), b);
        let error = bridge.check_order(b, order).err();
        dict(&[
            ("hit", true.to_variant()),
            ("block", to_v3i(b).to_variant()),
            ("normal", to_v3i(hit.normal).to_variant()),
            ("kind", kind.to_variant()),
            ("ramp", ramp.to_variant()),
            (
                "order_rise",
                order.ramp().map_or(Vector3i::ZERO, dir_vector).to_variant(),
            ),
            (
                "dig_error",
                error.map_or(String::new(), |e| e.to_string()).to_variant(),
            ),
        ])
    }
}

impl TerrierView {
    fn override_material(&self) -> Option<Gd<ShaderMaterial>> {
        self.level_mode.then(|| self.cut_material.clone())
    }

    /// Shows `cut` (see `shown_cut`); returns the number of caps.
    fn show_cut(&mut self, world: &terrier_sim::World, cut: Option<(i32, u64)>) -> i64 {
        if cut.is_some() != self.shown_cut.is_some() {
            let material = self.override_material();
            for node in self.chunk_nodes.values_mut() {
                node.set_material_override(material.as_ref());
            }
        }
        self.shown_cut = cut;
        let mut caps = self.caps_node();
        let Some((level, _)) = cut else {
            caps.set_visible(false);
            return 0;
        };
        self.cut_material
            .set_shader_parameter("level", &(level as f32).to_variant());
        self.cut_material
            .set_shader_parameter("cut_y", &(level as f32 + CUT_HEIGHT).to_variant());
        let data = mesher::build_caps(world, level);
        let count = data.indices.len() as i64 / 6;
        match to_array_mesh(&data, &self.material) {
            Some(mesh) => caps.set_mesh(&mesh),
            None => caps.set_mesh(Option::<&Gd<ArrayMesh>>::None),
        }
        caps.set_visible(true);
        count
    }

    fn caps_node(&mut self) -> Gd<MeshInstance3D> {
        if let Some(node) = &self.caps {
            return node.clone();
        }
        let mut node = MeshInstance3D::new_alloc();
        node.set_name("level_caps");
        self.base_mut().add_child(&node);
        self.caps = Some(node.clone());
        node
    }
}

fn to_array_mesh(
    data: &mesher::MeshData,
    material: &Gd<StandardMaterial3D>,
) -> Option<Gd<ArrayMesh>> {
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
            .map(|&l| Vector2::new(l, 0.0))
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
