//! Rooms ordered whole (`Sim::order_room`): where one can go, and that dwarves dig all of it.

use terrier_sim::{
    Access, BlockKind, DigError, Dir, Event, OrderKind, Pos, ROOM_HEIGHTS, RoomError, RoomWish,
    Sim, World,
};

const AUTO: RoomWish = RoomWish {
    access: None,
    at: None,
};
const STAIRS: RoomWish = RoomWish {
    access: Some(Access::Stairs),
    at: None,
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
                let plan = s.order_room(low, high, AUTO).unwrap();
                assert_eq!(plan.access.is_some(), height > 2);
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
    s.order_room(low, high, AUTO).unwrap();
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
    let foot = s.order_room(low, high, AUTO).unwrap().access.unwrap().foot;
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
        s.check_room(low, low.offset(3, height - 1, 3), AUTO)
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
        s.check_room(low, low.offset(3, 1, 3), AUTO),
        Err(RoomError::Block(_, DigError::OnLadder))
    ));
}

#[test]
fn rooms_one_over_the_other_keep_a_level_between_them() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((4, 4), 2);
    s.order_room(low, high, AUTO).unwrap();
    // Ordered, not dug yet: it counts already.
    let over = |s: &Sim, gap: i32| {
        let from = Pos::new(low.x, high.y + 1 + gap, low.z);
        s.check_room(from, from.offset(3, 1, 3), AUTO)
    };
    assert!(matches!(over(&s, 0), Err(RoomError::NoFloor(_))));
    assert!(over(&s, 1).is_ok());
    assert!(matches!(
        s.check_room(low, high, AUTO),
        Err(RoomError::Block(_, DigError::AlreadyOrdered))
    ));
    assert!(dig(&mut s, 6_000).is_some());
    assert!(matches!(over(&s, 0), Err(RoomError::NoFloor(_))));
    assert!(over(&s, 1).is_ok());
    assert_eq!(s.check_room(low, high, AUTO), Err(RoomError::Open));
}

#[test]
fn a_dug_room_can_be_made_taller_and_keeps_its_ladder() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, _) = corners((4, 4), 2);
    for height in [2, 4, 6] {
        let high = low.offset(3, height - 1, 3);
        let one_more = s.check_room(low, high.down(), AUTO);
        assert!(height == 2 || matches!(one_more, Err(RoomError::OutOfReach(_))));
        let plan = s.order_room(low, high, AUTO).unwrap();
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
    s.order_room(low, high, AUTO).unwrap();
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
    s.order_room(low, high, AUTO).unwrap();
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

/// The flights and the door, for a room as `corners` gives it, entered `way_in` up.
fn has_its_stairs(s: &Sim, low: Pos, high: Pos, access: &terrier_sim::RoomAccess, what: &str) {
    let (door, flights) = access.blocks.split_last().unwrap();
    assert_eq!(flights.len() as i32, high.y - low.y, "{what}");
    for (i, &p) in flights.iter().enumerate() {
        assert!(s.world().is_step(p), "{what}: no flight at {p:?}");
        assert_eq!(p.y, low.y + i as i32);
        assert!(
            (low.y..p.y).all(|y| s.world().is_full(Pos::new(p.x, y, p.z))),
            "{what}"
        );
    }
    assert!(s.world().is_standable(*door), "{what}");
    let kept = flights.len() + flights.len() * (flights.len() - 1) / 2;
    assert_eq!(solid(s, low, high), kept, "{what}");
    // Up them on foot, no climb.
    let first = flights[0];
    let d = s.world().ramp(first).unwrap();
    let path =
        terrier_sim::path::find_path(s.world(), d.opposite().step(first, 0), &[*door]).unwrap();
    assert_eq!(path.len(), flights.len() + 1, "{what}");
}

#[test]
fn a_room_with_stairs_is_dug_whole_from_any_way_in() {
    for height in ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1 {
        for way_in in 0..height {
            for size in [(6, 3), (6, 6), (7, 4), (3, 7)] {
                let mut s = colony(entered(FLOOR + way_in), 5);
                let (low, high) = corners(size, height);
                let what = format!("height {height}, {size:?}, entered {way_in} up");
                let order = s.order_room(low, high, STAIRS);
                if way_in >= 2 && way_in < height - 1 {
                    assert_eq!(order, Err(RoomError::StairsCutOff), "{what}");
                    continue;
                }
                if order == Err(RoomError::StairsCutOff) || order == Err(RoomError::NoStairs) {
                    // Up to their door, no side is long enough for them.
                    assert!(way_in >= 2 && size.0 < height, "{what}");
                    continue;
                }
                let access = order.unwrap().access.unwrap();
                let ticks = dig(&mut s, 12_000);
                assert!(
                    ticks.is_some(),
                    "{what}: {:?} left",
                    s.tasks()
                        .iter()
                        .map(|t| (t.target, t.kind))
                        .collect::<Vec<_>>()
                );
                has_its_stairs(&s, low, high, &access, &what);
                for d in s.dwarves() {
                    assert!(
                        (s.reaches().iter())
                            .any(|r| r.contains(d.pos) && r.contains(Pos::new(6, TOP, 6))),
                        "{what}: shut in"
                    );
                }
            }
        }
    }
}

#[test]
fn an_access_goes_where_it_is_asked() {
    let s = colony(entered(FLOOR), 5);
    let (low, high) = corners((6, 6), 4);
    for access in [Access::Ladder, Access::Stairs] {
        for at in [
            Pos::new(high.x + 1, FLOOR, low.z + 1),
            Pos::new(low.x + 2, FLOOR, high.z + 1),
            Pos::new(low.x + 3, FLOOR, low.z - 1),
            Pos::new(low.x - 1, FLOOR, high.z),
        ] {
            let wish = RoomWish {
                access: Some(access),
                at: Some(at),
            };
            let got = s.check_room(low, high, wish).unwrap().access.unwrap();
            assert_eq!((got.kind, got.foot), (access, at));
        }
    }
    let (low, high) = corners((3, 3), 4);
    assert_eq!(s.check_room(low, high, STAIRS), Err(RoomError::NoStairs));
}

#[test]
fn stairs_have_open_sides_and_natural_ramps_do_not() {
    let mut w = rock();
    let p = Pos::new(9, TOP, 9);
    w.set_block(p, terrier_sim::Block::step(BlockKind::Rock, Dir::PlusX));
    let beside = p.offset(0, 0, 1);
    use terrier_sim::path::move_between;
    assert!(move_between(&w, p, beside).is_some() && move_between(&w, beside, p).is_some());
    w.set(beside, BlockKind::Rock);
    assert!(
        move_between(&w, p, beside.up()).is_some() && move_between(&w, beside.up(), p).is_some()
    );
    w.set(beside, BlockKind::Air);
    w.set_ramp(p, BlockKind::Rock, Dir::PlusX);
    assert!(move_between(&w, p, beside).is_none() && move_between(&w, beside, p).is_none());
}

#[test]
fn a_room_with_stairs_made_taller_keeps_them() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((6, 4), 3);
    let access = s.order_room(low, high, STAIRS).unwrap().access.unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    let high = high.offset(0, 2, 0);
    s.order_room(low, high, AUTO).unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    for &p in &access.blocks[..2] {
        assert!(s.world().is_step(p));
    }
    assert_eq!(solid(&s, low, high), 3);
    let again = Sim::load_json(&s.save_json()).unwrap();
    assert!(again.world().is_step(access.blocks[0]));
}

const SPIRAL: RoomWish = RoomWish {
    access: Some(Access::Spiral),
    at: None,
};

/// The flights carved, and a walk with no climb from its first landing to its last.
fn winds_up(s: &Sim, access: &terrier_sim::RoomAccess, what: &str) {
    let flights = &access.blocks[..access.rises.len()];
    for (&p, &rise) in flights.iter().zip(&access.rises) {
        assert!(s.world().is_step(p), "{what}: no flight at {p:?}");
        assert_eq!(s.world().ramp(p), Some(rise), "{what}");
    }
    let ends = [access.landings[0], *access.landings.last().unwrap()];
    let path = terrier_sim::path::find_path(s.world(), ends[0], &[ends[1]]).expect(what);
    assert_eq!(path.len(), 2 * flights.len(), "{what}");
}

#[test]
fn a_room_with_a_spiral_is_dug_whole_from_any_way_in() {
    for height in ROOM_HEIGHTS.0..=5 {
        for way_in in 0..height {
            for size in [(5, 5), (4, 4), (6, 4), (3, 7)] {
                let mut s = colony(entered(FLOOR + way_in), 5);
                let (low, high) = corners(size, height);
                let what = format!("height {height}, {size:?}, entered {way_in} up");
                let order = s.order_room(low, high, SPIRAL);
                if order == Err(RoomError::StairsCutOff) {
                    assert!(way_in >= 2, "{what}");
                    continue;
                }
                let access = order.unwrap().access.unwrap();
                let left = dig(&mut s, 12_000).is_none();
                let tasks: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
                assert!(!left, "{what}: {tasks:?} left, {access:?}");
                winds_up(&s, &access, &what);
                assert_eq!(access.landings.last().unwrap().y, high.y + 2, "{what}");
                for d in s.dwarves() {
                    assert!(
                        (s.reaches().iter())
                            .any(|r| r.contains(d.pos) && r.contains(Pos::new(6, TOP, 6))),
                        "{what}: shut in"
                    );
                }
            }
        }
    }
}

#[test]
fn a_spiral_comes_out_in_the_room_over_it_and_is_the_way_down_to_a_new_one() {
    let mut s = colony(entered(FLOOR + 5), 5);
    let (low, high) = corners((6, 6), 3);
    let up = Pos::new(0, 5, 0);
    let over = (low.offset(up.x, up.y, up.z), high.offset(0, 4, 0));
    s.order_room(over.0, over.1, AUTO).unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    // Nothing leads to the lower one but its spiral.
    let access = s.order_room(low, high, SPIRAL).unwrap().access.unwrap();
    assert_eq!(access.landings.last().unwrap().y, over.0.y);
    assert!(dig(&mut s, 12_000).is_some());
    winds_up(&s, &access, "between two rooms");
    // Enlarged, the lower room keeps it whole.
    s.order_room(low, high.offset(2, 0, 0), AUTO).unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    winds_up(&s, &access, "enlarged");
    assert!(s.world().is_full(access.foot));
}

#[test]
fn a_stairwell_goes_from_the_ground_down() {
    for height in [2, 5, 6, 9] {
        let mut s = colony(rock(), 3);
        let low = Pos::new(8, TOP + 1 - height, 8);
        let access = s
            .order_room(low, low.offset(2, height - 1, 2), SPIRAL)
            .unwrap()
            .access
            .unwrap();
        assert_eq!(access.landings.last().unwrap().y, TOP);
        assert!(
            dig(&mut s, 12_000).is_some(),
            "{height} high: {} left",
            s.tasks().len()
        );
        winds_up(&s, &access, "a stairwell");
        let again = Sim::load_json(&s.save_json()).unwrap();
        winds_up(&again, &access, "loaded");
    }
    let s = colony(rock(), 3);
    let (low, high) = corners((3, 4), 4);
    assert!(s.check_room(low, high, SPIRAL).is_ok());
    let (low, high) = corners((2, 6), 4);
    assert_eq!(s.check_room(low, high, SPIRAL), Err(RoomError::NoSpiral));
}

#[test]
fn a_save_of_the_format_before_is_read() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((6, 6), 3);
    s.order_room(low, high, SPIRAL).unwrap();
    let old = s.save_json().replacen("\"format\":15", "\"format\":14", 1);
    assert!(old.contains("\"format\":14"));
    let mut again = Sim::load_json(&old).unwrap();
    again.set_needs(false);
    assert!(again == s, "not the same colony");
}
