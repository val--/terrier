//! What digging leaves on the ground: a stone for every rock block worked out, on the digger's
//! cell; nothing for dirt; stones that fall when their floor goes; items in saves.

use terrier_sim::*;

/// 16 x 12 x 16, rock up to y = 2 (dwarves stand at y = 3), free time off: a dwarf with no task
/// stands still.
fn sim_on_rock(extra: &[(Pos, BlockKind)], dwarves: &[Pos]) -> Sim {
    let mut w = World::new(Pos::new(16, 12, 16));
    for y in 0..=2 {
        for z in 0..16 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    for &(p, kind) in extra {
        w.set(p, kind);
    }
    let mut sim = Sim::with_world(1, w, dwarves);
    sim.set_free_time(false);
    sim
}

/// Runs until no task is left; each block change with the digger's cell then.
fn run(sim: &mut Sim) -> Vec<(BlockChange, Pos)> {
    let mut changes = Vec::new();
    for _ in 0..2000 {
        if sim.tasks().is_empty() {
            return changes;
        }
        let report = sim.tick();
        for c in report.changed_blocks {
            let digger = report.events.iter().find_map(|e| match *e {
                Event::DigHit { dwarf, target, .. } if target == c.pos => Some(dwarf),
                _ => None,
            });
            let digger = digger.expect("a block changes on a hit");
            changes.push((c, sim.dwarves()[digger.0 as usize].pos));
        }
    }
    panic!("tasks not done in 2000 ticks");
}

fn loose(sim: &Sim) -> Vec<(Pos, ItemKind, u32)> {
    sim.loose_items().collect()
}

#[test]
fn a_rock_block_leaves_a_stone_at_the_diggers_feet_and_dirt_nothing() {
    let rock = Pos::new(5, 3, 2);
    let dirt = Pos::new(5, 3, 6);
    let mut sim = sim_on_rock(
        &[(rock, BlockKind::Rock), (dirt, BlockKind::Dirt)],
        &[Pos::new(2, 3, 2)],
    );
    sim.order_dig(rock).unwrap();
    let changes = run(&mut sim);
    let (_, feet) = changes[0];
    assert_ne!(feet, rock);
    assert!(sim.world().is_standable(feet), "on ground he walked to");
    assert_eq!(loose(&sim), vec![(feet, ItemKind::Stone, 1)]);

    sim.order_dig(dirt).unwrap();
    run(&mut sim);
    assert_eq!(
        loose(&sim),
        vec![(feet, ItemKind::Stone, 1)],
        "dirt left nothing"
    );
}

#[test]
fn every_order_kind_leaves_one_stone_per_rock_block_it_works() {
    // A rock wall two high at x = 6 for the ramp up (its headroom is rock too), the floor
    // elsewhere for the dig down and the ramp down.
    let wall = [Pos::new(6, 3, 4), Pos::new(6, 4, 4)];
    let mut sim = sim_on_rock(
        &[
            (wall[0], BlockKind::Rock),
            (wall[1], BlockKind::Rock),
            (Pos::new(9, 3, 9), BlockKind::Rock),
        ],
        &[Pos::new(2, 3, 4)],
    );
    sim.order(wall[0], OrderKind::RampUp(Dir::PlusX)).unwrap();
    sim.order(Pos::new(3, 2, 8), OrderKind::DigDown).unwrap();
    sim.order(Pos::new(8, 2, 12), OrderKind::RampDown(Dir::MinusX))
        .unwrap();
    sim.order(Pos::new(9, 3, 9), OrderKind::Dig).unwrap();
    let changes = run(&mut sim);
    assert_eq!(changes.len(), 5, "the ramp up's headroom and four targets");
    let mut expected: Vec<(Pos, ItemKind, u32)> = Vec::new();
    for (c, feet) in &changes {
        assert_eq!(c.from.kind(), BlockKind::Rock);
        match expected.iter_mut().find(|e| e.0 == *feet) {
            Some(e) => e.2 += 1,
            None => expected.push((*feet, ItemKind::Stone, 1)),
        }
    }
    expected.sort();
    assert_eq!(
        loose(&sim),
        expected,
        "one stone a block, on the digger's cell"
    );
}

#[test]
fn stones_fall_with_their_floor_and_slide_onto_a_carved_ramp() {
    // A rock wall at (5, 3, 4), dug from the west: its stone lies at (4, 3, 4).
    let wall = Pos::new(5, 3, 4);
    let mut sim = sim_on_rock(&[(wall, BlockKind::Rock)], &[Pos::new(2, 3, 4)]);
    sim.order_dig(wall).unwrap();
    run(&mut sim);
    let [(at, _, 1)] = loose(&sim)[..] else {
        panic!("one stone: {:?}", loose(&sim));
    };
    assert_eq!(at, Pos::new(4, 3, 4));
    // The floor under it carved into a ramp: the stone slides into the ramp's cell.
    sim.order(at.down(), OrderKind::RampDown(Dir::MinusX))
        .unwrap();
    run(&mut sim);
    assert_eq!(sim.world().ramp(at.down()), Some(Dir::MinusX));
    let on_ramp: Vec<_> = loose(&sim)
        .into_iter()
        .filter(|l| l.0 == at.down())
        .collect();
    assert_eq!(on_ramp, vec![(at.down(), ItemKind::Stone, 1)]);
    // The ramp dug out: the stone stays in its cell, now a floor one level down.
    sim.order_dig(at.down()).unwrap();
    run(&mut sim);
    assert!(sim.world().is_floor(at.down()));
    assert!(
        loose(&sim).iter().any(|l| l.0 == at.down()),
        "{:?}",
        loose(&sim)
    );
    let total: u32 = loose(&sim).iter().map(|l| l.2).sum();
    assert_eq!(
        total, 3,
        "the wall, the ramp, the ramp dug out: three rock blocks"
    );
}

#[test]
fn saves_keep_the_items_and_refuse_impossible_ones() {
    // A pocket nobody knows at (12, 1, 12).
    let wall = Pos::new(5, 3, 4);
    let pocket = Pos::new(12, 1, 12);
    let mut sim = sim_on_rock(
        &[(wall, BlockKind::Rock), (pocket, BlockKind::Air)],
        &[Pos::new(2, 3, 4)],
    );
    sim.order_dig(wall).unwrap();
    run(&mut sim);
    let json = sim.save_json();
    let loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loose(&loaded), loose(&sim));

    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        value["sim"]["items"]["loose"],
        serde_json::json!([[[{"x": 4, "y": 3, "z": 4}, "Stone"], 1]])
    );
    let edit = |loose: serde_json::Value| {
        let mut bad = value.clone();
        bad["sim"]["items"]["loose"] = loose;
        Sim::load_json(&bad.to_string())
    };
    let cell = |x: i32, y: i32, z: i32| serde_json::json!({"x": x, "y": y, "z": z});
    for (what, loose) in [
        (
            "none counted",
            serde_json::json!([[[cell(4, 3, 4), "Stone"], 0]]),
        ),
        (
            "inside rock",
            serde_json::json!([[[cell(4, 2, 4), "Stone"], 1]]),
        ),
        (
            "in the air",
            serde_json::json!([[[cell(4, 5, 4), "Stone"], 1]]),
        ),
        (
            "unknown",
            serde_json::json!([[[cell(12, 1, 12), "Stone"], 1]]),
        ),
    ] {
        assert!(
            matches!(edit(loose), Err(LoadError::Inconsistent(_))),
            "{what}"
        );
    }
    let twice = serde_json::json!([[[cell(4, 3, 4), "Stone"], 1], [[cell(4, 3, 4), "Stone"], 2]]);
    assert!(
        matches!(edit(twice), Err(LoadError::Json(_))),
        "a cell listed twice"
    );
}
