//! One stopped dwarf per cell (`sim/stops.rs`): free walks skip held cells, a dwarf who arrives
//! on one steps off it, two tasks with one spot to work from both end, spawns are distinct, and
//! walking dwarves still cross in a one-cell corridor.

use std::collections::BTreeMap;

use terrier_sim::sim::dig_spots;
use terrier_sim::*;

/// A box of rock up to `top` (dwarves stand at `top + 1`), open above.
fn rock_world(size: Pos, top: i32) -> World {
    let mut w = World::new(size);
    for y in 0..=top {
        for z in 0..size.z {
            for x in 0..size.x {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}

/// Fails when two dwarves out of a move share a cell.
fn assert_one_per_cell(sim: &Sim) {
    let mut stopped: BTreeMap<Pos, DwarfId> = BTreeMap::new();
    for d in sim.dwarves().iter().filter(|d| d.movement().is_none()) {
        if let Some(other) = stopped.insert(d.pos, d.id) {
            panic!(
                "tick {}: dwarves {other:?} and {:?} both stopped on {:?}",
                sim.tick_count(),
                d.id,
                d.pos
            );
        }
    }
}

/// Every dwarf walking on free time (a wander or a join) ends his walk on a cell no other dwarf
/// stands in or walks to: a held cell is never a target, another is drawn instead. In a room of
/// 4 x 4 cells with 8 dwarves, so the held cells are many.
#[test]
fn a_free_walk_never_ends_on_a_held_cell() {
    let mut world = rock_world(Pos::new(12, 8, 12), 4);
    for z in 4..8 {
        for x in 4..8 {
            world.set(Pos::new(x, 4, z), BlockKind::Air);
        }
    }
    let spawns: Vec<Pos> = (0..8).map(|k| Pos::new(4 + k % 4, 4, 4 + k / 4)).collect();
    let mut sim = Sim::with_world(5, world, &spawns);
    let mut walks = 0;
    for _ in 0..3000 {
        sim.tick();
        assert_one_per_cell(&sim);
        let dwarves = sim.dwarves();
        for d in dwarves {
            let walking = matches!(d.pastime(), Some(Pastime::Wander | Pastime::Join(_)));
            if !walking || d.stop() == d.pos {
                continue;
            }
            walks += 1;
            for o in dwarves.iter().filter(|o| o.id != d.id) {
                let stopped_there = o.movement().is_none() && o.pos == d.stop();
                assert!(
                    !stopped_there && o.stop() != d.stop(),
                    "tick {}: {} walks to {:?}, which {} holds",
                    sim.tick_count(),
                    d.name,
                    d.stop(),
                    o.name
                );
            }
        }
    }
    assert!(
        walks > 100,
        "the dwarves walked on free time: {walks} ticks"
    );
}

/// A dwarf whose move ends on a cell another dwarf stands in steps on at once to a free
/// neighbouring cell, and stays there: the one who was there first does not move. (Here the
/// move is written into a save: walks never aim at a held cell, but a walk cut short or a task
/// released can leave a dwarf on one.)
#[test]
fn arriving_on_a_held_cell_steps_to_a_free_neighbour() {
    let (first, second) = (Pos::new(5, 3, 5), Pos::new(6, 3, 5));
    let mut sim = Sim::with_world(1, rock_world(Pos::new(12, 8, 12), 2), &[first, second]);
    sim.set_free_time(false);
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    json["sim"]["dwarves"][1]["step"] = serde_json::json!({
        "to": {"x": first.x, "y": first.y, "z": first.z},
        "kind": "Walk",
        "elapsed": 0,
    });
    let mut sim = Sim::load_json(&json.to_string()).unwrap();
    while sim.dwarves()[1].movement().is_some_and(|m| m.to == first) {
        sim.tick();
        assert_one_per_cell(&sim);
    }
    let d = &sim.dwarves()[1];
    assert_eq!(d.pos, first, "he arrived");
    let m = d.movement().expect("and moved on at once");
    assert!((m.to.x - first.x).abs() + (m.to.z - first.z).abs() == 1 && m.to.y == first.y);
    assert_eq!(d.why(), Why::StepAside);
    let room = m.to;
    for _ in 0..100 {
        sim.tick();
        assert_one_per_cell(&sim);
        assert_eq!(sim.dwarves()[0].pos, first, "the first one stays");
    }
    assert_eq!(sim.dwarves()[1].pos, room, "one step, then he stays");
    assert_eq!(sim.dwarves()[1].movement(), None);
}

/// Two walls whose only spot to work from is the end of a dead-end tunnel, ordered at once for
/// two dwarves: one digs from the spot while the other's task waits (the spot is held by a
/// worker), then the second is dug. Both end; no two dwarves ever stop on the spot. With free
/// time off and on.
#[test]
fn two_tasks_with_one_shared_spot_both_end() {
    for free_time in [false, true] {
        // Rock up to y = 4; a tunnel at y = 3 along z = 5, x 1 to 6, roofed by the rock at y = 4.
        let mut world = rock_world(Pos::new(10, 8, 10), 4);
        for x in 1..=6 {
            world.set(Pos::new(x, 3, 5), BlockKind::Air);
        }
        let spot = Pos::new(6, 3, 5);
        let walls = [Pos::new(6, 3, 4), Pos::new(6, 3, 6)];
        let mut sim = Sim::with_world(2, world, &[Pos::new(1, 3, 5), Pos::new(2, 3, 5)]);
        sim.set_free_time(free_time);
        for w in walls {
            assert_eq!(dig_spots(sim.world(), w), vec![spot], "one spot for {w:?}");
        }
        let orders: Vec<OrderId> = walls.iter().map(|&w| sim.order_dig(w).unwrap()).collect();
        let (mut done, mut waited) = (Vec::new(), false);
        for _ in 0..600 {
            for e in sim.tick().events {
                if let Event::OrderCompleted { order, .. } = e {
                    done.push(order);
                }
            }
            assert_one_per_cell(&sim);
            waited |= sim.tasks().len() == 2
                && (sim.tasks().iter()).any(|t| sim.reserved_by(t.id).is_none())
                && sim.dwarves().iter().any(|d| d.job_target().is_some());
            if sim.tasks().is_empty() {
                break;
            }
        }
        done.sort();
        assert_eq!(done, orders, "free time {free_time}: both walls dug");
        assert!(
            waited,
            "free time {free_time}: the second task waited for the spot"
        );
    }
}

/// A new game's dwarves start on distinct cells, each standable and known, for 1, 3, 12 and 50
/// dwarves.
#[test]
fn spawn_cells_are_distinct() {
    for seed in [1, 7, 42] {
        for n in [1, 3, 12, 50] {
            let sim = Sim::with_dwarves(seed, n, true);
            let cells: Vec<Pos> = sim.dwarves().iter().map(|d| d.pos).collect();
            assert_eq!(cells.len(), n, "seed {seed}: {n} dwarves");
            let mut distinct = cells.clone();
            distinct.sort();
            distinct.dedup();
            assert_eq!(distinct.len(), n, "seed {seed}, {n} dwarves: {cells:?}");
            for &p in &cells {
                assert!(sim.world().is_standable(p) && sim.known().contains(p));
            }
        }
    }
}

/// A dwarf stepping aside keeps his walk as a wander, up to `ROOM_MOVES` (12) moves, longer
/// than a wander's own (6): a game saved on any tick of it loads, and saves to the same bytes.
/// Nine dwarves in the first nine cells of a dead-end corridor; a dig down under the first, so
/// the second makes room for its digger, and the nearest free cell is eight moves on.
#[test]
fn a_game_saved_while_a_dwarf_steps_aside_on_a_long_walk_loads() {
    let mut world = rock_world(Pos::new(16, 8, 3), 4);
    for x in 0..16 {
        world.set(Pos::new(x, 3, 1), BlockKind::Air);
        world.set(Pos::new(x, 4, 1), BlockKind::Air);
    }
    let spawns: Vec<Pos> = (0..9).map(|x| Pos::new(x, 3, 1)).collect();
    let mut sim = Sim::with_world(1, world, &spawns);
    sim.order(Pos::new(0, 2, 1), OrderKind::DigDown).unwrap();
    let mut long_walk = false;
    for _ in 0..20 {
        sim.tick();
        long_walk |= (sim.dwarves().iter())
            .any(|d| d.pastime() == Some(Pastime::Wander) && d.stop().x - d.pos.x > 6);
        let json = sim.save_json();
        let loaded = Sim::load_json(&json).unwrap_or_else(|e| {
            panic!(
                "tick {}: the game's own save does not load: {e}",
                sim.tick_count()
            )
        });
        assert_eq!(loaded.save_json(), json, "tick {}", sim.tick_count());
    }
    assert!(
        long_walk,
        "a dwarf stepped aside on a walk of more than 6 moves"
    );
}

#[test]
#[should_panic(expected = "two dwarves spawn on one cell")]
fn two_spawns_on_one_cell_are_refused() {
    let p = Pos::new(3, 3, 3);
    Sim::with_world(1, rock_world(Pos::new(8, 8, 8), 2), &[p, p]);
}

/// Two rooms joined by a corridor one cell wide, walled two blocks high: one dwarf in each. The
/// corridor is long enough that the west dwarf, hurrying to work (`Pace`), is still in it when
/// the east one comes.
/// The west dwarf goes to work in the east room while the east dwarf, his first dig done,
/// goes to work in the west room: they cross in the corridor, walking through each other's
/// cell, and both get there as fast as alone (no queue, no detour).
#[test]
fn dwarves_cross_in_a_one_cell_corridor() {
    let mut world = rock_world(Pos::new(28, 8, 12), 4);
    let mut open = |x: i32, z: i32| {
        world.set(Pos::new(x, 4, z), BlockKind::Air);
        world.set(Pos::new(x, 3, z), BlockKind::Air);
    };
    for z in 2..=9 {
        for x in (1..=6).chain(21..=26) {
            open(x, z);
        }
    }
    for x in 7..=20 {
        open(x, 5);
    }
    let (west, east) = (Pos::new(3, 3, 5), Pos::new(24, 3, 5));
    let mut sim = Sim::with_world(1, world, &[west, east]);
    sim.set_free_time(false);
    // Two walls in the east room: the east dwarf digs the nearer, the west dwarf walks over.
    sim.order_dig(Pos::new(24, 3, 1)).unwrap();
    sim.order_dig(Pos::new(26, 3, 1)).unwrap();
    let mut crossed = false;
    let mut west_order = None;
    for _ in 0..800 {
        sim.tick();
        assert_one_per_cell(&sim);
        let [a, b] = [&sim.dwarves()[0], &sim.dwarves()[1]];
        // Once the east dwarf is free, a wall in the west room: his.
        if west_order.is_none() && b.job_target().is_none() {
            west_order = Some(sim.order_dig(Pos::new(3, 3, 1)).unwrap());
            continue;
        }
        let in_corridor = |p: Pos| p.z == 5 && (7..=20).contains(&p.x);
        crossed |= in_corridor(a.pos) && in_corridor(b.pos) && a.pos.x >= b.pos.x;
        if sim.tasks().is_empty() {
            break;
        }
    }
    assert!(
        sim.tasks().is_empty(),
        "every wall dug by tick {}",
        sim.tick_count()
    );
    assert!(crossed, "they crossed in the corridor");
    assert!(
        sim.tick_count() < 400,
        "no queue: done at tick {}",
        sim.tick_count()
    );
}
