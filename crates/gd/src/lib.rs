//! Godot bridge around the simulation. `TerrierSim` (bridge.rs) owns the sim and is the only
//! thing that advances it or gives orders; the two views read it: `TerrierView` (view3d.rs,
//! chunk meshes and ray picking) and `TerrierSlice` (view2d.rs, a one-level map). GDScript
//! gets coarse data only (events per frame, dwarf poses, picking results), never per-block calls.

mod bridge;
mod cut_style;
mod dig_check;
mod hit;
mod mesher;
mod palette;
mod slice;
mod tool;
mod view2d;
mod view3d;

use godot::prelude::*;
use terrier_sim::{Dir, Pos, World};

struct TerrierExtension;

#[gdextension]
unsafe impl ExtensionLibrary for TerrierExtension {}

fn dict(entries: &[(&str, Variant)]) -> VarDictionary {
    let mut d = VarDictionary::new();
    for (k, v) in entries {
        d.set(&k.to_variant(), v);
    }
    d
}

fn to_v3i(p: Pos) -> Vector3i {
    Vector3i::new(p.x, p.y, p.z)
}

fn floor_centre(p: Pos) -> Vector3 {
    Vector3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5)
}

/// The direction the ramp at `p` rises towards, zero if there is none.
fn ramp_vector(world: &World, p: Pos) -> Vector3i {
    world.ramp(p).map_or(Vector3i::ZERO, dir_vector)
}

fn dir_vector(d: Dir) -> Vector3i {
    let (dx, dz) = d.delta();
    Vector3i::new(dx, 0, dz)
}
