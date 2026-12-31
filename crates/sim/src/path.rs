//! Movement on the block grid: which moves a dwarf can make from a cell, what kind each is and
//! how long it takes at each pace (`MoveKind::ticks`), what it costs the path search
//! (`MoveKind::cost`), and A* over those costs.
//! Four horizontal directions; a move changes the level by at most one.
//!
//! - Walk: between two cells whose surfaces meet at the same height (flat floor, or across a
//!   ramp from side to side).
//! - Ramp up / ramp down: the same, where one end is a ramp: onto a ramp from its low side, off
//!   it at its high side onto the floor (or the next ramp) one level up, and back.
//! - Climb up / climb down: between two flat floors one level apart with no ramp, slower. Up needs
//!   air over the start cell, down needs air over the cell below. Two levels or more: no move.
//! - Ladder up / ladder down: in place, from a ladder block to the cell right above it (the
//!   next ladder block, or the open top of the ladder), and back.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use serde::{Deserialize, Serialize};

use crate::world::{Dir, Pos, Wind, World, grid_cell, grid_index, grid_volume};

/// Ticks to walk from one cell to the next on the flat: 1.25 blocks per second, a dwarf's amble.
/// The 3D view plays the walk clip at the rate whose stride matches the step's speed.
pub const STEP_TICKS: u32 = 8;
/// The same, hurrying (`Pace::Hurry`): 2 blocks per second.
pub const FAST_STEP_TICKS: u32 = 5;
/// One level up or down a ladder, at any pace: as long as a ramp uphill, both ways.
pub const LADDER_STEP_TICKS: u32 = RAMP_UP_TICKS;
/// Onto a ramp from its foot or off its top (half a block of rise each), at any pace: uphill
/// slower than the amble, downhill as fast as a hurry, so both read at a glance.
pub const RAMP_UP_TICKS: u32 = 12;
pub const RAMP_DOWN_TICKS: u32 = FAST_STEP_TICKS;
/// A ramp down at `Pace::Plain`, as before there were two paces.
pub const PLAIN_RAMP_DOWN_TICKS: u32 = 6;
/// A one-block climb: reach, pull up, knee on the edge, stand (2 s), and the hop down (1.2 s).
pub const CLIMB_UP_TICKS: u32 = 20;
pub const CLIMB_DOWN_TICKS: u32 = 12;
/// What a whole-block climb or drop costs the path search on top of its duration: sixteen
/// flat steps. A dwarf walks round one, by flat ground or a ramp, when that is at most about
/// sixteen cells longer, and climbs when the way round is a long one or there is none
/// (`MoveKind::cost`).
pub const CLIMB_PENALTY: u32 = 16 * STEP_TICKS;
/// What walking through a cell where food lies costs the path search on top of the move: six flat
/// steps. A dwarf walks round a crate, and through it when the way round is longer than that or
/// there is none (`Sim::through_food`).
pub const FOOD_PENALTY: u32 = 6 * STEP_TICKS;
/// The same for a cell where a dwarf sleeps: twelve flat steps. He is stepped over only where there is no such way round.
pub const SLEEPER_PENALTY: u32 = 12 * STEP_TICKS;

/// What going into or out of the open cell over a ladder's top costs on top of the move, but by the side of the ladder's
/// wall (`over_hole`): eight flat steps. A dwarf walks round the hole to that side, where he turns his back to it and
/// steps down facing the rungs, and crosses it or steps down from another side when there is no way round.
const HOLE_PENALTY: u32 = 8 * STEP_TICKS;

/// How fast a dwarf takes a step, chosen as it starts (`Sim` decides it from why he walks and
/// how he is). Only a flat step depends on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pace {
    /// The amble: `STEP_TICKS` on the flat.
    #[default]
    Walk,
    /// Hurrying to work or to a meal: `FAST_STEP_TICKS` on the flat.
    Hurry,
    /// One pace for every walk, as before there were two: the amble, and a ramp down in
    /// `PLAIN_RAMP_DOWN_TICKS`. Only behind a test switch (`Sim::set_fast_walk`); the path search
    /// counts every move at it.
    Plain,
}

impl Pace {
    /// Written in a save only when hurrying: a step saved before there were two paces reads as
    /// a walk, and `Plain`, a test switch's, is not saved (a loaded game walks at two paces).
    pub(crate) fn unsaved(&self) -> bool {
        *self != Pace::Hurry
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MoveKind {
    Walk,
    RampUp,
    RampDown,
    ClimbUp,
    ClimbDown,
    /// One level up or down a ladder (saved under the names the first lot gave them).
    #[serde(rename = "StairUp")]
    LadderUp,
    #[serde(rename = "StairDown")]
    LadderDown,
}

impl MoveKind {
    pub const ALL: [MoveKind; 7] = [
        MoveKind::Walk,
        MoveKind::RampUp,
        MoveKind::RampDown,
        MoveKind::ClimbUp,
        MoveKind::ClimbDown,
        MoveKind::LadderUp,
        MoveKind::LadderDown,
    ];

    /// Duration in ticks at `pace`.
    pub const fn ticks(self, pace: Pace) -> u32 {
        match (self, pace) {
            (MoveKind::Walk, Pace::Hurry) => FAST_STEP_TICKS,
            (MoveKind::Walk, Pace::Walk | Pace::Plain) => STEP_TICKS,
            (MoveKind::RampUp, _) => RAMP_UP_TICKS,
            (MoveKind::RampDown, Pace::Plain) => PLAIN_RAMP_DOWN_TICKS,
            (MoveKind::RampDown, Pace::Walk | Pace::Hurry) => RAMP_DOWN_TICKS,
            (MoveKind::ClimbUp, _) => CLIMB_UP_TICKS,
            (MoveKind::ClimbDown, _) => CLIMB_DOWN_TICKS,
            (MoveKind::LadderUp | MoveKind::LadderDown, _) => LADDER_STEP_TICKS,
        }
    }

    /// Duration at `Pace::Plain`: what the path search counted before `cost` (see
    /// `Sim::set_route_preference`).
    pub const fn plain_ticks(self) -> u32 {
        self.ticks(Pace::Plain)
    }

    pub const fn is_climb(self) -> bool {
        matches!(self, MoveKind::ClimbUp | MoveKind::ClimbDown)
    }

    /// One level up or down a ladder.
    pub const fn is_ladder(self) -> bool {
        matches!(self, MoveKind::LadderUp | MoveKind::LadderDown)
    }

    /// What the move costs the path search, for every walk (work and free time): its duration
    /// at `Pace::Plain`, plus `CLIMB_PENALTY` for a whole-block climb or drop. So a dwarf takes
    /// flat ground first, then a ramp (slower uphill than the flat), then a climb. The same at
    /// every pace: a hurried dwarf takes the route he would amble, and the faster ramp down
    /// draws nobody off the flat.
    pub const fn cost(self) -> u32 {
        self.plain_ticks() + if self.is_climb() { CLIMB_PENALTY } else { 0 }
    }
}

/// The surface of a standable cell along one of its four sides.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// Level along the whole side, at this height.
    Level(i32),
    /// The side of a ramp (rising towards the direction), on the level of its cell.
    Slope(Dir, i32),
}

fn edge(world: &World, p: Pos, side: Dir) -> Edge {
    match world.ramp(p) {
        None => Edge::Level(p.y),
        Some(d) if d == side => Edge::Level(p.y + 1),
        Some(d) if d == side.opposite() => Edge::Level(p.y),
        Some(d) => Edge::Slope(d, p.y),
    }
}

/// Surface height at the cell centre, in half blocks.
fn centre_height2(world: &World, p: Pos) -> i32 {
    2 * p.y + i32::from(world.ramp(p).is_some())
}

/// The move between `p` and `q`, one of them a quarter of a spiral staircase: on to its next one, or off it to the ground.
fn wind_kind(world: &World, p: Pos, q: Pos, side: Dir) -> Option<MoveKind> {
    let ground = |w: Wind, from: Pos, side: Dir, to: Pos| {
        world.ramp(to).is_none() && w.opens(side, to.y - from.y)
    };
    let up = match (world.wind(p), world.wind(q)) {
        (Some(a), Some(b)) if a.next(p) == (q, b) => true,
        (Some(a), Some(b)) if b.next(q) == (p, a) => false,
        (Some(a), None) if ground(a, p, side, q) => a.high,
        (None, Some(b)) if ground(b, q, side.opposite(), p) => !b.high,
        _ => return None,
    };
    Some(if up {
        MoveKind::RampUp
    } else {
        MoveKind::RampDown
    })
}

/// What kind of move goes from standable `p` to standable `q` next to it, if any.
fn move_kind(world: &World, p: Pos, q: Pos, side: Dir) -> Option<MoveKind> {
    if world.wind(p).is_some() || world.wind(q).is_some() {
        return wind_kind(world, p, q, side);
    }
    match (edge(world, p, side), edge(world, q, side.opposite())) {
        (Edge::Level(a), Edge::Level(b)) if a == b => {
            let (hp, hq) = (centre_height2(world, p), centre_height2(world, q));
            Some(if hq > hp {
                MoveKind::RampUp
            } else if hq < hp {
                MoveKind::RampDown
            } else {
                MoveKind::Walk
            })
        }
        (Edge::Slope(d1, y1), Edge::Slope(d2, y2)) if d1 == d2 && y1 == y2 => Some(MoveKind::Walk),
        // Off the side of a flight of stairs, half a block down or up, and onto it.
        (Edge::Slope(_, y), Edge::Level(b)) if world.is_step(p) && world.ramp(q).is_none() => {
            if b == y {
                Some(MoveKind::RampDown)
            } else {
                (b == y + 1).then_some(MoveKind::RampUp)
            }
        }
        (Edge::Level(a), Edge::Slope(_, y)) if world.is_step(q) && world.ramp(p).is_none() => {
            if a == y {
                Some(MoveKind::RampUp)
            } else {
                (a == y + 1).then_some(MoveKind::RampDown)
            }
        }
        (Edge::Level(_), Edge::Level(_)) if world.is_floor(p) && world.is_floor(q) => {
            if q.y == p.y + 1 && world.is_air(p.up()) {
                Some(MoveKind::ClimbUp)
            } else if q.y == p.y - 1 && world.is_air(q.up()) {
                Some(MoveKind::ClimbDown)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Moves from `p` and their kinds, in a fixed order (keeps paths deterministic): the horizontal
/// ones, then up and down a ladder. `p` is taken to be standable.
pub fn moves(world: &World, p: Pos) -> impl Iterator<Item = (Pos, MoveKind)> + '_ {
    let horizontal = Dir::ALL.into_iter().flat_map(move |side| {
        [0, 1, -1].into_iter().filter_map(move |dy| {
            let q = side.step(p, dy);
            if !world.is_standable(q) {
                return None;
            }
            move_kind(world, p, q, side).map(|kind| (q, kind))
        })
    });
    let up =
        (world.is_ladder(p) && world.is_standable(p.up())).then_some((p.up(), MoveKind::LadderUp));
    let down = (world.is_ladder(p.down()) && world.is_standable(p.down()))
        .then_some((p.down(), MoveKind::LadderDown));
    horizontal.chain(up).chain(down)
}

/// The cell from which one steps down the ladder whose top is right under the open cell `p`, facing the rungs: on
/// the side of the ladder's wall; `None` when `p` is no such cell, or nobody can stand there.
pub fn ladder_mouth(world: &World, p: Pos) -> Option<Pos> {
    if world.is_ladder(p) {
        return None;
    }
    let side = world.ladder_wall(p.down())?.step(p, 0);
    (world.is_standable(p) && world.is_standable(side)).then_some(side)
}

/// `HOLE_PENALTY` for a move from `p` to `q` that crosses the edge of a ladder's hole elsewhere than by its mouth
/// (`ladder_mouth`), else 0.
pub(crate) fn over_hole(world: &World, p: Pos, q: Pos) -> u32 {
    let astray = |hole: Pos, other: Pos| {
        !world.is_ladder(hole)
            && world.is_ladder(hole.down())
            && other != hole.down()
            && ladder_mouth(world, hole) != Some(other)
    };
    if astray(p, q) || astray(q, p) {
        HOLE_PENALTY
    } else {
        0
    }
}

/// The kind of the move from `p` to `q`, if it is one of `moves(world, p)`.
pub fn move_between(world: &World, p: Pos, q: Pos) -> Option<MoveKind> {
    moves(world, p).find(|m| m.0 == q).map(|m| m.1)
}

/// Feet position in world units `t` (0 to 1) of the way through a move: the horizontal position
/// goes straight from cell centre to cell centre; the height follows the walking surface under
/// it (floors and ramp slopes), except on a climb or a ladder, where it goes straight from floor
/// to floor (the 3D view puts the climb clip's own path there), and over the side of a flight of stairs.
pub fn feet_position(world: &World, from: Pos, to: Pos, kind: MoveKind, t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    if let Some(turned) = round_the_post(world, from, to, t) {
        return turned;
    }
    let x = from.x as f32 + 0.5 + (to.x - from.x) as f32 * t;
    let z = from.z as f32 + 0.5 + (to.z - from.z) as f32 * t;
    let aside = |step: Pos| {
        let along = |d: Dir| (to.x - from.x) * d.delta().0 + (to.z - from.z) * d.delta().1;
        world.is_step(step) && world.ramp(step).is_some_and(|d| along(d) == 0)
    };
    let y = if kind.is_climb()
        || kind.is_ladder()
        || (kind != MoveKind::Walk && (aside(from) || aside(to)))
        || world.wind(from).is_some()
        || world.wind(to).is_some()
    {
        let a = standing_height(world, from);
        a + (standing_height(world, to) - a) * t
    } else {
        let cell = if t < 0.5 { from } else { to };
        world.feet_height(cell, x - cell.x as f32, z - cell.z as f32)
    };
    [x, y, z]
}

/// `feet_position` from one quarter of a spiral staircase to the next: round its post.
fn round_the_post(world: &World, from: Pos, to: Pos, t: f32) -> Option<[f32; 3]> {
    let (wind, other) = (world.wind(from)?, world.wind(to)?);
    let turn = if wind.next(from) == (to, other) {
        0.5 + t
    } else {
        0.5 - t
    };
    let (px, pz) = wind.post();
    let post = [
        from.x as f32 + 0.5 + 0.5 * px as f32,
        from.z as f32 + 0.5 + 0.5 * pz as f32,
    ];
    let (sin, cos) = (turn * std::f32::consts::FRAC_PI_2).sin_cos();
    let ((ax, az), (bx, bz)) = (wind.way.opposite().delta(), wind.enters().delta());
    let out = std::f32::consts::FRAC_1_SQRT_2;
    Some([
        post[0] + out * (cos * ax as f32 + sin * bx as f32),
        from.y as f32 + wind.rise(turn),
        post[1] + out * (cos * az as f32 + sin * bz as f32),
    ])
}

/// Feet position of someone standing in `cell`: its centre, on the slope if it is a ramp.
pub fn standing_position(world: &World, cell: Pos) -> [f32; 3] {
    [
        cell.x as f32 + 0.5,
        standing_height(world, cell),
        cell.z as f32 + 0.5,
    ]
}

fn standing_height(world: &World, cell: Pos) -> f32 {
    world.feet_height(cell, 0.5, 0.5)
}

/// Cheapest path (by `MoveKind::cost`) from `start` to any of `goals`, excluding `start`.
/// `Some(vec![])` if already there.
pub fn find_path(world: &World, start: Pos, goals: &[Pos]) -> Option<Vec<Pos>> {
    PathSearch::default().find(world, start, goals)
}

/// `find_path`'s per-cell arrays, kept from one search to the next (an assignment pass plans many
/// paths): a search then pays for the cells it visits, not for the size of the world. A cell's
/// entries hold for the search whose `round` it carries.
#[derive(Clone, Debug, Default)]
pub struct PathSearch {
    round: u32,
    rounds: Vec<u32>,
    cost: Vec<u32>,
    came_from: Vec<u32>,
}

impl PathSearch {
    /// `find_path`, on these arrays.
    pub fn find(&mut self, world: &World, start: Pos, goals: &[Pos]) -> Option<Vec<Pos>> {
        self.find_by(world, start, goals, MoveKind::cost)
    }

    /// `find`, with each move costing `cost` (`MoveKind::plain_ticks` gives the routes chosen
    /// before `MoveKind::cost`; see `Sim::set_route_preference`).
    pub fn find_by(
        &mut self,
        world: &World,
        start: Pos,
        goals: &[Pos],
        cost: fn(MoveKind) -> u32,
    ) -> Option<Vec<Pos>> {
        let goals: Vec<(Pos, u32)> = goals.iter().map(|&g| (g, 0)).collect();
        self.find_best(world, start, &goals, cost, |_| 0)
    }

    /// `find_by`, to the goal whose way costs the least with what ending there costs added (each
    /// goal's own), and `through` a cell on the way what it adds to the move into it (not into a
    /// goal: what ending there costs says it all).
    pub fn find_best(
        &mut self,
        world: &World,
        start: Pos,
        goals: &[(Pos, u32)],
        cost: fn(MoveKind) -> u32,
        through: impl Fn(Pos) -> u32,
    ) -> Option<Vec<Pos>> {
        if goals.is_empty() || !world.in_bounds(start) {
            return None;
        }
        if goals.contains(&(start, 0)) {
            return Some(Vec::new());
        }
        let size = world.size();
        let index = |p: Pos| grid_index(size, p);
        let volume = grid_volume(size);
        if self.rounds.len() != volume || self.round == u32::MAX {
            *self = Self {
                round: 0,
                rounds: vec![0; volume],
                cost: vec![0; volume],
                came_from: vec![0; volume],
            };
        }
        self.round += 1;
        let round = self.round;
        let cheapest = MoveKind::ALL
            .map(cost)
            .into_iter()
            .min()
            .expect("seven kinds");
        let goals = Goals::new(goals);
        let heuristic = |p: Pos| goals.least_left(p, cheapest);
        let cost_to = |s: &Self, i: usize| {
            if s.rounds[i] == round {
                s.cost[i]
            } else {
                u32::MAX
            }
        };
        let set = |s: &mut Self, i: usize, cost: u32, from: u32| {
            s.rounds[i] = round;
            s.cost[i] = cost;
            s.came_from[i] = from;
        };

        let mut open = BinaryHeap::new();
        set(self, index(start), 0, u32::MAX);
        open.push(Reverse((
            heuristic(start),
            0u32,
            index(start) as u32,
            start,
            false,
        )));

        while let Some(Reverse((_, g, _, p, ends))) = open.pop() {
            if g > cost_to(self, index(p)) {
                continue;
            }
            // Ending at a goal that costs something is one more step: other ways may be cheaper.
            let end = goals.end_at(p);
            if let (Some(end @ 1..), false) = (end, ends) {
                open.push(Reverse((g + end, g, index(p) as u32, p, true)));
            }
            if ends || end == Some(0) {
                if p == start {
                    return Some(Vec::new());
                }
                let mut path = vec![p];
                let mut i = index(p);
                while self.came_from[i] != u32::MAX && self.came_from[i] as usize != index(start) {
                    i = self.came_from[i] as usize;
                    path.push(grid_cell(size, i));
                }
                path.reverse();
                return Some(path);
            }
            for (n, kind) in moves(world, p) {
                let ni = index(n);
                let mut ng = g + cost(kind) + over_hole(world, p, n);
                if ng >= cost_to(self, ni) {
                    continue;
                }
                let added = through(n);
                if added > 0 && goals.end_at(n).is_none() {
                    ng += added;
                }
                if ng < cost_to(self, ni) {
                    set(self, ni, ng, index(p) as u32);
                    open.push(Reverse((ng + heuristic(n), ng, ni as u32, n, false)));
                }
            }
        }
        None
    }
}

/// The goals of a search, each with what ending there costs. Many (a tired dwarf weighs every cell he could lie in, up to
/// some 1 800) are laid out by level and cost, so that a cell looks at a few tables, not at each goal.
enum Goals<'a> {
    Few(&'a [(Pos, u32)]),
    Many {
        ends: BTreeMap<Pos, u32>,
        layers: Vec<Layer>,
    },
}

/// The goals of one level that cost the same: how far (x and z) the nearest is from each cell of the box round them.
struct Layer {
    y: i32,
    end: u32,
    low: (i32, i32),
    high: (i32, i32),
    away: Vec<i32>,
}

impl<'a> Goals<'a> {
    /// The most that are looked at one by one: laying a table out costs its whole box.
    const FEW: usize = 32;

    fn new(goals: &'a [(Pos, u32)]) -> Self {
        if goals.len() <= Self::FEW {
            return Self::Few(goals);
        }
        let mut ends = BTreeMap::new();
        let mut alike: BTreeMap<(i32, u32), Vec<Pos>> = BTreeMap::new();
        for &(p, end) in goals {
            ends.entry(p).or_insert(end);
            alike.entry((p.y, end)).or_default().push(p);
        }
        let layers = (alike.into_iter())
            .map(|((y, end), cells)| Layer::new(y, end, &cells))
            .collect();
        Self::Many { ends, layers }
    }

    /// What ending in `p` costs, if it is a goal.
    fn end_at(&self, p: Pos) -> Option<u32> {
        match self {
            Self::Few(goals) => goals.iter().find(|goal| goal.0 == p).map(|goal| goal.1),
            Self::Many { ends, .. } => ends.get(&p).copied(),
        }
    }

    /// No way from `p` to a goal costs less, ending there included. Each move changes x + z by at most one and y by at
    /// most one, and costs at least `cheapest`.
    fn least_left(&self, p: Pos, cheapest: u32) -> u32 {
        let least =
            |across: i32, y: i32, end: u32| across.max((y - p.y).abs()) as u32 * cheapest + end;
        match self {
            Self::Few(goals) => (goals.iter())
                .map(|&(g, end)| least((g.x - p.x).abs() + (g.z - p.z).abs(), g.y, end))
                .min(),
            Self::Many { layers, .. } => (layers.iter())
                .map(|l| least(l.across(p), l.y, l.end))
                .min(),
        }
        .expect("a search has a goal")
    }
}

impl Layer {
    fn new(y: i32, end: u32, cells: &[Pos]) -> Self {
        let (mut low, mut high) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
        for c in cells {
            low = (low.0.min(c.x), low.1.min(c.z));
            high = (high.0.max(c.x), high.1.max(c.z));
        }
        let wide = (high.0 - low.0 + 1) as usize;
        let mut away = vec![i32::MAX / 2; wide * (high.1 - low.1 + 1) as usize];
        for c in cells {
            away[(c.z - low.1) as usize * wide + (c.x - low.0) as usize] = 0;
        }
        // One way then the other: from the cells before, then from those after.
        for i in 0..away.len() {
            if i % wide > 0 {
                away[i] = away[i].min(away[i - 1] + 1);
            }
            if i >= wide {
                away[i] = away[i].min(away[i - wide] + 1);
            }
        }
        for i in (0..away.len()).rev() {
            if i % wide + 1 < wide {
                away[i] = away[i].min(away[i + 1] + 1);
            }
            if i + wide < away.len() {
                away[i] = away[i].min(away[i + wide] + 1);
            }
        }
        Self {
            y,
            end,
            low,
            high,
            away,
        }
    }

    /// How far across `p` is from the nearest of these goals: every way to one from outside their box can go by the box's
    /// nearest cell.
    fn across(&self, p: Pos) -> i32 {
        let x = p.x.clamp(self.low.0, self.high.0);
        let z = p.z.clamp(self.low.1, self.high.1);
        let wide = (self.high.0 - self.low.0 + 1) as usize;
        let i = (z - self.low.1) as usize * wide + (x - self.low.0) as usize;
        (p.x - x).abs() + (p.z - z).abs() + self.away[i]
    }
}

/// Every cell reachable from any of `starts` (the starts included), found with one flood fill.
/// Answers many "can a dwarf get there" questions about one world state at once.
#[derive(Clone, Debug)]
pub struct Reach {
    size: Pos,
    cells: Vec<bool>,
    count: usize,
}

impl Reach {
    pub fn new(world: &World, starts: &[Pos]) -> Self {
        let size = world.size();
        let index = |p: Pos| grid_index(size, p);
        let mut cells = vec![false; grid_volume(size)];
        let mut stack: Vec<Pos> = starts
            .iter()
            .copied()
            .filter(|&p| world.in_bounds(p))
            .collect();
        let mut count = 0;
        for &p in &stack {
            count += usize::from(!cells[index(p)]);
            cells[index(p)] = true;
        }
        while let Some(p) = stack.pop() {
            for (n, _) in moves(world, p) {
                if !cells[index(n)] {
                    cells[index(n)] = true;
                    count += 1;
                    stack.push(n);
                }
            }
        }
        Self { size, cells, count }
    }

    /// Number of cells reached.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Never true: the starts are reached (`new` is given at least one in the world).
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Every cell reached.
    pub fn cells(&self) -> impl Iterator<Item = Pos> + '_ {
        self.cells
            .iter()
            .enumerate()
            .filter(|&(_, &reached)| reached)
            .map(|(i, _)| grid_cell(self.size, i))
    }

    pub fn contains(&self, p: Pos) -> bool {
        p.is_within(self.size) && self.cells[grid_index(self.size, p)]
    }

    /// Adds or removes cell `p` (in the world): for a region kept up to date as the world
    /// changes (`Sim`'s cache of its regions).
    pub(crate) fn set(&mut self, p: Pos, reached: bool) {
        let i = grid_index(self.size, p);
        if self.cells[i] != reached {
            self.cells[i] = reached;
            self.count = if reached {
                self.count + 1
            } else {
                self.count - 1
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::Rng;

    /// Many goals laid out in tables answer as they do looked at one by one, from inside and outside their box: a search
    /// opens the same cells in the same order.
    #[test]
    fn many_goals_answer_as_each_looked_at() {
        let mut rng = Rng::new(7);
        let mut draw = |n: u64| (rng.next_u64() % n) as i32;
        for count in [Goals::FEW + 1, 200, 900] {
            let goals: Vec<(Pos, u32)> = (0..count)
                .map(|_| {
                    let p = Pos::new(20 + draw(25), 5 + draw(4), 30 + draw(18));
                    (p, 40 * draw(3) as u32)
                })
                .collect();
            let (many, few) = (Goals::new(&goals), Goals::Few(&goals));
            assert!(matches!(many, Goals::Many { .. }));
            for _ in 0..4000 {
                let p = Pos::new(draw(64), draw(14), draw(64));
                assert_eq!(many.least_left(p, 5), few.least_left(p, 5), "{p:?}");
                assert_eq!(many.end_at(p), few.end_at(p), "{p:?}");
            }
        }
    }
}
