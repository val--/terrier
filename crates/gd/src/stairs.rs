//! The stairs tool: stairs from a cell so many levels up or down. One level is a ramp, more a spiral, dug as the stairwell of the
//! room tool (`Sim::check_room`). What it would order, how far they can go when they cannot go that far, and why.

use std::cmp::Reverse;

use terrier_sim::level::Level;
use terrier_sim::path::Reach;
use terrier_sim::{
    Access, Dir, OrderId, OrderKind, Place, Pos, RoomAccess, RoomError, RoomPlan, RoomWish, Sim,
    WELL_HEIGHTS,
};

use crate::tool::{
    Ramp, RampChoice, RampFit, default_rise, flight_order, flights, links, ramp_fit, wells,
};

/// The most levels one order's stairs go.
pub const MOST: i32 = WELL_HEIGHTS.1 - 1;

/// How far from the cell asked for stairs to the surface may start, in cells each way.
const NEAR: i32 = 12;

const SPIRAL: RoomWish = RoomWish {
    access: Some(Access::Spiral),
    at: None,
    up: 0,
    entry: None,
    more: [None; terrier_sim::MORE_WAYS],
};

/// Stairs laid out: `Stairs::lay`.
pub struct Stairs {
    pub cell: Pos,
    /// How many levels up, or down when under 0.
    pub levels: i32,
    /// Which of the places it can be (`tool::wells`, `ways`).
    pub turn: usize,
    /// The box they are in, from the floor of their lowest level to the top of their highest.
    pub low: Pos,
    pub high: Pos,
    /// What is ordered, or, when it cannot be that far, as far as can be.
    pub plan: Option<RoomPlan>,
    /// One level: the ramp's block and its order.
    pub ramp: Option<(Pos, OrderKind)>,
    /// When it cannot be: why, how many levels it could go, and the lowest and highest blocks of what stops it.
    pub stop: Option<(String, i32, Pos, Pos)>,
}

/// Stairs up to the open air, from `cell` or the nearest cell of its level they can go up from and that dwarves get to: from the middle of a room
/// there is no rock to carve them in. `ramps`: `ways` up from a cell.
pub fn to_surface(
    sim: &Sim,
    cell: Pos,
    mut ramps: impl FnMut(Pos) -> Vec<RampChoice>,
    ordered: Option<(OrderId, Pos)>,
    reaches: &[Reach],
) -> Option<Stairs> {
    let world = sim.world();
    let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
    let mut starts: Vec<Pos> = (-NEAR..=NEAR)
        .flat_map(|z| (-NEAR..=NEAR).map(move |x| cell.offset(x, 0, z)))
        .filter(|&p| {
            let open = |q: Pos| world.in_bounds(q) && !world.is_full(q);
            let beside = |f: &dyn Fn(Pos) -> bool| Dir::ALL.iter().any(|d| f(d.step(p, 0)));
            // By a wall, or in one: elsewhere they have nothing to go up in.
            world.in_bounds(p)
                && if open(p) {
                    walked(p) && beside(&|q| world.in_bounds(q) && world.is_full(q))
                } else {
                    p == cell && beside(&walked)
                }
        })
        .collect();
    starts.sort_by_key(|p| ((p.x - cell.x).abs() + (p.z - cell.z).abs(), p.z, p.x));
    starts.into_iter().find_map(|from| {
        let mut heights: Vec<i32> = (-2..=2)
            .flat_map(|z| (-2..=2).map(move |x| (from.x + x, from.z + z)))
            .filter_map(|(x, z)| Some(world.surface_level(x, z)? - from.y))
            .filter(|n| (1..=MOST).contains(n))
            .collect();
        heights.sort_unstable();
        heights.dedup();
        let ramps = ramps(from);
        heights.into_iter().find_map(|n| {
            let stairs = Stairs::lay(sim, from, n, 0, &ramps, ordered, reaches);
            let shut = stairs.plan.as_ref().is_none_or(|p| p.shut);
            let out = matches!(sim.place(stairs.arrival()?), Place::Outside(_));
            (out && !shut).then_some(stairs)
        })
    })
}

/// The ramps one level `ramp` from `cell` that the sim takes (`accepts`), the one proposed first (`default_rise`), the others after it in the order
/// `R` goes through.
pub fn ways(
    sim: &Sim,
    cell: Pos,
    ramp: Ramp,
    ramp_at: impl Fn(Pos) -> Option<Dir>,
    mut accepts: impl FnMut(Pos, OrderKind) -> bool,
) -> Vec<RampChoice> {
    let taken = || sim.world().is_air(cell) && sim.designated_blocks().any(|p| p == cell);
    if ramp == Ramp::Up && taken() {
        return Vec::new(); // some are ordered on it already
    }
    let mut found = flights(sim.world(), cell, ramp);
    found.retain(|&c| accepts(c.0, flight_order(sim.world(), ramp, c)));
    let Some(&(target, _)) = found.first() else {
        return found;
    };
    if found.iter().all(|c| c.0 == target) {
        let accepted: Vec<Dir> = found.iter().map(|c| c.1).collect();
        let dwarves: Vec<Pos> = sim.dwarves().iter().map(|d| d.pos).collect();
        let first = default_rise(ramp, target, &accepted, &dwarves, &ramp_at);
        let at = found.iter().position(|c| Some(c.1) == first).unwrap_or(0);
        found.rotate_left(at);
    } else {
        found.sort_by_key(|&(p, d)| Reverse(ramp_fit(p, d, &ramp_at)));
    }
    // One that goes on a staircase or widens a ramp, then one that links two floors.
    found.sort_by_key(|&(p, d)| {
        let fit = ramp_fit(p, d, &ramp_at).max(RampFit::Plain);
        (
            Reverse(fit),
            !links(sim.world(), (p, d)),
            sim.world().is_full(p),
        )
    });
    found
}

impl Stairs {
    /// Stairs from `cell`, `levels` up, or down when under 0, in the place `turn` or the next that takes them. `ramps`: `ways` that way;
    /// `ordered`: the spiral ordered, with its lowest block, they take the place of.
    pub fn lay(
        sim: &Sim,
        cell: Pos,
        levels: i32,
        turn: usize,
        ramps: &[RampChoice],
        ordered: Option<(OrderId, Pos)>,
        reaches: &[Reach],
    ) -> Stairs {
        let top = sim.world().size().y - 1;
        let up = levels > 0;
        // One at least, at the world's edge too, where it is refused.
        let most = if up { top - cell.y } else { cell.y }.clamp(1, MOST);
        let levels = levels.abs().clamp(1, most) * if up { 1 } else { -1 };
        if levels.abs() == 1 && ordered.is_none() {
            return Self::one(sim, cell, up, turn, ramps);
        }
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let mut places = wells(sim.world(), cell, up, walked);
        if let Some((_, low)) = ordered {
            let own = Pos::new(low.x, cell.y, low.z);
            places.retain(|&p| p != own);
            places.insert(0, own);
        }
        let many = places.len();
        let turn = turn % many.max(1);
        let ends = |place: Pos, n: i32| {
            let other = if up { n } else { -n };
            (
                place.offset(0, other.min(0), 0),
                place.offset(1, other.max(0), 1),
            )
        };
        let plan = |place: Pos, n: i32| -> Result<RoomPlan, RoomError> {
            let (low, high) = ends(place, n);
            match ordered {
                Some((id, _)) => sim.check_room_change(id, low, high, SPIRAL, reaches),
                None => sim.check_room_with(low, high, SPIRAL, reaches),
            }
        };
        let find = |n: i32| {
            (0..many)
                .map(|k| (turn + k) % many)
                .find_map(|i| Some((i, plan(places[i], n).ok()?)))
        };
        let laid = |turn: usize, plan: Option<RoomPlan>, stop| {
            let (low, high) = places
                .get(turn)
                .map_or((cell, cell), |&p| ends(p, levels.abs()));
            Stairs {
                cell,
                levels,
                turn,
                low,
                high,
                plan,
                ramp: None,
                stop,
            }
        };
        if let Some((i, plan)) = find(levels.abs()) {
            return laid(i, Some(plan), None);
        }
        let shorter = (2..levels.abs()).rev().find_map(|n| Some((n, find(n)?)));
        let (most, at, part) = match shorter {
            Some((n, (i, plan))) => (n, i, Some(plan)),
            None => (
                i32::from(!ramps.is_empty() && ordered.is_none()),
                turn,
                None,
            ),
        };
        let mut stairs = laid(at, part, None);
        let level = cell.y + (most + 1) * levels.signum();
        let block = |p: Pos| Pos::new(p.x, level, p.z);
        let (low, high) = (block(stairs.low), block(stairs.high));
        let without = ordered.map(|(id, _)| sim.without_room(id));
        let why = why_not(without.as_ref().unwrap_or(sim), low, high, up);
        stairs.stop = Some((why, most, low, high));
        stairs
    }

    fn one(sim: &Sim, cell: Pos, up: bool, turn: usize, ramps: &[RampChoice]) -> Stairs {
        let ramp = if up { Ramp::Up } else { Ramp::Down };
        let turn = turn % ramps.len().max(1);
        let there = ramps.get(turn).copied();
        let (target, rise) = there.unwrap_or_else(|| flights(sim.world(), cell, ramp)[0]);
        let kind = flight_order(sim.world(), ramp, (target, rise));
        let stop = there.is_none().then(|| {
            let world = sim.world();
            let shut_in = |p: Pos| !world.in_bounds(p) || world.is_full(p);
            if world.is_full(cell) && Dir::ALL.iter().all(|d| shut_in(d.step(cell, 0))) {
                let why = "solid ground, start from a floor or a wall beside one";
                return (why.into(), 0, target, target);
            }
            let why = (sim.check_order(target, kind).err())
                .map_or_else(|| "no rock to carve them in".into(), |e| e.to_string());
            (why, 0, target, target)
        });
        let access = RoomAccess {
            kind: Access::Stairs,
            foot: target,
            blocks: vec![target],
            rises: vec![rise],
            landings: Vec::new(),
        };
        let plan = there.map(|_| RoomPlan {
            steps: vec![(target, kind, 0)],
            access: Some(access),
            way_in: None,
            more: Vec::new(),
            // Nobody can get there yet.
            shut: sim.check_order(target, kind).is_err(),
        });
        Stairs {
            cell,
            levels: if up { 1 } else { -1 },
            turn,
            low: target,
            high: target.up(),
            plan,
            ramp: there.map(|_| (target, kind)),
            stop,
        }
    }

    /// The cell they lead to, `None` when they cannot be.
    pub fn arrival(&self) -> Option<Pos> {
        let access = self.plan.as_ref().filter(|_| self.stop.is_none())?;
        let access = access.access.as_ref()?;
        if self.levels > 0 {
            let over = || access.rises[0].step(access.foot, 1);
            return Some(access.landings.last().copied().unwrap_or_else(over));
        }
        let foot = || access.rises[0].opposite().step(access.foot, 0);
        Some(access.landings.first().copied().unwrap_or_else(foot))
    }

    /// "Down 8 levels: 12 → 4".
    pub fn name(&self) -> String {
        let n = self.levels.abs();
        format!(
            "{} {n} level{}: {} → {}",
            if self.levels > 0 { "Up" } else { "Down" },
            if n == 1 { "" } else { "s" },
            Level(self.cell.y),
            Level(self.cell.y + self.levels)
        )
    }

    /// "15 blocks to dig", or how far they could go, "6 at most here: the bottom of the world".
    pub fn takes(&self, sim: &Sim) -> String {
        if let Some((why, most, ..)) = &self.stop {
            return match most {
                0 => format!("not here: {why}"),
                n => format!("{n} at most here: {why}"),
            };
        }
        if self.ramp.is_some_and(|(_, kind)| kind.builds()) {
            return "1 stone to lay".into();
        }
        let n = match (self.ramp, &self.plan) {
            (Some((target, _)), _) => 1 + usize::from(sim.world().is_full(target.up())),
            (None, plan) => plan.as_ref().map_or(0, |p| p.steps.len()),
        };
        format!("{n} block{} to dig", if n == 1 { "" } else { "s" })
    }

    /// Orders them, in the place of the spiral `ordered`.
    pub fn order(&self, sim: &mut Sim, ordered: Option<OrderId>) -> Result<(), String> {
        if let Some((why, ..)) = &self.stop {
            return Err(why.clone());
        }
        match (self.ramp, ordered) {
            (Some((target, kind)), _) => {
                (sim.order(target, kind).map(|_| ())).map_err(|e| e.to_string())
            }
            (None, Some(id)) => (sim.change_room(id, self.low, self.high, SPIRAL))
                .map(|_| ())
                .map_err(|e| e.to_string()),
            (None, None) => (sim.order_room(self.low, self.high, SPIRAL))
                .map(|_| ())
                .map_err(|e| e.to_string()),
        }
    }
}

/// What stops stairs at the level of the blocks from `low` to `high`, the first they cannot go to.
fn why_not(sim: &Sim, low: Pos, high: Pos, up: bool) -> String {
    let world = sim.world();
    if low.y < 1 {
        return "the bottom of the world".into();
    }
    if low.y >= world.size().y {
        return "the top of the world".into();
    }
    let cells = [
        low,
        high,
        Pos::new(low.x, low.y, high.z),
        Pos::new(high.x, low.y, low.z),
    ];
    let ordered = |p: &Pos| sim.designated_blocks().any(|q| q == *p);
    if cells.iter().any(ordered) {
        return format!("another order at level {}", Level(low.y));
    }
    let refused = (cells.iter())
        .filter(|&&p| world.is_full(p))
        .find_map(|&p| {
            sim.check_order(p, OrderKind::Dig)
                .err()
                .filter(|e| e.refuses())
        });
    match refused {
        Some(why) => format!("{why}, at level {}", Level(low.y)),
        None if cells.iter().any(|&p| !world.is_full(p)) => {
            format!("open air at level {}", Level(low.y))
        }
        None if up => format!("no rock to stand on at level {}", Level(low.y)),
        None => format!("open air under level {}", Level(low.y)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{BlockKind, World};

    const TOP: i32 = 12;

    /// Rock up to level 12, where three dwarves are.
    fn colony() -> Sim {
        let mut w = World::new(Pos::new(20, 18, 20));
        for (x, y, z) in
            (0..20).flat_map(|x| (0..TOP).flat_map(move |y| (0..20).map(move |z| (x, y, z))))
        {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        Sim::with_world(
            3,
            w,
            &[
                Pos::new(4, TOP, 4),
                Pos::new(5, TOP, 4),
                Pos::new(4, TOP, 6),
            ],
        )
    }

    fn lay(sim: &Sim, cell: Pos, levels: i32, turn: usize) -> Stairs {
        let ramp = if levels > 0 { Ramp::Up } else { Ramp::Down };
        let accepts = |p, k| !sim.check_order(p, k).is_err_and(|e| e.refuses());
        let ramps = ways(sim, cell, ramp, |p| sim.world().ramp(p), accepts);
        Stairs::lay(sim, cell, levels, turn, &ramps, None, &sim.reaches())
    }

    #[test]
    fn they_go_as_far_down_as_told_and_are_dug() {
        let cell = Pos::new(10, TOP, 10);
        for levels in [-1, -2, -5, -8] {
            let mut sim = colony();
            let stairs = lay(&sim, cell, levels, 0);
            assert!(stairs.stop.is_none(), "{levels}: {}", stairs.takes(&sim));
            let to = stairs.arrival().unwrap();
            assert_eq!(to.y, TOP + levels);
            if levels < -1 {
                assert_eq!((stairs.low.y, stairs.high.y), (TOP + levels, TOP));
            }
            stairs.order(&mut sim, None).unwrap();
            for _ in 0..20_000 {
                if sim.tasks().is_empty() {
                    break;
                }
                sim.tick();
            }
            assert!(
                sim.tasks().is_empty(),
                "{levels}: {} left",
                sim.tasks().len()
            );
            let foot = if levels == -1 { stairs.low } else { to };
            assert!(
                sim.reaches().iter().any(|r| r.contains(foot)),
                "{levels}: walked"
            );
        }
    }

    #[test]
    fn too_far_they_say_how_far_and_what_stops_them() {
        let sim = colony();
        let cell = Pos::new(10, TOP, 10);
        let stairs = lay(&sim, cell, -12, 0);
        assert_eq!(stairs.name(), "Down 12 levels: 12 → 0");
        assert_eq!(
            stairs.takes(&sim),
            "11 at most here: the bottom of the world"
        );
        assert_eq!(stairs.stop.as_ref().unwrap().2.y, 0);
        assert!(stairs.plan.is_some() && stairs.arrival().is_none());
        assert_eq!(lay(&sim, cell, -30, 0).levels, -12, "not under the world");
        let up = lay(&sim, cell, 3, 0);
        assert_eq!(up.takes(&sim), "not here: open air at level 13");
    }

    #[test]
    fn a_turn_puts_them_elsewhere_round_their_cell() {
        let sim = colony();
        let cell = Pos::new(10, TOP, 10);
        for levels in [-1, -4] {
            let seen: std::collections::BTreeSet<_> = (0..4)
                .map(|turn| {
                    let s = lay(&sim, cell, levels, turn);
                    assert_eq!(s.turn, turn);
                    (s.low, s.arrival().unwrap())
                })
                .collect();
            assert_eq!(seen.len(), 4, "{levels}");
        }
    }

    #[test]
    fn they_go_up_from_a_wall_or_from_the_floor_before_it() {
        let mut w = World::new(Pos::new(20, 18, 20));
        for (x, y, z) in
            (0..20).flat_map(|x| (0..TOP).flat_map(move |y| (0..20).map(move |z| (x, y, z))))
        {
            if !((3..8).contains(&x) && (3..8).contains(&z) && y == 4) {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
        let sim = Sim::with_world(3, w, &[Pos::new(5, 4, 5)]);
        for cell in [Pos::new(8, 4, 5), Pos::new(7, 4, 5)] {
            for levels in [1, 3, 8] {
                let s = lay(&sim, cell, levels, 0);
                assert!(s.stop.is_none(), "{cell:?} {levels}: {}", s.takes(&sim));
                assert_eq!(s.arrival().unwrap().y, 4 + levels);
                assert!(s.low.x >= 8, "in the rock: {:?}", s.low);
            }
            assert_eq!(lay(&sim, cell, 9, 0).stop.unwrap().1, 8);
        }
    }

    /// At the bottom of the world, and at its top, they still go one level, and are refused.
    #[test]
    fn at_the_edge_of_the_world_they_are_refused() {
        let sim = colony();
        for (cell, levels) in [(Pos::new(10, 0, 10), -9), (Pos::new(10, 17, 10), 9)] {
            let stairs = lay(&sim, cell, levels, 0);
            assert_eq!(stairs.levels, levels.signum());
            assert!(stairs.stop.is_some());
        }
    }

    /// From anywhere in a room under ground: the middle of its floor, where nothing can go up, its walls and its corners.
    #[test]
    fn they_are_led_up_to_the_surface_from_anywhere() {
        let mut w = colony().world().clone();
        for (x, y, z) in
            (3..13).flat_map(|x| (6..8).flat_map(move |y| (3..13).map(move |z| (x, y, z))))
        {
            w.set(Pos::new(x, y, z), BlockKind::Air);
        }
        let sim = Sim::with_world(3, w, &[Pos::new(8, 6, 8)]);
        for cell in [(8, 8), (3, 3), (12, 7), (13, 7), (2, 5)] {
            let cell = Pos::new(cell.0, 6, cell.1);
            let reaches = sim.reaches();
            let ramps = |p| {
                let accepts = |p, k| !sim.check_order(p, k).is_err_and(|e| e.refuses());
                ways(&sim, p, Ramp::Up, |p| sim.world().ramp(p), accepts)
            };
            let stairs = to_surface(&sim, cell, ramps, None, &reaches).expect("a way up");
            assert_eq!(stairs.arrival().unwrap().y, TOP, "{cell:?}");
            let mut sim = Sim::with_world(3, sim.world().clone(), &[Pos::new(8, 6, 8)]);
            sim.set_needs(false);
            let out = stairs.arrival().unwrap();
            stairs.order(&mut sim, None).unwrap();
            for _ in 0..20_000 {
                if sim.tasks().is_empty() {
                    break;
                }
                sim.tick();
            }
            assert!(
                sim.reaches().iter().any(|r| r.contains(out)),
                "{cell:?}: he gets out"
            );
        }
        // In the rock, they say where to start.
        let takes = lay(&sim, Pos::new(8, 2, 8), 1, 0).takes(&sim);
        assert!(takes.contains("start from a floor"), "{takes}");
        // Rock with nobody beside it, and a floor nobody is on.
        let far = to_surface(
            &sim,
            Pos::new(8, 2, 8),
            |_| Vec::new(),
            None,
            &sim.reaches(),
        );
        assert!(far.is_none());
    }

    /// Whatever is dug of them already, they can be taken again, and go further; all of them is dug then.
    #[test]
    fn begun_they_can_still_be_changed() {
        let cell = Pos::new(10, TOP, 10);
        for ticks in [0, 100, 200, 400] {
            let mut sim = colony();
            sim.set_needs(false);
            lay(&sim, cell, -4, 0).order(&mut sim, None).unwrap();
            for _ in 0..ticks {
                sim.tick();
            }
            let work = sim.rooms_ordered(&sim.reaches()).remove(0);
            let own = Some((work.id, work.low));
            let again = |levels| Stairs::lay(&sim, cell, levels, 0, &[], own, &sim.reaches());
            let same = again(-4);
            assert!(same.stop.is_none(), "{ticks}: {}", same.takes(&sim));
            let longer = again(-6);
            assert!(longer.stop.is_none(), "{ticks}: {}", longer.takes(&sim));
            let end = longer.arrival().unwrap();
            longer.order(&mut sim, Some(work.id)).unwrap();
            for _ in 0..20_000 {
                if sim.tasks().is_empty() {
                    break;
                }
                sim.tick();
            }
            assert!(sim.tasks().is_empty(), "{ticks}: not dug");
            assert!(sim.reaches().iter().any(|r| r.contains(end)), "{ticks}");
        }
    }

    /// One level in a pit nobody can climb out of or into: it can be ordered, and says it has no way in.
    #[test]
    fn a_ramp_nobody_gets_to_says_so() {
        let mut sim = colony();
        let mut w = sim.world().clone();
        for (x, y, z) in
            (12..16).flat_map(|x| (8..TOP).flat_map(move |y| (12..16).map(move |z| (x, y, z))))
        {
            w.set(Pos::new(x, y, z), BlockKind::Air);
        }
        sim = Sim::with_world(3, w, &[Pos::new(4, TOP, 4)]);
        let stairs = lay(&sim, Pos::new(13, 8, 13), -1, 0);
        assert!(stairs.stop.is_none(), "{}", stairs.takes(&sim));
        assert!(stairs.plan.unwrap().shut);
        let near = lay(&sim, Pos::new(6, TOP, 8), -1, 0);
        assert!(!near.plan.unwrap().shut);
    }

    /// Two floors a level apart: from the foot of the step up it, and from its top down it, the one ramp that links them comes first.
    #[test]
    fn a_step_between_two_floors_is_proposed_first() {
        let mut w = colony().world().clone();
        for (x, z) in (8..20).flat_map(|x| (0..20).map(move |z| (x, z))) {
            w.set(Pos::new(x, TOP - 1, z), BlockKind::Air);
        }
        let sim = Sim::with_world(3, w, &[Pos::new(4, TOP, 4), Pos::new(12, TOP - 1, 9)]);
        let step = Pos::new(7, TOP - 1, 9);
        let (foot, head) = (Pos::new(8, TOP - 1, 9), Pos::new(7, TOP, 9));
        // At its foot, laid on the cell pointed at; then carved in the step.
        for (cell, levels, turn, at, kind) in [
            (foot, 1, 0, foot, OrderKind::Build(Dir::MinusX)),
            (foot, 1, 1, step, OrderKind::RampUp(Dir::MinusX)),
            (head, -1, 0, step, OrderKind::RampDown(Dir::MinusX)),
        ] {
            let stairs = lay(&sim, cell, levels, turn);
            assert_eq!(stairs.ramp, Some((at, kind)));
        }
        // Laid with a stone the colony has, someone gets up it.
        let mut sim = sim;
        sim.set_needs(false);
        for x in [14, 15, 16] {
            sim.order(Pos::new(x, TOP - 2, 9), OrderKind::Dig).unwrap();
        }
        let stairs = lay(&sim, foot, 1, 0);
        assert_eq!(stairs.arrival(), Some(head));
        stairs.order(&mut sim, None).unwrap();
        for _ in 0..20_000 {
            if sim.tasks().is_empty() {
                break;
            }
            sim.tick();
        }
        assert!(sim.tasks().is_empty(), "not laid");
        assert_eq!(sim.world().ramp(foot), Some(Dir::MinusX));
        assert!(
            (sim.reaches().iter())
                .any(|r| r.contains(head) && r.contains(Pos::new(12, TOP - 1, 9)))
        );
    }

    /// A flight dug up to a cell with rock all round it, a level under the ground: from there the stairs go on, laid on that cell, not in a wall beside
    /// it.
    #[test]
    fn at_the_head_of_a_flight_they_go_on_up_from_the_cell_pointed_at() {
        let mut w = colony().world().clone();
        let head = Pos::new(10, TOP - 1, 10);
        // A tunnel two levels down, a flight up from it, and the cell it comes out in.
        for x in 4..10 {
            w.set(Pos::new(x, TOP - 2, 10), BlockKind::Air);
        }
        for x in 8..=10 {
            w.set(Pos::new(x, TOP - 1, 10), BlockKind::Air);
        }
        let below = Pos::new(9, TOP - 2, 10);
        w.set_block(below, terrier_sim::Block::step(BlockKind::Rock, Dir::PlusX));
        let mut sim = Sim::with_world(3, w, &[Pos::new(5, TOP - 2, 10)]);
        sim.set_needs(false);
        let stairs = lay(&sim, head, 1, 0);
        assert_eq!(stairs.ramp, Some((head, OrderKind::Build(Dir::PlusX))));
        let out = Pos::new(11, TOP, 10);
        assert_eq!(stairs.arrival(), Some(out));
        // Someone in the tunnel lays it, and gets out by it.
        sim.order(Pos::new(4, TOP - 3, 10), OrderKind::Dig).unwrap();
        stairs.order(&mut sim, None).unwrap();
        for _ in 0..20_000 {
            if sim.tasks().is_empty() {
                break;
            }
            sim.tick();
        }
        assert!(sim.tasks().is_empty(), "not laid");
        assert_eq!(sim.world().ramp(head), Some(Dir::PlusX));
        assert!((sim.reaches().iter()).any(|r| r.contains(below) && r.contains(out)));
    }
}
