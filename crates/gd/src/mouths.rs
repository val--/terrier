//! Seen from outdoors, where the work under the ground goes on: the openings one gets to it by (`mouths`).

use std::collections::{BTreeMap, VecDeque};

use terrier_sim::path::{Reach, moves};
use terrier_sim::{Dir, Pos, World};

/// The widest opening marked whole, in cells; of a wider one, a pit's edge, only the cell nearest the work.
const WIDE: usize = 4;

/// The openings that lead to `targets`, blocks ordered out of sight under the ground: of each the nearest, the lowest and the highest of its
/// cells. An opening is where dwarves come out over `ground`, the ground of a column before anything was dug.
pub fn mouths(
    world: &World,
    reaches: &[Reach],
    ground: impl Fn(Pos) -> i32,
    targets: impl Iterator<Item = Pos>,
) -> Vec<(Pos, Pos)> {
    let hidden: Vec<Pos> = targets
        .filter(|p| world.surface_level(p.x, p.z) > Some(p.y + 1))
        .collect();
    if hidden.is_empty() {
        return Vec::new();
    }
    let under = |p: Pos| p.y < ground(p);
    let ends: Vec<Pos> = (reaches.iter().flat_map(Reach::cells))
        .filter(|&p| under(p) && moves(world, p).any(|(q, _)| !under(q)))
        .collect();
    // From all of them down, each cell with how far it is and its nearest opening.
    let mut from: BTreeMap<Pos, (u32, Pos)> = ends.iter().map(|&p| (p, (0, p))).collect();
    let mut next: VecDeque<Pos> = ends.iter().copied().collect();
    while let Some(p) = next.pop_front() {
        let (far, end) = from[&p];
        for (q, _) in moves(world, p).filter(|m| under(m.0)) {
            from.entry(q).or_insert_with(|| {
                next.push_back(q);
                (far + 1, end)
            });
        }
    }
    let beside = |p: Pos| {
        let round = Dir::ALL
            .into_iter()
            .flat_map(move |d| [-1, 0, 1].map(|up| d.step(p, up)));
        round.chain([p.up(), p.down()])
    };
    let mut found: Vec<(Pos, Pos)> = (hidden.into_iter())
        .filter_map(|p| beside(p).filter_map(|q| from.get(&q)).min())
        .map(|&(_, end)| whole(&ends, end))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The opening `end` is a cell of.
fn whole(ends: &[Pos], end: Pos) -> (Pos, Pos) {
    let mut all = vec![end];
    let mut next = 0;
    while next < all.len() && all.len() <= WIDE {
        for q in Dir::ALL.map(|d| d.step(all[next], 0)) {
            if ends.contains(&q) && !all.contains(&q) {
                all.push(q);
            }
        }
        next += 1;
    }
    if all.len() > WIDE {
        return (end, end);
    }
    let edge = |pick: fn(i32, i32) -> i32| {
        let of = |axis: fn(&Pos) -> i32| all.iter().map(axis).reduce(pick).expect("one at least");
        Pos::new(of(|p| p.x), end.y, of(|p| p.z))
    };
    (edge(i32::min), edge(i32::max))
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{Block, BlockKind, Sim};

    const TOP: i32 = 8;

    #[test]
    fn the_stairs_that_lead_to_the_work_are_marked_and_no_others() {
        let mut w = World::new(Pos::new(24, 14, 12));
        for i in 0..24 * 12 * TOP {
            w.set(
                Pos::new(i % 24, i / (24 * 12), i / 24 % 12),
                BlockKind::Rock,
            );
        }
        // Two stairs down, three levels each.
        for x in [6, 18] {
            for k in 0..3 {
                let p = Pos::new(x, TOP - 1 - k, 3 + k);
                for up in 1..=2 {
                    w.set(p.offset(0, up, 0), BlockKind::Air);
                }
                w.set_block(p, Block::step(BlockKind::Rock, Dir::MinusZ));
            }
        }
        let sim = Sim::with_world(1, w, &[Pos::new(12, TOP, 6)]);
        let reaches = sim.reaches();
        let at = |targets: &[Pos]| mouths(sim.world(), &reaches, |_| TOP, targets.iter().copied());
        let (first, second) = (Pos::new(6, TOP - 1, 3), Pos::new(18, TOP - 1, 3));
        let foot = |x: i32| Pos::new(x, TOP - 3, 6);
        assert_eq!(at(&[foot(6)]), [(first, first)]);
        assert_eq!(at(&[foot(6), foot(18)]), [(first, first), (second, second)]);
        // On the ground, or where nobody gets.
        assert_eq!(at(&[Pos::new(10, TOP - 1, 8), Pos::new(12, 2, 8)]), []);
    }
}
