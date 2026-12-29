//! Rooms ordered whole (`Sim::order_room`): where one can go, and that dwarves dig all of it.

use terrier_sim::{
    BlockKind, DigError, Dir, Event, OrderKind, Pos, ROOM_HEIGHTS, RoomError, Sim, World,
};

const SIDE: i32 = 24;
/// The surface: the rock is solid under it.
const TOP: i32 = 13;
/// The rooms' floor.
const FLOOR: i32 = 3;

fn rock() -> World {
    let mut w = World::new(Pos::new(SIDE, 18, SIDE));
    for y in 0..TOP {
        for z in 0..SIDE {
            for x in 0..SIDE {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}

/// Rock with a ladder from the surface down to `level` at (4, 11), and a gallery there to x = 8, the
/// west wall of a room from x = 9.
fn entered(level: i32) -> World {
    let mut w = rock();
    for y in level..TOP {
        w.set_ladder(Pos::new(4, y, 11), BlockKind::Rock, Dir::MinusX);
    }
    for x in 5..9 {
        w.set(Pos::new(x, level, 11), BlockKind::Air);
    }
    w
}

fn colony(w: World, seed: u64) -> Sim {
    let spawns: Vec<Pos> = (0..3).map(|i| Pos::new(6 + i, TOP, 6)).collect();
    let mut s = Sim::with_world(seed, w, &spawns);
    s.set_needs(false);
    s
}

fn corners(size: (i32, i32), height: i32) -> (Pos, Pos) {
    let low = Pos::new(9, FLOOR, 9);
    (low, low.offset(size.0 - 1, height - 1, size.1 - 1))
}

fn solid(s: &Sim, low: Pos, high: Pos) -> usize {
    (low.y..=high.y)
        .flat_map(|y| (low.z..=high.z).map(move |z| (y, z)))
        .flat_map(|(y, z)| (low.x..=high.x).map(move |x| Pos::new(x, y, z)))
        .filter(|&p| !s.world().is_air(p))
        .count()
}

/// Ticks until every order is done, `None` when some are left after `limit`. No order may fail.
fn dig(s: &mut Sim, limit: u32) -> Option<u32> {
    for t in 0..limit {
        if s.tasks().is_empty() {
            return Some(t);
        }
        for e in &s.tick().events {
            assert!(
                !matches!(e, Event::OrderFailed { .. } | Event::LadderStopped { .. }),
                "tick {t}: {e:?}"
            );
        }
    }
    None
}

#[test]
fn a_room_of_any_height_is_dug_whole_from_any_way_in() {
    for height in ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1 {
        for way_in in 0..height {
            for size in [(3, 3), (5, 5), (6, 3)] {
                let mut s = colony(entered(FLOOR + way_in), 5);
                let (low, high) = corners(size, height);
                let plan = s.order_room(low, high).unwrap();
                assert_eq!(plan.ladder.is_some(), height > 2);
                let ticks = dig(&mut s, 12_000);
                let what = format!("height {height}, {size:?}, entered {way_in} up");
                assert!(ticks.is_some(), "{what}: {} orders left", s.tasks().len());
                assert_eq!(solid(&s, low, high), 0, "{what}");
                for d in s.dwarves() {
                    assert!(
                        s.reaches()
                            .iter()
                            .any(|r| r.contains(d.pos) && r.contains(Pos::new(6, TOP, 6))),
                        "{what}: shut in"
                    );
                }
                println!("{what}: {} ticks", ticks.unwrap());
            }
        }
    }
}

#[test]
fn a_room_waits_for_its_way_in_then_is_dug() {
    let mut s = colony(rock(), 5);
    let (low, high) = corners((4, 4), 4);
    s.order_room(low, high).unwrap();
    let orders = s.tasks().len();
    for _ in 0..200 {
        s.tick();
    }
    assert_eq!(s.tasks().len(), orders, "out of reach");
    // A ladder down from the surface, right beside it.
    let steps = terrier_sim::ladder_steps(s.world(), Pos::new(8, TOP, 10), TOP - FLOOR, false);
    assert!(s.order_ladder(&steps).iter().all(|(_, r)| r.is_ok()));
    assert!(dig(&mut s, 12_000).is_some());
    assert_eq!(solid(&s, low, high), 0);
}

#[test]
fn the_ladder_stands_in_the_wall_and_leaves_the_ceiling_whole() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((5, 5), 4);
    let foot = s.order_room(low, high).unwrap().ladder.unwrap();
    assert!(foot.x > high.x || foot.x < low.x || foot.z > high.z || foot.z < low.z);
    assert!(dig(&mut s, 12_000).is_some());
    for y in low.y..=high.y {
        assert!(s.world().is_ladder(Pos::new(foot.x, y, foot.z)));
    }
    assert!(s.world().is_full(Pos::new(foot.x, high.y + 1, foot.z)));
    for x in low.x..=high.x {
        for z in low.z..=high.z {
            assert!(s.world().is_full(Pos::new(x, high.y + 1, z)));
            assert!(s.world().is_full(Pos::new(x, low.y - 1, z)));
        }
    }
}

#[test]
fn a_room_needs_a_whole_level_over_and_under_it() {
    let s = colony(entered(FLOOR), 5);
    let at = |y: i32, height: i32| {
        let low = Pos::new(12, y, 12);
        s.check_room(low, low.offset(3, height - 1, 3))
    };
    // The surface is at TOP: the highest block is TOP - 1, the one that must stay.
    assert!(at(TOP - 3, 2).is_ok());
    assert!(matches!(at(TOP - 2, 2), Err(RoomError::NoRoof(p)) if p.y == TOP - 1));
    assert!(matches!(at(TOP - 3, 3), Err(RoomError::NoRoof(_))));
    assert_eq!(at(FLOOR, 1), Err(RoomError::Height));
    assert_eq!(at(FLOOR, ROOM_HEIGHTS.1 + 1), Err(RoomError::Height));
    assert!(matches!(
        at(0, 2),
        Err(RoomError::NoFloor(_) | RoomError::Block(_, DigError::Undiggable))
    ));
    // The ladder down from the surface goes through this one.
    let low = Pos::new(3, FLOOR, 10);
    assert!(matches!(
        s.check_room(low, low.offset(3, 1, 3)),
        Err(RoomError::Block(_, DigError::OnLadder))
    ));
}

#[test]
fn rooms_one_over_the_other_keep_a_level_between_them() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((4, 4), 2);
    s.order_room(low, high).unwrap();
    // Ordered, not dug yet: it counts already.
    let over = |s: &Sim, gap: i32| {
        let from = Pos::new(low.x, high.y + 1 + gap, low.z);
        s.check_room(from, from.offset(3, 1, 3))
    };
    assert!(matches!(over(&s, 0), Err(RoomError::NoFloor(_))));
    assert!(over(&s, 1).is_ok());
    assert!(matches!(
        s.check_room(low, high),
        Err(RoomError::Block(_, DigError::AlreadyOrdered))
    ));
    assert!(dig(&mut s, 6_000).is_some());
    assert!(matches!(over(&s, 0), Err(RoomError::NoFloor(_))));
    assert!(over(&s, 1).is_ok());
    assert_eq!(s.check_room(low, high), Err(RoomError::Open));
}

#[test]
fn a_dug_room_can_be_made_taller_and_keeps_its_ladder() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, _) = corners((4, 4), 2);
    for height in [2, 4, 6] {
        let high = low.offset(3, height - 1, 3);
        let one_more = s.check_room(low, high.down());
        assert!(height == 2 || matches!(one_more, Err(RoomError::OutOfReach(_))));
        let plan = s.order_room(low, high).unwrap();
        let levels = (plan.steps.iter().filter(|(_, k, _)| k.is_ladder())).count();
        let want = match height {
            2 => 0,
            4 => 4,
            _ => 2,
        };
        assert_eq!(levels, want, "height {height}");
        assert!(dig(&mut s, 6_000).is_some(), "height {height}");
        assert_eq!(solid(&s, low, high), 0, "height {height}");
    }
}

#[test]
fn cancelling_one_order_of_a_room_cancels_the_room_only() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((4, 4), 4);
    let other = s.order(Pos::new(8, FLOOR, 9), OrderKind::Dig).unwrap();
    s.order_room(low, high).unwrap();
    for _ in 0..300 {
        s.tick();
    }
    let one = s.tasks().iter().find(|t| t.room.is_some()).unwrap().id;
    s.cancel(&[one]);
    assert!(s.tasks().iter().all(|t| t.room.is_none()));
    assert!(s.tasks().len() <= 1 && s.tasks().iter().all(|t| t.id == other));
}

#[test]
fn a_room_goes_on_the_same_from_a_save() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((4, 4), 5);
    s.order_room(low, high).unwrap();
    for _ in 0..700 {
        s.tick();
    }
    let mut loaded = Sim::load_json(&s.save_json()).unwrap();
    loaded.set_needs(false);
    assert!(!s.tasks().is_empty());
    let (a, b) = (dig(&mut s, 12_000), dig(&mut loaded, 12_000));
    assert!(a.is_some());
    assert_eq!(a, b);
    assert_eq!(s.save_json(), loaded.save_json());
}
