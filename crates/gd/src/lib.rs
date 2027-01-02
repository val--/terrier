//! Godot bridge around the simulation. `TerrierSim` (bridge.rs) owns the sim and is the only
//! thing that advances it or gives orders; the two views read it: `TerrierView` (view3d.rs,
//! chunk meshes and ray picking) and `TerrierSlice` (view2d.rs, a one-level map). GDScript
//! gets coarse data only (events per frame, dwarf poses, picking results), never per-block calls.

mod aside;
mod backrest;
mod blocked;
mod bridge;
mod buried;
mod bushes;
mod cut_style;
mod daylight;
mod debris;
mod dig_check;
mod eyes;
mod face;
mod feet;
mod grass;
mod hills;
mod hit;
mod lively;
mod meadow_style;
mod mesher;
mod model_cells;
mod mouths;
mod palette;
mod pit;
mod posture;
mod save_file;
mod side;
mod sites;
mod slice;
mod stairs;
mod tall;
mod tiles;
mod tool;
mod torch_room;
mod turns;
mod view2d;
mod view3d;
mod walls;
mod wild;

use godot::prelude::*;
use terrier_sim::{Dir, Pos, World};

use crate::bridge::TerrierSim;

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

/// What the views' `pick` gives for a hit on `block`: `{hit: true, block, kind, ramp, ladder,
/// order_block, order_rise, ramp_note, dig_error}` (see `TerrierView.pick`; `order_block`: where
/// the tool's order goes, `TerrierSim::ramp_target`, for the fill tool too; `ramp_note`: `TerrierSim::ramp_note`; `ladder`: a ladder block), the ladder
/// it is part of if any (`ladder_cells`, `ladder_text`), and the view's own `extra` entries.
fn pick_dict(bridge: &mut TerrierSim, block: Pos, extra: &[(&str, Variant)]) -> VarDictionary {
    let (rise, check) = bridge.tool_order(block);
    // Its order would wait, or one given there waits (`order_waits`), for a way in.
    let waits = check == Ok(true) || bridge.order_waits(block);
    let kind = format!("{:?}", bridge.sim().world().get(block));
    let ramp = ramp_vector(bridge.sim().world(), block);
    let mut d = dict(&[
        ("hit", true.to_variant()),
        ("block", to_v3i(block).to_variant()),
        ("kind", kind.to_variant()),
        ("ramp", ramp.to_variant()),
        ("ladder", bridge.sim().world().is_ladder(block).to_variant()),
        (
            "order_rise",
            rise.map_or(Vector3i::ZERO, dir_vector).to_variant(),
        ),
        (
            "order_block",
            to_v3i(bridge.ramp_target(block)).to_variant(),
        ),
        ("ramp_note", bridge.ramp_note(block).to_variant()),
        ("dig_error", check.err().unwrap_or_default().to_variant()),
        ("waits", waits.to_variant()),
    ]);
    // The ladder under the cursor, if any: its blocks and the levels it links (`ladder_hover`).
    if let Some((cells, text)) = bridge.ladder_hover(block) {
        let cells: Array<Vector3i> = cells.into_iter().map(to_v3i).collect();
        d.set("ladder_cells", &cells.to_variant());
        d.set("ladder_text", &text.to_variant());
    }
    for (k, v) in extra {
        d.set(&k.to_variant(), v);
    }
    d
}

/// What pointing at `cell` (x, z) of the shown level gives, on the map (`TerrierSlice.pick`) and in
/// the 3D view cut at the level (`TerrierView.pick_level`): the tools do the same in both.
fn pick_cell(bridge: &mut TerrierSim, cell: Vector2i) -> VarDictionary {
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
    let mut d = pick_dict(
        bridge,
        block,
        &[
            ("cell", cell.to_variant()),
            ("depth", (level - block.y).to_variant()),
            ("off_order", off_order.to_variant()),
        ],
    );
    // A dig pointed at the other one's blocks: refused before the click (`Tool::wrong_level`).
    if let Some(why) = bridge.wrong_tool(block) {
        d.set("dig_error", &why.to_variant());
        d.set("waits", &bridge.order_waits(block).to_variant());
        d.set("wrong_tool", &true.to_variant());
    }
    d
}

fn to_v3i(p: Pos) -> Vector3i {
    Vector3i::new(p.x, p.y, p.z)
}

fn to_pos(v: Vector3i) -> Pos {
    Pos::new(v.x, v.y, v.z)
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
