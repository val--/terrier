//! Free time: what dwarves with no task do (wander, join, chat, rest). Work always comes first;
//! walks stay on known ground the pathing would take, near the group, and end on flat cells;
//! dwarves side by side chat, in a pose; chats are counted; the same seed and orders give the
//! same game, through saves too.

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

/// `flat_world` with a step one block higher from x = 11 on (floor at y = 4 there) and a ramp up
/// it on row 8, so a walk has a slope to cross.
fn sloped_world() -> World {
    let mut w = flat_world();
    for z in 0..16 {
        for x in 11..16 {
            w.set(Pos::new(x, 3, z), BlockKind::Rock);
        }
    }
    w.set_ramp(Pos::new(10, 3, 8), BlockKind::Rock, Dir::PlusX);
    w
}

/// The way from `a` to `b` when `b` is the next cell along x or z on the same level.
fn towards(a: Pos, b: Pos) -> Option<Dir> {
    Dir::ALL.into_iter().find(|d| d.step(a, 0) == b)
}

/// Checks the chat of every chatting dwarf: his partner is beside him, both on flat cells, in the
/// same pose, face to face each looking at the other, side by side both looking the same way
/// across the line joining them. Returns the poses seen.
fn check_chats(sim: &Sim) -> Vec<ChatPose> {
    let world = sim.world();
    let mut poses = Vec::new();
    for d in sim.dwarves() {
        let Some(with) = d.chatting_with() else {
            continue;
        };
        let other = &sim.dwarves()[with.0 as usize];
        let (pose, look) = d.chat_pose().expect("a chatting dwarf has a pose");
        let (other_pose, other_look) = other.chat_pose().expect("his partner too");
        let way = towards(d.pos, other.pos).expect("side by side, on one level");
        assert!(world.ramp(d.pos).is_none() && world.ramp(other.pos).is_none());
        assert_eq!(pose, other_pose);
        match pose {
            ChatPose::FaceToFace => {
                assert_eq!((look, other_look), (way, way.opposite()));
            }
            ChatPose::SideBySide => {
                assert_eq!(look, other_look);
                assert!(look != way && look != way.opposite(), "across the pair");
            }
        }
        poses.push(pose);
    }
    poses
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
    let left = sim.dwarves()[0].movement().unwrap().ticks();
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
    assert_eq!(
        sim.why_text(why),
        format!("chatting with {}", sim.dwarves()[other.0 as usize].name)
    );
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
    // A dwarf alone keeps to his colony's start; a group keeps together. Farther to a height with a view (16 cells).
    for (seed, count, radius) in [(42, 1, 16), (42, 3, 24), (7, 12, 24)] {
        let mut sim = Sim::with_dwarves(seed, count, true);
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
    let mut sim = Sim::with_dwarves(42, 3, true);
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
        let mut sim = Sim::with_dwarves(seed, 5, true);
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
    let mut sim = Sim::with_dwarves(42, 3, true);
    tick_until(&mut sim, 3000, |s| {
        s.dwarves().iter().any(|d| d.chatting_with().is_some())
    });
    assert!(sim.save_json().contains("\"Chat\""));
    round_trip(sim);

    let mut sim = Sim::with_dwarves(42, 3, true);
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
    type Change<'a> = &'a dyn Fn(&mut serde_json::Value);
    let chat = |s: &mut serde_json::Value, with: u32, left: u32| {
        let c = &mut s["dwarves"][0]["doing"]["Chat"];
        c["with"] = serde_json::json!(with);
        c["left"] = serde_json::json!(left);
    };
    let (a, b) = (sim.dwarves()[0].pos, sim.dwarves()[1].pos);
    let way = towards(a, b).expect("chatting side by side");
    let across = Dir::ALL
        .into_iter()
        .find(|&d| d != way && d != way.opposite())
        .unwrap();
    // Sets both dwarves' pose and look.
    let poses = |s: &mut serde_json::Value, mine: (ChatPose, Dir), theirs: (ChatPose, Dir)| {
        for (k, (pose, look)) in [(0, mine), (1, theirs)] {
            let c = &mut s["dwarves"][k]["doing"]["Chat"];
            c["pose"] = serde_json::json!(pose);
            c["look"] = serde_json::json!(look);
        }
    };
    let (face, side) = (ChatPose::FaceToFace, ChatPose::SideBySide);
    let sound: [Change; 4] = [
        &|s| chat(s, 1, 3),
        &|s| poses(s, (face, way), (face, way.opposite())),
        &|s| poses(s, (side, across), (side, across)),
        &|s| poses(s, (side, across.opposite()), (side, across.opposite())),
    ];
    for change in sound {
        let loaded = edit(change);
        assert!(loaded.is_ok(), "the edits are well formed: {loaded:?}");
    }

    let unreadable: [(&str, Change); 6] = [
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
        ("an unknown pose", &|s| {
            s["dwarves"][0]["doing"]["Chat"]["pose"] = serde_json::json!("BackToBack")
        }),
        ("a chat with no look", &|s| {
            s["dwarves"][0]["doing"]["Chat"]
                .as_object_mut()
                .unwrap()
                .remove("look");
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
    let inconsistent: [(&str, Change); 21] = [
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
        ("two poses", &|s| poses(s, (face, way), (side, across))),
        ("face to face, both looking across", &|s| {
            poses(s, (face, across), (face, across))
        }),
        ("face to face, one looking away", &|s| {
            poses(s, (face, way), (face, way))
        }),
        ("side by side, looking two ways", &|s| {
            poses(s, (side, across), (side, across.opposite()))
        }),
        ("side by side, looking along the pair", &|s| {
            poses(s, (side, way), (side, way))
        }),
        ("partners two cells apart", &|s| {
            let far = way.step(b, 0);
            s["dwarves"][1]["pos"] = serde_json::json!({"x": far.x, "y": far.y, "z": far.z})
        }),
        ("a chat not answered", &|s| {
            s["dwarves"][1]["doing"] = serde_json::json!({"Rest": {"left": 3}})
        }),
        ("a rest over", &|s| {
            s["dwarves"][1]["doing"] = serde_json::json!({"Rest": {"left": 0}});
            s["dwarves"][0]["doing"] = serde_json::Value::Null;
        }),
        ("a walk longer than any free-time walk", &|s| {
            s["dwarves"][1]["doing"] =
                serde_json::json!({"Wander": {"path": path(17), "pause": 5}});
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

#[test]
fn free_dwarves_side_by_side_chat() {
    // Two free dwarves next to each other: the first to choose nearly always chats.
    let first_tick_chats = |spawns: &[Pos]| {
        (0..20)
            .filter(|&seed| {
                let mut sim = Sim::with_world(seed, flat_world(), spawns);
                let chatted =
                    (sim.tick().events.iter()).any(|e| matches!(e, Event::ChatStarted { .. }));
                check_chats(&sim);
                chatted
            })
            .count()
    };
    let beside = first_tick_chats(&[Pos::new(8, 3, 8), Pos::new(9, 3, 8)]);
    println!("{beside} of 20 games chat on the first tick");
    assert!(beside >= 16, "{beside} of 20 games");
    // Diagonal, they are not next to each other: one walks up first, no chat at once.
    let diagonal = first_tick_chats(&[Pos::new(8, 3, 8), Pos::new(9, 3, 9)]);
    assert_eq!(diagonal, 0);
}

#[test]
fn free_time_keeps_off_slopes() {
    // Two dwarves start on the ramp and its foot, four on the flat and the step around it.
    let spawns = [
        Pos::new(10, 3, 8),
        Pos::new(9, 3, 8),
        Pos::new(8, 3, 6),
        Pos::new(12, 4, 9),
        Pos::new(6, 3, 10),
        Pos::new(13, 4, 7),
    ];
    let mut sim = Sim::with_world(11, sloped_world(), &spawns);
    let ramp = Pos::new(10, 3, 8);
    // On the ramp, free, he walks off it first, to the nearest flat cell; nobody chats with him
    // there.
    let report = sim.tick();
    assert_eq!(sim.dwarves()[0].pastime(), Some(Pastime::Wander));
    assert!(
        !(report.events.iter()).any(|e| matches!(e, Event::ChatStarted { a, b }
        if *a == DwarfId(0) || *b == DwarfId(0)))
    );
    tick_until(&mut sim, 100, |s| {
        s.dwarves()[0].pos != ramp && s.dwarves()[0].movement().is_none()
    });
    assert!(sim.world().ramp(sim.dwarves()[0].pos).is_none());
    let (mut chats, mut ramp_moves, mut poses) = (0, 0, BTreeSet::new());
    for _ in 0..4000 {
        let report = sim.tick();
        chats += (report.events.iter())
            .filter(|e| matches!(e, Event::ChatStarted { .. }))
            .count();
        poses.extend(check_chats(&sim).into_iter().map(|p| format!("{p:?}")));
        for d in sim.dwarves() {
            match d.movement() {
                Some(m) => ramp_moves += usize::from(m.to == ramp),
                // Standing on free time (resting, chatting, at a wander's end): on the flat.
                None => assert!(sim.world().ramp(d.pos).is_none(), "{} on a slope", d.name),
            }
        }
    }
    assert!(chats >= 10, "{chats} chats");
    assert!(ramp_moves > 0, "walks still cross the ramp");
    assert_eq!(poses.len(), 1, "face to face: {poses:?}");
}

#[test]
fn on_a_ramp_with_no_flat_cell_nearby_he_stays() {
    // A ramp in a pit: walled on three sides and above its top, so no move leads anywhere.
    let mut w = flat_world();
    let ramp = Pos::new(8, 3, 8);
    w.set_ramp(ramp, BlockKind::Rock, Dir::PlusX);
    for p in [
        Pos::new(7, 3, 8),
        Pos::new(9, 3, 8),
        Pos::new(8, 3, 7),
        Pos::new(8, 3, 9),
        Pos::new(9, 4, 8),
    ] {
        w.set(p, BlockKind::Rock);
    }
    let mut sim = Sim::with_world(4, w, &[ramp]);
    for _ in 0..600 {
        sim.tick();
        let d = &sim.dwarves()[0];
        assert_eq!((d.pos, d.movement()), (ramp, None));
        // Resting, or between two rests.
        assert!(matches!(d.pastime(), Some(Pastime::Rest) | None));
    }
}

/// A free dwarf on a ramp walks off it by a walk that crosses no block a task changes, when the
/// cheapest walk to the flat cell crosses one and a longer one does not (audit of 20 Dec 2026,
/// I4: he used to rest on the slope). A pocket of six cells, (7..=9, 3, 8..=9), and a ramp out of
/// it whose only way off is (9, 3, 8); dwarves hold every cell but (7, 3, 8), and a dig of the
/// floor of (8, 3, 8) lies on its cheapest walk.
#[test]
fn a_free_dwarf_walks_off_a_ramp_around_a_task_block() {
    let mut w = flat_world();
    let ramp = Pos::new(10, 3, 8);
    for z in 0..16 {
        for x in 0..16 {
            let pocket = (7..=9).contains(&x) && (8..=9).contains(&z);
            if !pocket && Pos::new(x, 3, z) != ramp {
                w.set(Pos::new(x, 3, z), BlockKind::Rock);
                w.set(Pos::new(x, 4, z), BlockKind::Rock);
            }
        }
    }
    w.set_ramp(ramp, BlockKind::Rock, Dir::PlusX);
    let held = [(9, 8), (9, 9), (8, 9), (7, 9)].map(|(x, z)| Pos::new(x, 3, z));
    let mut sim = Sim::with_world(4, w, &[&[ramp][..], &held].concat());
    sim.order_dig(Pos::new(8, 2, 8)).unwrap();
    sim.tick();
    let d = &sim.dwarves()[0];
    assert_eq!(
        d.pastime(),
        Some(Pastime::Wander),
        "{}",
        sim.why_text(d.why())
    );
    sim.tick();
    assert_eq!(sim.dwarves()[0].movement().map(|m| m.to), Some(held[0]));
    tick_until(&mut sim, 200, |s| s.dwarves()[0].pos == Pos::new(7, 3, 8));
}

#[test]
fn save_load_round_trip_mid_chat_keeps_the_pose() {
    let mut sim = Sim::with_dwarves(42, 3, true);
    tick_until(&mut sim, 6000, |s| {
        s.dwarves().iter().any(|d| d.chat_pose().is_some())
    });
    let loaded = Sim::load_json(&sim.save_json()).unwrap();
    let poses = |s: &Sim| s.dwarves().iter().map(Dwarf::chat_pose).collect::<Vec<_>>();
    assert_eq!(poses(&loaded), poses(&sim));
    round_trip(sim);
}

/// Rations on every third row of the floor: free dwarves walk through them, and never stop on one.
#[test]
fn free_dwarves_do_not_stop_on_food() {
    let spawns = [(5, 4), (7, 4), (8, 9)].map(|(x, z)| Pos::new(x, 3, z));
    let mut json: serde_json::Value =
        serde_json::from_str(&Sim::with_world(7, flat_world(), &spawns).save_json()).unwrap();
    let mut food = BTreeSet::new();
    for z in 0..16 {
        for x in (0..16).step_by(3) {
            food.insert(Pos::new(x, 3, z));
        }
    }
    let loose: Vec<_> = (food.iter())
        .map(|p| serde_json::json!([[p, "Ration"], 1]))
        .collect();
    json["sim"]["items"]["loose"] = loose.into();
    let mut sim = Sim::load_json(&json.to_string()).unwrap();
    assert_eq!(sim.rations() as usize, food.len());
    let mut crossed = 0;
    for tick in 0..6000 {
        sim.tick();
        let left: BTreeSet<Pos> = sim.loose_items().map(|(p, _, _)| p).collect(); // the rest is eaten
        for d in sim.dwarves().iter().filter(|d| left.contains(&d.pos)) {
            crossed += 1;
            let idles = matches!(d.pastime(), Some(Pastime::Rest | Pastime::Chat(_)));
            assert!(!idles, "{} stops on food at tick {tick}", d.name);
        }
    }
    assert!(crossed > 0, "they walk through it");
}

/// `flat_world` with a room of 3 by 3, one block deep, dug in its floor.
fn world_with_a_pit() -> World {
    let mut w = flat_world();
    for z in 6..9 {
        for x in 6..9 {
            w.set(Pos::new(x, 2, z), BlockKind::Air);
        }
    }
    w
}

/// Climbs and drops of a whole block over ten minutes of free time.
fn climbs_on_free_time(world: World, spawns: &[Pos], preference: bool) -> usize {
    let mut sim = Sim::with_world(5, world, spawns);
    sim.set_needs(false);
    sim.set_route_preference(preference);
    let mut climbs = 0;
    for _ in 0..6000 {
        sim.tick();
        climbs += (sim.dwarves().iter().filter_map(|d| d.movement()))
            .filter(|m| m.kind.is_climb() && m.elapsed == 0)
            .count();
    }
    climbs
}

#[test]
fn free_dwarves_do_not_hop_in_and_out_of_a_pit() {
    // Two in the room, two beside it: each keeps to his level.
    let spawns = [(7, 2, 7), (8, 2, 7), (5, 3, 7), (9, 3, 7)].map(|(x, y, z)| Pos::new(x, y, z));
    assert_eq!(climbs_on_free_time(world_with_a_pit(), &spawns, true), 0);
    // As before that rule, they did all the time.
    let before = climbs_on_free_time(world_with_a_pit(), &spawns, false);
    assert!(before > 5, "{before}");
}

#[test]
fn a_free_dwarf_climbs_out_of_a_hole_with_no_other_way() {
    // A hole of one cell: he can go nowhere without climbing, and does not go back in.
    let mut w = flat_world();
    w.set(Pos::new(7, 2, 7), BlockKind::Air);
    let spawns = [Pos::new(7, 2, 7), Pos::new(10, 3, 7)];
    assert_eq!(climbs_on_free_time(w, &spawns, true), 1);
}

/// A dwarf with nothing to do goes up to a height with a view now and then, by the slopes, stays there a while, and comes
/// back down; so through a save.
#[test]
fn an_idle_dwarf_goes_to_a_height_with_a_view_and_comes_back() {
    // A meadow 24 long, a hill two high at its end, a slope of two ramps up to it.
    let mut w = World::new(Pos::new(30, 8, 12));
    for z in 0..12 {
        for x in 0..30 {
            for y in 0..(if x >= 26 { 3 } else { 1 }) {
                w.set(Pos::new(x, y, z), BlockKind::Grass);
            }
        }
    }
    w.set_ramp(Pos::new(24, 1, 6), BlockKind::Grass, Dir::PlusX);
    w.set(Pos::new(25, 1, 6), BlockKind::Grass);
    w.set_ramp(Pos::new(25, 2, 6), BlockKind::Grass, Dir::PlusX);
    let mut sim = Sim::with_world(5, w, &[Pos::new(18, 1, 6)]);
    let (mut stays, mut longest, mut stay, mut back) = (0, 0, 0, 0);
    for _ in 0..20_000 {
        sim.tick();
        let d = &sim.dwarves()[0];
        let up = lookout(sim.world(), d.pos).is_some() && d.movement().is_none();
        if up {
            if stay == 0 {
                stays += 1;
                sim = Sim::load_json(&sim.save_json()).expect("a save");
            }
            stay += 1;
            longest = longest.max(stay);
        } else {
            back += (stay > 0) as i32;
            stay = 0;
        }
    }
    assert!(
        stays >= 3 && back >= 2 && longest >= 80,
        "{stays} {back} {longest}"
    );
}
