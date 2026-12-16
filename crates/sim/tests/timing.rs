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
    let sim = Sim::new(42);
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
        let with = sim.check_dig_with(hit.block, &reach);
        check_with.push(start.elapsed());
        assert_eq!(with, result);
    }
    report("raycast", raycast);
    println!("check_dig: {unreachable} of the hovered blocks are unreachable");
    report("check_dig", check);
    report("check_dig_with(reach)", check_with);
}

#[test]
#[ignore = "timing, run on demand"]
fn tick_timing() {
    let mut sim = Sim::new(42);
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
    let mut sim = Sim::with_dwarves(42, dwarves);
    let d = sim.dwarves()[0].pos;
    let s = sim.world().size();
    let reaches = sim.reaches();
    let mut targets: Vec<Pos> = (1..s.y)
        .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
        .filter(|&p| sim.check_dig_with(p, &reaches).is_ok())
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
    let mut sim = Sim::with_dwarves(42, 50);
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
    let size = Pos::new(48, 24, 48);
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
    let spawns: Vec<Pos> = (0..50)
        .map(|i| Pos::new(2 + i % 10, 10, 12 + i / 10))
        .collect();
    let mut sim = Sim::with_world(42, world, &spawns);
    let targets: Vec<Pos> = (14..34)
        .flat_map(|z| (16..36).map(move |x| Pos::new(x, 10, z)))
        .collect();
    let start = Instant::now();
    let given = (sim.order_area(&targets, OrderKind::Dig).iter())
        .filter(|r| r.is_ok())
        .count();
    println!(
        "order_area over 20 by 20 blocks, {given} ordered: {:?}",
        start.elapsed()
    );
    let ticks: Vec<Duration> = (0..600)
        .map(|_| {
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect();
    println!("{} tasks left after 600 ticks", sim.tasks().len());
    report(
        "tick with 50 dwarves and a 20 by 20 area waiting in the rock",
        ticks,
    );
}

/// 50 dwarves and no order, a stockpile of up to 100 cells next to the first dwarf and 400 loose
/// stones on the known floor nearest him, 2 per cell: 600 ticks of hauling.
#[test]
#[ignore = "timing, run on demand"]
fn haul_tick_timing_50_dwarves_400_stones() {
    let sim = Sim::with_dwarves(42, 50);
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
    let ticks: Vec<Duration> = (0..600)
        .map(|_| {
            let start = Instant::now();
            sim.tick();
            start.elapsed()
        })
        .collect();
    let stacked: u32 = (sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .sum();
    println!("haul: {cells} stockpile cells, {stacked} of 400 stones stacked after 600 ticks");
    report("tick with 50 dwarves hauling 400 stones", ticks);
}
