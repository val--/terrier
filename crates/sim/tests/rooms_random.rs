//! Random rooms (`Sim::order_room`) in random ground: at any depth, as wide and as tall as can be, with any access and up to three more
//! ways out, one after another in the same place, some changed or cancelled on the way. Whatever is accepted is dug to the last order,
//! and nobody is ever cut off.

use terrier_sim::{Access, BlockKind, Event, MORE_WAYS, MoreWay, Pos, RoomWish, Sim, World};

/// `Xorshift`: the same draws for a seed, always.
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as i32
    }

    fn one_in(&mut self, n: i32) -> bool {
        self.below(n) == 0
    }
}

const SIDE: i32 = 26;

/// Rock under grass, with a cliff of up to two levels and a bank, and the level of its ground at (1, 1).
fn ground(draw: &mut Draw) -> (World, i32) {
    let base = 9 + draw.below(4);
    let (cliff, up) = (6 + draw.below(16), draw.below(3));
    let level = |x: i32, z: i32| base + if x > cliff { up } else { 0 } + i32::from(z > 18);
    let mut w = World::new(Pos::new(SIDE, 22, SIDE));
    for (x, z) in (0..SIDE).flat_map(|z| (0..SIDE).map(move |x| (x, z))) {
        let top = level(x, z);
        for y in 0..top {
            let kind = match top - y {
                1 => BlockKind::Grass,
                2 => BlockKind::Dirt,
                _ => BlockKind::Rock,
            };
            w.set(Pos::new(x, y, z), kind);
        }
    }
    (w, level(1, 1))
}

/// A cell against a wall of the room, outside.
fn beside(draw: &mut Draw, low: Pos, high: Pos) -> Pos {
    let (x, z) = (
        low.x + draw.below(high.x - low.x + 1),
        low.z + draw.below(high.z - low.z + 1),
    );
    match draw.below(4) {
        0 => Pos::new(low.x - 1, low.y, z),
        1 => Pos::new(high.x + 1, low.y, z),
        2 => Pos::new(x, low.y, low.z - 1),
        _ => Pos::new(x, low.y, high.z + 1),
    }
}

fn wish(draw: &mut Draw, low: Pos, high: Pos) -> RoomWish {
    let access = match draw.below(4) {
        0 => None,
        1 => Some(Access::Ladder),
        2 => Some(Access::Stairs),
        _ => Some(Access::Spiral),
    };
    let at = draw.one_in(3).then(|| match access {
        Some(Access::Spiral) => Pos::new(
            low.x + draw.below((high.x - low.x).max(1)),
            low.y,
            low.z + draw.below((high.z - low.z).max(1)),
        ),
        _ => beside(draw, low, high),
    });
    let mut more = [None; MORE_WAYS];
    let ways = draw.below(4) as usize;
    for way in more.iter_mut().take(ways) {
        *way = Some(MoreWay {
            kind: [Access::Ladder, Access::Stairs][draw.below(2) as usize],
            at: beside(draw, low, high),
            levels: 1 + draw.below(12),
        });
    }
    RoomWish {
        access,
        at,
        up: if draw.one_in(3) { draw.below(5) } else { 0 },
        entry: draw.one_in(3).then(|| beside(draw, low, high)),
        more,
    }
}

/// Whether every dwarf can walk to every other.
fn all_joined(s: &Sim) -> bool {
    (s.reaches().iter()).any(|r| s.dwarves().iter().all(|d| r.contains(d.pos)))
}

/// The dwarves who cannot walk out to the open air.
fn shut_in(s: &Sim) -> Vec<Pos> {
    let sky = |p: Pos| s.world().surface_level(p.x, p.z) == Some(p.y);
    let out: Vec<_> = (s.reaches().into_iter())
        .filter(|r| r.cells().any(sky))
        .collect();
    (s.dwarves().iter().map(|d| d.pos))
        .filter(|&p| !out.iter().any(|r| r.contains(p)))
        .collect()
}

/// Ticks up to `limit`, or until no order is left. After each block dug, every dwarf must still find his way out.
fn dig(s: &mut Sim, limit: i32) -> Result<(), String> {
    for _ in 0..limit {
        if s.tasks().is_empty() {
            break;
        }
        let done =
            |e: &Event| matches!(e, Event::DigHit { hit, hits_needed, .. } if hit == hits_needed);
        if s.tick().events.iter().any(done) {
            let shut_in = shut_in(s);
            if !shut_in.is_empty() {
                return Err(format!("shut in at {shut_in:?}, {} left", s.tasks().len()));
            }
        }
    }
    Ok(())
}

/// Four rooms one after another in the world of `seed`; what went wrong, with all that led to it.
fn rooms_of(seed: u64) -> Result<(), String> {
    let mut draw = Draw(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..8 {
        draw.below(2);
    }
    let (w, level) = ground(&mut draw);
    let home = Pos::new(1, level, 1);
    let spawns = [home, home.offset(1, 0, 0), home.offset(0, 0, 1)];
    let mut s = Sim::with_world(seed, w, &spawns);
    s.set_needs(false);
    let mut log = format!("world {seed}");
    let mut last: Option<(Pos, Pos)> = None;
    for _ in 0..4 {
        let size = (1 + draw.below(8), 1 + draw.below(5), 1 + draw.below(8));
        let mut low = Pos::new(
            1 + draw.below(SIDE - 2 - size.0),
            1 + draw.below(9),
            1 + draw.below(SIDE - 2 - size.2),
        );
        let mut high = low.offset(size.0 - 1, size.1, size.2 - 1);
        if let Some((was_low, was_high)) = last {
            // The last one again: lower, as it is, taller, or wider.
            let grown = match draw.below(5) {
                0 => Some((0, 1 - draw.below(3), 0)),
                1 => Some((0, 0, 0)),
                2 => Some((1 + draw.below(2), 0, draw.below(2))),
                _ => None,
            };
            if let Some((x, y, z)) = grown {
                (low, high) = (was_low, was_high.offset(x, y, z));
            }
        }
        if high.y == low.y || high.x >= SIDE - 1 || high.z >= SIDE - 1 {
            continue;
        }
        let asked = wish(&mut draw, low, high);
        let Ok(mut plan) = s.order_room(low, high, asked) else {
            continue;
        };
        log += &format!("\n  {low:?}..{high:?} {asked:?}");
        match draw.below(6) {
            0 => {
                dig(&mut s, draw.below(1500)).map_err(|e| format!("{e}\n{log}"))?;
                let at = s.rooms_ordered(&s.reaches()).last().map(|work| work.id);
                if let Some(room) = at {
                    let same = s.check_room_change(room, low, high, asked, &s.reaches());
                    if let Err(e) = same {
                        return Err(format!("begun, refused as it was: {e:?}\n{log}"));
                    }
                    let taller = high.offset(0, draw.below(2), 0);
                    let other = wish(&mut draw, low, taller);
                    if let Ok(changed) = s.change_room(room, low, taller, other) {
                        plan = changed;
                        high = taller;
                        log += &format!("\n  then ..{taller:?} {other:?}");
                    }
                }
            }
            1 => {
                dig(&mut s, draw.below(1500)).map_err(|e| format!("{e}\n{log}"))?;
                let ids: Vec<_> = s.tasks().iter().map(|t| t.id).collect();
                s.cancel(&ids);
                log += "\n  cancelled";
            }
            _ => {}
        }
        dig(&mut s, 60_000).map_err(|e| format!("{e}\n{log}"))?;
        if !all_joined(&s) {
            return Err(format!("a dwarf cut off\n{log}"));
        }
        let left: Vec<_> = s.tasks().iter().map(|t| (t.target, t.kind)).collect();
        // Some are told to wait for a way in; and stairs to put back may lack stones.
        let waits = plan.shut || (s.stones() == 0 && left.iter().any(|t| t.1.builds()));
        if !left.is_empty() {
            if waits {
                break;
            }
            let left = &left[..left.len().min(6)];
            let state = s.rooms_ordered(&s.reaches()).last().map(|work| work.state);
            return Err(format!(
                "{} left, {state:?}, {left:?}\n{log}",
                s.tasks().len()
            ));
        }
        last = Some((low, high));
    }
    Ok(())
}

fn all_go_well(seeds: impl IntoIterator<Item = u64>) {
    let bad: Vec<String> = (seeds.into_iter())
        .filter_map(|seed| rooms_of(seed).err())
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n\n"));
}

/// Two dwarves each on the block the other digs, a turn ahead of the rest, waited for each other forever.
#[test]
fn nobody_waits_on_the_block_another_digs() {
    all_go_well([369]);
}

/// The last of a ceiling: over a lone tread of stairs taken away, or refused for cutting off nothing but the top of what is left.
#[test]
fn nothing_is_left_of_a_ceiling() {
    all_go_well([195, 318, 321]);
}

/// Begun, a room asked for again as it is was refused for what is dug of it: its half-dug ladder, or stairs.
#[test]
fn a_room_begun_can_be_asked_for_as_it_is() {
    all_go_well([167, 251, 416, 487, 608]);
}

/// Rooms made again over older ones: lone treads of a spiral given up half carved, floor that only stairs shut in, and the last of a
/// ceiling over a ladder.
#[test]
fn a_room_made_again_leaves_no_block_behind() {
    all_go_well([25, 164, 1586]);
}

/// A dwarf at rest on what is left of a ceiling kept it from being dug; another began a step, gave it up at the last hit, and began again.
#[test]
fn the_last_blocks_are_dug_whoever_stands_there() {
    all_go_well([343, 854]);
}

/// Dug over a room given up: its old stairs, cut off by the new one, refused it for ground nobody stood on (2518), or were the only way out (1389).
#[test]
fn the_stairs_of_a_room_given_up_hold_nothing_back() {
    all_go_well([1389, 2518]);
}

#[test]
fn random_rooms_are_dug_to_the_end() {
    all_go_well(0..12);
}

#[test]
fn more_random_rooms_are_dug_to_the_end() {
    all_go_well(26..38);
}

/// A room `height` tall and `wide` by `deep`, in a cliff with its floor two levels under its foot, or on it when its
/// stairs would come out over it, dug by `crew`: from its ceiling
/// down once its floor is open, by dwarves who stand on the level under. No block goes before the one over it, and nobody is ever shut in.
fn dug_from_the_top(height: i32, (wide, deep): (i32, i32), access: Option<Access>, crew: i32) {
    let foot = 12;
    let mut w = World::new(Pos::new(24, 24, 24));
    for (x, z) in (0..24).flat_map(|z| (0..24).map(move |x| (x, z))) {
        for y in 0..if x > 9 { foot + 8 } else { foot } {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
    }
    let spawns: Vec<Pos> = (0..crew).map(|k| Pos::new(2 + k, foot, 12)).collect();
    let mut s = Sim::with_world(7, w, &spawns);
    s.set_needs(false);
    let wish = RoomWish {
        access,
        at: None,
        up: 0,
        entry: None,
        more: [None; MORE_WAYS],
    };
    let named = format!("{height} high, {wide} by {deep}, {access:?}, {crew} dwarves");
    let at = |under: i32| {
        let low = Pos::new(10, foot - under, 10);
        (low, low.offset(wide - 1, height - 1, deep - 1))
    };
    let (low, high) = [at(2), at(0)]
        .into_iter()
        .find(|&(low, high)| s.check_room(low, high, wish).is_ok())
        .expect(&named);
    let plan = s.order_room(low, high, wish).expect(&named);
    assert!(!plan.shut, "{named}: no way in");
    // The blocks of its stairs, and round them, are dug with them.
    let feet: Vec<Pos> = plan.access.iter().flat_map(|a| a.blocks.clone()).collect();
    let by_stairs = |p: Pos| {
        feet.iter()
            .any(|q| (q.x - p.x).abs() <= 1 && (q.z - p.z).abs() <= 1)
    };
    let mut early = 0;
    for _ in 0..40_000 {
        if s.tasks().is_empty() {
            return;
        }
        let events = s.tick().events;
        for e in &events {
            let Event::OrderCompleted { target, .. } = *e else {
                continue;
            };
            assert_eq!(shut_in(&s), [], "{named}: shut in, {target:?} dug");
            let over = target.up();
            let under_rock = target.y > low.y && target.y < high.y && s.world().is_full(over);
            early += i32::from(under_rock && !by_stairs(target));
            // Six levels up, a block or two that nobody gets to from over them yet are left for later.
            assert!(
                early <= if height > 4 { 2 } else { 0 },
                "{named}: {target:?} dug before {over:?}"
            );
        }
    }
    panic!("{named}: {} left", s.tasks().len());
}

#[test]
fn a_tall_room_is_dug_from_its_ceiling_down_and_shuts_nobody_in() {
    let any = [
        None,
        Some(Access::Ladder),
        Some(Access::Stairs),
        Some(Access::Spiral),
    ];
    for access in any {
        for height in [3, 4, 6] {
            for crew in [1, 3, 6] {
                dug_from_the_top(height, (6, 6), access, crew);
            }
        }
        dug_from_the_top(3, (8, 4), access, 3);
    }
}

/// `SCAN=from,to` looks further than the test does.
#[test]
#[ignore = "a search, run by hand"]
fn scan() {
    let range = std::env::var("SCAN").expect("SCAN=from,to");
    let (from, to) = range.split_once(',').expect("from,to");
    for seed in from.parse::<u64>().unwrap()..to.parse().unwrap() {
        if let Err(e) = rooms_of(seed) {
            println!("BAD {seed}: {e}");
        }
    }
}
