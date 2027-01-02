//! CPU cost of what the view calls every frame, on the generated world. Timing only, no
//! assertions on speed: `cargo test --release -p terrier-sim --test timing -- --ignored --nocapture`
//! (drop `--release` to see the unoptimised cost `cargo build` gives).

use std::time::{Duration, Instant};

use terrier_sim::*;

/// Rays of the default isometric camera (yaw -45°, pitch -35.264°) over a grid covering the world.
fn camera_rays(world: &World) -> Vec<([f32; 3], [f32; 3])> {
    let s = 1.0 / 3f32.sqrt();
    let dir = [s, -s, -s];
    let size = world.size();
    let mut rays = Vec::new();
    for i in -size.x..2 * size.x {
        for j in -size.z..2 * size.z {
            let target = [i as f32 * 0.5, size.y as f32 / 3.0, j as f32 * 0.5];
            rays.push((std::array::from_fn(|a| target[a] - dir[a] * 90.0), dir));
        }
    }
    rays
}

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort();
    let total: Duration = samples.iter().sum();
    println!(
        "{label}: {} calls, mean {:?}, p99 {:?}, max {:?}",
        samples.len(),
        total / samples.len() as u32,
        samples[samples.len() * 99 / 100],
        samples[samples.len() - 1],
    );
}

#[test]
#[ignore = "timing, run on demand"]
fn hover_query_timing() {
    let sim = Sim::with_dwarves(42, START_DWARVES, true);
    let world = sim.world();
    let (mut raycast, mut check, mut check_with) = (Vec::new(), Vec::new(), Vec::new());
    let start = Instant::now();
    let reach = sim.reaches();
    println!(
        "reach (one flood fill, redone when the world changes or a dwarf changes region): {:?}",
        start.elapsed()
    );
    let mut unreachable = 0;
    for (origin, dir) in camera_rays(world) {
        let start = Instant::now();
        let hit = world.raycast(origin, dir, 1000.0);
        raycast.push(start.elapsed());
        let Some(hit) = hit else { continue };
        let start = Instant::now();
        let result = sim.check_dig(hit.block);
        check.push(start.elapsed());
        unreachable += usize::from(result == Err(DigError::Unreachable));
        let start = Instant::now();
        let with = sim.check_order_with(hit.block, OrderKind::Dig, &reach);
        check_with.push(start.elapsed());
        assert_eq!(with, result);
    }
    report("raycast", raycast);
    println!("check_dig: {unreachable} of the hovered blocks are unreachable");
    report("check_dig", check);
    report("check_order_with(reach)", check_with);
}

/// The hover check given the kept regions (`check_order_with`) on the game's 128 by 128 world, with
/// no order and with 50 dig orders queued near the first dwarf: then a block no dwarf reaches is
/// checked on the world with every order done too (the trap rule there), a copy of the world and
/// a flood fill per group of dwarves.
#[test]
#[ignore = "timing, run on demand"]
fn hover_query_timing_with_orders() {
    let mut sim = Sim::with_size(42, Pos::new(128, worldgen::DEFAULT_SIZE.y, 128), 3, true);
    for queued in [0, 50] {
        if queued > 0 {
            order_nearest(&mut sim, queued);
        }
        let reach = sim.reaches();
        let d = sim.dwarves()[0].pos;
        let (mut reachable, mut unreachable) = (Vec::new(), Vec::new());
        for p in near(&sim, d, 24, 3) {
            let start = Instant::now();
            let result = sim.check_order_with(p, OrderKind::Dig, &reach);
            let took = start.elapsed();
            match result {
                Err(DigError::Unreachable) => unreachable.push(took),
                _ => reachable.push(took),
            }
        }
        report(
            &format!("{queued} orders: check_order_with, unreachable blocks"),
            unreachable,
        );
        report(
            &format!("{queued} orders: check_order_with, the others"),
            reachable,
        );
    }
}

#[test]
#[ignore = "timing, run on demand"]
fn tick_timing() {
    let mut sim = Sim::with_dwarves(42, START_DWARVES, true);
    let d = sim.dwarves()[0].pos;
    let s = sim.world().size();
    let mut targets: Vec<Pos> = (1..s.y)
        .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
        .filter(|&p| sim.check_dig(p).is_ok())
        .collect();
    targets.sort_by_key(|p| (p.x - d.x).abs() + (p.z - d.z).abs());
    for &p in targets.iter().take(10) {
        sim.order_dig(p).ok();
    }
    let ticks: Vec<Duration> = (0..600)
        .map(|_| {
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect();
    report("tick with 10 dig orders queued", ticks);
}

/// `dwarves` dwarves, `orders` dig orders on the diggable blocks nearest the first dwarf, then
/// 600 ticks: the ticks where many idle dwarves take a task at once are the worst.
fn crowd_tick_timing(dwarves: usize, orders: usize) {
    let mut sim = Sim::with_dwarves(42, dwarves, true);
    let d = sim.dwarves()[0].pos;
    let s = sim.world().size();
    let reaches = sim.reaches();
    let mut targets: Vec<Pos> = (1..s.y)
        .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
        .filter(|&p| sim.check_order_with(p, OrderKind::Dig, &reaches).is_ok())
        .collect();
    targets.sort_by_key(|p| ((p.x - d.x).abs() + (p.z - d.z).abs(), *p));
    let given = targets
        .into_iter()
        .filter(|&p| sim.order_dig(p).is_ok())
        .take(orders)
        .count();
    let ticks: Vec<Duration> = (0..600)
        .map(|_| {
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect();
    report(
        &format!("tick with {dwarves} dwarves and {given} dig orders queued"),
        ticks,
    );
}

#[test]
#[ignore = "timing, run on demand"]
fn crowd_tick_timing_200_orders() {
    crowd_tick_timing(50, 200);
}

#[test]
#[ignore = "timing, run on demand"]
fn crowd_tick_timing_50_orders() {
    crowd_tick_timing(50, 50);
}

/// 50 dwarves and no order: all of them on free time (wandering, joining, chatting, resting)
/// for 600 ticks, the first one included, where every dwarf chooses at once.
#[test]
#[ignore = "timing, run on demand"]
fn free_time_tick_timing_50_dwarves() {
    let mut sim = Sim::with_dwarves(42, 50, true);
    let mut chats = 0;
    let ticks: Vec<Duration> = (0..600)
        .map(|_| {
            let start = Instant::now();
            let report = sim.tick();
            let took = start.elapsed();
            chats += (report.events.iter())
                .filter(|e| matches!(e, Event::ChatStarted { .. }))
                .count();
            took
        })
        .collect();
    let moving = sim
        .dwarves()
        .iter()
        .filter(|d| d.movement().is_some())
        .count();
    let slowest = (0..ticks.len()).max_by_key(|&t| ticks[t]).unwrap_or(0);
    println!(
        "free time: {chats} chats started, {moving} dwarves walking at the end, slowest tick {}",
        slowest + 1
    );
    report("tick with 50 dwarves on free time", ticks);
}

/// 50 dwarves on a ledge at the foot of a cliff (the generated world's size), and a 20 by 20 room
/// dragged into the cliff at once (`Sim::order_area`): 20 blocks of its face in reach, 380
/// waiting for the digging to reach them, while most dwarves are idle. The order itself, then 600
/// ticks.
#[test]
#[ignore = "timing, run on demand"]
fn waiting_area_tick_timing_50_dwarves() {
    cliff_room_ticks(16, 0, "a 20 by 20 area waiting in the rock");
}

/// The same room drawn two blocks behind the cliff's face, before any entrance: all 400 blocks
/// wait for a way in, nobody digs, every dwarf is idle or on free time.
#[test]
#[ignore = "timing, run on demand"]
fn sealed_area_tick_timing_50_dwarves() {
    cliff_room_ticks(18, 0, "a 20 by 20 room with no way in");
}

/// The sealed room again, half the dwarves asleep (their sleep gauge emptied when it is drawn:
/// they sleep through the 600 ticks): a sleeper checks each tick whether a task changes the block
/// he lies on.
#[test]
#[ignore = "timing, run on demand"]
fn sealed_area_tick_timing_25_asleep() {
    cliff_room_ticks(18, 25, "a 20 by 20 room with no way in, 25 asleep");
}

/// `dwarves` dwarves at level 10 on a ledge, at the foot of a cliff (from x = 16 on) up to level 20.
fn cliff_colony(size: Pos, dwarves: i32) -> Sim {
    let mut world = World::new(size);
    for y in 0..=20 {
        for z in 0..size.z {
            for x in 0..size.x {
                if y <= 9 || x >= 16 {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
    }
    let spawns: Vec<Pos> = (0..dwarves)
        .map(|i| Pos::new(2 + i % 10, 10, 12 + i / 10))
        .collect();
    Sim::with_world(42, world, &spawns)
}

/// `waiting_area_tick_timing_50_dwarves`, the room's first column at `x0` (the face is x = 16),
/// the first `asleep` dwarves' sleep gauge emptied once it is drawn.
fn cliff_room_ticks(x0: i32, asleep: u32, what: &str) {
    let mut sim = cliff_colony(Pos::new(48, 24, 48), 50);
    let targets: Vec<Pos> = (14..34)
        .flat_map(|z| (x0..x0 + 20).map(move |x| Pos::new(x, 10, z)))
        .collect();
    let start = Instant::now();
    let given = (sim.order_area(&targets, OrderKind::Dig).iter())
        .filter(|r| r.is_ok())
        .count();
    println!(
        "order_area over 20 by 20 blocks, {given} ordered: {:?}",
        start.elapsed()
    );
    for id in 0..asleep {
        sim.set_gauges(DwarfId(id), HUNGER_FULL, 0);
    }
    let ticks: Vec<Duration> = (0..600)
        .map(|_| {
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect();
    let sleeping = (sim.dwarves().iter())
        .filter(|d| d.why() == (Why::Sleep { asleep: true }))
        .count();
    println!(
        "{} tasks left after 600 ticks, {sleeping} dwarves asleep",
        sim.tasks().len()
    );
    report(&format!("tick with 50 dwarves and {what}"), ticks);
}

/// 50 dwarves and no order, a stockpile of up to 100 cells next to the first dwarf and 400 loose
/// stones on the known floor nearest him, 2 per cell: 600 ticks of hauling.
#[test]
#[ignore = "timing, run on demand"]
fn haul_tick_timing_50_dwarves_400_stones() {
    let (cells, stacked, ticks) = haul_ticks(Sim::with_dwarves(42, 50, true));
    println!("haul: {cells} stockpile cells, {stacked} of 400 stones stacked after 600 ticks");
    report("tick with 50 dwarves hauling 400 stones", ticks);
}

/// 50 dwarves on a 128 by 128 world (seed 42), a felling order on the 100 trees nearest the first
/// dwarf, given at once (`Sim::order_area`; those no dwarf reaches are refused), and no stockpile:
/// 600 ticks of felling.
#[test]
#[ignore = "timing, run on demand"]
fn fell_tick_timing_50_dwarves_100_trees() {
    let mut sim = Sim::with_size(42, Pos::new(128, worldgen::DEFAULT_SIZE.y, 128), 50, true);
    let d = sim.dwarves()[0].pos;
    let mut trees: Vec<Pos> = (sim.world().objects().iter())
        .filter(|o| o.kind == ObjectKind::Tree)
        .map(|o| o.pos)
        .collect();
    trees.sort_by_key(|p| {
        (
            (p.x - d.x).abs() + (p.z - d.z).abs() + (p.y - d.y).abs(),
            *p,
        )
    });
    trees.truncate(100);
    let start = Instant::now();
    let given = (sim.order_area(&trees, OrderKind::Fell).iter())
        .filter(|r| r.is_ok())
        .count();
    println!(
        "order_area over the {} nearest trees, {given} ordered: {:?}",
        trees.len(),
        start.elapsed()
    );
    let times = ticks(&mut sim);
    let logs: u32 = (sim.loose_items())
        .filter(|&(_, k, _)| k == ItemKind::Log)
        .map(|(_, _, n)| n)
        .sum();
    println!(
        "felling: {} trees felled ({logs} logs), {} tasks left after 600 ticks",
        logs / LOGS_PER_TREE,
        sim.tasks().len()
    );
    report("tick with 50 dwarves felling 100 trees", times);
}

/// 50 dwarves on a 128 by 128 world (seed 42), 100 dig orders on the blocks nearest the first
/// dwarf every 500 ticks (`order_nearest`, untimed), 5 000 ticks: before tick 1 500 nobody is
/// hungry yet; after, the dwarves eat (from the starting food, which a build with needs places)
/// and from tick 4 200 they sleep. Each window's ticks, and the whole run's. The same file runs on
/// a build before needs, to compare.
#[test]
#[ignore = "timing, run on demand"]
fn needs_tick_timing_50_dwarves_128_world() {
    let mut sim = Sim::with_size(42, Pos::new(128, worldgen::DEFAULT_SIZE.y, 128), 50, true);
    let mut given = 0;
    let times: Vec<Duration> = (0..5000)
        .map(|t| {
            if t % 500 == 0 {
                given += order_nearest(&mut sim, 100).0;
            }
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect();
    println!(
        "{given} orders, {} left after 5 000 ticks",
        sim.tasks().len()
    );
    report("ticks 1 to 1 500 (no need yet)", times[..1500].to_vec());
    report(
        "ticks 1 500 to 5 000 (meals, then sleeps)",
        times[1500..].to_vec(),
    );
    report("all 5 000 ticks", times);
}

/// `sim` with a stockpile of up to 100 cells next to its first dwarf and 400 loose stones on the
/// known floor nearest him, 2 per cell, then 600 ticks: the stockpile's cells, the stones stacked
/// and each tick's time.
fn haul_ticks(sim: Sim) -> (usize, u32, Vec<Duration>) {
    let d = sim.dwarves()[0].pos;
    let s = sim.world().size();
    let mut floor: Vec<Pos> = (1..s.y)
        .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
        .filter(|&p| sim.check_stockpile(p).is_ok())
        .collect();
    floor.sort_by_key(|p| {
        (
            (p.x - d.x).abs() + (p.z - d.z).abs() + (p.y - d.y).abs(),
            *p,
        )
    });
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    value["sim"]["items"]["loose"] = (floor.iter().take(200))
        .map(|&p| serde_json::json!([[p, "Stone"], 2]))
        .collect();
    let mut sim = Sim::load_json(&value.to_string()).expect("stones on known floor");
    let cells = sim
        .designate_stockpile(d.offset(-12, 0, 6), d.offset(-3, 0, 15))
        .expect("a stockpile");
    let times = ticks(&mut sim);
    let stacked: u32 = (sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .sum();
    (cells, stacked, times)
}

/// A colony at the scale the design aims at and at three smaller ones, on a 128 by 128 world 48 levels high: rooms
/// ordered under the ground, dig orders at the surface, a stockpile, 1 000 loose stones, and from
/// tick 300 on a third of the dwarves very tired, some every few ticks. 1 200 ticks, played `ROUNDS`
/// times: the same game each time, so each tick counts for its fastest. The views' questions about
/// rooms are timed apart. `played` is a digest of all that happened: a faster simulation keeps it.
#[test]
#[ignore = "timing, run on demand"]
fn crowd_timing_128_world() {
    const ROUNDS: usize = 5;
    for (dwarves, orders, rooms) in [(3, 10, 1), (12, 100, 2), (24, 200, 4), (48, 400, 8)] {
        let start = crowded_colony(dwarves, orders, rooms);
        let mut fastest = [const { Vec::new() }; 3];
        let mut played = 0;
        for _ in 0..ROUNDS {
            let (times, digest) = play_crowd(start.clone());
            assert!(played == 0 || played == digest, "the same game each time");
            played = digest;
            for (best, times) in fastest.iter_mut().zip(times) {
                if best.is_empty() {
                    *best = times;
                } else {
                    (best.iter_mut().zip(times)).for_each(|(b, t)| *b = t.min(*b));
                }
            }
        }
        println!(
            "{dwarves} dwarves, {} orders, {} rooms: played {played:016x}",
            start.tasks().len(),
            start.rooms_left().len(),
        );
        for (what, times) in ["  tick", "  rooms_ordered", "  room preview"]
            .iter()
            .zip(fastest)
        {
            report(what, times);
        }
    }
}

/// The frame of the click that gives a large order, and the ticks after it: 48 dwarves who have dug a little and now are
/// all idle or on free time, on a 128 by 128 world 48 levels high, and one drag (`Sim::order_area`) over a square around the
/// first of them: the ground they stand on, a level of rock they reach from its edges, and one with no way in; last, a room
/// from the face of a cliff inward, each row of it reached once the one before is dug. Played
/// `ROUNDS` times from a new game, as a copy of a `Sim` has not all that one played keeps; the median told. `given` is a
/// digest of each block's order or refusal, `played` of the ticks after: a faster order keeps both.
#[test]
#[ignore = "timing, run on demand"]
fn large_order_timing() {
    const ROUNDS: usize = 20;
    let size = Pos::new(128, worldgen::DEFAULT_SIZE.y, 128);
    for (what, kind, down) in [
        ("the ground", OrderKind::DigDown, 1),
        ("a hillside", OrderKind::Dig, 0),
        ("sealed rock", OrderKind::Dig, 6),
        ("a cliff", OrderKind::Dig, 0),
    ] {
        for side in [10, 35] {
            let mut times = [const { Vec::new() }; 3];
            let mut told = String::new();
            for _ in 0..ROUNDS {
                let cliff = what == "a cliff";
                let mut sim = if cliff {
                    cliff_colony(Pos::new(128, 48, 128), 48)
                } else {
                    Sim::with_size(42, size, 48, true).deepened(24)
                };
                order_nearest(&mut sim, 5);
                for _ in 0..600 {
                    sim.tick();
                }
                assert!(sim.tasks().is_empty(), "all idle");
                let low = if cliff {
                    Pos::new(16, 10, 12)
                } else {
                    (sim.dwarves()[0].pos).offset(-side / 2, -down, -side / 2)
                };
                let targets: Vec<Pos> = (0..side)
                    .flat_map(|z| (0..side).map(move |x| low.offset(x, 0, z)))
                    .filter(|&p| sim.world().in_bounds(p))
                    .collect();
                let clock = Instant::now();
                let results = sim.order_area(&targets, kind);
                times[0].push(clock.elapsed());
                let clock = Instant::now();
                let mut said = format!("{:?}", sim.tick());
                times[1].push(clock.elapsed());
                let mut worst = Duration::ZERO;
                for _ in 0..60 {
                    let clock = Instant::now();
                    let report = sim.tick();
                    worst = worst.max(clock.elapsed());
                    said += &format!("{report:?}");
                }
                times[2].push(worst);
                let played = format!(
                    "{} of {} blocks ordered, given {:016x}, played {:016x}",
                    results.iter().filter(|r| r.is_ok()).count(),
                    targets.len(),
                    digest(&format!("{results:?}")),
                    digest(&(said + &sim.save_json())),
                );
                assert!(told.is_empty() || told == played, "the same game each time");
                told = played;
            }
            let [order, next, worst] = times.map(|mut t| {
                t.sort();
                t[ROUNDS / 2]
            });
            println!(
                "{what}, {told}: the order {order:.2?}, the next tick {next:.2?}, the worst of the 60 after {worst:.2?}"
            );
        }
    }
}

/// What a player waits for with several thousand orders, against the world's size: 64 by 64 blocks dragged at once around the
/// first dwarf, all of them idle before, in a world 48 levels high. `reachable`: the ground they stand on (`OrderKind::DigDown`);
/// `waiting`: a level of rock with no way in; `none`: no order, to tell what the orders add. The drag's preview (`Sim::check_area`), its order, the tick after it, 600 more, the
/// preview of a room under the ground with those orders left (`Sim::check_room_with`, for the access it gets by itself and for
/// stairs), then the cancel tool over all that is left: its preview (`Sim::cancelled_with`), the cancel, the tick after it.
/// Played `ROUNDS` times from a new game: the median of what is done once, each tick and each place of a room for its fastest.
/// `played` is a digest of all that happened. `cargo test --release -p terrier-sim --test timing many_orders -- --ignored --nocapture`
#[test]
#[ignore = "timing, run on demand"]
fn many_orders_timing() {
    const ROUNDS: usize = 3;
    const SIDE: i32 = 64;
    for (across, dwarves) in [(192, 10), (192, 50), (256, 50)] {
        for what in ["none", "reachable", "waiting"] {
            let waiting = what == "waiting";
            let mut once: [Vec<Duration>; 6] = Default::default();
            let mut fastest: [Vec<Duration>; 3] = Default::default();
            let mut told = String::new();
            for _ in 0..ROUNDS {
                let size = Pos::new(across, worldgen::DEFAULT_SIZE.y, across);
                let mut sim = Sim::with_size(42, size, dwarves, true).deepened(24);
                for _ in 0..600 {
                    sim.tick();
                }
                let d = sim.dwarves()[0].pos;
                let low = d.offset(-SIDE / 2, 0, -SIDE / 2);
                let (kind, world) = (OrderKind::DigDown, sim.world());
                let side = if what == "none" { 0 } else { SIDE };
                let columns = (0..side).flat_map(|z| (0..side).map(move |x| (x, z)));
                let targets: Vec<Pos> = columns
                    .map(|(x, z)| low.offset(x, 0, z))
                    .filter_map(|p| {
                        if waiting {
                            return Some(p.offset(0, -12, 0));
                        }
                        let ground = |y: &i32| world.is_standable(Pos::new(p.x, *y, p.z));
                        let y = (1..world.size().y).rev().find(ground)?;
                        Some(Pos::new(p.x, y - 1, p.z))
                    })
                    .filter(|&p| world.in_bounds(p))
                    .collect();
                let kind = if waiting { OrderKind::Dig } else { kind };

                let reaches = sim.kept_reaches();
                let clock = Instant::now();
                let checked = sim.check_area(&targets, kind, &reaches);
                once[0].push(clock.elapsed());
                let clock = Instant::now();
                let given = sim.order_area(&targets, kind);
                once[1].push(clock.elapsed());
                assert!(
                    (checked.iter().map(Result::is_ok)).eq(given.iter().map(Result::is_ok)),
                    "the preview tells what is ordered"
                );
                let given = sim.tasks().len();
                let clock = Instant::now();
                let mut said = format!("{:?}", sim.tick());
                once[2].push(clock.elapsed());

                let mut times: [Vec<Duration>; 3] = Default::default();
                for _ in 0..600 {
                    let clock = Instant::now();
                    let report = sim.tick();
                    times[0].push(clock.elapsed());
                    said += &format!("{report:?}");
                }
                let reaches = sim.kept_reaches();
                let mut planned = 0;
                for (low, high) in room_boxes(d) {
                    for (k, access) in [(1, None), (2, Some(Access::Stairs))] {
                        let wish = RoomWish {
                            access,
                            ..RoomWish::default()
                        };
                        let clock = Instant::now();
                        let plan = sim.check_room_with(low, high, wish, &reaches);
                        times[k].push(clock.elapsed());
                        planned += usize::from(plan.is_ok());
                    }
                }
                for (best, times) in fastest.iter_mut().zip(times) {
                    if best.is_empty() {
                        *best = times;
                    } else {
                        (best.iter_mut().zip(times)).for_each(|(b, t)| *b = t.min(*b));
                    }
                }

                let all: Vec<OrderId> = sim.tasks().iter().map(|t| t.id).collect();
                let clock = Instant::now();
                let would = sim.cancelled_with(&all);
                once[3].push(clock.elapsed());
                let clock = Instant::now();
                let gone = sim.cancel(&all);
                once[4].push(clock.elapsed());
                assert_eq!(would, gone);
                assert!(sim.tasks().is_empty(), "all cancelled");
                let clock = Instant::now();
                said += &format!("{:?}", sim.tick());
                once[5].push(clock.elapsed());
                let played = format!(
                    "{given} of {} blocks ordered, {} left to cancel, {planned} of 98 rooms can be, played {:016x}",
                    targets.len(),
                    all.len(),
                    digest(&(said + &sim.save_json())),
                );
                assert!(told.is_empty() || told == played, "the same game each time");
                told = played;
            }
            let [check, order, next, would, cancel, after] = once.map(|mut t| {
                t.sort();
                t[ROUNDS / 2]
            });
            println!("{across} x {across}, {dwarves} dwarves, {what}: {told}");
            println!("  drag: preview {check:.2?}, order {order:.2?}, the next tick {next:.2?}");
            println!(
                "  cancel: preview {would:.2?}, cancel {cancel:.2?}, the next tick {after:.2?}"
            );
            for (what, times) in ["  tick", "  room preview", "  room preview, stairs"]
                .iter()
                .zip(fastest)
            {
                report(what, times);
            }
        }
    }
}

fn digest(text: &str) -> u64 {
    (text.bytes()).fold(0xcbf2_9ce4_8422_2325, |d, b| {
        (d ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// `crowd_timing_128_world`'s colony, its rooms ordered first.
fn crowded_colony(dwarves: usize, orders: usize, rooms: usize) -> Sim {
    let size = Pos::new(128, worldgen::DEFAULT_SIZE.y, 128);
    let sim = Sim::with_size(42, size, dwarves, true).deepened(24);
    let d = sim.dwarves()[0].pos;
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let loose = value["sim"]["items"]["loose"].as_array_mut().unwrap();
    let food: Vec<Pos> = sim.loose_items().map(|(p, ..)| p).collect();
    let floor = near(&sim, d, 40, 4).into_iter();
    loose.extend(
        (floor.filter(|p| sim.check_stockpile(*p).is_ok() && !food.contains(p)))
            .take(500)
            .map(|p| serde_json::json!([[p, "Stone"], 2])),
    );
    let mut sim = Sim::load_json(&value.to_string()).expect("stones on known floor");
    sim.designate_stockpile(d.offset(-12, 0, 6), d.offset(-3, 0, 15))
        .expect("a stockpile");
    let mut given = 0;
    for (low, high) in room_boxes(d) {
        if given < rooms && sim.order_room(low, high, RoomWish::default()).is_ok() {
            given += 1;
        }
    }
    assert_eq!(given, rooms, "places for the rooms");
    order_nearest(&mut sim, orders);
    sim
}

/// Places for rooms of 7 by 7 by 3 under the ground around `d`.
fn room_boxes(d: Pos) -> impl Iterator<Item = (Pos, Pos)> {
    (-3..=3).flat_map(move |i| {
        (-3..=3).map(move |k| {
            let low = Pos::new(d.x + 10 * i, d.y - 6, d.z + 10 * k);
            (low, low.offset(6, 2, 6))
        })
    })
}

/// Plays `crowd_timing_128_world`'s game: the times of its ticks, of `Sim::rooms_ordered` and of
/// the previews of a room, and the digest.
fn play_crowd(mut sim: Sim) -> ([Vec<Duration>; 3], u64) {
    let mut times = [const { Vec::new() }; 3];
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |text: String| {
        for b in text.bytes() {
            digest = (digest ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    };
    let d = sim.dwarves()[0].pos;
    for t in 0..1200 {
        let i = (t as usize).wrapping_sub(300) / 7;
        if t >= 300 && t % 7 == 0 && i < sim.dwarves().len().div_ceil(3) {
            let id = sim.dwarves()[3 * i].id;
            sim.set_gauges(id, HUNGER_FULL, SLEEP_URGENT - 1);
        }
        let start = Instant::now();
        let report = sim.tick();
        times[0].push(start.elapsed());
        add(format!("{report:?}{:?}", sim.dwarves()));
        if t % 40 == 0 {
            let reaches = sim.reaches();
            let start = Instant::now();
            let rooms = sim.rooms_ordered(&reaches);
            times[1].push(start.elapsed());
            let (low, high) = room_boxes(d).nth(t as usize / 40).expect("49 places");
            let start = Instant::now();
            let plan = sim.check_room_with(low, high, RoomWish::default(), &reaches);
            times[2].push(start.elapsed());
            add(format!("{rooms:?}{plan:?}"));
        }
    }
    add(sim.save_json());
    (times, digest)
}

/// Generation, memory, the hover check, ticks and saves against the world's size (`--world`),
/// seed 42: one line per size, then each case as mean / p99 / max in ms. `reach` is one flood
/// fill of where the dwarves can walk (`Sim::reaches`), which the bridge redoes when the world
/// changes; the hover check is `check_order_with` given it, as the bridge asks it, on every block
/// within 16 cells across and 3 levels of the first dwarf. The ticks (600 each): `orders` dig
/// orders on the blocks nearest the first dwarf that the sim takes, as a player gives them,
/// one at a time (`order_dig` with them is timed too); 50 dwarves on free time
/// (`free_time_tick_timing_50_dwarves`); 50 hauling (`haul_ticks`).
#[test]
#[ignore = "timing, run on demand"]
fn world_size_timing() {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let stats = |mut t: Vec<Duration>| {
        t.sort();
        let mean = t.iter().sum::<Duration>() / t.len() as u32;
        format!(
            "{:.3} / {:.2} / {:.2}",
            ms(mean),
            ms(t[t.len() * 99 / 100]),
            ms(t[t.len() - 1])
        )
    };
    for side in [48, 96, 128, 192, 256] {
        let size = Pos::new(side, worldgen::DEFAULT_SIZE.y, side);
        let start = Instant::now();
        let rounds = 5;
        for _ in 0..rounds {
            std::hint::black_box(worldgen::generate(42, size, true));
        }
        let generation = start.elapsed() / rounds;
        let sim = Sim::with_size(42, size, 3, true);
        let cells = (size.x * size.y * size.z) as usize;
        let start = Instant::now();
        let reach = sim.reaches();
        let reach_time = start.elapsed();
        let start = Instant::now();
        let json = sim.save_json();
        let save_time = start.elapsed();
        let start = Instant::now();
        let loaded = Sim::load_json(&json).expect("loads");
        let load_time = start.elapsed();
        assert!(loaded == sim);
        println!(
            "{side} x {side}: generate {:.1} ms, {cells} cells, blocks {:.1} MB, reach {:.2} ms, \
             save {} KB in {:.1} ms, load {:.1} ms",
            ms(generation),
            (cells * std::mem::size_of::<Block>()) as f64 / 1e6,
            ms(reach_time),
            json.len() / 1000,
            ms(save_time),
            ms(load_time),
        );
        let d = sim.dwarves()[0].pos;
        let hover: Vec<Duration> = near(&sim, d, 16, 3)
            .into_iter()
            .map(|p| {
                let start = Instant::now();
                std::hint::black_box(sim.check_order_with(p, OrderKind::Dig, &reach)).ok();
                start.elapsed()
            })
            .collect();
        println!("  hover check: {}", stats(hover));
        for (dwarves, orders) in [(3, 10), (50, 50), (50, 200)] {
            let mut sim = Sim::with_size(42, size, dwarves, true);
            let (given, ordering) = order_nearest(&mut sim, orders);
            println!(
                "  {dwarves} dwarves, {given} orders: order_dig {}; ticks {}",
                stats(ordering),
                stats(ticks(&mut sim))
            );
        }
        let mut free = Sim::with_size(42, size, 50, true);
        println!("  50 dwarves on free time: {}", stats(ticks(&mut free)));
        let (cells, stacked, t) = haul_ticks(Sim::with_size(42, size, 50, true));
        println!(
            "  50 dwarves hauling, {cells} cells, {stacked} stacked: {}",
            stats(t)
        );
        // A played game's save: the 50 dwarves after their 600 ticks of free time.
        let start = Instant::now();
        let json = free.save_json();
        let save_time = start.elapsed();
        let start = Instant::now();
        Sim::load_json(&json).expect("loads");
        println!(
            "  save after free time: {} KB in {:.1} ms, load {:.1} ms",
            json.len() / 1000,
            ms(save_time),
            ms(start.elapsed())
        );
    }
}

/// The time of each of 600 ticks.
fn ticks(sim: &mut Sim) -> Vec<Duration> {
    (0..600)
        .map(|_| {
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect()
}

/// The blocks within `across` cells (x and z) and `levels` levels of `at`, nearest first.
fn near(sim: &Sim, at: Pos, across: i32, levels: i32) -> Vec<Pos> {
    let s = sim.world().size();
    let mut cells: Vec<Pos> = ((at.y - levels).max(1)..=(at.y + levels).min(s.y - 1))
        .flat_map(|y| {
            ((at.z - across).max(0)..=(at.z + across).min(s.z - 1)).flat_map(move |z| {
                ((at.x - across).max(0)..=(at.x + across).min(s.x - 1))
                    .map(move |x| Pos::new(x, y, z))
            })
        })
        .collect();
    cells.sort_by_key(|p| ((p.x - at.x).abs() + (p.z - at.z).abs(), *p));
    cells
}

/// Up to `orders` dig orders, one at a time, on the blocks nearest the first dwarf that the sim
/// takes: how many, and each `order_dig`'s time.
fn order_nearest(sim: &mut Sim, orders: usize) -> (usize, Vec<Duration>) {
    let at = sim.dwarves()[0].pos;
    let reaches = sim.reaches();
    let mut times = Vec::new();
    for p in near(sim, at, 24, 3) {
        if times.len() == orders {
            break;
        }
        if sim.check_order_with(p, OrderKind::Dig, &reaches).is_ok() {
            let start = Instant::now();
            let ok = sim.order_dig(p).is_ok();
            if ok {
                times.push(start.elapsed());
            }
        }
    }
    (times.len(), times)
}

/// How the levels under a game's world cost (`Sim::deepened`), 128 cells across: `cargo test --release -p terrier-sim --test timing depth -- --ignored --nocapture`.
#[test]
#[ignore = "timing, run on demand"]
fn depth_timing() {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let line = |mut t: Vec<Duration>| {
        t.sort();
        let mean = t.iter().sum::<Duration>() / t.len() as u32;
        format!(
            "{:.3} / {:.2} / {:.2}",
            ms(mean),
            ms(t[t.len() * 99 / 100]),
            ms(t[t.len() - 1])
        )
    };
    for more in [0, 24, 40, 72, 104] {
        let size = Pos::new(128, worldgen::DEFAULT_SIZE.y, 128);
        let new = |count| Sim::with_size(42, size, count, false).deepened(more);
        let start = Instant::now();
        let sim = new(3);
        let made = start.elapsed();
        let start = Instant::now();
        std::hint::black_box(sim.reaches());
        let reach = start.elapsed();
        let start = Instant::now();
        let json = sim.save_json();
        let saved = start.elapsed();
        let start = Instant::now();
        Sim::load_json(&json).expect("loads");
        println!(
            "{} levels: made {:.0} ms, reach {:.2} ms, save {} KB in {:.1} ms, load {:.1} ms",
            size.y + more,
            ms(made),
            ms(reach),
            json.len() / 1000,
            ms(saved),
            ms(start.elapsed())
        );
        for (dwarves, orders) in [(3, 10), (50, 200)] {
            let mut sim = new(dwarves);
            let (given, ordering) = order_nearest(&mut sim, orders);
            println!(
                "  {dwarves} dwarves, {given} orders: order_dig {}; ticks {}",
                line(ordering),
                line(ticks(&mut sim))
            );
        }
    }
}
