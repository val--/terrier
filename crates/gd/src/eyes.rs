//! Where a dwarf's eyes may be (dwarf_eye.gd): he is taller than a block, and his head goes through the rock over a passage one block high, or
//! into the wall he strikes. From in there the ground, drawn from outside only, let the surface show.

use terrier_sim::Pos;

/// How far the eyes stay from a ceiling, a wall (its facets stand out of it, `mesher::ROUGH_ROCK`) and a floor.
const CEILING: f32 = 0.14;
const WALL: f32 = 0.34;
const FLOOR: f32 = 0.2;

/// The place nearest to `at` clear of the blocks that are `full`, for a dwarf whose body is in `body`.
pub fn clear(full: impl Fn(Pos) -> bool, at: [f32; 3], body: Pos) -> [f32; 3] {
    let own = |at: [f32; 3]| {
        let [x, y, z] = at.map(|v| v.floor() as i32);
        Pos::new(x, y, z)
    };
    let mut at = at;
    let mut cell = own(at);
    if full(cell) {
        cell = if full(cell.down()) { body } else { cell.down() };
        for (v, low) in at.iter_mut().zip([cell.x, cell.y, cell.z]) {
            *v = v.clamp(low as f32, low as f32 + 1.0);
        }
    }
    // The blocks against its sides first, then those against its edges and corners.
    let mut around: Vec<[i32; 3]> = (-1..=1)
        .flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| [x, y, z])))
        .collect();
    around.sort_by_key(|d| d.iter().map(|v| v.abs()).sum::<i32>());
    for way in around.into_iter().skip(1) {
        if !full(cell.offset(way[0], way[1], way[2])) {
            continue;
        }
        // How far to go back from it along each axis; clear of it when any is none.
        let back = [0, 1, 2].map(|k| {
            let low = [cell.x, cell.y, cell.z][k] as f32;
            match (way[k], k) {
                (0, _) => f32::INFINITY,
                (1, 1) => at[1] - (low + 1.0 - CEILING),
                (1, _) => at[k] - (low + 1.0 - WALL),
                (_, 1) => low + FLOOR - at[1],
                _ => low + WALL - at[k],
            }
        });
        if back.iter().any(|&b| b <= 0.0) {
            continue;
        }
        let k = (0..3)
            .min_by(|&a, &b| back[a].total_cmp(&back[b]))
            .unwrap_or(1);
        at[k] -= way[k] as f32 * back[k];
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Pos = Pos { x: 5, y: 5, z: 5 };

    fn near(a: [f32; 3], b: [f32; 3]) {
        assert!(
            (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4),
            "{a:?}, not {b:?}"
        );
    }

    #[test]
    fn under_a_ceiling_one_block_high_they_stay_under_it() {
        let full = |p: Pos| p.y != 5;
        near(
            clear(full, [5.5, 6.1, 5.5], BODY),
            [5.5, 6.0 - CEILING, 5.5],
        );
        near(
            clear(full, [5.5, 5.95, 5.5], BODY),
            [5.5, 6.0 - CEILING, 5.5],
        );
        near(clear(full, [5.5, 5.7, 5.5], BODY), [5.5, 5.7, 5.5]);
    }

    #[test]
    fn in_the_wall_he_strikes_they_come_back_before_it() {
        let full = |p: Pos| p.y != 5 || p.x > 5;
        near(clear(full, [6.1, 5.7, 5.5], BODY), [6.0 - WALL, 5.7, 5.5]);
        near(
            clear(full, [6.1, 6.1, 5.5], BODY),
            [6.0 - WALL, 6.0 - CEILING, 5.5],
        );
    }

    #[test]
    fn past_a_corner_they_keep_clear_of_it() {
        let full = |p: Pos| p == Pos::new(6, 5, 6);
        near(clear(full, [5.9, 5.5, 5.8], BODY), [5.9, 5.5, 6.0 - WALL]);
        near(clear(full, [5.9, 5.5, 5.5], BODY), [5.9, 5.5, 5.5]);
    }

    #[test]
    fn whatever_is_round_him_they_are_never_in_a_block_nor_against_one() {
        // Every arrangement of the four walls, the ceiling and the block over it.
        for walls in 0..64 {
            let full = |p: Pos| match (p.x - 5, p.y - 5, p.z - 5) {
                (0, 0, 0) => false,
                (1, 0, 0) => walls & 1 > 0,
                (-1, 0, 0) => walls & 2 > 0,
                (0, 0, 1) => walls & 4 > 0,
                (0, 0, -1) => walls & 8 > 0,
                (0, 1, 0) => walls & 16 > 0,
                (_, 0, _) => walls & 32 > 0,
                _ => true,
            };
            for step in 0..13 * 13 * 13 {
                let to = |n: i32, from: f32| from + (n % 13) as f32 * 0.1;
                let at = clear(
                    full,
                    [to(step, 4.9), to(step / 13, 5.1), to(step / 169, 4.9)],
                    BODY,
                );
                let [x, y, z] = at.map(|v| v.floor() as i32);
                let inside = at.iter().any(|v| (v - v.round()).abs() < 1e-4);
                assert!(inside || !full(Pos::new(x, y, z)), "{walls}: {at:?}");
                let over = Pos::new(x, y + 1, z);
                assert!(
                    !full(over) || at[1] < over.y as f32 - CEILING + 1e-3,
                    "{walls}: {at:?}"
                );
            }
        }
    }
}
