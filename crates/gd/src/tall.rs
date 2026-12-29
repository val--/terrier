//! Which cells of the shown level are the floor of a tall room, and how high it is, so the 3D level cut shows
//! all of its height (`TerrierView::update_tall`): the walls over them that face the camera rise to their
//! ceiling (`view3d.rs`, `CUT_SHADER`), those on its side stay cut. Engine-free.

use terrier_sim::{Known, Pos, World, is_pillar};

/// The most levels shown of a room, the shown one included; a higher cavern is cut there.
pub const MOST: i32 = 8;
/// A hollow of fewer cells is no room: the way out of a stair, a ladder's head.
const LEAST: usize = 4;

/// What a tall room's cells are to its stairs (`Tall::stairs`): nothing, the door up them, or the rock they are
/// cut in, which shows whole.
pub const DOOR: u8 = 128;
pub const STAIRS: u8 = 255;
/// Of these, a spiral's landing right over the shown level: its floor shows there, no cut.
pub const LANDING: u8 = 230;

/// The tall rooms of a level, per column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tall {
    pub heights: Vec<u8>,
    pub stairs: Vec<u8>,
}

/// Per column (row by row, x first), how many levels are shown from `level` up: 0 where the level cut is as
/// everywhere. A tall room's cells are open, known to the colony and roofed, two levels high or more, and
/// most of their region stands on the level's floor (seen from its middle, a room is cut as ever). Its
/// ladders, in the wall, go as high as it, and so do the flights of its stairs and their door, and the 3 by 3 columns
/// of a spiral in it.
pub fn heights(world: &World, known: &Known, level: i32) -> Tall {
    let size = world.size();
    let at = |x: i32, z: i32| (z * size.x + x) as usize;
    let mut open = vec![0; (size.x * size.z) as usize];
    let mut ladders = Vec::new();
    let mut flights = Vec::new();
    let mut spirals = Vec::new();
    let mut spiral = vec![false; open.len()];
    let mut well = spiral.clone();
    for z in 1..size.z - 1 {
        for x in 1..size.x - 1 {
            let p = Pos::new(x, level, z);
            if is_pillar(world, p) && known.contains(p) {
                let around: Vec<(i32, i32)> = (z - 1..=z + 1)
                    .flat_map(|z| (x - 1..=x + 1).map(move |x| (x, z)))
                    .collect();
                // In a room it is open under its stairs; alone, or beside one, only its own way is.
                let open = (around.iter())
                    .filter(|&&(x, z)| world.is_air(Pos::new(x, level, z)))
                    .count();
                if open < 3 {
                    around.iter().for_each(|&(x, z)| well[at(x, z)] = true);
                    continue;
                }
                around.iter().for_each(|&(x, z)| spiral[at(x, z)] = true);
                spirals.push(around);
            }
        }
    }
    for z in 0..size.z {
        for x in 0..size.x {
            if spiral[at(x, z)] {
                continue;
            }
            let p = Pos::new(x, level, z);
            let free = |p: Pos| {
                world.in_bounds(p) && known.contains(p) && (world.is_air(p) || world.is_ladder(p))
            };
            // Rock up to a flight of stairs, and the air over it.
            let rock = (0..MOST)
                .take_while(|&up| world.is_full(p.offset(0, up, 0)))
                .count() as i32;
            let flight = p.offset(0, rock, 0);
            if !well[at(x, z)] && world.is_step(flight) && known.contains(flight) {
                let over = (rock + 1..MOST)
                    .take_while(|&up| free(p.offset(0, up, 0)))
                    .count() as i32;
                flights.push((flight, (rock + 1 + over) as u8));
                continue;
            }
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
    let mut stairs = vec![0; shown.len()];
    for around in spirals {
        let room = (around.iter())
            .flat_map(|&(x, z)| beside(x, z))
            .filter(|&(x, z)| !spiral[at(x, z)])
            .map(|(x, z)| rooms[at(x, z)])
            .max();
        if let Some(room @ 2..) = room {
            for (x, z) in around {
                shown[at(x, z)] = room;
                let under = Pos::new(x, level, z);
                let landing = world.is_full(under) && world.is_floor(under.up());
                stairs[at(x, z)] = if landing { LANDING } else { STAIRS };
            }
        }
    }
    // From the lowest: each stands beside the room, or behind the one under it.
    flights.sort_by_key(|(p, _)| p.y);
    for (p, high) in flights {
        let i = at(p.x, p.z);
        let Some(room) = beside(p.x, p.z).map(|(x, z)| shown[at(x, z)]).max() else {
            continue;
        };
        if room < 2 {
            continue;
        }
        shown[i] = high.min(room);
        stairs[i] = STAIRS;
        let door = (world.ramp(p)).map(|rise| rise.step(p, 1));
        let door = door
            .filter(|&q| world.is_floor(q) && known.contains(q))
            .map(|q| at(q.x, q.z))
            .filter(|&q| shown[q] == 0);
        if let Some(q) = door {
            shown[q] = shown[i];
            stairs[q] = DOOR;
        }
    }
    Tall {
        heights: shown,
        stairs,
    }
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
        let of =
            |level: i32, x: i32, z: i32| heights(&w, &known, level).heights[(z * 12 + x) as usize];
        assert_eq!([of(2, 2, 2), of(2, 4, 4), of(2, 5, 3)], [4, 4, 4]);
        // The corridor, the rock and the shaft are cut as ever.
        assert_eq!([of(2, 1, 3), of(2, 7, 7), of(2, 9, 9)], [0, 0, 0]);
        for level in [1, 3, 4, 5] {
            assert!(
                heights(&w, &known, level).heights.iter().all(|&h| h == 0),
                "{level}"
            );
        }
    }

    #[test]
    fn neither_open_ground_nor_what_nobody_knows_is_a_tall_room() {
        let mut w = world();
        let known = Known::new(w.size());
        assert!(heights(&w, &known, 2).heights.iter().all(|&h| h == 0));
        for y in 6..10 {
            for z in 2..5 {
                for x in 2..5 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
        let known = Known::all(w.size());
        assert!(heights(&w, &known, 2).heights.iter().all(|&h| h == 0));
    }

    #[test]
    fn a_tall_rooms_stairs_show_whole_up_to_their_door() {
        let mut w = world();
        for x in 0..3 {
            for y in 2..=2 + x {
                w.set(Pos::new(2 + x, y, 2), BlockKind::Rock);
            }
            let p = Pos::new(2 + x, 2 + x, 2);
            w.set_block(p, terrier_sim::Block::step(BlockKind::Rock, Dir::PlusX));
        }
        w.set(Pos::new(5, 5, 2), BlockKind::Air);
        let tall = heights(&w, &Known::all(w.size()), 2);
        let of = |x: i32, z: i32| {
            (
                tall.heights[(z * 12 + x) as usize],
                tall.stairs[(z * 12 + x) as usize],
            )
        };
        assert_eq!([of(2, 2), of(3, 2), of(4, 2)], [(4, STAIRS); 3]);
        assert_eq!([of(5, 2), of(3, 3), of(6, 2)], [(4, DOOR), (4, 0), (0, 0)]);
    }

    #[test]
    fn a_spiral_in_a_room_shows_whole_and_alone_in_the_rock_is_cut() {
        let mut w = World::new(Pos::new(16, 14, 16));
        for y in 0..11 {
            for z in 0..16 {
                for x in 0..16 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        // Round (4, 4) in a room from level 2 to 5, and round (12, 12) in the rock.
        for y in 2..6 {
            for z in 2..8 {
                for x in 2..8 {
                    if (x - 4i32).abs() > 1 || (z - 4i32).abs() > 1 {
                        w.set(Pos::new(x, y, z), BlockKind::Air);
                    }
                }
            }
        }
        for y in 2..5 {
            for z in 8..15 {
                for x in 9..11 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
        let sides = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let rises = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];
        for (cx, cz) in [(4, 4), (12, 12)] {
            for k in 0..4 {
                let p = Pos::new(cx + sides[k].0, 2 + k as i32, cz + sides[k].1);
                w.set(p.up(), BlockKind::Air);
                if cx == 4 && k > 1 {
                    w.set(Pos::new(p.x, 2, p.z), BlockKind::Air);
                    w.set(Pos::new(5 - 2 * (k as i32 - 2), 2, 5), BlockKind::Air);
                }
                w.set_block(p, terrier_sim::Block::step(BlockKind::Rock, rises[k]));
            }
        }
        let t = heights(&w, &Known::all(w.size()), 2);
        let of = |x: usize, z: usize| (t.heights[z * 16 + x], t.stairs[z * 16 + x]);
        for (x, z) in [(3, 3), (4, 4), (5, 5), (3, 5)] {
            assert_eq!(of(x, z), (4, STAIRS), "{x}, {z}");
        }
        assert_eq!(of(7, 7), (4, 0));
        assert_eq!(of(10, 12), (3, 0));
        for (x, z) in [(12, 12), (11, 11), (12, 11), (13, 12), (11, 12)] {
            assert_eq!(of(x, z), (0, 0), "{x}, {z}");
        }
    }
}
