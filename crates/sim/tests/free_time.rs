//! Free time: what dwarves with no task do (wander, join, chat, rest). Work always comes first;
//! walks stay on known ground the pathing would take, near the group; chats are counted; the
//! same seed and orders give the same game, through saves too.

use std::collections::{BTreeMap, BTreeSet};

use terrier_sim::path::{Reach, move_between};
use terrier_sim::*;

/// 16 x 8 x 16, rock up to y = 2, so dwarves stand at y = 3.
fn flat_world() -> World {
    let mut w = World::new(Pos::new(16, 8, 16));
    for y in 0..3 {
        for z in 0..16 {
            for x in 0..16 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}

/// Ticks until `done` holds, at most `max` ticks.
fn tick_until(sim: &mut Sim, max: u32, done: impl Fn(&Sim) -> bool) {
    for _ in 0..max {
        if done(sim) {
            return;
        }
        sim.tick();
    }
    panic!("not reached in {max} ticks");
}

fn started(reports: &[TickReport]) -> Vec<(OrderId, DwarfId)> {
    (reports.iter().flat_map(|r| &r.events))
        .filter_map(|e| match *e {
            Event::OrderStarted { order, dwarf } => Some((order, dwarf)),
            _ => None,
        })
        .collect()
}

/// A floor block two cells from dwarf `d` that can be dug now.
fn dig_near(sim: &Sim, d: usize) -> Pos {
    let at = sim.dwarves()[d].pos;
    [(2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, -2)]
        .into_iter()
        .map(|(dx, dz)| Pos::new(at.x + dx, at.y - 1, at.z + dz))
        .find(|&p| sim.check_dig(p).is_ok())
        .expect("a diggable floor block near the dwarf")
}

/// Gives the same dig order to `sim` and to a copy of it with free time off (where its dwarves
/// stand idle), ticks both once, and checks the same dwarf took it the same way in both: work
/// takes a resting or chatting dwarf exactly as it takes an idle one.
fn same_as_idle(sim: &mut Sim, target: Pos) -> TickReport {
    let mut idle = sim.clone();
    idle.set_free_time(false);
    let order = sim.order_dig(target).unwrap();
    assert_eq!(idle.order_dig(target), Ok(order));
    let (report, idle_report) = (sim.tick(), idle.tick());
    let taken = started(std::slice::from_ref(&report));
    assert_eq!(taken.len(), 1, "taken at once");
    assert_eq!(taken, started(&[idle_report]));
    let d = taken[0].1.0 as usize;
    assert_eq!(sim.dwarves()[d].why(), idle.dwarves()[d].why());
    assert_eq!(sim.dwarves()[d].job_target(), Some(target));
    assert_eq!(sim.dwarves()[d].pastime(), None, "his free time is over");
    report
}

#[test]
fn work_preempts_wander_rest_and_chat() {
    // Resting: the task is his at the next tick, as for an idle dwarf.
    let mut sim = Sim::with_world(3, flat_world(), &[Pos::new(8, 3, 8)]);
    tick_until(&mut sim, 3000, |s| {
        s.dwarves()[0].pastime() == Some(Pastime::Rest)
    });
    let target = dig_near(&sim, 0);
    same_as_idle(&mut sim, target);

    // Chatting: the same.
    let mut sim = Sim::with_world(3, flat_world(), &[Pos::new(8, 3, 8), Pos::new(9, 3, 8)]);
    tick_until(&mut sim, 3000, |s| s.dwarves()[0].chatting_with().is_some());
    let target = dig_near(&sim, 0);
    same_as_idle(&mut sim, target);

    // Wandering, in a move: the task is his on the tick that move ends, before the next one.
    let mut sim = Sim::with_world(3, flat_world(), &[Pos::new(8, 3, 8)]);
    tick_until(&mut sim, 3000, |s| {
        let d = &s.dwarves()[0];
        d.pastime() == Some(Pastime::Wander) && d.movement().is_some_and(|m| m.elapsed == 0)
    });
    let order = sim.order_dig(dig_near(&sim, 0)).unwrap();
    let to = sim.dwarves()[0].movement().unwrap().to;
    let left = sim.dwarves()[0].movement().unwrap().kind.ticks();
    let reports: Vec<TickReport> = (0..left).map(|_| sim.tick()).collect();
    assert!(started(&reports[..reports.len() - 1]).is_empty());
    assert_eq!(started(&reports), vec![(order, DwarfId(0))]);
    let d = &sim.dwarves()[0];
    assert_eq!((d.pastime(), d.activity()), (None, Activity::Walking));
    assert_eq!(
        d.movement().unwrap().from,
        to,
        "on to the task from where the move ended"
    );
}

#[test]
fn a_chat_ends_for_both_when_one_takes_a_task() {
    let mut sim = Sim::with_world(5, flat_world(), &[Pos::new(8, 3, 8), Pos::new(9, 3, 8)]);
    tick_until(&mut sim, 3000, |s| s.dwarves()[0].chatting_with().is_some());
    let other = sim.dwarves()[0].chatting_with().unwrap();
    assert_eq!(
        sim.dwarves()[other.0 as usize].chatting_with(),
        Some(DwarfId(0))
    );
    let why = sim.dwarves()[0].why();
    assert_eq!(
        why,
        Why::FreeTime {
            pastime: Pastime::Chat(other),
            out_of_reach: false
        }
    );
    assert_eq!(why.to_string(), format!("bavarde avec le nain {}", other.0));
    assert!(sim.chats_between(DwarfId(0), other) >= 1);

    let target = dig_near(&sim, 0);
    let report = same_as_idle(&mut sim, target);
    let taker = started(&[report])[0].1;
    let partner = if taker == DwarfId(0) {
        other
    } else {
        DwarfId(0)
    };
    let left = &sim.dwarves()[partner.0 as usize];
    assert_eq!(
        left.chatting_with(),
        None,
        "his chat ended on the same tick"
    );
    assert_ne!(left.why(), why);
}

#[test]
fn walks_stay_on_known_reachable_ground_near_the_group() {
    // A dwarf alone keeps to his colony's start; a group keeps together.
    for (seed, count, radius) in [(42, 1, 8), (42, 3, 14), (7, 12, 14)] {
        let mut sim = Sim::with_dwarves(seed, count);
        let home = sim.dwarves()[0].pos;
        let region = Reach::new(sim.world(), &[home]);
        let mut seen = BTreeSet::new();
        for _ in 0..3000 {
            sim.tick();
            let (world, known) = (sim.world(), sim.known());
            for d in sim.dwarves() {
                if let Some(m) = d.movement() {
                    assert_eq!(move_between(world, m.from, m.to), Some(m.kind));
                    assert!(known.contains(m.to) && known.contains(m.to.down()));
                    assert!(region.contains(m.to));
                }
                seen.extend(d.pastime().map(|p| format!("{p:?}")[..4].to_owned()));
                if d.pastime() == Some(Pastime::Wander) && d.movement().is_none() {
                    // Where the wander ended: near another dwarf (who may have moved since he
                    // chose it, by a walk at most), or near the start for a dwarf alone.
                    let others = (sim.dwarves().iter())
                        .filter(|o| o.id != d.id)
                        .map(|o| o.pos);
                    let near = (others.chain((count == 1).then_some(home)))
                        .map(|o| (o.x - d.pos.x).abs().max((o.z - d.pos.z).abs()))
                        .min()
                        .unwrap();
                    assert!(near <= radius, "seed {seed}: {near} cells from the group");
                }
            }
        }
        let want: &[&str] = if count == 1 {
            &["Rest", "Wand"]
        } else {
            &["Chat", "Join", "Rest", "Wand"]
        };
        let want: BTreeSet<String> = want.iter().map(|s| s.to_string()).collect();
        assert_eq!(seen, want, "seed {seed}, {count} dwarves");
    }
}

#[test]
fn the_chat_counter_counts_chats() {
    let mut sim = Sim::with_dwarves(42, 3);
    let mut counted: BTreeMap<(DwarfId, DwarfId), u32> = BTreeMap::new();
    for _ in 0..3000 {
        for e in sim.tick().events {
            if let Event::ChatStarted { a, b } = e {
                assert_eq!(sim.dwarves()[a.0 as usize].chatting_with(), Some(b));
                assert_eq!(sim.dwarves()[b.0 as usize].chatting_with(), Some(a));
                *counted.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
    }
    assert!(counted.values().sum::<u32>() >= 3, "{counted:?}");
    for a in 0..3 {
        for b in 0..3 {
            let (a, b) = (DwarfId(a), DwarfId(b));
            let want = counted.get(&(a.min(b), a.max(b))).copied().unwrap_or(0);
            assert_eq!(sim.chats_between(a, b), want);
        }
    }
    assert_eq!(sim.chats_between(DwarfId(0), DwarfId(0)), 0);
}

#[test]
fn free_time_is_deterministic() {
    let play = |seed: u64| {
        let mut sim = Sim::with_dwarves(seed, 5);
        let mut log = Vec::new();
        for t in 0..1500 {
            if t == 400 {
                let target = dig_near(&sim, 0);
                sim.order_dig(target).unwrap();
            }
            log.push(sim.tick());
        }
        (sim.save_json(), log)
    };
    let (a, log) = play(9);
    assert_eq!((a.clone(), log.clone()), play(9));
    let chats = (log.iter().flat_map(|r| &r.events))
        .filter(|e| matches!(e, Event::ChatStarted { .. }))
        .count();
    assert!(chats > 0, "the dwarves chatted");
    assert_ne!(a, play(10).0, "another seed, another game");
}

/// Saves `sim`, loads it back, and runs both: they stay the same.
fn round_trip(mut sim: Sim) {
    let json = sim.save_json();
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(loaded.save_json(), json);
    let a: Vec<TickReport> = (0..600).map(|_| sim.tick()).collect();
    let b: Vec<TickReport> = (0..600).map(|_| loaded.tick()).collect();
    assert_eq!(a, b);
    assert_eq!(sim, loaded);
}

#[test]
fn save_load_round_trip_mid_chat_and_mid_wander() {
    let mut sim = Sim::with_dwarves(42, 3);
    tick_until(&mut sim, 3000, |s| {
        s.dwarves().iter().any(|d| d.chatting_with().is_some())
    });
    assert!(sim.save_json().contains("\"Chat\""));
    round_trip(sim);

    let mut sim = Sim::with_dwarves(42, 3);
    tick_until(&mut sim, 3000, |s| {
        (s.dwarves().iter()).any(|d| d.pastime() == Some(Pastime::Wander) && d.movement().is_some())
    });
    assert!(sim.save_json().contains("\"Wander\""));
    round_trip(sim);
}

#[test]
fn load_rejects_bad_free_time() {
    let mut sim = Sim::with_world(5, flat_world(), &[Pos::new(8, 3, 8), Pos::new(9, 3, 8)]);
    tick_until(&mut sim, 3000, |s| s.dwarves()[0].chatting_with().is_some());
    let json: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    // A dwarf with a job, from the same game given an order.
    let mut busy = sim.clone();
    busy.order_dig(dig_near(&busy, 0)).unwrap();
    busy.tick();
    let busy: serde_json::Value = serde_json::from_str(&busy.save_json()).unwrap();
    let taker = (0..2)
        .find(|&i| !busy["sim"]["dwarves"][i]["job"].is_null())
        .unwrap();

    let edit = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut bad = json.clone();
        change(&mut bad["sim"]);
        Sim::load_json(&bad.to_string())
    };
    let chat = |s: &mut serde_json::Value, with: u32, left: u32| {
        s["dwarves"][0]["doing"] = serde_json::json!({"Chat": {"with": with, "left": left}})
    };
    let sound = edit(&|s| chat(s, 1, 3));
    assert!(sound.is_ok(), "the edits are well formed: {sound:?}");

    type Change<'a> = &'a dyn Fn(&mut serde_json::Value);
    let unreadable: [(&str, Change); 4] = [
        ("no free time", &|s| {
            s.as_object_mut().unwrap().remove("free");
        }),
        ("a random stream that is no number", &|s| {
            s["free"]["rng"] = serde_json::json!("x")
        }),
        ("a pair counted twice", &|s| {
            s["free"]["chats"] = serde_json::json!([[0, 1, 1], [0, 1, 2]])
        }),
        ("an unknown pastime", &|s| {
            s["dwarves"][0]["doing"] = serde_json::json!({"Dance": {"left": 3}})
        }),
    ];
    for (what, change) in unreadable {
        assert!(matches!(edit(change), Err(LoadError::Json(_))), "{what}");
    }
    let path = |n: i32| {
        serde_json::json!(
            (0..n)
                .map(|x| serde_json::json!({"x": x, "y": 3, "z": 8}))
                .collect::<Vec<_>>()
        )
    };
    let inconsistent: [(&str, Change); 15] = [
        ("the start outside the world", &|s| {
            s["free"]["home"] = serde_json::json!({"x": 99, "y": 3, "z": 8})
        }),
        ("a pair with the higher id first", &|s| {
            s["free"]["chats"] = serde_json::json!([[1, 0, 1]])
        }),
        ("a pair of one dwarf", &|s| {
            s["free"]["chats"] = serde_json::json!([[1, 1, 1]])
        }),
        ("a pair with no such dwarf", &|s| {
            s["free"]["chats"] = serde_json::json!([[0, 9, 1]])
        }),
        ("a pair counted zero times", &|s| {
            s["free"]["chats"] = serde_json::json!([[0, 1, 0]])
        }),
        ("a chat with himself", &|s| chat(s, 0, 3)),
        ("a chat with no such dwarf", &|s| chat(s, 9, 3)),
        ("a chat over", &|s| chat(s, 1, 0)),
        ("a chat far too long", &|s| chat(s, 1, 100_000)),
        ("a chat not answered", &|s| {
            s["dwarves"][1]["doing"] = serde_json::json!({"Rest": {"left": 3}})
        }),
        ("a rest over", &|s| {
            s["dwarves"][1]["doing"] = serde_json::json!({"Rest": {"left": 0}});
            s["dwarves"][0]["doing"] = serde_json::Value::Null;
        }),
        ("a walk longer than a wander", &|s| {
            s["dwarves"][1]["doing"] =
                serde_json::json!({"Wander": {"path": path(12), "pause": 5}});
            s["dwarves"][0]["doing"] = serde_json::Value::Null;
        }),
        ("a join off the world", &|s| {
            s["dwarves"][1]["doing"] =
                serde_json::json!({"Join": {"with": 0, "path": [{"x": -1, "y": 3, "z": 8}]}});
            s["dwarves"][0]["doing"] = serde_json::Value::Null;
        }),
        ("free time with a job", &|s| {
            s["dwarves"][taker]["job"] = busy["sim"]["dwarves"][taker]["job"].clone();
            s["tasks"] = busy["sim"]["tasks"].clone();
            s["next_order"] = busy["sim"]["next_order"].clone();
        }),
        ("free time while it is off", &|s| {
            s["free"]["on"] = serde_json::json!(false)
        }),
    ];
    for (what, change) in inconsistent {
        assert!(
            matches!(edit(change), Err(LoadError::Inconsistent(_))),
            "{what}: {:?}",
            edit(change)
        );
    }
}
