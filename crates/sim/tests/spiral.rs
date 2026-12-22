//! Spiral stairs: one stair block per level, stacked in one column (`OrderKind::Spiral`,
//! `spiral_steps`), climbed in place one level per move; the stairs remembered as one
//! (`Sim::stairs`); their orders, walks, hauls, trap rule, refusals and saves.

use terrier_sim::path::{find_path, move_between};
use terrier_sim::*;

/// 16 x 12 x 16, rock up to `top`, so dwarves stand at `top + 1`.
fn rock_world(top: i32) -> World {
    let mut w = World::new(Pos::new(16, 12, 16));
    for y in 0..=top {
        for z in 0..16 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}

/// `rock_world(10)` with a spiral built at (5, 7..=10, 5), its top open at (5, 11, 5), and a
/// corridor at level 7 from its foot, (5..=12, 7, 6).
fn built_spiral_world() -> World {
    let mut w = rock_world(10);
    for y in 7..=10 {
        w.set_stair(Pos::new(5, y, 5), BlockKind::Rock);
    }
    for x in 5..=12 {
        w.set(Pos::new(x, 7, 6), BlockKind::Air);
    }
    w
}

const TOP: Pos = Pos::new(5, 11, 5);
const FOOT: Pos = Pos::new(5, 7, 5);

/// The move kinds along the cheapest path from `from` to `to`.
fn walk(world: &World, from: Pos, to: Pos) -> Vec<MoveKind> {
    let path = find_path(world, from, &[to]).expect("a path");
    let mut at = from;
    path.iter()
        .map(|&next| {
            let kind = move_between(world, at, next).expect("a move");
            at = next;
            kind
        })
        .collect()
}

fn tried(results: &[(Pos, Result<OrderId, DigError>)]) -> Vec<(Pos, Result<(), DigError>)> {
    (results.iter()).map(|&(p, r)| (p, r.map(|_| ()))).collect()
}

/// Ticks until the task list is empty, at most `max` ticks; the targets completed, in order.
fn run_tasks(sim: &mut Sim, max: u64) -> Vec<Pos> {
    let mut done = Vec::new();
    while !sim.tasks().is_empty() {
        assert!(sim.tick_count() < max, "tasks left after {max} ticks");
        for e in sim.tick().events {
            if let Event::OrderCompleted { target, .. } = e {
                done.push(target);
            }
        }
    }
    done
}

fn stones(sim: &Sim) -> u32 {
    (sim.items_on_ground())
        .filter(|&(_, k, _)| k == ItemKind::Stone)
        .map(|(_, _, n)| n)
        .sum()
}

/// A dwarf on the surface, a spiral of four levels down from the floor cell (5, 11, 5): one
/// order per level, top first. Only the top level is in reach now; each one below is carved
/// from on top of it, once the one above is a stair. Each level is a stair block of rock, its
/// stone on the nearest floor, none on the stair. A dwarf walks down it one level per move, and
/// back up.
#[test]
fn a_spiral_down_is_carved_from_the_top_one_level_at_a_time() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    let steps = spiral_steps(sim.world(), TOP, 4, false);
    let levels: Vec<Pos> = (1..=4).map(|k| TOP.offset(0, -k, 0)).collect();
    assert_eq!(
        steps,
        levels
            .iter()
            .map(|&p| (p, OrderKind::Spiral))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        sim.check_order(levels[1], OrderKind::Spiral),
        Err(DigError::Unreachable),
        "under rock until the level above is carved"
    );
    let results = sim.order_stair(&steps);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    let stair = sim.stairs()[0].clone();
    assert!(stair.spiral);
    assert_eq!(
        (stair.cells.clone(), stair.levels()),
        (levels.clone(), (7, 11))
    );
    assert_eq!(
        sim.stair_at(TOP),
        Some(&stair),
        "its open top is part of it"
    );

    assert_eq!(run_tasks(&mut sim, 4000), levels, "top first");
    for &p in &levels {
        assert_eq!(sim.world().block(p), Block::stair(BlockKind::Rock), "{p:?}");
    }
    assert_eq!(stones(&sim), 4, "one stone per rock level");
    assert!(
        (sim.loose_items()).all(|(c, _, _)| sim.world().is_floor(c)),
        "stones lie on flat floor, never on the stair"
    );
    assert_eq!(sim.stairs(), [stair], "still one stair, built");
    let w = sim.world();
    let (beside, foot) = (Pos::new(4, 11, 5), levels[3]);
    let down = [MoveKind::Walk].into_iter().chain([MoveKind::StairDown; 4]);
    assert_eq!(walk(w, beside, foot), down.collect::<Vec<_>>());
    let up = [MoveKind::StairUp; 4].into_iter().chain([MoveKind::Walk]);
    assert_eq!(walk(w, foot, beside), up.collect::<Vec<_>>());
}

/// A dwarf shut in one cell at level 1, deep in the rock: a spiral up from the wall beside him,
/// (5, 1, 5), eight levels to the surface. Each level is carved from the stair under it, the
/// last opens onto the surface (no exit to dig: the block over it is air). He walks out.
#[test]
fn a_spiral_up_climbs_from_deep_rock_to_the_surface() {
    let mut w = rock_world(8);
    let shut = Pos::new(4, 1, 5);
    w.set(shut, BlockKind::Air);
    let mut sim = Sim::with_world(1, w, &[shut]);
    sim.set_free_time(false);
    let wall = Pos::new(5, 1, 5);
    let steps = spiral_steps(sim.world(), wall, 8, true);
    assert_eq!(steps.len(), 8, "eight levels, no exit to dig");
    assert!(steps.iter().all(|&(_, k)| k == OrderKind::Spiral));
    assert!(sim.order_stair(&steps).iter().all(|(_, r)| r.is_ok()));
    assert_eq!(sim.stairs()[0].levels(), (1, 9));
    let done = run_tasks(&mut sim, 6000);
    assert_eq!(
        done.iter().map(|p| p.y).collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
    let out = Pos::new(4, 9, 5);
    let mut expected = vec![MoveKind::Walk];
    expected.extend([MoveKind::StairUp; 8]);
    expected.push(MoveKind::Walk);
    assert_eq!(walk(sim.world(), shut, out), expected);
}

/// Up from a wall with rock above its top: the block over the last level is dug, the way out.
/// From an open floor nothing is carved: a stair up is dug into a wall (`NotSolid`).
#[test]
fn a_spiral_up_digs_its_way_out_and_starts_in_a_wall() {
    let w = rock_world(10);
    let wall = Pos::new(5, 6, 5);
    let steps = spiral_steps(&w, wall, 3, true);
    assert_eq!(
        steps,
        vec![
            (wall, OrderKind::Spiral),
            (wall.offset(0, 1, 0), OrderKind::Spiral),
            (wall.offset(0, 2, 0), OrderKind::Spiral),
            (wall.offset(0, 3, 0), OrderKind::Dig),
        ]
    );
    // Down from a wall: the wall is dug first, the levels under it carved.
    let down = spiral_steps(&w, wall, 2, false);
    assert_eq!(down[0], (wall, OrderKind::Dig));
    assert_eq!(
        down[1..],
        [
            (wall.offset(0, -1, 0), OrderKind::Spiral),
            (wall.offset(0, -2, 0), OrderKind::Spiral)
        ]
    );

    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    let floor = Pos::new(3, 11, 5);
    let results = sim.order_stair(&spiral_steps(sim.world(), floor, 3, true));
    assert_eq!(tried(&results), vec![(floor, Err(DigError::NotSolid))]);
    assert!(sim.tasks().is_empty() && sim.stairs().is_empty());
}

/// One level up or down a spiral takes `SPIRAL_STEP_TICKS` (as a ramp up), hurrying to work or
/// not, both ways; the feet rise straight through the move.
#[test]
fn a_dwarf_climbs_a_spiral_one_level_per_move_at_the_ramp_up_pace() {
    let mut w = built_spiral_world();
    w.set(Pos::new(9, 11, 5), BlockKind::Rock);
    let mut sim = Sim::with_world(1, w, &[Pos::new(6, 11, 5)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    assert_eq!(SPIRAL_STEP_TICKS, RAMP_UP_TICKS);
    // Ticks spent on each stair move, by (from, to).
    let timed = |sim: &mut Sim| {
        let mut moves: Vec<(Pos, Pos, MoveKind, u32)> = Vec::new();
        while !sim.tasks().is_empty() {
            assert!(sim.tick_count() < 2000);
            sim.tick();
            let Some(m) = sim.dwarves()[0].movement() else {
                continue;
            };
            if !matches!(m.kind, MoveKind::StairUp | MoveKind::StairDown) {
                continue;
            }
            if m.elapsed * 2 == m.ticks() {
                let feet = m.feet_at(sim.world(), 0.0);
                assert_eq!(feet[1], (m.from.y + m.to.y) as f32 / 2.0, "halfway up");
            }
            match moves.last_mut() {
                Some(last) if (last.0, last.1) == (m.from, m.to) => last.3 += 1,
                _ => moves.push((m.from, m.to, m.kind, 1)),
            }
        }
        moves
    };
    // Down to dig at the corridor's end, then up to dig on the surface.
    sim.order(Pos::new(13, 7, 6), OrderKind::Dig).unwrap();
    let down = timed(&mut sim);
    sim.order(Pos::new(9, 11, 5), OrderKind::Dig).unwrap();
    let up = timed(&mut sim);
    let levels = |kind, ys: [i32; 4]| -> Vec<(Pos, Pos, MoveKind, u32)> {
        ys.map(|y| {
            let dy = if kind == MoveKind::StairUp { 1 } else { -1 };
            (
                Pos::new(5, y, 5),
                Pos::new(5, y + dy, 5),
                kind,
                SPIRAL_STEP_TICKS,
            )
        })
        .to_vec()
    };
    assert_eq!(down, levels(MoveKind::StairDown, [11, 10, 9, 8]));
    assert_eq!(up, levels(MoveKind::StairUp, [7, 8, 9, 10]));
}

/// The path search weighs a spiral against a ramp stair by cost: four levels of spiral cost
/// `4 * SPIRAL_STEP_TICKS`, five ramps down less, so a dwarf takes the spiral when the ramp
/// stair is the longer way round, and the ramps when the spiral is.
#[test]
fn a_path_takes_the_spiral_or_a_ramp_stair_by_cost() {
    let mut w = built_spiral_world();
    // Ramps down rising west from (8, 10, 5) to (11, 7, 5), off onto (12, 7, 5) and the corridor.
    for i in 0..4 {
        let p = Pos::new(8 + i, 10 - i, 5);
        w.set(p.up(), BlockKind::Air);
        w.set_ramp(p, BlockKind::Rock, Dir::MinusX);
    }
    w.set(Pos::new(12, 7, 5), BlockKind::Air);
    let start = Pos::new(6, 11, 5);
    let near = Pos::new(5, 7, 6);
    let far = Pos::new(12, 7, 6);
    let mut by_spiral = vec![MoveKind::Walk];
    by_spiral.extend([MoveKind::StairDown; 4]);
    by_spiral.push(MoveKind::Walk);
    assert_eq!(walk(&w, start, near), by_spiral);
    let mut by_ramps = vec![MoveKind::Walk];
    by_ramps.extend([MoveKind::RampDown; 5]);
    by_ramps.push(MoveKind::Walk);
    assert_eq!(walk(&w, start, far), by_ramps);
    // And back up the same ways.
    assert!(walk(&w, near, start).starts_with(&[MoveKind::Walk, MoveKind::StairUp]));
    assert!(walk(&w, far, start).starts_with(&[MoveKind::Walk, MoveKind::RampUp]));
}

/// A stone lying at the foot of a spiral, the stockpile on the surface: an idle dwarf fetches it
/// down the stair and carries it up.
#[test]
fn a_stone_is_hauled_up_a_spiral() {
    let mut sim = Sim::with_world(1, built_spiral_world(), &[Pos::new(2, 11, 5)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let stone = Pos::new(9, 7, 6);
    value["sim"]["items"]["loose"] = serde_json::json!([[[stone, "Stone"], 1]]);
    let mut sim = Sim::load_json(&value.to_string()).unwrap();
    let pile = Pos::new(2, 11, 8);
    sim.designate_stockpile(pile, pile).unwrap();
    let mut climbs = Vec::new();
    while sim.stockpile().all(|(_, s)| s.is_none()) {
        assert!(sim.tick_count() < 2000, "not hauled");
        sim.tick();
        let d = &sim.dwarves()[0];
        if let Some(m) = d.movement().filter(|m| m.kind.is_stair() && m.elapsed == 0) {
            climbs.push((m.kind, d.carrying().is_some()));
        }
    }
    let mut expected = vec![(MoveKind::StairDown, false); 4];
    expected.extend([(MoveKind::StairUp, true); 4]);
    assert_eq!(climbs, expected);
    assert_eq!(
        sim.stockpile().next(),
        Some((pile, Some((ItemKind::Stone, 1))))
    );
}

/// The trap rule holds for a spiral: a dwarf in a pit one level deep climbs out over its edge
/// from its flat floor; a stair carved under it would make his cell the stair's top, no floor to
/// climb from, and shut him in, so it is refused, given alone or as a spiral's first level.
#[test]
fn a_spiral_that_would_shut_a_dwarf_in_is_refused() {
    let mut w = rock_world(10);
    let pit = Pos::new(5, 10, 5);
    w.set(pit, BlockKind::Air);
    let mut sim = Sim::with_world(1, w, &[pit]);
    assert_eq!(
        sim.check_order(pit.down(), OrderKind::Spiral),
        Err(DigError::WouldTrap)
    );
    let results = sim.order_stair(&spiral_steps(sim.world(), pit, 3, false));
    assert_eq!(
        tried(&results),
        vec![(pit.down(), Err(DigError::WouldTrap))]
    );
    assert!(sim.tasks().is_empty() && sim.stairs().is_empty());
}

/// A spiral's blocks take no other order, nor does the block under it, nor a ramp's headroom on
/// it or under it; no stockpile on a stair or its open top; a spiral stops at bedrock, the levels
/// above it ordered and remembered.
#[test]
fn a_spiral_refuses_other_orders_on_it_and_under_it() {
    let sim = Sim::with_world(1, built_spiral_world(), &[Pos::new(2, 11, 5)]);
    let on = Pos::new(5, 9, 5);
    for kind in [
        OrderKind::Dig,
        OrderKind::DigDown,
        OrderKind::RampDown(Dir::PlusX),
        OrderKind::RampUp(Dir::PlusX),
        OrderKind::Spiral,
    ] {
        assert_eq!(
            sim.check_order(on, kind),
            Err(DigError::OnStair),
            "{kind:?}"
        );
    }
    assert_eq!(
        sim.check_order(FOOT.down(), OrderKind::Dig),
        Err(DigError::SupportsStair)
    );
    assert_eq!(
        sim.check_order(FOOT.down(), OrderKind::RampUp(Dir::PlusX)),
        Err(DigError::OnStair),
        "its headroom is the stair"
    );
    assert_eq!(
        sim.check_order(FOOT.offset(0, -2, 0), OrderKind::RampUp(Dir::PlusX)),
        Err(DigError::HeadroomBlocked),
        "its headroom carries the stair"
    );
    assert_eq!(DigError::OnStair.to_string(), "a stair passes there");
    for cell in [TOP, FOOT] {
        assert_eq!(
            sim.check_stockpile(cell),
            Err(StockpileError::Stair),
            "{cell:?}"
        );
    }
    assert_eq!(sim.check_stockpile(Pos::new(6, 7, 6)), Ok(()));

    let mut deep = Sim::with_world(1, rock_world(3), &[Pos::new(1, 4, 5)]);
    let cell = Pos::new(5, 4, 5);
    let results = deep.order_stair(&spiral_steps(deep.world(), cell, 5, false));
    let mut expected: Vec<(Pos, Result<(), DigError>)> =
        (1..=3).map(|k| (cell.offset(0, -k, 0), Ok(()))).collect();
    expected.push((Pos::new(5, 0, 5), Err(DigError::Undiggable)));
    assert_eq!(tried(&results), expected);
    assert_eq!(deep.stairs()[0].levels(), (1, 4));
}

/// A straight stair (ramps) is remembered as one too; a ramp dug away leaves it.
#[test]
fn a_straight_stair_is_remembered_as_one() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    let kind = OrderKind::RampDown(Dir::MinusX);
    let steps: Vec<(Pos, OrderKind)> = (0..3)
        .map(|i| (kind.stair_step(Pos::new(5, 10, 5), i).unwrap(), kind))
        .collect();
    assert!(sim.order_stair(&steps).iter().all(|(_, r)| r.is_ok()));
    let cells: Vec<Pos> = steps.iter().map(|&(p, _)| p).collect();
    assert_eq!(sim.stairs().len(), 1);
    assert!(!sim.stairs()[0].spiral);
    assert_eq!(
        (sim.stairs()[0].cells.clone(), sim.stairs()[0].levels()),
        (cells.clone(), (8, 11))
    );
    run_tasks(&mut sim, 4000);
    assert_eq!(sim.stair_at(cells[1]).map(|s| s.id), Some(0));
    // The top ramp dug away: a floor one level down, a climb from the surface onto it.
    sim.order(cells[0], OrderKind::Dig).unwrap();
    run_tasks(&mut sim, 8000);
    assert!(sim.world().is_floor(cells[0]));
    assert_eq!(sim.stairs()[0].cells, cells[1..]);
}

/// A spiral being dug, saved after a hit on its second level, loads back the same and goes on
/// identically; so does a dwarf saved halfway up it.
#[test]
fn saves_keep_a_spiral_mid_dig_and_a_dwarf_mid_climb() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    sim.order_stair(&spiral_steps(sim.world(), TOP, 4, false));
    let second = TOP.offset(0, -2, 0);
    while !(sim.tick().events.iter())
        .any(|e| matches!(e, Event::DigHit { target, hit: 1, .. } if *target == second))
    {
        assert!(sim.tick_count() < 2000);
    }
    let same_after = |sim: &Sim| {
        let json = sim.save_json();
        assert!(json.contains(r#""format":10,"#) && json.contains(r#""stairs""#));
        let mut loaded = Sim::load_json(&json).unwrap();
        assert_eq!(&loaded, sim);
        assert_eq!(loaded.save_json(), json);
        let mut sim = sim.clone();
        for _ in 0..200 {
            assert_eq!(sim.tick(), loaded.tick());
        }
        assert_eq!(sim.save_json(), loaded.save_json());
    };
    same_after(&sim);
    run_tasks(&mut sim, 4000);
    // He carved the last level from on top of it; a dig on the surface takes him up.
    sim.order(Pos::new(1, 10, 5), OrderKind::Dig).unwrap();
    while !(sim.dwarves()[0].movement())
        .is_some_and(|m| m.kind == MoveKind::StairUp && m.elapsed == 6)
    {
        assert!(sim.tick_count() < 6000);
        sim.tick();
    }
    let json = sim.save_json();
    assert!(json.contains("StairUp"), "saved mid-climb");

    same_after(&sim);
}

/// Format 9 saves still load: one holding the ramps and digs of the old spiral tool (a helix of
/// ramps round a pillar, landings dug between them) loads as plain ramp and dig tasks, with no
/// stair record, and they are dug as before. A stair record whose cell is neither built nor
/// ordered is refused.
#[test]
fn a_format_9_helix_loads_as_plain_ramps() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    // Two levels of the old helix down from (5, 10, 5): a ramp, its landing, a quarter turn on.
    let helix = [
        (Pos::new(5, 10, 5), OrderKind::RampDown(Dir::MinusX)),
        (Pos::new(6, 10, 5), OrderKind::Dig),
        (Pos::new(6, 9, 6), OrderKind::RampDown(Dir::MinusZ)),
    ];
    assert!(sim.order_stair(&helix).iter().all(|(_, r)| r.is_ok()));
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();

    let mut broken = value.clone();
    broken["sim"]["stairs"][0]["cells"][0] = serde_json::json!(Pos::new(9, 9, 9));
    assert!(matches!(
        Sim::load_json(&broken.to_string()),
        Err(LoadError::Inconsistent(_))
    ));

    value["format"] = serde_json::json!(9);
    value["sim"].as_object_mut().unwrap().remove("stairs");
    let mut old = Sim::load_json(&value.to_string()).expect("a format 9 save");
    assert!(old.stairs().is_empty());
    assert_eq!(old.tasks().len(), 3);
    run_tasks(&mut old, 4000);
    assert_eq!(old.world().ramp(helix[0].0), Some(Dir::MinusX));
    assert_eq!(old.world().ramp(helix[2].0), Some(Dir::MinusZ));
    assert!(old.world().is_floor(helix[1].0));
}
