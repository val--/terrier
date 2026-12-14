//! The hidden underground: what the colony knows, cavern discovery, planning on the known world
//! only, generated caverns, and the known blocks in saves.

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
    let last = reports.last().unwrap();
    for p in POCKET {
        assert!(sim.known().contains(p));
        assert!(sim.world().is_air(p), "the pocket shows as it is");
        assert!(last.revealed.contains(&p), "reported for the view");
        assert!(last.changed_chunks.contains(&World::chunk_of(p)));
    }
    // Its walls are known too (they were rock in the colony's eyes already: not reported).
    assert!(sim.known().contains(Pos::new(10, 3, 2)));
    assert!(!last.revealed.contains(&Pos::new(10, 4, 2)));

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
    for seed in [42, 1, 7, 1234] {
        let truth = generate(seed, DEFAULT_SIZE).world;
        let sim = Sim::new(seed);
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
