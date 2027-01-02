//! Berries: the one food the colony finds for itself, without an order. One bush of the meadow in three bears them (`wild::bears`).
//!
//! A dwarf with nothing else to do (no task, no haul, neither hungry nor tired) goes to the nearest ripe bush while the colony has less food than it began with
//! (`STORED_DAYS`), and picks it from a cell beside. Once the food is low (`FOOD_LOW_DAYS`, when the journal warns), that comes before work
//! too, for half of the dwarves at most. A bush gives one ration; bare then, it bears again `BERRIES_GROW_TICKS` later.
//!
//! He brings it to the food: a stack of the stockpile, else the crate with room nearest the colony's start, else a new one there. It is
//! a ration from then on, like any other.
//!
//! A bush is not kept: it is read from its place and the blocks (`Sim::ripe`), and shows in the 3D view by the same rule. Only those picked
//! are, until they bear again. Two dwarves never go for one bush, nor for one place in a crate: both are read from their jobs.

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::dwarf::{Dwarf, Job};
use super::needs::{FOOD_LOW_DAYS, HUNGER_URGENT, MEALS_PER_DAY, Need, NeedLevel, START_FOOD_DAYS};
use super::tasks::{manhattan, order_blocks};
use super::{Errand, ItemKind, STACK_MAX, Sim, TickReport};
use crate::path::{Reach, STEP_TICKS, moves};
use crate::wild::{Wild, bears, is_open_grass, on_a_way, wild};
use crate::world::Pos;

/// How long a dwarf takes to pick a bush.
pub const PICK_TICKS: u32 = 40;
/// How long a bush picked stays bare: a day.
pub const BERRIES_GROW_TICKS: u64 = crate::day::DAY_TICKS;
/// The food they store, in days of meals (`NEEDS_DAY_TICKS`): as much as a colony begins with.
pub const STORED_DAYS: u32 = START_FOOD_DAYS;
/// No dwarf goes farther than this for berries, as the crow flies.
const FARTHEST: u32 = 64;
/// There and back, and the detours: this many times the way as the crow flies.
const WALKS: u32 = 3;
/// He walks to the nearest of this many bushes (by Manhattan distance), as for a meal.
const BUSHES: usize = 8;
/// A new crate goes within this many cells looked at from the colony's start.
const CRATE_CELLS: usize = 2000;

/// A dwarf gathering food.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum BerryJob {
    /// Walks `path` to a cell beside `bush` (the cell it grows in), then picks it, `left` more ticks.
    Pick {
        bush: Pos,
        path: VecDeque<Pos>,
        left: u32,
    },
    /// Brings them to the crate in `to`.
    Bring { to: Pos, path: VecDeque<Pos> },
}

impl BerryJob {
    pub(super) fn path(&self) -> &VecDeque<Pos> {
        match self {
            BerryJob::Pick { path, .. } | BerryJob::Bring { path, .. } => path,
        }
    }
}

/// The bushes as they are: those picked, and where they may be.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Bushes {
    /// The bushes picked and when, the first picked first.
    picked: VecDeque<(Pos, u64)>,
    /// The columns where a bush that bears may grow, found once: the world's size does not change. Not saved.
    #[serde(skip)]
    columns: Vec<(i32, i32)>,
    /// The bushes that bear as the blocks are, and the world's stamp they were read from. Not saved.
    #[serde(skip)]
    standing: Option<(u64, Vec<Pos>)>,
    /// Nobody picks: a test switch (`set_berries`). Not saved.
    #[serde(skip)]
    off: bool,
}

/// What is not saved does not count.
impl PartialEq for Bushes {
    fn eq(&self, other: &Self) -> bool {
        self.picked == other.picked
    }
}

impl Bushes {
    /// None is picked: nothing to save.
    pub(super) fn all_bear(&self) -> bool {
        self.picked.is_empty()
    }
}

impl Dwarf {
    pub(super) fn berry_job(&self) -> Option<&BerryJob> {
        match &self.job {
            Some(Job::Berries(job)) => Some(job),
            _ => None,
        }
    }

    /// The bush he picks now, standing beside it.
    pub fn picks(&self) -> Option<Pos> {
        match self.berry_job() {
            Some(BerryJob::Pick { bush, path, .. }) if path.is_empty() && self.step.is_none() => {
                Some(*bush)
            }
            _ => None,
        }
    }

    /// Whether he carries berries.
    pub fn carries_berries(&self) -> bool {
        matches!(self.berry_job(), Some(BerryJob::Bring { .. }))
    }
}

impl Sim {
    /// Turns the picking of berries on (the default) or off: a switch for the games of `tests/` recorded before it. Not saved.
    pub fn set_berries(&mut self, on: bool) {
        self.bushes.off = !on;
    }

    pub fn berries_on(&self) -> bool {
        !self.bushes.off
    }

    /// Whether the bush that may grow in `cell` was picked and bears nothing yet.
    pub fn picked(&self, cell: Pos) -> bool {
        self.bushes.picked.iter().any(|&(p, _)| p == cell)
    }

    /// Whether a bush full of berries stands in `cell`, as the colony sees it: none shows where something is ordered, stored or lying.
    pub fn ripe(&self, cell: Pos) -> bool {
        self.grows_berries(cell) && !self.picked(cell)
    }

    fn grows_berries(&self, cell: Pos) -> bool {
        let block = cell.down();
        self.world.in_bounds(block)
            && wild(block) == Some(Wild::Bush)
            && bears(block)
            && self.has_open_bush(cell)
            && self.is_clear(cell)
    }

    /// Whether the blocks leave the bush of `cell` be.
    fn has_open_bush(&self, cell: Pos) -> bool {
        is_open_grass(&self.world, cell.down()) && !on_a_way(&self.world, cell.down())
    }

    /// Whether the colony sees `cell` and keeps nothing there.
    fn is_clear(&self, cell: Pos) -> bool {
        self.known.contains(cell)
            && self.known.contains(cell.down())
            && !self.in_stockpile(cell)
            && ItemKind::ALL.iter().all(|&k| self.lying_at(cell, k) == 0)
    }

    /// Reads again which bushes stand under the open sky (none is looked for under a roof), if the blocks changed.
    fn find_bushes(&mut self) {
        let of = self.world.stamp();
        if self.bushes.standing.as_ref().is_some_and(|s| s.0 == of) {
            return;
        }
        let size = self.world.size();
        if self.bushes.columns.is_empty() {
            self.bushes.columns = (0..size.z)
                .flat_map(|z| (0..size.x).map(move |x| (x, z)))
                .filter(|&(x, z)| {
                    let p = Pos::new(x, 0, z);
                    wild(p) == Some(Wild::Bush) && bears(p)
                })
                .collect();
        }
        let standing = (self.bushes.columns.iter())
            .filter_map(|&(x, z)| {
                let top = (0..size.y)
                    .rev()
                    .find(|&y| !self.world.is_air(Pos::new(x, y, z)))?;
                Some(Pos::new(x, top + 1, z)).filter(|&p| self.has_open_bush(p))
            })
            .collect();
        self.bushes.standing = Some((of, standing));
    }

    /// The bushes to pick that nobody goes to.
    fn free_bushes(&mut self) -> Vec<Pos> {
        self.find_bushes();
        let bare: BTreeSet<Pos> = (self.bushes.picked.iter().map(|&(p, _)| p))
            .chain(self.dwarves.iter().filter_map(|d| match d.berry_job() {
                Some(BerryJob::Pick { bush, .. }) => Some(*bush),
                _ => None,
            }))
            .collect();
        let (_, standing) = self.bushes.standing.as_ref().expect("just read");
        (standing.iter())
            .copied()
            .filter(|p| !bare.contains(p) && self.is_clear(*p))
            .collect()
    }

    /// The bushes picked that bear again this tick.
    pub(super) fn grow_berries(&mut self, report: &mut TickReport) {
        while let Some(&(bush, at)) = self.bushes.picked.front()
            && at + BERRIES_GROW_TICKS <= self.tick
        {
            self.bushes.picked.pop_front();
            report.bushes.push(bush);
        }
    }

    /// The rations they store by themselves: picking stops there.
    pub fn food_stored(&self) -> u32 {
        self.dwarves.len() as u32 * MEALS_PER_DAY * STORED_DAYS
    }

    /// The rations of the colony and those on their way from a bush.
    fn food_to_come(&self) -> u32 {
        let picking = (self.dwarves.iter())
            .filter(|d| matches!(d.berry_job(), Some(BerryJob::Pick { .. })))
            .count() as u32;
        self.rations() + picking
    }

    /// Sends dwarves of `idle` (none of them with a job or a move under way) for berries while there is less food than there should be;
    /// `first`: before any work, as the food is low. Those who go.
    pub(super) fn assign_berries(&mut self, idle: &[usize], first: bool) -> Vec<usize> {
        let mut gone = Vec::new();
        if self.bushes.off || self.needs_off || idle.is_empty() {
            return gone;
        }
        let n = self.dwarves.len();
        let store = if first {
            n as u32 * MEALS_PER_DAY * FOOD_LOW_DAYS
        } else {
            self.food_stored()
        };
        let wanted = store.saturating_sub(self.food_to_come());
        if wanted == 0 {
            return gone;
        }
        let at_it = (self.dwarves.iter())
            .filter(|d| d.berry_job().is_some())
            .count();
        let most = if first {
            n.div_ceil(2).saturating_sub(at_it)
        } else {
            n
        };
        let most = most.min(wanted as usize);
        if most == 0 {
            return gone;
        }
        let mut bushes = self.free_bushes();
        if bushes.is_empty() {
            return gone;
        }
        let reaches = self.take_reaches();
        for &i in idle {
            if gone.len() == most {
                break;
            }
            // Free, he sees to himself first.
            let needs = &self.dwarves[i].needs;
            let eats = needs.level(Need::Hunger) >= NeedLevel::Low && needs.no_food().is_none();
            if !first && (eats || needs.level(Need::Sleep) >= NeedLevel::Low) {
                continue;
            }
            let Some(job) = self.plan_berries(i, &bushes, &reaches) else {
                continue;
            };
            if let BerryJob::Pick { bush, .. } = &job {
                bushes.retain(|b| b != bush);
            }
            self.end_free_time(i);
            self.dwarves[i].job = Some(Job::Berries(job));
            self.stops.sync(i, &self.dwarves[i]);
            gone.push(i);
        }
        self.keep_reaches(reaches);
        gone
    }

    /// Dwarf `i`'s walk to a cell beside the nearest of `bushes`.
    fn plan_berries(&mut self, i: usize, bushes: &[Pos], reaches: &[Reach]) -> Option<BerryJob> {
        let at = self.dwarves[i].pos;
        let region = reaches.iter().find(|r| r.contains(at))?;
        // Not so far that he would be very hungry before he is back, as long as there is food to eat here.
        let needs = &self.dwarves[i].needs;
        let farthest = match needs.no_food() {
            None => needs.hunger.saturating_sub(HUNGER_URGENT) / (WALKS * STEP_TICKS),
            Some(_) => FARTHEST,
        };
        let far = |b: &Pos| b.x.abs_diff(at.x) + b.z.abs_diff(at.z);
        let mut near: Vec<(u32, Pos)> = (bushes.iter())
            .map(|b| (far(b), *b))
            .filter(|&(far, _)| far <= FARTHEST.min(farthest))
            .collect();
        near.sort_unstable();
        let taken = self.taken_cells();
        // Each cell to pick from, and the bush it is beside.
        let mut seats: Vec<(Pos, Pos)> = Vec::new();
        let mut found = 0;
        for (_, bush) in near {
            if taken.on_task(bush) {
                continue;
            }
            let before = seats.len();
            for (p, _) in self.seats(bush, i, &taken, false) {
                if p != bush && region.contains(p) && seats.iter().all(|&(q, _)| q != p) {
                    seats.push((p, bush));
                }
            }
            found += usize::from(seats.len() > before);
            if found == BUSHES {
                break;
            }
        }
        if seats.is_empty() {
            return None;
        }
        let goals: Vec<(Pos, u32)> = seats.iter().map(|&(p, _)| (p, 0)).collect();
        let cost = self.work_move_cost();
        let through = self.through_food();
        let path = (self.walk_paths.0).find_best(&self.world, at, &goals, cost, through)?;
        let seat = path.last().copied().unwrap_or(at);
        let (_, bush) = *seats.iter().find(|s| s.0 == seat)?;
        Some(BerryJob::Pick {
            bush,
            path: path.into(),
            left: PICK_TICKS,
        })
    }

    /// One tick of dwarf `i` gathering food, `job` (out of his record). `None` once it is with the rest, or given up.
    pub(super) fn gather(
        &mut self,
        i: usize,
        job: BerryJob,
        report: &mut TickReport,
    ) -> Option<BerryJob> {
        match job {
            BerryJob::Pick {
                bush,
                mut path,
                left,
            } => {
                // Dug, built on or ordered so since he chose it.
                if !self.ripe(bush) || self.on_order(bush) {
                    return None;
                }
                if !path.is_empty() {
                    return self
                        .step_along(i, &mut path, Errand::Fetch)
                        .then_some(BerryJob::Pick { bush, path, left });
                }
                if left > 1 {
                    let left = left - 1;
                    return Some(BerryJob::Pick { bush, path, left });
                }
                self.bushes.picked.push_back((bush, self.tick));
                report.bushes.push(bush);
                self.bring(i, report)
            }
            BerryJob::Bring { to, path } => {
                if self.crate_room(to) > 0
                    && let Some(job) = self.carry_to(i, to, path, report)
                {
                    return job;
                }
                // The crate filled, or the way changed: another, and he goes on at once (he does not stop on a cell he may share).
                let Some(BerryJob::Bring { to, path }) = self.bring(i, report) else {
                    return None;
                };
                self.carry_to(i, to, path.clone(), report)
                    .unwrap_or(Some(BerryJob::Bring { to, path }))
            }
        }
    }

    /// Dwarf `i`, berries in hand, goes on along `path` to the crate in `to`, or puts them in it from a step away: what he does then.
    /// `None` when the way is cut.
    fn carry_to(
        &mut self,
        i: usize,
        to: Pos,
        mut path: VecDeque<Pos>,
        report: &mut TickReport,
    ) -> Option<Option<BerryJob>> {
        if self.dwarves[i].pos == to || self.one_step_from(i, &path, to) {
            if self.in_stockpile(to) {
                self.items.put_on_stack(to, ItemKind::Ration);
            } else {
                self.items.add_loose(to, ItemKind::Ration);
            }
            report.items_changed = true;
            return Some(None);
        }
        (!path.is_empty() && self.step_along(i, &mut path, Errand::Carry))
            .then_some(Some(BerryJob::Bring { to, path }))
    }

    /// Whether the player ordered something of the block under `cell` or of the cell.
    fn on_order(&self, cell: Pos) -> bool {
        // An order changes its target and the block over it.
        (self.tasks.iter())
            .filter(|t| manhattan(t.target, cell) <= 2)
            .flat_map(|t| order_blocks(&self.world, t.target, t.kind))
            .any(|b| b == cell || b == cell.down())
    }

    /// Dwarf `i`, berries in hand, sets out for a crate with room; with none he can walk to, he puts them down.
    fn bring(&mut self, i: usize, report: &mut TickReport) -> Option<BerryJob> {
        let job = self.crate_for(i).and_then(|to| {
            let path = self.walk_to_goal(i, to)?;
            Some(BerryJob::Bring { to, path })
        });
        if job.is_none() {
            report.items_changed |= self.put_down(i, Some(ItemKind::Ration));
        }
        job
    }

    /// Where dwarf `i` brings a ration: a place of the stockpile, else the crate with room nearest the colony's start, else a new one there.
    fn crate_for(&mut self, i: usize) -> Option<Pos> {
        let at = self.dwarves[i].pos;
        let reaches = self.take_reaches();
        let home = self.free.home();
        let found = (reaches.iter().find(|r| r.contains(at))).and_then(|region| {
            self.free_place(ItemKind::Ration, at, region)
                .or_else(|| {
                    (self.loose_items())
                        .filter(|&(c, k, _)| k == ItemKind::Ration && region.contains(c))
                        .map(|(c, ..)| c)
                        .filter(|&c| self.crate_room(c) > 0)
                        .min_by_key(|&c| (manhattan(home, c), c))
                })
                .or_else(|| {
                    // From where he is when the start is cut off.
                    let from = if region.contains(home) { home } else { at };
                    self.new_crate(from)
                })
        });
        self.keep_reaches(reaches);
        found
    }

    /// The nearest place to `from` for a new crate (`crate_spot`), off the orders and nobody's cell.
    fn new_crate(&self, from: Pos) -> Option<Pos> {
        let taken = self.taken_cells();
        let mut cells = vec![from];
        let mut seen = BTreeSet::from([from]);
        let mut next = 0;
        while next < cells.len().min(CRATE_CELLS) {
            let c = cells[next];
            next += 1;
            if self.crate_spot(from, c)
                && !taken.on_task(c)
                && self.stops.holders(c).next().is_none()
                && self.crate_room(c) > 0
            {
                return Some(c);
            }
            for (q, _) in moves(&self.world, c) {
                if seen.insert(q) {
                    cells.push(q);
                }
            }
        }
        None
    }

    /// How many more rations the crate in `cell`, or a new one there, has room for, counting those on their way to it.
    fn crate_room(&self, cell: Pos) -> u32 {
        if self.in_stockpile(cell) {
            return self.room(cell, ItemKind::Ration);
        }
        if !self.items.fits(&self.world, cell, ItemKind::Ration) {
            return 0;
        }
        let there = self.items.loose_count(cell, ItemKind::Ration) + self.berries_to(cell);
        STACK_MAX.saturating_sub(there)
    }

    /// How many dwarves bring berries to `cell`.
    pub(super) fn berries_to(&self, cell: Pos) -> u32 {
        (self.dwarves.iter())
            .filter(|d| matches!(d.berry_job(), Some(BerryJob::Bring { to, .. }) if *to == cell))
            .count() as u32
    }
}

/// What `load_json` checks of the berries: bushes and walks inside the world, each bush picked once and gone to by one dwarf, in the order
/// they were picked.
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    let mut bare = BTreeSet::new();
    let mut last = 0;
    for &(bush, at) in &sim.bushes.picked {
        if !sim.world.in_bounds(bush.down()) || !bare.insert(bush) {
            return Err("a bush picked twice, or outside the world");
        }
        if at < last || at > sim.tick {
            return Err("bushes picked out of order, or later than now");
        }
        last = at;
    }
    for d in &sim.dwarves {
        let Some(job) = d.berry_job() else { continue };
        if !job.path().iter().all(|&p| sim.world.in_bounds(p)) {
            return Err("a walk for berries through a cell outside the world");
        }
        match job {
            BerryJob::Pick { bush, left, .. } => {
                if !(1..=PICK_TICKS).contains(left) || !bare.insert(*bush) {
                    return Err("a bush two dwarves go to, or picked already");
                }
                if manhattan(d.stop(), *bush) > 2 {
                    return Err("a dwarf picking a bush out of his reach");
                }
            }
            BerryJob::Bring { to, .. } => {
                if !sim.world.in_bounds(*to) {
                    return Err("berries brought outside the world");
                }
            }
        }
    }
    Ok(())
}
