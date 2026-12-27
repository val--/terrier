//! Smoothing walls (`OrderKind::Smooth`): a dwarf works a wall's sides smooth, and nothing else
//! about the wall changes.

use terrier_sim::{
    BlockKind, DigError, Event, OrderKind, Pos, SMOOTH_HITS, Sim, TORCH_STEPS, World,
};

const SIZE: Pos = Pos::new(16, 8, 16);
/// The room's floor level: cells x, z 4 to 7, `ROOM_HEIGHT` tall, in solid rock.
const Y: i32 = 3;

/// A room cut in rock, open to the sky, with its dwarf inside.
fn room() -> Sim {
    let mut world = World::new(SIZE);
    for y in 0..=Y {
        for z in 0..SIZE.z {
            for x in 0..SIZE.x {
                let kind = if x == 3 {
                    BlockKind::Dirt
                } else {
                    BlockKind::Rock
                };
                world.set(Pos::new(x, y, z), kind);
            }
        }
    }
    for z in 4..8 {
        for x in 4..8 {
            world.set(Pos::new(x, Y, z), BlockKind::Air);
        }
    }
    let mut sim = Sim::with_world(1, world, &[Pos::new(5, Y, 5)]);
    sim.set_free_time(false);
    sim
}

fn run(sim: &mut Sim, ticks: u32) -> Vec<Event> {
    (0..ticks).flat_map(|_| sim.tick().events).collect()
}

#[test]
fn a_dwarf_smooths_a_wall_from_its_level_and_only_its_sides_change() {
    let mut sim = room();
    let (rock, dirt) = (Pos::new(8, Y, 5), Pos::new(3, Y, 6));
    let before = sim.world().clone();
    let stones = sim.loose_items().count();
    for wall in [rock, dirt] {
        sim.order(wall, OrderKind::Smooth).unwrap();
        assert_eq!(
            sim.order(wall, OrderKind::Smooth),
            Err(DigError::AlreadyOrdered)
        );
    }
    let mut changed = Vec::new();
    let mut hits = 0;
    for _ in 0..400 {
        let report = sim.tick();
        for e in &report.events {
            if let Event::DigHit { target, dwarf, .. } = *e {
                hits += 1;
                let feet = sim.dwarves()[dwarf.0 as usize].pos;
                assert_eq!(feet.y, target.y, "worked from its own level");
            }
        }
        changed.extend(report.changed_blocks.iter().map(|c| c.pos));
    }
    assert_eq!(hits, 2 * SMOOTH_HITS);
    changed.sort();
    assert_eq!(changed, [dirt, rock], "the views hear of it");
    let world = sim.world().clone();
    for wall in [rock, dirt] {
        assert!(world.is_smooth(wall) && world.is_full(wall));
        assert_eq!(world.get(wall), before.get(wall), "still the same material");
        assert_eq!(
            sim.order(wall, OrderKind::Smooth),
            Err(DigError::AlreadySmooth)
        );
    }
    assert_eq!(
        sim.loose_items().count(),
        stones,
        "no stone comes off a wall"
    );
    assert!(sim.tasks().is_empty());
}

#[test]
fn only_a_wall_of_a_room_can_be_smoothed() {
    let sim = room();
    let check = |p| sim.check_order(p, OrderKind::Smooth);
    assert_eq!(check(Pos::new(8, Y, 5)), Ok(()));
    // The corner touches no open cell; the floor is under one; the rock behind the wall.
    for p in [Pos::new(8, Y, 8), Pos::new(5, Y - 1, 5), Pos::new(9, Y, 5)] {
        assert_eq!(check(p), Err(DigError::NotWall), "{p:?}");
    }
    assert_eq!(check(Pos::new(5, Y, 5)), Err(DigError::NotSolid));
    assert_eq!(check(Pos::new(-1, Y, 5)), Err(DigError::OutOfBounds));
}

#[test]
fn an_area_takes_the_walls_in_it_and_every_one_gets_smoothed() {
    let mut sim = room();
    let area: Vec<Pos> = (3..=8)
        .flat_map(|z| (3..=8).map(move |x| Pos::new(x, Y, z)))
        .collect();
    let given = (sim.order_area(&area, OrderKind::Smooth).iter())
        .filter(|r| r.is_ok())
        .count();
    assert_eq!(given, 16, "the four sides of 4 walls, not the corners");
    run(&mut sim, 1500);
    let smooth = area.iter().filter(|&&p| sim.world().is_smooth(p)).count();
    assert_eq!(smooth, 16);
}

/// A corridor in rock, `long` cells of x from 2, one wide, under a roof.
fn corridor(long: i32) -> Sim {
    let size = Pos::new(long + 4, 8, 9);
    let mut world = World::new(size);
    for y in 0..6 {
        for z in 0..size.z {
            for x in 0..size.x {
                world.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    for x in 2..2 + long {
        world.set(Pos::new(x, Y, 4), BlockKind::Air);
    }
    let mut sim = Sim::with_world(1, world, &[Pos::new(2, Y, 4)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    sim
}

/// The cells torches hang in.
fn torches(sim: &Sim) -> Vec<Pos> {
    let world = sim.world();
    let size = world.size();
    (0..size.z)
        .flat_map(|z| (0..size.x).map(move |x| Pos::new(x, Y, z)))
        .filter_map(|p| Some(world.block(p).torch()?.step(p, 0)))
        .collect()
}

#[test]
fn torches_come_with_the_walls_spaced_under_a_roof_only() {
    let mut sim = corridor(24);
    let walls: Vec<Pos> = (2..26)
        .flat_map(|x| [Pos::new(x, Y, 3), Pos::new(x, Y, 5)])
        .collect();
    assert!(torches(&sim).is_empty(), "none on raw walls");
    sim.order_area(&walls, OrderKind::Smooth);
    run(&mut sim, 4000);
    assert!(walls.iter().all(|&p| sim.world().is_smooth(p)));
    let mut at = torches(&sim);
    at.sort();
    assert!(at.len() >= 3, "{at:?}");
    for pair in at.windows(2) {
        let steps = (pair[1].x - pair[0].x) as u32;
        assert!(steps > TORCH_STEPS, "{at:?}");
        assert!(steps <= 2 * TORCH_STEPS + 2, "a dark stretch: {at:?}");
    }
    // None at an end: the corridor's corners.
    assert!(at.iter().all(|p| (3..25).contains(&p.x)), "{at:?}");
    let loaded = Sim::load_json(&sim.save_json()).unwrap();
    assert_eq!(torches(&loaded).len(), at.len());

    // Open to the sky: the sun is enough.
    let mut sim = room();
    let area: Vec<Pos> = (4..8).map(|z| Pos::new(8, Y, z)).collect();
    sim.order_area(&area, OrderKind::Smooth);
    run(&mut sim, 500);
    assert!(area.iter().all(|&p| sim.world().is_smooth(p)));
    assert!(torches(&sim).is_empty());
}

#[test]
fn a_doorway_gets_no_torch_and_each_room_its_own() {
    let mut world = World::new(SIZE);
    for y in 0..6 {
        for z in 0..SIZE.z {
            for x in 0..SIZE.x {
                world.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    // Two rooms of 3 by 3 and the door between them.
    let rooms = (2..5).chain(6..9).flat_map(|x| (4..7).map(move |z| (x, z)));
    for (x, z) in rooms.chain([(5, 5)]) {
        world.set(Pos::new(x, Y, z), BlockKind::Air);
    }
    let mut sim = Sim::with_world(1, world, &[Pos::new(5, Y, 5)]);
    sim.set_free_time(false);
    sim.set_needs(false);
    // The jambs first, by a dwarf standing in the door.
    for z in [4, 6] {
        sim.order(Pos::new(5, Y, z), OrderKind::Smooth).unwrap();
    }
    run(&mut sim, 200);
    let all: Vec<Pos> = (1..10)
        .flat_map(|x| (3..8).map(move |z| Pos::new(x, Y, z)))
        .collect();
    sim.order_area(&all, OrderKind::Smooth);
    run(&mut sim, 3000);
    let at = torches(&sim);
    assert!(at.iter().all(|p| p.x != 5), "{at:?}");
    assert!(
        at.iter().any(|p| p.x < 5) && at.iter().any(|p| p.x > 5),
        "{at:?}"
    );
}

#[test]
fn a_smooth_wall_is_dug_as_any_other_and_what_is_behind_it_is_raw() {
    let mut sim = room();
    let wall = Pos::new(8, Y, 5);
    sim.order(wall, OrderKind::Smooth).unwrap();
    run(&mut sim, 200);
    assert!(sim.world().is_smooth(wall));
    sim.order(wall, OrderKind::Dig).unwrap();
    run(&mut sim, 200);
    assert!(sim.world().is_air(wall));
    assert!(!sim.world().is_smooth(Pos::new(9, Y, 5)));
}

#[test]
fn smooth_walls_and_the_work_on_them_survive_a_save() {
    let mut sim = room();
    let wall = Pos::new(8, Y, 5);
    sim.order(wall, OrderKind::Smooth).unwrap();
    run(&mut sim, 200);
    sim.order(Pos::new(3, Y, 6), OrderKind::Smooth).unwrap();
    // Saved at every tick of the second wall's work: the loaded game goes on the same.
    for _ in 0..60 {
        let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
        assert!(loaded.world().is_smooth(wall));
        sim.tick();
        loaded.tick();
        assert_eq!(loaded.save_json(), sim.save_json());
    }
    assert!(sim.world().is_smooth(Pos::new(3, Y, 6)));
}
