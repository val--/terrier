//! Digging verbs for vertical play: carving ramps down and up, dig down, trap protection, the
//! level cutaway's picking, saves and determinism with the new orders.

use terrier_sim::path::{Reach, find_path, move_between};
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

/// Ticks until no order is left (queued or in progress), at most `max` ticks.
fn run_orders(sim: &mut Sim, max: u32) -> Vec<TickReport> {
    let mut reports = Vec::new();
    while sim.designated_blocks().next().is_some() {
        assert!(
            reports.len() < max as usize,
            "orders not done after {max} ticks"
        );
        reports.push(sim.tick());
    }
    reports
}

fn events(reports: &[TickReport]) -> Vec<Event> {
    reports.iter().flat_map(|r| r.events.clone()).collect()
}

/// The move kinds along the quickest path from `from` to `to`.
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

#[test]
fn ramp_down_turns_a_floor_block_into_a_ramp_of_its_material_rising_towards_the_dwarf() {
    let mut w = rock_world(2);
    let target = Pos::new(4, 2, 2);
    w.set(target, BlockKind::Dirt);
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 3, 2)]);
    // Rising towards -x: the dwarf works from its high end, the floor cell (3, 3, 2).
    let order = sim.order(target, OrderKind::RampDown(Dir::MinusX)).unwrap();
    assert_eq!(
        sim.designations().collect::<Vec<_>>(),
        vec![(target, Some(Dir::MinusX))]
    );
    let reports = run_orders(&mut sim, 400);
    assert_eq!(
        sim.world().block(target),
        Block::ramp(BlockKind::Dirt, Dir::MinusX)
    );
    assert_eq!(sim.dwarves()[0].pos, Pos::new(3, 3, 2));
    let hits: Vec<(Pos, u32, u32)> = events(&reports)
        .into_iter()
        .filter_map(|e| match e {
            Event::DigHit {
                target,
                hit,
                hits_needed,
                ..
            } => Some((target, hit, hits_needed)),
            _ => None,
        })
        .collect();
    assert_eq!(hits, vec![(target, 1, 3), (target, 2, 3), (target, 3, 3)]);
    assert!(events(&reports).contains(&Event::OrderCompleted {
        order,
        dwarf: DwarfId(0),
        target
    }));
    let changes: Vec<BlockChange> = reports
        .iter()
        .flat_map(|r| r.changed_blocks.clone())
        .collect();
    assert_eq!(
        changes,
        vec![BlockChange {
            pos: target,
            from: Block::cube(BlockKind::Dirt),
            to: Block::ramp(BlockKind::Dirt, Dir::MinusX)
        }]
    );
    // A way down one level: onto the ramp from its top, off it at its foot once that is open.
    sim.order_dig(Pos::new(5, 2, 2)).unwrap();
    run_orders(&mut sim, 400);
    assert_eq!(
        walk(sim.world(), Pos::new(2, 3, 2), Pos::new(5, 2, 2)),
        vec![MoveKind::Walk, MoveKind::RampDown, MoveKind::RampDown]
    );
}

#[test]
fn a_ramp_carved_from_grass_is_dirt_like_a_trench_floor() {
    let mut w = rock_world(2);
    let target = Pos::new(4, 2, 2);
    w.set(target, BlockKind::Grass);
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 3, 2)]);
    sim.order(target, OrderKind::RampDown(Dir::MinusX)).unwrap();
    run_orders(&mut sim, 400);
    assert_eq!(
        sim.world().block(target),
        Block::ramp(BlockKind::Dirt, Dir::MinusX)
    );
    assert_eq!(BlockKind::Rock.cut_into(), BlockKind::Rock);
    assert_eq!(BlockKind::Dirt.cut_into(), BlockKind::Dirt);
}

#[test]
fn ramp_up_carves_a_foot_level_wall_rising_away_and_clears_the_block_above() {
    // A dirt cliff two blocks high from x = 5; the dwarf on the floor in front of it.
    let mut w = rock_world(2);
    for z in 0..16 {
        for x in 5..16 {
            w.set(Pos::new(x, 3, z), BlockKind::Dirt);
            w.set(Pos::new(x, 4, z), BlockKind::Rock);
        }
    }
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 3, 2)]);
    let target = Pos::new(5, 3, 2);
    let head = target.up();
    sim.order(target, OrderKind::RampUp(Dir::PlusX)).unwrap();
    assert_eq!(
        sim.designations().collect::<Vec<_>>(),
        vec![(head, None), (target, Some(Dir::PlusX))],
        "the headroom block is part of the order"
    );
    let reports = run_orders(&mut sim, 600);
    assert_eq!(
        sim.world().block(target),
        Block::ramp(BlockKind::Dirt, Dir::PlusX)
    );
    assert!(sim.world().is_air(head));
    assert_eq!(
        sim.dwarves()[0].pos,
        Pos::new(4, 3, 2),
        "worked from its low end"
    );
    // Headroom first (rock, 5 hits), then the ramp (dirt, 3 hits), one order.
    let hits: Vec<(Pos, u32)> = events(&reports)
        .into_iter()
        .filter_map(|e| match e {
            Event::DigHit { target, hit, .. } => Some((target, hit)),
            _ => None,
        })
        .collect();
    let want: Vec<(Pos, u32)> = (1..=5)
        .map(|h| (head, h))
        .chain((1..=3).map(|h| (target, h)))
        .collect();
    assert_eq!(hits, want);
    let completed = events(&reports)
        .iter()
        .filter(|e| matches!(e, Event::OrderCompleted { .. }))
        .count();
    assert_eq!(completed, 1);
    // The ramp leads up into the rock above the cliff: dig its exit, then walk up.
    sim.order_dig(Pos::new(6, 4, 2)).unwrap();
    run_orders(&mut sim, 600);
    assert_eq!(
        walk(sim.world(), Pos::new(4, 3, 2), Pos::new(6, 4, 2)),
        vec![MoveKind::RampUp, MoveKind::RampUp]
    );
}

#[test]
fn repeated_ramp_down_orders_make_a_sloped_tunnel_with_a_way_back() {
    let w = rock_world(6);
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 7, 2)]);
    // Each ramp is carved from the one above it (or the floor for the first), one level down
    // and one block further each time; the block above each is cleared.
    let ramps: Vec<Pos> = (0..4).map(|k| Pos::new(3 + k, 6 - k, 2)).collect();
    for &r in &ramps {
        sim.order(r, OrderKind::RampDown(Dir::MinusX))
            .unwrap_or_else(|e| panic!("ramp at {r:?}: {e}"));
        run_orders(&mut sim, 800);
        assert_eq!(sim.world().ramp(r), Some(Dir::MinusX));
    }
    let bottom = *ramps.last().unwrap();
    assert_eq!(
        walk(sim.world(), Pos::new(2, 7, 2), bottom),
        vec![MoveKind::RampDown; 4]
    );
    assert_eq!(
        walk(sim.world(), bottom, Pos::new(2, 7, 2)),
        vec![MoveKind::RampUp; 4]
    );
}

#[test]
fn ramp_orders_follow_the_support_and_side_rules() {
    let mut w = rock_world(2);
    for x in 6..16 {
        for z in 5..8 {
            // A wall two blocks high and three thick, from x = 6 and z = 5.
            w.set(Pos::new(x, 3, z), BlockKind::Rock);
            w.set(Pos::new(x, 4, z), BlockKind::Rock);
        }
    }
    w.set(Pos::new(12, 5, 5), BlockKind::Rock); // three high at x = 12, so the tree has a floor
    w.add_object(ObjectKind::Tree, Pos::new(12, 6, 5));
    w.set_ramp(Pos::new(3, 3, 8), BlockKind::Rock, Dir::PlusX);
    w.set(Pos::new(4, 3, 8), BlockKind::Rock);
    w.add_object(ObjectKind::Boulder, Pos::new(9, 3, 2));
    // An overhang: a block with air under it.
    w.set(Pos::new(10, 4, 10), BlockKind::Rock);
    let sim = Sim::with_world(1, w, &[Pos::new(2, 3, 2)]);
    let up = |d| OrderKind::RampUp(d);
    let down = |d| OrderKind::RampDown(d);
    assert_eq!(
        sim.check_order(Pos::new(3, 3, 8), up(Dir::PlusX)),
        Err(DigError::AlreadyRamp)
    );
    assert_eq!(
        sim.check_order(Pos::new(10, 4, 10), up(Dir::PlusX)),
        Err(DigError::NoSupport)
    );
    assert_eq!(
        sim.check_order(Pos::new(4, 0, 4), down(Dir::PlusX)),
        Err(DigError::Undiggable)
    );
    assert_eq!(
        sim.check_order(Pos::new(9, 2, 2), down(Dir::PlusX)),
        Err(DigError::SupportsObject),
        "a boulder stands on it"
    );
    assert_eq!(
        sim.check_order(Pos::new(12, 4, 5), up(Dir::PlusZ)),
        Err(DigError::HeadroomBlocked),
        "the block above carries a tree"
    );
    assert_eq!(
        sim.check_order(Pos::new(4, 5, 4), up(Dir::PlusX)),
        Err(DigError::NotSolid)
    );
    // The low end of a ramp up must be ground the dwarf walks onto it from: rising into the
    // wall works from z = 4, rising the other way (its low end inside the wall) does not.
    assert_eq!(sim.check_order(Pos::new(7, 3, 5), up(Dir::PlusZ)), Ok(()));
    assert_eq!(
        sim.check_order(Pos::new(7, 3, 5), up(Dir::MinusZ)),
        Err(DigError::NoRampSide)
    );
    // A ramp down's high end is one level up: on the open floor any side does.
    for d in Dir::ALL {
        assert_eq!(sim.check_order(Pos::new(4, 2, 2), down(d)), Ok(()), "{d:?}");
    }
    // ...but not towards the wall, whose top is two levels up.
    assert_eq!(
        sim.check_order(Pos::new(7, 2, 4), down(Dir::PlusZ)),
        Err(DigError::NoRampSide)
    );
}

#[test]
fn dig_down_takes_floor_blocks_only() {
    let mut w = rock_world(2);
    w.set(Pos::new(5, 3, 2), BlockKind::Rock);
    w.set(Pos::new(5, 4, 2), BlockKind::Rock);
    let sim = Sim::with_world(1, w, &[Pos::new(2, 3, 2)]);
    assert_eq!(
        sim.check_order(Pos::new(3, 2, 2), OrderKind::DigDown),
        Ok(())
    );
    assert_eq!(
        sim.check_order(Pos::new(5, 3, 2), OrderKind::DigDown),
        Err(DigError::NotFloor),
        "a wall with a block on it"
    );
    assert_eq!(sim.check_order(Pos::new(5, 3, 2), OrderKind::Dig), Ok(()));
}

/// Rock up to y = 5 (floor level 6), a one-deep hole at (3, 5, 2) and, next to it, a pocket at
/// (4, 5, 2) under a roof block: the pocket's only way out is through the hole.
fn pocket_world() -> World {
    let mut w = rock_world(5);
    w.set(Pos::new(3, 5, 2), BlockKind::Air);
    w.set(Pos::new(4, 5, 2), BlockKind::Air);
    w.set(Pos::new(4, 6, 2), BlockKind::Rock);
    w
}

const SURFACE: Pos = Pos::new(2, 6, 2);
const HOLE: Pos = Pos::new(3, 5, 2);
const POCKET: Pos = Pos::new(4, 5, 2);

#[test]
fn an_order_that_would_cut_the_dwarf_off_is_refused() {
    // Digging the hole's floor from the pocket leaves a two-level drop to the surface.
    let floor = HOLE.down();
    for at in [SURFACE, POCKET] {
        let sim = Sim::with_world(1, pocket_world(), &[at]);
        assert!(
            Reach::new(sim.world(), &[at]).contains(SURFACE)
                && Reach::new(sim.world(), &[at]).contains(POCKET)
        );
        assert_eq!(
            sim.check_order(floor, OrderKind::Dig),
            Err(DigError::WouldTrap),
            "dwarf at {at:?}"
        );
        assert_eq!(
            sim.check_order(floor, OrderKind::DigDown),
            Err(DigError::WouldTrap)
        );
    }
    // Digging out the lower of two ramps the dwarf came down by, from the landing at their foot:
    // a rise of two levels is left between him and the upper ramp.
    let mut w = rock_world(5);
    w.set_ramp(Pos::new(3, 5, 2), BlockKind::Rock, Dir::MinusX);
    w.set(Pos::new(4, 5, 2), BlockKind::Air);
    w.set_ramp(Pos::new(4, 4, 2), BlockKind::Rock, Dir::MinusX);
    w.set(Pos::new(5, 4, 2), BlockKind::Air);
    let at = Pos::new(5, 4, 2);
    let sim = Sim::with_world(1, w, &[at]);
    assert!(Reach::new(sim.world(), &[at]).contains(SURFACE));
    assert_eq!(
        sim.check_order(Pos::new(4, 4, 2), OrderKind::Dig),
        Err(DigError::WouldTrap)
    );
    // The same ramp seen from the top (the dwarf on the surface) is refused as well: done from
    // the upper ramp, it would cut him off from the landing he can walk to now.
    let sim = Sim::with_world(1, sim.world().clone(), &[SURFACE]);
    assert_eq!(
        sim.check_order(Pos::new(4, 4, 2), OrderKind::Dig),
        Err(DigError::WouldTrap)
    );
}

#[test]
fn orders_that_keep_a_way_back_are_allowed() {
    // A one-deep hole next to the dwarf: he can climb in and out.
    let sim = Sim::with_world(1, rock_world(5), &[SURFACE]);
    assert_eq!(sim.check_order(HOLE, OrderKind::DigDown), Ok(()));
    // Widening the pocket, or opening its roof to the sky.
    let sim = Sim::with_world(1, pocket_world(), &[POCKET]);
    assert_eq!(
        sim.check_order(POCKET.offset(1, 0, 0), OrderKind::Dig),
        Ok(())
    );
    assert_eq!(sim.check_order(POCKET.up(), OrderKind::Dig), Ok(()));
    // Digging the floor under the cell the dwarf stands in, from beside it: that cell is no
    // longer ground, the rest stays connected.
    let sim = Sim::with_world(1, rock_world(5), &[SURFACE]);
    assert_eq!(sim.check_order(SURFACE.down(), OrderKind::Dig), Ok(()));
}

#[test]
fn a_trap_made_since_the_order_was_given_fails_it_when_taken() {
    // The trapping order is put in the queue through a save edit (it is refused up front).
    let sim = Sim::with_world(1, pocket_world(), &[POCKET]);
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    json["sim"]["tasks"] = serde_json::json!([
        {"id": 5, "target": {"x": 3, "y": 4, "z": 2}, "kind": "Dig", "priority": 4}
    ]);
    json["sim"]["next_order"] = serde_json::json!(6);
    let mut sim = Sim::load_json(&json.to_string()).unwrap();
    let evs = events(&[sim.tick()]);
    assert!(evs.contains(&Event::OrderFailed {
        order: OrderId(5),
        target: Pos::new(3, 4, 2),
        reason: DigError::WouldTrap
    }));
    assert!(sim.world().is_full(Pos::new(3, 4, 2)));
}

/// A sim with a ramp-down order queued behind a ramp-up order that is mid-way through its
/// headroom block.
fn sim_mid_ramp_up() -> Sim {
    let mut w = rock_world(2);
    for z in 0..16 {
        for x in 6..16 {
            w.set(Pos::new(x, 3, z), BlockKind::Rock);
            w.set(Pos::new(x, 4, z), BlockKind::Dirt);
        }
    }
    let mut sim = Sim::with_world(9, w, &[Pos::new(2, 3, 2)]);
    sim.order(Pos::new(6, 3, 2), OrderKind::RampUp(Dir::PlusX))
        .unwrap();
    sim.order(Pos::new(3, 2, 5), OrderKind::RampDown(Dir::PlusZ))
        .unwrap();
    while !sim
        .tick()
        .events
        .iter()
        .any(|e| matches!(e, Event::DigHit { hit: 1, .. }))
    {}
    sim.tick();
    sim
}

#[test]
fn saves_keep_ramp_orders_and_jobs_and_continue_identically() {
    let mut sim = sim_mid_ramp_up();
    assert!(
        sim.dwarves()[0].ticks_to_next_hit().is_some(),
        "saved mid-dig"
    );
    let json = sim.save_json();
    assert!(
        json.contains(&format!("\"format\":{SAVE_FORMAT}"))
            && json.contains("RampUp")
            && json.contains("RampDown")
    );
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loaded.save_json(), json);
    let a = run_orders(&mut sim, 1000);
    let b = run_orders(&mut loaded, 1000);
    assert_eq!(a, b);
    assert_eq!(sim, loaded);
    assert_eq!(sim.world().ramp(Pos::new(6, 3, 2)), Some(Dir::PlusX));
    assert_eq!(sim.world().ramp(Pos::new(3, 2, 5)), Some(Dir::PlusZ));
}

#[test]
fn same_orders_give_the_same_state() {
    let play = || {
        let mut sim = sim_mid_ramp_up();
        let mut log = run_orders(&mut sim, 1000);
        sim.order(Pos::new(7, 4, 2), OrderKind::Dig).unwrap();
        sim.order(Pos::new(3, 2, 9), OrderKind::RampDown(Dir::MinusZ))
            .unwrap();
        log.extend(run_orders(&mut sim, 1000));
        (sim.save_json(), log)
    };
    assert_eq!(play(), play());
}

#[test]
fn raycast_below_ignores_blocks_above_the_level() {
    // Rock up to y = 5 with a tunnel along x at y = 3, z = 4.
    let mut w = rock_world(5);
    for x in 0..16 {
        w.set(Pos::new(x, 3, 4), BlockKind::Air);
    }
    let down = [0.0, -1.0, 0.0];
    let above = |x: f32, z: f32| [x, 20.0, z];
    let hit = w.raycast(above(6.5, 4.5), down, 100.0).unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(6, 5, 4), Pos::new(0, 1, 0))
    );
    // Cut 0.4 into level 3: the tunnel's floor, and the cut top of the rock beside it.
    let cut = 3.4;
    let hit = w.raycast_below(above(6.5, 4.5), down, 100.0, cut).unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(6, 2, 4), Pos::new(0, 1, 0))
    );
    let hit = w.raycast_below(above(6.5, 6.5), down, 100.0, cut).unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(6, 3, 6), Pos::new(0, 1, 0))
    );
    // The isometric camera (looking towards +x, -z) sees the tunnel floor beyond the cut wall on
    // its side: 0.4 deep, that wall hides the 0.4 of the floor next to it.
    let s = 1.0 / 3f32.sqrt();
    let dir = [s, -s, -s];
    let ray_to = |p: [f32; 3]| -> [f32; 3] { std::array::from_fn(|a| p[a] - dir[a] * 40.0) };
    let hit = w
        .raycast_below(ray_to([6.5, 3.0, 4.3]), dir, 100.0, cut)
        .unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(6, 2, 4), Pos::new(0, 1, 0))
    );
    let hit = w
        .raycast_below(ray_to([6.5, 3.0, 4.8]), dir, 100.0, cut)
        .unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(6, 3, 5), Pos::new(0, 1, 0))
    );
    // A ramp at the level, rising towards +x: its cut part (along > 0.4) is hit at the cut, its
    // slope below it on the slope.
    w.set_ramp(Pos::new(9, 3, 4), BlockKind::Rock, Dir::PlusX);
    let hit = w.raycast_below(above(9.8, 4.5), down, 100.0, cut).unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(9, 3, 4), Pos::new(0, 1, 0))
    );
    let hit = w.raycast_below(above(9.2, 4.5), down, 100.0, cut).unwrap();
    assert_eq!(hit.block, Pos::new(9, 3, 4));
    assert_eq!(w.raycast_below(above(9.2, 4.5), down, 100.0, 0.0), None);
}

// --- stairs (a ramp tool's drag) ----------------------------------------------------------------

/// Runs the orders out like `run_orders`, and gives the lowest and highest level a dwarf stood on.
fn run_stair(sim: &mut Sim, max: u32) -> (i32, i32) {
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    while sim.designated_blocks().next().is_some() {
        assert!(
            sim.tick_count() < u64::from(max),
            "orders not done after {max} ticks"
        );
        sim.tick();
        for d in sim.dwarves() {
            (low, high) = (low.min(d.pos.y), high.max(d.pos.y));
        }
    }
    (low, high)
}

/// A straight stair of `n` steps of `kind` from `start` (`OrderKind::stair_step`).
fn line(start: Pos, kind: OrderKind, n: i32) -> Vec<(Pos, OrderKind)> {
    (0..n)
        .map(|i| (kind.stair_step(start, i).unwrap(), kind))
        .collect()
}

/// The blocks a stair's steps were tried on, and whether each was ordered.
fn tried(results: &[(Pos, Result<OrderId, DigError>)]) -> Vec<(Pos, Result<(), DigError>)> {
    (results.iter()).map(|&(p, r)| (p, r.map(|_| ()))).collect()
}

/// Five ramps down into solid rock from the surface, ordered in one go (the stair tool): each one level lower and
/// one block further east, rising west (towards the start). Only the first is in reach now: the
/// others are worked from the ramp before them, so a click on them is refused, and the stair
/// takes them all. Dug out, a dwarf walks from the floor at the top down every ramp to the last,
/// and back up.
#[test]
fn a_stair_down_is_ordered_whole_and_walked_from_top_to_bottom() {
    let mut sim = Sim::with_world(1, rock_world(7), &[Pos::new(1, 8, 5)]);
    let kind = OrderKind::RampDown(Dir::MinusX);
    let start = Pos::new(3, 7, 5);
    let steps: Vec<Pos> = (0..5).map(|i| Pos::new(3 + i, 7 - i, 5)).collect();
    assert_eq!(sim.check_order(steps[1], kind), Err(DigError::NoRampSide));
    let results = sim.order_stair(&line(start, kind, 5));
    assert_eq!(
        tried(&results),
        steps.iter().map(|&p| (p, Ok(()))).collect::<Vec<_>>()
    );
    let (low, _) = run_stair(&mut sim, 4000);
    for &p in &steps {
        assert_eq!(sim.world().ramp(p), Some(Dir::MinusX), "{p:?}");
        assert!(sim.world().is_air(p.up()), "{p:?} has headroom");
    }
    assert_eq!(
        low, 4,
        "the dwarf carved the last ramp from the one before it"
    );
    let (top, bottom) = (Pos::new(2, 8, 5), steps[4]);
    assert_eq!(walk(sim.world(), top, bottom), vec![MoveKind::RampDown; 5]);
    assert_eq!(walk(sim.world(), bottom, top), vec![MoveKind::RampUp; 5]);
}

/// Five ramps up into a cliff five blocks high, from its foot: each one level higher and one block
/// further in, rising east. The last one's high end is the cliff's top: a dwarf walks from the
/// foot up the stair onto the top, and back down. A sixth step would be open air: the stair stops
/// there.
#[test]
fn a_stair_up_climbs_a_cliff_from_its_foot_to_its_top() {
    let mut w = rock_world(2);
    for x in 6..16 {
        for z in 0..16 {
            for y in 3..=7 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    let kind = OrderKind::RampUp(Dir::PlusX);
    let start = Pos::new(6, 3, 5);
    let steps: Vec<Pos> = (0..5).map(|i| Pos::new(6 + i, 3 + i, 5)).collect();
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 3, 5)]);
    let six = sim.clone().order_stair(&line(start, kind, 6));
    assert_eq!(six.len(), 6);
    assert_eq!(
        tried(&six)[5],
        (Pos::new(11, 8, 5), Err(DigError::NotSolid))
    );
    let results = sim.order_stair(&line(start, kind, 5));
    assert_eq!(
        tried(&results),
        steps.iter().map(|&p| (p, Ok(()))).collect::<Vec<_>>()
    );
    let (_, high) = run_stair(&mut sim, 6000);
    for &p in &steps {
        assert_eq!(sim.world().ramp(p), Some(Dir::PlusX), "{p:?}");
        assert!(sim.world().is_air(p.up()), "{p:?} has headroom");
    }
    assert_eq!(
        high, 6,
        "the dwarf carved the last ramp from the one before it"
    );
    let (foot, top) = (Pos::new(5, 3, 5), Pos::new(11, 8, 5));
    assert_eq!(walk(sim.world(), foot, top), vec![MoveKind::RampUp; 6]);
    assert_eq!(walk(sim.world(), top, foot), vec![MoveKind::RampDown; 6]);
}

/// A stair stops at its first step refused, whatever comes after: the steps before it are
/// ordered, none after it is tried. Open air the colony knows (a shaft from the surface), a ramp
/// there already, a tree on the headroom's floor, the bottom of the world, its edge.
#[test]
fn a_stair_stops_at_its_first_step_refused() {
    let kind = OrderKind::RampDown(Dir::MinusX);
    let step = |i: i32| Pos::new(3 + i, 7 - i, 5);
    let shaft = |w: &mut World, bottom: i32| {
        for y in bottom..=7 {
            w.set(Pos::new(6, y, 5), BlockKind::Air);
        }
    };
    let mut open = rock_world(7);
    shaft(&mut open, 4);
    let mut ramp = rock_world(7);
    shaft(&mut ramp, 5);
    ramp.set_ramp(step(3), BlockKind::Rock, Dir::PlusX);
    let mut tree = rock_world(7);
    tree.add_object(ObjectKind::Tree, Pos::new(4, 8, 5));
    let cases = [
        ("open air", open, Pos::new(3, 7, 5), 3, DigError::NotSolid),
        ("a ramp", ramp, Pos::new(3, 7, 5), 3, DigError::AlreadyRamp),
        (
            "a tree",
            tree,
            Pos::new(3, 7, 5),
            1,
            DigError::HeadroomBlocked,
        ),
        (
            "the bottom",
            rock_world(3),
            Pos::new(3, 3, 5),
            3,
            DigError::Undiggable,
        ),
        (
            "the edge",
            rock_world(7),
            Pos::new(13, 7, 5),
            3,
            DigError::OutOfBounds,
        ),
    ];
    for (what, world, start, stop, reason) in cases {
        let mut sim = Sim::with_world(1, world, &[Pos::new(1, start.y + 1, 5)]);
        let results = sim.order_stair(&line(start, kind, 6));
        let expected: Vec<(Pos, Result<(), DigError>)> = (0..=stop)
            .map(|i| {
                (
                    start.offset(i, -i, 0),
                    if i == stop { Err(reason) } else { Ok(()) },
                )
            })
            .collect();
        assert_eq!(tried(&results), expected, "{what}");
        assert_eq!(sim.tasks().len(), stop as usize, "{what}");
    }
}

// --- spiral stairs ------------------------------------------------------------------------------

/// Why a spiral stair goes round a pillar on 3 x 3 and not on 2 x 2: four ramps on a 2 x 2
/// footprint, each a quarter turn on (clockwise) and one level below the one before, cannot be
/// walked from the top to the bottom, whichever way each one rises (all 256 ways). A ramp is
/// walked only end to end (its sides are slopes, which meet only a ramp beside it rising alike),
/// and in a 2 x 2 a cell's two neighbours in it are on sides at right angles: every ramp's other
/// end opens on the rock outside.
#[test]
fn a_two_by_two_helix_of_ramps_cannot_be_walked() {
    let cells = [(5, 5), (6, 5), (6, 6), (5, 6)];
    let (start, top) = (Pos::new(1, 11, 1), Pos::new(5, 10, 5));
    let mut entered = 0;
    for ways in 0..256_usize {
        let mut w = rock_world(10);
        for (k, &(x, z)) in cells.iter().enumerate() {
            let p = Pos::new(x, 10 - k as i32, z);
            w.set_ramp(p, BlockKind::Rock, Dir::ALL[(ways >> (2 * k)) & 3]);
            w.set(p.up(), BlockKind::Air);
        }
        let bottom = Pos::new(5, 7, 6);
        assert_eq!(find_path(&w, start, &[bottom]), None, "{ways}");
        entered += usize::from(find_path(&w, start, &[top]).is_some());
    }
    assert!(entered > 0, "the top ramp is walked onto, some ways");
}

/// A spiral of `levels` ramps of `kind` from `start` (`OrderKind::spiral`), split into its ramps
/// and its landings.
fn spiral(start: Pos, kind: OrderKind, levels: i32) -> (Vec<(Pos, OrderKind)>, Vec<Pos>, Vec<Pos>) {
    let steps = kind.spiral(start, levels).unwrap();
    let (ramps, landings): (Vec<_>, Vec<_>) = steps.iter().partition(|(_, k)| k.ramp().is_some());
    let blocks = |v: Vec<&(Pos, OrderKind)>| v.into_iter().map(|&(p, _)| p).collect::<Vec<_>>();
    (steps.clone(), blocks(ramps), blocks(landings))
}

/// A spiral dug: every ramp a ramp rising the way it was ordered with its headroom clear (no
/// later step filled it), every landing a floor, all on the 3 x 3 round `pillar`, left whole.
fn assert_spiral_dug(sim: &Sim, steps: &[(Pos, OrderKind)], pillar: (i32, i32)) {
    let w = sim.world();
    for &(p, kind) in steps {
        match kind.ramp() {
            Some(rise) => {
                assert_eq!(w.ramp(p), Some(rise), "{p:?}");
                assert!(w.is_standable(p), "{p:?} has headroom");
            }
            None => assert!(w.is_floor(p), "{p:?} is a landing"),
        }
        let (dx, dz) = (p.x - pillar.0, p.z - pillar.1);
        assert!(
            dx.abs() <= 1 && dz.abs() <= 1 && (dx, dz) != (0, 0),
            "{p:?}"
        );
        assert!(w.is_full(Pos::new(pillar.0, p.y, pillar.1)), "the pillar");
    }
}

/// Eight levels of spiral stair down into solid rock from the surface, ordered in one go: a ramp
/// down rising west on (5, 10, 5), then a landing and a ramp a quarter turn on, clockwise, one
/// level lower each, round the pillar at (5, 6). Only the first ramp and its landing are in
/// reach now; the stair takes the rest as the steps before them make them reachable. Dug, a dwarf
/// walks from the floor at the top down every ramp and landing to the last ramp, and back up.
#[test]
fn a_spiral_down_is_ordered_whole_and_walked_from_top_to_bottom() {
    let mut sim = Sim::with_world(1, rock_world(10), &[Pos::new(1, 11, 5)]);
    let (steps, ramps, landings) = spiral(Pos::new(5, 10, 5), OrderKind::RampDown(Dir::MinusX), 8);
    assert_eq!((ramps.len(), landings.len()), (8, 7));
    assert_eq!(
        (ramps.iter().map(|p| p.y)).collect::<Vec<_>>(),
        [10, 9, 8, 7, 6, 5, 4, 3]
    );
    assert_eq!(
        sim.check_order(steps[2].0, steps[2].1),
        Err(DigError::NoRampSide)
    );
    let results = sim.order_stair(&steps);
    assert_eq!(
        tried(&results),
        steps.iter().map(|&(p, _)| (p, Ok(()))).collect::<Vec<_>>()
    );
    let (low, _) = run_stair(&mut sim, 12000);
    assert_spiral_dug(&sim, &steps, (5, 6));
    assert_eq!(
        low, 4,
        "the dwarf carved the last ramp from the landing before it, one level up"
    );
    let (top, bottom) = (Pos::new(4, 11, 5), ramps[7]);
    assert_eq!(walk(sim.world(), top, bottom), vec![MoveKind::RampDown; 15]);
    assert_eq!(walk(sim.world(), bottom, top), vec![MoveKind::RampUp; 15]);
}

/// Eight levels of spiral stair up from a dwarf shut in one cell at level 1, deep in the rock, to
/// the surface at level 9: a ramp up rising east on (5, 1, 5), then landings and ramps clockwise,
/// one level higher each; the last ramp's high end is the surface. Dug, a dwarf walks from the
/// cell at the bottom up onto the surface, and back down.
#[test]
fn a_spiral_up_climbs_from_deep_rock_to_the_surface() {
    let mut w = rock_world(8);
    let foot = Pos::new(4, 1, 5);
    w.set(foot, BlockKind::Air);
    let mut sim = Sim::with_world(1, w, &[foot]);
    let (steps, ramps, _) = spiral(Pos::new(5, 1, 5), OrderKind::RampUp(Dir::PlusX), 8);
    let results = sim.order_stair(&steps);
    assert_eq!(
        tried(&results),
        steps.iter().map(|&(p, _)| (p, Ok(()))).collect::<Vec<_>>()
    );
    let (_, high) = run_stair(&mut sim, 12000);
    assert_spiral_dug(&sim, &steps, (5, 6));
    assert_eq!(ramps[7].y, 8);
    assert_eq!(
        high, 8,
        "the dwarf carved the last ramp from the landing before it"
    );
    let top = Pos::new(4, 9, 5);
    assert_eq!(walk(sim.world(), foot, top), vec![MoveKind::RampUp; 16]);
    assert_eq!(walk(sim.world(), top, foot), vec![MoveKind::RampDown; 16]);
}

/// A spiral stops at its first step refused, ramp or landing, as a straight stair: the steps
/// before it are ordered, none after it is tried. Open air the colony knows (a shaft from the
/// surface where the second ramp goes), a tree over the first landing, the bottom of the world.
#[test]
fn a_spiral_stops_at_its_first_step_refused() {
    let kind = OrderKind::RampDown(Dir::MinusX);
    let mut open = rock_world(10);
    for y in 8..=10 {
        open.set(Pos::new(6, y, 6), BlockKind::Air);
    }
    let mut tree = rock_world(10);
    tree.add_object(ObjectKind::Tree, Pos::new(6, 11, 5));
    let cases = [
        ("open air", open, 10, 2, DigError::NotSolid),
        ("a tree", tree, 10, 1, DigError::UnderTree),
        ("the bottom", rock_world(3), 3, 6, DigError::Undiggable),
    ];
    for (what, world, y, stop, reason) in cases {
        let mut sim = Sim::with_world(1, world, &[Pos::new(1, y + 1, 5)]);
        let (steps, _, _) = spiral(Pos::new(5, y, 5), kind, 8);
        let results = sim.order_stair(&steps);
        let expected: Vec<(Pos, Result<(), DigError>)> = (0..=stop)
            .map(|i| (steps[i].0, if i == stop { Err(reason) } else { Ok(()) }))
            .collect();
        assert_eq!(tried(&results), expected, "{what}");
        assert_eq!(sim.tasks().len(), stop, "{what}");
    }
}

// --- drag previews (`Sim::check_area`, `Sim::check_stair`) --------------------------------------

/// A drag's preview answers what releasing it orders: over random rectangles of each dig tool
/// and random stairs and spirals, near the dwarves and at their levels, on a mountainside whose
/// colony digs some of them out between rounds, `check_area` and `check_stair` give exactly what
/// `order_area` and `order_stair` give on a copy of the sim. An area's first wave is a click on
/// each block in turn: its tasks start with those `order` gives one by one, in the same order.
#[test]
fn drag_previews_answer_what_the_orders_give() {
    let mut sim = Sim::with_dwarves(11, 3);
    let size = sim.world().size();
    let mut seed: u64 = 0x5eed;
    let mut next = |n: i32| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) % n as u64) as i32
    };
    let (mut areas, mut stairs, mut given) = (0, 0, 0);
    for round in 0..8 {
        let reaches = sim.reaches();
        for _ in 0..12 {
            let d = sim.dwarves()[next(3) as usize].pos;
            let kind = [OrderKind::Dig, OrderKind::DigDown, OrderKind::Fell][next(3) as usize];
            let y = match kind {
                OrderKind::DigDown => d.y - 1,
                _ => d.y + next(3) - 1,
            };
            let (x0, z0) = (d.x + next(17) - 8, d.z + next(17) - 8);
            let (w, h) = (1 + next(10), 1 + next(10));
            let targets: Vec<Pos> = (z0..z0 + h)
                .flat_map(|z| (x0..x0 + w).map(move |x| Pos::new(x, y, z)))
                .filter(|&p| sim.world().in_bounds(p))
                .collect();
            let checked = sim.check_area(&targets, kind, &reaches);
            let mut ordered = sim.clone();
            let results: Vec<Result<(), DigError>> = (ordered.order_area(&targets, kind))
                .into_iter()
                .map(|r| r.map(|_| ()))
                .collect();
            let when = format!("round {round}, {kind:?} over {w} x {h} at {x0},{y},{z0}");
            assert_eq!(checked, results, "{when}");
            let mut clicked = sim.clone();
            for (&p, area) in targets.iter().zip(&results) {
                match clicked.order(p, kind) {
                    Ok(_) => assert_eq!(*area, Ok(()), "{when}, {p:?}"),
                    Err(DigError::Unreachable) => {}
                    Err(e) => assert_eq!(*area, Err(e), "{when}, {p:?}"),
                }
            }
            let first = |s: &Sim| -> Vec<(Pos, OrderKind)> {
                (s.tasks().iter()).map(|t| (t.target, t.kind)).collect()
            };
            let clicks = first(&clicked);
            assert_eq!(first(&ordered)[..clicks.len()], clicks[..], "{when}");
            areas += targets.len();
        }
        for _ in 0..8 {
            let d = sim.dwarves()[next(3) as usize].pos;
            let rise = Dir::ALL[next(4) as usize];
            let (kind, y) = match next(2) {
                0 => (OrderKind::RampDown(rise), d.y - 1),
                _ => (OrderKind::RampUp(rise), d.y),
            };
            let start = Pos::new(d.x + next(9) - 4, y, d.z + next(9) - 4);
            let steps = match next(2) {
                0 => (0..2 + next(6))
                    .map(|i| (kind.stair_step(start, i).unwrap(), kind))
                    .collect(),
                _ => kind.spiral(start, 2 + next(4)).unwrap(),
            };
            if !steps.iter().all(|&(p, _)| sim.world().in_bounds(p)) {
                continue;
            }
            let checked = sim.check_stair(&steps, &reaches);
            let ordered = sim.clone().order_stair(&steps);
            assert_eq!(checked, tried(&ordered), "round {round}, {steps:?}");
            stairs += 1;
        }
        // Give some of it for real, and let the colony dig a while.
        let d = sim.dwarves()[0].pos;
        let room: Vec<Pos> = (-3..=3)
            .flat_map(|z| (-3..=3).map(move |x| Pos::new(d.x + 4 + x, d.y - 1, d.z + z)))
            .filter(|&p| p.x < size.x && p.z < size.z && p.x >= 0 && p.z >= 0)
            .collect();
        given += (sim.order_area(&room, OrderKind::DigDown).iter())
            .filter(|r| r.is_ok())
            .count();
        for _ in 0..300 {
            sim.tick();
        }
    }
    assert!(
        areas > 1000 && stairs > 20 && given > 0,
        "{areas} {stairs} {given}"
    );
}
