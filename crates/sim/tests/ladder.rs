//! Ladders: one ladder block per level, stacked in one column (`OrderKind::Ladder`,
//! `ladder_steps`), climbed in place one level per move; a ladder read from its blocks
//! (`Sim::ladder_at`); its wall, fixed when ordered; their orders, walks, hauls, trap rule,
//! refusals and saves.

use terrier_sim::path::{find_path, ladder_mouth, move_between};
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

/// `rock_world(10)` with a ladder built at (5, 7..=10, 5) against its east wall, its top open at
/// (5, 11, 5), and a corridor at level 7 from its foot, (5..=12, 7, 6).
fn built_ladder_world() -> World {
    let mut w = rock_world(10);
    for y in 7..=10 {
        w.set_ladder(Pos::new(5, y, 5), BlockKind::Rock, Dir::PlusX);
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

/// A dwarf on the surface, a ladder of four levels down from the floor cell (5, 11, 5): one
/// order per level, top first. Only the top level is in reach now; each one below is carved
/// from on top of it, once the one above is a ladder. Each level is a ladder block of rock, its
/// stone on the nearest floor, none on the ladder. A dwarf walks down it one level per move, and
/// back up.
#[test]
fn a_ladder_down_is_carved_from_the_top_one_level_at_a_time() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    let steps = ladder_steps(sim.world(), TOP, 4, false);
    let levels: Vec<Pos> = (1..=4).map(|k| TOP.offset(0, -k, 0)).collect();
    assert_eq!(
        steps,
        levels
            .iter()
            .map(|&p| (p, OrderKind::Ladder(Dir::PlusX)))
            .collect::<Vec<_>>(),
        "rock on every side: the first wall of LADDER_WALLS, east"
    );
    assert_eq!(
        sim.check_order(levels[1], OrderKind::Ladder(Dir::PlusX)),
        Err(DigError::Unreachable),
        "under rock until the level above is carved"
    );
    let results = sim.order_ladder(&steps);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    let mut column = levels.clone();
    column.reverse();
    assert_eq!(
        sim.ladder_at(FOOT),
        Some(column.clone()),
        "ordered, lowest first"
    );
    assert_eq!(
        sim.ladder_at(TOP),
        Some(column.clone()),
        "its open top is part of it"
    );
    assert_eq!(sim.ladder_at(TOP.up()), None);
    assert_eq!(sim.ladder_at(FOOT.down()), None);

    assert_eq!(run_tasks(&mut sim, 4000), levels, "top first");
    for &p in &levels {
        assert_eq!(
            sim.world().block(p),
            Block::ladder(BlockKind::Rock, Dir::PlusX),
            "{p:?}"
        );
    }
    assert_eq!(stones(&sim), 4, "one stone per rock level");
    assert!(
        (sim.loose_items()).all(|(c, _, _)| sim.world().is_floor(c)),
        "stones lie on flat floor, never on the ladder"
    );
    assert_eq!(sim.ladder_at(FOOT), Some(column), "still one ladder, built");
    let w = sim.world();
    let (beside, foot) = (Pos::new(4, 11, 5), levels[3]);
    // Round the hole, to the side of the ladder's wall and back.
    let down = [MoveKind::Walk; 5]
        .into_iter()
        .chain([MoveKind::LadderDown; 4]);
    assert_eq!(walk(w, beside, foot), down.collect::<Vec<_>>());
    let up = [MoveKind::LadderUp; 4]
        .into_iter()
        .chain([MoveKind::Walk; 5]);
    assert_eq!(walk(w, foot, beside), up.collect::<Vec<_>>());
}

/// A dwarf shut in one cell at level 1, deep in the rock: a ladder up from the wall beside him,
/// (5, 1, 5), eight levels to the surface. Each level is carved from the ladder under it, the
/// last opens onto the surface (no exit to dig: the block over it is air). He walks out.
#[test]
fn a_ladder_up_climbs_from_deep_rock_to_the_surface() {
    let mut w = rock_world(8);
    let shut = Pos::new(4, 1, 5);
    w.set(shut, BlockKind::Air);
    let mut sim = Sim::with_world(1, w, &[shut]);
    sim.set_free_time(false);
    let wall = Pos::new(5, 1, 5);
    let steps = ladder_steps(sim.world(), wall, 8, true);
    assert_eq!(steps.len(), 8, "eight levels, no exit to dig");
    // Rock all round but west of its foot, where he stands: east, the first tie.
    assert!(
        steps
            .iter()
            .all(|&(_, k)| k == OrderKind::Ladder(Dir::PlusX))
    );
    assert!(sim.order_ladder(&steps).iter().all(|(_, r)| r.is_ok()));
    let column: Vec<Pos> = (1..=8).map(|y| Pos::new(5, y, 5)).collect();
    assert_eq!(sim.ladder_at(wall), Some(column));
    let done = run_tasks(&mut sim, 6000);
    assert_eq!(
        done.iter().map(|p| p.y).collect::<Vec<_>>(),
        (1..=8).collect::<Vec<_>>()
    );
    let out = Pos::new(4, 9, 5);
    let mut expected = vec![MoveKind::Walk];
    expected.extend([MoveKind::LadderUp; 8]);
    expected.extend([MoveKind::Walk; 5]); // off by the wall's side, round the hole
    assert_eq!(walk(sim.world(), shut, out), expected);
}

/// Up from a wall with rock above its top: the block over the last level is dug, the way out.
/// From an open floor nothing is carved: a ladder up is dug into a wall (`NotSolid`).
#[test]
fn a_ladder_up_digs_its_way_out_and_starts_in_a_wall() {
    let w = rock_world(10);
    let wall = Pos::new(5, 6, 5);
    let steps = ladder_steps(&w, wall, 3, true);
    assert_eq!(
        steps,
        vec![
            (wall, OrderKind::Ladder(Dir::PlusX)),
            (wall.offset(0, 1, 0), OrderKind::Ladder(Dir::PlusX)),
            (wall.offset(0, 2, 0), OrderKind::Ladder(Dir::PlusX)),
            (wall.offset(0, 3, 0), OrderKind::Dig),
        ]
    );
    // Down from a wall: the wall is dug first, the levels under it carved.
    let down = ladder_steps(&w, wall, 2, false);
    assert_eq!(down[0], (wall, OrderKind::Dig));
    assert_eq!(
        down[1..],
        [
            (wall.offset(0, -1, 0), OrderKind::Ladder(Dir::PlusX)),
            (wall.offset(0, -2, 0), OrderKind::Ladder(Dir::PlusX))
        ]
    );

    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    let floor = Pos::new(3, 11, 5);
    let results = sim.order_ladder(&ladder_steps(sim.world(), floor, 3, true));
    assert_eq!(tried(&results), vec![(floor, Err(DigError::NotSolid))]);
    assert!(sim.tasks().is_empty() && sim.ladder_at(floor).is_none());
}

/// One level up or down a ladder takes `LADDER_STEP_TICKS` (as a ramp up), hurrying to work or
/// not, both ways; the feet rise straight through the move.
#[test]
fn a_dwarf_climbs_a_ladder_one_level_per_move_at_the_ramp_up_pace() {
    let mut w = built_ladder_world();
    w.set(Pos::new(9, 11, 5), BlockKind::Rock);
    let mut sim = Sim::with_world(1, w, &[Pos::new(6, 11, 5)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    assert_eq!(LADDER_STEP_TICKS, RAMP_UP_TICKS);
    // Ticks spent on each ladder move, by (from, to).
    let timed = |sim: &mut Sim| {
        let mut moves: Vec<(Pos, Pos, MoveKind, u32)> = Vec::new();
        while !sim.tasks().is_empty() {
            assert!(sim.tick_count() < 2000);
            sim.tick();
            let Some(m) = sim.dwarves()[0].movement() else {
                continue;
            };
            if !matches!(m.kind, MoveKind::LadderUp | MoveKind::LadderDown) {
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
            let dy = if kind == MoveKind::LadderUp { 1 } else { -1 };
            (
                Pos::new(5, y, 5),
                Pos::new(5, y + dy, 5),
                kind,
                LADDER_STEP_TICKS,
            )
        })
        .to_vec()
    };
    assert_eq!(down, levels(MoveKind::LadderDown, [11, 10, 9, 8]));
    assert_eq!(up, levels(MoveKind::LadderUp, [7, 8, 9, 10]));
}

/// The path search weighs a ladder against a ramp stair by cost: four levels of ladder cost
/// `4 * LADDER_STEP_TICKS`, five ramps down less, so a dwarf takes the ladder when the ramp
/// ladder is the longer way round, and the ramps when the ladder is.
#[test]
fn a_path_takes_the_ladder_or_a_ramp_stair_by_cost() {
    let mut w = built_ladder_world();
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
    let mut by_ladder = vec![MoveKind::Walk];
    by_ladder.extend([MoveKind::LadderDown; 4]);
    by_ladder.push(MoveKind::Walk);
    assert_eq!(walk(&w, start, near), by_ladder);
    let mut by_ramps = vec![MoveKind::Walk];
    by_ramps.extend([MoveKind::RampDown; 5]);
    by_ramps.push(MoveKind::Walk);
    assert_eq!(walk(&w, start, far), by_ramps);
    // And back up the same ways.
    assert!(walk(&w, near, start).starts_with(&[MoveKind::Walk, MoveKind::LadderUp]));
    assert!(walk(&w, far, start).starts_with(&[MoveKind::Walk, MoveKind::RampUp]));
}

/// A stone lying at the foot of a ladder, the stockpile on the surface: an idle dwarf fetches it
/// down the ladder and carries it up.
#[test]
fn a_stone_is_hauled_up_a_ladder() {
    let mut sim = Sim::with_world(1, built_ladder_world(), &[Pos::new(2, 11, 5)]);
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
        if let Some(m) = d
            .movement()
            .filter(|m| m.kind.is_ladder() && m.elapsed == 0)
        {
            climbs.push((m.kind, d.carrying().is_some()));
        }
    }
    let mut expected = vec![(MoveKind::LadderDown, false); 4];
    expected.extend([(MoveKind::LadderUp, true); 4]);
    assert_eq!(climbs, expected);
    assert_eq!(
        sim.stockpile().next(),
        Some((pile, Some((ItemKind::Stone, 1))))
    );
}

/// The trap rule holds for a ladder: a dwarf in a pit one level deep climbs out over its edge
/// from its flat floor; a ladder carved under it would make his cell the ladder's top, no floor to
/// climb from, and shut him in, so it is refused, given alone or as a ladder's first level.
#[test]
fn a_ladder_that_would_shut_a_dwarf_in_is_refused() {
    let mut w = rock_world(10);
    let pit = Pos::new(5, 10, 5);
    w.set(pit, BlockKind::Air);
    let mut sim = Sim::with_world(1, w, &[pit]);
    assert_eq!(
        sim.check_order(pit.down(), OrderKind::Ladder(Dir::PlusX)),
        Err(DigError::WouldTrap)
    );
    let results = sim.order_ladder(&ladder_steps(sim.world(), pit, 3, false));
    assert_eq!(
        tried(&results),
        vec![(pit.down(), Err(DigError::WouldTrap))]
    );
    assert!(sim.tasks().is_empty() && sim.ladder_at(pit).is_none());
}

/// A ladder's blocks take no other order, nor does the block under it, nor a ramp's headroom on
/// it or under it; no stockpile on a ladder or its open top; a ladder stops at bedrock, the levels
/// above it ordered and read as one ladder.
#[test]
fn a_ladder_refuses_other_orders_on_it_and_under_it() {
    let sim = Sim::with_world(1, built_ladder_world(), &[Pos::new(2, 11, 5)]);
    let on = Pos::new(5, 9, 5);
    for kind in [
        OrderKind::Dig,
        OrderKind::DigDown,
        OrderKind::RampDown(Dir::PlusX),
        OrderKind::RampUp(Dir::PlusX),
        OrderKind::Ladder(Dir::PlusX),
    ] {
        assert_eq!(
            sim.check_order(on, kind),
            Err(DigError::OnLadder),
            "{kind:?}"
        );
    }
    assert_eq!(
        sim.check_order(FOOT.down(), OrderKind::Dig),
        Err(DigError::SupportsLadder)
    );
    assert_eq!(
        sim.check_order(FOOT.down(), OrderKind::RampUp(Dir::PlusX)),
        Err(DigError::OnLadder),
        "its headroom is the ladder"
    );
    assert_eq!(
        sim.check_order(FOOT.offset(0, -2, 0), OrderKind::RampUp(Dir::PlusX)),
        Err(DigError::HeadroomBlocked),
        "its headroom carries the ladder"
    );
    assert_eq!(DigError::OnLadder.to_string(), "a ladder passes there");
    for cell in [TOP, FOOT] {
        assert_eq!(
            sim.check_stockpile(cell),
            Err(StockpileError::Ladder),
            "{cell:?}"
        );
    }
    assert_eq!(sim.check_stockpile(Pos::new(6, 7, 6)), Ok(()));

    let mut deep = Sim::with_world(1, rock_world(3), &[Pos::new(1, 4, 5)]);
    let cell = Pos::new(5, 4, 5);
    let results = deep.order_ladder(&ladder_steps(deep.world(), cell, 5, false));
    let mut expected: Vec<(Pos, Result<(), DigError>)> =
        (1..=3).map(|k| (cell.offset(0, -k, 0), Ok(()))).collect();
    expected.push((Pos::new(5, 0, 5), Err(DigError::Undiggable)));
    assert_eq!(tried(&results), expected);
    let column: Vec<Pos> = (1..=3).map(|y| Pos::new(5, y, 5)).collect();
    assert_eq!(deep.ladder_at(cell), Some(column));
}

/// A ladder is read from its blocks: two columns of ladder blocks, apart, are two ladders; joined,
/// one.
#[test]
fn a_ladder_is_read_from_its_blocks() {
    let mut w = built_ladder_world();
    let column =
        |ys: std::ops::RangeInclusive<i32>| -> Vec<Pos> { ys.map(|y| Pos::new(5, y, 5)).collect() };
    for y in 3..=5 {
        w.set_ladder(Pos::new(5, y, 5), BlockKind::Rock, Dir::PlusX);
    }
    // A dwarf in the lower one, so the colony knows it.
    let spawns = [Pos::new(1, 11, 5), Pos::new(5, 4, 5)];
    let apart = Sim::with_world(1, w.clone(), &spawns);
    assert_eq!(apart.ladder_at(TOP), Some(column(7..=10)));
    assert_eq!(apart.ladder_at(Pos::new(5, 4, 5)), Some(column(3..=5)));
    assert_eq!(
        apart.ladder_at(Pos::new(5, 2, 5)),
        None,
        "the rock it rests on"
    );
    w.set_ladder(Pos::new(5, 6, 5), BlockKind::Rock, Dir::PlusX);
    let joined = Sim::with_world(1, w, &spawns);
    assert_eq!(joined.ladder_at(Pos::new(5, 4, 5)), Some(column(3..=10)));
}

/// A ladder being dug, saved after a hit on its second level, loads back the same and goes on
/// identically; so does a dwarf saved halfway up it.
#[test]
fn saves_keep_a_ladder_mid_dig_and_a_dwarf_mid_climb() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    sim.order_ladder(&ladder_steps(sim.world(), TOP, 4, false));
    let second = TOP.offset(0, -2, 0);
    while !(sim.tick().events.iter())
        .any(|e| matches!(e, Event::DigHit { target, hit: 1, .. } if *target == second))
    {
        assert!(sim.tick_count() < 2000);
    }
    let same_after = |sim: &Sim| {
        let json = sim.save_json();
        assert!(json.contains(r#""format":14,"#) && !json.contains(r#""ladders""#));
        let mut loaded = Sim::load_json(&json).unwrap();
        assert_eq!(&loaded, sim);
        assert_eq!(loaded.save_json(), json);
        let mut sim = sim.clone();
        for _ in 0..200 {
            assert_eq!(sim.tick(), loaded.tick());
        }
        assert_eq!(sim.save_json(), loaded.save_json());
    };
    let column: Vec<Pos> = (7..=10).map(|y| Pos::new(5, y, 5)).collect();
    assert!(sim.world().is_ladder(Pos::new(5, 10, 5)) && !sim.world().is_ladder(second));
    assert_eq!(
        sim.ladder_at(TOP),
        Some(column),
        "built and ordered levels alike"
    );
    // Its orders are saved with their wall.
    assert!(sim.save_json().contains(r#""kind":{"Ladder":"PlusX"}"#));
    same_after(&sim);
    run_tasks(&mut sim, 4000);
    // He carved the last level from on top of it; a dig on the surface takes him up.
    sim.order(Pos::new(1, 10, 5), OrderKind::Dig).unwrap();
    while !(sim.dwarves()[0].movement())
        .is_some_and(|m| m.kind == MoveKind::LadderUp && m.elapsed == 6)
    {
        assert!(sim.tick_count() < 6000);
        sim.tick();
    }
    let json = sim.save_json();
    assert!(
        json.contains("StairUp"),
        "saved mid-climb, under its first lot's name"
    );

    same_after(&sim);
}

/// Older saves still load, their stairs as plain ramps: a format 10 save from the first stair
/// lots, listing the stairs given with the stair tools of then (`stairs`: a straight stair of
/// ramps, and a spiral record), loads with that list ignored, the straight stair's steps plain
/// ramp tasks, no ladder read on them; a format 9 save holding the old spiral tool's helix (ramps
/// round a pillar, landings dug between them) loads as plain ramp and dig tasks. Both are dug
/// as before, and saved again with no `stairs`.
#[test]
fn older_saves_load_their_stairs_as_plain_ramps() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    let base: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    // `base` with `orders` as tasks, as the old tools gave them.
    let with_tasks = |orders: &[(Pos, OrderKind)]| {
        let mut value = base.clone();
        let tasks: Vec<serde_json::Value> = (orders.iter().enumerate())
            .map(|(i, &(target, kind))| {
                serde_json::json!({"id": i, "target": target, "kind": kind, "priority": 4})
            })
            .collect();
        value["sim"]["tasks"] = serde_json::json!(tasks);
        value["sim"]["next_order"] = serde_json::json!(orders.len());
        value
    };
    let ramps = |cells: &[Pos], rise: Dir| -> Vec<(Pos, OrderKind)> {
        cells
            .iter()
            .map(|&p| (p, OrderKind::RampDown(rise)))
            .collect()
    };

    // A straight stair down three steps from (5, 10, 5), rising west.
    let steps = [Pos::new(5, 10, 5), Pos::new(6, 9, 5), Pos::new(7, 8, 5)];
    let mut format_10 = with_tasks(&ramps(&steps, Dir::MinusX));
    format_10["format"] = serde_json::json!(10);
    format_10["sim"]["stairs"] = serde_json::json!([
        {"id": 0, "spiral": false, "cells": steps},
        {"id": 1, "spiral": true, "cells": [Pos::new(9, 9, 9)]},
    ]);
    // A helix two levels down from (5, 10, 5): a ramp, its landing, a quarter turn on.
    let helix = [
        (Pos::new(5, 10, 5), OrderKind::RampDown(Dir::MinusX)),
        (Pos::new(6, 10, 5), OrderKind::Dig),
        (Pos::new(6, 9, 6), OrderKind::RampDown(Dir::MinusZ)),
    ];
    let mut format_9 = with_tasks(&helix);
    format_9["format"] = serde_json::json!(9);

    for (save, orders) in [
        (format_10, ramps(&steps, Dir::MinusX)),
        (format_9, helix.to_vec()),
    ] {
        let mut old = Sim::load_json(&save.to_string()).expect("an older save");
        let tasks: Vec<(Pos, OrderKind)> = old.tasks().iter().map(|t| (t.target, t.kind)).collect();
        assert_eq!(tasks, orders);
        assert!(orders.iter().all(|&(p, _)| old.ladder_at(p).is_none()));
        run_tasks(&mut old, 4000);
        for (p, kind) in orders {
            match kind.ramp() {
                Some(rise) => assert_eq!(old.world().ramp(p), Some(rise), "{p:?}"),
                None => assert!(old.world().is_floor(p), "{p:?}"),
            }
        }
        assert!(!old.save_json().contains(r#""stairs""#));
    }
}

/// A ladder's wall is chosen when it is ordered: the side with rock beside the most of its levels
/// (`ladder_wall_for`), here north, east being open beside its top two levels. Nothing dug beside
/// it later moves it: a block dug north of its top while it waits to be carved (the rule then
/// gives south) and one south of its foot once built. A ladder ordered on from it takes its wall.
#[test]
fn a_ladder_keeps_the_wall_it_was_ordered_with() {
    let mut w = rock_world(10);
    for y in 9..=10 {
        w.set(Pos::new(6, y, 5), BlockKind::Air);
    }
    let mut sim = Sim::with_world(1, w, &[Pos::new(5, 11, 8)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    let column: Vec<Pos> = (7..=10).map(|y| Pos::new(5, y, 5)).collect();
    assert_eq!(ladder_wall_for(sim.world(), &column), Dir::MinusZ);
    let steps = ladder_steps(sim.world(), TOP, 4, false);
    assert!(
        steps
            .iter()
            .all(|&(_, k)| k == OrderKind::Ladder(Dir::MinusZ)),
        "{steps:?}"
    );
    assert!(sim.order_ladder(&steps).iter().all(|(_, r)| r.is_ok()));
    sim.order(Pos::new(5, 10, 4), OrderKind::Dig).unwrap();
    run_tasks(&mut sim, 8000);
    assert_eq!(ladder_wall_for(sim.world(), &column), Dir::PlusZ);
    let walls = |sim: &Sim| {
        (column.iter())
            .map(|&p| sim.world().ladder_wall(p))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        walls(&sim),
        vec![Some(Dir::MinusZ); 4],
        "carved against its wall"
    );
    sim.order(FOOT.offset(0, 0, 1), OrderKind::Dig).unwrap();
    run_tasks(&mut sim, 16000);
    assert!(!sim.world().is_full(FOOT.offset(0, 0, 1)));
    assert_eq!(
        walls(&sim),
        vec![Some(Dir::MinusZ); 4],
        "dug around, unmoved"
    );
    // On up into it from two levels under its foot (rock all round there: east alone).
    let under = Pos::new(5, 5, 5);
    assert_eq!(
        ladder_wall_for(sim.world(), &[under, under.up()]),
        Dir::PlusX
    );
    let on = ladder_steps(sim.world(), under, 2, true);
    assert_eq!(
        on[..2],
        [
            (under, OrderKind::Ladder(Dir::MinusZ)),
            (under.up(), OrderKind::Ladder(Dir::MinusZ))
        ]
    );
}

/// A ladder ordered on from one ordered and not dug yet takes its wall too.
#[test]
fn a_ladder_ordered_on_from_an_ordered_one_takes_its_wall() {
    let mut w = rock_world(10);
    // East open beside the upper ladder's levels (9, 10): north; the lower one alone (7, 8) has
    // rock all round: east.
    for y in 9..=10 {
        w.set(Pos::new(6, y, 5), BlockKind::Air);
    }
    let mut sim = Sim::with_world(1, w, &[Pos::new(5, 11, 8)]);
    let first = ladder_steps(sim.world(), TOP, 2, false);
    assert_eq!(
        first,
        vec![
            (Pos::new(5, 10, 5), OrderKind::Ladder(Dir::MinusZ)),
            (Pos::new(5, 9, 5), OrderKind::Ladder(Dir::MinusZ))
        ]
    );
    assert!(sim.order_ladder(&first).iter().all(|(_, r)| r.is_ok()));
    let lower = [Pos::new(5, 8, 5), Pos::new(5, 7, 5)];
    assert_eq!(ladder_wall_for(sim.world(), &lower), Dir::PlusX);
    let alone = lower.map(|p| (p, OrderKind::Ladder(Dir::PlusX)));
    let results = sim.order_ladder(&alone);
    assert!(results.iter().all(|(_, r)| r.is_ok()), "{results:?}");
    let walls: Vec<(i32, Option<Dir>)> = (sim.tasks().iter())
        .map(|t| (t.target.y, t.kind.ladder_wall()))
        .collect();
    assert_eq!(
        walls,
        [10, 9, 8, 7].map(|y| (y, Some(Dir::MinusZ))).to_vec()
    );
}

/// A format 10 save held no ladder wall (the 3D view read one from the blocks around each time):
/// its ladders, built and ordered, load against the wall `ladder_wall_for` gives each on the world
/// as the colony knows it, the same on every load, and go on as before; saved again, they keep it
/// (format 11).
#[test]
fn a_format_10_save_gives_its_ladders_a_wall() {
    // A ladder of four ordered down from the surface (rock all round: east), its top two levels
    // carved; then, in the save, the rock east of every level dug away.
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    sim.order_ladder(&ladder_steps(sim.world(), TOP, 4, false));
    while !sim.world().is_ladder(Pos::new(5, 9, 5)) {
        assert!(sim.tick_count() < 4000);
        sim.tick();
    }
    assert_eq!(
        sim.world().ladder_wall(Pos::new(5, 10, 5)),
        Some(Dir::PlusX)
    );
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let size = sim.world().size();
    let index = |p: Pos| ((p.y * size.z + p.z) * size.x + p.x) as usize;
    let blocks = value["sim"]["truth"]["blocks"].as_array_mut().unwrap();
    // As format 10 wrote them: ladder blocks as `kind + 20`, ladder orders as "Spiral".
    for b in blocks.iter_mut() {
        let code = b.as_u64().unwrap();
        if (20..36).contains(&code) {
            *b = serde_json::json!(code % 4 + 20);
        }
    }
    for y in 7..=10 {
        blocks[index(Pos::new(6, y, 5))] = serde_json::json!(0);
    }
    value["sim"]["items"]["loose"] = serde_json::json!([]); // none on the blocks taken away
    let text = value
        .to_string()
        .replace(r#"{"Ladder":"PlusX"}"#, r#""Spiral""#);
    assert!(text.contains(r#""Spiral""#) && !text.contains("Ladder"));
    let format_10 = text.replace(r#""format":14"#, r#""format":10"#);
    let mut old = Sim::load_json(&format_10).expect("a format 10 save");
    // East now open where the colony has seen it (beside the carved levels), so north, the next
    // wall of LADDER_WALLS with rock beside every level.
    let column: Vec<Pos> = (7..=10).map(|y| Pos::new(5, y, 5)).collect();
    assert_eq!(ladder_wall_for(old.world(), &column), Dir::MinusZ);
    for y in 9..=10 {
        assert_eq!(
            old.world().ladder_wall(Pos::new(5, y, 5)),
            Some(Dir::MinusZ),
            "level {y}"
        );
    }
    let ordered: Vec<Option<Dir>> = old.tasks().iter().map(|t| t.kind.ladder_wall()).collect();
    assert_eq!(ordered, vec![Some(Dir::MinusZ); 2]);
    assert_eq!(
        Sim::load_json(&format_10).unwrap(),
        old,
        "the same walls on every load"
    );
    run_tasks(&mut old, 8000);
    for &p in &column {
        assert_eq!(old.world().ladder_wall(p), Some(Dir::MinusZ), "{p:?}");
    }
    let again = old.save_json();
    assert!(again.contains(r#""format":14,"#));
    assert_eq!(Sim::load_json(&again).unwrap().save_json(), again);
}

/// He goes onto the ladder and off it by the side of its wall, round the hole, so he faces the rungs; over the hole
/// only when there is no way round.
#[test]
fn a_dwarf_walks_round_a_ladder_s_hole_to_the_side_of_its_wall() {
    let mut w = built_ladder_world();
    let mouth = Pos::new(6, 11, 5);
    assert_eq!(ladder_mouth(&w, TOP), Some(mouth));
    for from in [(4, 5), (5, 4), (5, 6), (6, 5)].map(|(x, z)| Pos::new(x, 11, z)) {
        let down = find_path(&w, from, &[FOOT]).unwrap();
        let at = down.iter().position(|&p| p == TOP).unwrap();
        let before = if at == 0 { from } else { down[at - 1] };
        assert_eq!(before, mouth, "from {from:?}");
        assert_eq!(find_path(&w, FOOT, &[from]).unwrap()[4], mouth);
    }
    // Past the hole, round it.
    let past = find_path(&w, Pos::new(5, 11, 3), &[Pos::new(5, 11, 7)]).unwrap();
    assert!(!past.contains(&TOP));
    // In a corridor as wide as the hole, over it; the wall's side shut, by another.
    for x in 0..16 {
        for z in [4, 6] {
            w.set(Pos::new(x, 11, z), BlockKind::Rock);
        }
    }
    let past = find_path(&w, Pos::new(3, 11, 5), &[Pos::new(8, 11, 5)]).unwrap();
    assert!(past.contains(&TOP));
    w.set(mouth, BlockKind::Rock);
    assert_eq!(ladder_mouth(&w, TOP), None);
    assert!(find_path(&w, Pos::new(3, 11, 5), &[FOOT]).is_some());
}
