//! What is dug before or behind the ground a section shows (`TerrierSim::dug_aside`), engine-free: a room laid out beside another one would
//! else be alone in its section.

use terrier_sim::{BlockKind, Known, Pos, World};

/// Per cell of a section, `size.0` columns from `from` on, one more each by `along`, by `size.1` levels, level by level: 1 for one dug, under a
/// roof and known to the colony in the plane `from` lies in, 2 in the next one, `step` further, and so on over `rows` of them; 0 for none.
pub fn dug_aside(
    world: &World,
    known: &Known,
    from: Pos,
    along: (i32, i32),
    size: (i32, i32),
    step: (i32, i32),
    rows: i32,
) -> Vec<u8> {
    let dug = |p: Pos| {
        world.in_bounds(p)
            && known.contains(p)
            && world.is_roofed(p)
            && (world.get(p) == BlockKind::Air || world.is_ladder(p) || world.is_step(p))
    };
    (0..size.1)
        .flat_map(|up| (0..size.0).map(move |k| (up, k)))
        .map(|(up, k)| {
            let at =
                |row: i32| from.offset(along.0 * k + step.0 * row, up, along.1 * k + step.1 * row);
            (0..rows)
                .find(|&row| dug(at(row)))
                .map_or(0, |row| (row + 1).min(255) as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_beside_the_section_is_told_with_how_far_it_is() {
        let mut w = World::new(Pos::new(12, 8, 12));
        for y in 0..6 {
            for z in 0..12 {
                for x in 0..12 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        for (x, y, z) in [(6, 2, 4), (6, 2, 5), (7, 2, 5), (6, 3, 4)] {
            w.set(Pos::new(x, y, z), BlockKind::Air);
        }
        let known = Known::all(w.size());
        // The plane x = 3, along z, looking east then west.
        let of = |known: &Known, step: i32, rows: i32| {
            dug_aside(
                &w,
                known,
                Pos::new(3, 2, 3),
                (0, 1),
                (4, 2),
                (step, 0),
                rows,
            )
        };
        assert_eq!(of(&known, 1, 8), [0, 4, 4, 0, 0, 4, 0, 0]);
        assert_eq!(of(&known, 1, 3), [0; 8]); // too far
        assert_eq!(of(&known, -1, 8), [0; 8]);
        assert_eq!(of(&Known::new(w.size()), 1, 8), [0; 8]); // nobody knows of it
        // The open air is not dug.
        assert_eq!(
            dug_aside(&w, &known, Pos::new(3, 6, 3), (0, 1), (4, 1), (1, 0), 8),
            [0; 4]
        );
    }
}
