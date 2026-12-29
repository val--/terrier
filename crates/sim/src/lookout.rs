//! Where a dwarf has a view: on a height, out of doors, with the land falling away before him. Free time takes him there
//! (`Sim::lookout_path`); the 3D view turns him to it (`dwarf_view.gd`).

use crate::world::{ObjectKind, Pos, World};

/// How far he looks (cells), and by how much the land is lower there, at least, from `NEAR` cells on; nearer it is
/// no higher than he stands. One level: the hills one walks up are no steeper, and higher ones are cliffs.
const FAR: i32 = 8;
const NEAR: i32 = 2;
const DROP: i32 = 1;
/// No tree stands before him this near.
const CLEAR: i32 = 5;

/// The way with the widest view from `cell` (cells along x and z, each -1, 0 or 1), if there is one, and how wide
/// and deep it is, to compare.
pub fn lookout(world: &World, cell: Pos) -> Option<((i32, i32), i32)> {
    if world.surface_level(cell.x, cell.z) != Some(cell.y) || !world.is_floor(cell) {
        return None;
    }
    let ways = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let depths = ways.map(|way| depth(world, cell, way));
    // Of two as deep, the one with more to see on both sides.
    let wide = |i: usize| {
        let side = |k: usize| depths[(i + k) % 8].unwrap_or(0);
        depths[i].map(|deep| 2 * deep + side(1) + side(7))
    };
    let (wide, best) = (0..8).filter_map(|i| Some((wide(i)?, 8 - i))).max()?;
    Some((ways[8 - best], wide))
}

/// How far down the land goes in all that way, `None` where something hides it.
fn depth(world: &World, cell: Pos, (dx, dz): (i32, i32)) -> Option<i32> {
    let mut sum = 0;
    for step in 1..=FAR {
        // As far in a slant as straight.
        let k = if dx != 0 && dz != 0 {
            (step as f32 * 0.71).round() as i32
        } else {
            step
        };
        let (x, z) = (cell.x + dx * k, cell.z + dz * k);
        let Some(ground) = world.surface_level(x, z) else {
            return (step > NEAR).then_some(sum); // the land's end
        };
        let drop = cell.y - ground;
        if drop < if step < NEAR { 0 } else { DROP } {
            return None;
        }
        let tree = world.object_at(Pos::new(x, ground, z));
        if step <= CLEAR && tree.is_some_and(|o| o.kind == ObjectKind::Tree) {
            return None;
        }
        sum += drop.min(6);
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::BlockKind;

    /// A meadow, its floor at y = 1, with a hill `height` blocks high over x < 8.
    fn hill(height: i32) -> World {
        let mut world = World::new(Pos::new(24, 10, 16));
        for z in 0..16 {
            for x in 0..24 {
                for y in 0..=(if x < 8 { height } else { 0 }) {
                    world.set(Pos::new(x, y, z), BlockKind::Grass);
                }
            }
        }
        world
    }

    #[test]
    fn he_looks_out_from_the_edge_of_a_height_only() {
        let world = hill(3);
        assert_eq!(
            lookout(&world, Pos::new(7, 4, 8)).map(|l| l.0),
            Some((1, 0))
        );
        assert_eq!(
            lookout(&world, Pos::new(3, 4, 8)),
            None,
            "far from the edge"
        );
        assert_eq!(lookout(&world, Pos::new(12, 1, 8)), None, "in the meadow");
        let wide = |height: i32| {
            let edge = Pos::new(7, height + 1, 8);
            lookout(&hill(height), edge).expect("a view").1
        };
        assert!(wide(3) > wide(1), "the higher, the wider");
    }

    #[test]
    fn nothing_hides_the_view_nor_covers_him() {
        let mut world = hill(3);
        world.add_object(ObjectKind::Tree, Pos::new(10, 1, 8));
        let way = lookout(&world, Pos::new(7, 4, 8));
        assert!(way.is_some_and(|w| w.0 != (1, 0)), "past the tree: {way:?}");
        for z in 0..16 {
            for y in 1..5 {
                world.set(Pos::new(13, y, z), BlockKind::Rock);
            }
        }
        assert_eq!(lookout(&world, Pos::new(7, 4, 8)), None, "a wall of rock");
        let mut world = hill(3);
        world.set(Pos::new(7, 7, 8), BlockKind::Rock);
        assert_eq!(lookout(&world, Pos::new(7, 4, 8)), None, "a roof");
    }
}
