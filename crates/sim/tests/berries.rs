//! Berries: who picks them and when, where they go, and that the bushes bear again.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use terrier_sim::wild::{Wild, bears, wild};
use terrier_sim::*;

const SIDE: i32 = 64;
const TOP: i32 = 3;

/// A meadow at level `TOP`, dwarves in its middle.
fn meadow(dwarves: i32) -> Sim {
    let mut w = World::new(Pos::new(SIDE, 12, SIDE));
    for z in 0..SIDE {
        for x in 0..SIDE {
            for y in 0..TOP {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
            w.set(Pos::new(x, TOP, z), BlockKind::Grass);
        }
    }
    let spawns: Vec<Pos> = (0..dwarves).map(|i| cell(32 + i, 32)).collect();
    Sim::with_world(3, w, &spawns)
}

fn cell(x: i32, z: i32) -> Pos {
    Pos::new(x, TOP + 1, z)
}

fn edited(sim: &Sim, edit: impl FnOnce(&mut Value)) -> Sim {
    let mut v: Value = serde_json::from_str(&sim.save_json()).unwrap();
    edit(&mut v["sim"]);
    Sim::load_json(&v.to_string()).unwrap()
}

fn with_rations(sim: &Sim, n: u32) -> Sim {
    edited(sim, |s| {
        let at = |k: u32| json!({"x": 30 + k as i32 * 2, "y": TOP + 1, "z": 36});
        s["items"]["loose"] = (0..n.div_ceil(5))
            .map(|k| json!([[at(k), "Ration"], (n - 5 * k).min(5)]))
            .collect();
    })
}

fn bushes() -> Vec<Pos> {
    (0..SIDE)
        .flat_map(|z| (0..SIDE).map(move |x| cell(x, z)))
        .filter(|p| wild(p.down()) == Some(Wild::Bush) && bears(p.down()))
        .collect()
}

fn gathering(d: &Dwarf) -> bool {
    matches!(d.why(), Why::Berries { .. } | Why::BringBerries)
}

/// Nothing to do, they fill the stock up to what a colony starts with, each bush picked giving one ration, in crates by the start; then
/// they stop. A bush picked is bare for a day.
#[test]
fn idle_dwarves_store_berries_and_the_bushes_bear_again() {
    let mut sim = with_rations(&meadow(2), 20);
    let all = bushes();
    assert!(all.len() > 20, "{}", all.len());
    assert!(all.iter().all(|&b| sim.ripe(b)));
    let (mut picked, mut eaten, mut first) = (0, 0, None);
    while sim.rations() < 30 {
        let report = sim.tick();
        for &b in &report.bushes {
            assert!(all.contains(&b) && !sim.ripe(b) && sim.picked(b));
            picked += 1;
            first.get_or_insert((b, sim.tick_count()));
        }
        eaten += (report.events.iter())
            .filter(|e| matches!(e, Event::Eating { .. }))
            .count() as u32;
        assert_eq!(sim.rations() + eaten, 20 + picked);
        let going: Vec<Pos> = sim.dwarves().iter().filter_map(Dwarf::picks).collect();
        assert_eq!(going.iter().collect::<BTreeSet<_>>().len(), going.len());
        assert!(sim.tick_count() < 9000, "{} rations", sim.rations());
    }
    for (c, kind, n) in sim.items_on_ground() {
        assert!(kind == ItemKind::Ration && n <= STACK_MAX);
        assert!((c.x - 32).abs() + (c.z - 32).abs() < 20, "{c:?}");
    }
    let (bush, at) = first.expect("picked");
    while sim.tick_count() < at + BERRIES_GROW_TICKS {
        assert!(!sim.ripe(bush));
        let report = sim.tick();
        assert_eq!(report.bushes.contains(&bush), sim.ripe(bush));
    }
    assert!(sim.ripe(bush), "a day later");
}

/// Food enough for a day: the orders first. Less: half of them go for berries first.
#[test]
fn work_comes_first_until_the_food_is_low() {
    for (rations, gatherers) in [(20, 0), (3, 2)] {
        let mut sim = with_rations(&meadow(4), rations);
        for x in 28..40 {
            sim.order_dig(Pos::new(x, TOP, 29)).unwrap();
        }
        sim.tick();
        let n = sim.dwarves().iter().filter(|d| gathering(d)).count();
        assert_eq!(n, gatherers, "{rations} rations");
        assert_eq!(
            sim.dwarves()
                .iter()
                .filter(|d| d.job_target().is_some())
                .count(),
            4 - gatherers
        );
    }
}

#[test]
fn berries_go_to_the_stockpile_when_there_is_one() {
    let mut sim = meadow(1);
    sim.designate_stockpile(cell(34, 34), cell(35, 34)).unwrap();
    while sim.rations() < 10 {
        sim.tick();
        assert!(sim.tick_count() < 9000);
    }
    while sim.dwarves()[0].carrying().is_some() {
        sim.tick();
    }
    let stacked: u32 = sim.stockpile().filter_map(|(_, s)| Some(s?.1)).sum();
    assert_eq!(stacked, 10, "both stacks full");
    assert_eq!(sim.loose_items().count(), 0);
}

/// Saved at any moment of it, the game goes on the same; very tired, he puts down what he brings.
#[test]
fn a_load_goes_on_the_same_and_sleep_takes_him_off_it() {
    let moments = [
        ("goes", Why::Berries { picking: false }),
        ("picks", Why::Berries { picking: true }),
        ("brings", Why::BringBerries),
    ];
    for (what, moment) in moments {
        let mut sim = meadow(1);
        while sim.dwarves()[0].why() != moment {
            sim.tick();
            assert!(sim.tick_count() < 2000, "{what}");
        }
        sim.tick();
        let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
        assert_eq!(loaded, sim, "{what}");
        let food = sim.rations();
        let mut tired = edited(&sim, |s| {
            s["dwarves"][0]["needs"] = json!({"hunger": HUNGER_FULL, "sleep": SLEEP_URGENT - 1});
        });
        for t in 0..1500 {
            assert_eq!(loaded.tick(), sim.tick(), "{what}, {t} ticks after");
        }
        assert_eq!(loaded.save_json(), sim.save_json());
        for _ in 0..30 {
            tired.tick();
        }
        assert!(
            matches!(tired.dwarves()[0].why(), Why::Sleep { .. }),
            "{what}"
        );
        assert_eq!(tired.rations(), food, "{what}: nothing lost");
    }
}

/// A bush ordered dug, or with something on it, is left alone.
#[test]
fn a_bush_ordered_dug_is_left_alone() {
    let mut sim = meadow(1);
    let bush = loop {
        sim.tick();
        if let Some(bush) = sim.dwarves()[0].picks() {
            break bush;
        }
    };
    sim.order_dig(bush.down()).unwrap();
    sim.tick();
    assert!(!sim.picked(bush) && sim.dwarves()[0].picks() != Some(bush));
}

#[test]
fn load_refuses_impossible_berries() {
    let mut sim = meadow(2);
    while sim.dwarves()[0].picks().is_none() {
        sim.tick();
    }
    let bush = sim.dwarves()[0].picks().unwrap();
    let save: Value = serde_json::from_str(&sim.save_json()).unwrap();
    let at = json!({"x": bush.x, "y": bush.y, "z": bush.z});
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut v = save.clone();
        edit(&mut v["sim"]);
        matches!(
            Sim::load_json(&v.to_string()),
            Err(LoadError::Inconsistent(_))
        )
    };
    assert!(!refused(&|_| ()));
    assert!(refused(
        &|s| s["dwarves"][0]["job"]["Pick"]["left"] = json!(0)
    ));
    assert!(refused(&|s| s["bushes"]["picked"] = json!([[at, 1]])));
    assert!(refused(
        &|s| s["bushes"]["picked"] = json!([[{"x": 1, "y": 4, "z": 1}, 1u64 << 40]])
    ));
}

/// Generated worlds, no food left and nothing else to do: they live on berries, in the smallest world and the game's.
#[test]
fn a_colony_lives_on_berries() {
    for (seed, side, dwarves) in [(1, 64, 3), (42, 64, 3), (7, 192, 10)] {
        let mut sim = Sim::with_size(seed, Pos::new(side, 64, side), dwarves, true);
        sim.set_needs(false);
        sim.set_needs(true);
        let mut starved = 0;
        let mut low = u32::MAX;
        for t in 0..3 * day::DAY_TICKS {
            starved += (sim.tick().events.iter())
                .filter(|e| {
                    matches!(
                        e,
                        Event::NeedEmpty {
                            need: Need::Hunger,
                            ..
                        }
                    )
                })
                .count();
            if t > day::DAY_TICKS {
                low = low.min(sim.rations());
            }
        }
        println!(
            "seed {seed}, {side}: {low} rations at least, {} now",
            sim.rations()
        );
        assert_eq!(starved, 0, "seed {seed}");
        assert!(low > dwarves as u32, "seed {seed}: {low} rations");
    }
}
