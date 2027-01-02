//! Needs: hunger and sleep, the rations, and how they come before or after work.

mod common;

use common::rock_world;
use serde_json::{Value, json};
use terrier_sim::path::moves;
use terrier_sim::*;

/// 24 x 8 x 24, rock up to y = 2: dwarves stand at y = 3.
fn flat_world() -> World {
    rock_world(Pos::new(24, 8, 24), 2)
}

fn cell(x: i32, z: i32) -> Pos {
    Pos::new(x, 3, z)
}

/// `sim` saved, changed by `edit` and loaded again.
fn edited(sim: &Sim, edit: impl FnOnce(&mut Value)) -> Sim {
    let mut v: Value = serde_json::from_str(&sim.save_json()).unwrap();
    edit(&mut v["sim"]);
    Sim::load_json(&v.to_string()).unwrap()
}

/// Dwarf `i`'s gauges set.
fn set_gauges(sim: &mut Value, i: usize, hunger: u32, sleep: u32) {
    sim["dwarves"][i]["needs"] = json!({"hunger": hunger, "sleep": sleep});
}

/// `n` rations put down loose in `at`.
fn put_rations(sim: &mut Value, at: Pos, n: u32) {
    let at = json!({"x": at.x, "y": at.y, "z": at.z});
    let loose = sim["items"]["loose"].as_array_mut().unwrap();
    loose.push(json!([[at, "Ration"], n]));
}

fn eaten(reports: &[TickReport]) -> Vec<(DwarfId, Pos)> {
    (reports.iter().flat_map(|r| &r.events))
        .filter_map(|e| match *e {
            Event::Eating { dwarf, at } => Some((dwarf, at)),
            _ => None,
        })
        .collect()
}

fn run(sim: &mut Sim, ticks: u32) -> Vec<TickReport> {
    (0..ticks).map(|_| sim.tick()).collect()
}

#[test]
fn a_hungry_dwarf_eats_the_nearest_ration_and_is_full_again() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_LOW - 1, SLEEP_FULL);
        put_rations(s, cell(7, 4), 2);
        put_rations(s, cell(15, 15), 5);
    });
    assert_eq!(sim.rations(), 7);
    sim.tick();
    let d = &sim.dwarves()[0];
    assert_eq!(d.why(), Why::Eat { eating: false });
    assert_eq!(sim.why_text(d.why()), "going to eat");
    assert_eq!(sim.needs_text(d).as_deref(), Some("hungry"));
    let reports = run(&mut sim, 40);
    assert_eq!(
        eaten(&reports),
        vec![(DwarfId(0), cell(7, 4))],
        "the nearest"
    );
    let d = &sim.dwarves()[0];
    assert_eq!(
        (d.pos, d.meal_from()),
        (cell(6, 4), Some(cell(7, 4))),
        "beside it"
    );
    assert_eq!(sim.why_text(sim.dwarves()[0].why()), "eating");
    assert_eq!(sim.rations(), 6);
    run(&mut sim, EAT_TICKS);
    let d = &sim.dwarves()[0];
    assert!(
        d.needs().hunger > HUNGER_FULL - EAT_TICKS,
        "{:?}",
        d.needs()
    );
    assert_eq!(sim.needs_text(d), None);
    assert!(!matches!(d.why(), Why::Eat { .. }));
}

/// One ration, two hungry dwarves: one eats it, the other learns there is none left for him.
#[test]
fn two_dwarves_never_eat_the_same_ration() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(10, 4)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL);
        set_gauges(s, 1, HUNGER_URGENT - 1, SLEEP_FULL);
        put_rations(s, cell(7, 4), 1);
    });
    let first = sim.tick();
    let going = (sim.dwarves().iter())
        .filter(|d| d.why() == (Why::Eat { eating: false }))
        .count();
    assert_eq!(going, 1, "one ration, one eater on his way");
    // Mid-race, the save keeps who counts on it.
    assert_eq!(Sim::load_json(&sim.save_json()).unwrap(), sim);
    let mut reports = vec![first];
    reports.extend(run(&mut sim, 200));
    let meals = eaten(&reports);
    assert_eq!(meals.len(), 1, "{meals:?}");
    assert_eq!(sim.rations(), 0);
    let other = &sim.dwarves()[1 - meals[0].0.0 as usize];
    assert_eq!(other.needs().no_food(), Some(NoFood::Unreachable));
    let told: Vec<&Event> = (reports.iter().flat_map(|r| &r.events))
        .filter(|e| matches!(e, Event::NoFood { .. } | Event::FoodLow { .. }))
        .collect();
    assert_eq!(
        told,
        vec![
            &Event::FoodLow { rations: 0 },
            &Event::NoFood { dwarf: other.id }
        ]
    );
    assert_eq!(
        sim.journal_line(told[1]).unwrap(),
        format!("{} is hungry and can reach no food", other.name)
    );
}

/// The last pile feeds several dwarves at once, each beside it: five hungry ones on their way
/// from all over do not wait for one another, each eats on his own cell, and the pile's own
/// cell is taken only once those beside it are.
#[test]
fn several_dwarves_eat_at_one_pile() {
    let pile = cell(12, 12);
    let spawns = [(3, 12), (12, 4), (20, 12), (12, 21), (3, 3)].map(|(x, z)| cell(x, z));
    let sim = Sim::with_world(1, flat_world(), &spawns);
    let mut sim = edited(&sim, |s| {
        for i in 0..spawns.len() {
            set_gauges(s, i, HUNGER_URGENT - 1, SLEEP_FULL);
        }
        put_rations(s, pile, STACK_MAX);
    });
    sim.tick();
    for d in sim.dwarves() {
        assert_eq!(d.why(), Why::Eat { eating: false }, "{} waits", d.name);
    }
    let stops: Vec<Pos> = sim.dwarves().iter().map(Dwarf::stop).collect();
    assert_eq!(stops.iter().filter(|&&p| p == pile).count(), 1, "{stops:?}");
    let mut together = 0;
    let mut reports = Vec::new();
    while eaten(&reports).len() < spawns.len() {
        assert!(
            sim.tick_count() < 250,
            "all have eaten: {:?}",
            eaten(&reports)
        );
        reports.push(sim.tick());
        let eating: Vec<Pos> = (sim.dwarves().iter())
            .filter(|d| d.meal_from() == Some(pile))
            .map(|d| d.pos)
            .collect();
        for (n, p) in eating.iter().enumerate() {
            assert!((p.x - pile.x).abs() + (p.z - pile.z).abs() <= 1, "{p:?}");
            assert!(!eating[..n].contains(p), "two eat on {p:?}");
        }
        together = together.max(eating.len());
    }
    assert!(together >= 3, "{together} at most ate together");
    assert_eq!(sim.rations(), 0);
}

/// One seat by the last pile, at the end of a dead end: a very hungry dwarf who found it taken
/// eats next, before the merely hungry, who look for food whenever their free time allows; nor
/// does one lingering there after his meal keep it from him.
#[test]
fn the_hungriest_dwarf_eats_first_at_the_last_pile() {
    // Merely hungry dwarves in a corridor, one getting hungry every 7 ticks, the very hungry one
    // furthest off, last in turn order. The pile is walled in but for a cell of the corridor.
    const HUNGRY: usize = 6;
    const STAGGER: u32 = 7;
    let mut world = flat_world();
    for z in 0..24 {
        for x in 0..24 {
            if !(4..=5).contains(&z) && !(z == 6 && x == 1) || x == 0 || x == 23 {
                world.set(Pos::new(x, 3, z), BlockKind::Rock);
                world.set(Pos::new(x, 4, z), BlockKind::Rock);
            }
        }
    }
    let pile = cell(1, 6);
    let spawns: Vec<Pos> = (0..HUNGRY as i32)
        .map(|i| cell(3 + i / 2, 4 + i % 2))
        .chain([cell(20, 4)])
        .collect();
    let sim = Sim::with_world(1, world, &spawns);
    let very_hungry = DwarfId(HUNGRY as u32);
    let mut sim = edited(&sim, |s| {
        for i in 0..HUNGRY {
            set_gauges(s, i, HUNGER_LOW - 1 + STAGGER * i as u32, SLEEP_FULL);
        }
        set_gauges(s, HUNGRY, HUNGER_URGENT / 2, SLEEP_FULL);
        // Two seats, the one beside the pile and its own cell: two may eat at once.
        put_rations(s, pile, HUNGRY as u32 + 1);
    });
    let reports = run(&mut sim, HUNGER_URGENT);
    let meals: Vec<DwarfId> = eaten(&reports).into_iter().map(|(d, _)| d).collect();
    let rank = meals.iter().position(|&d| d == very_hungry);
    assert!(rank.is_some_and(|r| r <= 2), "after two at most: {meals:?}");
    let starved = (reports.iter().flat_map(|r| &r.events))
        .any(|e| matches!(e, Event::NeedEmpty { dwarf, .. } if *dwarf == very_hungry));
    assert!(!starved, "starved beside the food: {meals:?}");
}

/// The stock is told low as it falls to a day's meals for the colony, then gone.
#[test]
fn the_journal_warns_of_low_food_then_says_it_ran_out() {
    let spawns = [cell(4, 4), cell(5, 4), cell(6, 4)];
    let sim = Sim::with_world(1, flat_world(), &spawns);
    let mark = 3 * MEALS_PER_DAY * FOOD_LOW_DAYS;
    let mut sim = edited(&sim, |s| {
        for i in 0..3 {
            set_gauges(s, i, HUNGER_LOW - 1, SLEEP_FULL);
        }
        put_rations(s, cell(10, 10), 5);
        put_rations(s, cell(12, 10), mark - 5 + 1);
    });
    let mut told = Vec::new();
    for _ in 0..4 * NEEDS_DAY_TICKS {
        for e in sim.tick().events {
            if let Event::FoodLow { .. } = e {
                told.push(sim.journal_line(&e).unwrap());
            }
        }
    }
    assert_eq!(
        told,
        vec![
            format!("Food running low: {mark} rations left"),
            "The food has run out".to_owned()
        ]
    );
}

/// No food at all: he goes on working, slower once starving, and the journal says why.
#[test]
fn a_starving_dwarf_keeps_digging_slower() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    sim.set_free_time(false);
    let mut sim = edited(&sim, |s| set_gauges(s, 0, HUNGER_URGENT, SLEEP_FULL));
    let orders: Vec<OrderId> = [4, 6, 8]
        .into_iter()
        .flat_map(|z| (5..22).map(move |x| Pos::new(x, 2, z)))
        .filter_map(|p| sim.order_dig(p).ok())
        .collect();
    let mut hits = Vec::new();
    let mut lines = Vec::new();
    let mut starving = None;
    for _ in 0..HUNGER_URGENT + 300 {
        let r = sim.tick();
        for e in &r.events {
            match e {
                Event::DigHit { .. } if starving.is_some() => hits.push(r.tick),
                Event::NeedEmpty { .. } => starving = Some(r.tick),
                _ => {}
            }
            lines.extend(sim.journal_line(e));
        }
    }
    let name = &sim.dwarves()[0].name;
    assert_eq!(
        lines,
        vec![
            format!("{name} is very hungry"),
            format!("{name} is hungry and can reach no food"),
            format!("{name} is starving: he works slower"),
        ]
    );
    let done = orders
        .iter()
        .filter(|o| sim.tasks().iter().all(|t| t.id != **o));
    assert!(done.count() > 2, "dug all the same");
    // Starving: every swing at a block, after the first, waits `SLOW_SWING_TICKS`.
    let gaps: Vec<u64> = hits.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.len() > 10, "{gaps:?}");
    let slow = gaps
        .iter()
        .filter(|&&g| g == SLOW_SWING_TICKS as u64)
        .count();
    assert!(
        slow * 2 > gaps.len() && gaps.iter().all(|&g| g >= SLOW_SWING_TICKS as u64),
        "{gaps:?}"
    );
    let d = &sim.dwarves()[0];
    assert_eq!(
        sim.needs_text(d).as_deref(),
        Some("starving, no food he can reach, works slower")
    );
}

/// Very tired at the pickaxe: he swings until the hit lands, then leaves the task (free again,
/// the other dwarf takes it) and sleeps nearby, off the blocks to dig, until rested.
#[test]
fn an_urgent_need_takes_a_dwarf_off_his_task_between_two_swings() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(14, 14)]);
    sim.set_free_time(false);
    let order = sim.order_dig(Pos::new(5, 2, 4)).unwrap();
    while sim.dwarves()[0].ticks_to_next_hit() != Some(DIG_HIT_TICKS - 2) {
        sim.tick();
    }
    let mut sim = edited(&sim, |s| set_gauges(s, 0, HUNGER_FULL, SLEEP_URGENT));
    let first = sim.tick();
    assert!(first.events.contains(&Event::NeedUrgent {
        dwarf: DwarfId(0),
        need: Need::Sleep
    }));
    // Mid-swing: the hit lands first.
    let mut left_at = None;
    let mut hit_at = None;
    for _ in 0..DIG_HIT_TICKS {
        let r = sim.tick();
        for e in &r.events {
            match *e {
                Event::DigHit {
                    dwarf: DwarfId(0), ..
                } => hit_at = Some(r.tick),
                Event::TaskLeft {
                    order: o,
                    dwarf,
                    need,
                } => {
                    assert_eq!((o, dwarf, need), (order, DwarfId(0), Need::Sleep));
                    left_at = Some(r.tick);
                }
                _ => {}
            }
        }
    }
    let (hit_at, left_at) = (hit_at.expect("the hit landed"), left_at.expect("he left"));
    assert!(hit_at < left_at, "after the swing");
    assert_ne!(sim.reserved_by(order), Some(DwarfId(0)));
    let mut slept = 0u32;
    for _ in 0..2000 {
        sim.tick();
        let d = &sim.dwarves()[0];
        if d.why() == (Why::Sleep { asleep: true }) {
            slept += 1;
            assert!(
                sim.designated_blocks()
                    .all(|b| b != d.pos && b != d.pos.down())
            );
        }
    }
    assert!(sim.tasks().is_empty(), "the other dwarf dug it");
    let wanted = (SLEEP_FULL - SLEEP_URGENT).div_ceil(SLEEP_GAIN);
    assert!(
        slept.abs_diff(wanted) <= 2,
        "{slept} ticks asleep, {wanted} wanted"
    );
    assert_eq!(sim.dwarves()[0].needs().level(Need::Sleep), NeedLevel::Fine);
}

/// A starving dwarf's swing takes longer (`SLOW_SWING_TICKS`): from its first tick it is a swing
/// begun, and food come within reach waits until it lands.
#[test]
fn a_starving_dwarf_lands_his_slow_swing_before_he_goes_to_eat() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    sim.set_free_time(false);
    let mut sim = edited(&sim, |s| set_gauges(s, 0, 0, SLEEP_FULL));
    let order = sim.order_dig(Pos::new(5, 2, 4)).unwrap();
    while sim.dwarves()[0].ticks_to_next_hit() != Some(SLOW_SWING_TICKS - 1) {
        assert!(sim.tick_count() < 100, "he swings slowly");
        sim.tick();
    }
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, 0, SLEEP_FULL);
        put_rations(s, cell(10, 10), 1);
    });
    let events: Vec<Event> = (run(&mut sim, SLOW_SWING_TICKS).into_iter())
        .flat_map(|r| r.events)
        .filter(|e| matches!(e, Event::DigHit { .. } | Event::TaskLeft { .. }))
        .collect();
    let left = Event::TaskLeft {
        order,
        dwarf: DwarfId(0),
        need: Need::Hunger,
    };
    assert!(
        matches!(events[..], [Event::DigHit { .. }, last] if last == left),
        "{events:?}"
    );
}

/// Starving with no food in reach, he looks for some as he digs: one ration put within reach at any
/// moment of his swings, he leaves for it as soon as his next look allows, not many swings later.
#[test]
fn a_starving_digger_soon_sees_food_come_within_reach() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    sim.set_free_time(false);
    let mut sim = edited(&sim, |s| set_gauges(s, 0, 0, SLEEP_FULL));
    for x in 5..22 {
        let _ = sim.order_dig(Pos::new(x, 2, 4));
    }
    while sim.dwarves()[0].ticks_to_next_hit().is_none() {
        sim.tick();
    }
    let mut waits = Vec::new();
    for _ in 0..180 {
        sim.tick();
        let mut fed = edited(&sim, |s| put_rations(s, cell(12, 16), 1));
        let from = fed.tick_count();
        while fed.dwarves()[0].why() != (Why::Eat { eating: false }) {
            assert!(fed.tick_count() < from + 1000, "he never sees it");
            fed.tick();
        }
        waits.push(fed.tick_count() - from);
    }
    assert!(waits.iter().all(|&w| w <= 60), "{waits:?}");
}

/// The same for one very hungry, not yet starving, who swings at the usual pace: his looks and the ends of his swings may
/// never fall on the same tick of a block, and he still sees the food at the end of a swing.
#[test]
fn a_very_hungry_digger_soon_sees_food_come_within_reach() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    sim.set_free_time(false);
    for x in 5..22 {
        let _ = sim.order_dig(Pos::new(x, 2, 4));
    }
    let mut sim = edited(&sim, |s| set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL));
    while sim.dwarves()[0].ticks_to_next_hit().is_none() {
        assert!(sim.tick_count() < 100, "he digs");
        sim.tick();
    }
    let mut waits = Vec::new();
    for _ in 0..120 {
        sim.tick();
        let mut fed = edited(&sim, |s| put_rations(s, cell(12, 16), 1));
        let from = fed.tick_count();
        while fed.dwarves()[0].why() != (Why::Eat { eating: false }) {
            assert!(fed.tick_count() < from + 1000, "he never sees it");
            fed.tick();
        }
        waits.push(fed.tick_count() - from);
    }
    // A look every 20 ticks, put off to the end of the swing under way; one due during a move, between two blocks, is missed.
    let most = 2 * 20 + u64::from(DIG_HIT_TICKS);
    assert!(waits.iter().all(|&w| w <= most), "{waits:?}");
}

/// A digger holding his last hit while a dwarf eats on the block (ordered under his meal: nobody
/// starts one on a task's block) is not mid-swing: very tired, he leaves at once, the hits kept
/// with the task, and does not wait for the meal to end.
#[test]
fn a_digger_holding_his_last_hit_leaves_for_an_urgent_need() {
    let block = Pos::new(5, 2, 4);
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(6, 4)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 1, HUNGER_URGENT - 1, SLEEP_FULL);
        put_rations(s, cell(5, 5), 1);
        s["dwarves"][1]["pos"] = json!({"x": 5, "y": 3, "z": 4});
    });
    sim.set_free_time(false);
    while sim.dwarves()[1].why() != (Why::Eat { eating: true }) {
        assert!(sim.tick_count() < 50, "he eats");
        sim.tick();
    }
    let order = sim.order_dig(block).unwrap();
    while sim.dwarves()[0].why() != (Why::Waiting { order }) {
        assert!(sim.tick_count() < 100, "the digger waits for the eater");
        sim.tick();
    }
    assert_eq!(sim.dwarves()[1].why(), Why::Eat { eating: true });
    let mut sim = edited(&sim, |s| set_gauges(s, 0, HUNGER_FULL, SLEEP_URGENT));
    let left = sim.tick();
    assert!(
        left.events.contains(&Event::TaskLeft {
            order,
            dwarf: DwarfId(0),
            need: Need::Sleep
        }),
        "{:?}",
        sim.dwarves()[0].why()
    );
    assert_eq!(sim.dwarves()[1].why(), Why::Eat { eating: true });
    let needed = BlockKind::Rock.dig_hits().unwrap();
    assert_eq!(sim.tasks()[0].progress, Some((block, needed - 1)));
}

/// A dwarf who leaves a half-dug block, or a half-felled tree, for a need leaves its hits with
/// the task (saved with it): the dwarf who takes it next goes on from there.
#[test]
fn a_task_left_for_a_need_keeps_the_hits_landed() {
    for kind in [OrderKind::Dig, OrderKind::Fell] {
        let mut world = flat_world();
        let target = match kind {
            OrderKind::Fell => {
                world.add_object(ObjectKind::Tree, cell(5, 4));
                cell(5, 4)
            }
            _ => Pos::new(5, 2, 4),
        };
        let mut sim = Sim::with_world(1, world, &[cell(4, 4), cell(20, 20)]);
        sim.set_free_time(false);
        let order = sim.order(target, kind).unwrap();
        let hit = |r: &TickReport| {
            (r.events.iter()).find_map(|e| match *e {
                Event::DigHit {
                    order: o,
                    dwarf,
                    hit,
                    hits_needed,
                    ..
                } if o == order => Some((dwarf, hit, hits_needed)),
                _ => None,
            })
        };
        while hit(&sim.tick()).is_none_or(|(_, n, _)| n < 2) {}
        let mut sim = edited(&sim, |s| set_gauges(s, 0, HUNGER_FULL, SLEEP_URGENT));
        let left = sim.tick();
        assert!(
            left.events
                .iter()
                .any(|e| matches!(e, Event::TaskLeft { .. }))
        );
        assert_eq!(sim.tasks()[0].progress, Some((target, 2)), "{kind:?}");
        let mut save: Value = serde_json::from_str(&sim.save_json()).unwrap();
        assert_eq!(Sim::load_json(&save.to_string()).unwrap(), sim);
        // Every hit of rock (5) or of a tree (`FELL_HITS`): it would be gone already.
        save["sim"]["tasks"][0]["progress"][1] = json!(FELL_HITS);
        let all_hits = Sim::load_json(&save.to_string());
        assert!(matches!(all_hits, Err(LoadError::Inconsistent(_))));
        let mut hits = Vec::new();
        for _ in 0..1000 {
            hits.extend(hit(&sim.tick()));
        }
        let needed = hits[0].2;
        let by_the_other: Vec<(DwarfId, u32, u32)> =
            (3..=needed).map(|n| (DwarfId(1), n, needed)).collect();
        assert_eq!(hits, by_the_other, "{kind:?}: on from the third hit");
        assert!(sim.tasks().is_empty());
    }
}

/// A hauler carrying a stone puts it down where he stands to eat: nothing lost.
#[test]
fn a_hauler_called_away_puts_his_item_down() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    sim.set_free_time(false);
    sim.designate_stockpile(cell(16, 4), cell(16, 4)).unwrap();
    sim.order_dig(Pos::new(5, 2, 4)).unwrap();
    while sim.dwarves()[0].carrying().is_none() {
        sim.tick();
    }
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT, SLEEP_FULL);
        put_rations(s, cell(4, 10), 1);
    });
    run(&mut sim, 10);
    assert_eq!(sim.dwarves()[0].why(), Why::Eat { eating: false });
    let stones: u32 = (sim.items_on_ground())
        .filter(|i| i.1 == ItemKind::Stone)
        .map(|i| i.2)
        .sum();
    assert_eq!(stones, 1, "the stone lies where he left it");
}

/// Dwarf 0 called to eat, then to sleep, in the middle of each thing he does: what he had in hand is not lost, and the game saved at each
/// tick of the change, then loaded, goes on the same, until he is back at work and the work is done.
#[test]
fn whatever_he_leaves_for_a_need_nothing_is_lost_and_a_load_goes_on_the_same() {
    type Moment = fn(&Dwarf) -> bool;
    let walks_to_dig: Moment = |d| d.job_target().is_some() && d.movement().is_some();
    let digs: Moment = |d| d.activity() == Activity::Digging;
    let fetches: Moment = |d| d.haul_job().is_some() && d.carrying().is_none();
    let carries: Moment = |d| d.haul_job().is_some() && d.carrying().is_some();
    let goes_to_lay: Moment = |d| d.job_target().is_some() && d.carrying().is_some();
    let chats: Moment = |d| d.chatting_with().is_some();
    let moments = [
        ("walks to dig", walks_to_dig, false),
        ("digs", digs, false),
        ("fetches", fetches, false),
        ("carries", carries, false),
        ("goes to lay", goes_to_lay, true),
        ("chats", chats, false),
    ];
    let stones = |sim: &Sim| {
        let carried = (sim.dwarves().iter())
            .filter(|d| d.carrying() == Some(ItemKind::Stone))
            .count() as u32;
        let lying: u32 = (sim.items_on_ground())
            .filter(|i| i.1 == ItemKind::Stone)
            .map(|i| i.2)
            .sum();
        carried + lying
    };
    for (what, moment, fill) in moments {
        for (hunger, sleep) in [(HUNGER_URGENT, SLEEP_FULL), (HUNGER_FULL, SLEEP_URGENT)] {
            let sim = Sim::with_world(5, flat_world(), &[cell(4, 4), cell(5, 4)]);
            let mut sim = edited(&sim, |s| put_rations(s, cell(4, 12), 2));
            if what != "chats" {
                sim.order_dig(Pos::new(9, 2, 4)).unwrap();
            }
            if fill {
                while !sim.tasks().is_empty() {
                    sim.tick();
                }
                sim.order_fill(&[Pos::new(14, 3, 14)])[0].unwrap();
            } else if what != "chats" {
                sim.designate_stockpile(cell(16, 4), cell(16, 4)).unwrap();
            }
            let of = |sim: &Sim| sim.dwarves().iter().position(moment);
            let mut waited = 0;
            while of(&sim).is_none() {
                sim.tick();
                waited += 1;
                assert!(waited < 5000, "{what}: never");
            }
            let i = of(&sim).unwrap();
            let partner = sim.dwarves()[i].chatting_with();
            let before = stones(&sim);
            let mut sim = edited(&sim, |s| set_gauges(s, i, hunger, sleep));
            let called =
                |sim: &Sim| matches!(sim.dwarves()[i].why(), Why::Eat { .. } | Why::Sleep { .. });
            for _ in 0..40 {
                if called(&sim) {
                    break;
                }
                sim.tick();
                let json = sim.save_json();
                assert_eq!(Sim::load_json(&json).unwrap(), sim, "{what}");
            }
            assert!(called(&sim), "{what}: he leaves it for his need");
            assert_eq!(sim.dwarves()[i].carrying(), None, "{what}");
            assert_eq!(sim.dwarves()[i].pastime(), None, "{what}");
            if let Some(partner) = partner {
                let partner = &sim.dwarves()[partner.0 as usize];
                assert_eq!(partner.chatting_with(), None, "his chat ended too");
            }
            if !digs(&sim.dwarves()[1 - i]) && what != "digs" && what != "walks to dig" {
                assert_eq!(stones(&sim), before, "{what}: no stone lost");
            }
            let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
            for t in 0..4000 {
                assert_eq!(loaded.tick(), sim.tick(), "{what}, {t} ticks after");
            }
            assert_eq!(loaded.save_json(), sim.save_json(), "{what}");
            assert!(sim.tasks().is_empty(), "{what}: the work is done");
            assert!(!called(&sim), "{what}: his need is served");
            assert_eq!(stones(&sim), u32::from(!fill && what != "chats"), "{what}");
        }
    }
}

#[test]
fn a_meal_and_a_sleep_go_on_the_same_after_a_load() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(12, 12)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_LOW - 1, SLEEP_FULL);
        set_gauges(s, 1, HUNGER_FULL, SLEEP_LOW - 1);
        put_rations(s, cell(6, 4), 3);
    });
    while sim.dwarves()[0].why() != (Why::Eat { eating: true })
        || sim.dwarves()[1].why() != (Why::Sleep { asleep: true })
    {
        sim.tick();
    }
    let json = sim.save_json();
    assert!(json.contains(r#""Eat""#) && json.contains(r#""Sleep""#));
    let mut loaded = Sim::load_json(&json).unwrap();
    assert_eq!(loaded, sim);
    assert_eq!(run(&mut loaded, 300), run(&mut sim, 300));
    assert_eq!(loaded.save_json(), sim.save_json());
}

/// A dwarf never eats on a block a task changes: its digger would hold his last hit through the
/// meal (the five days of seed 1 with 12 dwarves: a worker whose spot was ordered dug under him
/// ate there 50 ticks, and the digger waited 100). He eats the ration on it from beside.
#[test]
fn a_dwarf_never_eats_on_a_block_being_dug() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(4, 8)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL);
        put_rations(s, cell(5, 4), 1);
        put_rations(s, cell(9, 4), 1);
    });
    sim.set_free_time(false);
    sim.order_dig(Pos::new(5, 2, 4)).unwrap();
    let reports = run(&mut sim, 1);
    assert_eq!(eaten(&reports), vec![(DwarfId(0), cell(5, 4))]);
    assert_eq!(sim.dwarves()[0].pos, cell(4, 4));
    // On a block being dug himself, he goes off it to eat.
    let mut sim = edited(&sim, |s| {
        s["dwarves"][0]["pos"] = json!({"x": 5, "y": 3, "z": 4});
        s["dwarves"][0]["job"] = Value::Null;
        put_rations(s, cell(6, 4), 1);
    });
    let mut reports = Vec::new();
    while eaten(&reports).is_empty() {
        assert!(sim.tick_count() < 60, "he eats");
        reports.push(sim.tick());
    }
    assert_ne!(sim.dwarves()[0].pos, cell(5, 4));
}

/// But when the only rations lie on an ordered block nobody works on, a very hungry dwarf eats
/// there: the order may be one nobody can do, and the colony starved beside its food (five days
/// of seed 99 with 12 dwarves). One who is merely hungry does
/// the work first, and eats the ration that fell with its floor.
#[test]
fn a_very_hungry_dwarf_eats_on_an_ordered_block_when_no_other_food_is_left() {
    let game = |hunger: u32| {
        let sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
        let mut sim = edited(&sim, |s| {
            set_gauges(s, 0, hunger, SLEEP_FULL);
            put_rations(s, cell(8, 4), 1);
        });
        sim.set_free_time(false);
        sim.order_dig(Pos::new(8, 2, 4)).unwrap();
        run(&mut sim, 60)
    };
    let at = eaten(&game(HUNGER_URGENT - 1));
    assert_eq!(at, vec![(DwarfId(0), cell(8, 4))]);
    let at = eaten(&game(HUNGER_LOW - 1));
    assert_eq!(at, vec![(DwarfId(0), cell(8, 4).down())]);
}

/// One stopped dwarf per cell holds for needs too: a cell a dwarf walks to, to eat, is his, and
/// nobody lies down on it. A pocket of three cells, rations on two, a dig down under the first:
/// the very hungry dwarf there walks to a seat by a ration, on the cell of a very tired one, who
/// has no bed in reach (rations on one cell, the dig on the other). He steps aside to sleep, so
/// the eater does not eat on his cell (audit of 20 Dec 2026, I1).
#[test]
fn a_dwarf_never_eats_on_the_cell_where_another_sleeps() {
    let mut world = flat_world();
    for z in 0..24 {
        for x in 0..24 {
            if z != 1 || !(1..=3).contains(&x) {
                world.set(Pos::new(x, 3, z), BlockKind::Rock);
                world.set(Pos::new(x, 4, z), BlockKind::Rock);
            }
        }
    }
    let (a, b, c) = (cell(1, 1), cell(2, 1), cell(3, 1));
    let sim = Sim::with_world(1, world, &[a, b]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL);
        set_gauges(s, 1, HUNGER_FULL, SLEEP_URGENT - 1);
        put_rations(s, b, 1);
        put_rations(s, c, 1);
    });
    sim.order(Pos::new(1, 2, 1), OrderKind::DigDown).unwrap();
    let mut slept = false;
    let mut reports = Vec::new();
    for _ in 0..80 {
        reports.push(sim.tick());
        let d = sim.dwarves();
        let both_stopped = d.iter().all(|d| d.movement().is_none());
        assert!(
            !(both_stopped && d[0].pos == d[1].pos),
            "tick {}: both dwarves stopped on {:?}: {} / {}",
            sim.tick_count(),
            d[0].pos,
            sim.why_text(d[0].why()),
            sim.why_text(d[1].why()),
        );
        slept |= d[1].why() == (Why::Sleep { asleep: true });
    }
    assert_eq!(eaten(&reports).len(), 1);
    assert!(slept, "the tired dwarf sleeps all the same");
}

#[test]
fn load_refuses_impossible_needs() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(5, 4)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL);
        put_rations(s, cell(8, 4), 1);
    });
    sim.tick();
    let json: Value = serde_json::from_str(&sim.save_json()).unwrap();
    let load = |edit: &dyn Fn(&mut Value)| {
        let mut bad = json.clone();
        edit(&mut bad["sim"]);
        Sim::load_json(&bad.to_string())
    };
    assert!(load(&|_| {}).is_ok());
    let over = load(&|s| set_gauges(s, 1, HUNGER_FULL + 1, SLEEP_FULL));
    let twice = load(&|s| s["dwarves"][1]["job"] = s["dwarves"][0]["job"].clone());
    let long_meal = load(&|s| s["dwarves"][0]["job"]["Eat"]["left"] = json!(EAT_TICKS + 1));
    for bad in [over, twice, long_meal] {
        assert!(matches!(bad, Err(LoadError::Inconsistent(_))), "{bad:?}");
    }
}

/// A dwarf eats standing beside his ration's cell or in it and sleeps lying down, and his walk to
/// eat ends there (he holds his seat, `stops`): saves where one does not are refused (audit of 20 Dec 2026,
/// I3; they loaded before).
#[test]
fn load_refuses_meals_and_sleeps_out_of_place() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4), cell(12, 12)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL);
        set_gauges(s, 1, HUNGER_FULL, SLEEP_URGENT - 1);
        put_rations(s, cell(8, 4), 1);
    });
    let walking: Value = {
        sim.tick();
        assert_eq!(sim.dwarves()[0].why(), Why::Eat { eating: false });
        serde_json::from_str(&sim.save_json()).unwrap()
    };
    while sim.dwarves()[0].why() != (Why::Eat { eating: true })
        || sim.dwarves()[1].why() != (Why::Sleep { asleep: true })
    {
        sim.tick();
    }
    let still: Value = serde_json::from_str(&sim.save_json()).unwrap();
    let load = |json: &Value, edit: &dyn Fn(&mut Value)| {
        let mut bad = json.clone();
        edit(&mut bad["sim"]);
        Sim::load_json(&bad.to_string()).map(|_| "loaded")
    };
    let pos = |p: Pos| json!({"x": p.x, "y": p.y, "z": p.z});
    let step = |to: Pos| json!({"to": pos(to), "kind": "Walk", "elapsed": 0});
    assert!(load(&walking, &|_| {}).is_ok() && load(&still, &|_| {}).is_ok());
    let cases = [
        load(&walking, &|s| {
            let path = s["dwarves"][0]["job"]["Eat"]["path"]
                .as_array_mut()
                .unwrap();
            *path.last_mut().unwrap() = pos(cell(9, 5));
        }),
        load(&still, &|s| s["dwarves"][0]["pos"] = pos(cell(10, 4))),
        load(&still, &|s| s["dwarves"][0]["step"] = step(cell(7, 5))),
        load(&still, &|s| s["dwarves"][1]["step"] = step(cell(12, 13))),
    ];
    for (what, got) in [
        "a walk to eat ending elsewhere",
        "eating away from the ration",
        "eating on the move",
        "asleep on the move",
    ]
    .into_iter()
    .zip(cases)
    {
        assert!(
            matches!(got, Err(LoadError::Inconsistent(e)) if e.contains("meal or a sleep")),
            "{what}: {got:?}"
        );
    }
}

/// A new colony's dwarves start with gauges spread out, none low: they get hungry, and tired,
/// one after the other, not all on one tick. The same seed gives the same gauges.
#[test]
fn a_new_colony_starts_with_staggered_gauges() {
    let sim = Sim::with_dwarves(42, 4, true);
    let gauges: Vec<(u32, u32)> = (sim.dwarves().iter())
        .map(|d| (d.needs().hunger, d.needs().sleep))
        .collect();
    assert_eq!(gauges[0].0, HUNGER_FULL);
    assert_eq!(gauges[3].1, SLEEP_FULL);
    for w in gauges.windows(2) {
        assert!(w[0].0 > w[1].0 && w[0].1 < w[1].1, "{gauges:?}");
    }
    for d in sim.dwarves() {
        assert_eq!(d.needs().level(Need::Hunger), NeedLevel::Fine);
        assert_eq!(d.needs().level(Need::Sleep), NeedLevel::Fine);
    }
    let again = Sim::with_dwarves(42, 4, true);
    assert!((again.dwarves().iter().zip(sim.dwarves())).all(|(a, b)| a.needs() == b.needs()));
}

/// The days the top row says the food lasts are those the player lives through, by the clock he sees.
#[test]
fn the_food_lasts_about_as_long_as_told() {
    let mut sim = Sim::with_dwarves(42, 4, false);
    sim.set_berries(false);
    let told = sim.food_days();
    let mut ticks = 0;
    while sim.supply(ItemKind::Ration) > 0 {
        sim.tick();
        ticks += 1;
        assert!(ticks < 10 * day::DAY_TICKS, "it never runs out");
    }
    assert_eq!(sim.food_days(), 0.0);
    let lasted = ticks as f64 / day::DAY_TICKS as f64;
    assert!(
        (lasted / told - 1.0).abs() < 0.15,
        "{lasted} days, {told} told"
    );
}

/// Needs off (a test switch): no ration, gauges full, nobody eats or sleeps.
#[test]
fn needs_off_takes_the_food_away_and_keeps_the_gauges_full() {
    let mut sim = Sim::with_dwarves(42, 3, true);
    assert_eq!(sim.rations(), 3 * MEALS_PER_DAY * START_FOOD_DAYS);
    let piles: Vec<u32> = (sim.loose_items()).map(|(_, _, n)| n).collect();
    assert_eq!(piles, vec![STACK_MAX; 9], "in piles of a stack");
    sim.set_needs(false);
    assert_eq!(sim.rations(), 0);
    run(&mut sim, HUNGER_FULL + 10);
    assert!(sim.dwarves().iter().all(|d| d.needs() == &Needs::default()));
    assert!(!sim.save_json().contains(r#""needs""#));
}

/// The pace each first step starts at (`Pace`): to eat, a hurry only with hunger urgent; to
/// work, a hurry unless tired; in free time, a walk. Each a dwarf alone, a ration and a block to
/// dig far off.
#[test]
fn hunger_and_tiredness_set_the_pace_of_a_walk() {
    let first_pace = |hunger: u32, sleep: u32, order: bool, free_time: bool| {
        let sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
        let mut sim = edited(&sim, |s| put_rations(s, cell(14, 4), 1));
        sim.set_free_time(free_time);
        sim.set_gauges(DwarfId(0), hunger, sleep);
        if order {
            sim.order_dig(cell(4, 16).down()).unwrap();
        }
        for _ in 0..200 {
            sim.tick();
            if let Some(m) = sim.dwarves()[0].movement() {
                return (sim.dwarves()[0].why(), m.pace);
            }
        }
        panic!("he never walked");
    };
    let to_eat = Why::Eat { eating: false };
    let urgent = HUNGER_URGENT - 1;
    assert_eq!(
        first_pace(urgent, SLEEP_FULL, false, false),
        (to_eat, Pace::Hurry)
    );
    assert_eq!(
        first_pace(HUNGER_LOW - 1, SLEEP_FULL, false, false),
        (to_eat, Pace::Walk)
    );
    assert_eq!(
        first_pace(urgent, SLEEP_LOW - 1, false, false),
        (to_eat, Pace::Walk)
    );
    let (why, pace) = first_pace(HUNGER_FULL, SLEEP_FULL, true, false);
    assert!(
        matches!(why, Why::Task { .. }) && pace == Pace::Hurry,
        "{why:?}"
    );
    // Tired: low, not urgent, so he still works, at a walk.
    let (why, pace) = first_pace(HUNGER_FULL, SLEEP_LOW - 1, true, false);
    assert!(
        matches!(why, Why::Task { .. }) && pace == Pace::Walk,
        "{why:?}"
    );
    let (why, pace) = first_pace(HUNGER_FULL, SLEEP_FULL, false, true);
    assert!(
        matches!(why, Why::FreeTime { .. }) && pace == Pace::Walk,
        "{why:?}"
    );
}

/// The cells dwarf 0 walks through on his way from (4, 4) to dig the rock at (12, 4), in a hall of
/// rows `rows`, a row of `crates` across it at x = 8.
fn way_past_crates(rows: std::ops::RangeInclusive<i32>, crates: &[i32]) -> Vec<Pos> {
    let mut w = flat_world();
    for z in (0..24).filter(|z| !rows.contains(z)) {
        for x in 0..24 {
            for y in 3..8 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    let target = cell(12, 4);
    w.set(target, BlockKind::Rock);
    let mut sim = edited(&Sim::with_world(1, w, &[cell(4, 4)]), |s| {
        set_gauges(s, 0, HUNGER_FULL, SLEEP_FULL);
        for &z in crates {
            put_rations(s, cell(8, z), 5);
        }
    });
    sim.order_dig(target).unwrap();
    let mut way = Vec::new();
    for _ in 0..600 {
        sim.tick();
        let at = sim.dwarves()[0].pos;
        if way.last() != Some(&at) {
            way.push(at);
        }
        if sim.world().is_air(target) {
            return way;
        }
    }
    panic!("never dug: {way:?}");
}

#[test]
fn a_dwarf_walks_round_a_crate_and_through_it_when_he_must() {
    let crossed = |way: &[Pos], z: i32| way.contains(&cell(8, z));
    let way = way_past_crates(2..=6, &[4]);
    assert!(!crossed(&way, 4), "round one crate: {way:?}");
    let way = way_past_crates(2..=6, &[3, 4, 5]);
    assert!(
        !(3..=5).any(|z| crossed(&way, z)),
        "round three in a row: {way:?}"
    );
    let way = way_past_crates(4..=4, &[4]);
    assert!(crossed(&way, 4), "no way round: {way:?}");
    let way = way_past_crates(3..=5, &[3, 4, 5]);
    assert!(
        (3..=5).any(|z| crossed(&way, z)),
        "the hall is full: {way:?}"
    );
}

/// Rations are hauled from beside their cell to beside the stockpile's: never a foot in a crate.
#[test]
fn a_hauler_takes_and_puts_down_rations_from_the_cell_beside() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    sim.set_free_time(false);
    sim.designate_stockpile(cell(16, 4), cell(16, 4)).unwrap();
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_FULL, SLEEP_FULL);
        put_rations(s, cell(8, 4), 3);
    });
    for _ in 0..1000 {
        sim.tick();
        let at = sim.dwarves()[0].pos;
        assert!(![cell(8, 4), cell(16, 4)].contains(&at), "in a crate");
    }
    assert_eq!(sim.loose_items().count(), 0);
    let stacks: Vec<_> = sim.stockpile().collect();
    assert_eq!(stacks, [(cell(16, 4), Some((ItemKind::Ration, 3)))]);
}

/// The starting food is laid out with aisles: beside each crate there is a cell with none, to eat and walk by.
#[test]
fn each_crate_of_the_starting_food_has_a_free_side() {
    for seed in 0..8 {
        let sim = Sim::with_dwarves(seed, 7, false);
        let crates: Vec<Pos> = (sim.items_on_ground())
            .filter(|&(_, kind, _)| kind == ItemKind::Ration)
            .map(|(cell, _, _)| cell)
            .collect();
        assert!(!crates.is_empty());
        for &c in &crates {
            let free = moves(sim.world(), c).any(|(q, _)| !crates.contains(&q));
            assert!(free, "seed {seed}: {c:?} is shut in by crates");
        }
    }
}

/// A corridor two cells wide: the sleeper lies in the row of the walker, who goes to dig at its end.
#[test]
fn a_dwarf_goes_round_one_who_sleeps_and_over_him_when_he_must() {
    for (wide, over) in [(2, false), (1, true)] {
        let mut world = World::new(Pos::new(16, 8, 8));
        for y in 0..=3 {
            for z in 0..8 {
                for x in 0..16 {
                    let open = y == 3 && (1..13).contains(&x) && (3..3 + wide).contains(&z);
                    if !open {
                        world.set(Pos::new(x, y, z), BlockKind::Rock);
                    }
                }
            }
        }
        let bed = Pos::new(6, 3, 3);
        let mut sim = Sim::with_world(1, world, &[Pos::new(1, 3, 3), bed]);
        sim.set_free_time(false);
        let sleeper = sim.dwarves()[1].id;
        sim.set_gauges(sleeper, terrier_sim::HUNGER_FULL, 0);
        run(&mut sim, 20);
        assert_eq!(sim.dwarves()[1].pos, bed);
        sim.order(Pos::new(13, 3, 3), OrderKind::Dig).unwrap();
        let mut crossed = false;
        for _ in 0..200 {
            sim.tick();
            crossed |= sim.dwarves()[0].pos == bed;
        }
        assert!(sim.dwarves()[0].pos.x > 10, "he does not get there");
        assert_eq!(crossed, over, "corridor {wide} wide");
    }
}

/// A corridor that opens on a room: he does not lie down in the corridor.
/// Rock but for the floor `plan`, `.` open, and where the dwarf who stands at `x`, `z` lies down when he is worn out.
fn lies_down_in(plan: &[&str], x: i32, z: i32) -> (i32, i32) {
    let mut world = World::new(Pos::new(plan[0].len() as i32, 8, plan.len() as i32));
    for y in 0..=4 {
        for (z, row) in plan.iter().enumerate() {
            for (x, cell) in row.bytes().enumerate() {
                if y != 3 || cell == b'#' {
                    world.set(Pos::new(x as i32, y, z as i32), BlockKind::Rock);
                }
            }
        }
    }
    let mut sim = Sim::with_world(1, world, &[Pos::new(x, 3, z)]);
    sim.set_free_time(false);
    let id = sim.dwarves()[0].id;
    sim.set_gauges(id, terrier_sim::HUNGER_FULL, 0);
    run(&mut sim, 600);
    assert_eq!(sim.dwarves()[0].why(), Why::Sleep { asleep: true });
    (sim.dwarves()[0].pos.x, sim.dwarves()[0].pos.z)
}

#[test]
fn a_tired_dwarf_lies_down_out_of_the_way() {
    // From a long way down the corridor: in the room, against its wall, and not before its door.
    let plan = [
        "########################",
        "#################.....##",
        "#################.....##",
        "#.....................##",
        "#################.....##",
        "#################.....##",
        "########################",
    ];
    let (x, z) = lies_down_in(&plan, 4, 3);
    assert!(x >= 17 && (x, z) != (17, 3), "in the way, at {x}, {z}");
    let walled = x == 17 || x == 21 || z == 1 || z == 5;
    assert!(walled, "in the middle, at {x}, {z}");
    // Nor in a corridor two wide, when there is better.
    let plan = [
        "####################",
        "############.....###",
        "#................###",
        "#................###",
        "############.....###",
        "############.....###",
        "####################",
    ];
    let (x, z) = lies_down_in(&plan, 5, 2);
    assert!(x >= 12, "in the corridor, at {x}, {z}");
}

#[test]
fn a_tired_dwarf_lies_down_in_a_passage_when_there_is_nothing_else() {
    assert_eq!(
        lies_down_in(&["#########", "#.......#", "#########"], 4, 1),
        (4, 1)
    );
    let (_, z) = lies_down_in(&["#########", "#.......#", "#.......#", "#########"], 4, 1);
    assert!(z == 1 || z == 2);
}

/// Nobody eats in the stockpile: from crates in the middle of it, each takes his ration out to a
/// free cell, and a game saved on his way goes on the same.
#[test]
fn a_ration_of_the_stockpile_is_eaten_off_it() {
    let start: Vec<Pos> = (0..4).map(|k| cell(3, 4 + 3 * k)).collect();
    let mut sim = Sim::with_world(1, flat_world(), &start);
    sim.designate_stockpile(cell(6, 4), cell(20, 18)).unwrap();
    let mut sim = edited(&sim, |s| {
        for i in 0..4 {
            set_gauges(s, i, HUNGER_URGENT - 1, SLEEP_FULL);
        }
        for p in [cell(13, 11), cell(13, 12), cell(14, 11)] {
            put_rations(s, p, 3);
        }
    });
    let (mut reports, mut meals, mut carried) = (Vec::new(), 0, 0);
    while sim
        .dwarves()
        .iter()
        .any(|d| d.needs().hunger < HUNGER_URGENT)
    {
        assert!(sim.tick_count() < 1500, "they all eat");
        reports.push(sim.tick());
        for d in sim.dwarves().iter().filter(|d| d.meal_from().is_some()) {
            assert!(!sim.in_stockpile(d.pos), "{:?} eats in {:?}", d.id, d.pos);
            meals += 1;
        }
        // Each walk out saved at one moment of it or another.
        if !eaten(&reports).is_empty() && sim.tick_count() % 7 == 0 && carried < 20 {
            let mut loaded = Sim::load_json(&sim.save_json()).unwrap();
            assert_eq!(loaded, sim);
            assert_eq!(run(&mut loaded, 5), run(&mut edited(&sim, |_| {}), 5));
            carried += 1;
        }
    }
    assert!(meals > 0 && carried > 0);
    assert_eq!(eaten(&reports).len(), 4, "one ration each");
}

/// The crate beside the ration's is no seat either: he eats beside them.
#[test]
fn a_dwarf_never_eats_in_a_crate() {
    let sim = Sim::with_world(1, flat_world(), &[cell(4, 4)]);
    let mut sim = edited(&sim, |s| {
        set_gauges(s, 0, HUNGER_URGENT - 1, SLEEP_FULL);
        for x in 7..=9 {
            put_rations(s, cell(x, 4), 4);
        }
        s["dwarves"][0]["pos"] = json!({"x": 8, "y": 3, "z": 4});
    });
    let mut ate = false;
    for _ in 0..400 {
        sim.tick();
        let d = &sim.dwarves()[0];
        if d.meal_from().is_some() {
            ate = true;
            assert!(
                !(7..=9).contains(&d.pos.x) || d.pos.z != 4,
                "in a crate: {:?}",
                d.pos
            );
        }
    }
    assert!(ate);
}

/// A dwarf with nothing to do leaves the stockpile, however deep in it, and keeps off it.
#[test]
fn an_idle_dwarf_keeps_off_the_stockpile() {
    let mut sim = Sim::with_world(1, flat_world(), &[cell(11, 11), cell(12, 11)]);
    sim.designate_stockpile(cell(3, 3), cell(19, 19)).unwrap();
    for t in 0..2000 {
        sim.tick();
        for d in sim.dwarves() {
            let stopped = d.movement().is_none() && t > 300;
            assert!(
                !stopped || !sim.in_stockpile(d.pos),
                "tick {t}: {:?}",
                d.pos
            );
        }
    }
}
