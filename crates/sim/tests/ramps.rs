//! Ramps, move kinds and climbing: generation, path finding, timing, digging, saves.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use terrier_sim::path::{Reach, feet_position, find_path, move_between, moves};
use terrier_sim::worldgen::{DEFAULT_SIZE, generate, in_row_or_path};
use terrier_sim::*;

/// 16 x 8 x 16 rock up to y = 2 (dwarves stand at y = 3), and from x = 6 on a step one block
/// higher (they stand at y = 4 there).
fn step_world() -> World {
    let mut w = World::new(Pos::new(16, 8, 16));
    for z in 0..16 {
        for x in 0..16 {
            let top = if x >= 6 { 3 } else { 2 };
            for y in 0..=top {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}

/// `step_world` with a grass ramp at the foot of the step on row `z`, rising towards +x.
fn ramp_world(z: i32) -> World {
    let mut w = step_world();
    w.set_ramp(Pos::new(5, 3, z), BlockKind::Grass, Dir::PlusX);
    w
}

/// Kinds of the moves along a path.
fn kinds(world: &World, start: Pos, path: &[Pos]) -> Vec<MoveKind> {
    let mut from = start;
    path.iter()
        .map(|&to| {
            let kind = move_between(world, from, to).expect("path moves are moves");
            from = to;
            kind
        })
        .collect()
}

/// Runs `ticks` ticks and returns every move made, from the first moving dwarf after each tick:
/// (kind, from, to, ticks it lasted). Moves still under way at the end are left out.
fn move_log(sim: &mut Sim, ticks: u32) -> Vec<(MoveKind, Pos, Pos, u64)> {
    let mut log = Vec::new();
    let mut current: Option<(Movement, u64)> = None;
    for _ in 0..ticks {
        let report = sim.tick();
        let now = sim.dwarves().iter().find_map(|d| d.movement());
        if let Some((m, started)) = current
            && now.is_none_or(|n| (n.from, n.to) != (m.from, m.to))
        {
            log.push((m.kind, m.from, m.to, report.tick - started));
            current = None;
        }
        if let Some(n) = now {
            if current.is_none() {
                assert_eq!(n.elapsed, 0, "a move is reported from its first tick");
                current = Some((n, report.tick));
            }
            let (m, started) = current.unwrap();
            assert_eq!(n.kind, m.kind, "a move keeps its kind");
            assert_eq!(
                n.elapsed as u64,
                report.tick - started,
                "progress counts ticks"
            );
            assert!(n.progress() < 1.0);
        }
    }
    log
}

// --- generation -------------------------------------------------------------------------------

#[test]
fn generated_ramps_join_two_floors_one_level_apart() {
    for seed in [42, 7, 1234] {
        let g = generate(seed, DEFAULT_SIZE, true);
        let w = &g.world;
        let ramps: Vec<(Pos, Dir)> = w.ramps().collect();
        assert!(ramps.len() >= 40, "seed {seed}: only {} ramps", ramps.len());
        let (mut rock, mut grass, mut in_a_row) = (0, 0, 0);
        for &(r, d) in &ramps {
            assert!(w.is_full(r.down()), "{r:?} rests on a cube");
            assert!(w.is_full(d.step(r, 0)), "{r:?} leans on a cube");
            assert!(w.is_air(r.up()), "{r:?} has headroom");
            let foot = d.opposite().step(r, 0);
            let top = d.step(r, 1);
            assert!(
                w.is_floor(foot) && w.is_floor(top),
                "{r:?} leads from floor to floor"
            );
            assert_eq!(move_between(w, foot, r), Some(MoveKind::RampUp));
            assert_eq!(move_between(w, r, top), Some(MoveKind::RampUp));
            assert_eq!(move_between(w, top, r), Some(MoveKind::RampDown));
            assert_eq!(move_between(w, r, foot), Some(MoveKind::RampDown));
            assert!(w.object_at(foot).is_none() && w.object_at(top).is_none());
            match w.get(r) {
                BlockKind::Rock => rock += 1,
                BlockKind::Grass => grass += 1,
                k => panic!("{r:?} is a {k:?} ramp"),
            }
            assert_eq!(w.get(r), w.get(r.down()), "made of what it rests on");
            let (dx, dz) = d.delta();
            if [(dz, dx), (-dz, -dx)]
                .iter()
                .any(|&(sx, sz)| w.ramp(r.offset(sx, 0, sz)) == Some(d))
            {
                in_a_row += 1;
            }
        }
        println!(
            "seed {seed}: {} ramps, {rock} rock, {grass} grass, {in_a_row} beside one facing the same way",
            ramps.len()
        );
        assert!(
            rock > 0 && grass > 0,
            "seed {seed}: {rock} rock, {grass} grass ramps"
        );
        // Most ramps are part of a wider slope, not lone wedges.
        assert!(
            in_a_row * 10 >= ramps.len() * 6,
            "seed {seed}: {in_a_row} of {} ramps have a neighbour facing the same way",
            ramps.len()
        );
    }
}

#[test]
fn rock_ramps_are_in_rows_or_paths() {
    for seed in [42, 7, 1234] {
        let w = generate(seed, DEFAULT_SIZE, true).world;
        let rock: Vec<(Pos, Dir)> = w
            .ramps()
            .filter(|&(r, _)| w.get(r) == BlockKind::Rock)
            .collect();
        assert!(!rock.is_empty(), "seed {seed}: no rock ramps left");
        for (r, d) in rock {
            assert!(
                in_row_or_path(&w, r, d),
                "seed {seed}: lone rock ramp at {r:?}"
            );
        }
    }
}

/// Columns (x, z) with a standable cell a dwarf at `spawn` can reach.
fn reached_columns(w: &World, spawn: Pos) -> BTreeSet<(i32, i32)> {
    let reach = Reach::new(w, &[spawn]);
    let s = w.size();
    let mut out = BTreeSet::new();
    for y in 0..s.y {
        for z in 0..s.z {
            for x in 0..s.x {
                let p = Pos::new(x, y, z);
                if w.is_standable(p) && reach.contains(p) {
                    out.insert((x, z));
                }
            }
        }
    }
    out
}

#[test]
fn ramps_cut_off_no_ground() {
    for seed in [42, 7, 1234] {
        let g = generate(seed, DEFAULT_SIZE, true);
        let with = reached_columns(&g.world, g.spawn);
        // The same land with every ramp back to a plain step (climbed instead).
        let mut flat = g.world.clone();
        let ramps: Vec<Pos> = flat.ramps().map(|(p, _)| p).collect();
        for p in ramps {
            flat.set(p, BlockKind::Air);
        }
        let without = reached_columns(&flat, g.spawn);
        let lost: Vec<_> = without.difference(&with).collect();
        assert!(lost.is_empty(), "seed {seed}: ramps cut off {lost:?}");
        // The mountain is cut off from the lowland by its cliff (dig to get up); on it, from its
        // highest standable cell, ramps cut off nothing either.
        let s = g.world.size();
        let high = (0..s.y)
            .rev()
            .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
            .find(|&p| g.world.is_standable(p) && flat.is_standable(p))
            .unwrap();
        let (up_with, up_without) = (
            reached_columns(&g.world, high),
            reached_columns(&flat, high),
        );
        let gone: Vec<_> = up_without.difference(&up_with).collect();
        assert!(
            gone.is_empty(),
            "seed {seed}: ramps cut off {gone:?} on the mountain"
        );
        println!(
            "seed {seed}: from the mountain top {high:?}: {} columns reached, {} without ramps",
            up_with.len(),
            up_without.len()
        );
        // Rock-topped columns (the mountain, past its cliff) reached: no fewer than without ramps.
        let rock = |w: &World, c: &(i32, i32)| {
            let y = (0..w.size().y)
                .rev()
                .find(|&y| w.is_full(Pos::new(c.0, y, c.1)))
                .unwrap();
            w.get(Pos::new(c.0, y, c.1)) == BlockKind::Rock
        };
        let (rock_with, rock_without) = (
            with.iter().filter(|c| rock(&g.world, c)).count(),
            without.iter().filter(|c| rock(&flat, c)).count(),
        );
        println!(
            "seed {seed}: {} of {} columns reached ({rock_with} rock-topped), {} without ramps ({rock_without}); {} ramps",
            with.len(),
            g.world.size().x * g.world.size().z,
            without.len(),
            g.world.ramps().count()
        );
    }
}

#[test]
fn paths_are_the_cheapest_by_move_cost() {
    // Plain Dijkstra over the same moves: the search's answer costs exactly as much.
    let g = generate(42, DEFAULT_SIZE, true);
    let w = &g.world;
    let cost_of = |start: Pos, path: &[Pos]| -> u32 {
        let mut at = start;
        path.iter()
            .map(|&n| {
                let k = move_between(w, at, n).unwrap();
                at = n;
                k.cost()
            })
            .sum()
    };
    let mut best: HashMap<Pos, u32> = HashMap::new();
    let mut open = BinaryHeap::from([Reverse((0u32, g.spawn))]);
    while let Some(Reverse((c, p))) = open.pop() {
        if best.contains_key(&p) {
            continue;
        }
        best.insert(p, c);
        for (n, k) in moves(w, p) {
            if !best.contains_key(&n) {
                open.push(Reverse((c + k.cost(), n)));
            }
        }
    }
    let mut goals: Vec<(&Pos, &u32)> = best.iter().collect();
    goals.sort();
    let (mut ramp_paths, mut checked) = (0, 0);
    for &(&goal, &c) in goals.iter().step_by(23) {
        let path = find_path(w, g.spawn, &[goal]).unwrap();
        assert_eq!(
            cost_of(g.spawn, &path),
            c,
            "path to {goal:?} is not the cheapest"
        );
        ramp_paths += kinds(w, g.spawn, &path)
            .iter()
            .any(|k| matches!(k, MoveKind::RampUp | MoveKind::RampDown))
            as u32;
        checked += 1;
    }
    println!("{checked} paths checked, {ramp_paths} of them over ramps");
    assert!(
        checked > 20 && ramp_paths > 0,
        "{checked} paths, {ramp_paths} over ramps"
    );
}

#[test]
fn cliffs_stay_cliffs() {
    let g = generate(42, DEFAULT_SIZE, true);
    let w = &g.world;
    let s = w.size();
    let top = |x: i32, z: i32| {
        (0..s.y)
            .rev()
            .find(|&y| w.is_full(Pos::new(x, y, z)))
            .unwrap()
    };
    // No ramp rises towards a drop of two blocks or more between neighbouring columns.
    let mut cliffs = 0;
    for z in 0..s.z {
        for x in 1..s.x {
            let (a, b) = (top(x - 1, z), top(x, z));
            if (a - b).abs() >= 2 {
                cliffs += 1;
                let (low_x, low_y, up) = if a < b {
                    (x - 1, a, Dir::PlusX)
                } else {
                    (x, b, Dir::MinusX)
                };
                assert_ne!(w.ramp(Pos::new(low_x, low_y + 1, z)), Some(up));
            }
        }
    }
    assert!(cliffs >= 20, "only {cliffs} cliff edges");
}

// --- moves and path finding -------------------------------------------------------------------

#[test]
fn feet_follow_the_ramp_slope() {
    let w = ramp_world(0);
    let (foot, ramp, top) = (Pos::new(4, 3, 0), Pos::new(5, 3, 0), Pos::new(6, 4, 0));
    let at = |from, to, kind, t| feet_position(&w, from, to, kind, t);
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 1e-5);
    // On the flat half of the first move the feet stay on the floor, then rise along the slope:
    // halfway up the ramp's cell at its centre, and exactly onto the top floor at the end.
    assert!(close(
        at(foot, ramp, MoveKind::RampUp, 0.25),
        [4.75, 3.0, 0.5]
    ));
    assert!(close(
        at(foot, ramp, MoveKind::RampUp, 0.75),
        [5.25, 3.25, 0.5]
    ));
    assert!(close(
        at(foot, ramp, MoveKind::RampUp, 1.0),
        [5.5, 3.5, 0.5]
    ));
    assert!(close(at(ramp, top, MoveKind::RampUp, 0.5), [6.0, 4.0, 0.5]));
    assert!(close(at(ramp, top, MoveKind::RampUp, 1.0), [6.5, 4.0, 0.5]));
    // A climb goes straight from floor to floor (the view draws the clip's path).
    assert!(close(
        at(Pos::new(5, 3, 2), Pos::new(6, 4, 2), MoveKind::ClimbUp, 0.5),
        [6.0, 3.5, 2.5]
    ));
}

#[test]
fn one_block_steps_are_climbed_without_a_ramp_and_walked_with_one() {
    let w = ramp_world(0);
    // Row 0 has the ramp: in front of it the step is walked.
    let path = find_path(&w, Pos::new(3, 3, 0), &[Pos::new(7, 4, 0)]).unwrap();
    assert_eq!(
        kinds(&w, Pos::new(3, 3, 0), &path),
        vec![
            MoveKind::Walk,
            MoveKind::RampUp,
            MoveKind::RampUp,
            MoveKind::Walk
        ]
    );
    let back = find_path(&w, Pos::new(7, 4, 0), &[Pos::new(3, 3, 0)]).unwrap();
    assert_eq!(
        kinds(&w, Pos::new(7, 4, 0), &back),
        vec![
            MoveKind::Walk,
            MoveKind::RampDown,
            MoveKind::RampDown,
            MoveKind::Walk
        ]
    );
    // Far from the ramp the same step is climbed, up and down.
    let up = find_path(&w, Pos::new(5, 3, 10), &[Pos::new(6, 4, 10)]).unwrap();
    assert_eq!(kinds(&w, Pos::new(5, 3, 10), &up), vec![MoveKind::ClimbUp]);
    let down = find_path(&w, Pos::new(6, 4, 10), &[Pos::new(5, 3, 10)]).unwrap();
    assert_eq!(
        kinds(&w, Pos::new(6, 4, 10), &down),
        vec![MoveKind::ClimbDown]
    );
    // A ramp is only entered from its foot or its top, not over its sides.
    assert_eq!(move_between(&w, Pos::new(5, 3, 1), Pos::new(5, 3, 0)), None);
}

#[test]
fn a_ramp_is_preferred_over_a_climb_unless_it_is_far() {
    let w = ramp_world(0);
    // In front of the ramp: up it (2 ramp moves) beats going round to climb the step beside it.
    let start = Pos::new(4, 3, 0);
    let path = find_path(&w, start, &[Pos::new(6, 4, 0)]).unwrap();
    assert_eq!(
        kinds(&w, start, &path),
        vec![MoveKind::RampUp, MoveKind::RampUp]
    );
    // Beside it: round by the ramp's foot and back along the top (48 ticks), not the quicker
    // climb straight up (20 ticks), and the same way down.
    let start = Pos::new(5, 3, 1);
    let up = vec![
        MoveKind::Walk,
        MoveKind::Walk,
        MoveKind::RampUp,
        MoveKind::RampUp,
        MoveKind::Walk,
    ];
    let path = find_path(&w, start, &[Pos::new(6, 4, 1)]).unwrap();
    assert_eq!(kinds(&w, start, &path), up);
    let back = find_path(&w, Pos::new(6, 4, 1), &[start]).unwrap();
    assert_eq!(
        kinds(&w, Pos::new(6, 4, 1), &back),
        vec![
            MoveKind::Walk,
            MoveKind::RampDown,
            MoveKind::RampDown,
            MoveKind::Walk,
            MoveKind::Walk
        ]
    );
    // Seven rows from it, still round by the ramp (17 moves).
    let start = Pos::new(5, 3, 7);
    let path = find_path(&w, start, &[Pos::new(6, 4, 7)]).unwrap();
    assert!(!kinds(&w, start, &path).iter().any(|k| k.is_climb()));
    // Twelve rows from it, the detour is too long: he climbs.
    let start = Pos::new(5, 3, 12);
    let path = find_path(&w, start, &[Pos::new(6, 4, 12)]).unwrap();
    assert_eq!(kinds(&w, start, &path), vec![MoveKind::ClimbUp]);
}

/// 16 x 8 x 16, floor at y = 3, and a one-block ridge on it at x = 8 over rows 0 to `last`.
fn ridge_world(last: i32) -> World {
    let mut w = step_world();
    for z in 0..16 {
        for x in 6..16 {
            w.set(Pos::new(x, 3, z), BlockKind::Air);
        }
    }
    for z in 0..=last {
        w.set(Pos::new(8, 3, z), BlockKind::Rock);
    }
    w
}

#[test]
fn a_flat_detour_is_preferred_over_a_climb_when_not_much_longer() {
    // Over the ridge is 4 moves (48 ticks, two of them climbs); round its end, 8 flat moves (64
    // ticks): the flat way.
    let w = ridge_world(1);
    let (start, goal) = (Pos::new(6, 3, 0), Pos::new(10, 3, 0));
    let path = find_path(&w, start, &[goal]).unwrap();
    assert_eq!(path.len(), 8);
    assert!(kinds(&w, start, &path).iter().all(|&k| k == MoveKind::Walk));
    // Round a longer ridge, 16 moves: still the flat way.
    let w = ridge_world(5);
    let path = find_path(&w, start, &[goal]).unwrap();
    assert_eq!(path.len(), 16);
    assert!(kinds(&w, start, &path).iter().all(|&k| k == MoveKind::Walk));
}

#[test]
fn a_climb_is_taken_when_it_is_the_only_way() {
    // The ridge spans the world: the only way across climbs it, up and down.
    let w = ridge_world(15);
    let (start, goal) = (Pos::new(6, 3, 4), Pos::new(10, 3, 4));
    let path = find_path(&w, start, &[goal]).unwrap();
    assert_eq!(
        kinds(&w, start, &path),
        vec![
            MoveKind::Walk,
            MoveKind::ClimbUp,
            MoveKind::ClimbDown,
            MoveKind::Walk
        ]
    );
    // And a step with no ramp is climbed.
    let w = step_world();
    let path = find_path(&w, Pos::new(5, 3, 4), &[Pos::new(6, 4, 4)]).unwrap();
    assert_eq!(kinds(&w, Pos::new(5, 3, 4), &path), vec![MoveKind::ClimbUp]);
}

#[test]
fn two_block_rises_and_drops_are_not_traversable() {
    let mut w = step_world();
    for z in 0..16 {
        w.set(Pos::new(6, 4, z), BlockKind::Rock); // the step is now two blocks high at x = 6
    }
    assert_eq!(find_path(&w, Pos::new(5, 3, 0), &[Pos::new(6, 5, 0)]), None);
    assert_eq!(find_path(&w, Pos::new(6, 5, 0), &[Pos::new(5, 3, 0)]), None);
    // A ramp at its foot does not help: it would lead into the second block.
    w.set_ramp(Pos::new(5, 3, 0), BlockKind::Rock, Dir::PlusX);
    assert_eq!(find_path(&w, Pos::new(4, 3, 0), &[Pos::new(6, 5, 0)]), None);
}

#[test]
fn a_one_block_hole_never_traps_the_dwarf() {
    let mut w = step_world();
    w.set(Pos::new(2, 2, 2), BlockKind::Air);
    let out = find_path(&w, Pos::new(2, 2, 2), &[Pos::new(0, 3, 0)]).unwrap();
    assert_eq!(kinds(&w, Pos::new(2, 2, 2), &out)[0], MoveKind::ClimbUp);
}

// --- timing ---------------------------------------------------------------------------------

#[test]
fn each_move_kind_takes_its_own_number_of_ticks() {
    // Up the ramp to dig a floor block on the upper level, then a climb down and back up to dig
    // one in a pit.
    // The moves of the work alone: free time off, so the dwarf stands still once done.
    let mut sim = Sim::with_world(1, ramp_world(0), &[Pos::new(3, 3, 0)]);
    sim.set_free_time(false);
    sim.order_dig(Pos::new(9, 3, 0)).unwrap(); // stands at (8, 4, 0) to dig it
    let log = move_log(&mut sim, 200);
    // A walk to work: he hurries (`Pace`).
    let expect = |kind: MoveKind| kind.ticks(Pace::Hurry) as u64;
    let seen: Vec<(MoveKind, u64)> = log.iter().map(|m| (m.0, m.3)).collect();
    assert_eq!(
        seen,
        vec![
            (MoveKind::Walk, expect(MoveKind::Walk)),
            (MoveKind::RampUp, expect(MoveKind::RampUp)),
            (MoveKind::RampUp, expect(MoveKind::RampUp)),
            (MoveKind::Walk, expect(MoveKind::Walk)),
            (MoveKind::Walk, expect(MoveKind::Walk)),
        ]
    );

    // Far from the ramp: a climb down, then a climb up.
    let mut w = step_world();
    w.set(Pos::new(10, 3, 10), BlockKind::Air); // a pit, floor at y = 3
    w.set(Pos::new(11, 3, 10), BlockKind::Air);
    let mut sim = Sim::with_world(1, w, &[Pos::new(8, 4, 10)]);
    sim.set_free_time(false);
    sim.order_dig(Pos::new(11, 2, 10)).unwrap(); // its floor, dug from inside the pit
    let log = move_log(&mut sim, 300);
    let seen: Vec<(MoveKind, u64)> = log.iter().map(|m| (m.0, m.3)).collect();
    assert_eq!(
        seen,
        vec![
            (MoveKind::Walk, FAST_STEP_TICKS as u64),
            (MoveKind::ClimbDown, CLIMB_DOWN_TICKS as u64),
        ]
    );
    let mut sim2 = Sim::with_world(1, sim.world().clone(), &[Pos::new(10, 3, 10)]);
    sim2.order_dig(Pos::new(9, 3, 12)).unwrap(); // on the upper level, out of the pit
    let log = move_log(&mut sim2, 300);
    assert_eq!(log[0].0, MoveKind::ClimbUp);
    assert_eq!(log[0].3, CLIMB_UP_TICKS as u64);
}

// --- digging ---------------------------------------------------------------------------------

#[test]
fn digging_around_ramps() {
    let ramp = Pos::new(5, 3, 0);
    let mut sim = Sim::with_world(1, ramp_world(0), &[Pos::new(3, 3, 0)]);
    // The block under a ramp holds it up.
    assert_eq!(sim.check_dig(ramp.down()), Err(DigError::SupportsRamp));
    // The block it leans on can go: the ramp stays and still meets the floor at its foot, but
    // no longer leads up.
    let leaned_on = Pos::new(6, 3, 0);
    sim.order_dig(leaned_on).unwrap();
    for _ in 0..300 {
        sim.tick();
    }
    assert_eq!(sim.world().get(leaned_on), BlockKind::Air);
    assert_eq!(sim.world().ramp(ramp), Some(Dir::PlusX));
    assert_eq!(
        move_between(sim.world(), Pos::new(4, 3, 0), ramp),
        Some(MoveKind::RampUp)
    );
    assert_eq!(move_between(sim.world(), ramp, Pos::new(6, 4, 0)), None);

    // The ramp itself is dug like a block of its material, then what was under it can be.
    let dwarf = sim.dwarves()[0].pos;
    sim.order_dig(ramp).unwrap();
    let mut hits = 0;
    for _ in 0..300 {
        hits += sim
            .tick()
            .events
            .iter()
            .filter(|e| matches!(e, Event::DigHit { target, .. } if *target == ramp))
            .count();
    }
    assert_eq!(hits as u32, BlockKind::Grass.dig_hits().unwrap());
    assert!(sim.world().is_air(ramp));
    assert_eq!(sim.check_dig(ramp.down()), Ok(()), "dwarf was at {dwarf:?}");
}

#[test]
#[should_panic(expected = "unsupported")]
fn removing_a_ramps_support_directly_is_a_bug() {
    let mut w = ramp_world(0);
    w.set(Pos::new(5, 2, 0), BlockKind::Air);
}

#[test]
fn objects_rest_on_floors_not_ramps() {
    let w = ramp_world(0);
    let ramp = Pos::new(5, 3, 0);
    assert!(w.is_standable(ramp), "a dwarf stands on a ramp");
    assert!(!w.is_floor(ramp));
    assert!(
        !w.is_standable(ramp.up()),
        "the air over a ramp is not ground"
    );
    let result = std::panic::catch_unwind(move || {
        let mut w = w;
        w.add_object(ObjectKind::Boulder, ramp);
    });
    assert!(result.is_err());
}

#[test]
fn picking_hits_a_ramp_only_in_its_wedge() {
    let w = ramp_world(4); // ramp at (5, 3, 4), rising towards +x, floor top at y = 3
    // Straight down over its low quarter: the slope, a quarter block up.
    let hit = w.raycast([5.25, 9.0, 4.5], [0.0, -1.0, 0.0], 50.0).unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(5, 3, 4), Pos::new(0, 1, 0))
    );
    // Level with 0.8 of its height, along +x: passes over its low part, meets the slope.
    let hit = w.raycast([0.5, 3.8, 4.5], [1.0, 0.0, 0.0], 50.0).unwrap();
    assert_eq!(hit.block, Pos::new(5, 3, 4));
    // Same height across it, near its low side: misses it and hits what is behind.
    let hit = w.raycast([5.2, 3.8, 0.5], [0.0, 0.0, 1.0], 50.0);
    assert_ne!(hit.map(|h| h.block), Some(Pos::new(5, 3, 4)));
    // Low down, through its full side.
    let hit = w.raycast([5.5, 3.1, 0.5], [0.0, 0.0, 1.0], 50.0).unwrap();
    assert_eq!(
        (hit.block, hit.normal),
        (Pos::new(5, 3, 4), Pos::new(0, 0, -1))
    );
}

// --- saves and determinism ------------------------------------------------------------------

#[test]
fn save_load_round_trip_mid_climb_continues_identically() {
    let mut w = step_world();
    w.set_ramp(Pos::new(5, 3, 0), BlockKind::Rock, Dir::PlusX);
    let mut sim = Sim::with_world(3, w, &[Pos::new(5, 3, 8)]);
    sim.order_dig(Pos::new(8, 3, 8)).unwrap();
    let climbing = |sim: &Sim| {
        (sim.dwarves().iter())
            .filter_map(|d| d.movement())
            .any(|m| m.kind == MoveKind::ClimbUp && m.elapsed == 7)
    };
    while !climbing(&sim) {
        sim.tick();
    }
    let json = sim.save_json();
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loaded.world().ramp(Pos::new(5, 3, 0)), Some(Dir::PlusX));
    let a: Vec<TickReport> = (0..200).map(|_| sim.tick()).collect();
    let b: Vec<TickReport> = (0..200).map(|_| loaded.tick()).collect();
    assert_eq!(a, b);
    assert_eq!(sim.save_json(), loaded.save_json());
}

/// A step's pace is saved with it (`Pace`): a game saved mid-hurry goes on identically. A walk's
/// step is saved as before two paces, so an older save's ramp down, 5 ticks into the 6 it took
/// then (`PLAIN_RAMP_DOWN_TICKS`), loads and ends on the next tick; 6 in is past its end.
#[test]
fn a_save_keeps_the_pace_of_the_step_under_way() {
    // From the top of the step down the ramp, to a floor block below: hurrying.
    let mut sim = Sim::with_world(1, ramp_world(0), &[Pos::new(8, 4, 0)]);
    sim.set_free_time(false);
    sim.order_dig(Pos::new(1, 2, 0)).unwrap();
    sim.tick();
    let m = sim.dwarves()[0].movement().unwrap();
    assert_eq!(
        (m.kind, m.pace, m.ticks()),
        (MoveKind::Walk, Pace::Hurry, FAST_STEP_TICKS)
    );
    let json = sim.save_json();
    assert!(json.contains(r#""pace":"Hurry""#));
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    let a: Vec<TickReport> = (0..100).map(|_| sim.tick()).collect();
    let b: Vec<TickReport> = (0..100).map(|_| loaded.tick()).collect();
    assert_eq!(a, b);

    // An older save mid ramp down, at a walk.
    let mut sim = Sim::with_world(1, ramp_world(0), &[Pos::new(6, 4, 0)]);
    sim.set_free_time(false);
    sim.set_fast_walk(false);
    sim.order_dig(Pos::new(1, 2, 0)).unwrap();
    while sim.dwarves()[0].movement().is_none_or(|m| m.elapsed != 4) {
        sim.tick();
    }
    let m = sim.dwarves()[0].movement().unwrap();
    assert_eq!(
        (m.kind, m.ticks()),
        (MoveKind::RampDown, PLAIN_RAMP_DOWN_TICKS)
    );
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    assert!(json["sim"]["dwarves"][0]["step"].get("pace").is_none());
    let at = |json: &serde_json::Value, elapsed: u32| {
        let mut json = json.clone();
        json["sim"]["dwarves"][0]["step"]["elapsed"] = serde_json::json!(elapsed);
        Sim::load_json(&json.to_string())
    };
    let mut loaded = at(&json, 5).unwrap();
    assert_eq!(
        loaded.dwarves()[0].movement().unwrap().ticks(),
        RAMP_DOWN_TICKS
    );
    loaded.tick();
    assert_ne!(
        loaded.dwarves()[0].movement().unwrap().from,
        m.from,
        "ended"
    );
    assert!(at(&json, PLAIN_RAMP_DOWN_TICKS).is_err());
    json["sim"]["dwarves"][0]["step"]["pace"] = serde_json::json!("Hurry");
    assert!(
        at(&json, RAMP_DOWN_TICKS).is_err(),
        "a hurried step has no such past"
    );
}

#[test]
fn load_rejects_air_ramps_and_floating_ramps() {
    let sim = Sim::with_world(1, ramp_world(0), &[Pos::new(3, 3, 0)]);
    let json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let size = Pos::new(16, 8, 16);
    let index = |p: Pos| ((p.y * size.z + p.z) * size.x + p.x) as usize;
    let edit = |p: Pos, code: u8| {
        let mut j = json.clone();
        j["sim"]["truth"]["blocks"][index(p)] = serde_json::json!(code);
        Sim::load_json(&j.to_string())
    };
    let ramp = Pos::new(5, 3, 0);
    // Air (0) shaped as a ramp rising towards +x (shape 1): no such block.
    assert!(matches!(edit(ramp, 4), Err(LoadError::Json(_))));
    // The ramp with air under it.
    assert!(matches!(
        edit(ramp.down(), 0),
        Err(LoadError::Inconsistent(_))
    ));
    assert!(Sim::load_json(&json.to_string()).is_ok());
}
