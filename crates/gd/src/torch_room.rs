//! The rooms the torches light: a dwarf puts his lamp out in the whole of one, not only by the torch, or he dazzles the others for nothing.

use std::collections::VecDeque;

/// How far from a torch, in steps through its room, a dwarf puts his lamp out, and how far he lights it again: apart, or it would
/// blink at the edge. A larger hall wants more torches.
pub const ROOM_LIT: [u8; 2] = [10, 12];

/// For each cell of a level `wide` by `deep`, how many steps it is from the nearest of `fronts` (the cells before the torches) without
/// leaving the room, `u8::MAX` when farther than `ROOM_LIT`. A room ends at its doors: past a cell between two walls no light is counted
/// on, but for a torch in the corridor itself, whose own cell is.
pub fn steps(
    wide: i32,
    deep: i32,
    full: impl Fn(i32, i32) -> bool,
    fronts: &[(i32, i32)],
) -> Vec<u8> {
    let mut far = vec![u8::MAX; (wide * deep) as usize];
    let shut = |x: i32, z: i32| x < 0 || z < 0 || x >= wide || z >= deep || full(x, z);
    let door =
        |x: i32, z: i32| (shut(x - 1, z) && shut(x + 1, z)) || (shut(x, z - 1) && shut(x, z + 1));
    let mut next = VecDeque::new();
    for &(x, z) in fronts {
        if !shut(x, z) && far[(z * wide + x) as usize] != 0 {
            far[(z * wide + x) as usize] = 0;
            next.push_back((x, z));
        }
    }
    while let Some((x, z)) = next.pop_front() {
        let step = far[(z * wide + x) as usize];
        if step >= ROOM_LIT[1] || door(x, z) {
            continue;
        }
        for (x, z) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
            if !shut(x, z) && far[(z * wide + x) as usize] == u8::MAX {
                far[(z * wide + x) as usize] = step + 1;
                next.push_back((x, z));
            }
        }
    }
    far
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAN: [&str; 7] = [
        "####################",
        "#......#############",
        "#......#...........#",
        "#..................#",
        "#......#...........#",
        "#......#############",
        "####################",
    ];

    fn lit(fronts: &[(i32, i32)]) -> impl Fn(i32, i32) -> u8 {
        let far = steps(
            20,
            7,
            |x, z| PLAN[z as usize].as_bytes()[x as usize] == b'#',
            fronts,
        );
        move |x, z| far[(z * 20 + x) as usize]
    }

    #[test]
    fn a_torch_lights_its_whole_room_and_no_other() {
        let far = lit(&[(1, 1)]);
        assert_eq!(far(1, 1), 0);
        assert_eq!(
            far(6, 5),
            9,
            "round what stands in between, to the far corner"
        );
        assert_eq!(far(7, 3), 8, "the door itself");
        assert_eq!(far(8, 3), u8::MAX, "the next room");
        assert_eq!(far(0, 0), u8::MAX, "a wall");
    }

    #[test]
    fn a_long_hall_wants_more_than_one() {
        let far = lit(&[(18, 2)]);
        assert!(far(9, 2) <= ROOM_LIT[0] && far(8, 4) == ROOM_LIT[1]);
        assert_eq!(lit(&[])(3, 3), u8::MAX);
    }
}
