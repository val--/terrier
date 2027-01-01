//! What a dwarf with no task does. His choice goes, in this order:
//!
//! 1. Work. `assign` runs first every tick and takes a dwarf on free time as it takes an idle
//!    one; a walk on free time asks it again between two cells (`Sim::update_dwarf`).
//! 2. Needs (hunger, sleep), a job of their own (`needs`): below their low mark, they take the
//!    free-time slot before any pastime (`Sim::need_now`); below urgent, they come before work.
//! 3. Free time: wander nearby, join a free dwarf, chat with one next to him, or rest, drawn
//!    with the weights of `PASTIMES` from the colony's own random stream. Everything to tune
//!    is in the constants below.
//!
//! A dwarf on free time keeps off slopes and food: he walks to, rests and chats on flat cells
//! with no ration on them only (`Sim::standable`; he may walk through one), and one who becomes
//! free elsewhere first walks off to the nearest such cell (he stays when there is none nearby).
//! Every walk ends on a cell no other dwarf holds (`stops`). Two free dwarves side by side, on
//! flat ground on one level, nearly always chat, face to face (`ChatPose`).
//!
//! One wander in `LOOKOUT_ODDS` goes to a height with a view (`lookout`), farther off, when there is one, and stops there longer.
//!
//! Choosing costs a walk over the few cells around the dwarf, a few times a minute per dwarf;
//! nothing here searches a path every tick.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::stops::ROOM_MOVES;
use super::{Dwarf, DwarfId, Errand, Event, Sim, TickReport};
use crate::lookout::lookout;
use crate::path::{MoveKind, move_between, moves, over_hole};
use crate::world::{Dir, Pos, World};
use crate::worldgen::Rng;

/// How often each pastime is drawn, among those he can do now: chat needs a free dwarf next to
/// him (`Sim::can_chat`), join one within `WANDER_STEPS` cells. A wander or a join with nowhere
/// to go rests. Chat outweighs the others together three times over: two free dwarves side by
/// side nearly always chat.
const PASTIMES: [(Kind, u32); 4] = [
    (Kind::Wander, 4),
    (Kind::Join, 2),
    (Kind::Chat, 27),
    (Kind::Rest, 3),
];
/// A wander or a join walks this many moves at most.
pub const WANDER_STEPS: i32 = 6;
/// The longest walk free time holds, from each walk it is given: a wander or a join
/// (`WANDER_STEPS`, `LOOKOUT_STEPS`), or a walk off a held cell, kept as a wander (`stops::ROOM_MOVES`).
/// `check_save` accepts a saved walk up to it.
pub const LONGEST_WALK: usize = {
    let (lookout, room) = (LOOKOUT_STEPS as usize, ROOM_MOVES as usize);
    if lookout > room { lookout } else { room }
};
/// A wander to a height with a view: at most this many moves, by the slopes; one wander in LOOKOUT_ODDS, when
/// there is such a height; and how long he stays, as PAUSE_TICKS.
pub const LOOKOUT_STEPS: i32 = 16;
const LOOKOUT_ODDS: usize = 3;
pub const LOOKOUT_TICKS: (u32, u32) = (80, 160);
/// A wander ends within this many cells (on each axis) of another dwarf, or of the colony's
/// start for a dwarf alone; from farther, it ends closer.
pub const GROUP_RADIUS: i32 = 8;
/// Durations in ticks, drawn between the two bounds: the pause at the end of a wander, a rest,
/// a chat.
pub const PAUSE_TICKS: (u32, u32) = (20, 50);
pub const REST_TICKS: (u32, u32) = (30, 80);
pub const CHAT_TICKS: (u32, u32) = (40, 80);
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

/// How two chatting dwarves stand: face to face, since those who talk look at each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatPose {
    /// Each looks at the other.
    FaceToFace,
    /// Shoulder to shoulder: both look the same way, across the line joining them, as if at
    /// something together. Only in games saved before every chat was face to face.
    SideBySide,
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
    /// Stands next to `with`, who chats with him too, `left` ticks more, both in `pose`; he
    /// looks towards `look`.
    Chat {
        with: DwarfId,
        left: u32,
        pose: ChatPose,
        look: Dir,
    },
    Rest {
        left: u32,
    },
}

impl Doing {
    /// The walk he is on, if any.
    pub(super) fn path(&self) -> Option<&VecDeque<Pos>> {
        match self {
            Doing::Wander { path, .. } | Doing::Join { path, .. } => Some(path),
            Doing::Chat { .. } | Doing::Rest { .. } => None,
        }
    }

    pub(super) fn pastime(&self) -> Pastime {
        match *self {
            Doing::Wander { .. } => Pastime::Wander,
            Doing::Join { with, .. } => Pastime::Join(with),
            Doing::Chat { with, .. } => Pastime::Chat(with),
            Doing::Rest { .. } => Pastime::Rest,
        }
    }

    pub(super) fn chat_pose(&self) -> Option<(ChatPose, Dir)> {
        match *self {
            Doing::Chat { pose, look, .. } => Some((pose, look)),
            _ => None,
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

    pub(super) fn home(&self) -> Pos {
        self.home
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
    /// Turns free time on (the default) or off: a switch for scripted runs, the screenshots that
    /// film work (`debug_shots.gd`) and the recorded games of `tests/tasks.rs`; the game keeps
    /// it on. Off, a dwarf with no task stands still, as before free time existed, and draws
    /// nothing from the random stream: the same orders give the same game as then, but for one
    /// stopped dwarf per cell (`stops`), which holds with free time off too (he still steps
    /// aside for a dwarf who stops on his cell or works there).
    pub fn set_free_time(&mut self, on: bool) {
        self.free.on = on;
        if !on {
            for d in &mut self.dwarves {
                d.doing = None;
            }
            // A walk dropped: each holds the end of his move under way now (`stops`).
            self.stops = Default::default();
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
                .step_along(i, &mut path, Errand::Free)
                .then_some(Doing::Wander { path, pause }),
            Some(Doing::Wander { path, pause }) => (pause > 1).then_some(Doing::Wander {
                path,
                pause: pause - 1,
            }),
            Some(Doing::Join { with, mut path }) if !path.is_empty() => self
                .step_along(i, &mut path, Errand::Free)
                .then_some(Doing::Join { with, path }),
            Some(Doing::Join { with, .. }) => {
                let j = with.0 as usize;
                self.can_chat(i, j).then(|| self.start_chat(i, j, report))
            }
            Some(Doing::Chat {
                with,
                left,
                pose,
                look,
            }) if left > 1 => Some(Doing::Chat {
                with,
                left: left - 1,
                pose,
                look,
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

    /// Starts the move to the front of `path`, walked for `errand`; false when the way changed
    /// and it is no move.
    pub(super) fn step_along(
        &mut self,
        i: usize,
        path: &mut VecDeque<Pos>,
        errand: Errand,
    ) -> bool {
        let at = self.dwarves[i].pos;
        if errand != Errand::Free {
            *path = self.round_sleepers(i, std::mem::take(path).into()).into();
        }
        let next = *path.front().expect("a walk left to do");
        let Some(kind) = move_between(&self.world, at, next) else {
            return false;
        };
        path.pop_front();
        self.start_step(i, next, kind, errand);
        true
    }

    /// What dwarf `i`, with no job, does next. Work came first (`assign`), then needs
    /// (`need_now`).
    fn choose(&mut self, i: usize, report: &mut TickReport) -> Doing {
        let at = self.dwarves[i].pos;
        if !self.standable(at) {
            // Off the slope, the food or the stockpile first; with nowhere to go nearby, he stays.
            let far = || {
                (!self.plain_routes)
                    .then(|| self.walk_off_food(i))
                    .flatten()
            };
            if let Some(path) = self.walk_to(i, |_, _| true).or_else(far) {
                return Doing::Wander { path, pause: 1 };
            }
        }
        // Nobody can dig: the last blocks may wait for who stands on them.
        if !self.anyone_digs()
            && let Some(path) = self.way_off(i)
        {
            return Doing::Wander { path, pause: 1 };
        }
        let others = || (0..self.dwarves.len()).filter(move |&j| j != i);
        let next_door: Vec<usize> = others().filter(|&j| self.can_chat(i, j)).collect();
        let farther: Vec<usize> = others()
            .filter(|&j| self.settled(j) && !next_door.contains(&j))
            .filter(|&j| self.standable(self.dwarves[j].pos))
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
                    self.walk_by(i, self.plain_routes, |p, _| side_by_side(p, goal).is_some())
                {
                    let with = self.dwarves[j].id;
                    return Doing::Join { with, path };
                }
            }
            Kind::Wander => {
                if let Some(path) = self.lookout_path(i) {
                    let pause = self.free.ticks(LOOKOUT_TICKS);
                    return Doing::Wander { path, pause };
                }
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

    /// True when dwarf `j` is settled and next to dwarf `i`: on the next cell along x or z, on
    /// the same level, both `standable`.
    fn can_chat(&self, i: usize, j: usize) -> bool {
        let (a, b) = (self.dwarves[i].pos, self.dwarves[j].pos);
        i != j
            && side_by_side(a, b).is_some()
            && self.standable(a)
            && self.standable(b)
            && self.settled(j)
    }

    /// Where a dwarf with nothing to do stops, and eats: flat, not in a crate of food, and off the
    /// stockpile (not asked with the route preference off, for the recorded games).
    pub(super) fn standable(&self, p: Pos) -> bool {
        self.flat(p) && self.rations_at(p) == 0 && (self.plain_routes || !self.in_stockpile(p))
    }

    /// A cell with no ramp in it, nor a ladder or its open top.
    pub(super) fn flat(&self, p: Pos) -> bool {
        let w = &self.world;
        w.ramp(p).is_none() && w.wind(p).is_none() && !w.is_ladder(p) && !w.is_ladder(p.down())
    }

    /// Dwarves `i` and `j`, side by side (`can_chat`), chat, `j` leaving what he did; counted,
    /// and told as an event. They face each other.
    /// Returns `i`'s side of it.
    fn start_chat(&mut self, i: usize, j: usize, report: &mut TickReport) -> Doing {
        let left = self.free.ticks(CHAT_TICKS);
        let (a, b) = (self.dwarves[i].id, self.dwarves[j].id);
        let towards = side_by_side(self.dwarves[i].pos, self.dwarves[j].pos)
            .expect("chatting dwarves stand side by side");
        let pose = ChatPose::FaceToFace;
        self.dwarves[j].doing = Some(Doing::Chat {
            with: a,
            left,
            pose,
            look: towards.opposite(),
        });
        *self.free.chats.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        report.events.push(Event::ChatStarted { a, b });
        Doing::Chat {
            with: b,
            left,
            pose,
            look: towards,
        }
    }

    /// A walk to a random cell near dwarf `i` that stays near the group: within `GROUP_RADIUS`
    /// of the nearest other dwarf (of the colony's start when he is the only one), or closer
    /// to him than now. He climbs a whole block for it only when he can go nowhere without, and walks
    /// through food only then too: a walk is short, and the way round a crate to the cell behind it too long.
    fn wander_path(&mut self, i: usize) -> Option<VecDeque<Pos>> {
        let level = (!self.plain_routes).then(|| self.wander_by(i, false));
        (level.flatten())
            .or_else(|| self.wander_by(i, true))
            .or_else(|| self.way_off(i))
    }

    /// From a block to be dug, the walk of the fewest moves, at most `LOOKOUT_STEPS`, to a free spot off all of them, whatever its
    /// moves: from the last blocks of a tall room, down or up the whole of its stairs.
    fn way_off(&self, i: usize) -> Option<VecDeque<Pos>> {
        let start = self.dwarves[i].pos;
        if !self.in_the_way(start) {
            return None;
        }
        let taken = self.taken_cells();
        let worked: BTreeSet<Pos> = self.taken_blocks().map(|(b, _)| b).collect();
        // Each cell reached, the one he comes from (its index) and in how many moves.
        let mut cells = vec![(start, 0, 0)];
        let mut seen = BTreeSet::from([start]);
        let mut next = 0;
        while let Some(&(p, from, steps)) = cells.get(next) {
            if next > 0 && self.free_spot(p, &taken, i) && !self.in_the_way(p) {
                let mut path = VecDeque::from([p]);
                let mut k = from;
                while k != 0 {
                    path.push_front(cells[k].0);
                    k = cells[k].1;
                }
                return Some(path);
            }
            if steps < LOOKOUT_STEPS {
                for (q, _) in moves(&self.world, p) {
                    if !worked.contains(&q) && !worked.contains(&q.down()) && seen.insert(q) {
                        cells.push((q, next, steps + 1));
                    }
                }
            }
            next += 1;
        }
        None
    }

    /// Where those dwarf `i` keeps near are: the others, or the colony's start for a dwarf alone.
    fn anchors(&self, i: usize) -> Vec<Pos> {
        let mut anchors: Vec<Pos> = (self.dwarves.iter())
            .filter(|d| d.id != self.dwarves[i].id)
            .map(|d| d.pos)
            .collect();
        if anchors.is_empty() {
            anchors.push(self.free.home);
        }
        anchors
    }

    /// One time in `LOOKOUT_ODDS`, a walk of the fewest moves, at most `LOOKOUT_STEPS`, to a height with a view
    /// (`lookout`), one of the best quarter of those within as many cells of the group; nothing is drawn when there is none. No climb, ladder, hole or food on the way.
    fn lookout_path(&mut self, i: usize) -> Option<VecDeque<Pos>> {
        let (taken, food) = (self.taken_cells(), self.through_food());
        let start = self.dwarves[i].pos;
        // Each cell reached, the one he comes from (its index) and in how many moves.
        let mut cells = vec![(start, 0, 0)];
        let mut seen = BTreeSet::from([start]);
        let mut next = 0;
        while let Some(&(p, _, steps)) = cells.get(next) {
            if steps < LOOKOUT_STEPS {
                for (q, kind) in moves(&self.world, p) {
                    let easy = !kind.is_climb() && !kind.is_ladder();
                    let free =
                        !taken.on_task(q) && food(q) == 0 && over_hole(&self.world, p, q) == 0;
                    if easy && free && seen.insert(q) {
                        cells.push((q, next, steps + 1));
                    }
                }
            }
            next += 1;
        }
        let anchors = self.anchors(i);
        let near = |p: Pos| (anchors.iter()).any(|&a| chebyshev(p, a) <= LOOKOUT_STEPS);
        let mut heights: Vec<(i32, usize)> = (1..cells.len())
            .filter(|&k| near(cells[k].0))
            .filter_map(|k| Some((-lookout(&self.world, cells[k].0)?.1, k)))
            .filter(|&(_, k)| self.free_spot(cells[k].0, &taken, i))
            .collect();
        heights.sort_unstable();
        heights.truncate(heights.len().div_ceil(4));
        if heights.is_empty() || self.free.below(LOOKOUT_ODDS) != 0 {
            return None;
        }
        let (_, mut k) = heights[self.free.below(heights.len())];
        let mut path = VecDeque::new();
        while k != 0 {
            path.push_front(cells[k].0);
            k = cells[k].1;
        }
        Some(path)
    }

    /// `wander_path`, over whole-block climbs too with `climbs`.
    fn wander_by(&mut self, i: usize, climbs: bool) -> Option<VecDeque<Pos>> {
        let at = self.dwarves[i].pos;
        let anchors = self.anchors(i);
        let group = |p: Pos| anchors.iter().map(|&a| chebyshev(p, a)).min();
        let here = group(at);
        let taken = self.taken_cells();
        // On a block to be dug, he keeps it from being dug: any spot off it will do.
        let in_the_way = self.in_the_way(at);
        let near = self.nearby(at, &taken, climbs);
        let fits: Vec<usize> = (1..near.cells.len())
            .filter(|&k| self.free_spot(near.cells[k], &taken, i))
            .filter(|&k| {
                let close = group(near.cells[k]);
                in_the_way || close <= Some(GROUP_RADIUS) || close < here
            })
            .collect();
        if fits.is_empty() {
            return None;
        }
        let food = self.through_food();
        let round = |&k: &usize| near.path_to(k).iter().all(|&p| food(p) == 0);
        let clear: Vec<usize> = fits.iter().copied().filter(round).collect();
        let fits = if clear.is_empty() { fits } else { clear };
        let k = fits[self.free.below(fits.len())];
        Some(near.path_to(k))
    }

    /// A walk to the nearest free spot (`free_spot`) near dwarf `i` that passes `goal`, one he
    /// gets to without a whole-block climb if there is one.
    pub(super) fn walk_to(
        &self,
        i: usize,
        goal: impl Fn(Pos, &World) -> bool,
    ) -> Option<VecDeque<Pos>> {
        let level = (!self.plain_routes).then(|| self.walk_by(i, false, &goal));
        level.flatten().or_else(|| self.walk_by(i, true, &goal))
    }

    /// `walk_to`, over whole-block climbs only with `climbs`.
    fn walk_by(
        &self,
        i: usize,
        climbs: bool,
        goal: impl Fn(Pos, &World) -> bool,
    ) -> Option<VecDeque<Pos>> {
        let taken = self.taken_cells();
        let near = self.nearby(self.dwarves[i].pos, &taken, climbs);
        (1..near.cells.len())
            .find(|&k| self.free_spot(near.cells[k], &taken, i) && goal(near.cells[k], &self.world))
            .map(|k| near.path_to(k))
    }

    /// `Nearby` `at`, its walks weighed as every free-time walk is. They never cross a block a
    /// task changes (`taken`): its digger would hold his last hit for the walker, and a dwarf
    /// whose only way out of a pocket crosses one would step off it back into the pocket and try
    /// again, and again. A cell is lost only when every walk to it crosses one.
    /// From a block of a task, though, he crosses the others nobody works on: he would keep them all from being dug.
    /// Without `climbs`, no walk goes over a whole-block climb or drop.
    fn nearby(&self, at: Pos, taken: &Taken, climbs: bool) -> Nearby {
        let (cost, through) = (self.free_move_cost(), self.through_food());
        let weigh = |q, kind| cost(kind) + through(q);
        let worked: Option<BTreeSet<Pos>> =
            (self.in_the_way(at)).then(|| self.taken_blocks().map(|(b, _)| b).collect());
        let crossed =
            |q: Pos| (worked.as_ref()).is_some_and(|w| !w.contains(&q) && !w.contains(&q.down()));
        Nearby::new(&self.world, at, weigh, |q, kind| {
            (climbs || !kind.is_climb()) && (!taken.on_task(q) || crossed(q))
        })
    }

    /// Whether `at` is on a block to be taken away, even in a turn that has not come.
    fn in_the_way(&self, at: Pos) -> bool {
        (self.tasks.iter()).any(|t| !t.kind.is_smoothing() && t.target == at.down())
    }

    /// A cell free dwarf `i` may walk to: `standable`, it and the block under it known, neither
    /// changed by a task (he would have to step off), and held by no other dwarf (`stops`).
    pub(super) fn free_spot(&self, p: Pos, taken: &Taken, i: usize) -> bool {
        self.standable(p) && self.room_spot(p, taken, i)
    }

    /// `free_spot`, food or not: where a dwarf in the way may go (`stops`).
    pub(super) fn room_spot(&self, p: Pos, taken: &Taken, i: usize) -> bool {
        self.flat(p)
            && self.known.contains(p)
            && self.known.contains(p.down())
            && !taken.on_task(p)
            && !self.stops.held_by_other(p, i)
    }

    /// The blocks tasks change.
    pub(super) fn taken_cells(&self) -> Taken {
        Taken {
            designated: self.leaving_set(),
        }
    }
}

/// See `Sim::taken_cells`.
pub(super) struct Taken {
    pub(super) designated: Arc<BTreeSet<Pos>>,
}

impl Taken {
    /// True when cell `p` is a block a task changes, or on one.
    pub(super) fn on_task(&self, p: Pos) -> bool {
        self.designated.contains(&p) || self.designated.contains(&p.down())
    }
}

/// The cells at most `WANDER_STEPS` moves from `start` by the moves (to a cell, of a kind) `pass` accepts, breadth
/// first in `moves` order, `start` first: the pathing's own moves, so never a drop or a climb it
/// would not take, and never into unknown blocks (they are rock in the colony's world). The walk
/// to each (`path_to`) is the cheapest by the costs given (of a move, to a cell) among those of at most
/// `WANDER_STEPS` such moves.
struct Nearby {
    cells: Vec<Pos>,
    /// For each move of the walks, `WANDER_STEPS` rows of one entry per cell: in row `r`, the
    /// cell the cheapest walk of at most `r + 1` moves comes from, `STAY` when it is the one of
    /// at most `r` moves.
    came: Vec<u16>,
}

/// In `Nearby::came`, no cell; also a cell not seen yet while `Nearby::new` looks around.
const STAY: u16 = u16::MAX;

impl Nearby {
    fn new(
        world: &World,
        start: Pos,
        cost: impl Fn(Pos, MoveKind) -> u32,
        pass: impl Fn(Pos, MoveKind) -> bool,
    ) -> Self {
        const SIDE: usize = 2 * WANDER_STEPS as usize + 1;
        // Each cell's index in `cells` (they are fewer than SIDE^3 < STAY).
        let mut seen = [STAY; SIDE * SIDE * SIDE];
        let offset = |d: i32| (d + WANDER_STEPS) as usize;
        let index = |p: Pos| {
            (offset(p.y - start.y) * SIDE + offset(p.z - start.z)) * SIDE + offset(p.x - start.x)
        };
        seen[index(start)] = 0;
        let mut cells = vec![start];
        let mut depth = vec![0];
        // Every move a walk of at most WANDER_STEPS moves can make: (from, to, cost).
        let mut links = Vec::new();
        let mut next = 0;
        while next < cells.len() {
            if depth[next] < WANDER_STEPS {
                for (q, kind) in moves(world, cells[next]).filter(|&(q, kind)| pass(q, kind)) {
                    // A move changes each coordinate by one at most: q is in `seen`.
                    let slot = &mut seen[index(q)];
                    if *slot == STAY {
                        *slot = cells.len() as u16;
                        cells.push(q);
                        depth.push(depth[next] + 1);
                    }
                    links.push((
                        next as u16,
                        *slot,
                        cost(q, kind) + over_hole(world, cells[next], q),
                    ));
                }
            }
            next += 1;
        }
        // One round per move (Bellman-Ford): after row r, `best` holds the cheapest walks of at
        // most r + 1 moves. Ties keep the walk found first, as the breadth-first order does.
        let n = cells.len();
        let mut best = vec![u32::MAX; n];
        best[0] = 0;
        let mut came = vec![STAY; WANDER_STEPS as usize * n];
        for row in came.chunks_mut(n) {
            let before = best.clone();
            for &(a, b, c) in &links {
                let through = before[a as usize].saturating_add(c);
                if through < best[b as usize] {
                    best[b as usize] = through;
                    row[b as usize] = a;
                }
            }
        }
        Self { cells, came }
    }

    /// The walk from the start to cell `k`, the start left out.
    fn path_to(&self, mut k: usize) -> VecDeque<Pos> {
        let mut path = VecDeque::new();
        for row in self.came.chunks(self.cells.len()).rev() {
            if row[k] != STAY {
                path.push_front(self.cells[k]);
                k = row[k] as usize;
            }
        }
        debug_assert_eq!(k, 0, "every cell is reached from the start");
        path
    }
}

/// The way from `a` to `b` when `b` is the next cell along x or z on the same level.
fn side_by_side(a: Pos, b: Pos) -> Option<Dir> {
    Dir::ALL.into_iter().find(|d| d.step(a, 0) == b)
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
            path.len() <= LONGEST_WALK && path.iter().all(|&p| world.in_bounds(p))
        };
        let partner_ok = |with: DwarfId| with.0 < count && with != d.id;
        let ok = match doing {
            Doing::Wander { path, pause } => path_ok(path) && in_range(*pause, LOOKOUT_TICKS),
            Doing::Join { with, path } => path_ok(path) && partner_ok(*with),
            Doing::Chat {
                with,
                left,
                pose,
                look,
            } => {
                partner_ok(*with)
                    && in_range(*left, CHAT_TICKS)
                    && sim.dwarves[with.0 as usize].chatting_with() == Some(d.id)
                    && pose_fits(d.pos, *pose, *look, &sim.dwarves[with.0 as usize])
            }
            Doing::Rest { left } => in_range(*left, REST_TICKS),
        };
        if !ok {
            return Err(
                "free time out of its bounds: a walk too long or off the world, a duration \
                 outside its range, or a partner who is not another dwarf chatting back, \
                 side by side in the same pose, the two looks fitting it",
            );
        }
    }
    Ok(())
}

/// True when a chat of the dwarf at `at` in `pose`, looking towards `look`, fits his partner
/// `other`'s: side by side, the same pose, and face to face each looking at the other, side by
/// side both looking the same way across the line joining them.
fn pose_fits(at: Pos, pose: ChatPose, look: Dir, other: &Dwarf) -> bool {
    let (Some(towards), Some((other_pose, other_look))) =
        (side_by_side(at, other.pos), other.chat_pose())
    else {
        return false;
    };
    other_pose == pose
        && match pose {
            ChatPose::FaceToFace => look == towards && other_look == towards.opposite(),
            ChatPose::SideBySide => {
                other_look == look && look != towards && look != towards.opposite()
            }
        }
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
