//! What digging leaves on the ground: a stone for every rock block worked out, on the digger's
//! cell; nothing for dirt; stones that fall when their floor goes; the stockpile's cells; items
//! in saves.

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

/// Every loose item of `sim` lies on flat floor, one kind a cell.
fn on_flat_floor_one_kind_a_cell(sim: &Sim) {
    let all = loose(sim);
    for &(p, kind, _) in &all {
        assert!(sim.world().is_floor(p), "{kind:?} at {p:?}, not flat floor");
        assert_eq!(
            all.iter().filter(|l| l.0 == p).count(),
            1,
            "two kinds at {p:?}"
        );
    }
}

#[test]
fn stones_fall_with_their_floor_and_never_rest_on_a_carved_ramp() {
    // A rock wall at (5, 3, 4), dug from the west: its stone lies at (4, 3, 4).
    let wall = Pos::new(5, 3, 4);
    let mut sim = sim_on_rock(&[(wall, BlockKind::Rock)], &[Pos::new(2, 3, 4)]);
    sim.order_dig(wall).unwrap();
    run(&mut sim);
    let [(at, _, 1)] = loose(&sim)[..] else {
        panic!("one stone: {:?}", loose(&sim));
    };
    assert_eq!(at, Pos::new(4, 3, 4));
    // The floor under it carved into a ramp: the stone does not stay on the slope (it used to
    // slide into the ramp's cell), it rests on the nearest flat floor.
    sim.order(at.down(), OrderKind::RampDown(Dir::MinusX))
        .unwrap();
    run(&mut sim);
    assert_eq!(sim.world().ramp(at.down()), Some(Dir::MinusX));
    assert!(loose(&sim).iter().all(|l| l.0 != at.down() && l.0 != at));
    on_flat_floor_one_kind_a_cell(&sim);
    // The ramp dug out: its cell is a floor one level down, and nothing lies loose off flat floor.
    sim.order_dig(at.down()).unwrap();
    run(&mut sim);
    assert!(sim.world().is_floor(at.down()));
    on_flat_floor_one_kind_a_cell(&sim);
    let total: u32 = loose(&sim).iter().map(|l| l.2).sum();
    assert_eq!(
        total, 3,
        "the wall, the ramp, the ramp dug out: three rock blocks"
    );
}

/// A stone dug out by a dwarf standing on the logs of a felled tree lies beside them, not among
/// them: a cell holds one kind of item.
#[test]
fn a_stone_never_lands_among_logs() {
    let mut w = World::new(Pos::new(16, 12, 16));
    for y in 0..=2 {
        for z in 0..16 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    let tree = Pos::new(6, 3, 4);
    w.add_object(ObjectKind::Tree, tree);
    // A rock block east of the tree, walled in two high on its other sides and above.
    for p in [
        (7, 3, 4),
        (7, 4, 4),
        (7, 3, 3),
        (7, 4, 3),
        (7, 3, 5),
        (7, 4, 5),
        (8, 3, 4),
        (8, 4, 4),
    ] {
        w.set(Pos::new(p.0, p.1, p.2), BlockKind::Rock);
    }
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 3, 4)]);
    sim.set_free_time(false);
    sim.order(tree, OrderKind::Fell).unwrap();
    run(&mut sim);
    assert_eq!(loose(&sim), vec![(tree, ItemKind::Log, LOGS_PER_TREE)]);
    // The rock east of the logs, dug from their cell, the only spot beside it.
    sim.order_dig(Pos::new(7, 3, 4)).unwrap();
    let changes = run(&mut sim);
    assert_eq!(changes[0].1, tree, "dug from the logs' cell");
    on_flat_floor_one_kind_a_cell(&sim);
    assert!(loose(&sim).contains(&(tree, ItemKind::Log, LOGS_PER_TREE)));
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

#[test]
fn a_stockpile_takes_the_flat_floor_of_a_rectangle_and_skips_the_rest() {
    let wall = Pos::new(5, 3, 5);
    let mut sim = sim_on_rock(&[(wall, BlockKind::Rock)], &[Pos::new(2, 3, 2)]);
    // 4 x 4 on level 3, the wall in it; the corner given second's height plays no part.
    assert_eq!(
        sim.designate_stockpile(Pos::new(6, 3, 6), Pos::new(3, 9, 3)),
        Ok(15)
    );
    assert!(sim.in_stockpile(Pos::new(3, 3, 3)) && !sim.in_stockpile(wall));
    assert_eq!(
        sim.designate_stockpile(Pos::new(3, 3, 3), Pos::new(4, 3, 4)),
        Err(StockpileError::Already)
    );
    assert_eq!(
        sim.designate_stockpile(wall, wall),
        Err(StockpileError::NotFloor),
        "nothing joins: why the first corner could not"
    );
    assert_eq!(
        sim.designate_stockpile(Pos::new(14, 3, 14), Pos::new(20, 3, 20)),
        Ok(4),
        "the part inside the world"
    );
    assert_eq!(
        sim.designate_stockpile(Pos::new(8, 2, 8), Pos::new(9, 2, 9)),
        Err(StockpileError::NotFloor),
        "inside the rock (unknown, so rock as far as the colony knows)"
    );
    assert_eq!(
        sim.remove_stockpile(Pos::new(3, 3, 3), Pos::new(4, 3, 4)),
        4
    );
    assert_eq!(sim.stockpile().count(), 15);
    assert_eq!(
        sim.remove_stockpile(Pos::new(3, 3, 3), Pos::new(3, 3, 3)),
        0
    );
}

/// `sim` saved and loaded with the stockpile set to `zone` (`[cell, stack]` pairs).
fn with_zone(sim: &Sim, zone: serde_json::Value) -> Result<Sim, LoadError> {
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    value["sim"]["items"]["zone"] = zone;
    Sim::load_json(&value.to_string())
}

fn cell(x: i32, y: i32, z: i32) -> serde_json::Value {
    serde_json::json!({"x": x, "y": y, "z": z})
}

#[test]
fn a_stockpile_cell_whose_floor_is_dug_leaves_it_and_its_stack_falls() {
    let mut sim = sim_on_rock(&[], &[Pos::new(2, 3, 4)]);
    let (a, b) = (Pos::new(4, 3, 4), Pos::new(5, 3, 4));
    sim.designate_stockpile(a, b).unwrap();
    let zone = serde_json::json!([[cell(4, 3, 4), ["Stone", 3]], [cell(5, 3, 4), ["Stone", 1]]]);
    let mut sim = with_zone(&sim, zone).unwrap();
    // Dig orders may target a stockpile cell's floor.
    sim.order(a.down(), OrderKind::DigDown).unwrap();
    let changes = run(&mut sim);
    let feet = changes[0].1;
    assert!(!sim.in_stockpile(a), "its floor went");
    assert_eq!(
        sim.stockpile().collect::<Vec<_>>(),
        vec![(b, Some((ItemKind::Stone, 1)))]
    );
    assert_eq!(
        loose(&sim),
        vec![(feet, ItemKind::Stone, 1), (a.down(), ItemKind::Stone, 3)],
        "the stack fell into the hole, the dug rock lies at the digger's feet"
    );
}

#[test]
fn saves_keep_the_stockpile_and_refuse_impossible_ones() {
    let mut sim = sim_on_rock(&[], &[Pos::new(2, 3, 4)]);
    let json = sim.save_json();
    assert!(!json.contains("zone"), "left out while there is none");
    sim.designate_stockpile(Pos::new(4, 3, 4), Pos::new(5, 3, 4))
        .unwrap();
    let stacked = with_zone(
        &sim,
        serde_json::json!([[cell(4, 3, 4), ["Stone", 5]], [cell(5, 3, 4), null]]),
    )
    .unwrap();
    assert_eq!(Sim::load_json(&stacked.save_json()).unwrap(), stacked);
    for (what, zone) in [
        ("a wall", serde_json::json!([[cell(4, 2, 4), null]])),
        ("in the air", serde_json::json!([[cell(4, 5, 4), null]])),
        (
            "an empty stack",
            serde_json::json!([[cell(4, 3, 4), ["Stone", 0]]]),
        ),
        (
            "over STACK_MAX",
            serde_json::json!([[cell(4, 3, 4), ["Stone", 6]]]),
        ),
    ] {
        assert!(
            matches!(with_zone(&sim, zone), Err(LoadError::Inconsistent(_))),
            "{what}"
        );
    }
}
