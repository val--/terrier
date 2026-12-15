//! Movement on the block grid: which moves a dwarf can make from a cell, what kind each is and
//! how long it takes, what it costs the path search (`MoveKind::cost`), and A* over those costs.
//! Four horizontal directions; a move changes the level by at most one.
//!
//! - Walk: between two cells whose surfaces meet at the same height (flat floor, or across a
//!   ramp from side to side).
//! - Ramp up / ramp down: the same, where one end is a ramp: onto a ramp from its low side, off
//!   it at its high side onto the floor (or the next ramp) one level up, and back.
//! - Climb up / climb down: between two flat floors one level apart with no ramp, slower. Up needs
//!   air over the start cell, down needs air over the cell below. Two levels or more: no move.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use serde::{Deserialize, Serialize};

use crate::world::{Dir, Pos, World};

/// Ticks to walk from one cell to the next on the flat: 1.25 blocks per second, a dwarf's amble.
/// The 3D view plays the walk clip at the rate whose stride matches this speed.
pub const STEP_TICKS: u32 = 8;
/// Onto a ramp from its foot or off its top (half a block of rise each): uphill at two thirds of
/// the flat speed, downhill at 4/3 of it, so both read at a glance.
pub const RAMP_UP_TICKS: u32 = 12;
pub const RAMP_DOWN_TICKS: u32 = 6;
/// A one-block climb: reach, pull up, knee on the edge, stand (2 s), and the hop down (1.2 s).
pub const CLIMB_UP_TICKS: u32 = 20;
pub const CLIMB_DOWN_TICKS: u32 = 12;
/// What a whole-block climb or drop costs the path search on top of its duration: four flat
/// steps. A dwarf walks round one, by flat ground or a ramp, when that is at most about four
/// cells longer, and climbs when it is the only way (`MoveKind::cost`).
pub const CLIMB_PENALTY: u32 = 4 * STEP_TICKS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MoveKind {
    Walk,
    RampUp,
    RampDown,
    ClimbUp,
    ClimbDown,
}

impl MoveKind {
    pub const ALL: [MoveKind; 5] = [
        MoveKind::Walk,
        MoveKind::RampUp,
        MoveKind::RampDown,
        MoveKind::ClimbUp,
        MoveKind::ClimbDown,
    ];

    /// Duration in ticks.
    pub const fn ticks(self) -> u32 {
        match self {
            MoveKind::Walk => STEP_TICKS,
            MoveKind::RampUp => RAMP_UP_TICKS,
            MoveKind::RampDown => RAMP_DOWN_TICKS,
            MoveKind::ClimbUp => CLIMB_UP_TICKS,
            MoveKind::ClimbDown => CLIMB_DOWN_TICKS,
        }
    }

    pub const fn is_climb(self) -> bool {
        matches!(self, MoveKind::ClimbUp | MoveKind::ClimbDown)
    }

    /// What the move costs the path search, for every walk (work and free time): its duration,
    /// plus `CLIMB_PENALTY` for a whole-block climb or drop. So a dwarf takes flat ground first,
    /// then a ramp (slower uphill than the flat), then a climb.
    pub const fn cost(self) -> u32 {
        self.ticks() + if self.is_climb() { CLIMB_PENALTY } else { 0 }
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

/// What kind of move goes from standable `p` to standable `q` next to it, if any.
fn move_kind(world: &World, p: Pos, q: Pos, side: Dir) -> Option<MoveKind> {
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

/// Moves from `p` and their kinds, in a fixed order (keeps paths deterministic). `p` is taken to
/// be standable.
pub fn moves(world: &World, p: Pos) -> impl Iterator<Item = (Pos, MoveKind)> + '_ {
    Dir::ALL.into_iter().flat_map(move |side| {
        [0, 1, -1].into_iter().filter_map(move |dy| {
            let q = side.step(p, dy);
            if !world.is_standable(q) {
                return None;
            }
            move_kind(world, p, q, side).map(|kind| (q, kind))
        })
    })
}

/// The kind of the move from `p` to `q`, if it is one of `moves(world, p)`.
pub fn move_between(world: &World, p: Pos, q: Pos) -> Option<MoveKind> {
    moves(world, p).find(|m| m.0 == q).map(|m| m.1)
}

/// Feet position in world units `t` (0 to 1) of the way through a move: the horizontal position
/// goes straight from cell centre to cell centre; the height follows the walking surface under
/// it (floors and ramp slopes), except on a climb, where it goes straight from floor to floor
/// (the 3D view puts the climb clip's own path there).
pub fn feet_position(world: &World, from: Pos, to: Pos, kind: MoveKind, t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    let x = from.x as f32 + 0.5 + (to.x - from.x) as f32 * t;
    let z = from.z as f32 + 0.5 + (to.z - from.z) as f32 * t;
    let y = if kind.is_climb() {
        let a = standing_height(world, from);
        a + (standing_height(world, to) - a) * t
    } else {
        let cell = if t < 0.5 { from } else { to };
        world.feet_height(cell, x - cell.x as f32, z - cell.z as f32)
    };
    [x, y, z]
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

    /// `find`, with each move costing `cost` (`MoveKind::ticks` gives the routes chosen before
    /// `MoveKind::cost`; see `Sim::set_route_preference`).
    pub fn find_by(
        &mut self,
        world: &World,
        start: Pos,
        goals: &[Pos],
        cost: fn(MoveKind) -> u32,
    ) -> Option<Vec<Pos>> {
        if goals.is_empty() || !world.in_bounds(start) {
            return None;
        }
        if goals.contains(&start) {
            return Some(Vec::new());
        }
        let size = world.size();
        let index = |p: Pos| ((p.y * size.z + p.z) * size.x + p.x) as usize;
        let volume = (size.x * size.y * size.z) as usize;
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
            .expect("five kinds");
        let heuristic = |p: Pos| {
            goals
                .iter()
                .map(|g| {
                    // Each move changes x+z by exactly one and y by at most one, and costs at
                    // least `cheapest`: admissible.
                    let horizontal = (g.x - p.x).abs() + (g.z - p.z).abs();
                    horizontal.max((g.y - p.y).abs()) as u32 * cheapest
                })
                .min()
                .expect("goals is not empty")
        };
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
        )));

        while let Some(Reverse((_, g, _, p))) = open.pop() {
            if g > cost_to(self, index(p)) {
                continue;
            }
            if goals.contains(&p) {
                let mut path = vec![p];
                let mut i = index(p);
                while self.came_from[i] != u32::MAX && self.came_from[i] as usize != index(start) {
                    i = self.came_from[i] as usize;
                    path.push(pos_of(i, size));
                }
                path.reverse();
                return Some(path);
            }
            for (n, kind) in moves(world, p) {
                let ng = g + cost(kind);
                let ni = index(n);
                if ng < cost_to(self, ni) {
                    set(self, ni, ng, index(p) as u32);
                    open.push(Reverse((ng + heuristic(n), ng, ni as u32, n)));
                }
            }
        }
        None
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
        let index = |p: Pos| ((p.y * size.z + p.z) * size.x + p.x) as usize;
        let mut cells = vec![false; (size.x * size.y * size.z) as usize];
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
            .map(|(i, _)| pos_of(i, self.size))
    }

    pub fn contains(&self, p: Pos) -> bool {
        let s = self.size;
        p.x >= 0
            && p.y >= 0
            && p.z >= 0
            && p.x < s.x
            && p.y < s.y
            && p.z < s.z
            && self.cells[((p.y * s.z + p.z) * s.x + p.x) as usize]
    }
}

fn pos_of(i: usize, size: Pos) -> Pos {
    let i = i as i32;
    let x = i % size.x;
    let z = (i / size.x) % size.z;
    let y = i / (size.x * size.z);
    Pos::new(x, y, z)
}
