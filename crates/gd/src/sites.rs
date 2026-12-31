//! Looking only (key 0), where the signs of work going on stand: one for the blocks ordered side by side, more along a wide work (`sites`), and
//! a single one for a room (`room_site`).

use std::collections::BTreeSet;

use terrier_sim::{Pos, World};

/// How far apart, at least, two signs of one work stand, in cells.
const APART: i32 = 10;
/// How deep in an opening of the level shown, and how high in a room over it, work still has its sign.
const REACH: i32 = 3;

/// What is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The land from outdoors: only what is ordered on the ground.
    World,
    /// The colony as a model, through the ground.
    Model,
    /// The world cut at a level.
    Level(i32),
}

/// The cells the signs of the blocks `orders` stand in, `shown` as it is; those that stood in `kept` stay while they can.
pub fn sites(world: &World, orders: &BTreeSet<Pos>, shown: Shown, kept: &[Pos]) -> Vec<Pos> {
    let mut signs = Vec::new();
    let mut seen = BTreeSet::new();
    for &start in orders {
        if !seen.insert(start) {
            continue;
        }
        let mut work = vec![start];
        let mut next = 0;
        while next < work.len() {
            let p = work[next];
            for (x, y, z) in (0..27).map(|i| (i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1)) {
                let q = p.offset(x, y, z);
                if orders.contains(&q) && seen.insert(q) {
                    work.push(q);
                }
            }
            next += 1;
        }
        let feet: BTreeSet<Pos> = (work.iter())
            .filter_map(|&p| foot(world, orders, shown, p))
            .collect();
        stand(&feet, kept, &mut signs);
    }
    signs
}

/// The cell the only sign of a room ordered from `low` to `high` stands in, `left` the blocks to do of it: on its floor, clear of what is left and
/// of the walls, near the middle; `kept` while it is as clear. With no floor yet, as for any work.
pub fn room_site(
    world: &World,
    (low, high): (Pos, Pos),
    left: &BTreeSet<Pos>,
    shown: Shown,
    kept: &[Pos],
) -> Option<Pos> {
    let elsewhere = || sites(world, left, shown, kept).into_iter().next();
    let Shown::Level(level) = shown else {
        return elsewhere();
    };
    if !(low.y..=high.y).contains(&level) {
        return elsewhere();
    }
    // From an upper level its floor is seen through what is dug of it.
    let floor = |x: i32, z: i32| {
        let down = (low.y..=level).rev().map(|y| Pos::new(x, y, z));
        down.take_while(|&p| world.is_air(p) && !left.contains(&p))
            .find(|&p| world.is_floor(p))
    };
    let clear = |p: Pos| {
        let around = (0..9).map(|i| (p.x + i % 3 - 1, p.z + i / 3 - 1));
        around.filter(|&(x, z)| floor(x, z).is_some()).count()
    };
    let far = |p: Pos| (2 * p.x - low.x - high.x).abs() + (2 * p.z - low.z - high.z).abs();
    let cells = (low.z..=high.z).flat_map(|z| (low.x..=high.x).map(move |x| (x, z)));
    (cells.filter_map(|(x, z)| floor(x, z)))
        .filter(|&p| world.object_at(p).is_none())
        .max_by_key(|&p| (clear(p), kept.contains(&p), -far(p), p))
        .or_else(elsewhere)
}

/// The signs of one work among the cells `feet`: those that stood there, one in its middle, then one wherever none is near.
fn stand(feet: &BTreeSet<Pos>, kept: &[Pos], signs: &mut Vec<Pos>) {
    let count = feet.len().max(1) as i32;
    let (x, z) = feet.iter().fold((0, 0), |s, p| (s.0 + p.x, s.1 + p.z));
    let far = |p: Pos, x: i32, z: i32| (p.x - x).abs().max((p.z - z).abs());
    let middle = (feet.iter().copied()).min_by_key(|&p| (far(p, x / count, z / count), p));
    let first = signs.len();
    let stood = kept.iter().copied().filter(|p| feet.contains(p));
    for p in stood.chain(middle).chain(feet.iter().copied()) {
        if signs[first..].iter().all(|q| far(p, q.x, q.z) >= APART) {
            signs.push(p);
        }
    }
}

/// The cell a sign for the order on `p` stands in, `None` when that is not to be seen.
fn foot(world: &World, orders: &BTreeSet<Pos>, shown: Shown, p: Pos) -> Option<Pos> {
    let on = if world.is_full(p) { p.up() } else { p };
    let open = |low: i32, high: i32| (low..=high).all(|y| world.is_air(Pos::new(p.x, y, p.z)));
    match shown {
        Shown::World => (world.surface_level(p.x, p.z) <= Some(p.y + 1)).then_some(on),
        Shown::Model => (!orders.contains(&p.up())).then_some(on),
        Shown::Level(level) if p.y == level => Some(on),
        Shown::Level(level) if p.y < level => {
            (level - p.y <= REACH && open(p.y + 1, level)).then_some(on)
        }
        // At the ceiling of a room: on the floor under it.
        Shown::Level(level) => {
            let floor = Pos::new(p.x, level, p.z);
            (p.y - level <= REACH && world.is_floor(floor) && open(level, p.y - 1)).then_some(floor)
        }
    }
}

/// Where the sign of an opening from `low` to `high` stands: on the ground beside it, at a corner if it can, out of the way.
pub fn beside(world: &World, low: Pos, high: Pos) -> Pos {
    let ring = (low.z - 1..=high.z + 1).flat_map(|z| (low.x - 1..=high.x + 1).map(move |x| (x, z)));
    ring.filter_map(|(x, z)| {
        let p = Pos::new(x, world.surface_level(x, z)?, z);
        let out = |v: i32, a: i32, b: i32| v < a || v > b;
        let sides = [out(x, low.x, high.x), out(z, low.z, high.z)];
        let corner = sides == [true, true];
        let free = sides != [false, false] && world.is_floor(p) && world.object_at(p).is_none();
        (free && (p.y - low.y).abs() <= 2).then_some((!corner, (p.y - low.y).abs(), p))
    })
    .min()
    .map_or(low, |(_, _, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::BlockKind;

    const TOP: i32 = 8;

    fn land() -> World {
        let mut w = World::new(Pos::new(40, 14, 40));
        for i in 0..40 * 40 * TOP {
            w.set(Pos::new(i % 40, i / 1600, i / 40 % 40), BlockKind::Rock);
        }
        w
    }

    fn blocks(low: Pos, high: Pos) -> BTreeSet<Pos> {
        (low.y..=high.y)
            .flat_map(|y| (low.z..=high.z).map(move |z| (y, z)))
            .flat_map(|(y, z)| (low.x..=high.x).map(move |x| Pos::new(x, y, z)))
            .collect()
    }

    #[test]
    fn a_work_has_one_sign_in_its_middle_and_a_wide_one_more() {
        let w = land();
        let small = blocks(Pos::new(4, 7, 4), Pos::new(6, 7, 6));
        assert_eq!(sites(&w, &small, Shown::World, &[]), [Pos::new(5, 8, 5)]);
        let mut two = small.clone();
        two.insert(Pos::new(9, 7, 9));
        assert_eq!(sites(&w, &two, Shown::World, &[]).len(), 2, "apart");
        let wide = blocks(Pos::new(2, 7, 2), Pos::new(37, 7, 5));
        let signs = sites(&w, &wide, Shown::World, &[]);
        assert!((3..=4).contains(&signs.len()), "{signs:?}");
        for p in &wide {
            assert!(signs.iter().any(|q| (p.x - q.x).abs() < APART), "{p:?}");
        }
    }

    #[test]
    fn a_sign_stays_where_it_stood_while_its_block_is_to_do() {
        let w = land();
        let mut work = blocks(Pos::new(4, 7, 4), Pos::new(8, 7, 4));
        let stood = sites(&w, &work, Shown::World, &[]);
        work.remove(&Pos::new(8, 7, 4));
        work.remove(&Pos::new(7, 7, 4));
        assert_eq!(sites(&w, &work, Shown::World, &stood), stood);
        work.remove(&stood[0].down());
        assert_ne!(sites(&w, &work, Shown::World, &stood), stood);
    }

    #[test]
    fn a_room_has_one_sign_on_its_clear_floor() {
        let mut w = land();
        let room = (Pos::new(2, 3, 2), Pos::new(31, 4, 13));
        let mut left = blocks(room.0, room.1);
        let at = |w: &World, left: &BTreeSet<Pos>, kept: &[Pos]| {
            room_site(w, room, left, Shown::Level(3), kept)
        };
        assert!(at(&w, &left, &[]).is_some(), "nothing dug: on the rock");
        let dig = |w: &mut World, left: &mut BTreeSet<Pos>, xs: std::ops::RangeInclusive<i32>| {
            for p in blocks(Pos::new(*xs.start(), 3, 2), Pos::new(*xs.end(), 3, 13)) {
                w.set(p, BlockKind::Air);
                left.remove(&p);
            }
        };
        dig(&mut w, &mut left, 2..=8);
        let first = at(&w, &left, &[]).unwrap();
        assert_eq!((first.x, first.y), (7, 3), "a cell off the rock: {first:?}");
        dig(&mut w, &mut left, 9..=20);
        assert_eq!(at(&w, &left, &[first]), Some(first), "it stays");
        assert_ne!(at(&w, &left, &[]), Some(first));
        assert_eq!(room_site(&w, room, &left, Shown::World, &[]), None);
        // From its upper level, a part of it dug: on the floor seen there.
        for p in blocks(Pos::new(10, 4, 5), Pos::new(13, 4, 8)) {
            w.set(p, BlockKind::Air);
            left.remove(&p);
        }
        let upper = room_site(&w, room, &left, Shown::Level(4), &[]).unwrap();
        assert_eq!(upper.y, 3, "{upper:?}");
        assert!((11..=12).contains(&upper.x) && (6..=7).contains(&upper.z));
    }

    #[test]
    fn work_has_a_sign_only_where_it_is_seen() {
        let mut w = land();
        let deep = blocks(Pos::new(4, 3, 4), Pos::new(6, 4, 6));
        assert!(sites(&w, &deep, Shown::World, &[]).is_empty(), "under it");
        assert_eq!(sites(&w, &deep, Shown::Model, &[]), [Pos::new(5, 5, 5)]);
        for (level, y) in [(4, Some(5)), (3, Some(4)), (5, None), (2, None)] {
            let signs = sites(&w, &deep, Shown::Level(level), &[]);
            assert_eq!(signs.first().map(|p| p.y), y, "level {level}: {signs:?}");
        }
        // Its floor's level dug, only the ceiling left: the sign is on the floor.
        for x in 4..=6 {
            w.set(Pos::new(x, 3, 5), BlockKind::Air);
        }
        let left = blocks(Pos::new(4, 4, 5), Pos::new(6, 4, 5));
        assert_eq!(sites(&w, &left, Shown::Level(3), &[]), [Pos::new(5, 3, 5)]);
    }

    #[test]
    fn the_sign_of_an_opening_is_beside_it() {
        let mut w = land();
        w.set(Pos::new(10, 7, 10), BlockKind::Air);
        let hole = Pos::new(10, 7, 10);
        assert_eq!(beside(&w, hole, hole), Pos::new(9, 8, 9));
    }
}
