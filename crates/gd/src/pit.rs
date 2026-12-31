//! The planning view's hole in the land (`TerrierView::set_pit`): a box one looks into from any side, the ground and what stands on it left
//! out where they would hide it.

use std::hash::{DefaultHasher, Hash, Hasher};

use godot::prelude::*;
use terrier_sim::{Pos, World};

/// How near a crown or a boulder comes to the line of its middle, in metres.
const HALF_WIDE: f32 = 1.5;
/// Points looked at from the foot to the top of what stands on the land, this far apart.
const EVERY: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pit {
    pub low: Vector3,
    pub high: Vector3,
}

impl Pit {
    /// Whether the line of sight from `eye` goes on into it past `at`: `sees_pit` of the shader (`MODEL_ONLY`).
    pub fn seen_past(&self, eye: Vector3, at: Vector3) -> bool {
        let along = at - eye;
        let axes = [
            (eye.x, along.x, self.low.x, self.high.x),
            (eye.y, along.y, self.low.y, self.high.y),
            (eye.z, along.z, self.low.z, self.high.z),
        ];
        let (enter, leave) = (axes.iter()).fold((1.0f32, f32::INFINITY), |(near, far), axis| {
            let &(from, by, low, high) = axis;
            let by = if by.abs() < 1e-5 { 1e-5 } else { by };
            let (one, other) = ((low - from) / by, (high - from) / by);
            (near.max(one.min(other)), far.min(one.max(other)))
        });
        leave > enter + 1e-4
    }

    /// Whether what stands on `foot`, `tall` metres, is before it or over it, seen from `eye`.
    pub fn hidden_by(&self, eye: Vector3, foot: Vector3, tall: f32) -> bool {
        let look = foot - eye;
        let across = Vector3::new(-look.z, 0.0, look.x)
            .try_normalized()
            .unwrap_or(Vector3::RIGHT);
        (0..=(tall / EVERY).ceil() as i32).any(|k| {
            let at = foot + Vector3::UP * (k as f32 * EVERY).min(tall);
            [-HALF_WIDE, 0.0, HALF_WIDE]
                .iter()
                .any(|&by| self.seen_past(eye, at + across * by))
        })
    }
}

/// The level just over the lowest ground of the columns from `from` up to `to`, left out (x, z); the world's height when there are none.
pub(crate) fn lowest_ground(world: &World, from: (i32, i32), to: (i32, i32)) -> i32 {
    (from.1..to.1)
        .flat_map(|z| (from.0..to.0).map(move |x| world.surface_level(x, z).unwrap_or(0)))
        .min()
        .unwrap_or(world.size().y)
}

/// How far from the column behind a wall the blocks lie that shape the ground there: a rounded foot looks at its neighbours, and on the
/// world's edge the column taken is the one before.
const SHAPED_BY: i32 = 2;

/// A number for the ground the walls of a pit over the columns from `from` up to `to`, left out, are drawn from: another when a block of it
/// changed. The ground is that just behind each side, and what shapes it.
pub(crate) fn rim_print(world: &World, from: (i32, i32), to: (i32, i32)) -> u64 {
    let size = world.size();
    let mut ground = Vec::new();
    let near = |at: i32, side: i32| (at - side).abs() <= SHAPED_BY;
    for z in (from.1 - 1 - SHAPED_BY).max(0)..(to.1 + 1 + SHAPED_BY).min(size.z) {
        for x in (from.0 - 1 - SHAPED_BY).max(0)..(to.0 + 1 + SHAPED_BY).min(size.x) {
            if near(x, from.0 - 1) || near(x, to.0) || near(z, from.1 - 1) || near(z, to.1) {
                ground.extend((0..size.y).map(|y| u8::from(world.block(Pos::new(x, y, z)))));
            }
        }
    }
    let mut print = DefaultHasher::new();
    ground.hash(&mut print);
    print.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{Block, BlockKind};

    const PIT: Pit = Pit {
        low: Vector3::new(10.0, 0.0, 10.0),
        high: Vector3::new(20.0, 8.0, 20.0),
    };
    /// From the south, over the ground at 8.
    const EYE: Vector3 = Vector3::new(15.0, 20.0, 35.0);

    #[test]
    fn the_ground_before_it_and_over_it_is_open_and_the_one_behind_is_not() {
        assert!(PIT.seen_past(EYE, Vector3::new(15.0, 8.0, 15.0)), "over it");
        assert!(
            PIT.seen_past(EYE, Vector3::new(15.0, 8.0, 21.0)),
            "before it"
        );
        assert!(
            !PIT.seen_past(EYE, Vector3::new(15.0, 8.0, 5.0)),
            "behind it"
        );
        assert!(
            !PIT.seen_past(EYE, Vector3::new(30.0, 8.0, 15.0)),
            "beside it"
        );
    }

    #[test]
    fn a_tree_goes_when_its_crown_alone_hides_it() {
        let foot = Vector3::new(15.0, 8.0, 28.0);
        assert!(!PIT.seen_past(EYE, foot) && !PIT.hidden_by(EYE, foot, 0.5));
        assert!(PIT.hidden_by(EYE, foot, 6.0));
        assert!(
            !PIT.hidden_by(EYE, Vector3::new(15.0, 8.0, 5.0), 3.0),
            "behind it"
        );
    }

    #[test]
    fn it_is_seen_from_inside_too() {
        assert!(PIT.seen_past(Vector3::new(15.0, 4.0, 15.0), Vector3::new(15.0, 4.0, 14.0)));
    }

    /// Flat ground of 6 levels, 20 by 20.
    fn flat() -> World {
        let mut world = World::new(Pos::new(20, 10, 20));
        for (x, z) in (0..20).flat_map(|z| (0..20).map(move |x| (x, z))) {
            for y in 0..6 {
                world.set_block(Pos::new(x, y, z), Block::cube(BlockKind::Dirt));
            }
        }
        world
    }

    #[test]
    fn the_lowest_ground_is_that_of_its_columns_alone() {
        let mut world = flat();
        for y in 3..6 {
            world.set_block(Pos::new(5, y, 7), Block::AIR);
        }
        assert_eq!(lowest_ground(&world, (4, 4), (9, 9)), 3);
        assert_eq!(lowest_ground(&world, (5, 7), (6, 8)), 3);
        assert_eq!(lowest_ground(&world, (6, 4), (9, 9)), 6, "left of it");
        assert_eq!(lowest_ground(&world, (4, 4), (5, 9)), 6, "`to` is left out");
    }

    #[test]
    fn the_walls_are_told_of_a_block_dug_by_them_and_of_none_dug_inside() {
        let (from, to) = ((5, 5), (15, 15));
        let world = flat();
        let was = rim_print(&world, from, to);
        let dug = |x: i32, z: i32| {
            let mut world = world.clone();
            world.set_block(Pos::new(x, 5, z), Block::AIR);
            rim_print(&world, from, to) != was
        };
        // Behind each side, and one cell farther, which rounds the foot of what is behind.
        for at in [4, 3, 15, 16] {
            assert!(dug(at, 10) && dug(10, at), "{at}");
        }
        assert!(dug(4, 4) && dug(15, 15), "at the corners");
        assert!(!dug(10, 10) && !dug(8, 12), "inside");
        assert!(!dug(1, 10) && !dug(18, 10), "far outside");
    }
}
