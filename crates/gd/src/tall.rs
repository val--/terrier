//! Which cells of the shown level are the floor of a tall room, and how high it is, so the 3D level cut shows
//! all of its height (`TerrierView::update_tall`): the walls over them that face the camera rise to their
//! ceiling (`view3d.rs`, `CUT_SHADER`), those on its side stay cut. Engine-free.

use terrier_sim::{Known, Pos, World};

/// The most levels shown of a room, the shown one included; a higher cavern is cut there.
pub const MOST: i32 = 8;
/// A hollow of fewer cells is no room: the way out of a stair, a ladder's head.
const LEAST: usize = 4;

/// Per column (row by row, x first), how many levels are shown from `level` up: 0 where the level cut is as
/// everywhere. A tall room's cells are open, known to the colony and roofed, two levels high or more, and
/// most of their region stands on the level's floor (seen from its middle, a room is cut as ever). Its
/// ladders, in the wall, go as high as it.
pub fn heights(world: &World, known: &Known, level: i32) -> Vec<u8> {
    let size = world.size();
    let at = |x: i32, z: i32| (z * size.x + x) as usize;
    let mut open = vec![0; (size.x * size.z) as usize];
    let mut ladders = Vec::new();
    for z in 0..size.z {
        for x in 0..size.x {
            let p = Pos::new(x, level, z);
            let free = |p: Pos| {
                world.in_bounds(p) && known.contains(p) && (world.is_air(p) || world.is_ladder(p))
            };
            let high = (0..MOST).take_while(|&up| free(p.offset(0, up, 0))).count() as i32;
            let roofed = || (world.surface_level(x, z)).is_some_and(|top| top > level + high);
            if high < 2 || !roofed() {
                continue;
            }
            if world.is_ladder(p) {
                ladders.push((x, z, high as u8));
            } else {
                open[at(x, z)] = high as u8;
            }
        }
    }
    let beside = |x: i32, z: i32| {
        ([(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter())
            .map(move |(dx, dz)| (x + dx, z + dz))
            .filter(move |&(x, z)| x >= 0 && z >= 0 && x < size.x && z < size.z)
    };
    let mut seen = vec![false; open.len()];
    let mut shown = vec![0; open.len()];
    for z in 0..size.z {
        for x in 0..size.x {
            if open[at(x, z)] == 0 || seen[at(x, z)] {
                continue;
            }
            seen[at(x, z)] = true;
            let mut region = vec![(x, z)];
            let mut next = 0;
            while next < region.len() {
                let (x, z) = region[next];
                next += 1;
                for (x, z) in beside(x, z) {
                    if open[at(x, z)] > 0 && !seen[at(x, z)] {
                        seen[at(x, z)] = true;
                        region.push((x, z));
                    }
                }
            }
            let floors = (region.iter())
                .filter(|&&(x, z)| level == 0 || world.get(Pos::new(x, level - 1, z)).is_solid())
                .count();
            if region.len() >= LEAST && 2 * floors > region.len() {
                for (x, z) in region {
                    shown[at(x, z)] = open[at(x, z)];
                }
            }
        }
    }
    let rooms = shown.clone();
    for (x, z, high) in ladders {
        let room = beside(x, z).map(|(x, z)| rooms[at(x, z)]).max();
        shown[at(x, z)] = high.min(room.unwrap_or(0));
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{BlockKind, Dir};

    /// Rock with, on level 2, a 3 by 3 room 4 high at (2, 2), a ladder in its east wall up to its top, a corridor
    /// west of it one high, and a ladder shaft up to the open air away from it.
    fn world() -> World {
        let mut w = World::new(Pos::new(12, 12, 12));
        for y in 0..10 {
            for z in 0..12 {
                for x in 0..12 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        for y in 2..6 {
            for z in 2..5 {
                for x in 2..5 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
            w.set_ladder(Pos::new(5, y, 3), BlockKind::Rock, Dir::PlusX);
        }
        w.set(Pos::new(1, 2, 3), BlockKind::Air);
        for y in 2..10 {
            w.set_ladder(Pos::new(9, y, 9), BlockKind::Rock, Dir::PlusX);
        }
        w
    }

    #[test]
    fn a_tall_room_and_its_ladder_show_whole_from_its_floor_only() {
        let w = world();
        let known = Known::all(w.size());
        let of = |level: i32, x: i32, z: i32| heights(&w, &known, level)[(z * 12 + x) as usize];
        assert_eq!([of(2, 2, 2), of(2, 4, 4), of(2, 5, 3)], [4, 4, 4]);
        // The corridor, the rock and the shaft are cut as ever.
        assert_eq!([of(2, 1, 3), of(2, 7, 7), of(2, 9, 9)], [0, 0, 0]);
        for level in [1, 3, 4, 5] {
            assert!(
                heights(&w, &known, level).iter().all(|&h| h == 0),
                "{level}"
            );
        }
    }

    #[test]
    fn neither_open_ground_nor_what_nobody_knows_is_a_tall_room() {
        let mut w = world();
        let known = Known::new(w.size());
        assert!(heights(&w, &known, 2).iter().all(|&h| h == 0));
        for y in 6..10 {
            for z in 2..5 {
                for x in 2..5 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
        let known = Known::all(w.size());
        assert!(heights(&w, &known, 2).iter().all(|&h| h == 0));
    }
}
