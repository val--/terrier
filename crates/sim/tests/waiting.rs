//! Orders no dwarf can reach yet: a room drawn in the rock before its entrance is ordered whole
//! and waits, nothing dug and no task dropped, until digging opens a way to it; then it is dug by
//! the usual rules. Dwarves meanwhile take other work and free time; a save keeps the orders.
//! A click on such a block passes the trap rule as a drag's does, once the orders queued are dug.
//! Orders are cancelled (`Sim::cancel`) whether they wait or not, a ladder's whole remainder at
//! once; a dwarf who took one drops it.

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

// --- a click out of reach that would trap once reachable ------------------------------------

/// 16 x 10 x 16. West of x = 6 the dwarves' ground (rock up to y = 4, they stand at y = 5); at
/// x = 6 a wall two blocks over it (up to y = 6) along the whole world; east of it a chasm (rock up
/// to y = 1), crossed at z = 7 by a bridge one block thick (y = 4, x 7 to 9, nothing under it) to a
/// platform (x 10 to 12, z 6 to 8, rock up to y = 4). All of it open to the sky, so known. No dwarf
/// reaches the bridge until the wall block `GATE` is dug.
fn bridge_world() -> World {
    let mut w = World::new(Pos::new(16, 10, 16));
    for z in 0..16 {
        for x in 0..16 {
            let top = match x {
                0..=5 => 4,
                6 => 6,
                _ if (10..=12).contains(&x) && (6..=8).contains(&z) => 4,
                _ => 1,
            };
            for y in 0..=top {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    for x in 7..=9 {
        w.set(Pos::new(x, 4, 7), BlockKind::Rock);
    }
    w
}

/// The wall block between the dwarves and the bridge: dug, the bridge and the platform join their
/// ground.
const GATE: Pos = Pos::new(6, 5, 7);
/// The bridge's middle block: dug once the gate is, it cuts the platform off from the dwarves.
const SPAN: Pos = Pos::new(8, 4, 7);

/// The gate ordered, the bridge's middle block is out of reach now and would trap once the gate
/// is dug: a click on it is refused at once, as a drag over it is, with the same reason; the
/// hover's check says so too. Before the gate is ordered no queued order opens a way to it: a
/// click gives it, to wait.
#[test]
fn a_click_refuses_what_would_trap_once_reachable_as_a_drag_does() {
    let mut sim = Sim::with_world(1, bridge_world(), &SPAWNS);
    assert_eq!(sim.check_dig(SPAN), Err(DigError::Unreachable));
    assert!(
        sim.clone().order_dig(SPAN).is_ok(),
        "no way in queued: it waits"
    );
    sim.order_dig(GATE).expect("in reach");
    assert_eq!(
        sim.clone().order_area(&[SPAN], OrderKind::Dig),
        vec![Err(DigError::WouldTrap)],
        "a drag over it"
    );
    assert_eq!(sim.check_dig(SPAN), Err(DigError::WouldTrap), "the check");
    assert_eq!(sim.order_dig(SPAN), Err(DigError::WouldTrap), "a click");
    assert_eq!(sim.tasks().len(), 1, "the gate alone");
    // A block of the platform leaves a hole one deep, which a dwarf climbs out of: no trap, it
    // waits.
    assert_eq!(
        sim.check_dig(Pos::new(11, 4, 7)),
        Err(DigError::Unreachable)
    );
}

/// The bridge ordered before the gate: given, it waits (no queued order opens a way to it then,
/// as for a drag over it alone). Once the gate is dug, the dwarf who takes it finds the trap and
/// the order fails (`WouldTrap`), the bridge whole: the rule at the take, as for any order whose
/// world changed since it was given.
#[test]
fn ordered_before_its_way_in_a_trapping_block_fails_when_taken() {
    let mut sim = Sim::with_world(1, bridge_world(), &SPAWNS);
    let span = sim.order_dig(SPAN).expect("waits");
    sim.order_dig(GATE).expect("in reach");
    let events = run_tasks(&mut sim, 2000);
    assert_eq!(
        failed(&events),
        vec![Event::OrderFailed {
            order: span,
            target: SPAN,
            reason: DigError::WouldTrap
        }]
    );
    assert_eq!(sim.world().get(SPAN), BlockKind::Rock);
    assert_eq!(sim.world().get(GATE), BlockKind::Air);
}

// --- cancelling ------------------------------------------------------------------------------

/// The orders on `blocks` (`Sim::orders_on`).
fn orders_on(sim: &Sim, blocks: &[Pos]) -> Vec<OrderId> {
    sim.orders_on(|p| blocks.contains(&p))
}

/// A room waiting for its entrance is cancelled: one block, then the rest in one go. Nothing of
/// it is left queued, nothing dug; the entrance ordered after it is dug alone. A save made after
/// the cancel loads to the same game, which goes on the same way.
#[test]
fn a_waiting_room_is_cancelled_one_block_or_all_at_once() {
    let mut sim = colony(3);
    let blocks = room(5, 6);
    let ids = order_room(&mut sim, &blocks);
    for _ in 0..50 {
        sim.tick();
    }
    assert_eq!(sim.cancel(&orders_on(&sim, &blocks[..1])), ids[..1]);
    assert_eq!(sim.tasks().len(), 15);
    let reaches = sim.reaches();
    assert!(!sim.waits_for_way_in(blocks[0], &reaches));
    assert!(sim.waits_for_way_in(blocks[1], &reaches));
    assert_eq!(sim.cancel(&orders_on(&sim, &blocks)), ids[1..]);
    assert!(sim.tasks().is_empty());
    assert_eq!(sim.cancel(&ids), vec![], "nothing left to cancel");
    let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
    assert_eq!(loaded, sim);
    let entrance = Pos::new(5, 5, 7);
    for s in [&mut sim, &mut loaded] {
        s.order_dig(entrance).unwrap();
        let events = run_tasks(s, 2000);
        assert!(failed(&events).is_empty(), "{events:?}");
        assert_eq!(s.world().get(entrance), BlockKind::Air);
        assert!(rock(s, &blocks), "the room cancelled stays rock");
    }
    assert_eq!(loaded.save_json(), sim.save_json());
}

/// Ticks until `done` holds for the tick's events, at most `max` ticks more.
fn tick_until(sim: &mut Sim, max: u64, done: impl Fn(&Event) -> bool) {
    let end = sim.tick_count() + max;
    while !sim.tick().events.iter().any(&done) {
        assert!(sim.tick_count() < end, "not within {max} ticks");
    }
}

/// A dig in reach cancelled while its dwarf walks to it, then again while he swings at it: each
/// time he drops it at once (no task, nothing carried), the block stays whole, and he goes on to
/// free time; a save then loads to the same game. Given again, the dig is done from scratch.
#[test]
fn a_dwarf_drops_a_task_cancelled_on_his_way_or_at_work() {
    let mut sim = colony(1);
    let block = Pos::new(5, 5, 1);
    for at_work in [false, true] {
        let order = sim.order_dig(block).unwrap();
        tick_until(
            &mut sim,
            200,
            |e| matches!(*e, Event::OrderStarted { order: o, .. } if o == order),
        );
        if at_work {
            tick_until(
                &mut sim,
                400,
                |e| matches!(*e, Event::DigHit { order: o, hit: 2, .. } if o == order),
            );
        }
        let d = &sim.dwarves()[0];
        assert_eq!(d.job_target(), Some(block), "at work: {at_work}");
        assert_eq!(sim.cancel(&[order]), vec![order]);
        let d = &sim.dwarves()[0];
        assert_eq!((d.job_target(), d.carrying()), (None, None));
        assert!(!matches!(d.why(), Why::Task { .. } | Why::Waiting { .. }));
        assert_eq!(Sim::load_json(&sim.save_json()).unwrap(), sim);
        let mut events = Vec::new();
        for _ in 0..300 {
            events.extend(sim.tick().events);
        }
        assert!(
            !(events.iter()).any(|e| matches!(
                e,
                Event::DigHit { .. } | Event::OrderCompleted { .. } | Event::OrderFailed { .. }
            )),
            "{events:?}"
        );
        assert_eq!(sim.world().get(block), BlockKind::Rock);
        assert!(sim.dwarves()[0].pastime().is_some(), "free time");
    }
    let order = sim.order_dig(block).unwrap();
    let mut hits = Vec::new();
    while sim.world().get(block) != BlockKind::Air {
        assert!(sim.tick_count() < 3000);
        for e in sim.tick().events {
            if let Event::DigHit { order: o, hit, .. } = e
                && o == order
            {
                hits.push(hit);
            }
        }
    }
    assert_eq!(hits[0], 1, "dug from the first hit again: {hits:?}");
}

/// A ladder dug down from a wall of the mountain's face, three levels: cancelling any of its
/// orders (a level, or the dig of its top cell, its way in) cancels all of them; once a level is
/// carved, cancelling what is left keeps the carved level. Another order stays.
#[test]
fn cancelling_one_order_of_a_ladder_cancels_its_remainder() {
    let top = Pos::new(5, 5, 7);
    let other = Pos::new(5, 5, 1);
    let ladder = |sim: &mut Sim| -> Vec<OrderId> {
        let steps = ladder_steps(sim.world(), top, 3, false);
        assert_eq!(steps.len(), 4, "the top cell's dig and 3 levels");
        (sim.order_ladder(&steps).into_iter())
            .map(|(_, r)| r.expect("ordered"))
            .collect()
    };
    for picked in 0..4 {
        let mut sim = colony(1);
        let ids = ladder(&mut sim);
        let kept = sim.order_dig(other).unwrap();
        assert_eq!(
            sim.cancelled_with(&ids[picked..=picked]),
            ids,
            "pick {picked}"
        );
        assert_eq!(sim.cancel(&ids[picked..=picked]), ids);
        assert_eq!(
            sim.tasks().iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![kept]
        );
    }
    let mut sim = colony(1);
    let ids = ladder(&mut sim);
    tick_until(
        &mut sim,
        2000,
        |e| matches!(*e, Event::OrderCompleted { order: o, .. } if o == ids[1]),
    );
    assert!(sim.world().is_ladder(top.down()));
    assert_eq!(
        sim.cancel(&ids[3..]),
        ids[2..],
        "the levels left, not the dug ones"
    );
    assert!(sim.tasks().is_empty());
    for _ in 0..300 {
        sim.tick();
    }
    assert!(sim.world().is_ladder(top.down()));
    assert_eq!(sim.world().get(top.offset(0, -2, 0)), BlockKind::Rock);
}

/// A drag of the cancel tool over ladders, part dug or not begun, and plain digs around them takes what the rule says, told here one
/// order at a time: each order picked, and what is left of the ladders (`Sim::ladder_at`) one of them is part of.
#[test]
fn cancelling_many_orders_takes_what_is_left_of_each_ladder() {
    let mut sim = colony(3);
    let mut first_levels = Vec::new();
    for z in [1, 7, 12] {
        let steps = ladder_steps(sim.world(), Pos::new(5, 5, z), 3, false);
        let ids: Vec<OrderId> = (sim.order_ladder(&steps).into_iter())
            .map(|(_, r)| r.expect("ordered"))
            .collect();
        first_levels.push(ids[1]);
    }
    tick_until(
        &mut sim,
        2000,
        |e| matches!(*e, Event::OrderCompleted { order, .. } if first_levels.contains(&order)),
    );
    let rock: Vec<Pos> = (5..12)
        .flat_map(|x| (0..16).flat_map(move |z| (2..7).map(move |y| Pos::new(x, y, z))))
        .collect();
    for y in 2..7 {
        let level: Vec<Pos> = rock.iter().copied().filter(|p| p.y == y).collect();
        sim.order_area(&level, OrderKind::Dig);
    }
    assert!(sim.tasks().len() > 200, "{} orders", sim.tasks().len());
    let ladders = sim.tasks().iter().filter(|t| t.kind.is_ladder()).count();
    assert!(ladders > 3, "{ladders} levels left of the ladders");

    let mut more = 0;
    for (x, z) in (4..12).flat_map(|x| (0..16).map(move |z| (x, z))) {
        for (y, across) in [(3, 1), (4, 3), (5, 2), (6, 1), (2, 9)] {
            let picked = sim.orders_on(|p| {
                p.y == y && (x..x + across).contains(&p.x) && (z..z + across).contains(&p.z)
            });
            let columns: Vec<Vec<Pos>> = (sim.tasks().iter())
                .filter(|t| picked.contains(&t.id))
                .filter_map(|t| sim.ladder_at(t.target))
                .collect();
            let expected: Vec<OrderId> = (sim.tasks().iter())
                .filter(|t| {
                    picked.contains(&t.id)
                        || columns.iter().any(|c| {
                            (t.kind.is_ladder() && c.contains(&t.target))
                                || (t.kind == OrderKind::Dig && c[c.len() - 1].up() == t.target)
                        })
                })
                .map(|t| t.id)
                .collect();
            more += usize::from(expected.len() > picked.len());
            assert_eq!(sim.cancelled_with(&picked), expected, "{x} {y} {z}");
            let left: Vec<OrderId> = (sim.tasks().iter().map(|t| t.id))
                .filter(|id| !expected.contains(id))
                .collect();
            let mut after = sim.clone();
            assert_eq!(after.cancel(&picked), expected);
            assert!(after.tasks().iter().map(|t| t.id).eq(left));
        }
    }
    assert!(more > 5, "{more} picks took more than they held");
}
