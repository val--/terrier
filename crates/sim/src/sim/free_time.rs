//! What a dwarf with no task does. His choice goes, in this order:
//!
//! 1. Work. `assign` runs first every tick and takes a dwarf on free time as it takes an idle
//!    one; a walk on free time asks it again between two cells (`Sim::update_dwarf`).
//! 2. Urgent needs (sleep, hunger), not yet: they will be more kinds of `Doing`, chosen in
//!    `Sim::choose` before free time.
//! 3. Free time: wander nearby, join a free dwarf, chat with one next to him, or rest, drawn
//!    with the weights of `PASTIMES` from the colony's own random stream. Everything to tune
//!    is in the constants below.
//!
//! Choosing costs a walk over the few cells around the dwarf, a few times a minute per dwarf;
//! nothing here searches a path every tick.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::{DwarfId, Event, Sim, Step, TickReport};
use crate::path::{move_between, moves};
use crate::world::{Pos, World};
use crate::worldgen::Rng;

/// How often each pastime is drawn, among those he can do now: chat needs a free dwarf next to
/// him, join one within `WANDER_STEPS` cells. A wander or a join with nowhere to go rests.
const PASTIMES: [(Kind, u32); 4] = [
    (Kind::Wander, 4),
    (Kind::Join, 2),
    (Kind::Chat, 3),
    (Kind::Rest, 3),
];
/// A wander or a join walks this many moves at most.
const WANDER_STEPS: i32 = 6;
/// A wander ends within this many cells (on each axis) of another dwarf, or of the colony's
/// start for a dwarf alone; from farther, it ends closer.
const GROUP_RADIUS: i32 = 8;
/// Durations in ticks, drawn between the two bounds: the pause at the end of a wander, a rest,
/// a chat.
const PAUSE_TICKS: (u32, u32) = (20, 50);
const REST_TICKS: (u32, u32) = (30, 80);
const CHAT_TICKS: (u32, u32) = (40, 80);
/// Sets the free-time stream apart from the world's.
const RNG_SALT: u64 = 0x6672_6565;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Wander,
    Join,
    Chat,
    Rest,
}

/// What a dwarf on free time does, for `Why`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pastime {
    Wander,
    /// Walks up to this dwarf, to chat with him.
    Join(DwarfId),
    /// Chats with this dwarf, who chats with him.
    Chat(DwarfId),
    Rest,
}

/// A dwarf's free time and his progress in it. Saved with him.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Doing {
    /// Walks `path` to a cell nearby, then stands there `pause` ticks.
    Wander {
        path: VecDeque<Pos>,
        pause: u32,
    },
    /// Walks `path` to a cell next to `with`; a chat starts there if he is still free.
    Join {
        with: DwarfId,
        path: VecDeque<Pos>,
    },
    /// Stands facing `with`, who chats with him too, `left` ticks more.
    Chat {
        with: DwarfId,
        left: u32,
    },
    Rest {
        left: u32,
    },
}

impl Doing {
    pub(super) fn pastime(&self) -> Pastime {
        match *self {
            Doing::Wander { .. } => Pastime::Wander,
            Doing::Join { with, .. } => Pastime::Join(with),
            Doing::Chat { with, .. } => Pastime::Chat(with),
            Doing::Rest { .. } => Pastime::Rest,
        }
    }
}

/// The colony's free-time state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct FreeTime {
    /// Off, dwarves with no task stand still (`Sim::set_free_time`).
    on: bool,
    /// Every free-time draw, from its own stream of the world seed.
    rng: Rng,
    /// Where the colony started: a dwarf alone wanders around it.
    home: Pos,
    /// Chats started, by pair of dwarves, the lower id first. Nothing else reads them yet.
    #[serde(with = "pairs")]
    chats: BTreeMap<(DwarfId, DwarfId), u32>,
}

impl FreeTime {
    pub(super) fn new(seed: u64, home: Pos) -> Self {
        Self {
            on: true,
            rng: Rng::new(seed ^ RNG_SALT),
            home,
            chats: BTreeMap::new(),
        }
    }

    pub(super) fn on(&self) -> bool {
        self.on
    }

    /// A draw in `0..n`, `n` > 0.
    fn below(&mut self, n: usize) -> usize {
        (self.rng.next_u64() % n as u64) as usize
    }

    fn ticks(&mut self, (low, high): (u32, u32)) -> u32 {
        low + self.below((high - low + 1) as usize) as u32
    }
}

impl Sim {
    /// Turns free time on (the default) or off. Off, a dwarf with no task stands still, as
    /// before free time existed, and draws nothing from the random stream: the same orders
    /// give the same game as then.
    pub fn set_free_time(&mut self, on: bool) {
        self.free.on = on;
        if !on {
            for d in &mut self.dwarves {
                d.doing = None;
            }
        }
    }

    pub fn free_time(&self) -> bool {
        self.free.on
    }

    /// How many chats `a` and `b` have started together.
    pub fn chats_between(&self, a: DwarfId, b: DwarfId) -> u32 {
        let pair = (a.min(b), a.max(b));
        self.free.chats.get(&pair).copied().unwrap_or(0)
    }

    /// Ends dwarf `i`'s free time, and the chat of the dwarf he chatted with.
    pub(super) fn end_free_time(&mut self, i: usize) {
        if let Some(Doing::Chat { with, .. }) = self.dwarves[i].doing.take() {
            let me = self.dwarves[i].id;
            let partner = &mut self.dwarves[with.0 as usize];
            if partner.chatting_with() == Some(me) {
                partner.doing = None;
            }
        }
    }

    /// One tick of free time for dwarf `i`, who has no job and no move under way.
    pub(super) fn update_free_time(&mut self, i: usize, report: &mut TickReport) {
        let doing = match self.dwarves[i].doing.take() {
            None => Some(self.choose(i, report)),
            Some(Doing::Wander { mut path, pause }) if !path.is_empty() => self
                .step_along(i, &mut path)
                .then_some(Doing::Wander { path, pause }),
            Some(Doing::Wander { path, pause }) => (pause > 1).then_some(Doing::Wander {
                path,
                pause: pause - 1,
            }),
            Some(Doing::Join { with, mut path }) if !path.is_empty() => self
                .step_along(i, &mut path)
                .then_some(Doing::Join { with, path }),
            Some(Doing::Join { with, .. }) => {
                let j = with.0 as usize;
                self.can_chat(i, j).then(|| self.start_chat(i, j, report))
            }
            Some(Doing::Chat { with, left }) if left > 1 => Some(Doing::Chat {
                with,
                left: left - 1,
            }),
            Some(chat @ Doing::Chat { .. }) => {
                self.dwarves[i].doing = Some(chat);
                self.end_free_time(i);
                None
            }
            Some(Doing::Rest { left }) => (left > 1).then_some(Doing::Rest { left: left - 1 }),
        };
        self.dwarves[i].doing = doing;
    }

    /// Starts the move to the front of `path`; false when the way changed and it is no move.
    fn step_along(&mut self, i: usize, path: &mut VecDeque<Pos>) -> bool {
        let at = self.dwarves[i].pos;
        let next = *path.front().expect("a walk left to do");
        let Some(kind) = move_between(&self.world, at, next) else {
            return false;
        };
        path.pop_front();
        self.dwarves[i].step = Some(Step {
            to: next,
            kind,
            elapsed: 0,
        });
        true
    }

    /// What dwarf `i`, with no job, does next. Work came first (`assign`); urgent needs, when
    /// they exist, go here, before free time.
    fn choose(&mut self, i: usize, report: &mut TickReport) -> Doing {
        let at = self.dwarves[i].pos;
        let others = || (0..self.dwarves.len()).filter(move |&j| j != i);
        let next_door: Vec<usize> = others().filter(|&j| self.can_chat(i, j)).collect();
        let farther: Vec<usize> = others()
            .filter(|&j| self.settled(j) && !next_door.contains(&j))
            .filter(|&j| chebyshev(at, self.dwarves[j].pos) <= WANDER_STEPS)
            .collect();
        let can = |kind: Kind| match kind {
            Kind::Chat => !next_door.is_empty(),
            Kind::Join => !farther.is_empty(),
            Kind::Wander | Kind::Rest => true,
        };
        let possible: Vec<(Kind, u32)> = PASTIMES.into_iter().filter(|&(k, _)| can(k)).collect();
        let mut draw = self.free.below(possible.iter().map(|p| p.1 as usize).sum()) as u32;
        let mut kind = Kind::Rest;
        for (k, weight) in possible {
            if draw < weight {
                kind = k;
                break;
            }
            draw -= weight;
        }
        match kind {
            Kind::Chat => {
                let j = next_door[self.free.below(next_door.len())];
                return self.start_chat(i, j, report);
            }
            Kind::Join => {
                let j = farther[self.free.below(farther.len())];
                let goal = self.dwarves[j].pos;
                if let Some(path) =
                    self.walk_to(i, |p, world| move_between(world, p, goal).is_some())
                {
                    let with = self.dwarves[j].id;
                    return Doing::Join { with, path };
                }
            }
            Kind::Wander => {
                if let Some(path) = self.wander_path(i) {
                    let pause = self.free.ticks(PAUSE_TICKS);
                    return Doing::Wander { path, pause };
                }
            }
            Kind::Rest => {}
        }
        Doing::Rest {
            left: self.free.ticks(REST_TICKS),
        }
    }

    /// True when dwarf `j` is free and standing, with nothing under way he would leave: he can
    /// be joined or chatted with.
    fn settled(&self, j: usize) -> bool {
        let d = &self.dwarves[j];
        d.job.is_none()
            && d.step.is_none()
            && match &d.doing {
                None | Some(Doing::Rest { .. }) => true,
                Some(Doing::Wander { path, .. }) => path.is_empty(),
                Some(Doing::Join { .. } | Doing::Chat { .. }) => false,
            }
    }

    /// True when dwarf `j` is settled and one move away from dwarf `i`.
    fn can_chat(&self, i: usize, j: usize) -> bool {
        let (a, b) = (self.dwarves[i].pos, self.dwarves[j].pos);
        let beside = (a.x - b.x).abs() + (a.z - b.z).abs() == 1 && (a.y - b.y).abs() <= 1;
        i != j && beside && self.settled(j) && move_between(&self.world, a, b).is_some()
    }

    /// Dwarves `i` and `j` chat, `j` leaving what he did; counted, and told as an event.
    /// Returns `i`'s side of it.
    fn start_chat(&mut self, i: usize, j: usize, report: &mut TickReport) -> Doing {
        let left = self.free.ticks(CHAT_TICKS);
        let (a, b) = (self.dwarves[i].id, self.dwarves[j].id);
        self.dwarves[j].doing = Some(Doing::Chat { with: a, left });
        *self.free.chats.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        report.events.push(Event::ChatStarted { a, b });
        Doing::Chat { with: b, left }
    }

    /// A walk to a random cell near dwarf `i` that stays near the group: within `GROUP_RADIUS`
    /// of the nearest other dwarf (of the colony's start when he is the only one), or closer
    /// to him than now.
    fn wander_path(&mut self, i: usize) -> Option<VecDeque<Pos>> {
        let at = self.dwarves[i].pos;
        let mut anchors: Vec<Pos> = (self.dwarves.iter())
            .filter(|d| d.id != self.dwarves[i].id)
            .map(|d| d.pos)
            .collect();
        if anchors.is_empty() {
            anchors.push(self.free.home);
        }
        let group = |p: Pos| anchors.iter().map(|&a| chebyshev(p, a)).min();
        let here = group(at);
        let cells = nearby(&self.world, at);
        let taken = self.taken_cells();
        let fits: Vec<usize> = (1..cells.len())
            .filter(|&k| self.free_spot(cells[k].0, &taken))
            .filter(|&k| {
                let near = group(cells[k].0);
                near <= Some(GROUP_RADIUS) || near < here
            })
            .collect();
        if fits.is_empty() {
            return None;
        }
        let k = fits[self.free.below(fits.len())];
        Some(path_to(&cells, k))
    }

    /// A walk to the nearest free spot (`free_spot`) near dwarf `i` that passes `goal`.
    fn walk_to(&self, i: usize, goal: impl Fn(Pos, &World) -> bool) -> Option<VecDeque<Pos>> {
        let cells = nearby(&self.world, self.dwarves[i].pos);
        let taken = self.taken_cells();
        (1..cells.len())
            .find(|&k| self.free_spot(cells[k].0, &taken) && goal(cells[k].0, &self.world))
            .map(|k| path_to(&cells, k))
    }

    /// A cell a free dwarf may walk to: it and the block under it known, neither changed by a
    /// task (he would have to step off), and not `taken`.
    fn free_spot(&self, p: Pos, taken: &Taken) -> bool {
        self.known.contains(p)
            && self.known.contains(p.down())
            && !taken.designated.contains(&p)
            && !taken.designated.contains(&p.down())
            && !taken.dwarves.contains(&p)
    }

    /// The blocks tasks change, and the cells dwarves stand in or move into.
    fn taken_cells(&self) -> Taken {
        let dwarves = self.dwarves.iter();
        Taken {
            designated: self.designated_blocks().collect(),
            dwarves: (dwarves.flat_map(|d| [Some(d.pos), d.step.as_ref().map(|s| s.to)]))
                .flatten()
                .collect(),
        }
    }
}

/// See `Sim::taken_cells`.
struct Taken {
    designated: BTreeSet<Pos>,
    dwarves: BTreeSet<Pos>,
}

/// The cells at most `WANDER_STEPS` moves from `start`, breadth first in `moves` order, `start`
/// first: the pathing's own moves, so never a drop or a climb it would not take, and never into
/// unknown blocks (they are rock in the colony's world). Each comes with the index of the cell
/// it is reached from (`usize::MAX` for `start`).
fn nearby(world: &World, start: Pos) -> Vec<(Pos, usize)> {
    const SIDE: usize = 2 * WANDER_STEPS as usize + 1;
    let mut seen = [false; SIDE * SIDE * SIDE];
    let offset = |d: i32| (d + WANDER_STEPS) as usize;
    let index = |p: Pos| {
        (offset(p.y - start.y) * SIDE + offset(p.z - start.z)) * SIDE + offset(p.x - start.x)
    };
    seen[index(start)] = true;
    let mut cells = vec![(start, usize::MAX)];
    let mut depth = vec![0];
    let mut next = 0;
    while next < cells.len() {
        if depth[next] < WANDER_STEPS {
            for (q, _) in moves(world, cells[next].0) {
                // A move changes each coordinate by one at most: q is in `seen`.
                if !std::mem::replace(&mut seen[index(q)], true) {
                    cells.push((q, next));
                    depth.push(depth[next] + 1);
                }
            }
        }
        next += 1;
    }
    cells
}

/// The walk from `nearby`'s start to its cell `k`, the start left out.
fn path_to(cells: &[(Pos, usize)], mut k: usize) -> VecDeque<Pos> {
    let mut path = VecDeque::new();
    while k != 0 {
        path.push_front(cells[k].0);
        k = cells[k].1;
    }
    path
}

fn chebyshev(a: Pos, b: Pos) -> i32 {
    (a.x - b.x)
        .abs()
        .max((a.y - b.y).abs())
        .max((a.z - b.z).abs())
}

/// What `load_json` checks of free time, on a sim whose world and dwarves passed its checks.
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    let world = &sim.world;
    if !world.in_bounds(sim.free.home) {
        return Err("the colony's start is outside the world");
    }
    let count = sim.dwarves.len() as u32;
    if !(sim.free.chats.iter()).all(|(&(a, b), &n)| a < b && b.0 < count && n > 0) {
        return Err("a chat count for a pair that is not two dwarves, lower id first, or zero");
    }
    for d in &sim.dwarves {
        let Some(doing) = &d.doing else { continue };
        if d.job.is_some() || !sim.free.on {
            return Err("free time with a job, or with free time off");
        }
        // Durations count down to 1, from at most their range's top.
        let in_range = |n: u32, (_, high): (u32, u32)| (1..=high).contains(&n);
        let path_ok = |path: &VecDeque<Pos>| {
            path.len() <= WANDER_STEPS as usize && path.iter().all(|&p| world.in_bounds(p))
        };
        let partner_ok = |with: DwarfId| with.0 < count && with != d.id;
        let ok = match doing {
            Doing::Wander { path, pause } => path_ok(path) && in_range(*pause, PAUSE_TICKS),
            Doing::Join { with, path } => path_ok(path) && partner_ok(*with),
            Doing::Chat { with, left } => {
                partner_ok(*with)
                    && in_range(*left, CHAT_TICKS)
                    && sim.dwarves[with.0 as usize].chatting_with() == Some(d.id)
            }
            Doing::Rest { left } => in_range(*left, REST_TICKS),
        };
        if !ok {
            return Err(
                "free time out of its bounds: a walk too long or off the world, a duration \
                 outside its range, or a partner who is not another dwarf chatting back",
            );
        }
    }
    Ok(())
}

/// The chat counts as a list of `[a, b, count]`: JSON keys are strings.
mod pairs {
    use std::collections::BTreeMap;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use super::DwarfId;

    type Counts = BTreeMap<(DwarfId, DwarfId), u32>;

    pub fn serialize<S: Serializer>(counts: &Counts, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(counts.iter().map(|(&(a, b), &n)| (a, b, n)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Counts, D::Error> {
        let list = Vec::<(DwarfId, DwarfId, u32)>::deserialize(d)?;
        let counts: Counts = list.iter().map(|&(a, b, n)| ((a, b), n)).collect();
        if counts.len() != list.len() {
            return Err(D::Error::custom("a pair of dwarves counted twice"));
        }
        Ok(counts)
    }
}
