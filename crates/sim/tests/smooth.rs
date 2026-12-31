//! Smoothing walls and floors (`OrderKind::Smooth`, `SmoothFloor`): a dwarf works a wall's sides or a
//! floor's top smooth, and nothing else
//! about the block changes.

use terrier_sim::{
    BlockKind, DigError, DwarfId, Event, HUNGER_FULL, OrderKind, Pos, SMOOTH_HITS, Sim,
    TORCH_STEPS, World,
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

/// The block stays under him: a dwarf on top of a wall to smooth is in nobody's way.
#[test]
fn nobody_steps_off_a_wall_being_smoothed() {
    let wall = Pos::new(8, Y, 5);
    let (worker, on_top) = (Pos::new(7, Y, 5), wall.up());
    let mut sim = Sim::with_world(1, room().world().clone(), &[worker, on_top]);
    sim.set_free_time(false);
    sim.order(wall, OrderKind::Smooth).unwrap();
    for _ in 0..200 {
        sim.tick();
        let d = &sim.dwarves()[1];
        assert_eq!((d.pos, d.movement()), (on_top, None), "{:?}", d.why());
    }
    assert!(sim.world().is_smooth(wall));
}

/// The same on his free time: while the order waits (the only dwarf who gets to it sleeps), he passes
/// it on the wall as he would with no order.
#[test]
fn free_time_on_a_wall_to_smooth_is_as_with_no_order() {
    // A chamber under a roof, and open ground on top of its wall.
    let mut world = World::new(SIZE);
    for y in 0..=Y + 1 {
        for z in 0..SIZE.z {
            for x in 0..SIZE.x {
                let chamber = y == Y && (4..8).contains(&x) && (4..8).contains(&z);
                if !chamber && (y <= Y || x < 8) {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
    }
    let wall = Pos::new(8, Y, 5);
    let mut plain = Sim::with_world(1, world, &[Pos::new(5, Y, 5), wall.up()]);
    plain.set_gauges(DwarfId(0), HUNGER_FULL, 0);
    let mut ordered = plain.clone();
    ordered.order(wall, OrderKind::Smooth).unwrap();
    for t in 0..600 {
        plain.tick();
        ordered.tick();
        let where_to = |s: &Sim| (s.dwarves()[1].pos, s.dwarves()[1].movement().map(|m| m.to));
        assert_eq!(where_to(&ordered), where_to(&plain), "tick {t}");
    }
    assert_eq!(ordered.tasks().len(), 1, "nobody could work it meanwhile");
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

/// A closed room of 4 by 4 under a roof, a floor below it a corridor, its dwarves inside.
fn closed_room(dwarves: &[Pos]) -> (Sim, Vec<Pos>) {
    let mut world = World::new(SIZE);
    for y in 0..6 {
        for z in 0..SIZE.z {
            for x in 0..SIZE.x {
                world.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    let cells: Vec<Pos> = (4..8)
        .flat_map(|z| (4..8).map(move |x| Pos::new(x, Y, z)))
        .collect();
    for &p in &cells {
        world.set(p, BlockKind::Air);
    }
    let mut sim = Sim::with_world(1, world, dwarves);
    sim.set_free_time(false);
    sim.set_needs(false);
    (sim, cells.into_iter().map(Pos::down).collect())
}

/// Every cell of the room ordered at once: the dwarves stand on floors still to do, never on the one
/// they work, and end them all. The blocks stay, no stone comes off.
#[test]
fn a_whole_floor_is_smoothed_by_those_who_stand_on_it() {
    for dwarves in [
        vec![Pos::new(5, Y, 5)],
        vec![Pos::new(5, Y, 5), Pos::new(6, Y, 6), Pos::new(4, Y, 7)],
    ] {
        let (mut sim, floor) = closed_room(&dwarves);
        let given = sim.order_area(&floor, OrderKind::SmoothFloor);
        assert!(given.iter().all(Result::is_ok), "{given:?}");
        for _ in 0..4000 {
            for e in sim.tick().events {
                if let Event::DigHit { target, dwarf, .. } = e {
                    let feet = sim.dwarves()[dwarf.0 as usize].pos;
                    assert_eq!(feet.y, target.y + 1);
                    assert_ne!(feet.down(), target, "not under his own feet");
                }
                assert!(!matches!(e, Event::OrderFailed { .. }), "{e:?}");
            }
        }
        assert!(sim.tasks().is_empty(), "{} left", sim.tasks().len());
        for &p in &floor {
            assert!(sim.world().is_smooth_floor(p) && sim.world().is_full(p));
            assert!(!sim.world().is_smooth(p), "its sides are raw");
            assert_eq!(
                sim.order(p, OrderKind::SmoothFloor),
                Err(DigError::AlreadySmooth)
            );
        }
        assert_eq!(sim.loose_items().count(), 0);
    }
}

#[test]
fn only_a_floor_under_a_roof_can_be_smoothed() {
    let (sim, floor) = closed_room(&[Pos::new(5, Y, 5)]);
    let check = |sim: &Sim, p| sim.check_order(p, OrderKind::SmoothFloor);
    assert_eq!(check(&sim, floor[0]), Ok(()));
    let wall = Pos::new(8, Y, 5);
    assert_eq!(check(&sim, wall), Err(DigError::NotRoomFloor));
    // Under the sky.
    let open = check(&room(), Pos::new(5, Y - 1, 6));
    assert_eq!(open, Err(DigError::NotRoomFloor));
}

/// A block can be the wall of one level and the floor of the next: each is smoothed for itself, in
/// either order, and a save keeps both, work under way included.
#[test]
fn a_block_keeps_its_smooth_sides_and_its_smooth_top_apart() {
    use terrier_sim::{Block, Dir};
    let raw = Block::cube(BlockKind::Dirt);
    let torch = Some(Dir::MinusZ);
    let both = raw.with_smooth_sides(torch).with_smooth_floor();
    assert_eq!(both, raw.with_smooth_floor().with_smooth_sides(torch));
    assert!(both.is_smooth() && both.is_smooth_floor() && both.is_full());
    assert_eq!(both.torch(), torch);
    let torches = [None].into_iter().chain(Dir::ALL.map(Some));
    let mut codes = Vec::new();
    for t in torches {
        for b in [
            raw.with_smooth_sides(t),
            raw.with_smooth_floor(),
            raw.with_smooth_sides(t).with_smooth_floor(),
        ] {
            let code = u8::from(b);
            assert_eq!(Block::try_from(code), Ok(b));
            codes.push(code);
        }
    }
    codes.sort();
    codes.dedup();
    assert_eq!(codes.len(), 11, "each its own code");

    let (mut sim, floor) = closed_room(&[Pos::new(5, Y, 5)]);
    sim.order_area(&floor[..3], OrderKind::SmoothFloor);
    for _ in 0..250 {
        let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
        loaded.set_needs(false); // a test switch, not saved
        sim.tick();
        loaded.tick();
        assert_eq!(loaded.save_json(), sim.save_json());
    }
    assert!(sim.world().is_smooth_floor(floor[0]));
}

#[test]
fn a_room_is_smoothed_up_to_its_ceiling_from_its_floor() {
    for height in 2..=6 {
        let mut world = World::new(Pos::new(12, 14, 12));
        for y in 0..12 {
            for z in 0..12 {
                for x in 0..12 {
                    let open = (4..8).contains(&x) && (4..8).contains(&z);
                    if !(open && (Y..Y + height).contains(&y)) {
                        world.set(Pos::new(x, y, z), BlockKind::Rock);
                    }
                }
            }
        }
        let mut sim = Sim::with_world(1, world, &[Pos::new(5, Y, 5)]);
        sim.set_free_time(false);
        sim.set_needs(false);
        let wall = terrier_sim::wall_column(sim.world(), Pos::new(3, Y, 5));
        assert_eq!(wall.len(), height as usize, "{height} high");
        // Once its foot is smooth, what is over it still can be.
        sim.order(wall[0], OrderKind::Smooth).unwrap();
        run(&mut sim, 200);
        let given = sim.order_area(&wall[1..], OrderKind::Smooth);
        assert!(given.iter().all(Result::is_ok), "{given:?}");
        run(&mut sim, 1500);
        assert!(wall.iter().all(|&p| sim.world().is_smooth(p)));
        let over = Pos::new(3, Y + height, 5);
        assert_eq!(
            sim.check_order(over, OrderKind::Smooth),
            Err(DigError::NotWall)
        );
    }
}

#[test]
fn a_torch_is_put_out_and_lit_again_and_a_save_keeps_it() {
    let mut sim = corridor(24);
    for x in 2..26 {
        sim.order(Pos::new(x, Y, 3), OrderKind::Smooth).unwrap();
    }
    run(&mut sim, 60_000);
    let walls: Vec<Pos> = (2..26)
        .map(|x| Pos::new(x, Y, 3))
        .filter(|&p| sim.world().block(p).torch().is_some())
        .collect();
    let (wall, other) = (walls[0], walls[1]);
    let burns = |sim: &Sim, p| sim.world().block(p).hung_torch().is_some_and(|t| t.lit);
    let before = sim.world().block(wall);
    let report = sim.light_torch(wall).unwrap();
    assert!(!report.changed_chunks.is_empty());
    assert!(!burns(&sim, wall) && burns(&sim, other));
    assert_eq!(sim.world().block(wall).torch(), before.torch());
    let mut sim = Sim::load_json(&sim.save_json()).unwrap();
    assert!(!burns(&sim, wall) && burns(&sim, other));
    // The floor over it worked smooth: it hangs there still, out.
    let topped = sim.world().block(wall).with_smooth_floor();
    assert_eq!(terrier_sim::Block::try_from(u8::from(topped)), Ok(topped));
    assert!(topped.hung_torch().is_some_and(|t| !t.lit));
    sim.light_torch(wall).unwrap();
    assert_eq!(sim.world().block(wall), before);
    let bare = (2..26)
        .map(|x| Pos::new(x, Y, 3))
        .find(|p| !walls.contains(p));
    assert!(sim.light_torch(bare.unwrap()).is_none());
}
