//! `Sim::deepened`: more rock under a world, and a game that goes on as it would have.

use terrier_sim::world::BlockKind;
use terrier_sim::{Pos, Sim, TREE_LEVELS, tree_height, tree_variant};

const MORE: i32 = TREE_LEVELS;

fn higher(p: Pos) -> Pos {
    p.offset(0, MORE, 0)
}

/// A colony at work: digs ordered round the first dwarf, a stockpile's hauls and free time under way.
fn at_work(caverns: bool) -> Sim {
    let mut sim = Sim::with_dwarves(42, 5, caverns);
    let at = sim.dwarves()[0].pos;
    for dx in 1..9 {
        for dz in -4..5 {
            let _ = sim.order_dig(at.offset(dx, -1, dz));
        }
    }
    for _ in 0..150 {
        sim.tick();
    }
    sim
}

#[test]
fn everything_keeps_its_place_over_the_ground() {
    for caverns in [false, true] {
        let sim = at_work(caverns);
        let deep = sim.clone().deepened(MORE);
        let size = sim.world().size();
        assert_eq!(deep.world().size(), higher(size));
        for x in 0..size.x {
            for z in 0..size.z {
                for y in 0..size.y {
                    let p = Pos::new(x, y, z);
                    assert_eq!(deep.world().block(higher(p)), sim.world().block(p));
                    assert_eq!(deep.known().contains(higher(p)), sim.known().contains(p));
                    let stands = |s: &Sim, p: Pos| {
                        s.world()
                            .object_at(p)
                            .map(|o| (o.kind, tree_height(p), tree_variant(p)))
                    };
                    assert_eq!(stands(&deep, higher(p)), stands(&sim, p));
                }
                for y in 0..MORE {
                    let p = Pos::new(x, y, z);
                    assert_eq!(deep.world().get(p), BlockKind::Rock);
                    assert_eq!(deep.known().contains(p), !caverns);
                }
            }
        }
        for (d, was) in deep.dwarves().iter().zip(sim.dwarves()) {
            assert_eq!(d.pos, higher(was.pos));
        }
        let loaded = Sim::load_json(&deep.save_json()).expect("a deeper game is a sound save");
        assert!(loaded == deep);
    }
}

#[test]
fn a_deeper_game_goes_on_the_same() {
    let mut sim = at_work(false);
    let mut deep = sim.clone().deepened(MORE);
    assert!(sim.tasks().iter().count() > 0, "nothing left to do");
    for tick in 0..3000 {
        sim.tick();
        deep.tick();
        let was: Vec<Pos> = sim.dwarves().iter().map(|d| higher(d.pos)).collect();
        let now: Vec<Pos> = deep.dwarves().iter().map(|d| d.pos).collect();
        assert_eq!(now, was, "tick {tick}");
    }
    assert!(sim.deepened(MORE) == deep);
}

#[test]
fn the_new_levels_are_dug_down_to_the_bedrock() {
    let sim = Sim::with_dwarves(42, 3, false).deepened(MORE);
    let at = sim.dwarves()[0].pos;
    let foot = Pos::new(at.x + 2, 1, at.z);
    let top = sim.world().surface_level(foot.x, foot.z).unwrap();
    assert!(top > MORE);
    assert!(sim.check_dig(foot.down()).is_err(), "bedrock");
    let ordered =
        (foot.y..top).filter(|&y| sim.world().get(Pos::new(foot.x, y, foot.z)) == BlockKind::Rock);
    assert!(ordered.count() > MORE as usize);
}
