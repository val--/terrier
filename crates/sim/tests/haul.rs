//! Hauling: dwarves with no task carry loose items to the stockpile, one at a time, digging first;
//! what becomes of a haul when the world changes under it; hauls in saves.

use terrier_sim::*;

/// 16 x 12 x 16, rock up to y = 2 (dwarves stand at y = 3) plus `extra`, free time off unless
/// `free`.
fn sim_on_rock(extra: &[(Pos, BlockKind)], dwarves: &[Pos], free: bool) -> Sim {
    let mut w = World::new(Pos::new(16, 12, 16));
    for y in 0..=2 {
        for z in 0..16 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    for &(p, kind) in extra {
        w.set(p, kind);
    }
    let mut sim = Sim::with_world(1, w, dwarves);
    sim.set_free_time(free);
    sim
}

/// `sim` saved and loaded with `stones` (cell, how many) lying loose.
fn with_stones(sim: &Sim, stones: &[(Pos, u32)]) -> Sim {
    let mut value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    value["sim"]["items"]["loose"] = stones
        .iter()
        .map(|&(p, n)| serde_json::json!([[p, "Stone"], n]))
        .collect();
    Sim::load_json(&value.to_string()).expect("stones on known ground")
}

fn loose(sim: &Sim) -> u32 {
    sim.loose_items().map(|(_, _, n)| n).sum()
}

fn stacked(sim: &Sim) -> u32 {
    (sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .sum()
}

fn carried(sim: &Sim) -> u32 {
    sim.dwarves()
        .iter()
        .filter(|d| d.carrying().is_some())
        .count() as u32
}

fn hauling(sim: &Sim) -> bool {
    sim.dwarves().iter().any(|d| d.haul_job().is_some())
}

/// Ticks until `done`, at most `limit`; how many it took. Every tick, no item is lost or made:
/// one more for each rock block dug.
fn run_until(sim: &mut Sim, limit: u64, done: impl Fn(&Sim) -> bool) -> u64 {
    let mut items = loose(sim) + stacked(sim) + carried(sim);
    for t in 0..limit {
        if done(sim) {
            return t;
        }
        let report = sim.tick();
        items += (report.changed_blocks.iter())
            .filter(|c| c.from.kind() == BlockKind::Rock)
            .count() as u32;
        assert_eq!(loose(sim) + stacked(sim) + carried(sim), items, "tick {t}");
    }
    assert!(done(sim), "not done in {limit} ticks");
    limit
}

#[test]
fn an_idle_dwarf_carries_a_loose_stone_to_the_stockpile_at_walking_speed() {
    let sim = sim_on_rock(&[], &[Pos::new(2, 3, 2)], false);
    let mut sim = with_stones(&sim, &[(Pos::new(6, 3, 2), 1)]);
    let pile = Pos::new(10, 3, 2);
    sim.designate_stockpile(pile, pile).unwrap();
    sim.tick();
    let d = &sim.dwarves()[0];
    assert_eq!(
        d.why(),
        Why::Haul {
            kind: ItemKind::Stone,
            carrying: false
        }
    );
    assert_eq!(
        sim.why_text(d.why()),
        "going to fetch a stone for the stockpile"
    );
    assert_eq!(d.activity(), Activity::Walking);
    let fetch = run_until(&mut sim, 200, |s| carried(s) == 1);
    let d = &sim.dwarves()[0];
    assert_eq!(d.pos, Pos::new(6, 3, 2), "picked up where it lay");
    assert_eq!(d.carrying(), Some(ItemKind::Stone));
    assert_eq!(sim.why_text(d.why()), "carrying a stone to the stockpile");
    assert_eq!(loose(&sim), 0);
    let deliver = run_until(&mut sim, 200, |s| !hauling(s));
    assert_eq!(
        sim.stockpile().collect::<Vec<_>>(),
        vec![(pile, Some((ItemKind::Stone, 1)))]
    );
    assert_eq!(sim.dwarves()[0].pos, pile, "put down where he stands");
    // From the tick he took it, four moves each way: hurrying to it empty-handed, walking with
    // it from the step after the pick-up (`Pace`). The pick-up and the put-down take no time.
    let moves = |ticks: u32| 4 * u64::from(ticks);
    assert_eq!(
        (fetch, deliver),
        (moves(FAST_STEP_TICKS), moves(STEP_TICKS))
    );
    // Nothing is hauled out of the stockpile again.
    for _ in 0..100 {
        sim.tick();
    }
    assert!(!hauling(&sim));
    assert_eq!(sim.dwarves()[0].why(), Why::NoTask);
}

/// Haulers top up a stack begun before they start a new one, the nearest begun stack first,
/// and two haulers at once never promise a stack more than `STACK_MAX`: 6 stones from three
/// places, by two dwarves, into a row of 4 stockpile cells fill one stack and begin one more,
/// where taking the place nearest each stone spread them over three.
#[test]
fn hauled_items_top_up_a_begun_stack_before_starting_another() {
    let sim = sim_on_rock(&[], &[Pos::new(10, 3, 6), Pos::new(9, 3, 6)], false);
    let lying = [
        (Pos::new(6, 3, 2), 2),
        (Pos::new(13, 3, 2), 2),
        (Pos::new(10, 3, 0), 2),
    ];
    let mut sim = with_stones(&sim, &lying);
    sim.designate_stockpile(Pos::new(8, 3, 2), Pos::new(11, 3, 2))
        .unwrap();
    run_until(&mut sim, 2000, |s| loose(s) == 0 && !hauling(s));
    let stacks: Vec<u32> = (sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .collect();
    assert_eq!(stacks.iter().sum::<u32>(), 6);
    assert_eq!(stacks.len(), 2, "{:?}", sim.stockpile().collect::<Vec<_>>());
    assert!(stacks.contains(&STACK_MAX));
}

#[test]
fn digging_comes_first_and_a_hauler_finishes_his_carry_before_he_digs() {
    let walls = [Pos::new(2, 3, 6), Pos::new(8, 3, 9)];
    let rock = walls.map(|p| (p, BlockKind::Rock));
    let sim = sim_on_rock(&rock, &[Pos::new(2, 3, 2)], false);
    let mut sim = with_stones(&sim, &[(Pos::new(3, 3, 2), 1)]);
    sim.designate_stockpile(Pos::new(12, 3, 2), Pos::new(12, 3, 2))
        .unwrap();
    sim.order_dig(walls[0]).unwrap();
    sim.tick();
    assert_eq!(
        sim.dwarves()[0].job_target(),
        Some(walls[0]),
        "the dig, though the stone is nearer"
    );
    run_until(&mut sim, 400, |s| s.tasks().is_empty());
    // Two stones now: the one he dug out and the first.
    run_until(&mut sim, 400, |s| carried(s) == 1);
    sim.order_dig(walls[1]).unwrap();
    let mut ticks = 0;
    while sim.dwarves()[0].carrying().is_some() {
        assert_eq!(sim.dwarves()[0].job_target(), None, "the carry first");
        sim.tick();
        ticks += 1;
        assert!(ticks < 400);
    }
    sim.tick();
    assert_eq!(
        sim.dwarves()[0].job_target(),
        Some(walls[1]),
        "then the dig, before the other stone"
    );
    run_until(&mut sim, 1000, |s| s.tasks().is_empty() && !hauling(s));
    run_until(&mut sim, 1000, |s| !hauling(s) && loose(s) == 0);
    assert_eq!(stacked(&sim), 3);
}

#[test]
fn with_no_free_place_nobody_hauls_and_the_dwarves_go_back_to_free_time() {
    let dwarves = [Pos::new(2, 3, 2), Pos::new(3, 3, 2)];
    let sim = sim_on_rock(&[], &dwarves, true);
    let mut sim = with_stones(&sim, &[(Pos::new(6, 3, 6), 7)]);
    let pile = Pos::new(10, 3, 10);
    sim.designate_stockpile(pile, pile).unwrap();
    let mut full = Vec::new();
    for _ in 0..800 {
        let report = sim.tick();
        full.extend(
            (report.events.into_iter()).filter(|e| matches!(e, Event::StockpileFull { .. })),
        );
    }
    assert_eq!(
        sim.stockpile().collect::<Vec<_>>(),
        vec![(pile, Some((ItemKind::Stone, STACK_MAX)))]
    );
    assert_eq!(loose(&sim), 2);
    assert!(!hauling(&sim));
    assert!(
        sim.dwarves().iter().all(|d| d.pastime().is_some()),
        "free time"
    );
    assert!(
        matches!(full[..], [Event::StockpileFull { loose: 2, .. }]),
        "told once: {full:?}"
    );
}

#[test]
fn a_place_lost_on_the_way_sends_the_hauler_to_another_or_he_puts_the_stone_down() {
    let (near, far) = (Pos::new(12, 3, 2), Pos::new(12, 3, 8));
    let start = |sim: &Sim| {
        let mut sim = with_stones(sim, &[(Pos::new(3, 3, 2), 1)]);
        sim.designate_stockpile(near, near).unwrap();
        sim.designate_stockpile(far, far).unwrap();
        run_until(&mut sim, 200, |s| carried(s) == 1);
        let to = sim.dwarves()[0].haul_job().unwrap().to;
        assert_eq!(to, near, "the place nearest the stone");
        sim
    };
    let base = sim_on_rock(&[], &[Pos::new(2, 3, 2)], false);

    // Taken out of the stockpile: on to the other one.
    let mut sim = start(&base);
    sim.remove_stockpile(near, near);
    // Checked as his move under way ends.
    let to = |s: &Sim| s.dwarves()[0].haul_job().map(|h| h.to);
    run_until(&mut sim, u64::from(STEP_TICKS), |s| to(s) != Some(near));
    assert_eq!(to(&sim), Some(far));
    run_until(&mut sim, 400, |s| !hauling(s));
    assert_eq!(
        sim.stockpile().collect::<Vec<_>>(),
        vec![(far, Some((ItemKind::Stone, 1)))]
    );

    // Taken out of a game just loaded, before its first tick: the same.
    let mut sim = Sim::load_json(&start(&base).save_json()).unwrap();
    sim.remove_stockpile(near, near);
    assert_eq!(to(&sim), Some(far));
    run_until(&mut sim, 400, |s| !hauling(s));
    assert_eq!(
        sim.stockpile().next(),
        Some((far, Some((ItemKind::Stone, 1))))
    );

    // Both taken out: he puts it down where he is.
    let mut sim = start(&base);
    sim.remove_stockpile(near, far);
    run_until(&mut sim, u64::from(STEP_TICKS), |s| !hauling(s));
    let at = sim.dwarves()[0].pos;
    assert_eq!(
        sim.loose_items().collect::<Vec<_>>(),
        vec![(at, ItemKind::Stone, 1)]
    );
}

#[test]
fn a_hauler_follows_the_stone_when_its_floor_is_dug_out() {
    // A (far) takes the haul, B (beside it) the dig down under the stone: digging first, the
    // nearest dwarf.
    let stone = Pos::new(8, 3, 12);
    let dwarves = [Pos::new(2, 3, 2), Pos::new(8, 3, 14)];
    let sim = sim_on_rock(&[], &dwarves, false);
    let mut sim = with_stones(&sim, &[(stone, 1)]);
    sim.designate_stockpile(Pos::new(2, 3, 4), Pos::new(3, 3, 4))
        .unwrap();
    sim.order(stone.down(), OrderKind::DigDown).unwrap();
    sim.tick();
    assert!(sim.dwarves()[1].job_target().is_some());
    assert_eq!(sim.dwarves()[0].haul_job().unwrap().from, stone);
    run_until(&mut sim, 400, |s| s.tasks().is_empty());
    let haul = sim.dwarves()[0].haul_job().expect("still on his way");
    assert!(
        !haul.carrying && haul.from == stone.down(),
        "{haul:?}: after it, into the hole"
    );
    run_until(&mut sim, 1000, |s| !hauling(s) && loose(s) == 0);
    assert_eq!(stacked(&sim), 2, "it and the dug rock's stone");
}

#[test]
fn a_stone_nobody_can_walk_to_is_not_hauled() {
    // A shaft two deep at (8, 1..=2, 8): its floor holds a stone no dwarf can climb down to.
    let shaft = [
        (Pos::new(8, 2, 8), BlockKind::Air),
        (Pos::new(8, 1, 8), BlockKind::Air),
    ];
    let sim = sim_on_rock(&shaft, &[Pos::new(8, 3, 7)], false);
    let mut sim = with_stones(&sim, &[(Pos::new(8, 1, 8), 1)]);
    sim.designate_stockpile(Pos::new(2, 3, 2), Pos::new(2, 3, 2))
        .unwrap();
    for _ in 0..100 {
        sim.tick();
    }
    assert!(!hauling(&sim));
    assert_eq!(loose(&sim), 1);
    assert_eq!(sim.dwarves()[0].why(), Why::NoTask);
}

#[test]
fn a_game_saved_mid_carry_goes_on_as_it_would_have() {
    let dwarves = [Pos::new(2, 3, 2), Pos::new(2, 3, 3)];
    let sim = sim_on_rock(&[], &dwarves, true);
    let mut sim = with_stones(&sim, &[(Pos::new(6, 3, 6), 3), (Pos::new(9, 3, 3), 2)]);
    sim.designate_stockpile(Pos::new(12, 3, 12), Pos::new(13, 3, 12))
        .unwrap();
    run_until(&mut sim, 300, |s| carried(s) > 0);
    let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
    assert_eq!(loaded, sim);
    for _ in 0..600 {
        assert_eq!(loaded.tick(), sim.tick());
    }
    assert_eq!(loaded.save_json(), sim.save_json());
    assert_eq!(stacked(&sim), 5);
}

#[test]
fn saves_refuse_hauls_counting_twice_or_going_nowhere() {
    let dwarves = [Pos::new(2, 3, 2), Pos::new(2, 3, 9)];
    let sim = sim_on_rock(&[], &dwarves, false);
    let mut sim = with_stones(&sim, &[(Pos::new(6, 3, 2), 1)]);
    sim.designate_stockpile(Pos::new(12, 3, 2), Pos::new(12, 3, 2))
        .unwrap();
    sim.tick();
    assert!(sim.dwarves()[0].haul_job().is_some() && sim.dwarves()[1].haul_job().is_none());
    let value: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let job = value["sim"]["dwarves"][0]["job"].clone();
    assert_eq!(job["carrying"], false);

    let mut twice = value.clone();
    twice["sim"]["dwarves"][1]["job"] = job.clone();
    let mut nowhere = value.clone();
    nowhere["sim"]["dwarves"][0]["job"]["to"] = serde_json::json!({"x": 5, "y": 3, "z": 5});
    // Audit of 20 Dec 2026 (I3): this one loaded before.
    let mut off_world = value.clone();
    off_world["sim"]["dwarves"][0]["job"]["path"][0] = serde_json::json!({"x": 99, "y": 3, "z": 2});
    for (what, bad) in [
        ("one stone fetched twice", twice),
        ("not to the stockpile", nowhere),
        ("walking off the world", off_world),
    ] {
        assert!(
            matches!(
                Sim::load_json(&bad.to_string()),
                Err(LoadError::Inconsistent(_))
            ),
            "{what}"
        );
    }
}
