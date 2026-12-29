//! Stones laid where the player asks (`Sim::order_fill`).

use terrier_sim::{BlockKind, DigError, Dir, Event, OrderKind, Pos, Sim, World};

const SIDE: i32 = 20;
/// The floor stood on: the rock's top block is under it.
const TOP: i32 = 6;

fn rock() -> World {
    let mut w = World::new(Pos::new(SIDE, 14, SIDE));
    for y in 0..TOP {
        for z in 0..SIDE {
            for x in 0..SIDE {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}

fn open(w: &mut World, low: (i32, i32, i32), high: (i32, i32, i32)) {
    for y in low.1..=high.1 {
        for z in low.2..=high.2 {
            for x in low.0..=high.0 {
                w.set(Pos::new(x, y, z), BlockKind::Air);
            }
        }
    }
}

/// Three dwarves, and `stones` lying in a corner.
fn colony(w: World, stones: u32) -> Sim {
    let spawns: Vec<Pos> = (0..3)
        .map(|i| Pos::new(2 + i, TOP - i32::from(w.is_air(Pos::new(2, TOP - 1, 2))), 2))
        .collect();
    let mut s = Sim::with_world(3, w, &spawns);
    s.set_needs(false);
    let mut save: serde_json::Value = serde_json::from_str(&s.save_json()).unwrap();
    let cells: Vec<_> = (0..stones as i32)
        .map(|i| serde_json::json!([[{"x": 1 + i % 18, "y": TOP, "z": 17 + i / 18}, "Stone"], 1]))
        .collect();
    save["sim"]["items"]["loose"] = cells.into();
    let mut s = Sim::load_json(&save.to_string()).unwrap();
    s.set_needs(false);
    s
}

fn area(low: (i32, i32), high: (i32, i32), y: i32) -> Vec<Pos> {
    (low.1..=high.1)
        .flat_map(|z| (low.0..=high.0).map(move |x| Pos::new(x, y, z)))
        .collect()
}

fn run(s: &mut Sim, limit: u32) {
    for t in 0..limit {
        if s.tasks().is_empty() {
            return;
        }
        for e in &s.tick().events {
            assert!(!matches!(e, Event::OrderFailed { .. }), "tick {t}: {e:?}");
        }
    }
    panic!("left after {limit}: {:?}", s.tasks());
}

fn filled(s: &Sim, cells: &[Pos]) -> usize {
    cells.iter().filter(|&&p| s.world().is_full(p)).count()
}

#[test]
fn a_floor_is_laid_over_a_pit_from_its_edge() {
    let mut w = rock();
    open(&mut w, (7, 1, 7), (11, TOP - 1, 11)); // deep: nobody gets out of it
    let mut s = colony(w, 30);
    let cells = area((6, 6), (12, 12), TOP - 1);
    let given = s.order_fill(&cells);
    assert_eq!(given.iter().filter(|r| r.is_ok()).count(), 25);
    assert_eq!(given[0], Err(DigError::NotOpen));
    run(&mut s, 20_000);
    assert_eq!(filled(&s, &cells), 49);
    assert!(s.world().is_air(Pos::new(9, TOP - 2, 9)), "a floor only");
    assert_eq!(s.stones(), 5, "a stone each");
}

#[test]
fn a_pit_one_deep_is_filled_with_a_dwarf_in_it() {
    let mut w = rock();
    open(&mut w, (2, TOP - 1, 2), (5, TOP - 1, 5));
    let mut s = colony(w, 20);
    for _ in 0..40 {
        s.tick();
    }
    let cells = area((2, 2), (5, 5), TOP - 1);
    assert!(s.order_fill(&cells).iter().all(Result::is_ok));
    run(&mut s, 20_000);
    assert_eq!(filled(&s, &cells), 16);
}

/// A gallery in a hill, with a room at its end.
fn gallery() -> World {
    let mut w = rock();
    for y in TOP..TOP + 4 {
        for z in 6..14 {
            for x in 6..18 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    open(&mut w, (6, TOP, 9), (11, TOP, 9));
    open(&mut w, (12, TOP, 8), (14, TOP, 11));
    w
}

#[test]
fn a_dead_end_is_filled_from_its_far_end() {
    let mut s = colony(gallery(), 30);
    let mut cells = area((6, 9), (11, 9), TOP);
    assert!(
        s.order_fill(&cells)
            .iter()
            .all(|r| *r == Err(DigError::WouldTrap)),
        "the room behind it would be cut off"
    );
    assert!(s.tasks().is_empty());
    cells.extend(area((12, 8), (14, 11), TOP));
    assert!(s.order_fill(&cells).iter().all(Result::is_ok));
    run(&mut s, 30_000);
    assert_eq!(filled(&s, &cells), 18);
}

#[test]
fn what_cannot_be_filled_is_refused() {
    let mut w = rock();
    open(&mut w, (8, 2, 8), (14, TOP - 1, 14));
    w.set_ladder(Pos::new(4, TOP - 1, 10), BlockKind::Rock, Dir::MinusX);
    let s = colony(w, 0);
    let r = s.reaches();
    let one = |p: Pos| s.check_fill(&[p], &r)[0];
    assert_eq!(one(Pos::new(11, TOP - 1, 11)), Err(DigError::NothingHolds));
    assert_eq!(one(Pos::new(8, TOP - 1, 11)), Ok(()));
    assert_eq!(one(Pos::new(4, TOP - 1, 10)), Err(DigError::OnLadder));
    assert_eq!(one(Pos::new(4, TOP - 1, 12)), Err(DigError::NotOpen));
    assert_eq!(one(Pos::new(-1, TOP, 12)), Err(DigError::OutOfBounds));
    // The hover's check says the same.
    for p in [(11, 11), (8, 11), (4, 10), (4, 12)] {
        let p = Pos::new(p.0, TOP - 1, p.1);
        assert_eq!(s.check_order(p, OrderKind::Fill), one(p), "{p:?}");
    }
}

#[test]
fn an_order_to_fill_waits_for_stones_and_is_cancelled_whole() {
    let mut w = rock();
    open(&mut w, (8, TOP - 1, 8), (10, TOP - 1, 8));
    let mut s = colony(w, 1);
    let cells = area((8, 8), (10, 8), TOP - 1);
    s.order_fill(&cells);
    for _ in 0..3_000 {
        s.tick();
    }
    assert_eq!((s.tasks().len(), filled(&s, &cells)), (2, 1));
    let again = Sim::load_json(&s.save_json()).unwrap();
    assert_eq!(again.save_json(), s.save_json());
    s.cancel(&[s.tasks()[0].id]);
    assert!(s.tasks().is_empty());
    // It is rock again, and can be dug.
    let laid = cells.iter().find(|&&p| s.world().is_full(p)).unwrap();
    assert_eq!(s.check_order(*laid, OrderKind::DigDown), Ok(()));
}
