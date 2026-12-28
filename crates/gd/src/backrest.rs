//! What an idle dwarf can lean his back on: a wall or a tree beside him. The view alone moves him.

use terrier_sim::world::ObjectKind;
use terrier_sim::{Dir, Pos, Sim};

use crate::mesher;

/// How far a tree's trunk stands out from the middle of its cell at a dwarf's shoulders (props.gd `tree`).
const TRUNK: f32 = 0.11;

/// How far from the middle of `cell` the dwarf there finds something to lean on towards `way`: a tree, or a wall with
/// nothing hung on it. `None` for what an order is about to take away or to work on (dug, carved, smoothed, felled).
pub fn backrest(sim: &Sim, cell: Pos, way: Dir) -> Option<f32> {
    let world = sim.world();
    let (dx, dz) = way.delta();
    let at = cell.offset(dx, 0, dz);
    if !world.in_bounds(at) || !world.is_full(cell.down()) {
        return None;
    }
    // A ramp carved under a block takes that block too, for headroom.
    if (sim.tasks().iter()).any(|t| t.target == at || t.target == at.down()) {
        return None;
    }
    if let Some(object) = world.object_at(at) {
        return (object.kind == ObjectKind::Tree).then_some(1.0 - TRUNK);
    }
    let torch = world.block(at).torch() == Some(way.opposite());
    if !world.is_full(at) || torch || world.is_ladder(cell) {
        return None;
    }
    Some(0.5 - mesher::stands_out(world, at, [-dx, 0, -dz]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{BlockKind, OrderKind, World};

    const CELL: Pos = Pos::new(4, 1, 4);

    /// A floor of rock with a wall, one block high, east of `CELL`.
    fn walled() -> Sim {
        let mut world = World::new(Pos::new(9, 5, 9));
        for z in 0..9 {
            for x in 0..9 {
                world.set(Pos::new(x, 0, z), BlockKind::Rock);
            }
            world.set(Pos::new(5, 1, z), BlockKind::Rock);
        }
        Sim::with_world(1, world, &[CELL])
    }

    #[test]
    fn he_leans_on_the_wall_beside_him_only() {
        let sim = walled();
        assert_eq!(backrest(&sim, CELL, Dir::PlusX), Some(0.5));
        for way in [Dir::MinusX, Dir::PlusZ, Dir::MinusZ] {
            assert_eq!(backrest(&sim, CELL, way), None, "{way:?}");
        }
    }

    #[test]
    fn he_leaves_a_wall_to_be_dug_and_comes_back_if_the_order_goes() {
        let mut sim = walled();
        let order = (sim.order(CELL.offset(1, 0, 0), OrderKind::Dig)).expect("a wall to dig");
        assert_eq!(backrest(&sim, CELL, Dir::PlusX), None);
        sim.cancel(&[order]);
        assert_eq!(backrest(&sim, CELL, Dir::PlusX), Some(0.5));
    }

    #[test]
    fn he_leaves_a_tree_to_be_felled() {
        let mut sim = Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let (tree, cell, way) = (sim.world().objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .filter(|o| sim.check_order(o.pos, OrderKind::Fell).is_ok())
            .flat_map(|o| Dir::ALL.map(|d| (o.pos, o.pos.offset(-d.delta().0, 0, -d.delta().1), d)))
            .find(|&(_, cell, way)| backrest(&sim, cell, way).is_some())
            .expect("a tree beside open ground");
        assert_eq!(backrest(&sim, cell, way), Some(1.0 - TRUNK));
        sim.order(tree, OrderKind::Fell).expect("a tree to fell");
        assert_eq!(backrest(&sim, cell, way), None);
    }
}
