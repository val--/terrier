//! Rooms ordered whole (`Sim::order_room`): where one can go, and that dwarves dig all of it.

mod common;

use common::rock_world;
use terrier_sim::{
    Access, BlockKind, DigError, Dir, Event, MoreWay, ObjectKind, OrderKind, OutletOf, Place, Pos,
    ROOM_HEIGHTS, RoomError, RoomState, RoomWish, Sim, WayKind, World, ladder_steps,
};

const AUTO: RoomWish = RoomWish {
    access: None,
    at: None,
    up: 0,
    entry: None,
    more: [None; terrier_sim::MORE_WAYS],
};
const STAIRS: RoomWish = RoomWish {
    access: Some(Access::Stairs),
    at: None,
    up: 0,
    entry: None,
    more: [None; terrier_sim::MORE_WAYS],
};
const SIDE: i32 = 24;
/// The surface: the rock is solid under it.
const TOP: i32 = 13;
/// The rooms' floor.
const FLOOR: i32 = 3;

fn rock() -> World {
    rock_world(Pos::new(SIDE, 18, SIDE), TOP - 1)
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
fn a_room_nobody_could_get_to_gets_a_way_in() {
    for (wish, height, kind) in [
        (AUTO, 4, WayKind::Ladder),
        (AUTO, 2, WayKind::Ladder),
        (STAIRS, 4, WayKind::Stairs),
    ] {
        let mut s = colony(rock(), 5);
        let (low, high) = corners((5, 5), height);
        let plan = s.order_room(low, high, wish).unwrap();
        assert!(!plan.shut);
        assert_eq!(plan.way_in.unwrap().kind, kind);
        assert!(dig(&mut s, 14_000).is_some(), "{height}: {:?}", s.tasks());
        assert_eq!(s.reaches().len(), 1);
        assert!(s.rooms_ordered(&s.reaches()).is_empty());
    }
    // A gallery beside it: the short way.
    let mut s = colony(entered(FLOOR), 5);
    let low = Pos::new(10, FLOOR, 10);
    let plan = s.order_room(low, low.offset(2, 1, 2), AUTO).unwrap();
    let way = plan.way_in.unwrap();
    assert_eq!((way.kind, way.blocks.len()), (WayKind::Gallery, 1));
    assert!(dig(&mut s, 12_000).is_some());
}

/// Its way in ordered apart, before it: none is added.
#[test]
fn a_room_whose_way_in_is_ordered_takes_none() {
    let mut s = colony(rock(), 5);
    let (low, high) = corners((4, 4), 4);
    let steps = ladder_steps(s.world(), Pos::new(8, TOP, 10), TOP - FLOOR, false);
    assert!(s.order_ladder(&steps).iter().all(|(_, r)| r.is_ok()));
    let plan = s.order_room(low, high, AUTO).unwrap();
    assert!(plan.way_in.is_none() && !plan.shut);
    assert_eq!(
        s.rooms_ordered(&s.reaches())[0].state,
        RoomState::WayOrdered
    );
    assert!(dig(&mut s, 12_000).is_some());
    assert_eq!(solid(&s, low, high), 0);
}

/// Asked by its number, a room gets on as the list of them says, until it is finished.
#[test]
fn a_room_is_found_by_its_number_until_it_is_dug() {
    let mut s = colony(rock(), 5);
    let low = Pos::new(4, FLOOR, 4);
    for x in [0, 6] {
        let low = low.offset(x, 0, 0);
        s.order_room(low, low.offset(2, 1, 2), AUTO).unwrap();
    }
    let ids: Vec<_> = (s.rooms_ordered(&s.reaches()).iter())
        .map(|w| w.id)
        .collect();
    assert_eq!(ids.len(), 2);
    let mut one_left = 0;
    for _ in 0..14_000 {
        let reaches = s.reaches();
        let listed = s.rooms_ordered(&reaches);
        for &id in &ids {
            let there = listed.iter().find(|w| w.id == id).cloned();
            assert_eq!(s.room_ordered(id, &reaches), there);
        }
        if listed.is_empty() {
            break;
        }
        one_left += usize::from(listed.len() == 1);
        (0..20).for_each(|_| drop(s.tick()));
    }
    assert!(one_left > 0 && s.tasks().is_empty());
    assert_eq!(
        s.room_ordered(terrier_sim::OrderId(u64::MAX), &s.reaches()),
        None
    );
}

/// Behind a tree that shuts the gallery to it: a way round it while the tree stays, none once it is ordered felled.
#[test]
fn a_room_behind_a_tree_to_fell_takes_no_way_in() {
    let tree = Pos::new(7, FLOOR, 11);
    let mut w = entered(FLOOR);
    w.add_object(ObjectKind::Tree, tree);
    let mut s = colony(w, 5);
    let (low, high) = corners((4, 4), 2);
    let standing = s.check_room(low, high, AUTO).unwrap();
    assert!(standing.way_in.is_some() && !standing.shut);
    s.order(tree, OrderKind::Fell).unwrap();
    let plan = s.order_room(low, high, AUTO).unwrap();
    assert!(plan.way_in.is_none() && !plan.shut);
    assert_eq!(
        s.rooms_ordered(&s.reaches())[0].state,
        RoomState::WayOrdered
    );
    assert!(dig(&mut s, 12_000).is_some());
    assert_eq!(solid(&s, low, high), 0);
}

#[test]
fn a_room_ordered_says_how_it_gets_on_and_can_be_changed() {
    let mut s = colony(rock(), 5);
    let (low, high) = corners((4, 4), 4);
    s.order_room(low, high, AUTO).unwrap();
    let work = s.rooms_ordered(&s.reaches()).remove(0);
    assert_eq!((work.low, work.high, work.left), (low, high, work.total));
    assert!(work.done == 0 && !work.begun);
    let orders = |s: &Sim| vec![s.tasks()[0].id];
    assert!(s.begun_with(&orders(&s), &s.reaches()).is_empty());
    assert_eq!(work.state, RoomState::Waits);
    assert_eq!(s.ordered_room_at(low.offset(1, 2, 1)), Some(work.id));
    let ladder = |s: &Sim| s.tasks().iter().filter(|t| t.kind.is_ladder()).count();
    while ladder(&s) > 0 {
        s.tick();
    }
    let work = s.rooms_ordered(&s.reaches()).remove(0);
    assert!(matches!(work.state, RoomState::Dug(_) | RoomState::Waits));
    assert!(work.left < work.total);
    assert!(work.begun && work.done == work.total - work.left);
    let done = work.done;
    let told = s.begun_with(&orders(&s), &s.reaches());
    assert_eq!(told.iter().map(|r| r.id).collect::<Vec<_>>(), [work.id]);
    // Refused, it stays as it was.
    let before = s.save_json();
    assert!(
        s.change_room(work.id, low, high.offset(0, 9, 0), AUTO)
            .is_err()
    );
    assert_eq!(s.save_json(), before);
    // Larger on every side, round the ladder it came by.
    let (low, high) = (low.offset(-1, 0, -1), high.offset(1, 0, 1));
    let plan = s.change_room(work.id, low, high, AUTO).unwrap();
    assert!(plan.way_in.is_none() && !plan.shut);
    let rooms = s.rooms_ordered(&s.reaches());
    assert_eq!(rooms.len(), 1);
    // Changed, it is still known as begun, in a save too.
    assert!(rooms[0].begun && rooms[0].done == done && rooms[0].left == rooms[0].total);
    let loaded = Sim::load_json(&s.save_json()).unwrap();
    assert_eq!(loaded.rooms_ordered(&loaded.reaches()), rooms);
    assert!(dig(&mut s, 14_000).is_some());
    let ladders = |p: Pos| s.world().is_ladder(p);
    let left = (low.y..=high.y)
        .flat_map(|y| (low.z..=high.z).map(move |z| (y, z)))
        .flat_map(|(y, z)| (low.x..=high.x).map(move |x| Pos::new(x, y, z)))
        .filter(|&p| s.world().is_full(p) && !ladders(p))
        .count();
    assert_eq!(left, 0);
    let room = s.room_at(low).unwrap();
    assert_eq!((room.low, room.high), (low, high));
    assert_eq!(room.access.unwrap().kind, Access::Ladder);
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
    // What could be instead: lower down, or where it is and not so high.
    let fit = |y: i32, height: i32, stays: bool| {
        let low = Pos::new(12, y, 12);
        s.room_that_fits(low, low.offset(3, height - 1, 3), AUTO, stays, &s.reaches())
    };
    assert_eq!(fit(TOP - 2, 2, false), Some((1, 2)));
    assert_eq!(fit(TOP - 1, 3, false), Some((3, 3)));
    assert_eq!(fit(TOP - 3, 3, true), Some((0, 2)));
    assert_eq!(fit(TOP - 2, 2, true), None);
    assert_eq!(at(FLOOR, 1), Err(RoomError::Height));
    assert_eq!(at(FLOOR, ROOM_HEIGHTS.1 + 1), Err(RoomError::Height));
    assert!(matches!(
        at(0, 2),
        Err(RoomError::NoFloor(_) | RoomError::Block(_, DigError::Undiggable))
    ));
    // The ladder down from the surface goes through this one: it is dug round it.
    let low = Pos::new(3, FLOOR, 10);
    let plan = s.check_room(low, low.offset(3, 1, 3), AUTO).unwrap();
    assert!(plan.steps.iter().all(|(p, _, _)| (p.x, p.z) != (4, 11)));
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
fn a_dug_room_is_raised_one_level_at_a_time() {
    for wish in [AUTO, STAIRS] {
        let mut s = colony(entered(FLOOR), 5);
        let (low, _) = corners((6, 6), 2);
        for height in 2..=5 {
            let high = low.offset(5, height - 1, 5);
            s.order_room(low, high, wish).unwrap();
            let done = dig(&mut s, 12_000);
            assert!(done.is_some(), "height {height}, {wish:?}: {:?}", s.tasks());
            let there = s.room_at(low.offset(5, 0, 5)).or(s.room_at(low)).unwrap();
            assert_eq!((there.low, there.high), (low, high), "{wish:?}");
            assert!(
                height == 2 || there.access.is_some(),
                "height {height}, {wish:?}"
            );
        }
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
                ..AUTO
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

/// Someone stands at the top of the old stairs: the new ones are there before those go.
#[test]
fn a_room_made_larger_past_its_stairs_gets_others_and_loses_them() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((6, 4), 4);
    let old = s.order_room(low, high, STAIRS).unwrap().access.unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    let wall = old.rises[0];
    let (dx, dz) = wall.delta();
    let (low, high) = (
        low.offset(dx.min(0), 0, dz.min(0)),
        high.offset(dx.max(0), 0, dz.max(0)),
    );
    // Someone digs on past the door.
    let door = *old.blocks.last().unwrap();
    s.order_dig(wall.step(door, 0)).unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    let plan = s.order_room(low, high, STAIRS).unwrap();
    let new = plan.access.unwrap();
    for p in &old.blocks[..3] {
        assert!(!new.blocks.contains(p), "{p:?}");
    }
    assert!(dig(&mut s, 12_000).is_some());
    let there = s.room_at(low).unwrap();
    assert_eq!((there.low, there.high), (low, high));
    assert_eq!(there.access, Some(new));
    assert!(old.blocks[..3].iter().all(|&p| s.world().is_air(p)));
    Sim::load_json(&s.save_json()).unwrap();
}

const SPIRAL: RoomWish = RoomWish {
    access: Some(Access::Spiral),
    at: None,
    up: 0,
    entry: None,
    more: [None; terrier_sim::MORE_WAYS],
};

/// The treads there, and a walk with no climb from its first landing to its last.
fn winds_up(s: &Sim, access: &terrier_sim::RoomAccess, what: &str) {
    let treads = &access.blocks[..access.rises.len()];
    for (&p, &way) in treads.iter().zip(&access.rises) {
        let wind = s.world().wind(p);
        assert_eq!(wind.map(|w| w.way), Some(way), "{what}: {p:?}");
        assert!(s.world().is_air(p.up()), "{what}: no headroom at {p:?}");
    }
    assert_eq!(
        terrier_sim::spiral_at(s.world(), treads[treads.len() / 2]).as_deref(),
        Some(treads),
        "{what}"
    );
    let ends = [access.landings[0], *access.landings.last().unwrap()];
    let path = terrier_sim::path::find_path(s.world(), ends[0], &[ends[1]]).expect(what);
    assert_eq!(path.len(), treads.len() + 1, "{what}");
}

#[test]
fn a_room_with_a_spiral_is_dug_whole_from_any_way_in() {
    for height in ROOM_HEIGHTS.0..=5 {
        for way_in in 0..height {
            for size in [(5, 5), (4, 4), (6, 4), (3, 7), (3, 3)] {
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
}

#[test]
fn a_stairwell_goes_from_the_ground_down() {
    for height in [2, 5, 6, 9] {
        let mut s = colony(rock(), 3);
        let low = Pos::new(8, TOP + 1 - height, 8);
        let access = s
            .order_room(low, low.offset(1, height - 1, 1), SPIRAL)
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
    // A room two wide leaves no way past it but round its foot.
    let (low, high) = corners((3, 4), 4);
    assert!(s.check_room(low, high, SPIRAL).is_ok());
    let (low, high) = corners((1, 6), 4);
    assert_eq!(s.check_room(low, high, SPIRAL), Err(RoomError::NoSpiral));
}

/// A stairwell 9 high from the ground at (8, 8), and its access.
fn with_a_stairwell(seed: u64) -> (Sim, terrier_sim::RoomAccess) {
    let mut s = colony(rock(), seed);
    let low = Pos::new(8, TOP - 8, 8);
    let access = (s
        .order_room(low, low.offset(1, 8, 1), SPIRAL)
        .unwrap()
        .access)
        .unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    (s, access)
}

#[test]
fn a_room_is_dug_round_a_spiral_that_goes_through_it() {
    let (dug, access) = with_a_stairwell(3);
    let mut open = 0;
    for floor in [TOP - 7, TOP - 5] {
        for height in ROOM_HEIGHTS.0..=TOP - 1 - floor {
            // Round it, and with it along a side or in a corner.
            for (west, north) in [(3, 3), (0, 2), (0, 0)] {
                for (name, wish) in [("auto", AUTO), ("stairs", STAIRS), ("spiral", SPIRAL)] {
                    let mut s = dug.clone();
                    let low = Pos::new(8 - west, floor, 8 - north);
                    let high = low.offset(6, height - 1, 6);
                    let what = format!("{name}, floor {floor}, {height} high, {west} {north}");
                    let plan = match s.order_room(low, high, wish) {
                        Ok(plan) => plan,
                        Err(e) => {
                            assert!(name != "auto", "{what}: {e}");
                            continue;
                        }
                    };
                    open += 1;
                    if name == "auto" {
                        assert!(plan.way_in.is_none(), "{what}: {:?}", plan.way_in);
                    }
                    assert!(
                        dig(&mut s, 20_000).is_some(),
                        "{what}: {} left",
                        s.tasks().len()
                    );
                    winds_up(&s, &access, &what);
                    all_joined(&s, &what);
                    let room = s.room_at(low.offset(5, 0, 5)).expect(&what);
                    assert!(
                        room.low.y == low.y && room.high.y == high.y,
                        "{what}: {room:?}"
                    );
                }
            }
        }
    }
    assert!(open > 20, "{open}");
}

#[test]
fn a_spiral_that_ends_under_a_room_is_no_floor_for_it() {
    let (s, _) = with_a_stairwell(3);
    // It opens the meadow, where no room can be; over a gallery, no stairs come up through its floor.
    let low = Pos::new(6, TOP, 6);
    assert!(s.check_room(low, low.offset(5, 1, 5), AUTO).is_err());
    let s = colony(entered(6), 3);
    let low = Pos::new(6, 7, 6);
    let hole = s.check_room(low, low.offset(5, 1, 5), AUTO);
    assert!(
        matches!(hole, Err(RoomError::NoFloor(p)) if p == Pos::new(6, 7, 11)),
        "{hole:?}"
    );
}

#[test]
fn a_save_of_the_format_before_is_read() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((6, 6), 3);
    s.order_room(low, high, SPIRAL).unwrap();
    let old = s.save_json().replacen("\"format\":18", "\"format\":14", 1);
    assert!(old.contains("\"format\":14"));
    let mut again = Sim::load_json(&old).unwrap();
    again.set_needs(false);
    assert!(again == s, "not the same colony");
}

/// Every stone there is, on the ground or in someone's hands.
fn stones(s: &Sim) -> u32 {
    let carried = (s.dwarves().iter())
        .filter(|d| d.carrying() == Some(terrier_sim::ItemKind::Stone))
        .count();
    s.stones() + carried as u32
}

fn all_joined(s: &Sim, what: &str) {
    for d in s.dwarves() {
        assert!(
            (s.reaches().iter()).any(|r| r.contains(d.pos) && r.contains(Pos::new(6, TOP, 6))),
            "{what}: shut in"
        );
    }
}

/// A dug room `height` high, from a way in on its floor.
fn dug(size: (i32, i32), height: i32, wish: RoomWish) -> (Sim, Pos, Pos) {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners(size, height);
    s.order_room(low, high, wish).unwrap();
    let done = dig(&mut s, 12_000).is_some();
    let left: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
    assert!(done, "{size:?} {height} {wish:?}: {left:?} left");
    (s, low, high)
}

#[test]
fn a_dug_room_is_found_from_any_cell_of_it() {
    for height in ROOM_HEIGHTS.0..=5 {
        for wish in [AUTO, STAIRS, SPIRAL] {
            let (s, low, high) = dug((6, 5), height, wish);
            for y in low.y..=high.y {
                for z in low.z..=high.z {
                    for x in low.x..=high.x {
                        let p = Pos::new(x, y, z);
                        let what = format!("height {height}, {wish:?}, {p:?}");
                        let got = s.room_at(p);
                        if s.world().is_full(p) {
                            assert_eq!(got, None, "{what}");
                            continue;
                        }
                        let got = got.expect(&what);
                        assert_eq!((got.low, got.high), (low, high), "{what}");
                        let kind = got.access.map(|a| a.kind);
                        let want = wish.access.or((height > 2).then_some(Access::Ladder));
                        assert_eq!(kind, want, "{what}");
                    }
                }
            }
            // Its gallery and the open ground are none.
            assert_eq!(s.room_at(Pos::new(6, FLOOR, 11)), None);
            assert_eq!(s.room_at(Pos::new(6, TOP, 6)), None);
        }
    }
}

#[test]
fn dwarves_build_stairs_in_a_dug_room_and_wall_its_ladder_up() {
    for height in ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1 {
        for size in [(6, 3), (7, 6), (7, 4)] {
            let what = format!("height {height}, {size:?}");
            let (mut s, low, high) = dug(size, height, AUTO);
            let ladder = s.room_at(low).unwrap().access;
            let plan = s.order_room(low, high, STAIRS).expect(&what);
            let access = plan.access.unwrap();
            let laid = plan.steps.iter().filter(|(_, k, _)| k.builds()).count() as u32;
            let had = stones(&s);
            assert!(laid <= had, "{what}");
            let door = (plan.steps.iter()).any(|(_, k, _)| *k == OrderKind::Dig) as u32;
            let left = dig(&mut s, 12_000).is_none();
            let tasks: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
            assert!(!left, "{what}: {tasks:?} left of {:?}", plan.steps);
            has_its_stairs(&s, low, high, &access, &what);
            assert_eq!(stones(&s), had + door - laid, "{what}");
            for p in ladder.iter().flat_map(|l| &l.blocks) {
                assert!(s.world().is_full(*p), "{what}: the ladder is still there");
            }
            all_joined(&s, &what);
            assert_eq!(s.room_at(low).unwrap().access, Some(access), "{what}");
            assert_eq!(
                s.check_room(low, high, STAIRS),
                Err(RoomError::Open),
                "{what}"
            );
        }
    }
}

#[test]
fn dwarves_build_a_spiral_in_a_dug_room() {
    for height in ROOM_HEIGHTS.0..=5 {
        for size in [(5, 5), (4, 4), (7, 6)] {
            let what = format!("height {height}, {size:?}");
            let (mut s, low, high) = dug(size, height, AUTO);
            let plan = s.order_room(low, high, SPIRAL).expect(&what);
            let access = plan.access.unwrap();
            let left = dig(&mut s, 12_000).is_none();
            let tasks: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
            assert!(!left, "{what}: {tasks:?} left of {:?}", plan.steps);
            winds_up(&s, &access, &what);
            all_joined(&s, &what);
            assert_eq!(s.room_at(low).unwrap().access, Some(access), "{what}");
        }
    }
}

#[test]
fn a_dug_room_made_larger_over_its_ladder_gets_another() {
    for height in 3..=ROOM_HEIGHTS.1 {
        let (mut s, low, high) = dug((5, 5), height, AUTO);
        let old = s.room_at(low).unwrap().access.unwrap();
        // Past the wall its ladder stands in.
        let (mut low, mut high) = (low, high);
        low.x = low.x.min(old.foot.x - 1);
        low.z = low.z.min(old.foot.z - 1);
        high.x = high.x.max(old.foot.x + 1);
        high.z = high.z.max(old.foot.z + 1);
        for access in [AUTO, STAIRS] {
            let mut s = Sim::load_json(&s.save_json()).unwrap();
            s.set_needs(false);
            let plan = s.order_room(low, high, access).unwrap();
            let got = plan.access.unwrap();
            assert_ne!(got.foot, old.foot);
            assert!(dig(&mut s, 20_000).is_some(), "height {height}");
            assert!((old.blocks.iter()).all(|&p| !s.world().is_ladder(p)));
            let there = s.room_at(low.offset(1, 0, 1)).unwrap();
            assert_eq!((there.low, there.high), (low, high));
            assert_eq!(there.access, Some(got));
            all_joined(&s, "larger");
        }
        s.set_needs(false);
    }
}

#[test]
fn building_waits_for_stones_and_loses_none() {
    let (s, low, high) = dug((6, 4), 4, AUTO);
    // Not one stone: a save with none.
    let mut json: serde_json::Value = serde_json::from_str(&s.save_json()).unwrap();
    json["sim"]["items"]["loose"] = serde_json::json!([]);
    let mut s = Sim::load_json(&json.to_string()).unwrap();
    s.set_needs(false);
    assert_eq!(s.stones(), 0);
    let plan = s.order_room(low, high, STAIRS).unwrap();
    for _ in 0..3_000 {
        s.tick();
    }
    let left = s.tasks().len();
    assert!(
        s.tasks().iter().all(|t| t.kind.builds()) || left < plan.steps.len(),
        "the rest goes on"
    );
    assert!(s.tasks().iter().any(|t| t.kind.builds()), "with no stone");
    // Another room gives them.
    let other = low.offset(0, 0, 4);
    s.order_room(other, other.offset(4, 1, 3), AUTO).unwrap();
    let done = dig(&mut s, 20_000).is_some();
    let left: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
    assert!(done, "{left:?} left, {} stones", s.stones());
    has_its_stairs(&s, low, high, &plan.access.unwrap(), "in the end");
}

#[test]
fn a_dwarf_taken_off_his_building_puts_his_stone_down() {
    for after in (5..400).step_by(37) {
        let (mut s, low, high) = dug((6, 4), 4, AUTO);
        let had = stones(&s);
        s.order_room(low, high, STAIRS).unwrap();
        let mut again = Sim::load_json(&s.save_json()).unwrap();
        again.set_needs(false);
        let mut want = had as i32;
        for _ in 0..after {
            again.tick();
            for c in &s.tick().changed_blocks {
                if c.from == terrier_sim::Block::AIR || c.from.is_ladder() {
                    want -= 1;
                } else if !c.to.is_full() {
                    want += 1;
                }
            }
            again = Sim::load_json(&again.save_json()).unwrap();
            again.set_needs(false);
        }
        assert_eq!(s.save_json(), again.save_json(), "after {after}");
        let all: Vec<_> = s.tasks().iter().map(|t| t.id).collect();
        s.cancel(&all);
        assert!(s.tasks().is_empty());
        assert_eq!(stones(&s) as i32, want, "after {after}");
        Sim::load_json(&s.save_json()).unwrap();
    }
}

/// Each opens a cavern nobody knew of where its stairs were to be cut.
#[test]
fn a_room_that_opens_a_cavern_is_planned_again_and_finished() {
    for (seed, low, size) in [
        (0, Pos::new(9, 2, 25), (6, 4, 2)),
        (4, Pos::new(22, 1, 21), (6, 4, 3)),
        (10, Pos::new(14, 1, 12), (4, 5, 6)),
    ] {
        let mut s = Sim::with_dwarves(seed, 3, true);
        s.set_needs(false);
        let high = low.offset(size.0 - 1, size.1 - 1, size.2 - 1);
        s.order_room(low, high, STAIRS).unwrap();
        let mut told = Vec::new();
        for _ in 0..9_000 {
            told.extend(
                s.tick().events.into_iter().filter(|e| {
                    matches!(e, Event::RoomReplanned { .. } | Event::OrderFailed { .. })
                }),
            );
        }
        assert!(
            matches!(told[..], [Event::RoomReplanned { .. }]),
            "seed {seed}: {told:?}"
        );
        let line = s.journal_line(&told[0]).unwrap();
        assert!(
            line.starts_with("Something in the way of a room: it is planned again, with "),
            "{line}"
        );
        assert!(s.tasks().is_empty(), "seed {seed}: {:?}", s.tasks());
    }
}

#[test]
fn a_room_may_have_more_ways_out_each_as_high_as_asked() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((5, 4), 3);
    let way = |kind, at, levels| Some(terrier_sim::MoreWay { kind, at, levels });
    let mut wish = AUTO;
    // A ladder up to the surface, one no higher than the room, and stairs out of the far wall.
    wish.more[0] = way(Access::Ladder, low.offset(0, 0, -1), 30);
    wish.more[1] = way(Access::Ladder, low.offset(2, 0, -1), 3);
    wish.more[2] = way(Access::Stairs, Pos::new(high.x + 1, low.y, low.z + 1), 2);
    wish.up = 1;
    let plan = s.check_room(low, high, wish).unwrap();
    let tall: Vec<usize> = plan.more.iter().map(|w| w.blocks.len()).collect();
    assert_eq!(tall, [(TOP - low.y) as usize, 3, 2]);
    assert_eq!(plan.access.as_ref().unwrap().blocks.len(), 4);
    // Not in the middle of the room, nor two in the same place.
    let mut wrong = AUTO;
    wrong.more[0] = way(Access::Ladder, low, 3);
    assert!(matches!(
        s.check_room(low, high, wrong),
        Err(RoomError::Way(..))
    ));
    wrong.more = wish.more;
    wrong.more[1] = wrong.more[0];
    assert!(matches!(
        s.check_room(low, high, wrong),
        Err(RoomError::Way(_, DigError::AlreadyOrdered))
    ));
    s.order_room(low, high, wish).unwrap();
    for _ in 0..60_000 {
        if s.tasks().is_empty() {
            break;
        }
        s.tick();
    }
    assert!(s.tasks().is_empty(), "left: {:?}", s.tasks());
    for (k, way) in plan.more.iter().enumerate() {
        for &p in &way.blocks {
            assert!(if k == 2 {
                s.world().is_step(p)
            } else {
                s.world().is_ladder(p)
            });
        }
    }
    // As it is, there is nothing left to do; one more is dug from it.
    assert_eq!(s.check_room(low, high, wish), Err(RoomError::Open));
    wish.more[3] = way(Access::Ladder, low.offset(4, 0, -1), 5);
    assert_eq!(s.check_room(low, high, wish).unwrap().steps.len(), 5);
}

#[test]
fn the_way_in_starts_where_it_is_asked() {
    let s = colony(rock(), 5);
    let (low, high) = corners((5, 4), 2);
    let feet = [
        low.offset(-1, 0, 2),
        Pos::new(high.x + 1, low.y, low.z),
        low.offset(3, 0, -1),
        Pos::new(low.x, low.y, high.z + 1),
    ];
    for at in feet {
        let wish = RoomWish {
            entry: Some(at),
            ..AUTO
        };
        let way = s.check_room(low, high, wish).unwrap().way_in.unwrap();
        assert_eq!(way.blocks[0], at);
        assert_eq!(way.blocks.last().unwrap().y, TOP - 1);
    }
}

/// Asked for stairs, a room nobody gets to has one staircase out: from its floor in a low room, else its own that go on straight past their door.
#[test]
fn a_room_with_stairs_has_one_staircase_out() {
    for height in ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1 {
        let what = format!("{height} high");
        let mut s = colony(rock(), 5);
        // From lower the stairs out of its floor would run off the world.
        let (low, high) = corners((6, 5), height);
        let (low, high) = (low.offset(0, 3, 0), high.offset(0, 3, 0));
        let plan = s.order_room(low, high, STAIRS).unwrap();
        let way = plan.way_in.clone().unwrap();
        assert_eq!(way.kind, WayKind::Stairs, "{what}");
        if height == 2 {
            assert_eq!((&plan.access, way.blocks[0].y), (&None, low.y), "{what}");
        } else {
            assert!(plan.stairs_joined(), "{what}: {plan:?}");
            // No landing in the wall.
            let access = plan.access.as_ref().unwrap();
            assert_eq!(access.rises.len(), access.blocks.len(), "{what}");
            let all: Vec<Pos> = access.blocks.iter().chain(&way.blocks).copied().collect();
            let rise = way.rise.unwrap();
            assert!(all.windows(2).all(|w| rise.step(w[0], 1) == w[1]), "{what}");
        }
        let steps = |s: &Sim| {
            (0..SIDE * SIDE * TOP)
                .map(|i| Pos::new(i % SIDE, i / (SIDE * SIDE), i / SIDE % SIDE))
                .filter(|&p| s.world().is_step(p))
                .count() as i32
        };
        assert!(dig(&mut s, 20_000).is_some(), "{what}: {:?}", s.tasks());
        assert_eq!(steps(&s), TOP - low.y, "{what}");
        assert_eq!(s.reaches().len(), 1, "{what}");
        // Dug, it asks for no others.
        if height == 2 {
            assert_eq!(s.check_room(low, high, STAIRS), Err(RoomError::Open));
        }
    }
}

/// A high room changed at any time while its one staircase is dug, or its orders given anew, still has it alone, with no landing.
#[test]
fn a_high_room_planned_again_as_its_stairs_are_dug_keeps_them_whole() {
    let mut s = colony(rock(), 5);
    let (low, high) = corners((7, 5), 4);
    let (low, high) = (low.offset(0, 3, 0), high.offset(0, 3, 0));
    let first = s.order_room(low, high, STAIRS).unwrap().access.unwrap();
    let mut checked = 0;
    for k in 0..200 {
        for _ in 0..50 {
            s.tick();
        }
        let Some(work) = s.rooms_ordered(&s.reaches()).pop() else {
            break;
        };
        let mut again = s.clone();
        let wish = RoomWish {
            at: Some(first.foot),
            ..STAIRS
        };
        let plan = again.change_room(work.id, low, high, wish).unwrap();
        let access = plan.access.clone().unwrap();
        // Begun in the room, they are laid beside.
        if first.blocks[..3].iter().all(|&p| s.world().is_full(p)) {
            assert_eq!(access, first, "{k}: {plan:?}");
            checked += 1;
        }
        if k % 10 == 0 {
            assert!(
                dig(&mut again, 20_000).is_some(),
                "{k}: {:?}",
                again.tasks()
            );
            assert_eq!(again.reaches().len(), 1, "{k}");
            assert_eq!(again.room_access(low, high), Some(access), "{k}");
        }
    }
    assert!(checked > 3 && s.tasks().is_empty(), "{checked}");
    assert_eq!(s.room_access(low, high), Some(first));
    assert_eq!(s.check_room(low, high, STAIRS), Err(RoomError::Open));
}

/// With a tunnel past it, its door stays a landing on the tunnel's level.
#[test]
fn the_door_of_stairs_on_a_tunnel_stays_a_landing() {
    let height = 4;
    let mut s = colony(entered(FLOOR + height - 1), 5);
    let (low, high) = corners((7, 6), height);
    let plan = s.order_room(low, high, STAIRS).unwrap();
    let access = plan.access.unwrap();
    assert_eq!(plan.way_in, None);
    assert_eq!(access.rises.len() + 1, access.blocks.len());
    assert!(dig(&mut s, 20_000).is_some());
    assert!(s.world().is_floor(*access.blocks.last().unwrap()));
}

/// Changed while it is dug, its stairs begun, it is given no second ones.
#[test]
fn a_low_room_changed_as_its_stairs_are_dug_keeps_them_alone() {
    let mut s = colony(rock(), 5);
    let (low, high) = corners((6, 5), 2);
    let (low, high) = (low.offset(0, 3, 0), high.offset(0, 3, 0));
    s.order_room(low, high, STAIRS).unwrap();
    for _ in 0..40 {
        for _ in 0..100 {
            s.tick();
        }
        let Some(work) = s.rooms_ordered(&s.reaches()).pop() else {
            return;
        };
        let plan = (s.clone())
            .change_room(work.id, low, high.offset(0, 0, 1), STAIRS)
            .unwrap();
        assert_eq!(plan.access, None);
        assert!(!plan.shut);
        let last = s.world().is_full(Pos::new(high.x + 1, low.y, 11));
        assert_eq!(plan.way_in.is_some(), last);
    }
    panic!("not dug: {:?}", s.tasks());
}

/// Dragged along a wall, the staircase of a high room goes with its foot, in one piece.
#[test]
fn stairs_that_go_on_out_are_moved_whole() {
    let s = colony(rock(), 5);
    let (low, high) = corners((6, 6), 3);
    for z in low.z..=high.z {
        let at = Pos::new(low.x - 1, low.y, z);
        let wish = RoomWish {
            at: Some(at),
            entry: Some(Pos::new(low.x, low.y, high.z + 1)),
            ..STAIRS
        };
        let plan = s.check_room(low, high, wish).unwrap();
        assert_eq!(plan.access.as_ref().unwrap().foot, at);
        assert!(plan.stairs_go_on(), "{plan:?}");
    }
}

/// Asked for by a wall no stairs can go out through, or behind one, they stay one staircase, and are dug.
#[test]
fn stairs_asked_for_where_none_can_go_stay_one_staircase() {
    for height in 2..=4 {
        // By the world's edge: none can go out to the west.
        let low = Pos::new(1, FLOOR + 3, 9);
        let high = low.offset(5, height - 1, 3);
        for x in low.x - 1..=high.x + 1 {
            for z in low.z - 1..=high.z + 1 {
                let (across, along) =
                    ((low.x..=high.x).contains(&x), (low.z..=high.z).contains(&z));
                if across == along {
                    continue;
                }
                let at = Some(Pos::new(x, low.y, z));
                for wish in [
                    RoomWish { at, ..STAIRS },
                    RoomWish {
                        entry: at,
                        ..STAIRS
                    },
                ] {
                    let mut s = colony(rock(), 5);
                    let plan = s.order_room(low, high, wish).unwrap();
                    let what = format!("{height} high, {wish:?}: {plan:?}");
                    let way = plan.way_in.as_ref().expect(&what);
                    assert_eq!(way.kind, WayKind::Stairs, "{what}");
                    if height == 2 {
                        assert_eq!(plan.access, None, "{what}");
                    } else {
                        assert!(plan.stairs_go_on(), "{what}");
                    }
                    if z == low.z || x == low.x {
                        assert!(dig(&mut s, 20_000).is_some(), "{what}");
                        assert_eq!(s.reaches().len(), 1, "{what}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_way_in_keeps_its_kind_along_a_wall() {
    let s = colony(rock(), 5);
    let (low, high) = corners((7, 9), 2);
    let mut walls: Vec<Vec<Pos>> = Vec::new();
    for x in [low.x - 1, high.x + 1] {
        walls.push((low.z..=high.z).map(|z| Pos::new(x, low.y, z)).collect());
    }
    for z in [low.z - 1, high.z + 1] {
        walls.push((low.x..=high.x).map(|x| Pos::new(x, low.y, z)).collect());
    }
    for start in [STAIRS, AUTO] {
        for wall in &walls {
            let kinds: Vec<WayKind> = (wall.iter())
                .map(|&at| {
                    let entry = Some(at);
                    let plan = s.check_room(low, high, RoomWish { entry, ..start });
                    plan.unwrap().way_in.unwrap().kind
                })
                .collect();
            assert!(kinds.iter().all(|&k| k == kinds[0]), "{start:?}: {kinds:?}");
        }
    }
}

#[test]
fn a_dug_spiral_is_moved_in_its_room_and_the_ceiling_closed_where_it_was() {
    // The room's top is two levels under the open air: its spiral comes out there.
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((7, 6), 3);
    let up = TOP - 2 - high.y;
    let (low, high) = (low.offset(0, up, 0), high.offset(0, up, 0));
    let first = RoomWish {
        at: Some(low),
        ..SPIRAL
    };
    let old = s.order_room(low, high, first).unwrap().access.unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    winds_up(&s, &old, "dug");
    assert_eq!(s.room_at(old.foot).unwrap().access, Some(old.clone()));
    let wish = RoomWish {
        at: Some(high.offset(-1, low.y - high.y, -1)),
        ..SPIRAL
    };
    let plan = s.order_room(low, high, wish).unwrap();
    let new = plan.access.unwrap();
    assert_ne!(new.foot, old.foot);
    assert!(
        dig(&mut s, 12_000).is_some(),
        "{:?}",
        s.tasks()
            .iter()
            .map(|t| (t.target, t.kind))
            .collect::<Vec<_>>()
    );
    winds_up(&s, &new, "moved");
    for p in &old.blocks[..old.rises.len()] {
        assert!(s.world().wind(*p).is_none(), "{p:?} is still there");
    }
    let hole = Pos::new(old.foot.x, high.y + 1, old.foot.z);
    assert!(s.world().is_full(hole) && s.world().is_full(hole.offset(1, 0, 1)));
    all_joined(&s, "moved");
}

#[test]
fn a_spiral_turns_half_round_a_level_and_its_treads_join() {
    let mut s = colony(rock(), 1);
    let low = Pos::new(8, TOP - 4, 8);
    let access = (s
        .order_room(low, low.offset(1, 4, 1), SPIRAL)
        .unwrap()
        .access)
        .unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    let w = s.world();
    let treads = &access.blocks[..access.rises.len()];
    let at = |i: usize, t: f32| {
        use terrier_sim::path::{feet_position, move_between};
        let kind = move_between(w, treads[i], treads[i + 1]).unwrap();
        feet_position(w, treads[i], treads[i + 1], kind, t)
    };
    let mut last = at(0, 0.0);
    for i in 0..treads.len() - 1 {
        for k in 0..=10 {
            let p = at(i, k as f32 / 10.0);
            let far = (0..3).map(|a| (p[a] - last[a]).powi(2)).sum::<f32>().sqrt();
            assert!(
                far < 0.15 && p[1] >= last[1] - 1e-4,
                "{i} {k}: {last:?} {p:?}"
            );
            last = p;
        }
    }
    assert_eq!((treads[0].x, treads[0].z), (treads[4].x, treads[4].z));
    assert_eq!(treads[4].y, treads[0].y + 2);
}

#[test]
fn a_tread_dug_takes_the_whole_spiral_away() {
    // A room with its ladder, and a stairwell beside it: two ways up.
    let mut s = colony(entered(FLOOR), 3);
    let (low, high) = corners((4, 4), 4);
    s.order_room(low, high, RoomWish::default()).unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    let foot = Pos::new(low.x, low.y, high.z + 1);
    let well = foot.offset(1, TOP - 1 - low.y, 1);
    let access = (s.order_room(foot, well, SPIRAL).unwrap().access).unwrap();
    assert!(dig(&mut s, 12_000).is_some());
    let treads = &access.blocks[..access.rises.len()];
    // Nobody digs what it starts on.
    assert_eq!(s.check_dig(treads[0].down()), Err(DigError::SupportsRamp));
    let other = s.clone();
    s.order_dig(treads[3]).unwrap();
    assert_eq!(s.tasks().len(), treads.len());
    assert_eq!(s.check_dig(treads[5]), Err(DigError::AlreadyOrdered));
    assert!(dig(&mut s, 12_000).is_some());
    assert!(treads.iter().all(|p| s.world().is_air(*p)));
    // As one of a drag's, and cancelled as one.
    let mut s = other;
    assert!(s.order_area(&[treads[2], treads[3]], OrderKind::Dig)[0].is_ok());
    assert_eq!(s.tasks().len(), treads.len());
    let one = s.tasks()[2].id;
    assert_eq!(s.cancel(&[one]).len(), treads.len());
}

/// Where a room's way in comes out is where dwarves first walk past it: outside, or in a gallery beside it.
#[test]
fn a_room_tells_where_its_ways_come_out() {
    // Under the open rock, by stairs, by a ladder, whatever its height.
    for height in ROOM_HEIGHTS.0..=ROOM_HEIGHTS.1 {
        for wish in [AUTO, STAIRS] {
            let mut s = colony(rock(), 5);
            let (low, high) = corners((6, 5), height);
            let (low, high) = (low.offset(0, 3, 0), high.offset(0, 3, 0));
            let plan = s.order_room(low, high, wish).unwrap();
            let what = format!("{height} high, {:?}: {plan:?}", wish.access);
            let [out] = s.outlets(low, high, &plan)[..] else {
                panic!("{what}: {:?}", s.outlets(low, high, &plan));
            };
            assert_eq!(out.place, Place::Outside(BlockKind::Rock), "{what}");
            assert_eq!(out.at.y, TOP, "{what}: {out:?}");
            assert!(out.towards.is_some() && s.world().is_standable(out.at));
            // Beside its last block.
            let way = plan.way_in.unwrap();
            assert!(way.rise.is_none() || out.towards == way.rise, "{what}");
            let last = *way.blocks.last().unwrap();
            let off = (last.x - out.at.x).abs() + (last.z - out.at.z).abs();
            assert_eq!(off, 1, "{what}: {out:?}");
            assert!(dig(&mut s, 20_000).is_some(), "{what}");
            assert!(s.reaches().iter().any(|r| r.contains(out.at)), "{what}");
        }
    }
}

#[test]
fn a_way_out_tells_a_gallery_from_a_dead_end() {
    let s = colony(entered(FLOOR + 4), 5);
    let (low, high) = (Pos::new(12, FLOOR + 4, 9), Pos::new(16, FLOOR + 5, 13));
    let plan = s.check_room(low, high, AUTO).unwrap();
    let out = s.outlets(low, high, &plan);
    assert_eq!(out.len(), 1, "{plan:?}");
    assert_eq!((out[0].of, out[0].place), (OutletOf::WayIn, Place::Gallery));
    assert_eq!(out[0].at, Pos::new(8, FLOOR + 4, 11));
    assert_eq!(out[0].towards, Some(Dir::MinusX));
    // One more ladder, too short to get out.
    let mut wish = AUTO;
    wish.more[0] = Some(MoreWay {
        kind: Access::Ladder,
        at: Pos::new(17, low.y, 11),
        levels: 3,
    });
    let plan = s.check_room(low, high, wish).unwrap();
    let out = s.outlets(low, high, &plan);
    assert_eq!(out.len(), 2, "{out:?}");
    assert_eq!(
        (out[1].of, out[1].place),
        (OutletOf::More(0), Place::Nowhere)
    );
    assert_eq!(out[1].at, Pos::new(17, low.y + 2, 11));
}

/// One more way out does not take a room its staircase.
#[test]
fn a_room_with_stairs_keeps_them_when_a_ladder_is_added() {
    for height in 2..=3 {
        let mut s = colony(rock(), 5);
        let (low, high) = corners((6, 5), height);
        let (low, high) = (low.offset(0, 3, 0), high.offset(0, 3, 0));
        let alone = s.check_room(low, high, STAIRS).unwrap();
        let taken: Vec<Pos> = alone.steps.iter().map(|s| s.0).collect();
        let at = [(low.x, low.z - 1), (low.x, high.z + 1), (high.x, low.z - 1)]
            .map(|(x, z)| Pos::new(x, low.y, z))
            .into_iter()
            .find(|p| !taken.iter().any(|t| (t.x, t.z) == (p.x, p.z)))
            .unwrap();
        let mut wish = STAIRS;
        wish.more[0] = Some(MoreWay {
            kind: Access::Ladder,
            at,
            levels: TOP - low.y,
        });
        let plan = s.order_room(low, high, wish).unwrap();
        assert_eq!((&plan.access, &plan.way_in), (&alone.access, &alone.way_in));
        let out = s.outlets(low, high, &plan);
        assert_eq!(out.len(), 2, "{height} high: {out:?}");
        assert!(out.iter().all(|o| o.at.y == TOP), "{out:?}");
        assert!(dig(&mut s, 20_000).is_some(), "{height} high");
    }
}

#[test]
fn all_the_rooms_dug_are_told_once_each_the_lowest_first() {
    let mut w = entered(FLOOR);
    let open = |w: &mut World, low: Pos, high: Pos| {
        for y in low.y..=high.y {
            for z in low.z..=high.z {
                for x in low.x..=high.x {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
    };
    let upper = (Pos::new(9, FLOOR + 5, 9), Pos::new(14, FLOOR + 6, 13));
    let lower = (Pos::new(9, FLOOR, 8), Pos::new(16, FLOOR + 2, 12));
    let gallery = (Pos::new(5, FLOOR + 5, 11), Pos::new(8, FLOOR + 5, 11));
    open(&mut w, gallery.0, gallery.1);
    open(&mut w, upper.0, upper.1);
    open(&mut w, lower.0, lower.1);
    let rooms = colony(w, 1).dug_rooms();
    let boxes: Vec<(Pos, Pos)> = rooms.iter().map(|r| (r.low, r.high)).collect();
    assert_eq!(boxes, [lower, upper], "the gallery is no room");
    assert!(colony(rock(), 1).dug_rooms().is_empty());
}

/// Twelve dwarves, a room and the surface, with one spiral between them: sent up and down it by turns before the others are through, they all get
/// there, and those who go the same way stay one behind the other.
#[test]
fn many_take_one_spiral_both_ways_one_behind_the_other() {
    let mut s = colony(entered(FLOOR), 5);
    let (low, high) = corners((6, 6), 4);
    let access = s.order_room(low, high, SPIRAL).unwrap().access.unwrap();
    dig(&mut s, 12_000).unwrap();
    let treads = &access.blocks[..access.rises.len()];
    // The open air from where the spiral comes out, and no other way there.
    let top = access.landings.last().unwrap().y;
    let mut world = s.world().clone();
    for y in (FLOOR..TOP).rev() {
        world.set(Pos::new(4, y, 11), BlockKind::Rock);
        for i in (0..SIDE * SIDE).filter(|_| y >= top) {
            world.set(Pos::new(i % SIDE, y, i / SIDE), BlockKind::Air);
        }
    }
    let spawns: Vec<Pos> = (0..12).map(|i| Pos::new(1 + i, top, 20)).collect();
    let mut s = Sim::with_world(5, world, &spawns);
    s.set_needs(false);
    s.set_free_time(false);
    let (mut close, mut same_way, mut meet) = (0, 0, 0);
    for round in 0..4 {
        for k in 0..12 {
            let far = round / 2;
            let _ = if round % 2 == 0 {
                let z = if k < 6 {
                    low.z - 1 - far
                } else {
                    high.z + 1 + far
                };
                s.order_dig(Pos::new(low.x + k % 6, FLOOR, z))
            } else {
                s.order_dig(Pos::new(1 + k, top - 1, 20 + far))
            };
        }
        for _ in 0..if round == 3 { 3000 } else { 210 } {
            s.tick();
            let on: Vec<_> = (s.dwarves().iter())
                .filter_map(|d| d.movement())
                .filter(|m| treads.contains(&m.from) && treads.contains(&m.to))
                .collect();
            for (i, a) in on.iter().enumerate() {
                for b in &on[..i] {
                    let (p, q) = (a.feet_at(s.world(), 0.0), b.feet_at(s.world(), 0.0));
                    let apart = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
                    same_way += usize::from(a.kind == b.kind);
                    meet += usize::from(a.kind != b.kind);
                    close += usize::from(a.kind == b.kind && apart < 0.45);
                }
            }
        }
    }
    let left: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(same_way > 200 && meet > 5, "{same_way} {meet}");
    assert_eq!(close, 0, "of {same_way}");
}
