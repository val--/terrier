//! Several dwarves and the colony's task list: reservation, assignment by priority then
//! proximity, the trap rule for every dwarf, the "why" of each dwarf, determinism.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use terrier_sim::path::Reach;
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

/// Flat ground at y = 3 with an island no one on the ground can climb onto: `ISLAND` on a
/// two-high pillar (its top block grass, `PILLAR_TOP`), and `PEAK` one step up from it.
fn island_world() -> World {
    let mut w = rock_world(2);
    w.set(Pos::new(5, 3, 2), BlockKind::Rock);
    w.set(PILLAR_TOP, BlockKind::Grass);
    for y in 3..=5 {
        w.set(Pos::new(6, y, 2), BlockKind::Rock);
    }
    w
}

const PILLAR_TOP: Pos = Pos::new(5, 4, 2);
const ISLAND: Pos = Pos::new(5, 5, 2);
const PEAK: Pos = Pos::new(6, 6, 2);

fn events(reports: &[TickReport]) -> Vec<Event> {
    reports.iter().flat_map(|r| r.events.clone()).collect()
}

fn run_until_done(sim: &mut Sim, max: u32) -> Vec<TickReport> {
    let mut reports = Vec::new();
    while !sim.tasks().is_empty() {
        assert!(
            reports.len() < max as usize,
            "tasks not done in {max} ticks"
        );
        reports.push(sim.tick());
    }
    reports
}

fn started(evs: &[Event]) -> Vec<(OrderId, DwarfId)> {
    evs.iter()
        .filter_map(|e| match *e {
            Event::OrderStarted { order, dwarf } => Some((order, dwarf)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_task_is_reserved_by_one_dwarf_the_nearest() {
    // Free time off in the tests of work rules where a dwarf without a task must stay put.
    let mut sim = Sim::with_world(1, rock_world(2), &[Pos::new(2, 3, 2), Pos::new(12, 3, 2)]);
    sim.set_free_time(false);
    let order = sim.order_dig(Pos::new(10, 2, 2)).unwrap();
    assert_eq!(sim.reserved_by(order), None);
    let first = sim.tick();
    assert_eq!(started(&first.events), vec![(order, DwarfId(1))]);
    assert_eq!(sim.reserved_by(order), Some(DwarfId(1)));
    assert_eq!(sim.dwarves()[0].why(), Why::NoTask);
    assert_eq!(sim.why_text(sim.dwarves()[0].why()), "idle, no task");

    let evs = events(&run_until_done(&mut sim, 200));
    assert!(started(&evs).is_empty(), "taken once");
    assert!(evs.contains(&Event::OrderCompleted {
        order,
        dwarf: DwarfId(1),
        target: Pos::new(10, 2, 2)
    }));
    assert_eq!(
        sim.dwarves()[0].pos,
        Pos::new(2, 3, 2),
        "the other stayed put"
    );
}

#[test]
fn priority_comes_before_proximity() {
    let mut sim = Sim::with_world(1, rock_world(2), &[Pos::new(2, 3, 2)]);
    let near = sim.order_dig(Pos::new(4, 2, 2)).unwrap();
    let far = sim.order_dig(Pos::new(12, 2, 2)).unwrap();
    assert!(sim.set_priority(far, Priority::MOST));
    sim.tick();
    assert_eq!(sim.reserved_by(far), Some(DwarfId(0)));
    let why = sim.dwarves()[0].why();
    assert_eq!(
        why,
        Why::Task {
            order: far,
            priority: Priority::MOST,
            distance: 11,
            digging: false,
            felling: false
        }
    );
    assert_eq!(
        sim.why_text(why),
        "going to dig (priority 1, the nearest: 11 blocks)"
    );

    let mut evs = events(&run_until_done(&mut sim, 400));
    evs.retain(|e| matches!(e, Event::OrderCompleted { .. }));
    let done: Vec<OrderId> = evs
        .iter()
        .map(|e| match e {
            Event::OrderCompleted { order, .. } => *order,
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(done, vec![far, near]);
    assert!(
        !sim.set_priority(far, Priority::LEAST),
        "done tasks are gone"
    );
    assert_eq!(Priority::new(0), None);
    assert_eq!(Priority::new(8), None);
}

#[test]
fn each_task_goes_to_its_nearest_idle_dwarf() {
    let mut sim = Sim::with_world(1, rock_world(2), &[Pos::new(2, 3, 2), Pos::new(12, 3, 2)]);
    let east = sim.order_dig(Pos::new(11, 2, 4)).unwrap();
    let west = sim.order_dig(Pos::new(3, 2, 4)).unwrap();
    sim.tick();
    assert_eq!(sim.reserved_by(east), Some(DwarfId(1)));
    assert_eq!(sim.reserved_by(west), Some(DwarfId(0)));
}

#[test]
fn a_task_out_of_a_dwarfs_reach_goes_to_one_who_can_reach_it() {
    let mut sim = Sim::with_world(1, island_world(), &[Pos::new(12, 3, 2), ISLAND]);
    sim.set_free_time(false);
    // Both nearer the island dwarf, who cannot get down.
    let a = sim.order_dig(Pos::new(4, 2, 2)).unwrap();
    let b = sim.order_dig(Pos::new(5, 2, 5)).unwrap();
    sim.tick();
    assert_eq!(sim.reserved_by(a), Some(DwarfId(0)));
    assert_eq!(sim.reserved_by(b), None);
    assert_eq!(sim.dwarves()[1].why(), Why::NoneReachable);
    assert_eq!(
        sim.why_text(sim.dwarves()[1].why()),
        "idle, no task he can reach"
    );
    run_until_done(&mut sim, 800);
    assert_eq!(sim.dwarves()[1].pos, ISLAND);
}

#[test]
fn a_dwarf_who_can_no_longer_reach_his_task_releases_it() {
    let mut sim = Sim::with_world(1, island_world(), &[Pos::new(9, 3, 2), Pos::new(14, 3, 9)]);
    sim.set_free_time(false);
    let order = sim.order_dig(Pos::new(12, 2, 2)).unwrap();
    assert_eq!(sim.taken_blocks().count(), 0, "queued, not taken yet");
    sim.tick();
    assert_eq!(sim.reserved_by(order), Some(DwarfId(0)));
    assert_eq!(
        sim.taken_blocks().collect::<Vec<_>>(),
        vec![(Pos::new(12, 2, 2), 0)]
    );
    // He finds himself on the island mid-walk (through a save edit: the trap rule keeps it from
    // happening in play).
    let mut json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    json["sim"]["dwarves"][0]["pos"] = serde_json::json!({"x": 5, "y": 5, "z": 2});
    json["sim"]["dwarves"][0]["step"] = serde_json::Value::Null;
    let mut sim = Sim::load_json(&json.to_string()).unwrap();
    let released = sim.tick();
    assert!(released.events.contains(&Event::TaskReleased {
        order,
        dwarf: DwarfId(0)
    }));
    assert_eq!(sim.reserved_by(order), None);
    assert_eq!(sim.taken_blocks().count(), 0, "released, not taken");
    assert_eq!(sim.tasks().len(), 1, "the task stays");
    assert_eq!(started(&sim.tick().events), vec![(order, DwarfId(1))]);
    assert_eq!(
        sim.taken_blocks().collect::<Vec<_>>(),
        vec![(Pos::new(12, 2, 2), 1)]
    );
    run_until_done(&mut sim, 400);
    assert_eq!(sim.taken_blocks().count(), 0, "done");
}

#[test]
fn two_orders_harmless_alone_cannot_trap_together() {
    // A roofed pocket (P1, P2) with a one-deep hole at each end: digging out either hole's floor
    // leaves the other way out, digging both closes it.
    let mut w = rock_world(5);
    for x in 3..=6 {
        w.set(Pos::new(x, 5, 2), BlockKind::Air);
    }
    w.set(Pos::new(4, 6, 2), BlockKind::Rock);
    w.set(Pos::new(5, 6, 2), BlockKind::Rock);
    let (west, east) = (Pos::new(3, 4, 2), Pos::new(6, 4, 2));
    let mut sim = Sim::with_world(1, w, &[Pos::new(2, 6, 2), Pos::new(7, 6, 2)]);
    assert_eq!(sim.check_order(west, OrderKind::Dig), Ok(()));
    assert_eq!(sim.check_order(east, OrderKind::Dig), Ok(()));
    let a = sim.order_dig(west).unwrap();
    let b = sim.order_dig(east).unwrap();
    // Both dwarves are idle at once; the second take sees the first job done too.
    let first = sim.tick();
    assert_eq!(started(&first.events), vec![(a, DwarfId(0))]);
    assert!(first.events.contains(&Event::OrderFailed {
        order: b,
        target: east,
        reason: DigError::WouldTrap
    }));
    run_until_done(&mut sim, 400);
    let surface = Reach::new(sim.world(), &[Pos::new(2, 6, 2)]);
    assert!(surface.contains(Pos::new(4, 5, 2)) && surface.contains(Pos::new(5, 5, 2)));
}

#[test]
fn an_order_may_not_take_the_last_ground_of_any_dwarf() {
    // The island dwarf's ground is ISLAND and PEAK: one of them may go, not both.
    let sim = Sim::with_world(1, island_world(), &[Pos::new(3, 3, 2), ISLAND]);
    assert_eq!(sim.check_dig(PILLAR_TOP), Ok(()));
    let mut w = island_world();
    w.set(Pos::new(6, 5, 2), BlockKind::Air);
    w.set(Pos::new(6, 4, 2), BlockKind::Air);
    w.set(Pos::new(6, 3, 2), BlockKind::Air);
    let alone = Sim::with_world(1, w.clone(), &[Pos::new(3, 3, 2), ISLAND]);
    assert_eq!(alone.check_dig(PILLAR_TOP), Err(DigError::WouldTrap));
    // Without the island dwarf the same order is fine.
    let ground_only = Sim::with_world(1, w, &[Pos::new(3, 3, 2)]);
    assert_eq!(ground_only.check_dig(PILLAR_TOP), Ok(()));
}

#[test]
fn the_last_hit_waits_until_no_dwarf_stands_on_the_block() {
    // The island dwarf stands on the grass block dug from below; he cannot take the task, so he
    // steps off onto PEAK (a 20-tick climb), and the digger holds his last hit until he is off.
    let mut sim = Sim::with_world(1, island_world(), &[Pos::new(4, 3, 2), ISLAND]);
    sim.set_free_time(false);
    let order = sim.order_dig(PILLAR_TOP).unwrap();
    let mut waited = false;
    for _ in 0..60 {
        sim.tick();
        let [digger, other] = [&sim.dwarves()[0], &sim.dwarves()[1]];
        if digger.why() == (Why::Waiting { order }) {
            waited = true;
            assert_eq!(other.why(), Why::StepAside);
            assert_eq!(digger.activity(), Activity::Digging);
        }
        if sim.world().get(PILLAR_TOP) == BlockKind::Air {
            assert_eq!(other.pos, PEAK, "dug only once he was off");
            break;
        }
    }
    assert!(waited, "the last hit was held");
    assert_eq!(sim.world().get(PILLAR_TOP), BlockKind::Air);
    assert!(sim.tasks().is_empty());
}

#[test]
fn a_new_game_has_named_dwarves_next_to_each_other() {
    let sim = Sim::with_dwarves(42, START_DWARVES, true);
    let d = sim.dwarves();
    assert_eq!(d.len(), START_DWARVES);
    let names: BTreeSet<&str> = d.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names.len(), d.len(), "{names:?}");
    let region = Reach::new(sim.world(), &[d[0].pos]);
    for (i, dwarf) in d.iter().enumerate() {
        assert_eq!(dwarf.id, DwarfId(i as u32));
        assert!(sim.world().is_standable(dwarf.pos) && region.contains(dwarf.pos));
    }
    assert_eq!(Sim::with_dwarves(42, START_DWARVES, true).dwarves(), d);
}

#[test]
fn load_rejects_a_task_reserved_twice_or_a_job_without_its_task() {
    let mut sim = Sim::with_world(1, rock_world(2), &[Pos::new(2, 3, 2), Pos::new(4, 3, 4)]);
    sim.order_dig(Pos::new(8, 2, 2)).unwrap();
    sim.tick();
    let json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let taker = (0..2)
        .find(|&i| !json["sim"]["dwarves"][i]["job"].is_null())
        .unwrap();
    let mut twice = json.clone();
    twice["sim"]["dwarves"][1 - taker]["job"] = json["sim"]["dwarves"][taker]["job"].clone();
    let mut orphan = json.clone();
    orphan["sim"]["tasks"] = serde_json::json!([]);
    for bad in [twice, orphan] {
        assert!(matches!(
            Sim::load_json(&bad.to_string()),
            Err(LoadError::Inconsistent(_))
        ));
    }
}

/// The diggable rocks nearest the first dwarf, `n` of them, as the order tool would allow now.
fn diggable_rocks(sim: &Sim, n: usize) -> Vec<Pos> {
    let s = sim.world().size();
    let d = sim.dwarves()[0].pos;
    let mut rocks: Vec<(i32, Pos)> = (1..s.y)
        .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
        .filter(|&p| sim.world().get(p) == BlockKind::Rock)
        .map(|p| ((p.x - d.x).abs() + (p.y - d.y).abs() + (p.z - d.z).abs(), p))
        .collect();
    rocks.sort();
    let mut picked = Vec::new();
    for (_, p) in rocks {
        if picked.len() == n {
            break;
        }
        if sim.check_dig(p).is_ok() {
            picked.push(p);
        }
    }
    picked
}

#[test]
fn the_same_seed_and_orders_at_the_same_ticks_replay_identically() {
    let play = || {
        let mut sim = Sim::with_dwarves(7, START_DWARVES, true);
        let known_at_start = sim.known().count();
        let mut log = Vec::new();
        for t in 0..900 {
            if t == 0 || t == 120 {
                for p in diggable_rocks(&sim, 4) {
                    let id = sim.order_dig(p).unwrap();
                    if t == 120 {
                        sim.set_priority(id, Priority::MOST);
                    }
                }
            }
            log.push(sim.tick());
        }
        // The save holds the known blocks too: the digs revealed the same ones.
        assert!(
            sim.known().count() > known_at_start,
            "the digs revealed blocks"
        );
        let mut hash = DefaultHasher::new();
        sim.save_json().hash(&mut hash);
        (hash.finish(), log, sim)
    };
    let (a, log_a, sim) = play();
    let (b, log_b, _) = play();
    assert_eq!(a, b, "state hash after 900 ticks");
    assert_eq!(log_a, log_b);
    let workers: BTreeSet<DwarfId> = started(&events(&log_a)).into_iter().map(|s| s.1).collect();
    assert!(workers.len() >= 2, "several dwarves worked: {workers:?}");
    assert!(sim.tasks().is_empty(), "every task done or failed");
}

/// FNV-1a: a hash that stays the same from one Rust release to the next (`DefaultHasher` may
/// not), for the recorded outcomes below.
fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Orders of every kind on the cells nearest the first dwarf, `n` of them, the kinds in turn.
fn mixed_orders(sim: &mut Sim, n: usize) -> Vec<OrderId> {
    const KINDS: [OrderKind; 4] = [
        OrderKind::Dig,
        OrderKind::DigDown,
        OrderKind::RampUp(Dir::PlusX),
        OrderKind::RampDown(Dir::MinusZ),
    ];
    let s = sim.world().size();
    let d = sim.dwarves()[0].pos;
    let mut cells: Vec<(i32, Pos)> = (1..s.y)
        .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
        .map(|p| ((p.x - d.x).abs() + (p.y - d.y).abs() + (p.z - d.z).abs(), p))
        .collect();
    cells.sort();
    let reaches = sim.reaches();
    let mut given = Vec::new();
    for (_, p) in cells {
        if given.len() == n {
            break;
        }
        for k in 0..KINDS.len() {
            let kind = KINDS[(given.len() + k) % KINDS.len()];
            if sim.check_order_with(p, kind, &reaches).is_ok() {
                if let Ok(id) = sim.order(p, kind) {
                    given.push(id);
                }
                break;
            }
        }
    }
    given
}

/// One scripted game: mixed orders at ticks 0 and 200, a third of the second batch made most
/// urgent, 500 ticks. The hash of every event, and the final save. `routes`: route preference on
/// (`Sim::set_route_preference`); `needs`: needs on (`Sim::set_needs`).
fn scripted_game(
    seed: u64,
    dwarves: usize,
    free_time: bool,
    routes: bool,
    needs: bool,
    fast: bool,
) -> (u64, String) {
    let mut sim = Sim::with_dwarves(seed, dwarves, true);
    sim.set_free_time(free_time);
    sim.set_route_preference(routes);
    sim.set_needs(needs);
    sim.set_fast_walk(fast);
    let mut h = 0xcbf2_9ce4_8422_2325;
    for t in 0..500 {
        if t == 0 || t == 200 {
            let ids = mixed_orders(&mut sim, 2 * dwarves + 4);
            if t == 200 {
                for id in ids.iter().step_by(3) {
                    sim.set_priority(*id, Priority::MOST);
                }
            }
        }
        for e in sim.tick().events {
            h = fnv(format!("{t} {e:?}\n").as_bytes(), h);
        }
    }
    (h, sim.save_json())
}

/// The body of a save as this build writes it (format 10), after its format number.
fn body_of(save: &str) -> &str {
    save.strip_prefix(r#"{"format":11,"#)
        .expect("a format 11 save")
}

/// A save with no ladder (and no stair record, written by the first format 10 saves) as format 9
/// wrote it: the same text but for the format number (format 10 only added a block shape, an
/// order kind and two move kinds, format 11 a ladder's wall in them, which such a game never
/// writes).
fn as_format_9(save: &str) -> String {
    for new in [
        r#""stairs""#,
        r#""Spiral""#,
        r#""Ladder""#,
        r#""StairUp""#,
        r#""StairDown""#,
    ] {
        assert!(!save.contains(new), "{new} in a format 9 save");
    }
    format!(r#"{{"format":9,{}"#, body_of(save))
}

/// A save with full gauges, no meal or sleep and no ration, as format 8 wrote it: the same text
/// but for the format number (format 9 only added the gauges, left out when full, two jobs and
/// an item kind, which such a game never writes).
fn as_format_8(save: &str) -> String {
    for new in [r#""needs""#, r#""Eat""#, r#""Sleep""#, r#""Ration""#] {
        assert!(!save.contains(new), "{new} in a format 8 save");
    }
    format!(r#"{{"format":8,{}"#, body_of(save))
}

/// A save with no tree felled and no log as format 7 wrote it: the same text but for the format
/// number (format 8 only added an order kind and an item kind, which such a game never writes).
fn as_format_7(save: &str) -> String {
    let save = as_format_8(save);
    assert!(!save.contains(r#""Fell""#) && !save.contains(r#""Log""#));
    format!(r#"{{"format":7,{}"#, &save[r#"{"format":8,"#.len()..])
}

/// A save of a sim with free time and needs off as format 5 wrote it: the same text but for the
/// format number, free time's own state and the items, saved last (a dwarf with no free time has
/// no `doing`, one with no needs no `needs`).
fn as_format_5(save: &str) -> String {
    assert!(!save.contains(r#""needs""#));
    let body = body_of(save);
    let free = body.rfind(r#","free":"#).expect("free time is saved");
    assert!(body.ends_with("}}") && !body[free..].contains(r#""doing""#));
    format!(r#"{{"format":5,{}}}}}"#, &body[..free])
}

/// A save of a sim with needs off as format 6 wrote it: the same text but for the format number
/// and the items, saved last.
fn as_format_6(save: &str) -> String {
    assert!(!save.contains(r#""needs""#));
    let body = body_of(save);
    let items = body.rfind(r#","items":"#).expect("the items are saved");
    assert!(body.ends_with("}}"));
    format!(r#"{{"format":6,{}}}}}"#, &body[..items])
}

const SCRIPTED: [(u64, usize); 6] = [(1, 1), (7, 3), (42, 3), (5, 12), (42, 20), (99, 50)];

/// The work rules alone: with free time, route preference and two paces off (`set_fast_walk`;
/// these values came out unchanged when two paces came), these scripted games end in
/// the state and events recorded at bbfb32d (the assignment rework that came after it changed no
/// outcome), with these re-records. The hashes include dwarf names: the last four were
/// re-recorded once when the first name changed from "Urist" to "Halvar" (a2795f2 passes with
/// the bbfb32d values). The fifth, (42, 20), was re-recorded once more when an order's first
/// swing began to reveal what is around it: a plain dig at (12, 4, 25), on a corner of seed 42's
/// cavern, finds it at its first swing (tick 218) instead of its last (tick 230), and nothing
/// else in that game changes; no other game touches a cavern. The last three were re-recorded
/// when one stopped dwarf per cell came (`stops`, after 0775ed3): two workers no longer share a
/// work spot (the second waits or takes another spot), a dwarf whose way changed walks on the
/// same tick, and an idle dwarf steps off a held cell; in the first three no two dwarves ever
/// stopped on one cell, so they still match bbfb32d. So these pin the work rules as they are
/// since then, one stopped dwarf per cell included, and that route preference changed which way
/// a dwarf walks and nothing else. Never update them otherwise. They hash the save as format 5
/// wrote it (`as_format_5`), so the items (format 7) are not in them, nor in the next test's.
#[test]
fn with_free_time_and_route_preference_off_outcomes_match_the_recorded_ones() {
    let got: Vec<u64> = SCRIPTED
        .iter()
        .map(|&(s, n)| {
            let (h, save) = scripted_game(s, n, false, false, false, false);
            fnv(as_format_5(&save).as_bytes(), h)
        })
        .collect();
    let recorded: [u64; 6] = [
        0x0bc4_2dba_db4d_81e6,
        0x8c2c_8862_3e36_f38c,
        0xc268_9be9_2a3e_2e44,
        0x4fe7_5298_249e_14c1,
        0xe237_3496_4011_bbee,
        0xd350_964e_eb58_5971,
    ];
    assert_eq!(got, recorded, "{got:#x?}");
}

/// The same games with free time off and route preference on (the game's setting): recorded
/// when walks began to prefer flat ground, then ramps, over whole-block climbs (route
/// preference, the change after bc27d3e); (42, 20) re-recorded when an order's first swing began
/// to reveal what is around it, for the cavern found earlier (see above). The last four
/// re-recorded when one stopped dwarf per cell came (see above); the first two are unchanged. A
/// deliberate change to work or routes updates them. Each is recorded with two paces off
/// (`set_fast_walk`: the values above still come out) and on (the game's setting, recorded when
/// two paces came).
#[test]
fn with_free_time_off_assignment_outcomes_match_the_recorded_ones() {
    let one_pace: [u64; 6] = [
        0x99e3_04d3_997a_6889,
        0x1675_7601_3083_bcc0,
        0xc7e6_c0c6_0659_364f,
        0x2bfb_1f37_1773_a85f,
        0x6159_4c29_486b_2694,
        0x70a9_72db_1ced_e37c,
    ];
    let two_paces: [u64; 6] = [
        0x3733_000a_9f6e_d194,
        0xc023_be6b_94a3_c2fe,
        0x0bc1_74fc_23bb_edea,
        0x5bf9_f1b6_578f_8927,
        0x2fca_88f7_6cc9_32c0,
        0x7aad_931b_857b_bf6f,
    ];
    for (fast, recorded) in [(false, one_pace), (true, two_paces)] {
        let got: Vec<u64> = SCRIPTED
            .iter()
            .map(|&(s, n)| {
                let (h, save) = scripted_game(s, n, false, true, false, fast);
                fnv(as_format_5(&save).as_bytes(), h)
            })
            .collect();
        assert_eq!(got, recorded, "fast walk {fast}: {got:#x?}");
    }
}

/// The same games with free time and route preference on (the game's setting). Recorded when
/// free time came, re-recorded for route preference and the free-time rules that came with it
/// (flat spots only, chats side by side in a pose; the change after bc27d3e): before those
/// rules, with route preference off, the earlier values still came out); (42, 20) re-recorded
/// when an order's first swing began to reveal what is around it: a plain dig at (12, 4, 24)
/// finds seed 42's cavern at its first swing (tick 234) instead of its last (tick 246), nothing
/// else changes. The last five re-recorded when free-time walks stopped crossing blocks a task
/// changes (then `Taken::clear_way`, after a88f2d9; the scenario tests found dwarves walking out of a
/// pocket over a dig down and stepping back in, so its last hit waited forever): the two games
/// with free time off above are unchanged. The last five re-recorded again when one stopped
/// dwarf per cell came (see above): free-time walks end on cells no other dwarf holds, and a
/// free dwarf steps aside for one who stops on his cell or works there. The last five re-recorded
/// again when free-time walks began to go round those blocks instead of giving up the cells
/// whose cheapest walk crosses one (`Sim::nearby`, audit of 20 Dec 2026, I4): with that change
/// alone switched off, the earlier values came out. A deliberate change to what dwarves do
/// updates the hashes. `recorded` hashes the save as format 6 wrote it
/// (`as_format_6`), `with_items` the whole save. Both with two paces off (`set_fast_walk`: these
/// values still come out); `two_paces` records the same with them on (the game's setting), when
/// two paces came.
#[test]
fn assignment_outcomes_match_the_recorded_ones() {
    let games = |fast: bool| -> Vec<(u64, String)> {
        SCRIPTED
            .iter()
            .map(|&(s, n)| scripted_game(s, n, true, true, false, fast))
            .collect()
    };
    let hashes = |games: &[(u64, String)], format: fn(&str) -> String| -> Vec<u64> {
        (games.iter())
            .map(|(h, save)| fnv(format(save).as_bytes(), *h))
            .collect()
    };
    let one_pace = games(false);
    let as_6 = hashes(&one_pace, as_format_6);
    let got = hashes(&one_pace, as_format_7);
    let recorded: [u64; 6] = [
        0xdabe_3ee3_0781_f31d,
        0xdb82_8cec_7a62_20c6,
        0xde37_0639_882a_7868,
        0xceaf_186b_dca2_a02a,
        0x54c4_4e14_27de_e5fc,
        0x490a_babe_8cc5_9a87,
    ];
    assert_eq!(as_6, recorded, "{as_6:#x?}");
    // The same games with the items in the save (format 7), recorded when digging rock began to
    // leave stones: the save without them (`as_format_6`) still gives the values above, so the
    // stones changed nothing else, and with no stockpile nothing hauls them. Format 8 (trees to
    // fell, logs) changed the save's format number and nothing else in these games, which fell no
    // tree: hashed as format 7 wrote it (`as_format_7`), the whole save still gives these values,
    // so felling changed nothing in a game without it. Re-recorded only with the values above,
    // for free-time walks going round blocks a task changes (I4).
    let with_items: [u64; 6] = [
        0xbb28_abb5_5cdb_3daa,
        0xeb89_59a7_84c9_dd93,
        0x440b_a9a9_5401_f923,
        0xd2a9_c39a_98fe_7af1,
        0x4946_d3f9_0dc7_4445,
        0xc41a_2ef1_34ee_f4cc,
    ];
    assert_eq!(got, with_items, "{got:#x?}");
    let two_paces: [u64; 6] = [
        0x31eb_da6b_ea33_5695,
        0xb691_9249_7928_deac,
        0xe64c_6ebe_ddad_a4bd,
        0x06c2_5a6d_d0ff_dcb6,
        0x8577_e1a5_4cd4_288c,
        0x442b_32e4_6d8c_7bca,
    ];
    let got = hashes(&games(true), as_format_7);
    assert_eq!(got, two_paces, "{got:#x?}");
}

/// The same games with needs on (the game's setting), recorded when needs came (format 9), and
/// hashed as format 9 wrote them (`as_format_9`: format 10 changed nothing else in them). In
/// their 500 ticks no gauge gets low (hunger is low after 1 500), so every event is the one of
/// the game with needs off (`assignment_outcomes_match_the_recorded_ones`) and only the save
/// differs: the gauges and the starting rations, which change where no stone lands. The last five
/// re-recorded when a new colony's gauges came staggered (`Sim::with_size`): only their saved
/// gauges changed (the events still match, nobody gets low in 500 ticks); the first game has one
/// dwarf, whose gauges start full as before. The last five re-recorded for free-time walks
/// going round blocks a task changes (see above). A deliberate change to what dwarves do, or to the
/// starting food, updates them. Each with two paces off (`set_fast_walk`: the values above still
/// come out) and on (the game's setting, recorded when two paces came; nobody is tired in 500
/// ticks, so the events are again those of the game with needs off).
#[test]
fn with_needs_on_outcomes_match_the_recorded_ones() {
    let one_pace: [u64; 6] = [
        0xd117_8410_61da_41bd,
        0x7338_a0c7_d7c2_d9f4,
        0x4592_cf5c_6ebc_1bb3,
        0x21c8_9288_392f_d871,
        0x5d96_e918_39f8_0887,
        0x03b6_5700_6264_530b,
    ];
    let two_paces: [u64; 6] = [
        0x728b_f69f_b8ab_8196,
        0x1eac_b055_1aab_413d,
        0x03d8_ad4f_d457_1def,
        0xfa17_cd49_33c7_d256,
        0x0998_c8d4_7918_ac6a,
        0xdb8a_c033_633c_649a,
    ];
    for (fast, recorded) in [(false, one_pace), (true, two_paces)] {
        let mut got = Vec::new();
        for &(s, n) in &SCRIPTED {
            let (h, save) = scripted_game(s, n, true, true, true, fast);
            assert_eq!(
                h,
                scripted_game(s, n, true, true, false, fast).0,
                "events of ({s}, {n}), fast walk {fast}"
            );
            got.push(fnv(as_format_9(&save).as_bytes(), h));
        }
        assert_eq!(got, recorded, "fast walk {fast}: {got:#x?}");
    }
}

/// Two paces (`Pace`): a dwarf hurries to his work, so an order is dug sooner. Alone on the flat,
/// 12 cells from his work spot, he is there `12 * (STEP_TICKS - FAST_STEP_TICKS)` ticks earlier
/// and the dig itself takes as long. On seed 42's mountainside with the game's settings (free
/// time and needs on), the same orders are all done sooner.
#[test]
fn with_two_paces_an_order_is_dug_sooner() {
    let alone = |fast: bool| {
        let mut sim = Sim::with_world(1, rock_world(2), &[Pos::new(1, 3, 1)]);
        sim.set_fast_walk(fast);
        sim.order_dig(Pos::new(14, 2, 1)).unwrap(); // dug from (13, 3, 1): 12 cells
        let reports = run_until_done(&mut sim, 400);
        reports.last().unwrap().tick
    };
    assert_eq!(
        alone(false) - alone(true),
        12 * u64::from(STEP_TICKS - FAST_STEP_TICKS)
    );
    let colony = |fast: bool| {
        let mut sim = Sim::with_dwarves(42, 3, true);
        sim.set_fast_walk(fast);
        let given = mixed_orders(&mut sim, 10).len();
        while !sim.tasks().is_empty() {
            assert!(
                sim.tick_count() < 3000,
                "orders left: {}",
                sim.tasks().len()
            );
            sim.tick();
        }
        (given, sim.tick_count())
    };
    let (given, plain) = colony(false);
    let (_, fast) = colony(true);
    assert_eq!(given, 10);
    assert!(
        fast < plain,
        "done at tick {fast} hurrying, {plain} at one pace"
    );
}
