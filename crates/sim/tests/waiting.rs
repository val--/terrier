//! Orders no dwarf can reach yet: a room drawn in the rock before its entrance is ordered whole
//! and waits, nothing dug and no task dropped, until digging opens a way to it; then it is dug by
//! the usual rules. Dwarves meanwhile take other work and free time; a save keeps the orders.

use terrier_sim::*;

/// 16 x 12 x 16: a mountain of rock up to y = 8, but for a valley open to the sky over x <= 4
/// from y = 5 up. Dwarves stand on its floor at y = 5; the mountain's face is along x = 5, its
/// top (y = 9) out of reach.
fn valley() -> World {
    let mut w = World::new(Pos::new(16, 12, 16));
    for y in 0..=8 {
        for z in 0..16 {
            for x in 0..16 {
                if x > 4 || y < 5 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
    }
    w
}

const SPAWNS: [Pos; 3] = [Pos::new(2, 5, 7), Pos::new(2, 5, 6), Pos::new(2, 5, 8)];

fn colony(dwarves: usize) -> Sim {
    Sim::with_world(1, valley(), &SPAWNS[..dwarves])
}

/// A 4 x 4 room at level `y`, from `x0` to `x0 + 3` along x, z from 5 to 8.
fn room(y: i32, x0: i32) -> Vec<Pos> {
    (5..=8)
        .flat_map(|z| (x0..x0 + 4).map(move |x| Pos::new(x, y, z)))
        .collect()
}

fn order_room(sim: &mut Sim, blocks: &[Pos]) -> Vec<OrderId> {
    (sim.order_area(blocks, OrderKind::Dig).into_iter())
        .map(|r| r.expect("ordered, to wait"))
        .collect()
}

/// Ticks until the task list is empty, at most `max` ticks: every event.
fn run_tasks(sim: &mut Sim, max: u64) -> Vec<Event> {
    let mut events = Vec::new();
    while !sim.tasks().is_empty() {
        assert!(sim.tick_count() < max, "{:?} left", sim.tasks());
        events.extend(sim.tick().events);
    }
    events
}

fn dug(sim: &Sim, blocks: &[Pos]) -> bool {
    blocks.iter().all(|&b| sim.world().get(b) == BlockKind::Air)
}

fn rock(sim: &Sim, blocks: &[Pos]) -> bool {
    blocks
        .iter()
        .all(|&b| sim.world().get(b) == BlockKind::Rock)
}

fn failed(events: &[Event]) -> Vec<Event> {
    (events.iter())
        .filter(|e| matches!(e, Event::OrderFailed { .. }))
        .copied()
        .collect()
}

/// Two blocks of rock from the valley, on the dwarves' level and three levels down: no dwarf can
/// reach a block of either room, nor of it once the rest is dug. The check says so; the preview,
/// a drag and a click all give the order. Ordered, both rooms wait 3000 ticks (five minutes):
/// nothing dug, no task started, failed or dropped.
#[test]
fn a_room_with_no_way_in_is_ordered_whole_and_waits() {
    let mut sim = colony(1);
    let (here, deep) = (room(5, 7), room(2, 7));
    let reaches = sim.reaches();
    for blocks in [&here, &deep] {
        for &b in blocks {
            assert_eq!(sim.check_dig(b), Err(DigError::Unreachable), "{b:?}");
            assert!(sim.clone().order_dig(b).is_ok(), "a click on {b:?}");
        }
        let preview = sim.check_area(blocks, OrderKind::Dig, &reaches);
        assert!(preview.iter().all(Result::is_ok), "{preview:?}");
    }
    let mut ids = order_room(&mut sim, &here);
    ids.extend(order_room(&mut sim, &deep));
    let tasks = sim.tasks().to_vec();
    assert_eq!(tasks.iter().map(|t| t.id).collect::<Vec<_>>(), ids);
    let reaches = sim.reaches();
    assert!((here.iter().chain(&deep)).all(|&b| sim.waits_for_way_in(b, &reaches)));
    let mut events = Vec::new();
    for _ in 0..3000 {
        events.extend(sim.tick().events);
    }
    assert!(rock(&sim, &here) && rock(&sim, &deep), "dug while sealed");
    assert_eq!(sim.tasks(), &tasks[..], "the orders kept as they were");
    assert!(
        !(events.iter()).any(|e| matches!(
            e,
            Event::OrderStarted { .. } | Event::OrderFailed { .. } | Event::TaskReleased { .. }
        )),
        "{events:?}"
    );
}

/// The user's room: drawn one block behind the face, then its entrance ordered in the face. The
/// room waits; the entrance is dug first, then the room whole, two dwarves at once at times.
#[test]
fn ordering_the_entrance_gets_the_whole_room_dug() {
    for dwarves in [1, 3] {
        let mut sim = colony(dwarves);
        let blocks = room(5, 6);
        order_room(&mut sim, &blocks);
        for _ in 0..200 {
            sim.tick();
        }
        assert!(rock(&sim, &blocks), "dug while sealed");
        let entrance = Pos::new(5, 5, 7);
        assert_eq!(sim.check_dig(entrance), Ok(()));
        sim.order_dig(entrance).unwrap();
        let reaches = sim.reaches();
        assert!(!sim.waits_for_way_in(entrance, &reaches));
        assert!(sim.waits_for_way_in(blocks[0], &reaches));
        let events = run_tasks(&mut sim, 200 + 2500);
        assert!(failed(&events).is_empty(), "{events:?}");
        let completed: Vec<Pos> = (events.iter())
            .filter_map(|e| match e {
                Event::OrderCompleted { target, .. } => Some(*target),
                _ => None,
            })
            .collect();
        assert_eq!(completed.len(), 17);
        assert_eq!(completed[0], entrance, "the entrance first");
        assert!(dug(&sim, &blocks), "{dwarves} dwarves: the room dug whole");
        println!("{dwarves} dwarves: done at tick {}", sim.tick_count());
    }
}

/// With only orders nobody can reach, the dwarves are on free time (they say the tasks are out
/// of their reach), and a dig given meanwhile in reach is taken and done at once while the room
/// waits on.
#[test]
fn with_only_waiting_orders_dwarves_take_free_time_and_other_work() {
    let mut sim = colony(3);
    let blocks = room(5, 7);
    order_room(&mut sim, &blocks);
    let mut free = 0;
    for _ in 0..300 {
        sim.tick();
        for d in sim.dwarves() {
            if let Why::FreeTime { out_of_reach, .. } = d.why() {
                assert!(
                    out_of_reach,
                    "{}: the room's tasks are out of his reach",
                    d.name
                );
                free += 1;
            }
        }
    }
    assert!(free > 300, "free time: {free} dwarf-ticks of 900");
    let other = Pos::new(5, 5, 1);
    let order = sim.order_dig(other).unwrap();
    let start = sim.tick_count();
    let done = |e: &Event| matches!(*e, Event::OrderCompleted { order: o, .. } if o == order);
    while !sim.tick().events.iter().any(done) {
        assert!(sim.tick_count() < start + 300, "the dig in reach not done");
    }
    assert_eq!(sim.world().get(other), BlockKind::Air);
    assert!(rock(&sim, &blocks));
    assert_eq!(sim.tasks().len(), blocks.len(), "the room waits on");
}

/// A save made while the room waits loads to the same game, its orders kept; both copies dig the
/// room the same way once the entrance is ordered.
#[test]
fn waiting_orders_survive_a_save_and_reload() {
    let mut sim = colony(3);
    let blocks = room(5, 6);
    order_room(&mut sim, &blocks);
    for _ in 0..50 {
        sim.tick();
    }
    let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loaded.tasks(), sim.tasks());
    assert_eq!(loaded.tasks().len(), 16);
    let entrance = Pos::new(5, 5, 7);
    for s in [&mut sim, &mut loaded] {
        s.order_dig(entrance).unwrap();
        run_tasks(s, 3000);
        assert!(dug(s, &blocks));
    }
    assert_eq!(loaded.save_json(), sim.save_json());
}

/// A room three levels down, under the mountain beside the valley, waits until a ladder ordered
/// later reaches its level: then it is dug from the ladder's foot.
#[test]
fn a_deeper_room_is_reached_later_by_a_ladder() {
    let mut sim = colony(3);
    let blocks = room(2, 5);
    order_room(&mut sim, &blocks);
    for _ in 0..200 {
        sim.tick();
    }
    assert!(rock(&sim, &blocks));
    let steps = ladder_steps(sim.world(), Pos::new(4, 5, 7), 3, false);
    let given = sim.order_ladder(&steps);
    assert!(given.iter().all(|(_, r)| r.is_ok()), "{given:?}");
    let events = run_tasks(&mut sim, 200 + 3000);
    assert!(failed(&events).is_empty(), "{events:?}");
    assert!(dug(&sim, &blocks));
    assert!((2..=4).all(|y| sim.world().is_ladder(Pos::new(4, y, 7))));
}

/// A room one level down, under the mountain's foot, waits until a ramp down carved later from
/// the valley leads to its level.
#[test]
fn a_deeper_room_is_reached_later_by_a_ramp() {
    let mut sim = colony(3);
    let blocks = room(4, 6);
    order_room(&mut sim, &blocks);
    for _ in 0..200 {
        sim.tick();
    }
    assert!(rock(&sim, &blocks));
    let ramp = Pos::new(5, 4, 7);
    sim.order(ramp, OrderKind::RampDown(Dir::MinusX)).unwrap();
    let events = run_tasks(&mut sim, 200 + 3000);
    assert!(failed(&events).is_empty(), "{events:?}");
    assert!(dug(&sim, &blocks));
    assert_eq!(sim.world().ramp(ramp), Some(Dir::MinusX));
}

/// Every dig-type order on a block no dwarf can reach is given, to wait: a dig, a dig down and
/// a ramp on the mountain's top, a tree felled there, a ladder from it. Refusals for any other
/// reason stand.
#[test]
fn every_dig_type_order_out_of_reach_waits_and_other_refusals_stand() {
    let mut world = valley();
    let tree = Pos::new(12, 9, 12);
    world.add_object(ObjectKind::Tree, tree);
    // A boulder-sized rock on the top: a wall at foot level there, for a ramp up.
    let knob = Pos::new(11, 9, 3);
    world.set(knob, BlockKind::Rock);
    let mut sim = Sim::with_world(1, world, &SPAWNS[..1]);
    let top = Pos::new(10, 8, 3);
    for (target, kind) in [
        (top, OrderKind::Dig),
        (top, OrderKind::DigDown),
        (top, OrderKind::RampDown(Dir::MinusZ)),
        (knob, OrderKind::RampUp(Dir::PlusX)),
        (tree, OrderKind::Fell),
    ] {
        assert_eq!(
            sim.check_order(target, kind),
            Err(DigError::Unreachable),
            "{kind:?}"
        );
        assert!(sim.clone().order(target, kind).is_ok(), "{kind:?}");
    }
    let steps = ladder_steps(sim.world(), Pos::new(10, 9, 3), 3, false);
    let ladder = sim.clone().order_ladder(&steps);
    assert!(ladder.iter().all(|(_, r)| r.is_ok()), "{ladder:?}");
    // Still refused: sealed rock with no open air above, under the tree, bedrock.
    let sealed = Pos::new(8, 5, 7);
    assert_eq!(
        sim.order(sealed, OrderKind::DigDown),
        Err(DigError::NotFloor)
    );
    assert_eq!(
        sim.order(sealed, OrderKind::RampUp(Dir::PlusX)),
        Err(DigError::NoRampSide)
    );
    assert_eq!(sim.order_dig(tree.down()), Err(DigError::UnderTree));
    assert_eq!(sim.order_dig(Pos::new(8, 0, 7)), Err(DigError::Undiggable));
    assert!(sim.tasks().is_empty());
}
