//! A ladder ordered down through a column that meets a cavern part-way (the rule stays: a
//! ladder level needs something solid under it). Found by the digging, the level that cannot be
//! carved stops the ladder: the rest of it is dropped with it, in one line, and the levels dug
//! stay, a shorter ladder. Known when it is ordered, the ladder is cut where it must stop, or,
//! when not one level can be carved, nothing is ordered at all.
//!
//! The layout copies a player's case: a room dug at level 6 (its floor, block y = 5), a ladder
//! placed on a floor cell of it and taken down to level 1 (5 levels), and a cavern two blocks
//! high under it, sealed and unknown when the ladder is ordered.

use terrier_sim::*;

/// 16 x 12 x 16, rock up to y = 10. A sealed room at level 6 (open at y = 6 and 7) over
/// x 3..=6, z 4..=6, the dwarves' home. A cavern open at y = `low` and `low + 1` over x 4..=8,
/// z 4..=6, joined to nothing: with `low` = 3 right under the room's floor, unknown at the start
/// (the room's neighbours reach y = 5 only); lower, unknown too.
fn room_over_cavern_at(low: i32) -> World {
    let mut w = World::new(Pos::new(16, 12, 16));
    for y in 0..=10 {
        for z in 0..16 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    for y in 6..=7 {
        for z in 4..=6 {
            for x in 3..=6 {
                w.set(Pos::new(x, y, z), BlockKind::Air);
            }
        }
    }
    for y in low..=low + 1 {
        for z in 4..=6 {
            for x in 4..=8 {
                w.set(Pos::new(x, y, z), BlockKind::Air);
            }
        }
    }
    w
}

fn room_over_cavern() -> World {
    room_over_cavern_at(3)
}

/// The ladder's map cell at level 6: a floor cell of the room, over the cavern.
const CELL: Pos = Pos::new(5, 6, 5);
/// A wall cell at level 6 next to the room (x = 7), also over the cavern.
const WALL_CELL: Pos = Pos::new(7, 6, 5);
const DWARVES: [Pos; 2] = [Pos::new(3, 6, 4), Pos::new(3, 6, 6)];

fn colony_over(world: World) -> Sim {
    let mut sim = Sim::with_world(1, world, &DWARVES);
    sim.set_free_time(false);
    sim
}

fn colony() -> Sim {
    colony_over(room_over_cavern())
}

fn at(y: i32) -> Pos {
    Pos::new(CELL.x, y, CELL.z)
}

fn tried<T>(results: &[(Pos, Result<T, DigError>)]) -> Vec<(Pos, Result<(), DigError>)> {
    (results.iter())
        .map(|(p, r)| (*p, r.as_ref().map(|_| ()).map_err(|e| *e)))
        .collect()
}

/// Every event of `ticks` ticks.
fn run(sim: &mut Sim, ticks: u64) -> Vec<Event> {
    (0..ticks).flat_map(|_| sim.tick().events).collect()
}

/// The events that end orders: failed, or a ladder stopped.
fn ends(events: &[Event]) -> Vec<Event> {
    (events.iter())
        .filter(|e| matches!(e, Event::OrderFailed { .. } | Event::LadderStopped { .. }))
        .copied()
        .collect()
}

/// The ladder 6 -> 1 on `CELL`, ordered whole: 5 levels, no dig (the cell is open floor).
fn order_the_ladder(sim: &mut Sim) -> Vec<OrderId> {
    let steps = ladder_steps(sim.world(), CELL, 5, false);
    let levels: Vec<Pos> = (1..=5).rev().map(at).collect();
    assert_eq!(steps.iter().map(|&(p, _)| p).collect::<Vec<_>>(), levels);
    assert!(steps.iter().all(|(_, k)| k.is_ladder()));
    let results = sim.order_ladder(&steps);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    results.iter().map(|(_, r)| r.unwrap()).collect()
}

/// The player's case. Ordered while the cavern is unknown, the whole ladder 6 -> 1 is accepted
/// (the unknown is the rock it looks like). The first swing at its top level (y = 5, the room's
/// floor) finds the cavern right under it: that level cannot be carved, and the ladder stops
/// there. Every level of it goes, in one event and one journal line; nothing waits, out of reach
/// under the cavern's floor, and the dwarves are free, with no task.
#[test]
fn a_ladder_whose_top_level_finds_a_cavern_is_dropped_whole_in_one_line() {
    let mut sim = colony();
    assert!(!sim.known().contains(at(4)), "the cavern is unknown");
    let ids = order_the_ladder(&mut sim);

    let events = run(&mut sim, 600);
    let ended = ends(&events);
    assert_eq!(
        ended,
        [Event::LadderStopped {
            order: ids[0],
            target: at(5),
            reason: DigError::CavernBelow,
            from: 6,
            to: 1,
            reached: None,
            dropped: 5,
        }],
        "one event for the ladder, no order failed alone"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::CavernFound { order, .. } if *order == ids[0])),
        "the cavern is found by the top level's first swing"
    );
    assert_eq!(
        sim.journal_line(&ended[0]).as_deref(),
        Some("Ladder 6 → 1 dropped: a cavern opens under level 5")
    );
    assert!(!events.iter().any(|e| matches!(e, Event::DigHit { .. })));
    assert_eq!(
        sim.world().block(at(5)),
        Block::cube(BlockKind::Rock),
        "the room's floor is as it was: the cavern stays sealed"
    );
    assert!((1..=10).all(|y| !sim.world().is_ladder(at(y))));
    assert!(sim.tasks().is_empty(), "nothing left waiting");
    assert_eq!(sim.designated_blocks().count(), 0);
    assert_eq!(sim.ladder_at(at(2)), None);

    let later = run(&mut sim, 1000);
    assert!(ends(&later).is_empty(), "nothing happens");
    for d in sim.dwarves() {
        assert_eq!(d.why(), Why::NoTask, "{}", d.name);
    }
}

/// The cavern lower (open at y = 1 and 2, its roof y = 3): the ladder's top two levels are carved
/// (y = 5 and 4), the third's first swing finds the cavern under it. The ladder stops at level 4:
/// the levels left (y = 3 to 1) go, in one line, and the two carved stay, a ladder from the room
/// down to level 4 that a dwarf climbs down to work from.
#[test]
fn a_ladder_stopped_part_way_keeps_its_dug_levels_in_use() {
    let mut sim = colony_over(room_over_cavern_at(1));
    let ids = order_the_ladder(&mut sim);
    let events = run(&mut sim, 1500);
    let ended = ends(&events);
    assert_eq!(
        ended,
        [Event::LadderStopped {
            order: ids[2],
            target: at(3),
            reason: DigError::CavernBelow,
            from: 6,
            to: 1,
            reached: Some(4),
            dropped: 3,
        }]
    );
    assert_eq!(
        sim.journal_line(&ended[0]).as_deref(),
        Some("Ladder 6 → 1 stopped at level 4: a cavern opens under level 3")
    );
    assert!(sim.tasks().is_empty());
    assert_eq!(
        sim.ladder_at(at(5)),
        Some(vec![at(4), at(5)]),
        "levels 4 <-> 6"
    );
    assert_eq!(sim.world().block(at(3)), Block::cube(BlockKind::Rock));

    // In use: a dig beside its foot is reached down it and dug.
    let beside = at(4).offset(1, 0, 0);
    let dig = sim.order_dig(beside).expect("reached down the ladder");
    let events = run(&mut sim, 600);
    assert!(
        (events.iter()).any(|e| matches!(e, Event::OrderCompleted { order, .. } if *order == dig))
    );
    assert!(sim.world().is_air(beside));
}

/// The cavern known when the ladder is ordered (found by the first one). The same ladder from the
/// same floor cell is refused at its first level, with nothing ordered; the reason, in the ladder
/// tool's words, says where the open air is. From a wall cell next to the room, whose first step
/// is the dig of that wall: refused the same, the dig not ordered either (a way in to no
/// ladder). The preview (`check_ladder`) answers as the order does.
#[test]
fn a_ladder_over_a_known_cavern_orders_nothing_when_no_level_can_be_carved() {
    let mut sim = colony();
    order_the_ladder(&mut sim);
    run(&mut sim, 600);
    assert!(sim.tasks().is_empty());
    assert!(sim.known().contains(at(4)) && sim.world().is_air(at(4)));

    for (cell, levels) in [(CELL, 5), (WALL_CELL, 4)] {
        let steps = ladder_steps(sim.world(), cell, levels, false);
        let refused = [(cell.offset(0, -1, 0), Err(DigError::NoSupport))];
        let preview = sim.check_ladder(&steps, &sim.reaches());
        assert_eq!(tried(&preview), refused, "{cell:?}");
        let results = sim.order_ladder(&steps);
        assert_eq!(tried(&results), refused, "{cell:?}");
        assert!(sim.tasks().is_empty(), "{cell:?}: nothing queued");
        assert_eq!(
            ladder_stop_reason(sim.world(), cell.down(), DigError::NoSupport),
            "open air under level 5"
        );
    }
    assert_eq!(steps_of(&sim, WALL_CELL, 4)[0], (WALL_CELL, OrderKind::Dig));
    run(&mut sim, 600);
    assert!(sim.world().get(WALL_CELL).is_solid(), "the wall is not dug");
    // No text of a ladder speaks of a ramp.
    assert_eq!(DigError::NoSupport.to_string(), "nothing solid under it");
}

fn steps_of(sim: &Sim, cell: Pos, levels: i32) -> Vec<(Pos, OrderKind)> {
    ladder_steps(sim.world(), cell, levels, false)
}

/// The cavern known and lower (open at y = 1 and 2, a dwarf in it): the ladder 6 -> 1 is cut
/// where it must stop, two of its five levels (y = 5 and 4) ordered, the third refused (open air
/// under it). Carved, it leads down to level 4, over the cavern's roof.
#[test]
fn a_ladder_over_a_lower_known_cavern_is_ordered_part_way() {
    let world = room_over_cavern_at(1);
    let mut sim = Sim::with_world(1, world, &[DWARVES[0], DWARVES[1], Pos::new(7, 1, 5)]);
    sim.set_free_time(false);
    assert!(sim.known().contains(at(2)) && sim.world().is_air(at(2)));
    let results = sim.order_ladder(&ladder_steps(sim.world(), CELL, 5, false));
    assert_eq!(
        tried(&results),
        [
            (at(5), Ok(())),
            (at(4), Ok(())),
            (at(3), Err(DigError::NoSupport))
        ]
    );
    assert_eq!(
        ladder_stop_reason(sim.world(), at(3), DigError::NoSupport),
        "open air under level 3"
    );
    let events = run(&mut sim, 1000);
    assert!(ends(&events).is_empty());
    assert!(sim.tasks().is_empty());
    assert_eq!(
        sim.ladder_at(at(5)),
        Some(vec![at(4), at(5)]),
        "levels 4 <-> 6"
    );
    assert_eq!(sim.world().block(at(3)), Block::cube(BlockKind::Rock));
}

/// A ladder no dwarf can reach yet (dug down from a rock cell away from the room) waits, as it
/// did: out of reach is no failure, nothing is dropped. Once a corridor reaches it, it is dug
/// whole.
#[test]
fn a_ladder_out_of_reach_still_waits_and_is_dug_once_reached() {
    let mut sim = colony();
    let far = Pos::new(12, 6, 10);
    let steps = ladder_steps(sim.world(), far, 3, false);
    assert_eq!(steps.len(), 4, "the dig of its cell, then 3 levels");
    let results = sim.order_ladder(&steps);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    let reaches = sim.reaches();
    assert!(sim.waits_for_way_in(far, &reaches));
    let events = run(&mut sim, 300);
    assert!(ends(&events).is_empty());
    assert_eq!(sim.tasks().len(), 4, "still waiting");

    let corridor: Vec<Pos> = (7..=12)
        .map(|x| Pos::new(x, 6, 5))
        .chain((6..=9).map(|z| Pos::new(12, 6, z)))
        .collect();
    assert!(
        sim.order_area(&corridor, OrderKind::Dig)
            .iter()
            .all(Result::is_ok)
    );
    let events = run(&mut sim, 4000);
    assert!(ends(&events).is_empty(), "{:?}", ends(&events));
    assert!(sim.tasks().is_empty());
    assert_eq!(
        sim.ladder_at(far.down()),
        Some((3..=5).map(|y| Pos::new(far.x, y, far.z)).collect())
    );
}

/// Cancelling one level still cancels the whole ladder, before any work.
#[test]
fn cancelling_one_level_still_cancels_the_ladder() {
    let mut sim = colony();
    let ids = order_the_ladder(&mut sim);
    assert_eq!(sim.cancel(&[ids[2]]), ids);
    assert!(sim.tasks().is_empty());
    assert!(ends(&run(&mut sim, 600)).is_empty(), "nothing left to stop");
}

/// Saved and loaded with the ladder half dug, then again right after it stopped: each loaded
/// game is the same game, goes the same way tick for tick, and ends with the same short ladder.
#[test]
fn a_ladder_stopped_part_way_survives_save_and_reload() {
    let mut sim = colony_over(room_over_cavern_at(1));
    order_the_ladder(&mut sim);
    while !sim.world().is_ladder(at(5)) {
        assert!(sim.tick_count() < 1000, "the top level is never carved");
        sim.tick();
    }
    let mut twin = Sim::load_json(&sim.save_json()).expect("loads");
    assert_eq!(twin, sim);
    let mut stopped = false;
    for _ in 0..1500 {
        let report = sim.tick();
        assert_eq!(twin.tick(), report, "tick {}", sim.tick_count());
        if !stopped && !ends(&report.events).is_empty() {
            stopped = true;
            let loaded = Sim::load_json(&sim.save_json()).expect("loads after the stop");
            assert_eq!(loaded, sim);
            assert_eq!(loaded.save_json(), sim.save_json());
            assert!(loaded.tasks().is_empty());
        }
    }
    assert!(stopped, "the ladder stopped");
    assert_eq!(twin, sim);
    assert_eq!(sim.ladder_at(at(5)), Some(vec![at(4), at(5)]));
}
