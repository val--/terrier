mod common;

use common::rock_world;
use terrier_sim::path::find_path;
use terrier_sim::worldgen::{DEFAULT_SIZE, generate};
use terrier_sim::*;

/// 16 x 8 x 16, rock up to y = 2, so dwarves stand at y = 3.
fn flat_world() -> World {
    rock_world(Pos::new(16, 8, 16), 2)
}

fn flat_sim() -> Sim {
    Sim::with_world(7, flat_world(), &[Pos::new(2, 3, 2)])
}

fn run(sim: &mut Sim, ticks: u32) -> Vec<TickReport> {
    (0..ticks).map(|_| sim.tick()).collect()
}

fn events(reports: &[TickReport]) -> Vec<(u64, Event)> {
    reports
        .iter()
        .flat_map(|r| r.events.iter().map(move |e| (r.tick, *e)))
        .collect()
}

// --- world queries ------------------------------------------------------------

#[test]
fn surface_level_is_above_the_highest_block_of_the_column() {
    let mut w = flat_world();
    assert_eq!(w.surface_level(5, 5), Some(3));
    w.set(Pos::new(5, 5, 5), BlockKind::Dirt); // a block floating over a gap
    assert_eq!(w.surface_level(5, 5), Some(6));
    w.set_ramp(Pos::new(6, 3, 5), BlockKind::Rock, Dir::PlusX);
    assert_eq!(w.surface_level(6, 5), Some(4), "a ramp counts");
    for y in 0..3 {
        w.set(Pos::new(7, y, 7), BlockKind::Air);
    }
    assert_eq!(w.surface_level(7, 7), Some(0), "an empty column");
    assert_eq!(w.surface_level(-1, 0), None);
    assert_eq!(w.surface_level(0, 16), None);
}

// --- generation ---------------------------------------------------------------

#[test]
fn generation_is_deterministic_per_seed() {
    let a = generate(42, DEFAULT_SIZE, true);
    let b = generate(42, DEFAULT_SIZE, true);
    let c = generate(43, DEFAULT_SIZE, true);
    assert_eq!(a.world, b.world);
    assert_eq!(a.spawn, b.spawn);
    assert_ne!(a.world, c.world);
}

/// A world larger than the default one (`--world=128x96`), not square.
const LARGER: Pos = Pos::new(128, DEFAULT_SIZE.y, 96);

#[test]
fn generated_mountainside_has_every_block_kind_a_cliff_and_props() {
    for size in [DEFAULT_SIZE, LARGER] {
        generated_mountainside(size);
    }
}

fn generated_mountainside(size: Pos) {
    let g = generate(42, size, true);
    let w = &g.world;
    let s = w.size();
    let mut counts = [0usize; 4];
    let mut heights = vec![vec![0; s.z as usize]; s.x as usize];
    for y in 0..s.y {
        for z in 0..s.z {
            for x in 0..s.x {
                let k = w.get(Pos::new(x, y, z));
                counts[k as usize] += 1;
                if k.is_solid() {
                    heights[x as usize][z as usize] = y + 1;
                }
            }
        }
    }
    assert!(counts.iter().all(|&c| c > 0), "block counts {counts:?}");
    let max_step = (0..s.z as usize)
        .flat_map(|z| (1..s.x as usize).map(move |x| (x, z)))
        .map(|(x, z)| (heights[x][z] - heights[x - 1][z]).abs())
        .max()
        .unwrap();
    assert!(
        max_step >= 4,
        "expected a cliff, biggest step is {max_step}"
    );
    let top = heights.iter().flatten().max().unwrap();
    assert!(*top < s.y, "terrain leaves air on top");
    // Caverns as many per area on any size: under 22 % of the columns on the default world.
    let hollow = (0..s.z)
        .flat_map(|z| (0..s.x).map(move |x| (x, z)))
        .filter(|&(x, z)| (0..heights[x as usize][z as usize]).any(|y| w.is_air(Pos::new(x, y, z))))
        .count();
    assert!(
        hollow * 100 >= (s.x * s.z) as usize * 15,
        "{size:?}: caverns under {hollow} columns"
    );

    let objs = w.objects();
    assert!(objs.iter().any(|o| o.kind == ObjectKind::Tree));
    assert!(objs.iter().any(|o| o.kind == ObjectKind::Boulder));
    for o in objs {
        assert!(w.is_floor(o.pos), "{o:?} not resting on ground");
    }
    assert!(w.is_standable(g.spawn));
}

/// On a larger world the dwarves start as on the default one: on the meadow, west of the cliff,
/// all on ground the first one can walk to, which reaches as far across the meadow:
/// 811 of its 960 columns on the default world (trees and boulders stand on some).
#[test]
fn a_larger_world_starts_like_the_default_one() {
    for size in [DEFAULT_SIZE, LARGER] {
        let sim = Sim::with_size(42, size, 50, true);
        let reaches = sim.reaches();
        assert_eq!(reaches.len(), 1, "{size:?}: the dwarves start apart");
        let first = sim.dwarves()[0].pos;
        assert!(first.x < size.x / 2 && first.y < 10, "{size:?}: {first:?}");
        // The meadow's top: every column west of the cliff's leftmost point.
        let meadow = (0..size.z)
            .flat_map(|z| (0..size.x / 2 - 4).map(move |x| (x, z)))
            .filter(|&(x, z)| {
                let p = Pos::new(x, sim.world().surface_level(x, z).unwrap(), z);
                reaches[0].contains(p)
            })
            .count();
        let columns = (size.x / 2 - 4) * size.z;
        assert!(
            meadow * 4 >= columns as usize * 3,
            "{size:?}: {meadow} of {columns} meadow columns reached"
        );
    }
}

// --- trees --------------------------------------------------------------------

/// A tree's height comes from its cell alone (`tree_height`), 3 or 4 levels, both on a world.
/// Its trunk fills its cell and the cells above it to its top, one cell wide; its crown the
/// cells around the trunk on its top `CROWN_LEVELS` levels where the world is air. Above its
/// base a trunk cell is open air over open air: no dwarf can stand there, so a trunk blocks
/// walking on every level it fills with no rule of its own. A felled tree takes both with it.
#[test]
fn a_tree_fills_its_trunk_cells_and_crowns_the_cells_around_its_top() {
    for size in [DEFAULT_SIZE, LARGER] {
        let w = generate(42, size, true).world;
        let trees: Vec<Pos> = (w.objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .map(|o| o.pos)
            .collect();
        let heights: std::collections::BTreeSet<i32> =
            trees.iter().map(|&t| tree_height(t)).collect();
        assert_eq!(heights, TREE_HEIGHTS.into_iter().collect(), "{size:?}");
        let mut crowns = 0;
        for &t in &trees {
            let top = t.y + tree_height(t) - 1;
            for y in t.y..=top {
                let p = Pos::new(t.x, y, t.z);
                assert_eq!(w.trunk_at(p), Some(t), "{p:?}");
                assert!(!w.is_standable(p), "{p:?}: a dwarf could stand in a trunk");
                if y > t.y {
                    assert!(w.is_air(p) && w.is_air(p.down()), "{p:?}");
                }
            }
            assert_eq!(w.trunk_at(Pos::new(t.x, top + 1, t.z)), None);
            for (dx, dz) in terrier_sim::world::HORIZONTAL {
                assert_eq!(w.trunk_at(t.offset(dx, 1, dz)), None, "one cell wide");
            }
            for c in w.crown(t) {
                assert!(w.is_air(c) && (c.x, c.z) != (t.x, t.z), "{c:?}");
                assert!((c.x - t.x).abs() <= 1 && (c.z - t.z).abs() <= 1, "{c:?}");
                assert!(c.y > top - CROWN_LEVELS && c.y <= top, "{c:?}");
                crowns += 1;
            }
            let around_top = (-1..=1)
                .flat_map(|dz| (-1..=1).map(move |dx| t.offset(dx, top - t.y, dz)))
                .filter(|&c| c != Pos::new(t.x, top, t.z) && w.in_bounds(c) && w.is_air(c));
            assert!(around_top.into_iter().all(|c| w.crown(t).any(|k| k == c)));
        }
        assert!(crowns > 8 * trees.len(), "{size:?}: most crowns are whole");
        let mut felled = w.clone();
        felled.remove_object(trees[0]);
        for y in 0..size.y {
            assert_eq!(felled.trunk_at(Pos::new(trees[0].x, y, trees[0].z)), None);
        }
        assert_eq!(felled.crown(trees[0]).count(), 0);
    }
}

/// The trees never shut the dwarves in at the start: no trunk on a cell a dwarf starts on, and
/// every cell within `START_AREA` columns of the first dwarf that the dwarves could walk to with
/// no tree at all, they walk to with the trees (the trees' own cells aside). Generation keeps
/// trees off the 5 by 5 cells around the spawn and off the cells next to another tree, a boulder
/// or a ramp's ends, and a trunk is one cell wide, as a tree was before it grew taller: no rule
/// of its own is needed, and none is removed (`generate`, unchanged).
fn trees_leave_the_start_open(side: i32, seeds: std::ops::Range<u64>) {
    const START_AREA: i32 = 12;
    let size = Pos::new(side, DEFAULT_SIZE.y, side);
    for seed in seeds {
        let sim = Sim::with_size(seed, size, 50, true);
        let w = sim.world();
        let starts: Vec<Pos> = sim.dwarves().iter().map(|d| d.pos).collect();
        let trees: Vec<Pos> = (w.objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .map(|o| o.pos)
            .collect();
        for s in &starts {
            assert_eq!(
                w.trunk_at(*s),
                None,
                "{side}, seed {seed}: a trunk on {s:?}"
            );
        }
        let with = terrier_sim::path::Reach::new(w, &starts);
        let mut bare = w.clone();
        for &t in &trees {
            bare.remove_object(t);
        }
        let first = starts[0];
        let shut: Vec<Pos> = terrier_sim::path::Reach::new(&bare, &starts)
            .cells()
            .filter(|c| (c.x - first.x).abs() <= START_AREA && (c.z - first.z).abs() <= START_AREA)
            .filter(|c| !trees.contains(c) && !with.contains(*c))
            .collect();
        assert!(
            shut.is_empty(),
            "{side}, seed {seed}: trees shut off {shut:?}"
        );
    }
}

#[test]
fn trees_never_shut_the_dwarves_in_at_the_start() {
    trees_leave_the_start_open(48, 0..40);
    trees_leave_the_start_open(128, 0..6);
}

#[test]
#[ignore = "long: more seeds"]
fn trees_never_shut_the_dwarves_in_at_the_start_long() {
    trees_leave_the_start_open(48, 0..400);
    trees_leave_the_start_open(128, 0..100);
}

// --- pathfinding --------------------------------------------------------------

#[test]
fn path_on_flat_ground_is_manhattan() {
    let w = flat_world();
    let path = find_path(&w, Pos::new(2, 3, 2), &[Pos::new(7, 3, 5)]).unwrap();
    assert_eq!(path.len(), 8);
    assert_eq!(*path.last().unwrap(), Pos::new(7, 3, 5));
    assert_eq!(
        find_path(&w, Pos::new(2, 3, 2), &[Pos::new(2, 3, 2)]),
        Some(vec![])
    );
}

#[test]
fn path_steps_up_and_down_one_block_only() {
    let mut w = flat_world();
    // A one-block step at x = 5 (walkable) and a two-block wall at z = 10 row.
    for z in 0..16 {
        w.set(Pos::new(5, 3, z), BlockKind::Rock);
    }
    let up = find_path(&w, Pos::new(4, 3, 0), &[Pos::new(5, 4, 0)]).unwrap();
    assert_eq!(up, vec![Pos::new(5, 4, 0)]);
    let down = find_path(&w, Pos::new(5, 4, 0), &[Pos::new(6, 3, 0)]).unwrap();
    assert_eq!(down, vec![Pos::new(6, 3, 0)]);

    // Two blocks high everywhere along x = 5: impassable.
    for z in 0..16 {
        w.set(Pos::new(5, 4, z), BlockKind::Rock);
    }
    assert_eq!(find_path(&w, Pos::new(4, 3, 0), &[Pos::new(6, 3, 0)]), None);
}

#[test]
fn climbing_needs_headroom_and_objects_block() {
    let mut w = flat_world();
    w.set(Pos::new(3, 3, 0), BlockKind::Rock); // step up east of (2,3,0)
    w.set(Pos::new(2, 4, 0), BlockKind::Rock); // ceiling over the start cell
    for z in 1..16 {
        // wall off every other way round
        for y in 3..6 {
            w.set(Pos::new(3, y, z), BlockKind::Rock);
        }
    }
    assert_eq!(find_path(&w, Pos::new(2, 3, 0), &[Pos::new(3, 4, 0)]), None);

    let mut w = flat_world();
    w.add_object(ObjectKind::Boulder, Pos::new(3, 3, 0));
    let path = find_path(&w, Pos::new(2, 3, 0), &[Pos::new(4, 3, 0)]).unwrap();
    assert!(!path.contains(&Pos::new(3, 3, 0)));
    assert_eq!(path.len(), 4, "detours round the boulder");
}

// --- dig orders ---------------------------------------------------------------

#[test]
fn dig_order_walks_digs_in_discrete_hits_and_removes_the_block() {
    // Free time off: once done, he stays where he dug.
    let mut sim = flat_sim();
    sim.set_free_time(false);
    let target = Pos::new(8, 2, 2); // floor block 6 cells east
    let order = sim.order_dig(target).unwrap();
    let mut activities = vec![sim.dwarves()[0].activity()];
    let reports: Vec<TickReport> = (0..200)
        .map(|_| {
            let report = sim.tick();
            let now = sim.dwarves()[0].activity();
            if activities.last() != Some(&now) {
                activities.push(now);
            }
            report
        })
        .collect();
    let evs = events(&reports);

    assert_eq!(
        evs.first().map(|e| e.1),
        Some(Event::OrderStarted {
            order,
            dwarf: DwarfId(0)
        })
    );
    let hits: Vec<(u64, u32)> = evs
        .iter()
        .filter_map(|(t, e)| match e {
            Event::DigHit {
                hit, hits_needed, ..
            } => {
                assert_eq!(*hits_needed, 5);
                Some((*t, *hit))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        hits.iter().map(|h| h.1).collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    for pair in hits.windows(2) {
        assert_eq!(
            pair[1].0 - pair[0].0,
            DIG_HIT_TICKS as u64,
            "hits at fixed intervals"
        );
    }
    assert!(evs.iter().any(|e| e.1
        == Event::OrderCompleted {
            order,
            dwarf: DwarfId(0),
            target
        }));
    assert_eq!(sim.world().get(target), BlockKind::Air);

    // The view learns about it once, coarsely.
    let changed: Vec<&TickReport> = reports
        .iter()
        .filter(|r| !r.changed_blocks.is_empty())
        .collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(
        changed[0].changed_blocks,
        vec![BlockChange {
            pos: target,
            from: Block::cube(BlockKind::Rock),
            to: Block::AIR
        }]
    );
    assert!(changed[0].changed_chunks.contains(&World::chunk_of(target)));
    assert_eq!(changed[0].tick, hits.last().unwrap().0);

    // Walked next to it, dug, now idle.
    let d = &sim.dwarves()[0];
    assert_eq!(d.pos, Pos::new(7, 3, 2));
    assert_eq!(
        activities,
        vec![
            Activity::Idle,
            Activity::Walking,
            Activity::Digging,
            Activity::Idle
        ]
    );
}

/// On his way to work he hurries (`Pace`); with two paces off, he ambles.
#[test]
fn walking_to_work_takes_fast_step_ticks_per_cell() {
    for (fast, step) in [(true, FAST_STEP_TICKS), (false, STEP_TICKS)] {
        let mut sim = flat_sim();
        sim.set_fast_walk(fast);
        sim.order_dig(Pos::new(6, 3, 2).down()).unwrap(); // floor at x = 6: stand at x = 5, 3 steps
        while sim.dwarves()[0].activity() != Activity::Digging {
            assert!(sim.tick_count() < 3 * step as u64 + 10, "never dug");
            sim.tick();
        }
        assert_eq!(sim.tick_count(), 3 * step as u64 + 1);
    }
}

#[test]
fn ticks_to_next_hit_counts_down_to_each_hit() {
    let mut sim = flat_sim();
    sim.order_dig(Pos::new(3, 2, 2)).unwrap(); // the floor next to the spawn: no walk
    assert_eq!(sim.dwarves()[0].ticks_to_next_hit(), None);
    let mut predicted = None;
    let mut hits = 0;
    for _ in 0..100 {
        let report = sim.tick();
        let hit = report
            .events
            .iter()
            .any(|e| matches!(e, Event::DigHit { .. }));
        if let Some(left) = predicted {
            assert_eq!(hit, left == 1, "a hit lands exactly when 1 tick was left");
        }
        hits += hit as u32;
        predicted = sim.dwarves()[0].ticks_to_next_hit();
        if let Some(left) = predicted {
            assert!((1..=DIG_HIT_TICKS).contains(&left));
        }
        if sim.dwarves()[0].activity() == Activity::Idle && hits > 0 {
            break;
        }
    }
    assert_eq!(hits, 5, "rock takes 5 hits");
    assert_eq!(
        sim.dwarves()[0].ticks_to_next_hit(),
        None,
        "none once the block is gone"
    );
}

#[test]
fn invalid_dig_orders_fail_explicitly() {
    let mut sim = flat_sim();
    assert_eq!(
        sim.order_dig(Pos::new(-1, 2, 0)),
        Err(DigError::OutOfBounds)
    );
    assert_eq!(sim.order_dig(Pos::new(4, 5, 4)), Err(DigError::NotSolid));
    assert_eq!(sim.order_dig(Pos::new(4, 0, 4)), Err(DigError::Undiggable));

    let mut w = flat_world();
    w.add_object(ObjectKind::Tree, Pos::new(6, 3, 6));
    // A rock pillar enclosed by a ring of 3-high walls: no reachable spot next to it.
    for (x, z) in [
        (10, 10),
        (11, 10),
        (12, 10),
        (10, 11),
        (12, 11),
        (10, 12),
        (11, 12),
        (12, 12),
    ] {
        for y in 3..6 {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
    }
    w.set(Pos::new(11, 3, 11), BlockKind::Dirt);
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 3, 2)]);
    assert_eq!(sim.order_dig(Pos::new(6, 2, 6)), Err(DigError::UnderTree));
    // Out of reach is no refusal: the check says so, the order is given and waits.
    let pillar = Pos::new(11, 3, 11);
    assert_eq!(sim.check_dig(pillar), Err(DigError::Unreachable));
    assert!(!DigError::Unreachable.refuses() && DigError::UnderTree.refuses());
    sim.order_dig(pillar).unwrap();
    assert_eq!(sim.order_dig(pillar), Err(DigError::AlreadyOrdered));

    let ok = Pos::new(4, 2, 4);
    sim.order_dig(ok).unwrap();
    assert_eq!(sim.order_dig(ok), Err(DigError::AlreadyOrdered));
    assert_eq!(sim.check_dig(ok), Err(DigError::AlreadyOrdered));
}

#[test]
fn check_order_with_reach_gives_the_same_answers_as_check_dig() {
    let mut sim = Sim::with_dwarves(42, START_DWARVES, true);
    let s = sim.world().size();
    // Every layer, every third column (a full scan is slow unoptimised), plus outside cells.
    let all: Vec<Pos> = (-1..=s.y)
        .flat_map(|y| {
            (-1..=s.z)
                .step_by(3)
                .flat_map(move |z| (-1..=s.x).step_by(3).map(move |x| Pos::new(x, y, z)))
        })
        .collect();
    let agree = |sim: &Sim, extra: &[Pos], when: &str| {
        let reach = sim.reaches();
        let mut kinds = Vec::new();
        for &p in all.iter().chain(extra) {
            let answer = sim.check_dig(p);
            assert_eq!(
                sim.check_order_with(p, OrderKind::Dig, &reach),
                answer,
                "{p:?} {when}"
            );
            if !kinds.contains(&answer) {
                kinds.push(answer);
            }
        }
        kinds
    };
    let kinds = agree(&sim, &[], "at start");
    assert!(kinds.contains(&Ok(())) && kinds.contains(&Err(DigError::Unreachable)));

    // After a dig changed the ground and an order is pending.
    let first = reachable_rock(&sim);
    sim.order_dig(first).unwrap();
    while sim.world().get(first) != BlockKind::Air {
        sim.tick();
    }
    let ordered = reachable_rock(&sim);
    sim.order_dig(ordered).unwrap();
    let kinds = agree(&sim, &[first, ordered], "after a dig");
    assert!(kinds.contains(&Err(DigError::AlreadyOrdered)));
}

#[test]
fn queued_orders_run_one_after_another() {
    let mut sim = flat_sim();
    let a = sim.order_dig(Pos::new(5, 2, 2)).unwrap();
    let b = sim.order_dig(Pos::new(2, 2, 6)).unwrap();
    assert_eq!(sim.tasks().len(), 2);
    let evs = events(&run(&mut sim, 300));
    let completed: Vec<OrderId> = evs
        .iter()
        .filter_map(|e| match e.1 {
            Event::OrderCompleted { order, .. } => Some(order),
            _ => None,
        })
        .collect();
    assert_eq!(completed, vec![a, b]);
    assert_eq!(sim.designated_blocks().count(), 0);
}

#[test]
fn order_made_impossible_before_it_starts_fails_with_an_event() {
    let mut sim = flat_sim();
    // Two orders on the same column: digging the floor first leaves the block under it valid,
    // but an order on a block that the first dig removes becomes NotSolid when taken.
    let a = sim.order_dig(Pos::new(6, 2, 2)).unwrap();
    // Re-ordering the same block is refused up front, so build the case through a save edit:
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let orders = json["sim"]["tasks"].as_array_mut().unwrap();
    let mut dup = orders[0].clone();
    dup["id"] = serde_json::json!(99);
    orders.push(dup);
    json["sim"]["next_order"] = serde_json::json!(100);
    let mut sim = Sim::load_json(&json.to_string()).unwrap();
    let evs = events(&run(&mut sim, 200));
    assert!(evs.iter().any(|e| e.1
        == Event::OrderCompleted {
            order: a,
            dwarf: DwarfId(0),
            target: Pos::new(6, 2, 2)
        }));
    assert!(evs.iter().any(|e| e.1
        == Event::OrderFailed {
            order: OrderId(99),
            target: Pos::new(6, 2, 2),
            reason: DigError::NotSolid
        }));
}

// --- save / load and determinism ------------------------------------------------

#[test]
fn save_load_round_trip_mid_dig_continues_identically() {
    let mut sim = Sim::with_dwarves(42, START_DWARVES, true);
    let target = reachable_rock(&sim);
    sim.order_dig(target).unwrap();
    // Save between two hits, independent of how long the walk there takes.
    while !sim
        .tick()
        .events
        .iter()
        .any(|e| matches!(e, Event::DigHit { hit: 1, .. }))
    {}
    sim.tick();
    assert!(
        sim.dwarves()
            .iter()
            .any(|d| d.ticks_to_next_hit().is_some()),
        "saved mid-dig"
    );

    let json = sim.save_json();
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loaded.save_json(), json);

    let a = run(&mut sim, 300);
    let b = run(&mut loaded, 300);
    assert_eq!(a, b);
    assert_eq!(sim, loaded);
    assert_eq!(sim.world().get(target), BlockKind::Air);
}

/// A damaged save whose world says it is larger than any number of cells is refused, whatever its format.
#[test]
fn load_rejects_a_world_of_impossible_size() {
    let sim = flat_sim();
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    json["sim"]["truth"]["size"] =
        serde_json::to_value(Pos::new(100_000, 100_000, 100_000)).unwrap();
    assert!(matches!(
        Sim::load_json(&json.to_string()),
        Err(LoadError::Inconsistent(_))
    ));
    json["format"] = serde_json::json!(999);
    assert!(matches!(
        Sim::load_json(&json.to_string()),
        Err(LoadError::UnsupportedFormat(999))
    ));
}

#[test]
fn load_rejects_bad_saves() {
    let sim = flat_sim();
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    json["format"] = serde_json::json!(999);
    assert!(matches!(
        Sim::load_json(&json.to_string()),
        Err(LoadError::UnsupportedFormat(999))
    ));
    // Formats 2 (orders without a kind), 3 (one dwarf, an order queue), 4 (no known blocks) and
    // 6 (no items) are refused by their number, before anything else is read.
    for old in [2, 3, 4, 6] {
        json["format"] = serde_json::json!(old);
        assert!(matches!(
            Sim::load_json(&json.to_string()),
            Err(LoadError::UnsupportedFormat(v)) if v == old
        ));
    }
    // Formats 9 (no ladder) and 11 (no smooth wall) are read as they are.
    for older in [9, 11] {
        json["format"] = serde_json::json!(older);
        assert_eq!(Sim::load_json(&json.to_string()).unwrap(), sim);
    }
    json["format"] = serde_json::json!(SAVE_FORMAT);
    json["sim"]["truth"]["blocks"].as_array_mut().unwrap().pop();
    assert!(matches!(
        Sim::load_json(&json.to_string()),
        Err(LoadError::Inconsistent(_))
    ));
    assert!(matches!(Sim::load_json("{"), Err(LoadError::Json(_))));
}

/// Formats 7 and 8 are from before needs: the colony gets the food a new one starts with, or it would
/// go hungry a few minutes after loading with nothing to eat. A later save keeps what it has.
#[test]
fn a_save_from_before_needs_loads_with_the_starting_food() {
    let new = Sim::with_dwarves(42, START_DWARVES, false);
    let mut json: serde_json::Value = serde_json::from_str(&new.save_json()).unwrap();
    json["sim"]["items"]["loose"] = serde_json::json!([]);
    for d in json["sim"]["dwarves"].as_array_mut().unwrap() {
        d.as_object_mut().unwrap().remove("needs");
    }
    let mut load = |format: u32| {
        json["format"] = serde_json::json!(format);
        Sim::load_json(&json.to_string()).unwrap()
    };
    for old in [7, 8] {
        let sim = load(old);
        assert_eq!(
            sim.rations(),
            START_DWARVES as u32 * MEALS_PER_DAY * START_FOOD_DAYS
        );
        assert!(
            sim.loose_items().eq(new.loose_items()),
            "where a new colony has it"
        );
        // And the food alone.
        let mut bare: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
        bare["sim"]["items"] = serde_json::from_str::<serde_json::Value>(&load(9).save_json())
            .unwrap()["sim"]["items"]
            .clone();
        assert_eq!(Sim::load_json(&bare.to_string()).unwrap(), load(9));
        // Saved again, it is a save of today: no second helping.
        assert_eq!(Sim::load_json(&sim.save_json()).unwrap(), sim);
    }
    assert_eq!(load(9).rations(), 0);

    // Its start dug away since: beside the dwarves.
    json["sim"]["free"]["home"] = serde_json::json!({"x": 0, "y": 0, "z": 0});
    json["format"] = serde_json::json!(8);
    let sim = Sim::load_json(&json.to_string()).unwrap();
    assert_eq!(sim.rations(), new.rations());
}

type Change<'a> = &'a dyn Fn(&mut serde_json::Value);

/// A save of two dwarves at work on a flat world: dwarf 0 digs (4, 2, 2), dwarf 1 walks to his
/// task, (12, 2, 12); a third task, (7, 2, 13), waits. Each dwarf has a task; the third waits, so
/// giving it the first's id breaks no job.
fn mid_dig_save() -> serde_json::Value {
    let mut sim = Sim::with_world(7, flat_world(), &[Pos::new(2, 3, 2), Pos::new(9, 3, 9)]);
    sim.order_dig(Pos::new(4, 2, 2)).unwrap();
    sim.order_dig(Pos::new(12, 2, 12)).unwrap();
    sim.order_dig(Pos::new(7, 2, 13)).unwrap();
    while sim.dwarves()[0].ticks_to_next_hit().is_none() {
        sim.tick();
    }
    assert!(sim.dwarves()[1].job_target().is_some() && sim.dwarves()[1].movement().is_some());
    assert_eq!(sim.reserved_by(OrderId(2)), None);
    serde_json::from_str(&sim.save_json()).unwrap()
}

/// The save `json` with `change` made to its sim, loaded.
fn load_edited(json: &serde_json::Value, change: Change) -> Result<Sim, LoadError> {
    let mut bad = json.clone();
    change(&mut bad["sim"]);
    Sim::load_json(&bad.to_string())
}

/// Each of `cases`, a change to the save `json`, is refused on load with an error that says
/// `why`.
fn refused(json: &serde_json::Value, why: &str, cases: &[(&str, Change)]) {
    for (what, change) in cases {
        match load_edited(json, *change) {
            Err(LoadError::Inconsistent(e)) if e.contains(why) => {}
            other => panic!("{what}: {:?}", other.map(|_| "loaded")),
        }
    }
}

fn pos(x: i32, y: i32, z: i32) -> serde_json::Value {
    serde_json::json!({"x": x, "y": y, "z": z})
}

/// Saves the sim never writes, whose state would panic or break the views later, are refused on
/// load, without a panic.
#[test]
fn load_rejects_impossible_dwarves_and_tasks() {
    let json = mid_dig_save();
    let first = OrderId(0);
    let edit = |change: Change| load_edited(&json, change);
    let at = json["sim"]["dwarves"][1]["pos"].clone();
    let step = |dx: i64, elapsed: u32| {
        let mut to = at.clone();
        to["x"] = serde_json::json!(at["x"].as_i64().unwrap() + dx);
        serde_json::json!({"to": to, "kind": "Walk", "elapsed": elapsed})
    };
    // The edits are well formed: a sound one loads.
    let sound = edit(&|s| s["dwarves"][1]["step"] = step(1, STEP_TICKS - 1));
    assert!(sound.is_ok(), "{sound:?}");

    let bad: [(&str, Change); 8] = [
        ("no tick to the next hit", &|s| {
            s["dwarves"][0]["job"]["stage"]["Digging"]["until_next"] = serde_json::json!(0)
        }),
        (
            "a hit further than the slowest interval (a starving dwarf's)",
            &|s| {
                s["dwarves"][0]["job"]["stage"]["Digging"]["until_next"] =
                    serde_json::json!(SLOW_SWING_TICKS + 1)
            },
        ),
        ("a move past its end", &|s| {
            s["dwarves"][1]["step"] = step(1, STEP_TICKS)
        }),
        ("a move to a cell further than the next", &|s| {
            s["dwarves"][1]["step"] = step(2, 0)
        }),
        ("a move to the dwarf's own cell", &|s| {
            s["dwarves"][1]["step"] = step(0, 0)
        }),
        ("two tasks with one id", &|s| {
            s["tasks"][2]["id"] = s["tasks"][0]["id"].clone()
        }),
        ("a task id the next order would take again", &|s| {
            s["next_order"] = serde_json::json!(first.0 + 1)
        }),
        ("dwarf ids out of their order", &|s| {
            s["dwarves"][0]["id"] = serde_json::json!(1);
            s["dwarves"][1]["id"] = serde_json::json!(0);
        }),
    ];
    for (what, change) in bad {
        assert!(
            matches!(edit(change), Err(LoadError::Inconsistent(_))),
            "{what}"
        );
    }
}

// The load checks of the audit of 20 Dec 2026 (I3), one test per class of state the sim never
// makes: each change below loaded before them.

#[test]
fn load_rejects_dwarves_off_known_ground() {
    let json = mid_dig_save();
    let (x, z) = (9, 9);
    let stopped_at = |y: i32| {
        move |s: &mut serde_json::Value| {
            s["dwarves"][1]["pos"] = pos(x, y, z);
            s["dwarves"][1]["step"] = serde_json::Value::Null;
        }
    };
    assert!(load_edited(&json, &stopped_at(3)).is_ok());
    refused(
        &json,
        "ground he can stand on",
        &[
            ("a dwarf in the rock", &stopped_at(2)),
            ("a dwarf in the air", &stopped_at(5)),
        ],
    );
    refused(
        &json,
        "no dwarf",
        &[("a colony with no dwarf", &|s| {
            s["dwarves"] = serde_json::json!([])
        })],
    );
}

/// A dwarf with no job may stand where another stops (he steps aside when he can: `stops`); two
/// at work, eating or asleep never do.
#[test]
fn load_rejects_two_dwarves_at_work_stopped_on_one_cell() {
    let json = mid_dig_save();
    let on_digger = |s: &mut serde_json::Value| {
        s["dwarves"][1]["pos"] = s["dwarves"][0]["pos"].clone();
        s["dwarves"][1]["step"] = serde_json::Value::Null;
    };
    let free = load_edited(&json, &|s| {
        on_digger(s);
        s["dwarves"][1]["job"] = serde_json::Value::Null;
    });
    assert!(free.is_ok(), "a free dwarf on a worker's cell");
    refused(
        &json,
        "two dwarves at work",
        &[("two workers stopped on one cell", &on_digger)],
    );
}

#[test]
fn load_rejects_moves_the_world_does_not_allow() {
    let json = mid_dig_save();
    let at = &json["sim"]["dwarves"][1]["pos"];
    let (x, z) = (
        at["x"].as_i64().unwrap() as i32,
        at["z"].as_i64().unwrap() as i32,
    );
    let step = |to: serde_json::Value, kind: &str| serde_json::json!({"to": to, "kind": kind, "elapsed": 0});
    let walk = step(pos(x + 1, 3, z), "Walk");
    assert!(load_edited(&json, &|s| s["dwarves"][1]["step"] = walk.clone()).is_ok());
    refused(
        &json,
        "the world does not allow",
        &[
            ("a move into the rock", &|s| {
                s["dwarves"][1]["step"] = step(pos(x + 1, 2, z), "ClimbDown")
            }),
            ("a move up into the air", &|s| {
                s["dwarves"][1]["step"] = step(pos(x + 1, 4, z), "ClimbUp")
            }),
            ("a walk saved as a climb", &|s| {
                s["dwarves"][1]["step"] = step(pos(x + 1, 3, z), "ClimbUp")
            }),
        ],
    );
}

#[test]
fn load_rejects_jobs_off_their_task() {
    let json = mid_dig_save();
    refused(
        &json,
        "a job off its task",
        &[
            ("another target", &|s| {
                s["dwarves"][0]["job"]["target"] = pos(12, 2, 12)
            }),
            ("another kind", &|s| {
                s["dwarves"][0]["job"]["kind"] = serde_json::json!("DigDown")
            }),
            ("a priority outside 1 to 7", &|s| {
                s["dwarves"][0]["job"]["priority"] = serde_json::json!(0)
            }),
        ],
    );
}

#[test]
fn load_rejects_hits_past_their_block() {
    let json = mid_dig_save();
    let rock = BlockKind::Rock.dig_hits().unwrap();
    let hits = |n: u32| {
        move |s: &mut serde_json::Value| {
            s["dwarves"][0]["job"]["stage"]["Digging"]["hits"] = serde_json::json!(n)
        }
    };
    assert!(load_edited(&json, &hits(rock - 1)).is_ok());
    refused(
        &json,
        "hits",
        &[
            ("all the hits the block takes", &hits(rock)),
            ("more", &hits(rock + 1)),
            ("a task keeping hits while its digger digs", &|s| {
                s["tasks"][0]["progress"] = serde_json::json!([pos(4, 2, 2), 1])
            }),
        ],
    );
}

#[test]
fn load_rejects_cells_outside_the_world() {
    let json = mid_dig_save();
    let Some(path) = json["sim"]["dwarves"][1]["job"]["stage"]["Walking"]["path"].as_array() else {
        panic!("dwarf 1 walks to his task");
    };
    assert!(!path.is_empty());
    refused(
        &json,
        "outside the world",
        &[
            ("a task's target", &|s| {
                s["tasks"][2]["target"] = pos(99, 2, 13)
            }),
            ("a walk to work", &|s| {
                s["dwarves"][1]["job"]["stage"]["Walking"]["path"][0] = pos(99, 3, 9)
            }),
        ],
    );
}

#[test]
fn load_rejects_world_objects_sharing_a_cell_or_off_the_ground() {
    let json: serde_json::Value = serde_json::from_str(&flat_sim().save_json()).unwrap();
    let tree = |x: i32, y: i32| serde_json::json!({"kind": "Tree", "pos": pos(x, y, 12)});
    let on_floor = tree(12, 3);
    assert!(
        load_edited(&json, &|s| s["truth"]["objects"] =
            serde_json::json!([on_floor]))
        .is_ok()
    );
    refused(
        &json,
        "object",
        &[
            ("two trees in one cell", &|s| {
                s["truth"]["objects"] = serde_json::json!([tree(12, 3), tree(12, 3)])
            }),
            ("a tree in the air", &|s| {
                s["truth"]["objects"] = serde_json::json!([tree(12, 5)])
            }),
            ("a tree in the rock", &|s| {
                s["truth"]["objects"] = serde_json::json!([tree(12, 2)])
            }),
        ],
    );
}

#[test]
fn same_seed_and_orders_give_the_same_state() {
    let play = || {
        let mut sim = Sim::with_dwarves(1234, START_DWARVES, true);
        let target = reachable_rock(&sim);
        let mut log = Vec::new();
        for t in 0..400 {
            if t == 10 {
                sim.order_dig(target).unwrap();
            }
            log.push(sim.tick());
        }
        (sim.save_json(), log)
    };
    let (a, la) = play();
    let (b, lb) = play();
    assert_eq!(a, b);
    assert_eq!(la, lb);
    assert_ne!(
        a,
        Sim::with_dwarves(1234, START_DWARVES, true).save_json(),
        "the order changed the world"
    );
}

/// The rock block nearest the dwarf that it can dig.
fn reachable_rock(sim: &Sim) -> Pos {
    let w = sim.world();
    let s = w.size();
    let d = sim.dwarves()[0].pos;
    let mut rocks = Vec::new();
    for y in 1..s.y {
        for z in 0..s.z {
            for x in 0..s.x {
                let p = Pos::new(x, y, z);
                if w.get(p) == BlockKind::Rock {
                    rocks.push(((p.x - d.x).abs() + (p.y - d.y).abs() + (p.z - d.z).abs(), p));
                }
            }
        }
    }
    rocks.sort();
    rocks
        .into_iter()
        .map(|(_, p)| p)
        .find(|&p| sim.check_dig(p).is_ok())
        .expect("a diggable rock exists")
}

// --- clock and picking ----------------------------------------------------------

#[test]
fn fixed_clock_is_independent_of_frame_rate() {
    let total = |frames: u32, fps: f64| {
        let mut c = FixedClock::default();
        (0..frames).map(|_| c.advance(1.0 / fps, 10)).sum::<u32>()
    };
    assert_eq!(total(60, 60.0), TICKS_PER_SECOND);
    assert_eq!(total(144, 144.0), TICKS_PER_SECOND);
    assert_eq!(total(1, 1.0), TICKS_PER_SECOND);
    // A long stall is capped instead of bursting.
    let mut c = FixedClock::default();
    assert_eq!(c.advance(5.0, 10), 10);
    assert_eq!(c.advance(0.0, 10), 0);
}

#[test]
fn raycast_hits_the_first_solid_block_and_its_face() {
    let w = flat_world();
    let hit = w
        .raycast([4.5, 20.0, 4.5], [0.0, -1.0, 0.0], 100.0)
        .unwrap();
    assert_eq!(hit.block, Pos::new(4, 2, 4));
    assert_eq!(hit.normal, Pos::new(0, 1, 0));

    // Diagonal ray from far outside, like an orthographic camera.
    let dir = [-0.5f32, -0.6, -0.5];
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let dir = dir.map(|v| v / len);
    let hit = w.raycast([40.0, 40.0, 40.0], dir, 200.0).unwrap();
    assert_eq!(hit.block.y, 2);
    assert_eq!(hit.normal, Pos::new(0, 1, 0));

    assert_eq!(w.raycast([4.5, 20.0, 4.5], [0.0, 1.0, 0.0], 100.0), None);
}
