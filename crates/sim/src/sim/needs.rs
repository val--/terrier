//! Needs: hunger and sleep. Each dwarf has two gauges, full when he is fine, falling one a tick
//! while he is awake (hunger does not fall while he sleeps or eats). Below a gauge's low mark the need
//! takes his free-time slot: with no job, before any pastime (work still comes first). Below
//! its urgent mark it comes before work: he leaves his task or haul once his move or swing is
//! done (never mid-swing; the task is free again and keeps the hits he landed, `Task::progress`;
//! a carried item is put down where he is), and
//! assignment passes him by. Hunger is served before sleep. A dwarf eating or asleep keeps at it
//! until done. At empty he is starving or exhausted: no death yet, but he swings at
//! `SLOW_SWING_TICKS` instead of `DIG_HIT_TICKS` until it is served.
//!
//! Eating: he walks to the nearest ration he can reach (loose or stacked;
//! one ration on a cell is his from the start, `edible`, so two dwarves never count on one), to a
//! seat beside it (`seats`), takes it from there and eats `EAT_TICKS`, then his hunger is full.
//! On the stockpile or in a crate, he first carries it off to a free cell (`way_to_eat`).
//! So several eat at one pile, and it stays free for the haulers. With none to reach, he says so (`NoFood`)
//! and goes on working; he looks again every `FOOD_LOOK_TICKS`. With rations in reach but all
//! taken, a very hungry dwarf waits his turn: he looks again every tick, and nobody less hungry
//! takes a ration he could take (`plan_meal`). Sleeping: on the spot, or on the
//! nearest flat cell off the stockpile and off any task's blocks, until his gauge is full again;
//! a task ordered on his block later gets him up to lie down off it.
//!
//! The colony starts with `START_FOOD_DAYS` days of rations per dwarf (`place_start_food`), in
//! piles of `STACK_MAX` around where it arrives, its dwarves' gauges staggered (`stagger_gauges`).
//! Nothing makes more food yet. Nothing here draws from a random stream.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::free_time::Taken;
use super::stops::Room;
use super::tasks::{manhattan, order_blocks};
use super::{
    DIG_HIT_TICKS, DigJob, DigStage, Dwarf, DwarfId, Errand, Event, ItemKind, Job, STACK_MAX, Sim,
    TickReport,
};
use crate::path::{FOOD_PENALTY, PathSearch, SLEEPER_PENALTY, STEP_TICKS, moves};
use crate::world::{Dir, Pos};

/// The day the needs are set on: 10 minutes at 10 ticks a second, shorter than the one the player
/// sees (`day::DAY_TICKS`). The rates below are set on it: about three meals and one sleep a day.
pub const NEEDS_DAY_TICKS: u32 = 6000;
/// Hunger: full after a meal, empty this many awake ticks later. Low, a free dwarf eats (every
/// 1 500 awake ticks, three meals in the 4 800 awake ticks of a day); urgent, he leaves work for
/// it (a busy dwarf eats every 1 800 ticks), with time to walk about 75 flat cells before empty.
pub const HUNGER_FULL: u32 = 2400;
pub const HUNGER_LOW: u32 = 900;
pub const HUNGER_URGENT: u32 = 600;
/// Sleep: full on waking, empty this many awake ticks later; asleep it rises `SLEEP_GAIN` a tick
/// (a night of about 1 100 ticks, a fifth of a day). Low after 4 200 awake ticks, urgent after
/// 4 560: one sleep a day.
pub const SLEEP_FULL: u32 = 4800;
pub const SLEEP_LOW: u32 = 600;
pub const SLEEP_URGENT: u32 = 240;
pub const SLEEP_GAIN: u32 = 4;
/// Ticks a meal takes, standing beside the pile.
pub const EAT_TICKS: u32 = 50;
/// Ticks between two swings with a gauge empty: half as slow again as `DIG_HIT_TICKS`.
pub const SLOW_SWING_TICKS: u32 = DIG_HIT_TICKS * 3 / 2;
/// Meals a dwarf eats in a day, for food stocks counted in days.
pub const MEALS_PER_DAY: u32 = 3;
/// The starting food stock, in days for each starting dwarf.
pub const START_FOOD_DAYS: u32 = 5;
/// The journal warns when the food left falls to this many days for the colony.
pub const FOOD_LOW_DAYS: u32 = 1;
/// A hungry dwarf who found no ration to eat looks again this often.
const FOOD_LOOK_TICKS: u64 = 20;
/// A look for food plans a walk to the nearest of this many ration cells (by Manhattan
/// distance): the path search weighs every goal at every cell it opens.
const FOOD_GOALS: usize = 8;
/// What eating in a cell adds to the walk there, in the path search's ticks (`Sim::seats`): on the
/// ration's own cell, in the others' way; on the stockpile, on other items or in the place of an
/// idle dwarf who must step aside. So a dwarf goes a few cells round for a seat in nobody's way.
const SEAT_ON_FOOD: u32 = 40;
const SEAT_IN_THE_WAY: u32 = 16;
/// How many moves away a tired dwarf looks for a place to lie down out of the others' way (`Sim::berth`), and what he would rather walk than lie
/// where they have little room to go by, or with no wall beside him, in the path search's ticks.
const BERTH_STEPS: u32 = 30;
const CRAMPED: u32 = 25 * STEP_TICKS;
const NO_WALL: u32 = 4 * STEP_TICKS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Need {
    Hunger,
    Sleep,
}

/// How a gauge stands, from fine to empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NeedLevel {
    Fine,
    /// Below the low mark: served in his free time.
    Low,
    /// Below the urgent mark: served before work.
    Urgent,
    /// Starving or exhausted: he swings slower.
    Empty,
}

/// Why a hungry dwarf's last look found no ration to eat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoFood {
    /// Rations lie where he can walk, but each is someone else's (or its cell is held).
    Taken,
    /// No ration lies where he can walk.
    Unreachable,
}

/// A dwarf's gauges, full when fine. Saved with him, left out when both are full.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs {
    pub hunger: u32,
    pub sleep: u32,
    /// What his last look for food found, when it found nothing to eat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    no_food: Option<NoFood>,
}

impl Default for Needs {
    fn default() -> Self {
        Self {
            hunger: HUNGER_FULL,
            sleep: SLEEP_FULL,
            no_food: None,
        }
    }
}

impl Needs {
    pub fn level(&self, need: Need) -> NeedLevel {
        let (gauge, low, urgent) = match need {
            Need::Hunger => (self.hunger, HUNGER_LOW, HUNGER_URGENT),
            Need::Sleep => (self.sleep, SLEEP_LOW, SLEEP_URGENT),
        };
        match gauge {
            0 => NeedLevel::Empty,
            g if g < urgent => NeedLevel::Urgent,
            g if g < low => NeedLevel::Low,
            _ => NeedLevel::Fine,
        }
    }

    pub fn no_food(&self) -> Option<NoFood> {
        self.no_food
    }

    pub(super) fn is_full(&self) -> bool {
        *self == Self::default()
    }

    /// A gauge is empty: he swings slower.
    fn spent(&self) -> bool {
        self.hunger == 0 || self.sleep == 0
    }
}

/// Serving a need: a job, so nobody reassigns him while he eats or sleeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum NeedJob {
    /// Walks `path` to his seat, beside `food`, a cell where one ration is his (or in it:
    /// `Sim::seats`), then takes the ration from there, off the stockpile with it if that is where he
    /// is (`Sim::way_to_eat`: `food` is then his new seat), and eats it `left` more ticks (0 while he
    /// walks).
    Eat {
        food: Pos,
        path: VecDeque<Pos>,
        left: u32,
    },
    /// Walks `path` to where he sleeps, then sleeps (`asleep`) until his gauge is full.
    Sleep { path: VecDeque<Pos>, asleep: bool },
}

impl NeedJob {
    pub(super) fn path(&self) -> &VecDeque<Pos> {
        match self {
            NeedJob::Eat { path, .. } | NeedJob::Sleep { path, .. } => path,
        }
    }
}

impl Dwarf {
    pub fn needs(&self) -> &Needs {
        &self.needs
    }

    /// The cell the ration he eats came from, beside him or his own (his own too when he took it off
    /// the stockpile); `None` when he is not eating.
    pub fn meal_from(&self) -> Option<Pos> {
        self.rest_left().and(self.eating_at()).map(|(food, _)| food)
    }

    /// The ticks left of the meal or the sleep he is in, if nothing cuts it short; `None` in neither.
    pub fn rest_left(&self) -> Option<u32> {
        match &self.job {
            Some(Job::Need(NeedJob::Eat {
                left: left @ 1..,
                path,
                ..
            })) if path.is_empty() && self.step.is_none() => Some(*left),
            Some(Job::Need(NeedJob::Sleep { asleep: true, .. })) => {
                Some((SLEEP_FULL - self.needs.sleep).div_ceil(SLEEP_GAIN))
            }
            _ => None,
        }
    }

    /// The cell of his meal, and whether he has taken his ration.
    fn eating_at(&self) -> Option<(Pos, bool)> {
        match &self.job {
            Some(Job::Need(NeedJob::Eat { food, left, .. })) => Some((*food, *left > 0)),
            _ => None,
        }
    }
}

impl Sim {
    /// Turns needs on (the default) or off: a switch for the recorded games of `tests/tasks.rs`;
    /// the game keeps them on. Off, gauges stay full, nobody eats or sleeps, and no ration lies
    /// anywhere (the starting stock is taken away): the same orders give the same game as before
    /// needs existed. Not saved: a loaded game has them on.
    pub fn set_needs(&mut self, on: bool) {
        self.needs_off = !on;
        if on {
            return;
        }
        for d in &mut self.dwarves {
            d.needs = Needs::default();
            if matches!(d.job, Some(Job::Need(_))) {
                d.job = None;
            }
        }
        self.items.remove_kind(ItemKind::Ration);
        self.stops = Default::default();
    }

    pub fn needs_on(&self) -> bool {
        !self.needs_off
    }

    /// Sets dwarf `id`'s gauges, each at most full: for scripted runs (the debug shots); the game
    /// never calls it.
    pub fn set_gauges(&mut self, id: DwarfId, hunger: u32, sleep: u32) {
        let n = &mut self.dwarves[id.0 as usize].needs;
        n.hunger = hunger.min(HUNGER_FULL);
        n.sleep = sleep.min(SLEEP_FULL);
    }

    /// Rations in the colony (`supply`).
    pub fn rations(&self) -> u32 {
        self.supply(ItemKind::Ration)
    }

    /// How many of `kind` the colony has: on the ground, loose or stacked, and carried.
    pub fn supply(&self, kind: ItemKind) -> u32 {
        let carried = (self.dwarves.iter())
            .filter(|d| d.carrying() == Some(kind))
            .count() as u32;
        let lying: u32 = (self.items_on_ground())
            .filter(|&(_, k, _)| k == kind)
            .map(|(_, _, n)| n)
            .sum();
        carried + lying
    }

    /// How long the rations last, in the days the player sees (`day::DAY_TICKS`, longer than a need's day).
    pub fn food_days(&self) -> f64 {
        let meals =
            f64::from(MEALS_PER_DAY) * crate::day::DAY_TICKS as f64 / f64::from(NEEDS_DAY_TICKS);
        f64::from(self.rations()) / (self.dwarves.len().max(1) as f64 * meals)
    }

    /// Staggers a new colony's gauges, so its dwarves do not all get hungry, then tired, on one
    /// tick: of `n` dwarves, dwarf `i` starts `i / n` of the way down the first half of each
    /// gauge's way to low (hunger in id order, sleep the other way round, so the first hungry is
    /// the last tired). Nobody is low at the start; the first dwarf starts full. No random draw.
    pub(super) fn stagger_gauges(&mut self) {
        let n = self.dwarves.len() as u32;
        for (i, d) in self.dwarves.iter_mut().enumerate() {
            let i = i as u32;
            d.needs.hunger = HUNGER_FULL - (HUNGER_FULL - HUNGER_LOW) / 2 * i / n;
            d.needs.sleep = SLEEP_FULL - (SLEEP_FULL - SLEEP_LOW) / 2 * (n - 1 - i) / n;
        }
    }

    /// Puts the starting food stock down: `START_FOOD_DAYS` days of meals for `dwarves`, in piles
    /// of `STACK_MAX` on the cells nearest `at` (walking moves, breadth first) where a ration may
    /// lie, off the dwarves' cells, in rows with aisles between them (`in_aisle`): heaped, they shut the
    /// dwarves in, who walked through the crates and sat down in them. No random draw: the same world gives the same piles.
    pub(super) fn place_start_food(&mut self, at: Pos, dwarves: usize) {
        let mut left = dwarves as u32 * MEALS_PER_DAY * START_FOOD_DAYS;
        let mut cells = vec![at];
        let mut next = 0;
        while left > 0 && next < cells.len() {
            let c = cells[next];
            next += 1;
            let known = self.known.contains(c) && self.known.contains(c.down());
            let fits = self.items.fits(&self.world, c, ItemKind::Ration);
            // By a ramp too: it is often the only way up or down. And each with an aisle beside it.
            let in_the_way = in_aisle(at, c)
                || moves(&self.world, c)
                    .any(|(q, _)| self.world.ramp(q).is_some() || self.world.wind(q).is_some())
                || !moves(&self.world, c).any(|(q, _)| in_aisle(at, q));
            if known && fits && !in_the_way && !self.dwarves.iter().any(|d| d.pos == c) {
                for _ in 0..left.min(STACK_MAX) {
                    self.items.add_loose(c, ItemKind::Ration);
                }
                left = left.saturating_sub(STACK_MAX);
            }
            for (q, _) in moves(&self.world, c) {
                if !cells.contains(&q) {
                    cells.push(q);
                }
            }
        }
    }

    /// Each dwarf's gauges, one tick on, and the events of those that fell past urgent or to
    /// empty.
    pub(super) fn update_needs(&mut self, report: &mut TickReport) {
        if self.needs_off {
            return;
        }
        for d in &mut self.dwarves {
            let before = d.needs;
            let n = &mut d.needs;
            match &d.job {
                Some(Job::Need(NeedJob::Sleep { asleep: true, .. })) => {
                    n.sleep = (n.sleep + SLEEP_GAIN).min(SLEEP_FULL);
                }
                Some(Job::Need(NeedJob::Eat { left: 1.., .. })) => {
                    n.sleep = n.sleep.saturating_sub(1);
                }
                _ => {
                    n.hunger = n.hunger.saturating_sub(1);
                    n.sleep = n.sleep.saturating_sub(1);
                }
            }
            for need in [Need::Hunger, Need::Sleep] {
                let dwarf = d.id;
                match (before.level(need), d.needs.level(need)) {
                    (NeedLevel::Fine | NeedLevel::Low, NeedLevel::Urgent) => {
                        report.events.push(Event::NeedUrgent { dwarf, need });
                    }
                    (NeedLevel::Urgent, NeedLevel::Empty) => {
                        report.events.push(Event::NeedEmpty { dwarf, need });
                    }
                    _ => {}
                }
            }
        }
    }

    /// True when assignment must pass dwarf `i` by: a need of his is urgent and he can serve it,
    /// as far as he knows (or he looks for food again this tick). One waiting his turn at the
    /// food (`waits_for_food`) is given work between his `FOOD_LOOK_TICKS` looks: he leaves it
    /// when the food is his.
    pub(super) fn needs_first(&self, i: usize) -> bool {
        let n = &self.dwarves[i].needs;
        !self.needs_off
            && (n.level(Need::Sleep) >= NeedLevel::Urgent
                || (n.level(Need::Hunger) >= NeedLevel::Urgent
                    && (n.no_food.is_none() || self.food_look_due(i, 1))))
    }

    /// Whether one of dwarf `i`'s looks (every `FOOD_LOOK_TICKS`) fell due in the last `ticks` ticks,
    /// this one included.
    fn food_look_due(&self, i: usize, ticks: u32) -> bool {
        (self.tick + i as u64) % FOOD_LOOK_TICKS < u64::from(ticks)
    }

    /// True when dwarf `i`, hungry, looks for food now: when his last look found some, every
    /// tick while he waits his turn (`waits_for_food`: the food may be his on any tick, and the
    /// less hungry leave it to him), else every `FOOD_LOOK_TICKS`. A swing puts off to its end a look
    /// due meanwhile (`need_now` leaves him alone till then): one tick in six, or in nine when he is
    /// slow, his looks would seldom fall on it, or never on one block.
    fn looks_for_food(&self, i: usize) -> bool {
        let swing = self.swing_ticks(i);
        let between_swings = self.dwarves[i].ticks_to_next_hit() == Some(swing);
        let since = if between_swings { swing } else { 1 };
        self.dwarves[i].needs.no_food.is_none()
            || self.waits_for_food(i)
            || self.food_look_due(i, since)
    }

    /// True when dwarf `j` waits his turn at the food: very hungry, his last look found rations
    /// in reach but none for him (`NoFood::Taken`), and he is not eating or asleep. A hungrier
    /// waiter comes first (`plan_meal`).
    fn waits_for_food(&self, j: usize) -> bool {
        let d = &self.dwarves[j];
        d.needs.no_food == Some(NoFood::Taken)
            && d.needs.level(Need::Hunger) >= NeedLevel::Urgent
            && !matches!(d.job, Some(Job::Need(_)))
    }

    /// Ticks between dwarf `i`'s swings: slower when a gauge of his is empty.
    pub(super) fn swing_ticks(&self, i: usize) -> u32 {
        if self.dwarves[i].needs.spent() {
            SLOW_SWING_TICKS
        } else {
            DIG_HIT_TICKS
        }
    }

    /// Dwarf `i`, between two moves or swings, turns to a need when one calls: below low with no
    /// job and no pastime under way, below urgent whatever he does (unless he serves a need
    /// already, or his pickaxe is up: mid-swing, not holding his last hit while a dwarf is on the
    /// block, which may last a meal). Urgent sleep first, even on his way to eat (hunger stops
    /// while he sleeps: a long walk to the food never empties his sleep); then hunger, when he
    /// finds a ration to eat; then sleep.
    pub(super) fn need_now(&mut self, i: usize, report: &mut TickReport) {
        if self.needs_off {
            return;
        }
        let d = &self.dwarves[i];
        let sleep_first = d.needs.level(Need::Sleep) >= NeedLevel::Urgent;
        let free = match &d.job {
            Some(Job::Need(NeedJob::Eat { left: 0, .. })) if sleep_first => false,
            Some(Job::Need(_)) => return,
            Some(Job::Dig(DigJob {
                stage:
                    DigStage::Digging {
                        until_next,
                        waiting: false,
                        ..
                    },
                ..
            })) if *until_next < self.swing_ticks(i) => return,
            Some(_) => false,
            None => d.doing.is_none(),
        };
        let calls = |level: NeedLevel| {
            level
                >= if free {
                    NeedLevel::Low
                } else {
                    NeedLevel::Urgent
                }
        };
        let hungry = calls(d.needs.level(Need::Hunger));
        let tired = calls(d.needs.level(Need::Sleep));
        let mut job = None;
        if sleep_first {
            job = self.plan_sleep(i).map(|j| (Need::Sleep, j));
        } else if hungry && self.looks_for_food(i) {
            job = self.plan_meal(i, report).map(|j| (Need::Hunger, j));
        }
        if job.is_none() && tired && !sleep_first {
            job = self.plan_sleep(i).map(|j| (Need::Sleep, j));
        }
        let Some((need, job)) = job else { return };
        let dwarf = self.dwarves[i].id;
        match self.dwarves[i].job.take() {
            Some(Job::Dig(dig)) => {
                self.keep_progress(&dig);
                report.items_changed |= dig.stone;
                self.lay_down(i, Some(&dig));
                report.events.push(Event::TaskLeft {
                    order: dig.order,
                    dwarf,
                    need,
                });
            }
            Some(Job::Haul(haul)) if haul.carrying => {
                self.items
                    .drop_at(&self.world, self.dwarves[i].pos, haul.kind);
                report.items_changed = true;
            }
            _ => {}
        }
        self.end_free_time(i);
        self.dwarves[i].job = Some(Job::Need(job));
        self.stops.sync(i, &self.dwarves[i]);
    }

    /// How many rations lie in `cell`, loose or stacked.
    pub(super) fn rations_at(&self, cell: Pos) -> u32 {
        self.lying_at(cell, ItemKind::Ration)
    }

    /// What walking through a cell adds to a walk, work or free time: `FOOD_PENALTY` where food
    /// lies, so that dwarves go round the crates, `SLEEPER_PENALTY` where one sleeps, whom they go round too; nothing with the
    /// route preference off.
    pub(super) fn through_food(&self) -> impl Fn(Pos) -> u32 + use<> {
        let crates: BTreeSet<Pos> = (self.items_on_ground())
            .filter(|&(_, k, _)| k == ItemKind::Ration && !self.plain_routes)
            .map(|(cell, _, _)| cell)
            .collect();
        let beds: BTreeSet<Pos> = (self.sleepers()).filter(|_| !self.plain_routes).collect();
        move |p| {
            FOOD_PENALTY * u32::from(crates.contains(&p))
                + SLEEPER_PENALTY * u32::from(beds.contains(&p))
        }
    }

    /// The cells where dwarves sleep.
    fn sleepers(&self) -> impl Iterator<Item = Pos> + '_ {
        (self.dwarves.iter())
            .filter(|d| matches!(d.job, Some(Job::Need(NeedJob::Sleep { asleep: true, .. }))))
            .map(|d| d.pos)
    }

    /// The rest of dwarf `i`'s walk, `path`, round whoever fell asleep on it since he set out (`SLEEPER_PENALTY`); as it was with nobody
    /// near ahead, or no better way.
    pub(super) fn round_sleepers(&mut self, i: usize, path: Vec<Pos>) -> Vec<Pos> {
        /// He sees them from this many steps.
        const AHEAD: usize = 4;
        let near = &path[..path.len().saturating_sub(1).min(AHEAD)];
        if self.plain_routes || near.is_empty() || !self.sleepers().any(|p| near.contains(&p)) {
            return path;
        }
        let goal = *path.last().expect("not empty");
        self.walk_to_goal(i, goal).map_or(path, Vec::from)
    }

    /// Rations of `cell` nobody counts on: neither a hauler on his way to it nor a dwarf on his
    /// way to eat it.
    fn edible(&self, cell: Pos) -> u32 {
        let eaters = (self.dwarves.iter())
            .filter(|d| d.eating_at() == Some((cell, false)))
            .count() as u32;
        self.rations_at(cell)
            .saturating_sub(self.fetching(cell, ItemKind::Ration) + eaters)
    }

    /// How many loose `kind` in `cell` a new haul may count on: those no hauler fetches, and for
    /// rations, none a dwarf on his way to eat counts on (haulers take loose ones, eaters take
    /// from the stack first).
    pub(super) fn haulable(&self, cell: Pos, kind: ItemKind) -> u32 {
        let loose = (self.items.loose_count(cell, kind)).saturating_sub(self.fetching(cell, kind));
        match kind {
            ItemKind::Ration => loose.min(self.edible(cell)),
            _ => loose,
        }
    }

    /// Where dwarf `i` can eat a ration of `food`, and what each seat costs (`SEAT_ON_FOOD`,
    /// `SEAT_IN_THE_WAY`): the flat cells one walk or ramp away from it, whence he reaches it, and
    /// its own; known, and held by no other dwarf but idle ones, who make room when he arrives
    /// (`would_make_room`, as for a worker's spot). So several eat at one pile, and haulers get to
    /// it. Off any task's blocks (its digger would hold his last hit through the meal) unless
    /// `on_tasks`: then only those, while nobody works on the task.
    fn seats(&self, food: Pos, i: usize, taken: &Taken, on_tasks: bool) -> Vec<(Pos, u32)> {
        let beside = moves(&self.world, food)
            .filter(|&(p, kind)| !kind.is_climb() && !kind.is_ladder() && self.flat(p))
            .map(|(p, _)| p);
        beside
            .chain([food])
            .filter(|&p| {
                self.known.contains(p)
                    && self.known.contains(p.down())
                    && taken.on_task(p) == on_tasks
                    && !(on_tasks && self.worked(p))
                    && self.would_make_room(p, i)
            })
            .map(|p| {
                let in_the_way = self.in_stockpile(p)
                    || self.rations_at(p) > 0
                    || self.items.other_kind_at(p, ItemKind::Ration)
                    || self.stops.held_by_other(p, i);
                // In a crate, be it the next one to the ration's.
                let on_food = p == food || (!self.plain_routes && self.rations_at(p) > 0);
                let cost = match on_food {
                    true => SEAT_ON_FOOD,
                    false if in_the_way => SEAT_IN_THE_WAY,
                    false => 0,
                };
                (p, cost)
            })
            .collect()
    }

    /// The way of dwarf `i`, his ration in hand, to the nearest free cell off the stockpile and the
    /// food, where he eats it; `None` when he can eat where he is, or has nowhere to go.
    fn way_to_eat(&self, i: usize) -> Option<VecDeque<Pos>> {
        if self.plain_routes || self.standable(self.dwarves[i].pos) {
            return None;
        }
        self.walk_to(i, |_, _| true)
            .or_else(|| self.walk_off_food(i))
    }

    /// True when a dwarf has the task that changes block `c` or the one under it.
    fn worked(&self, c: Pos) -> bool {
        self.dwarves
            .iter()
            .any(|d| matches!(&d.job, Some(Job::Dig(j)) if j.target == c || j.target == c.down()))
    }

    /// The walk of dwarf `i` to the nearest seat (`seats`) by a ration he can eat: one nobody
    /// counts on, in his region, and that no hungrier dwarf waiting his turn in his region
    /// (`waits_for_food`; hungrier: a lower gauge, then a lower id) could take instead. So the
    /// hungriest waiter eats first, and the merely hungry, who look whenever their free time
    /// allows, never beat a very hungry one to the last ration. A very hungry one with no other
    /// seat takes one on a task's block nobody works on: it may be one nobody can do, and he
    /// would starve beside the food. `None`, and why (`NoFood`, told once when none lies within
    /// his reach), when there is none.
    fn plan_meal(&mut self, i: usize, report: &mut TickReport) -> Option<NeedJob> {
        let at = self.dwarves[i].pos;
        let reaches = self.take_reaches();
        let region = reaches.iter().find(|r| r.contains(at));
        let mut cells: Vec<Pos> = (self.items_on_ground())
            .filter(|&(c, k, _)| k == ItemKind::Ration && region.is_some_and(|r| r.contains(c)))
            .map(|(c, ..)| c)
            .collect();
        let me = (self.dwarves[i].needs.hunger, i);
        let first: Vec<usize> = (0..self.dwarves.len())
            .filter(|&j| {
                j != i
                    && (self.dwarves[j].needs.hunger, j) < me
                    && self.waits_for_food(j)
                    && region.is_some_and(|r| r.contains(self.dwarves[j].pos))
            })
            .collect();
        let lying = !cells.is_empty();
        cells.sort_unstable_by_key(|&c| (manhattan(at, c), c));
        cells.dedup();
        cells.retain(|&c| self.edible(c) > 0);
        let taken = self.taken_cells();
        let very = self.dwarves[i].needs.level(Need::Hunger) >= NeedLevel::Urgent;
        // Each seat with its cost and its ration's cell, the cheapest when it is beside several.
        let mut seats: BTreeMap<Pos, (u32, Pos)> = BTreeMap::new();
        for on_tasks in [false, true] {
            if !seats.is_empty() || (on_tasks && !very) {
                break;
            }
            let mut near = 0;
            for &c in &cells {
                let mut mine = self.seats(c, i, &taken, on_tasks);
                mine.retain(|&(p, _)| region.is_some_and(|r| r.contains(p)));
                let left_to_first =
                    (first.iter()).any(|&j| !self.seats(c, j, &taken, on_tasks).is_empty());
                if mine.is_empty() || left_to_first {
                    continue;
                }
                for (p, cost) in mine {
                    let best = seats.entry(p).or_insert((cost, c));
                    *best = (*best).min((cost, c));
                }
                near += 1;
                if near == FOOD_GOALS {
                    break;
                }
            }
        }
        self.keep_reaches(reaches);
        let goals: Vec<(Pos, u32)> = seats.iter().map(|(&p, &(cost, _))| (p, cost)).collect();
        let cost = self.work_move_cost();
        let through = self.through_food();
        let path = (self.walk_paths.0).find_best(&self.world, at, &goals, cost, through);
        let dwarf = self.dwarves[i].id;
        let needs = &mut self.dwarves[i].needs;
        let Some(path) = path else {
            let why = if lying {
                NoFood::Taken
            } else {
                NoFood::Unreachable
            };
            if why == NoFood::Unreachable && needs.no_food != Some(why) {
                report.events.push(Event::NoFood { dwarf });
            }
            needs.no_food = Some(why);
            return None;
        };
        needs.no_food = None;
        let seat = path.last().copied().unwrap_or(at);
        Some(NeedJob::Eat {
            food: seats[&seat].1,
            path: path.into(),
            left: 0,
        })
    }

    /// Where dwarf `i` sleeps: his own cell when it is flat, off the stockpile, off any task's
    /// blocks, with no food on it (a sleeper holds his cell all night: the others could not eat
    /// there) and no other dwarf on his way to stop there; else the nearest such cell within a
    /// free-time walk; before all that, a cell out of the others' way (`berth`), even when his own would do; with none, where he stands. Never on a cell another dwarf holds (`stops`:
    /// one walking to eat there, say): from one, as from a task's block, he steps aside as an
    /// idle dwarf would (`room_for`), so neither the eater nor a digger waits out his night.
    /// `None` when he stands on a cell another holds with nowhere to step to: he stays awake.
    fn plan_sleep(&mut self, i: usize) -> Option<NeedJob> {
        let mut paths = std::mem::take(&mut self.walk_paths);
        let job = self.sleep_with(i, &mut paths.0);
        self.walk_paths = paths;
        job
    }

    /// `plan_sleep`, its path search on `paths`.
    fn sleep_with(&self, i: usize, paths: &mut PathSearch) -> Option<NeedJob> {
        let at = self.dwarves[i].pos;
        let taken = self.taken_cells();
        let bed = |p: Pos| !self.in_stockpile(p) && self.rations_at(p) == 0;
        let held = self.stops.held_by_other(at, i);
        let here = self.flat(at) && !taken.on_task(at) && bed(at) && !held;
        let aside = || match self.room_for(i)? {
            Room::Step(to, _) => Some(VecDeque::from([to])),
            Room::Walk(path) => Some(path),
        };
        // Out of the way of the others, if there is such a place near him.
        let away = (!self.plain_routes && !(here && self.roomy(at)))
            .then(|| self.berth(i, &taken, paths))
            .flatten();
        let path = if let Some(path) = away {
            path
        } else if here {
            VecDeque::new()
        } else {
            let found = (self.walk_to(i, |p, _| bed(p)))
                .or_else(|| (held || taken.on_task(at)).then(aside).flatten());
            match found {
                Some(path) => path,
                None if held => return None,
                None => VecDeque::new(),
            }
        };
        Some(NeedJob::Sleep {
            path,
            asleep: false,
        })
    }

    /// The way to the best place to lie down within `BERTH_STEPS` moves of dwarf `i`, never in a passage: near him, with room for the others
    /// to go by (`roomy`), and against a wall.
    fn berth(&self, i: usize, taken: &Taken, paths: &mut PathSearch) -> Option<VecDeque<Pos>> {
        let at = self.dwarves[i].pos;
        let mut seen = BTreeSet::from([at]);
        let mut edge = vec![at];
        let mut goals = Vec::new();
        for _ in 0..=BERTH_STEPS {
            let mut next = Vec::new();
            for p in edge {
                if self.free_spot(p, taken, i) && !self.in_stockpile(p) && !self.passage(p) {
                    let walled = Dir::ALL
                        .into_iter()
                        .any(|d| self.world.is_full(d.step(p, 0)));
                    let worse =
                        if self.roomy(p) { 0 } else { CRAMPED } + if walled { 0 } else { NO_WALL };
                    goals.push((p, worse));
                }
                for (q, kind) in moves(&self.world, p) {
                    if !kind.is_climb() && !taken.on_task(q) && seen.insert(q) {
                        next.push(q);
                    }
                }
            }
            edge = next;
        }
        let through = self.through_food();
        let weigh = |q: Pos| through(q) + if taken.on_task(q) { CRAMPED } else { 0 };
        paths
            .find_best(&self.world, at, &goals, self.work_move_cost(), weigh)
            .map(VecDeque::from)
    }

    /// Whether one who lies in `p` leaves the others room to go by: not in a passage, nor in one two wide, nor before a door, nor by the foot
    /// or the head of a way up.
    fn roomy(&self, p: Pos) -> bool {
        let w = &self.world;
        let full = |x, z| w.is_full(p.offset(x, 0, z));
        let two_wide = (full(-1, 0) && full(2, 0))
            || (full(-2, 0) && full(1, 0))
            || (full(0, -1) && full(0, 2))
            || (full(0, -2) && full(0, 1));
        let by_a_door = Dir::ALL.into_iter().any(|d| {
            let (x, z) = d.delta();
            !full(x, z) && full(x + z, z + x) && full(x - z, z - x)
        });
        let by_a_way_up = (-2..=2).any(|z| {
            (-2..=2).any(|x| {
                (-1..=0).any(|dy| {
                    let q = p.offset(x, dy, z);
                    w.ramp(q).is_some() || w.wind(q).is_some() || w.is_ladder(q)
                })
            })
        });
        !self.passage(p) && !two_wide && !by_a_door && !by_a_way_up
    }

    /// Whether the others go by the cell `p`: between two walls, or beside a slope, stairs or a ladder.
    fn passage(&self, p: Pos) -> bool {
        let w = &self.world;
        let beside = |x, z| p.offset(x, 0, z);
        let shut = |a: Pos, b: Pos| w.is_full(a) && w.is_full(b);
        shut(beside(1, 0), beside(-1, 0))
            || shut(beside(0, 1), beside(0, -1))
            || Dir::ALL.into_iter().any(|d| {
                let q = d.step(p, 0);
                (-1..=0).any(|dy| {
                    let q = q.offset(0, dy, 0);
                    w.ramp(q).is_some() || w.wind(q).is_some() || w.is_ladder(q)
                })
            })
    }

    /// One tick of dwarf `i` serving a need, `job` (out of his record): the next move, taking the
    /// ration as he arrives at his seat, eating, falling asleep at the end of his walk, sleeping.
    /// `None` once done, or given up (the way was cut, the ration is gone): he looks again.
    pub(super) fn need(
        &mut self,
        i: usize,
        job: NeedJob,
        report: &mut TickReport,
    ) -> Option<NeedJob> {
        let at = self.dwarves[i].pos;
        match job {
            // His ration in hand, off the stockpile.
            NeedJob::Eat {
                food,
                mut path,
                left,
            } if left > 0 && !path.is_empty() => {
                if self.step_along(i, &mut path, Errand::Eat) {
                    return Some(NeedJob::Eat { food, path, left });
                }
                // The way was cut: he puts it down and looks again.
                self.items.drop_at(&self.world, at, ItemKind::Ration);
                report.items_changed = true;
                None
            }
            NeedJob::Eat { food, path, left } if left > 0 => {
                if left > 1 {
                    return Some(NeedJob::Eat {
                        food,
                        path,
                        left: left - 1,
                    });
                }
                self.dwarves[i].needs.hunger = HUNGER_FULL;
                None
            }
            NeedJob::Eat { food, path, .. } if path.is_empty() => {
                // His way to the ration may have changed since he chose his seat.
                if at != food && !moves(&self.world, at).any(|(p, _)| p == food) {
                    return None;
                }
                self.take_ration(food)?;
                report.items_changed = true;
                let dwarf = self.dwarves[i].id;
                report.events.push(Event::Eating { dwarf, at: food });
                let left = self.rations();
                let mark = self.dwarves.len() as u32 * MEALS_PER_DAY * FOOD_LOW_DAYS;
                if left == 0 || (left + 1 > mark && left <= mark) {
                    report.events.push(Event::FoodLow { rations: left });
                }
                let path = self.way_to_eat(i).unwrap_or_default();
                Some(NeedJob::Eat {
                    food: path.back().copied().unwrap_or(food),
                    path,
                    left: EAT_TICKS,
                })
            }
            NeedJob::Eat { food, mut path, .. } => {
                if !self.step_along(i, &mut path, Errand::Eat) {
                    let seat = path.back().copied()?;
                    path = self.walk_to_goal(i, seat)?;
                    if !self.step_along(i, &mut path, Errand::Eat) {
                        return None;
                    }
                }
                Some(NeedJob::Eat {
                    food,
                    path,
                    left: 0,
                })
            }
            // A task come to change the block he lies on: he gets up and lies down off it, as an
            // idle dwarf steps aside, so its digger does not wait out his night (with nowhere
            // to go, he sleeps on). Only a task whose target is within two blocks of his cell can
            // change it or the block under it (`order_blocks`: its target and the block over it),
            // so tasks far off (a room waiting for its entrance) cost no list of blocks each tick.
            NeedJob::Sleep { asleep: true, .. } => {
                let near = (self.tasks.iter()).filter(|t| manhattan(t.target, at) <= 2);
                if near
                    .flat_map(|t| order_blocks(&self.world, t.target, t.kind))
                    .any(|b| b == at || b == at.down())
                {
                    // Very hungry by now and no longer so tired, he goes to eat first: moved from
                    // bed to bed, he starved (seed 99 with 12 dwarves).
                    let needs = &self.dwarves[i].needs;
                    if !self.plain_routes
                        && needs.level(Need::Hunger) >= NeedLevel::Urgent
                        && needs.level(Need::Sleep) < NeedLevel::Urgent
                        && needs.no_food.is_none()
                    {
                        return None;
                    }
                    if let Some(elsewhere) = self.plan_sleep(i)
                        && !elsewhere.path().is_empty()
                    {
                        return Some(elsewhere);
                    }
                }
                (self.dwarves[i].needs.sleep < SLEEP_FULL).then_some(NeedJob::Sleep {
                    path: VecDeque::new(),
                    asleep: true,
                })
            }
            NeedJob::Sleep { mut path, .. } => {
                let asleep = path.is_empty();
                if !asleep && !self.step_along(i, &mut path, Errand::Sleep) {
                    return None;
                }
                Some(NeedJob::Sleep { path, asleep })
            }
        }
    }

    /// Takes a ration from `cell`, from its stack first: `None` when there is none.
    fn take_ration(&mut self, cell: Pos) -> Option<()> {
        if let Some(Some((ItemKind::Ration, _))) = self.items.stack(cell) {
            self.items.take_from_stack(cell);
        } else if self.items.loose_count(cell, ItemKind::Ration) > 0 {
            self.items.take_loose(cell, ItemKind::Ration);
        } else {
            return None;
        }
        Some(())
    }

    /// The rations of `cell` fell: dwarves on their way to eat them look again (`need_now`), as
    /// the cell they landed in may be another dwarf's stop.
    pub(super) fn rations_fell(&mut self, cell: Pos) {
        for i in 0..self.dwarves.len() {
            if let Some(Job::Need(NeedJob::Eat { food, left: 0, .. })) = &self.dwarves[i].job
                && *food == cell
            {
                self.dwarves[i].job = None;
                self.stops.sync(i, &self.dwarves[i]);
            }
        }
    }

    /// What dwarf `d`'s gauges say, in the HUD's words, when one is low: `hungry`, `very tired`,
    /// `starving, no food he can reach, works slower`. `None` when he is fine.
    pub fn needs_text(&self, d: &Dwarf) -> Option<String> {
        let n = &d.needs;
        let mut parts: Vec<&str> = Vec::new();
        for (need, words) in [
            (Need::Hunger, ["hungry", "very hungry", "starving"]),
            (Need::Sleep, ["tired", "very tired", "exhausted"]),
        ] {
            match n.level(need) {
                NeedLevel::Fine => {}
                NeedLevel::Low => parts.push(words[0]),
                NeedLevel::Urgent => parts.push(words[1]),
                NeedLevel::Empty => parts.push(words[2]),
            }
            if need == Need::Hunger && n.level(need) > NeedLevel::Fine {
                match n.no_food {
                    Some(NoFood::Unreachable) => parts.push("no food he can reach"),
                    Some(NoFood::Taken) => parts.push("the food in reach is taken"),
                    None => {}
                }
            }
        }
        if n.spent() {
            parts.push("works slower");
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The journal's line for an event the sim words itself: needs and food, a ladder stopped
    /// (`ladder_stopped_line`); `None` for the others.
    pub fn journal_line(&self, event: &Event) -> Option<String> {
        let name = |id: DwarfId| self.dwarves[id.0 as usize].name.as_str();
        Some(match *event {
            Event::NeedUrgent { dwarf, need } => match need {
                Need::Hunger => format!("{} is very hungry", name(dwarf)),
                Need::Sleep => format!("{} is very tired", name(dwarf)),
            },
            Event::NeedEmpty { dwarf, need } => match need {
                Need::Hunger => format!("{} is starving: he works slower", name(dwarf)),
                Need::Sleep => format!("{} is exhausted: he works slower", name(dwarf)),
            },
            Event::NoFood { dwarf } => format!("{} is hungry and can reach no food", name(dwarf)),
            Event::FoodLow { rations: 0 } => "The food has run out".to_owned(),
            Event::FoodLow { rations } => format!("Food running low: {rations} rations left"),
            Event::LadderStopped { .. } => return self.ladder_stopped_line(event),
            Event::RoomReplanned { access, .. } => {
                let by = match access {
                    Some(super::Access::Ladder) => ", with a ladder",
                    Some(super::Access::Stairs) => ", with stairs",
                    Some(super::Access::Spiral | super::Access::OldSpiral) => ", with a spiral",
                    None => "",
                };
                format!("Something in the way of a room: it is planned again{by}")
            }
            _ => return None,
        })
    }
}

/// Whether `cell` is kept free of the starting food laid out around `at`: one row in three and one column in
/// five, so each crate has a free cell beside it.
fn in_aisle(at: Pos, cell: Pos) -> bool {
    (cell.z - at.z).rem_euclid(3) == 0 || (cell.x - at.x).rem_euclid(5) == 0
}

/// True when `seat` touches `food` or is it: a dwarf there reaches a ration in it.
fn at_hand(seat: Pos, food: Pos) -> bool {
    let (x, z) = ((seat.x - food.x).abs(), (seat.z - food.z).abs());
    x + z <= 1 && (seat.y - food.y).abs() <= x + z
}

/// What `load_json` checks of the needs: gauges and meals within their bounds, a meal eaten
/// standing beside its ration's cell or in it, the walk to it ending there, a sleep slept lying still, and no
/// ration counted on twice (by haulers fetching loose ones, eaters on their way).
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    for d in &sim.dwarves {
        let n = &d.needs;
        if n.hunger > HUNGER_FULL || n.sleep > SLEEP_FULL {
            return Err("a need gauge above full");
        }
        if let Some(Job::Need(job)) = &d.job {
            let world = &sim.world;
            let ok = job.path().iter().all(|&p| world.in_bounds(p))
                && match job {
                    NeedJob::Eat { food, left, .. } => *left <= EAT_TICKS && world.in_bounds(*food),
                    NeedJob::Sleep { path, asleep } => !asleep || path.is_empty(),
                };
            if !ok {
                return Err("a meal or a sleep out of its bounds");
            }
            let still = d.step.is_none();
            let in_place = match job {
                NeedJob::Eat { left, food, path } => {
                    at_hand(d.stop(), *food)
                        && (still || *left == 0 || !path.is_empty() || d.stop() == *food)
                }
                NeedJob::Sleep { asleep, .. } => still || !asleep,
            };
            if !in_place {
                return Err(
                    "a meal or a sleep out of place: eating away from the ration or on the \
                     move, a walk to eat ending elsewhere, asleep on the move",
                );
            }
        }
        // `edible` leaves out the eaters and haulers counting on a cell's rations.
        if let Some((food, false)) = d.eating_at() {
            let eaters = (sim.dwarves.iter())
                .filter(|o| o.eating_at() == Some((food, false)))
                .count() as u32;
            if eaters + sim.fetching(food, ItemKind::Ration) > sim.rations_at(food) {
                return Err("rations counted on by more dwarves than lie there");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gauges(hunger: u32, sleep: u32) -> Needs {
        Needs {
            hunger,
            sleep,
            no_food: None,
        }
    }

    #[test]
    fn each_mark_starts_its_level() {
        let h = |g| gauges(g, SLEEP_FULL).level(Need::Hunger);
        assert_eq!(h(HUNGER_FULL), NeedLevel::Fine);
        assert_eq!(h(HUNGER_LOW), NeedLevel::Fine);
        assert_eq!(h(HUNGER_LOW - 1), NeedLevel::Low);
        assert_eq!(h(HUNGER_URGENT), NeedLevel::Low);
        assert_eq!(h(HUNGER_URGENT - 1), NeedLevel::Urgent);
        assert_eq!(h(1), NeedLevel::Urgent);
        assert_eq!(h(0), NeedLevel::Empty);
        let s = |g| gauges(HUNGER_FULL, g).level(Need::Sleep);
        assert_eq!(s(SLEEP_LOW), NeedLevel::Fine);
        assert_eq!(s(SLEEP_LOW - 1), NeedLevel::Low);
        assert_eq!(s(SLEEP_URGENT - 1), NeedLevel::Urgent);
        assert_eq!(s(0), NeedLevel::Empty);
        assert!(gauges(0, SLEEP_FULL).spent() && gauges(HUNGER_FULL, 0).spent());
        assert!(!gauges(1, 1).spent() && Needs::default().is_full());
    }

    /// The day the rates are set on: about three meals and one sleep, for a dwarf who serves
    /// his needs when they get low (free) or urgent (busy). Walks to the food are left out.
    #[test]
    fn a_day_holds_about_three_meals_and_one_sleep() {
        for (low, urgent) in [(HUNGER_LOW, SLEEP_LOW), (HUNGER_URGENT, SLEEP_URGENT)] {
            let awake = SLEEP_FULL - urgent;
            let night = (SLEEP_FULL - urgent).div_ceil(SLEEP_GAIN);
            let sleeps = NEEDS_DAY_TICKS as f32 / (awake + night) as f32;
            let awake_a_day = NEEDS_DAY_TICKS as f32 * awake as f32 / (awake + night) as f32;
            let meals = awake_a_day / (HUNGER_FULL - low + EAT_TICKS) as f32;
            assert!((0.9..1.3).contains(&sleeps), "{sleeps} sleeps a day");
            assert!((2.4..3.5).contains(&meals), "{meals} meals a day");
        }
    }
}
