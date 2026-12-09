//! The 3D view: one mesh per 16³ chunk, rebuilt only for chunks the sim changed, and ray
//! picking. Reads the world from the shared `TerrierSim`; does nothing while not synced.

use std::collections::HashMap;
use std::time::Instant;

use godot::classes::base_material_3d::Flags;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{ArrayMesh, INode3D, MeshInstance3D, Node3D, StandardMaterial3D};
use godot::prelude::*;
use terrier_sim::ChunkPos;

use crate::bridge::TerrierSim;
use crate::{dict, mesher, ramp_vector, to_v3i};

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct TerrierView {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    chunk_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    material: Gd<StandardMaterial3D>,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for TerrierView {
    fn init(base: Base<Node3D>) -> Self {
        let mut material = StandardMaterial3D::new_gd();
        material.set_flag(Flags::ALBEDO_FROM_VERTEX_COLOR, true);
        material.set_flag(Flags::SRGB_VERTEX_COLOR, true);
        material.set_roughness(0.95);
        Self {
            sim: OnEditor::default(),
            chunk_nodes: HashMap::new(),
            material,
            base,
        }
    }
}

#[godot_api]
impl TerrierView {
    /// Rebuilds the meshes of every chunk changed since the last call (all of them the first
    /// time). Returns `{chunks, usec}`. Call each frame while the 3D view is shown; changes
    /// made while it is hidden wait here until then.
    #[func]
    fn sync_terrain(&mut self) -> VarDictionary {
        let start = Instant::now();
        let mut sim = self.sim.clone();
        let mut bridge = sim.bind_mut();
        let chunks = bridge.take_changed_chunks();
        for &chunk in &chunks {
            let data = mesher::build_chunk(bridge.sim().world(), chunk);
            let mesh = to_array_mesh(&data, &self.material);
            let mut node = match self.chunk_nodes.get(&chunk) {
                Some(node) => node.clone(),
                None => {
                    let mut node = MeshInstance3D::new_alloc();
                    node.set_name(&format!("chunk_{}_{}_{}", chunk.x, chunk.y, chunk.z));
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
        dict(&[
            ("chunks", (chunks.len() as i64).to_variant()),
            ("usec", (start.elapsed().as_micros() as i64).to_variant()),
        ])
    }

    /// First block under a ray, with whether it could be dug:
    /// `{hit, block: Vector3i, normal: Vector3i, kind, ramp, dig_error}` (`ramp`: the direction
    /// a ramp rises towards as a unit Vector3i, zero for a cube; `dig_error` empty if diggable).
    /// Cheap enough to call every frame: the dig check is cached per block until the world,
    /// the orders or a dwarf's cell change.
    #[func]
    fn pick(&mut self, origin: Vector3, direction: Vector3) -> VarDictionary {
        let dir = direction.normalized();
        let mut bridge = self.sim.bind_mut();
        let hit = bridge.sim().world().raycast(
            [origin.x, origin.y, origin.z],
            [dir.x, dir.y, dir.z],
            1000.0,
        );
        match hit {
            None => dict(&[("hit", false.to_variant())]),
            Some(hit) => {
                let kind = format!("{:?}", bridge.sim().world().get(hit.block));
                let ramp = ramp_vector(bridge.sim().world(), hit.block);
                let error = bridge.check_dig(hit.block).err();
                dict(&[
                    ("hit", true.to_variant()),
                    ("block", to_v3i(hit.block).to_variant()),
                    ("normal", to_v3i(hit.normal).to_variant()),
                    ("kind", kind.to_variant()),
                    ("ramp", ramp.to_variant()),
                    (
                        "dig_error",
                        error.map_or(String::new(), |e| e.to_string()).to_variant(),
                    ),
                ])
            }
        }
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
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(data.indices.clone()).to_variant(),
    );
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh.surface_set_material(0, material);
    Some(mesh)
}
