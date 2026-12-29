//! The hidden underground: what the colony knows, cavern discovery, planning on the known world
//! only, orders checked again when their first swing finds a cavern, generated caverns, and the
//! known blocks in saves.

use std::collections::BTreeSet;

use terrier_sim::worldgen::{DEFAULT_SIZE, generate};
use terrier_sim::*;

/// 16 x 10 x 6, rock up to y = 5 (dwarves stand at y = 6), with a sealed pocket of two open
/// blocks at (8, 4, 2) and (9, 4, 2): two blocks under the surface, one block of roof.
fn pocket_world() -> World {
    let mut w = World::new(Pos::new(16, 10, 6));
    for y in 0..6 {
        for z in 0..6 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w.set(POCKET[0], BlockKind::Air);
    w.set(POCKET[1], BlockKind::Air);
    w
}

const POCKET: [Pos; 2] = [Pos::new(8, 4, 2), Pos::new(9, 4, 2)];
const DWARF: Pos = Pos::new(2, 6, 2);

fn run_until_done(sim: &mut Sim, order: OrderId) -> Vec<TickReport> {
    let mut reports = Vec::new();
    for _ in 0..2000 {
        let r = sim.tick();
        let done = r.events.iter().any(|e| {
            matches!(e, Event::OrderCompleted { order: o, .. } | Event::OrderFailed { order: o, .. } if *o == order)
        });
        reports.push(r);
        if done {
            return reports;
        }
    }
    panic!("order {order:?} never finished");
}

#[test]
fn at_start_the_open_ground_and_the_blocks_around_it_are_known_and_the_rest_is_rock() {
    let sim = Sim::with_world(1, pocket_world(), &[DWARF]);
    let known = sim.known();
    // The sky, the surface floor (one block under the open ground), nothing deeper.
    assert!(known.contains(Pos::new(5, 9, 3)));
    assert!(
        known.contains(Pos::new(8, 5, 2)),
        "the block under open ground"
    );
    assert!(!known.contains(Pos::new(8, 3, 2)), "two blocks down");
    for p in POCKET {
        assert!(!known.contains(p), "the sealed pocket is unknown");
        assert_eq!(
            sim.world().block(p),
            Block::cube(BlockKind::Rock),
            "and looks like rock"
        );
    }
    assert_eq!(
        known.count(),
        16 * 6 * 5,
        "the 4 air layers and the surface layer"
    );
}

#[test]
fn a_dig_into_a_cavern_reveals_it_at_once_with_its_cause_and_tasks_reevaluate() {
    let mut sim = Sim::with_world(1, pocket_world(), &[DWARF]);
    // Before the discovery the pocket is rock to the planner: its far wall cannot be reached
    // (its only work spot, the pocket's end, is unknown) and no path or region enters it.
    let far_wall = Pos::new(10, 4, 2);
    assert_eq!(sim.check_dig(far_wall), Err(DigError::Unreachable));
    assert!(!sim.reaches()[0].contains(POCKET[0]));
    assert_eq!(path::find_path(sim.world(), DWARF, &POCKET), None);

    // A one-deep hole beside the pocket's roof: (7, 5, 2) touches (8, 4, 2) on a diagonal.
    let hole = Pos::new(7, 5, 2);
    let order = sim.order_dig(hole).unwrap();
    let reports = run_until_done(&mut sim, order);
    let found: Vec<Event> = reports
        .iter()
        .flat_map(|r| r.events.iter().copied())
        .filter(|e| matches!(e, Event::CavernFound { .. }))
        .collect();
    assert_eq!(
        found,
        [Event::CavernFound {
            at: POCKET[0],
            blocks: 2,
            dwarf: DwarfId(0),
            order,
        }]
    );
    // Found at the first swing, before the hole is dug: the swing looks around the block.
    let first_swing = reports
        .iter()
        .find(|r| r.events.iter().any(|e| matches!(e, Event::DigHit { .. })))
        .unwrap();
    assert!(first_swing.events.contains(&found[0]));
    assert!(matches!(
        first_swing.events[..],
        [Event::CavernFound { .. }, Event::DigHit { hit: 1, .. }]
    ));
    for p in POCKET {
        assert!(sim.known().contains(p));
        assert!(sim.world().is_air(p), "the pocket shows as it is");
        assert!(first_swing.revealed.contains(&p), "reported for the view");
        assert!(first_swing.changed_chunks.contains(&World::chunk_of(p)));
    }
    // Its walls are known too (they were rock in the colony's eyes already: not reported).
    assert!(sim.known().contains(Pos::new(10, 3, 2)));
    assert!(!first_swing.revealed.contains(&Pos::new(10, 4, 2)));
    assert!(sim.world().is_air(hole), "and the dig went on");

    // Tasks see the pocket now. Open its roof, and its far wall is reached through it.
    let roof = sim.order_dig(POCKET[0].up()).unwrap();
    run_until_done(&mut sim, roof);
    assert!(sim.reaches()[0].contains(POCKET[1]));
    let order = sim.order_dig(far_wall).unwrap();
    let reports = run_until_done(&mut sim, order);
    assert!(
        reports
            .last()
            .unwrap()
            .events
            .iter()
            .any(|e| matches!(e, Event::OrderCompleted { order: o, .. } if *o == order))
    );
    assert!(sim.world().is_air(far_wall));
}

#[test]
fn generated_caverns_are_unknown_at_start_and_sealed_from_the_surface() {
    let larger = Pos::new(128, DEFAULT_SIZE.y, 96);
    for (seed, size) in [42, 1, 7, 1234]
        .map(|s| (s, DEFAULT_SIZE))
        .into_iter()
        .chain([(42, larger)])
    {
        let truth = generate(seed, size, true).world;
        let sim = Sim::with_size(seed, size, START_DWARVES, true);
        let s = truth.size();
        // Generation makes no overhangs: open blocks under a column's surface are caverns.
        let mut caverns = BTreeSet::new();
        for z in 0..s.z {
            for x in 0..s.x {
                let top = truth.surface_level(x, z).unwrap();
                caverns.extend(
                    (0..top)
                        .map(|y| Pos::new(x, y, z))
                        .filter(|&p| truth.is_air(p)),
                );
            }
        }
        assert!(
            caverns.len() > 50,
            "seed {seed}: {} cavern blocks",
            caverns.len()
        );
        for &p in &caverns {
            assert!(
                !sim.known().contains(p),
                "seed {seed}: {p:?} known at start"
            );
            assert!(
                sim.world().is_full(p),
                "seed {seed}: {p:?} not shown as rock"
            );
            // Not next to open ground: no walk, climb or look leads in.
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let q = p.offset(dx, dy, dz);
                        assert!(
                            truth.is_full(q) || caverns.contains(&q),
                            "seed {seed}: {p:?} touches open ground at {q:?}"
                        );
                    }
                }
            }
        }
        let path = path::Reach::new(&truth, &[sim.dwarves()[0].pos]);
        assert!(caverns.iter().all(|&p| !path.contains(p)));
    }
}

#[test]
fn saves_keep_what_the_colony_knows() {
    let mut sim = Sim::with_world(1, pocket_world(), &[DWARF]);
    let order = sim.order_dig(Pos::new(7, 5, 2)).unwrap();
    run_until_done(&mut sim, order);
    assert!(sim.known().contains(POCKET[1]));

    let json = sim.save_json();
    let loaded = Sim::load_json(&json).unwrap();
    assert_eq!(
        loaded, sim,
        "the known blocks and the world as known, rebuilt"
    );
    assert_eq!(loaded.known(), sim.known());
    assert_eq!(loaded.save_json(), json);

    // A bitset of the wrong length is refused.
    let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
    bad["sim"]["known"]["bits"].as_array_mut().unwrap().pop();
    assert!(matches!(
        Sim::load_json(&bad.to_string()),
        Err(LoadError::Inconsistent(_))
    ));
}

/// 16 x 10 x 16, rock up to y = 5 (dwarves stand at y = 6), a plateau two blocks high (y = 6
/// and 7) from x = 11 on, and open blocks at `caverns`, all two blocks or more from open ground:
/// unknown at the start, and rock to the planner.
fn hidden_world(caverns: &[Pos]) -> World {
    let mut w = World::new(Pos::new(16, 10, 16));
    for y in 0..8 {
        for z in 0..16 {
            for x in 0..16 {
                if y < 6 || x >= 11 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
    }
    for &p in caverns {
        w.set(p, BlockKind::Air);
    }
    w
}

/// Every block of the box from `a` to `b`, both included.
fn cuboid(a: Pos, b: Pos) -> Vec<Pos> {
    (a.y..=b.y)
        .flat_map(|y| (a.z..=b.z).flat_map(move |z| (a.x..=b.x).map(move |x| Pos::new(x, y, z))))
        .collect()
}

const ON_FLAT: Pos = Pos::new(4, 6, 8);

/// Ticks until the task list is empty, at most 1000.
fn run_tasks(sim: &mut Sim) -> Vec<TickReport> {
    let mut reports = Vec::new();
    while !sim.tasks().is_empty() {
        assert!(reports.len() < 1000, "tasks not done after 1000 ticks");
        reports.push(sim.tick());
    }
    reports
}

fn all_events(reports: &[TickReport]) -> Vec<Event> {
    reports
        .iter()
        .flat_map(|r| r.events.iter().copied())
        .collect()
}

/// The first report with a `CavernFound` or a `DigHit`: the order's first swing.
fn first_swing(reports: &[TickReport]) -> &TickReport {
    reports
        .iter()
        .find(|r| {
            (r.events.iter()).any(|e| matches!(e, Event::CavernFound { .. } | Event::DigHit { .. }))
        })
        .expect("a swing")
}

#[test]
fn a_ramp_down_over_a_hidden_cavern_fails_at_its_first_swing_with_the_cavern_found() {
    let cavern = cuboid(Pos::new(5, 3, 8), Pos::new(6, 4, 8));
    let mut sim = Sim::with_world(1, hidden_world(&cavern), &[ON_FLAT]);
    // The floor block beside the dwarf, rising towards him: two levels under his cell, the
    // block it would rest on is unknown, so rock to the order's check.
    let target = Pos::new(5, 5, 8);
    assert!(!sim.known().contains(target.down()));
    let order = sim.order(target, OrderKind::RampDown(Dir::MinusX)).unwrap();
    let reports = run_tasks(&mut sim);
    let swing = first_swing(&reports);
    assert_eq!(
        swing.events,
        [
            Event::CavernFound {
                at: target.down(),
                blocks: 4,
                dwarf: DwarfId(0),
                order,
            },
            Event::OrderFailed {
                order,
                target,
                reason: DigError::CavernBelow,
            },
        ]
    );
    assert_eq!(
        DigError::CavernBelow.to_string(),
        "nothing solid under it: a cavern below"
    );
    // No hit, no block changed: the block is as it was, the cavern shows.
    assert!(reports.iter().all(|r| r.changed_blocks.is_empty()));
    assert_eq!(sim.world().block(target), Block::cube(BlockKind::Rock));
    assert!(cavern.iter().all(|&p| sim.world().is_air(p)));
    assert!(sim.dwarves()[0].job_target().is_none());
    // Known now, the same order is refused when given.
    assert_eq!(
        sim.order(target, OrderKind::RampDown(Dir::MinusX)),
        Err(DigError::NoSupport)
    );
}

#[test]
fn a_ramp_up_over_a_hidden_cavern_is_carved_and_finds_it_at_its_first_swing() {
    // The ramp's block is at the dwarf's foot level, so the block it rests on is beside his
    // floor: always known when ordered, never a cavern. The cavern lies under that block and
    // under the ramp's far end, which the first swing (at the headroom) shows.
    let mut cavern = cuboid(Pos::new(11, 3, 8), Pos::new(12, 4, 8));
    cavern.push(Pos::new(12, 5, 8));
    let mut sim = Sim::with_world(1, hidden_world(&cavern), &[Pos::new(10, 6, 8)]);
    let target = Pos::new(11, 6, 8);
    assert!(sim.known().contains(target.down()));
    assert!(cavern.iter().all(|&p| !sim.known().contains(p)));
    let order = sim.order(target, OrderKind::RampUp(Dir::PlusX)).unwrap();
    let reports = run_tasks(&mut sim);
    let swing = first_swing(&reports);
    assert!(matches!(
        swing.events[..],
        [
            Event::CavernFound { blocks: 5, .. },
            Event::DigHit { hit: 1, target: t, .. }
        ] if t == target.up()
    ));
    assert!(all_events(&reports).contains(&Event::OrderCompleted {
        order,
        dwarf: DwarfId(0),
        target
    }));
    assert_eq!(
        sim.world().block(target),
        Block::ramp(BlockKind::Rock, Dir::PlusX)
    );
    assert!(cavern.iter().all(|&p| sim.world().is_air(p)));
}

#[test]
fn a_dig_down_into_a_hidden_cavern_opens_it_when_that_traps_nobody() {
    let cavern = cuboid(Pos::new(5, 3, 8), Pos::new(6, 4, 8));
    let mut sim = Sim::with_world(1, hidden_world(&cavern), &[ON_FLAT]);
    let target = Pos::new(5, 5, 8);
    let order = sim.order(target, OrderKind::DigDown).unwrap();
    let reports = run_tasks(&mut sim);
    let swing = first_swing(&reports);
    assert!(matches!(
        swing.events[..],
        [
            Event::CavernFound { blocks: 4, .. },
            Event::DigHit { hit: 1, .. }
        ]
    ));
    assert!(all_events(&reports).contains(&Event::OrderCompleted {
        order,
        dwarf: DwarfId(0),
        target
    }));
    assert!(sim.world().is_air(target), "a hole into the cavern");
}

#[test]
fn a_dig_down_that_would_open_a_trap_over_a_hidden_cavern_fails_at_its_first_swing() {
    // A wall two blocks high across the world at x = 8, but for a gap at z = 8. Dug down, the
    // gap's floor would still let the dwarf through (down a block and up again) if rock were
    // under it, as it looks; it is a cavern, so the hole would cut the world in two.
    let cavern = cuboid(Pos::new(8, 3, 8), Pos::new(9, 4, 8));
    let mut w = hidden_world(&cavern);
    for z in (0..16).filter(|&z| z != 8) {
        w.set(Pos::new(8, 6, z), BlockKind::Rock);
        w.set(Pos::new(8, 7, z), BlockKind::Rock);
    }
    let mut sim = Sim::with_world(1, w, &[ON_FLAT]);
    let target = Pos::new(8, 5, 8);
    let order = sim.order(target, OrderKind::DigDown).unwrap();
    let reports = run_tasks(&mut sim);
    assert!(matches!(
        first_swing(&reports).events[..],
        [
            Event::CavernFound { blocks: 4, .. },
            Event::OrderFailed { order: o, reason: DigError::WouldTrap, .. }
        ] if o == order
    ));
    assert!(reports.iter().all(|r| r.changed_blocks.is_empty()));
    assert_eq!(sim.world().block(target), Block::cube(BlockKind::Rock));
}

#[test]
fn a_dig_next_to_a_hidden_cavern_finds_it_at_its_first_swing_and_opens_into_it() {
    // Into the plateau's side at foot level; the cavern is behind the block.
    let cavern = cuboid(Pos::new(12, 6, 7), Pos::new(13, 6, 9));
    let mut sim = Sim::with_world(1, hidden_world(&cavern), &[ON_FLAT]);
    let target = Pos::new(11, 6, 8);
    let order = sim.order_dig(target).unwrap();
    let reports = run_tasks(&mut sim);
    assert!(matches!(
        first_swing(&reports).events[..],
        [
            Event::CavernFound { at, blocks: 6, .. },
            Event::DigHit { hit: 1, .. }
        ] if at == Pos::new(12, 6, 7)
    ));
    assert!(all_events(&reports).contains(&Event::OrderCompleted {
        order,
        dwarf: DwarfId(0),
        target
    }));
    assert!(sim.reaches()[0].contains(Pos::new(13, 6, 9)), "walked into");
}

#[test]
fn a_save_after_an_order_failed_over_a_cavern_loads_back_the_same() {
    let cavern = cuboid(Pos::new(5, 3, 8), Pos::new(6, 4, 8));
    let mut sim = Sim::with_world(1, hidden_world(&cavern), &[ON_FLAT]);
    let target = Pos::new(5, 5, 8);
    sim.order(target, OrderKind::RampDown(Dir::MinusX)).unwrap();
    let failed = all_events(&run_tasks(&mut sim));
    assert!(failed.iter().any(|e| matches!(
        e,
        Event::OrderFailed {
            reason: DigError::CavernBelow,
            ..
        }
    )));

    let json = sim.save_json();
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert!(cavern.iter().all(|&p| loaded.known().contains(p)));
    assert_eq!(loaded.save_json(), json);
    // Both go on the same, and a dig down there now opens the known cavern.
    for s in [&mut sim, &mut loaded] {
        s.order(target, OrderKind::DigDown).unwrap();
    }
    assert_eq!(run_tasks(&mut sim), run_tasks(&mut loaded));
    assert_eq!(loaded, sim);
    assert!(sim.world().is_air(target));
}

/// Every order of every kind the planner accepts on and around hidden caverns, each in a new
/// game, done by one dwarf: none panics (a ramp left on nothing, a ramp's support dug away),
/// one that fails does so for a cavern found and before its first hit, and the world saved
/// after it is consistent. With the unknown judged as rock when ordered, some of these orders
/// are wrong about the world; each is checked again once its first swing has shown what is
/// around it.
#[test]
fn no_order_accepted_on_the_known_world_breaks_the_real_one() {
    let mut caverns = cuboid(Pos::new(4, 3, 6), Pos::new(6, 4, 10));
    caverns.extend(cuboid(Pos::new(8, 3, 8), Pos::new(9, 4, 8)));
    caverns.extend(cuboid(Pos::new(11, 3, 3), Pos::new(12, 4, 5)));
    caverns.extend(cuboid(Pos::new(12, 5, 4), Pos::new(12, 5, 5)));
    caverns.extend(cuboid(Pos::new(12, 6, 10), Pos::new(13, 6, 12)));
    let mut world = hidden_world(&caverns);
    for z in (0..16).filter(|&z| z != 8) {
        world.set(Pos::new(8, 6, z), BlockKind::Rock);
        world.set(Pos::new(8, 7, z), BlockKind::Rock);
    }
    let kinds = [OrderKind::Dig, OrderKind::DigDown]
        .into_iter()
        .chain(Dir::ALL.map(OrderKind::RampUp))
        .chain(Dir::ALL.map(OrderKind::RampDown));
    let kinds: Vec<OrderKind> = kinds.collect();
    let fresh = Sim::with_world(1, world, &[ON_FLAT]);
    let reaches = fresh.reaches();
    let (mut given, mut found, mut done_after_found) = (0, 0, 0);
    let mut failed = Vec::new();
    for target in cuboid(Pos::new(2, 4, 2), Pos::new(14, 7, 13)) {
        for &kind in &kinds {
            if fresh.check_order_with(target, kind, &reaches).is_err() {
                continue;
            }
            let mut sim = fresh.clone();
            let order = sim.order(target, kind).unwrap();
            given += 1;
            let events = all_events(&run_tasks(&mut sim));
            let cavern = events
                .iter()
                .any(|e| matches!(e, Event::CavernFound { .. }));
            found += usize::from(cavern);
            match events.last() {
                Some(Event::OrderCompleted { order: o, .. }) if *o == order => {
                    done_after_found += usize::from(cavern);
                }
                Some(&Event::OrderFailed {
                    order: o, reason, ..
                }) if o == order => {
                    assert!(cavern, "{kind:?} at {target:?} failed with no cavern found");
                    assert!(
                        !events.iter().any(|e| matches!(e, Event::DigHit { .. })),
                        "{kind:?} at {target:?} failed after a hit"
                    );
                    failed.push(reason);
                }
                last => panic!("{kind:?} at {target:?} ended with {last:?}"),
            }
            let loaded = Sim::load_json(&sim.save_json()).expect("a consistent world");
            assert_eq!(loaded, sim);
        }
    }
    assert!(given > 100, "{given} orders");
    assert!(done_after_found > 0 && found > done_after_found);
    assert!(failed.contains(&DigError::CavernBelow), "{failed:?}");
    assert!(failed.contains(&DigError::WouldTrap), "{failed:?}");
}

// --- worlds without caverns (the game's default) ------------------------------

/// A larger world than the default one, not square (`--world=128x96`).
const LARGER: Pos = Pos::new(128, DEFAULT_SIZE.y, 96);

/// A new game as it starts by default (`Sim::new`): no open space under the surface, and the
/// colony knows the whole world from the start, which is the true world. Digging finds nothing.
#[test]
fn a_default_new_world_hides_nothing_and_the_colony_knows_it_all() {
    assert_eq!(
        Sim::new(42),
        Sim::with_dwarves(42, START_DWARVES, false),
        "the default"
    );
    for (seed, size) in [(42, DEFAULT_SIZE), (7, DEFAULT_SIZE), (42, LARGER)] {
        let truth = generate(seed, size, false).world;
        let mut sim = Sim::with_size(seed, size, START_DWARVES, false);
        for z in 0..size.z {
            for x in 0..size.x {
                let top = truth.surface_level(x, z).unwrap();
                assert!(
                    (0..top).all(|y| !truth.is_air(Pos::new(x, y, z))),
                    "seed {seed}: open space under ({x}, {z})"
                );
            }
        }
        assert!(sim.known().is_complete(), "seed {seed}: all known");
        assert_eq!(sim.world(), &truth, "seed {seed}: the world as known");
        // A dig down by the dwarves: nothing new is seen.
        let at = sim.dwarves()[0].pos.down();
        let order = sim.order(at, OrderKind::DigDown).unwrap();
        for report in run_until_done(&mut sim, order) {
            assert!(
                report.revealed.is_empty(),
                "seed {seed}: {:?}",
                report.revealed
            );
            assert!(
                !(report.events.iter()).any(|e| matches!(e, Event::CavernFound { .. })),
                "seed {seed}"
            );
        }
        assert!(sim.known().is_complete());
    }
}

/// The caverns are carved last, from their own random stream: without them a seed gives the
/// same surface, strata, ramps, props and spawn; only the caverns' blocks, all under the surface,
/// are solid instead of open.
#[test]
fn caverns_change_nothing_but_the_caverns() {
    for (seed, size) in [
        (42, DEFAULT_SIZE),
        (1, DEFAULT_SIZE),
        (1234, DEFAULT_SIZE),
        (42, LARGER),
    ] {
        let (on, off) = (generate(seed, size, true), generate(seed, size, false));
        assert_eq!(on.spawn, off.spawn);
        assert_eq!(on.world.objects(), off.world.objects());
        let mut carved = 0;
        for y in 0..size.y {
            for z in 0..size.z {
                for x in 0..size.x {
                    let p = Pos::new(x, y, z);
                    if on.world.block(p) != off.world.block(p) {
                        assert!(
                            on.world.is_air(p) && off.world.is_full(p),
                            "seed {seed}: {p:?}"
                        );
                        assert!(
                            y < on.world.surface_level(x, z).unwrap(),
                            "seed {seed}: {p:?}"
                        );
                        carved += 1;
                    }
                }
            }
        }
        assert!(carved > 50, "seed {seed}: {carved} cavern blocks");
    }
}

/// FNV-1a, a hash that stays the same from one Rust release to the next.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A game with caverns, played a little: its save is the text the game wrote before caverns
/// were a setting (its hash, recorded at 41c6ef4, the commit before, and again when the starting food came in rows:
/// only where it lies changed), and it loads as it was, its
/// caverns still unknown.
#[test]
fn a_save_from_before_caverns_were_a_setting_loads_as_it_was() {
    let mut sim = Sim::with_dwarves(42, 3, true);
    let order = sim
        .order(sim.dwarves()[0].pos.down(), OrderKind::DigDown)
        .unwrap();
    run_until_done(&mut sim, order);
    let json = sim.save_json();
    assert_eq!(
        fnv(json
            .replacen("\"format\":16", "\"format\":11", 1)
            .as_bytes()),
        SAVE_AT_41C6EF4,
        "the save as 41c6ef4 wrote it"
    );
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert!(!loaded.known().is_complete(), "the caverns unknown");
    for _ in 0..300 {
        assert_eq!(loaded.tick(), sim.tick());
    }
}

/// `a_save_from_before_caverns_were_a_setting_loads_as_it_was`'s save: as 41c6ef4 wrote it, but for
/// chats always face to face since (with that switched off, 41c6ef4's own came out), and its format
/// number, 11.
const SAVE_AT_41C6EF4: u64 = 0x5b12_a6d4_f5c0_8d8a;

/// A game without caverns saves the whole world known and loads so, and plays on the same.
#[test]
fn a_game_without_caverns_saves_and_loads_knowing_it_all() {
    let mut sim = Sim::with_dwarves(42, 3, false);
    let order = sim
        .order(sim.dwarves()[0].pos.down(), OrderKind::DigDown)
        .unwrap();
    run_until_done(&mut sim, order);
    let json = sim.save_json();
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert!(loaded.known().is_complete());
    for _ in 0..300 {
        assert_eq!(loaded.tick(), sim.tick());
    }
    assert_eq!(loaded.save_json(), sim.save_json());
}

/// Everything known is every block of the world, as marking them one by one gives, whatever the
/// world's volume (27 blocks: part of one word).
#[test]
fn knowing_it_all_is_knowing_each_block() {
    for size in [Pos::new(3, 3, 3), Pos::new(8, 4, 8), DEFAULT_SIZE] {
        let mut each = Known::new(size);
        for y in 0..size.y {
            for z in 0..size.z {
                for x in 0..size.x {
                    assert!(!each.is_complete());
                    each.insert(Pos::new(x, y, z));
                }
            }
        }
        assert_eq!(Known::all(size), each, "{size:?}");
        assert!(each.is_complete());
        assert_eq!(each.count() as i32, size.x * size.y * size.z);
    }
}
