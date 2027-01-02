//! Scenario tests: whole games run headless while `Watch` checks the dwarves' invariants every
//! tick (see its doc). Each game is also saved and loaded halfway, and the loaded copy must end
//! in the same state as the game played straight through; `Watch` reloads its save every few
//! ticks too. A failure prints the levels involved
//! as text, with the 2D map's signs (`level_text`).
//!
//! The long variants are ignored: `cargo test --release -p terrier-sim --test scenarios --
//! --ignored`.

mod common;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write as _;

use common::rock_world;
use terrier_sim::path::{move_between, moves};
use terrier_sim::sim::{
    CHAT_TICKS, GROUP_RADIUS, LONGEST_WALK, LOOKOUT_STEPS, LOOKOUT_TICKS, REST_TICKS, WANDER_STEPS,
    dig_spots, order_spots, world_after,
};
use terrier_sim::*;

// ---------------------------------------------------------------------------------------------
// A level as text.

/// What the signs of `level_text` mean.
const LEGEND: &str = "# wall  . floor  _ lower ground  ▲ ramp up  ▼ ramp down  ↕ ladder  \
                      ↓ its open top  ♣ tree  • boulder  \
                      ▪ items  = stockpile  x a block or tree with an order  (blank) unknown  \
                      a-z A-Z a dwarf, by id";

/// A dwarf's sign: his id as a letter, a to z then A to Z, `☺` past those.
fn dwarf_sign(id: DwarfId) -> char {
    match id.0 {
        n @ 0..=25 => (b'a' + n as u8) as char,
        n @ 26..=51 => (b'A' + (n - 26) as u8) as char,
        _ => '☺',
    }
}

/// The sign of cell `p` on its level, as the 2D map draws it where a character can say it:
/// what a dwarf standing at that height sees.
fn cell_sign(sim: &Sim, p: Pos, ordered: &BTreeSet<Pos>, items: &BTreeSet<Pos>) -> char {
    let (world, known) = (sim.world(), sim.known());
    if let Some(d) = sim.dwarves().iter().find(|d| d.pos == p) {
        return dwarf_sign(d.id);
    }
    if !known.contains(p) {
        return ' ';
    }
    let block = world.block(p);
    // The block the cell shows: the wall cut by the level, else the floor under the cell.
    let shown = if block.kind().is_solid() { p } else { p.down() };
    if ordered.contains(&shown) || ordered.contains(&p) {
        return 'x';
    }
    if let Some(o) = world.object_at(p) {
        return match o.kind {
            ObjectKind::Tree => '♣',
            ObjectKind::Boulder => '•',
        };
    }
    if items.contains(&p) {
        return '▪';
    }
    if sim.in_stockpile(p) {
        return '=';
    }
    match (block.is_full(), block.ramp_dir(), world.block(p.down())) {
        (true, _, _) => '#',
        (_, Some(_), _) => '▲',
        _ if block.is_ladder() => '↕',
        (_, _, below) if below.is_ladder() => '↓',
        (_, _, below) if below.is_full() => '.',
        (_, _, below) if below.ramp_dir().is_some() => '▼',
        _ => '_',
    }
}

/// Level `y` of `sim` between `min` and `max` (x and z, inclusive) as text, one line per z,
/// with the x of every tenth column on top.
fn level_text(sim: &Sim, y: i32, min: (i32, i32), max: (i32, i32)) -> String {
    let ordered: BTreeSet<Pos> = sim.designated_blocks().collect();
    let items: BTreeSet<Pos> = sim.items_on_ground().map(|(p, ..)| p).collect();
    let mut out = format!("level {y}, tick {}\n     ", sim.tick_count());
    for x in min.0..=max.0 {
        out.push(if x % 10 == 0 {
            char::from_digit((x / 10 % 10) as u32, 10).unwrap_or('?')
        } else {
            ' '
        });
    }
    out.push('\n');
    for z in min.1..=max.1 {
        let _ = write!(out, "{z:>4} ");
        for x in min.0..=max.0 {
            out.push(cell_sign(sim, Pos::new(x, y, z), &ordered, &items));
        }
        out.push('\n');
    }
    out
}

/// The levels the dwarves `who` stand on, around them, then every dwarf: what `sim` looks like
/// where something went wrong.
fn picture(sim: &Sim, who: &[DwarfId]) -> String {
    let size = sim.world().size();
    let dwarves = sim.dwarves();
    let who: Vec<&Dwarf> = if who.is_empty() {
        dwarves.iter().take(1).collect()
    } else {
        who.iter().map(|id| &dwarves[id.0 as usize]).collect()
    };
    let mut out = format!("{LEGEND}\n");
    let levels: BTreeSet<i32> = who.iter().map(|d| d.pos.y).collect();
    for y in levels {
        let on = who.iter().filter(|d| d.pos.y == y).map(|d| d.pos);
        let (x0, x1, z0, z1) = on.fold((i32::MAX, i32::MIN, i32::MAX, i32::MIN), |b, p| {
            (b.0.min(p.x), b.1.max(p.x), b.2.min(p.z), b.3.max(p.z))
        });
        let min = ((x0 - 8).max(0), (z0 - 8).max(0));
        let max = ((x1 + 8).min(size.x - 1), (z1 + 8).min(size.z - 1));
        out += &level_text(sim, y, min, max);
    }
    for d in dwarves {
        let _ = writeln!(
            out,
            "{} {} at {:?}, move {:?}, {:?}: {}",
            dwarf_sign(d.id),
            d.name,
            d.pos,
            d.movement().map(|m| (m.kind, m.to, m.elapsed)),
            d.activity(),
            sim.why_text(d.why())
        );
    }
    for t in sim.tasks() {
        let _ = writeln!(
            out,
            "task {:?} {:?} at {:?}, priority {}, reserved by {:?}",
            t.id,
            t.kind,
            t.target,
            t.priority.level(),
            sim.reserved_by(t.id)
        );
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The invariants.

/// A dwarf with a task moves, swings or lets it go within this many ticks (the longest move is a
/// 20-tick climb; a held last hit waits for a dwarf stepping off, one move).
const NO_PROGRESS: u64 = 100;
/// The longest a dwarf holds a block's last hit while others walk over it. They do not go round it:
/// a stream of haulers held one 136 ticks in the games of `a_player_does_a_bit_of_everything_long`.
const HELD_HIT_MAX: u64 = 300;
/// The longest a dwarf may hold one task: a walk across the 48-block world and a rock dig.
const JOB_MAX: u64 = 2400;
/// A free task some free dwarf can reach is taken (or fails) within this many ticks: a dwarf
/// walking on free time is asked between two cells, so after his move ends (20 ticks at most).
/// The watch looks twice that far apart (`Wait`).
const WORK_FIRST: u64 = 25;
/// When a task waits that no free dwarf can reach, look again this many ticks later.
const RECHECK: u64 = 200;
/// Back-and-forth moves between the same two cells, in one walk, that make a livelock.
const SWAP_MOVES: usize = 8;
/// Releases of one task in a row, with no hit landing on it, that make a livelock.
const RELEASES_MAX: u32 = 5;
/// The trap rule's check (one flood fill) runs this often while blocks change, and at the end.
const TRAP_EVERY: u64 = 100;
/// The save is loaded back this often: the shortest move, so any state that lasts a move is
/// saved at least once. Every tick costs some 50 s more on this file, this some 10 s.
const RELOAD_EVERY: u64 = FAST_STEP_TICKS as u64;
/// A wander ends within this many cells of another dwarf (of the colony's start for a dwarf
/// alone), or closer than where it began; a walk of the others during the tick it is chosen is
/// allowed for.
const GROUP_REACH: i32 = GROUP_RADIUS + 1;
/// How far, in moves, a dwarf on free time looks for a flat cell.
const NEAR_MOVES: usize = WANDER_STEPS as usize;
/// The longest a dwarf may serve one need: a walk across the 48-block world (as `JOB_MAX`) and
/// the longest sleep, from empty to full.
const NEED_MAX: u64 = JOB_MAX + (SLEEP_FULL / SLEEP_GAIN) as u64;
/// A dwarf whose sleep is urgent leaves his work within this many ticks: once his move (20 ticks
/// at most) or swing is done.
const LEAVE_MAX: u64 = 25;

/// The ticks of the slowest move there is, at any pace (a climb).
fn slowest_move() -> u64 {
    (MoveKind::ALL.into_iter())
        .flat_map(|k| [Pace::Walk, Pace::Hurry, Pace::Plain].map(|p| k.ticks(p)))
        .max()
        .expect("moves") as u64
}

/// A dwarf's free time as the save writes it (`Dwarf` is serialized; its free time is not
/// public): the pastime, the partner, the cells left to walk and the ticks left (a rest's or a
/// chat's, a wander's pause).
#[derive(Clone, Debug, PartialEq)]
struct Free {
    kind: String,
    with: Option<u64>,
    path: Vec<Pos>,
    left: u64,
}

impl Free {
    fn of(d: &Dwarf) -> Option<Free> {
        d.pastime()?;
        let json = serde_json::to_value(d).expect("a dwarf serializes");
        let (kind, body) = json["doing"].as_object()?.iter().next()?;
        let pos = |v: &serde_json::Value| {
            let c = |k: &str| v[k].as_i64().expect("a coordinate") as i32;
            Pos::new(c("x"), c("y"), c("z"))
        };
        Some(Free {
            kind: kind.clone(),
            with: body["with"].as_u64(),
            path: (body["path"].as_array())
                .map(|cells| cells.iter().map(pos).collect())
                .unwrap_or_default(),
            left: body["left"]
                .as_u64()
                .or(body["pause"].as_u64())
                .unwrap_or(0),
        })
    }

    /// The longest the pastime may last, in ticks, from the sim's own bounds: a rest and a chat
    /// their longest; a wander its longest walk (a step aside, kept as a wander, walks further
    /// than a wander of free time's own: `LONGEST_WALK`), each move the slowest there is, then
    /// its longest pause; a join `WANDER_STEPS` such moves and the tick the chat starts.
    fn max_ticks(&self) -> u64 {
        let walk = |moves: u64| moves * slowest_move();
        match self.kind.as_str() {
            "Rest" => REST_TICKS.1 as u64,
            "Chat" => CHAT_TICKS.1 as u64,
            "Wander" => walk(LONGEST_WALK as u64) + LOOKOUT_TICKS.1 as u64,
            "Join" => walk(WANDER_STEPS as u64) + 1,
            other => panic!("unknown pastime {other}"),
        }
    }

    /// True when `self`, a tick later than `before`, is the same pastime going on: the same kind
    /// and partner, with no more cells to walk and no more ticks left.
    fn goes_on(&self, before: &Free) -> bool {
        self.kind == before.kind
            && self.with == before.with
            && (self.path.len(), self.left) <= (before.path.len(), before.left)
    }
}

/// What a dwarf works on: a task, a haul to the stockpile, or a need (eating, sleeping).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Work {
    /// Picking berries or bringing them.
    Berries,
    Task(OrderId),
    Haul,
    Need,
}

/// What `Watch` remembers of a dwarf from one tick to the next.
#[derive(Clone, Debug)]
struct Track {
    pos: Pos,
    /// His work and since when he has it.
    job: Option<(Work, u64)>,
    /// When he last moved, swung or changed task.
    progress: u64,
    /// His free time and since when it goes on.
    free: Option<(Free, u64)>,
    /// Since when he has had neither a task, nor free time, nor a move.
    idle: Option<u64>,
    /// Since when he has worked (a task or a haul) with his sleep urgent.
    tired_at_work: Option<u64>,
    /// On his way to eat, his hunger gauge as he set off.
    to_food: Option<u32>,
    /// Where and since when he eats or sleeps.
    still: Option<(Pos, u64)>,
    /// He was asleep at the last tick.
    asleep: bool,
    /// The cells of the walk under way, from where it began: moves that follow each other with no
    /// stop.
    walk: Vec<Pos>,
    /// The cells he held after the last tick (`held`).
    held: Vec<Pos>,
}

/// How long a free task waits while some dwarf is free (`Watch::work_first`).
#[derive(Clone, Copy, Debug)]
enum Wait {
    /// Free since this tick; looked at `WORK_FIRST` ticks later.
    Open(u64),
    /// A free dwarf could reach it at this tick: still free and so `WORK_FIRST` ticks later, it
    /// waits for nothing. (Two looks, as it may have become reachable just before the first:
    /// the spot freed by another task done that tick.)
    Reachable(u64),
    /// Nobody free could reach it: look again at this tick.
    Later(u64),
}

/// The job's order, from what he says he does.
fn job_of(d: &Dwarf) -> Option<OrderId> {
    match d.why() {
        Why::Task { order, .. } | Why::Waiting { order } => Some(order),
        _ => None,
    }
}

/// His work, from what he says he does: his task, or a haul.
fn work_of(d: &Dwarf) -> Option<Work> {
    match d.why() {
        Why::Haul { .. } => Some(Work::Haul),
        Why::Eat { .. } | Why::Sleep { .. } => Some(Work::Need),
        Why::Berries { .. } | Why::BringBerries => Some(Work::Berries),
        _ => job_of(d).map(Work::Task),
    }
}

fn hauling(sim: &Sim) -> bool {
    sim.dwarves().iter().any(|d| d.haul_job().is_some())
}

/// A loose item some dwarf can walk to, and a stockpile cell with room for its kind in the same
/// region (an empty stack, or one of that kind, with the items haulers bring it, under
/// `STACK_MAX`, and no loose item of another kind on its cell), if there is one: work left.
fn item_to_haul(sim: &Sim) -> Option<(Pos, Pos)> {
    let room = |c: Pos, s: Stack, kind: ItemKind| {
        let bound: Vec<ItemKind> = (sim.dwarves().iter())
            .filter_map(|d| d.haul_job().filter(|h| h.to == c).map(|h| h.kind))
            .collect();
        let lying = (sim.loose_items())
            .filter(|&(p, ..)| p == c)
            .map(|(_, k, _)| k);
        let one_kind = (s.map(|(k, _)| k).into_iter().chain(bound.iter().copied()))
            .chain(lying)
            .all(|k| k == kind);
        one_kind && s.map_or(0, |(_, n)| n) + (bound.len() as u32) < STACK_MAX
    };
    if sim.stockpile().next().is_none() || sim.loose_items().next().is_none() {
        return None;
    }
    sim.reaches().into_iter().find_map(|region| {
        sim.loose_items()
            .filter(|&(p, ..)| region.contains(p))
            .find_map(|(p, kind, _)| {
                let free =
                    (sim.stockpile()).find(|&(c, s)| region.contains(c) && room(c, s, kind))?;
                Some((p, free.0))
            })
    })
}

/// Watches a game tick after tick and fails it, with a picture, as soon as an invariant breaks:
///
/// - A hauler counts as at work, as a dwarf with a task does, for every rule below.
/// - Every dwarf stands on a standable, known cell (and the block under it is known), and a move
///   under way goes to such a cell by a move the world allows.
/// - One stopped dwarf per cell: no two dwarves out of a move share a cell, at any tick (walking
///   through a cell another stands in is allowed).
/// - No dwarf is stuck: one with a task or a haul makes progress within `NO_PROGRESS` ticks and holds it at
///   most `JOB_MAX`; a free dwarf always has free time (or a move) after a tick without, and
///   each pastime ends within its longest duration.
/// - No livelock: no walk goes back and forth between two cells `SWAP_MOVES` times, and no task
///   is released more than `RELEASES_MAX` times in a row with no hit on it.
/// - No dwarf stands in a tree's trunk or moves into one, on any level it fills.
/// - Chats: partners point to each other, side by side along x or z on one level, both on flat
///   cells, standing, in the same pose, their looks fitting it (face to face each at the other,
///   side by side the same way across the pair).
/// - Free time: a wander and a rest stay off slopes (a dwarf on a ramp rests there only when no
///   free flat cell is within `NEAR_MOVES` moves), and a wander ends near the group.
/// - Work first: a free task that a free dwarf could reach (a spot to work it from, not on a
///   block another task changes nor held by a dwarf at work, in his region) is taken or fails:
///   it is not still free and reachable `WORK_FIRST` ticks after being seen so (`Wait`).
/// - The trap rule: the dwarves can all walk to each other and to a cell open to the sky.
/// - Every order ends: at the end every order was done, or failed with a reason, or was cancelled
///   by the player, or waits with no dwarf able to reach a spot to work it from.
/// - Items: as many as rock blocks were worked out (one stone each) and `LOGS_PER_TREE` per tree
///   felled, every tick, loose, stacked
///   or carried; each loose one on known flat floor (not a ramp, not in a block or the air), off
///   the stockpile, one kind of item a cell, loose or stacked; stockpile cells on known flat floor, stacks of 1 to `STACK_MAX` of
///   one kind; hauls counting on no item or stack place twice, and only on stockpile cells.
/// - Saves: every `RELOAD_EVERY` ticks, the game's save loads as the same game, which saves to
///   the same bytes.
struct Watch {
    name: String,
    tracks: Vec<Track>,
    /// Where the colony started: a dwarf alone wanders around it.
    home: Pos,
    given: BTreeSet<OrderId>,
    completed: BTreeSet<OrderId>,
    failed: BTreeMap<OrderId, DigError>,
    /// Orders the player took off the list.
    cancelled: BTreeSet<OrderId>,
    /// Releases of each task since a hit last landed on it.
    releases: BTreeMap<OrderId, u32>,
    /// Free tasks while some dwarf is free, and how long they wait.
    waiting: BTreeMap<OrderId, Wait>,
    /// A block changed since the last trap check.
    changed: bool,
    trap_checked: u64,
    /// Rock blocks worked out so far: one stone each.
    rock_worked: u32,
    /// Trees felled so far: `LOGS_PER_TREE` logs each.
    felled: u32,
    /// Rations at the start and berries picked, and those taken to be eaten since: `Event::Eating` each.
    rations: u32,
    eaten: u32,
    /// The loose items of the last tick, by cell and kind: those lying on a cell as it joins the
    /// stockpile stay there, and may only go.
    loose: BTreeMap<(Pos, ItemKind), u32>,
    /// Stockpile cells whose loose items went on their own stack this tick: a dwarf standing
    /// there hauled one from his cell to it, a haul begun and done in the tick.
    restacked: BTreeSet<Pos>,
    /// The blocks tasks change as the tick began: a dwarf chooses his pastime with those of
    /// his turn, and a dig later in the tick may end one.
    designated: BTreeSet<Pos>,
    /// Nights slept by each dwarf (wake-ups), tasks left for a need, gauges that ran empty, and
    /// of those the ones with food at hand: sleep, or hunger with rations left (but a dwarf who
    /// set off for them in time).
    sleeps: Vec<u32>,
    left_work: u32,
    emptied: u32,
    emptied_with_food: u32,
}

impl Watch {
    fn new(name: String, sim: &Sim) -> Self {
        let tracks = (sim.dwarves().iter())
            .map(|d| Track {
                pos: d.pos,
                job: None,
                progress: 0,
                free: None,
                idle: None,
                tired_at_work: None,
                to_food: None,
                still: None,
                asleep: false,
                walk: vec![d.pos],
                held: held(d),
            })
            .collect();
        let watch = Self {
            name,
            tracks,
            home: sim.dwarves()[0].pos,
            given: BTreeSet::new(),
            completed: BTreeSet::new(),
            failed: BTreeMap::new(),
            cancelled: BTreeSet::new(),
            releases: BTreeMap::new(),
            waiting: BTreeMap::new(),
            changed: true,
            trap_checked: 0,
            rock_worked: 0,
            felled: 0,
            rations: sim.rations(),
            eaten: 0,
            loose: (sim.loose_items()).map(|(p, k, n)| ((p, k), n)).collect(),
            restacked: BTreeSet::new(),
            designated: sim.designated_blocks().collect(),
            sleeps: vec![0; sim.dwarves().len()],
            left_work: 0,
            emptied: 0,
            emptied_with_food: 0,
        };
        watch.positions(sim);
        watch.one_per_cell(sim);
        watch.trap_rule(sim);
        watch
    }

    fn fail(&self, sim: &Sim, who: &[DwarfId], what: String) -> ! {
        panic!(
            "{}, tick {}: {what}\n{}",
            self.name,
            sim.tick_count(),
            picture(sim, who)
        );
    }

    /// Checks the tick that gave `report`.
    fn tick(&mut self, sim: &Sim, report: &TickReport) {
        let now = sim.tick_count();
        let mut hit_by = BTreeSet::new();
        let mut ladders_stopped = Vec::new();
        for e in &report.events {
            match *e {
                Event::DigHit { order, dwarf, .. } => {
                    hit_by.insert(dwarf);
                    self.releases.remove(&order);
                }
                Event::TaskReleased { order, dwarf } => {
                    let n = *self
                        .releases
                        .entry(order)
                        .and_modify(|n| *n += 1)
                        .or_insert(1);
                    if n > RELEASES_MAX {
                        self.fail(
                            sim,
                            &[dwarf],
                            format!("{order:?} released {n} times with no hit on it"),
                        );
                    }
                }
                Event::OrderCompleted { order, .. } => {
                    self.completed.insert(order);
                }
                Event::OrderFailed { order, reason, .. } => {
                    self.failed.insert(order, reason);
                }
                Event::LadderStopped {
                    order,
                    reason,
                    dropped,
                    ..
                } => ladders_stopped.push((order, reason, dropped)),
                Event::Eating { .. } => self.eaten += 1,
                Event::TaskLeft { .. } => self.left_work += 1,
                Event::NeedEmpty { need, dwarf } => {
                    self.emptied += 1;
                    // One who set off as soon as he was very hungry only had far to walk: a
                    // minute (seed 99 with 3 dwarves), empty two steps from the food.
                    let far = (self.tracks[dwarf.0 as usize].to_food)
                        .is_some_and(|h| h + LEAVE_MAX as u32 >= HUNGER_URGENT);
                    let food = sim.rations() > 0 && !far;
                    self.emptied_with_food += u32::from(need == Need::Sleep || food);
                }
                _ => {}
            }
        }
        self.rations += (report.bushes.iter()).filter(|&&b| sim.picked(b)).count() as u32;
        // A ladder stopped: its order failed, and the ladder's orders not done yet went with it,
        // `dropped` in all. Read once every order this tick completed is counted.
        for (order, reason, dropped) in ladders_stopped {
            self.failed.insert(order, reason);
            let with: Vec<OrderId> = (self.given.iter().copied())
                .filter(|o| !self.completed.contains(o) && !self.failed.contains_key(o))
                .filter(|o| !self.cancelled.contains(o))
                .filter(|o| !sim.tasks().iter().any(|t| t.id == *o))
                .collect();
            if with.len() + 1 != dropped as usize {
                self.fail(
                    sim,
                    &[],
                    format!("{order:?} stopped its ladder: {dropped} dropped, {with:?} with it"),
                );
            }
            self.failed.extend(with.into_iter().map(|o| (o, reason)));
        }
        self.changed |= !report.changed_blocks.is_empty();
        self.rock_worked += (report.changed_blocks.iter())
            .filter(|c| c.from.kind() == BlockKind::Rock)
            .count() as u32;
        self.felled += report.felled.len() as u32;
        self.items(sim);
        self.positions(sim);
        self.one_per_cell(sim);
        self.chats(sim);
        for i in 0..sim.dwarves().len() {
            self.dwarf(sim, i, hit_by.contains(&DwarfId(i as u32)));
        }
        self.work_first(sim);
        if self.changed && now >= self.trap_checked + TRAP_EVERY {
            self.trap_rule(sim);
            (self.changed, self.trap_checked) = (false, now);
        }
        if now.is_multiple_of(RELOAD_EVERY) {
            self.reloads(sim);
        }
    }

    /// The game saved on this tick loads as the same game, which saves to the same bytes: the
    /// load checks accept every state the sim makes.
    fn reloads(&self, sim: &Sim) {
        let json = sim.save_json();
        let loaded = (Sim::load_json(&json))
            .unwrap_or_else(|e| self.fail(sim, &[], format!("the save does not load: {e}")));
        if loaded != *sim || loaded.save_json() != json {
            self.fail(sim, &[], "the loaded save is another game".to_owned());
        }
    }

    /// Items: one per rock block worked out and `LOGS_PER_TREE` per tree felled, none lost or
    /// doubled; loose ones on known ground;
    /// stockpile cells on known flat floor, each stack 1 to `STACK_MAX` of one kind.
    fn items(&mut self, sim: &Sim) {
        let (world, known) = (sim.world(), sim.known());
        let carried = sim
            .dwarves()
            .iter()
            .filter(|d| d.carrying().is_some_and(|k| k != ItemKind::Ration))
            .count() as u32;
        let lying = (sim.items_on_ground()).filter(|&(_, k, _)| k != ItemKind::Ration);
        let total: u32 = carried + lying.map(|(_, _, n)| n).sum::<u32>();
        if sim.rations() + self.eaten != self.rations {
            self.fail(
                sim,
                &[],
                format!(
                    "{} rations and {} eaten, of {} at the start and picked",
                    sim.rations(),
                    self.eaten,
                    self.rations
                ),
            );
        }
        if total != self.rock_worked + LOGS_PER_TREE * self.felled {
            self.fail(
                sim,
                &[],
                format!(
                    "{total} items for {} rock blocks worked out and {} trees felled",
                    self.rock_worked, self.felled
                ),
            );
        }
        let before = std::mem::take(&mut self.loose);
        let now: BTreeMap<(Pos, ItemKind), u32> =
            (sim.loose_items()).map(|(p, k, n)| ((p, k), n)).collect();
        self.restacked = (before.iter())
            .filter(|&(&(p, k), &n)| sim.in_stockpile(p) && now.get(&(p, k)).is_none_or(|&m| m < n))
            .map(|(&(p, _), _)| p)
            .collect();
        for (p, kind, n) in sim.loose_items() {
            let flat = world.is_floor(p) && world.object_at(p).is_none();
            let stayed = n <= before.get(&(p, kind)).copied().unwrap_or(0);
            self.loose.insert((p, kind), n);
            if n == 0 || !flat || !known.contains(p) || (sim.in_stockpile(p) && !stayed) {
                self.fail(
                    sim,
                    &[],
                    format!("{n} {kind:?} lie at {p:?}, not on known flat floor off the stockpile"),
                );
            }
        }
        let mut kinds: BTreeMap<Pos, ItemKind> = BTreeMap::new();
        for (p, kind, _) in sim.items_on_ground() {
            if kinds.insert(p, kind).is_some_and(|k| k != kind) {
                self.fail(sim, &[], format!("two kinds of item at {p:?}"));
            }
        }
        for (p, stack) in sim.stockpile() {
            let ground = sim.check_stockpile(p) == Err(StockpileError::Already);
            if !ground || stack.is_some_and(|(_, n)| !(1..=STACK_MAX).contains(&n)) {
                self.fail(
                    sim,
                    &[],
                    format!("stockpile cell {p:?} holds {stack:?}, or is not flat floor"),
                );
            }
        }
        self.reservations(sim);
    }

    /// Hauls: no loose item fetched by more haulers than lie there, every haul bound for a
    /// stockpile cell whose stack, with the items on their way to it, holds at most `STACK_MAX`
    /// of the haul's kind.
    fn reservations(&self, sim: &Sim) {
        let hauls: Vec<(DwarfId, &HaulJob)> = (sim.dwarves().iter())
            .filter_map(|d| d.haul_job().map(|h| (d.id, h)))
            .collect();
        for &(id, h) in &hauls {
            let fetching = (hauls.iter())
                .filter(|(_, o)| !o.carrying && (o.from, o.kind) == (h.from, h.kind))
                .count() as u32;
            let lying = (sim.loose_items())
                .find(|&(c, k, _)| (c, k) == (h.from, h.kind))
                .map_or(0, |(_, _, n)| n);
            if !h.carrying && fetching > lying {
                self.fail(
                    sim,
                    &[id],
                    format!("{fetching} haulers fetch {lying} items at {:?}", h.from),
                );
            }
            let Some((_, stack)) = sim.stockpile().find(|&(c, _)| c == h.to) else {
                self.fail(
                    sim,
                    &[id],
                    format!("a haul to {:?}, off the stockpile", h.to),
                );
            };
            let bound: Vec<ItemKind> = (hauls.iter())
                .filter(|(_, o)| o.to == h.to)
                .map(|(_, o)| o.kind)
                .collect();
            let n = stack.map_or(0, |(_, n)| n) + bound.len() as u32;
            let one_kind = stack
                .iter()
                .map(|&(k, _)| k)
                .chain(bound)
                .all(|k| k == h.kind);
            if n > STACK_MAX || !one_kind {
                self.fail(
                    sim,
                    &[id],
                    format!("stack at {:?} promised {n} items", h.to),
                );
            }
        }
    }

    /// Every dwarf on a standable known cell, and his move to one, by a move the world allows.
    fn positions(&self, sim: &Sim) {
        let (world, known) = (sim.world(), sim.known());
        let fits = |p: Pos| world.is_standable(p) && known.contains(p) && known.contains(p.down());
        for d in sim.dwarves() {
            if !fits(d.pos) {
                self.fail(sim, &[d.id], format!("{} stands on no ground", d.name));
            }
            if let Some(tree) = world
                .trunk_at(d.pos)
                .or(d.movement().and_then(|m| world.trunk_at(m.to)))
            {
                self.fail(
                    sim,
                    &[d.id],
                    format!("{} in the trunk of the tree at {tree:?}", d.name),
                );
            }
            if let Some(m) = d.movement()
                && (!fits(m.to) || move_between(world, m.from, m.to) != Some(m.kind))
            {
                self.fail(
                    sim,
                    &[d.id],
                    format!("{} moves where he cannot: {m:?}", d.name),
                );
            }
        }
    }

    /// No two stopped dwarves (out of a move) on one cell.
    fn one_per_cell(&self, sim: &Sim) {
        let mut stopped: BTreeMap<Pos, DwarfId> = BTreeMap::new();
        for d in sim.dwarves().iter().filter(|d| d.movement().is_none()) {
            if let Some(&other) = stopped.get(&d.pos) {
                self.fail(
                    sim,
                    &[other, d.id],
                    format!(
                        "{} and {} both stopped on {:?}",
                        sim.dwarves()[other.0 as usize].name,
                        d.name,
                        d.pos
                    ),
                );
            }
            stopped.insert(d.pos, d.id);
        }
    }

    /// Every chat: partners, side by side, flat, standing, in one pose with looks that fit it.
    fn chats(&self, sim: &Sim) {
        let (world, dwarves) = (sim.world(), sim.dwarves());
        for d in dwarves {
            let Some(with) = d.chatting_with() else {
                continue;
            };
            let other = &dwarves[with.0 as usize];
            let way = Dir::ALL.into_iter().find(|w| w.step(d.pos, 0) == other.pos);
            let wrong = match (way, d.chat_pose(), other.chat_pose()) {
                _ if other.chatting_with() != Some(d.id) => Some("his partner chats with another"),
                (None, ..) => Some("not side by side on one level"),
                _ if slope(world, d.pos) => Some("on a slope"),
                _ if d.movement().is_some() => Some("walking"),
                (Some(way), Some((pose, look)), Some((other_pose, other_look))) => {
                    let fits = pose == other_pose
                        && match pose {
                            ChatPose::FaceToFace => look == way && other_look == way.opposite(),
                            ChatPose::SideBySide => {
                                look == other_look && look != way && look != way.opposite()
                            }
                        };
                    (!fits).then_some("poses or looks that do not fit")
                }
                _ => Some("no pose"),
            };
            if let Some(wrong) = wrong {
                self.fail(
                    sim,
                    &[d.id, with],
                    format!("{} chats with {}: {wrong}", d.name, other.name),
                );
            }
        }
    }

    /// One dwarf's progress, free time and walk.
    fn dwarf(&mut self, sim: &Sim, i: usize, swung: bool) {
        let now = sim.tick_count();
        let d = &sim.dwarves()[i];
        let mut track = self.tracks[i].clone();
        let job = work_of(d);

        // Progress on a task or a haul.
        let moved = d.pos != track.pos;
        let same_job = job.is_some() && job == track.job.map(|j| j.0);
        if moved || d.movement().is_some() || swung || !same_job {
            track.progress = now;
        }
        if !same_job {
            track.job = job.map(|o| (o, now));
        }
        // Needs: one urgent leaves work at once; eating or asleep, he stays put, each for at most
        // its length.
        let tired = d.needs().level(Need::Sleep) >= NeedLevel::Urgent;
        let at_work = matches!(job, Some(Work::Task(_) | Work::Haul | Work::Berries));
        track.tired_at_work = (tired && at_work).then(|| track.tired_at_work.unwrap_or(now));
        if let Some(since) = track.tired_at_work
            && now - since > LEAVE_MAX
        {
            self.fail(sim, &[d.id], format!("{} works on, very tired", d.name));
        }
        track.to_food = (d.why() == (Why::Eat { eating: false }))
            .then(|| track.to_food.unwrap_or(d.needs().hunger));
        let still = matches!(
            d.why(),
            Why::Eat { eating: true } | Why::Sleep { asleep: true }
        );
        track.still = match (still, track.still) {
            (false, _) => None,
            (true, Some((at, since))) => {
                let longest = match d.why() {
                    Why::Eat { .. } => EAT_TICKS as u64,
                    _ => (SLEEP_FULL / SLEEP_GAIN) as u64 + 1,
                };
                if at != d.pos || d.movement().is_some() || now - since > longest {
                    self.fail(
                        sim,
                        &[d.id],
                        format!("{} eats or sleeps on the move or too long", d.name),
                    );
                }
                Some((at, since))
            }
            (true, None) => Some((d.pos, now)),
        };
        // A night ends when he wakes: asleep, then no longer serving his sleep (getting up to lie
        // down off a task's block is the same night).
        let sleeping = matches!(d.why(), Why::Sleep { .. });
        self.sleeps[i] += u32::from(track.asleep && !sleeping);
        track.asleep = d.why() == (Why::Sleep { asleep: true }) || (track.asleep && sleeping);
        if let Some((work, since)) = track.job {
            let need = work == Work::Need;
            let longest = match d.why() {
                Why::Waiting { .. } => HELD_HIT_MAX,
                _ => NO_PROGRESS,
            };
            if !need && now - track.progress > longest {
                self.fail(
                    sim,
                    &[d.id],
                    format!("{} stuck on {work:?} since tick {}", d.name, track.progress),
                );
            }
            if now - since > if need { NEED_MAX } else { JOB_MAX } {
                self.fail(
                    sim,
                    &[d.id],
                    format!("{} on {work:?} since {since}", d.name),
                );
            }
        }

        // Free time.
        let free = if job.is_none() { Free::of(d) } else { None };
        track.idle = match (&free, job, d.movement()) {
            (None, None, None) if !self.restacked.contains(&d.pos) => track.idle.or(Some(now)),
            _ => None,
        };
        if track.idle.is_some_and(|since| now - since > 1) {
            self.fail(sim, &[d.id], format!("{} has nothing to do", d.name));
        }
        track.free = match free {
            None => None,
            Some(f) => match track.free.take() {
                Some((before, since)) if f.goes_on(&before) => Some((f, since)),
                _ => {
                    self.pastime_starts(sim, d, &f);
                    Some((f, now))
                }
            },
        };
        if let Some((f, since)) = &track.free {
            if now - since > f.max_ticks() {
                self.fail(
                    sim,
                    &[d.id],
                    format!("{} on {} since tick {since}", d.name, f.kind),
                );
            }
            if f.kind == "Wander"
                && f.path.is_empty()
                && d.movement().is_none()
                && slope(sim.world(), d.pos)
            {
                self.fail(sim, &[d.id], format!("{} pauses on a slope", d.name));
            }
        }

        // The walk under way: no back and forth between two cells.
        if moved {
            track.walk.push(d.pos);
            let w = &track.walk;
            if w.len() > SWAP_MOVES + 1 {
                let last = &w[w.len() - SWAP_MOVES - 1..];
                if last.windows(3).all(|s| s[0] == s[2] && s[0] != s[1]) {
                    self.fail(
                        sim,
                        &[d.id],
                        format!("{} goes back and forth: {last:?}", d.name),
                    );
                }
            }
        }
        if d.movement().is_none() {
            track.walk = vec![d.pos];
        }
        track.pos = d.pos;
        track.held = held(d);
        self.tracks[i] = track;
    }

    /// The rules on a pastime's choice: a wander ends on a flat cell near the group; a rest is on
    /// a flat cell unless there is no free one near.
    fn pastime_starts(&self, sim: &Sim, d: &Dwarf, f: &Free) {
        let world = sim.world();
        let on_slope = slope(world, d.pos);
        match f.kind.as_str() {
            "Wander" => {
                let end = *f.path.last().unwrap_or(&d.pos);
                if slope(world, end) {
                    self.fail(sim, &[d.id], format!("{} wanders to a slope", d.name));
                }
                // Onto food or the stockpile only to leave a cell to another, with no other room.
                if among_goods(sim, end) {
                    self.no_room_but_here(sim, d, "wanders onto food or the stockpile");
                }
                // Off a slope, food or the stockpile first, to the nearest cell fit: not a wander near the group.
                if on_slope || among_goods(sim, d.pos) {
                    return;
                }
                let group = |p: Pos| {
                    let others = (sim.dwarves().iter())
                        .filter(|o| o.id != d.id)
                        .map(|o| o.pos);
                    let anchors: Vec<Pos> = if sim.dwarves().len() == 1 {
                        vec![self.home]
                    } else {
                        others.collect()
                    };
                    (anchors.iter())
                        .map(|a| {
                            (a.x - p.x)
                                .abs()
                                .max((a.y - p.y).abs())
                                .max((a.z - p.z).abs())
                        })
                        .min()
                        .expect("an anchor")
                };
                // His walk so far is part of the path; `d.pos` may be its second cell.
                let start = self.tracks[d.id.0 as usize].pos;
                let (here, there) = (group(start), group(end));
                // The dwarf nearest to him may have taken a step away since he chose. To a height with a view he
                // goes farther.
                let looks_out = lookout(sim.world(), end).is_some();
                let reach = if looks_out {
                    LOOKOUT_STEPS + 1
                } else {
                    GROUP_REACH
                };
                if there > reach && there > here {
                    self.fail(
                        sim,
                        &[d.id],
                        format!(
                            "{} wanders {there} cells from the group (was {here})",
                            d.name
                        ),
                    );
                }
            }
            "Rest" if on_slope || among_goods(sim, d.pos) => {
                self.no_room_but_here(sim, d, "rests on a slope, food or the stockpile");
            }
            _ => {}
        }
    }

    /// Fails when dwarf `d`, who `does` it for want of better, has a flat free cell nearby.
    fn no_room_but_here(&self, sim: &Sim, d: &Dwarf, does: &str) {
        // He chose before the dwarves after him moved this tick: they held then what they held
        // after the last one.
        let later = self.tracks[d.id.0 as usize + 1..].iter();
        let held_then: BTreeSet<Pos> = later.flat_map(|t| t.held.clone()).collect();
        if let Some(flat) = free_flat_cell_near(sim, d, &self.designated, &held_then) {
            self.fail(
                sim,
                &[d.id],
                format!("{} {does} with {flat:?} free nearby", d.name),
            );
        }
    }

    /// Work first: a free task a free dwarf can reach does not wait, but for a block the digging
    /// comes to (`Sim::waiting_for_digging`).
    fn work_first(&mut self, sim: &Sim) {
        let now = sim.tick_count();
        let free_dwarves = sim.dwarves().iter().any(|d| work_of(d).is_none());
        let open: Vec<&Task> = (sim.tasks().iter())
            .filter(|t| sim.reserved_by(t.id).is_none())
            .collect();
        if !free_dwarves || open.is_empty() {
            self.waiting.clear();
            return;
        }
        self.waiting.retain(|o, _| open.iter().any(|t| t.id == *o));
        let coming = sim.waiting_for_digging();
        for t in open {
            if coming.contains(&t.id) {
                self.waiting.insert(t.id, Wait::Open(now));
                continue;
            }
            let wait = *self.waiting.entry(t.id).or_insert(Wait::Open(now));
            let (Wait::Open(since) | Wait::Reachable(since) | Wait::Later(since)) = wait;
            if now
                < since
                    + if matches!(wait, Wait::Later(_)) {
                        0
                    } else {
                        WORK_FIRST
                    }
            {
                continue;
            }
            let who = who_could_do(sim, t, true);
            self.waiting.insert(
                t.id,
                match (wait, who) {
                    (Wait::Reachable(since), Some(who)) => self.fail(
                        sim,
                        &[who],
                        format!(
                            "{:?} free since tick {since} though {} is free and can reach it",
                            t.id,
                            sim.dwarves()[who.0 as usize].name
                        ),
                    ),
                    (_, Some(_)) => Wait::Reachable(now),
                    (_, None) => Wait::Later(now + RECHECK),
                },
            );
        }
    }

    /// The dwarves all walk to each other and to a cell open to the sky.
    fn trap_rule(&self, sim: &Sim) {
        let world = sim.world();
        let regions = sim.reaches();
        if regions.len() != 1 {
            let apart: Vec<DwarfId> = (sim.dwarves().iter())
                .filter(|d| !regions[0].contains(d.pos))
                .map(|d| d.id)
                .collect();
            self.fail(sim, &apart, "dwarves cut off from each other".to_owned());
        }
        let sky = |c: Pos| world.is_floor(c) && world.surface_level(c.x, c.z) == Some(c.y);
        if !regions[0].cells().any(sky) {
            self.fail(sim, &[], "no way to the surface".to_owned());
        }
    }

    /// The trap check now, that every order given ended or cannot be reached, and that no item
    /// a dwarf can walk to lies loose while the stockpile has room for it he can walk to.
    fn end(&mut self, sim: &Sim) {
        self.trap_rule(sim);
        // While someone hauls, the game was cut short: a colony that eats makes room all the time.
        if let Some((item, room)) = item_to_haul(sim).filter(|_| !hauling(sim)) {
            self.fail(
                sim,
                &[],
                format!("an item at {item:?} left loose, room at {room:?}"),
            );
        }
        for &order in &self.given {
            if self.completed.contains(&order)
                || self.failed.contains_key(&order)
                || self.cancelled.contains(&order)
            {
                continue;
            }
            let Some(task) = sim.tasks().iter().find(|t| t.id == order) else {
                self.fail(
                    sim,
                    &[],
                    format!("{order:?} vanished, neither done nor failed"),
                );
            };
            if let Some(d) = sim.reserved_by(order) {
                self.fail(sim, &[d], format!("{order:?} still under way at the end"));
            }
            if let Some(d) = who_could_do(sim, task, false) {
                self.fail(
                    sim,
                    &[d],
                    format!("{order:?} waits forever though a dwarf can reach a spot for it"),
                );
            }
        }
    }
}

/// A dwarf who could work `task`: the first, among those with no task (`free_only`) or all, with
/// a spot to work it from in his region, not on a block a task changes nor on one, nor held by a
/// dwarf at work, stopped on it or walking to stop there (`free_only` only: a task on the way of
/// another, or whose spots are all taken by workers, waits for them). A task whose blocks no
/// longer allow it can be done by nobody, but must fail: such a task is reported with the first
/// free dwarf.
fn who_could_do(sim: &Sim, task: &Task, free_only: bool) -> Option<DwarfId> {
    let world = sim.world();
    let candidates: Vec<&Dwarf> = (sim.dwarves().iter())
        .filter(|d| !free_only || work_of(d).is_none())
        .collect();
    let (after, changed) = world_after(world, &[(task.target, task.kind)]);
    if changed.is_empty() {
        return candidates.first().map(|d| d.id);
    }
    let designated: BTreeSet<Pos> = sim.designated_blocks().collect();
    let at_work: BTreeSet<Pos> = (sim.dwarves().iter())
        .filter(|d| work_of(d).is_some())
        .flat_map(|d| [Some(d.stop()), d.movement().is_none().then_some(d.pos)])
        .flatten()
        .collect();
    let spots: Vec<Pos> = (order_spots(world, &after, task.target, task.kind).into_iter())
        .filter(|q| {
            !free_only
                || !(designated.contains(q)
                    || designated.contains(&q.down())
                    || at_work.contains(q))
        })
        .collect();
    let regions = sim.reaches();
    candidates
        .into_iter()
        .find(|d| {
            (regions.iter())
                .find(|r| r.contains(d.pos))
                .is_some_and(|r| spots.iter().any(|&q| r.contains(q)))
        })
        .map(|d| d.id)
}

/// The cells dwarf `d` holds: where he stops next, and his own while standing (`Sim`'s `stops`).
fn held(d: &Dwarf) -> Vec<Pos> {
    [Some(d.stop()), d.movement().is_none().then_some(d.pos)]
        .into_iter()
        .flatten()
        .collect()
}

/// A cell free time keeps off: a ramp, a ladder or its open top.
fn slope(world: &World, p: Pos) -> bool {
    world.ramp(p).is_some() || world.is_ladder(p) || world.is_ladder(p.down())
}

/// A ration lies on `p`, or it is of the stockpile: no dwarf on free time stops there while he has another cell.
fn among_goods(sim: &Sim, p: Pos) -> bool {
    sim.in_stockpile(p)
        || sim
            .items_on_ground()
            .any(|(q, kind, _)| q == p && kind == ItemKind::Ration)
}

/// A flat cell with no food on it within `NEAR_MOVES` moves of `d`, known with the block under it, held by no other
/// dwarf (stopped in it, or walking to stop there) nor in `held_then`, by a walk that crosses no
/// block a task changes: where he would rest instead of a slope or food.
fn free_flat_cell_near(
    sim: &Sim,
    d: &Dwarf,
    designated: &BTreeSet<Pos>,
    held_then: &BTreeSet<Pos>,
) -> Option<Pos> {
    let (world, known) = (sim.world(), sim.known());
    let mut taken: BTreeSet<Pos> = (sim.dwarves().iter())
        .filter(|o| o.id != d.id)
        .flat_map(held)
        .collect();
    taken.extend(held_then);
    let on_task = |p: Pos| designated.contains(&p) || designated.contains(&p.down());
    let free = |p: Pos| {
        !slope(world, p) && known.contains(p) && known.contains(p.down()) && !taken.contains(&p)
    };
    let mut seen = BTreeSet::from([d.pos]);
    let mut queue = VecDeque::from([(d.pos, 0)]);
    while let Some((p, n)) = queue.pop_front() {
        if p != d.pos && free(p) && !among_goods(sim, p) {
            return Some(p);
        }
        if n < NEAR_MOVES {
            for (q, _) in moves(world, p) {
                if !on_task(q) && seen.insert(q) {
                    queue.push_back((q, n + 1));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Playing a scenario.

/// The orders of a scenario: called before each tick with the tick about to run (0 first), it
/// gives the orders due then. It must depend on the sim and the tick only: it is played again on
/// the loaded copy.
type Orders<'a> = &'a dyn Fn(&mut Sim, u64) -> Vec<OrderId>;

struct Scenario<'a> {
    name: String,
    sim: Sim,
    orders: Orders<'a>,
    /// Ticks with orders coming; then up to `drain` more, until no task is left and nobody hauls.
    ticks: u64,
    drain: u64,
}

/// How a scenario ended.
struct Outcome {
    sim: Sim,
    given: usize,
    completed: usize,
    failed: BTreeMap<OrderId, DigError>,
    /// Someone carried an item when the game was saved halfway.
    carrying_at_save: bool,
    /// Rations taken to be eaten, nights slept by each dwarf, tasks left for a need, gauges that
    /// ran empty.
    eaten: u32,
    sleeps: Vec<u32>,
    left_work: u32,
    emptied: u32,
    emptied_with_food: u32,
}

/// Plays a scenario under `Watch`, saves and loads it at half its ticks and plays the loaded copy
/// alongside: both must give the same reports and end in the same state.
fn play(s: Scenario) -> Outcome {
    let Scenario {
        name,
        mut sim,
        orders,
        ticks,
        drain,
    } = s;
    let mut watch = Watch::new(name.clone(), &sim);
    let mut twin: Option<Sim> = None;
    let mut carrying_at_save = false;
    let mut t = 0;
    let mut working = true;
    while t < ticks || (t < ticks + drain && working) {
        if t == ticks / 2 {
            let json = sim.save_json();
            let mut loaded = Sim::load_json(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
            loaded.set_berries(sim.berries_on());
            assert_eq!(loaded, sim, "{name}: the loaded save is the game");
            carrying_at_save = sim.dwarves().iter().any(|d| d.carrying().is_some());
            twin = Some(loaded);
        }
        if t < ticks {
            let before: Vec<OrderId> = sim.tasks().iter().map(|t| t.id).collect();
            let given = orders(&mut sim, t);
            let left: BTreeSet<OrderId> = sim.tasks().iter().map(|t| t.id).collect();
            (watch.cancelled).extend(before.into_iter().filter(|o| !left.contains(o)));
            if let Some(twin) = &mut twin {
                assert_eq!(
                    orders(twin, t),
                    given,
                    "{name}: the copy took the same orders"
                );
            }
            watch.given.extend(given);
        }
        watch.designated = sim.designated_blocks().collect();
        let report = sim.tick();
        watch.tick(&sim, &report);
        working = !sim.tasks().is_empty() || hauling(&sim) || item_to_haul(&sim).is_some();
        if let Some(twin) = &mut twin
            && twin.tick() != report
        {
            panic!("{name}, tick {t}: the loaded copy went another way");
        }
        t += 1;
    }
    watch.end(&sim);
    let twin = twin.expect("saved halfway");
    assert!(
        twin == sim && twin.save_json() == sim.save_json(),
        "{name}: the loaded copy ended elsewhere"
    );
    Outcome {
        sim,
        given: watch.given.len(),
        completed: watch.completed.len(),
        failed: watch.failed,
        carrying_at_save,
        eaten: watch.eaten,
        sleeps: watch.sleeps,
        left_work: watch.left_work,
        emptied: watch.emptied,
        emptied_with_food: watch.emptied_with_food,
    }
}

/// What a player does next, drawn from `seed` and the tick: anything the game lets him do, near one
/// of the dwarves. An area of digs or dig downs, a few blocks of every kind, a ladder up or down, an
/// area of trees, a stockpile laid out or taken out, a third of the orders cancelled, new
/// priorities. The orders he gave.
fn player_acts(sim: &mut Sim, seed: u64, t: u64) -> Vec<OrderId> {
    // splitmix64: a draw per question, the same on the loaded copy.
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ t;
    let mut draw = |n: i32| {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as i32
    };
    let size = sim.world().size();
    let who = draw(sim.dwarves().len() as i32) as usize;
    let near = sim.dwarves()[who].pos;
    let a = near.offset(draw(13) - 6, 0, draw(13) - 6);
    let (wide, deep) = (draw(5), draw(5));
    let area = |y: i32| -> Vec<Pos> {
        (a.z..=a.z + deep)
            .flat_map(|z| (a.x..=a.x + wide).map(move |x| Pos::new(x, y, z)))
            .filter(|p| (0..size.x).contains(&p.x) && (0..size.z).contains(&p.z))
            .filter(|p| (1..size.y).contains(&p.y))
            .collect()
    };
    let given = |results: Vec<Result<OrderId, DigError>>| results.into_iter().flatten().collect();
    match draw(10) {
        0 | 1 => {
            let targets = area(a.y - draw(3));
            given(sim.order_area(&targets, OrderKind::Dig))
        }
        2 => given(sim.order_area(&area(a.y - 1), OrderKind::DigDown)),
        3 => orders_near(sim, near, 4, &KINDS),
        4 => {
            let (up, levels) = (draw(2) == 0, 2 + draw(3));
            if !(0..size.x).contains(&a.x) || !(0..size.z).contains(&a.z) {
                return Vec::new();
            }
            let steps = ladder_steps(sim.world(), a, levels, up);
            (sim.order_ladder(&steps).into_iter())
                .filter_map(|(_, r)| r.ok())
                .collect()
        }
        5 => given(sim.order_area(&area(a.y), OrderKind::Fell)),
        6 | 7 => {
            let b = a.offset(wide.min(2), 0, deep.min(2));
            if draw(3) == 0 {
                sim.remove_stockpile(a, b);
            } else {
                let _ = sim.designate_stockpile(a, b);
            }
            Vec::new()
        }
        8 => {
            let ids: Vec<OrderId> = sim.tasks().iter().map(|t| t.id).collect();
            let picked: Vec<OrderId> = ids.into_iter().filter(|_| draw(3) == 0).collect();
            sim.cancel(&picked);
            Vec::new()
        }
        _ => {
            let ids: Vec<OrderId> = sim.tasks().iter().map(|t| t.id).collect();
            for id in ids {
                let level = 1 + draw(7) as u8;
                sim.set_priority(id, Priority::new(level).expect("1 to 7"));
            }
            Vec::new()
        }
    }
}

/// A player at work for `ticks`, an action every `every` (`player_acts`), then what is left to do.
fn a_players_game(seed: u64, dwarves: usize, ticks: u64, every: u64, caverns: bool) -> Outcome {
    play(Scenario {
        name: format!("a player's game, seed {seed}, {dwarves} dwarves, caverns {caverns}"),
        sim: Sim::with_dwarves(seed, dwarves, caverns),
        orders: &|sim, t| {
            if t.is_multiple_of(every) {
                player_acts(sim, seed, t)
            } else {
                Vec::new()
            }
        },
        ticks,
        drain: 5000 + 15000 / dwarves as u64, // a dwarf alone hauls for long
    })
}

#[test]
fn a_player_does_a_bit_of_everything() {
    each(&[1, 42], &[3, 8], |s, n| {
        a_players_game(s, n, 1200, 50, s % 2 == 0)
    });
}

/// Whatever the player does to a game just loaded, before its first tick, gives the game he would
/// have had without saving: what the sim derives and does not save is built by then or not needed.
#[test]
fn a_loaded_game_takes_any_action_before_its_first_tick() {
    let seed = 5;
    let mut sim = Sim::with_dwarves(seed, 6, false);
    for t in 0..1500 {
        if t % 50 == 0 {
            player_acts(&mut sim, seed, t);
        }
        sim.tick();
        if t % 60 != 59 {
            continue;
        }
        let json = sim.save_json();
        for action in 0..12 {
            let mut played = sim.clone();
            let mut loaded = Sim::load_json(&json).expect("the game loads");
            let given = player_acts(&mut played, seed + 100, t + action);
            assert_eq!(player_acts(&mut loaded, seed + 100, t + action), given);
            for _ in 0..30 {
                assert_eq!(loaded.tick(), played.tick(), "tick {t}, action {action}");
            }
            assert_eq!(loaded, played, "tick {t}, action {action}");
        }
    }
}

/// Two haulers called to eat put their rations down on one cell on the same tick, and one starts
/// to eat there: the other leaves the cell within that tick (`Sim::leave_shared_cells`).
#[test]
fn a_dwarf_leaves_a_cell_another_stops_on_within_the_tick() {
    a_players_game(9, 3, 1380, 60, false);
}

#[test]
#[ignore = "long: more seeds, a day"]
fn a_player_does_a_bit_of_everything_long() {
    // A thread per seed: each game fails on its own, so one run tells every seed that does.
    let games: Vec<_> = (1..=12u64)
        .map(|s| {
            std::thread::spawn(move || {
                each(&[s], &[1, 3, 8, 25], |s, n| {
                    a_players_game(s, n, 6000, 60, s % 2 == 0)
                })
            })
        })
        .collect();
    let failed = games.into_iter().filter_map(|g| g.join().err()).count();
    assert_eq!(failed, 0, "seeds that failed (each told above)");
}

fn no_orders(_: &mut Sim, _: u64) -> Vec<OrderId> {
    Vec::new()
}

/// Every order kind, in turn.
const KINDS: [OrderKind; 6] = [
    OrderKind::Dig,
    OrderKind::DigDown,
    OrderKind::RampUp(Dir::PlusX),
    OrderKind::RampDown(Dir::MinusZ),
    OrderKind::RampUp(Dir::MinusZ),
    OrderKind::RampDown(Dir::PlusX),
];

/// Up to `n` orders the sim accepts on the blocks nearest `at` (within 8 cells across, 3 down
/// and 1 up), the `kinds` in turn, as a player would give them.
fn orders_near(sim: &mut Sim, at: Pos, n: usize, kinds: &[OrderKind]) -> Vec<OrderId> {
    let s = sim.world().size();
    let mut cells: Vec<(i32, Pos)> = Vec::new();
    for y in (at.y - 3).max(1)..=(at.y + 1).min(s.y - 1) {
        for z in (at.z - 8).max(0)..=(at.z + 8).min(s.z - 1) {
            for x in (at.x - 8).max(0)..=(at.x + 8).min(s.x - 1) {
                let p = Pos::new(x, y, z);
                let d = (p.x - at.x).abs() + (p.y - at.y).abs() + (p.z - at.z).abs();
                cells.push((d, p));
            }
        }
    }
    cells.sort();
    let reaches = sim.reaches();
    let mut given = Vec::new();
    for (_, p) in cells {
        if given.len() == n {
            break;
        }
        for k in 0..kinds.len() {
            let kind = kinds[(given.len() + k) % kinds.len()];
            if sim.check_order_with(p, kind, &reaches).is_ok() {
                given.push(sim.order(p, kind).expect("checked just now"));
                break;
            }
        }
    }
    given
}

/// The `n` cells a walk from `start` reaches first, breadth first: where `n` dwarves start.
fn spawns(world: &World, start: Pos, n: usize) -> Vec<Pos> {
    let mut cells = vec![start];
    let mut next = 0;
    while cells.len() < n {
        let at = *cells.get(next).expect("room for every dwarf");
        for (q, _) in moves(world, at) {
            if cells.len() < n && !cells.contains(&q) {
                cells.push(q);
            }
        }
        next += 1;
    }
    cells
}

/// Plays `scenario(seed, dwarves)` for every pair.
fn each(seeds: &[u64], counts: &[usize], scenario: impl Fn(u64, usize) -> Outcome) {
    for &seed in seeds {
        for &n in counts {
            scenario(seed, n);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The scenarios.

/// Free time only, on the generated world: `ticks` of wandering, joining, chatting and resting.
fn free_time_only(seed: u64, dwarves: usize, ticks: u64) -> Outcome {
    let out = play(Scenario {
        name: format!("free time, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_dwarves(seed, dwarves, true),
        orders: &no_orders,
        ticks,
        drain: 0,
    });
    if dwarves > 1 {
        assert!(
            out.sim.dwarves().iter().any(|d| {
                (out.sim.dwarves().iter()).any(|o| out.sim.chats_between(d.id, o.id) > 0)
            }),
            "seed {seed}, {dwarves} dwarves: nobody chatted"
        );
    }
    out
}

#[test]
fn free_time_only_for_two_minutes() {
    each(&[1, 42], &[1, 3, 12, 50], |s, n| free_time_only(s, n, 1200));
}

#[test]
#[ignore = "long: ten game minutes"]
fn free_time_only_for_ten_minutes() {
    each(&[1, 2, 3, 7, 42, 99], &[1, 3, 12, 50], |s, n| {
        free_time_only(s, n, 6000)
    });
}

/// Many orders of every kind at once near the first dwarf, then until they are all done.
fn burst(seed: u64, dwarves: usize, orders: usize) -> Outcome {
    let out = play(Scenario {
        name: format!("burst of {orders} orders, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_dwarves(seed, dwarves, true),
        orders: &|sim, t| {
            if t == 0 {
                let at = sim.dwarves()[0].pos;
                orders_near(sim, at, orders, &KINDS)
            } else {
                Vec::new()
            }
        },
        ticks: 1,
        drain: 8000,
    });
    assert!(
        out.given >= orders.min(10) && out.completed > 0,
        "{} given, {} done",
        out.given,
        out.completed
    );
    out
}

#[test]
fn a_burst_of_orders() {
    each(&[7, 42], &[1, 3, 12, 50], |s, n| {
        burst(s, n, (2 * n + 8).min(40))
    });
}

#[test]
#[ignore = "long: more seeds, more orders"]
fn a_burst_of_orders_long() {
    each(&[1, 2, 3, 5, 7, 42, 99], &[1, 3, 12, 50], |s, n| {
        burst(s, n, (3 * n + 10).min(120))
    });
}

/// Orders over time while the others chat and wander: every `every` ticks, a few near one dwarf
/// in turn.
fn orders_over_time(seed: u64, dwarves: usize, ticks: u64, every: u64) -> Outcome {
    play(Scenario {
        name: format!("orders over time, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_dwarves(seed, dwarves, true),
        orders: &|sim, t| {
            if t % every != every / 2 {
                return Vec::new();
            }
            let round = (t / every) as usize;
            let at = sim.dwarves()[round % sim.dwarves().len()].pos;
            let kinds = [KINDS[round % KINDS.len()], OrderKind::Dig];
            orders_near(sim, at, 3, &kinds)
        },
        ticks,
        drain: 8000,
    })
}

/// Days of play with food and orders coming all the time: each dwarf eats about three times
/// and sleeps once a day, nobody starves or drops from exhaustion, busy dwarves leave tasks for
/// their needs and the tasks are done all the same (the Watch checks every tick). Orders every
/// 90 ticks.
fn days_of_needs(seed: u64, dwarves: usize, days: u32) -> Outcome {
    let out = orders_over_time(seed, dwarves, (days * NEEDS_DAY_TICKS) as u64, 90);
    let (n, days) = (dwarves as u32, days);
    assert!(
        (n * days * 2..=n * days * 4).contains(&out.eaten),
        "{} meals for {n} dwarves in {days} days",
        out.eaten
    );
    // The orders end within the drain, played too: days and a part.
    let played = (out.sim.tick_count()).div_ceil(NEEDS_DAY_TICKS as u64) as u32;
    assert!(
        out.sleeps
            .iter()
            .all(|&s| (days - 1..=played + 1).contains(&s)),
        "sleeps {:?} in {days} days and the drain",
        out.sleeps
    );
    assert_eq!(
        out.emptied_with_food, 0,
        "a gauge ran empty with food at hand"
    );
    assert!(out.left_work > 0, "nobody left a task for a need");
    out
}

#[test]
fn dwarves_eat_and_sleep_through_three_days_of_work() {
    days_of_needs(42, 3, 3);
}

#[test]
#[ignore = "long: more seeds and dwarves, five days"]
fn dwarves_eat_and_sleep_through_five_days_of_work() {
    // Seed 1 with 12 dwarves once rested on a ramp (tick 5492, before gauges were staggered):
    // the cheapest walk to the flat cell beside him crossed a task's block, and free-time walks
    // tried no other way (audit of 20 Dec 2026, I4).
    std::thread::scope(|scope| {
        for s in [1, 7, 99] {
            scope.spawn(move || each(&[s], &[3, 12], |s, n| days_of_needs(s, n, 5)));
        }
    });
}

/// The same with no food at all (`set_needs` off then on takes the starting stock away): the
/// dwarves starve and keep working; the orders end as with food.
#[test]
fn without_food_dwarves_starve_and_keep_working() {
    let mut sim = Sim::with_dwarves(7, 3, true);
    sim.set_needs(false);
    sim.set_needs(true);
    sim.set_berries(false);
    let out = play(Scenario {
        name: "no food, seed 7, 3 dwarves".to_owned(),
        sim,
        orders: &|sim, t| {
            if t % 300 != 150 {
                return Vec::new();
            }
            let at = sim.dwarves()[(t / 300) as usize % 3].pos;
            orders_near(sim, at, 3, &[OrderKind::Dig])
        },
        ticks: 2 * NEEDS_DAY_TICKS as u64,
        drain: 8000,
    });
    assert_eq!(out.eaten, 0);
    assert!(out.emptied >= 3, "{} gauges ran empty", out.emptied);
    assert!(out.completed > 10, "{} orders done", out.completed);
    for d in out.sim.dwarves() {
        assert_eq!(d.needs().no_food(), Some(NoFood::Unreachable), "{}", d.name);
    }
}

#[test]
fn orders_arrive_while_dwarves_chat_and_wander() {
    each(&[5, 42], &[1, 3, 12, 50], |s, n| {
        orders_over_time(s, n, 1500, 150)
    });
}

#[test]
#[ignore = "long: ten game minutes"]
fn orders_arrive_while_dwarves_chat_and_wander_long() {
    each(&[1, 2, 3, 5, 7, 42, 99], &[1, 3, 12, 50], |s, n| {
        orders_over_time(s, n, 6000, 100)
    });
}

/// More dwarves than tasks, and more tasks than dwarves.
#[test]
fn more_dwarves_than_tasks_and_more_tasks_than_dwarves() {
    for seed in [3, 42] {
        burst(seed, 50, 3);
        burst(seed, 12, 1);
        burst(seed, 1, 30);
        burst(seed, 3, 60);
    }
}

/// Lays out `n` stockpile cells, those nearest `at` on its level (within 12 cells) that can
/// be; how many it could.
fn stockpile_near(sim: &mut Sim, at: Pos, n: usize) -> usize {
    let mut cells: Vec<(i32, Pos)> = (-12..=12)
        .flat_map(|dz| (-12..=12).map(move |dx| at.offset(dx, 0, dz)))
        .map(|p| ((p.x - at.x).abs() + (p.z - at.z).abs(), p))
        .collect();
    cells.sort();
    let mut laid = 0;
    for (_, c) in cells {
        if laid < n && sim.designate_stockpile(c, c).is_ok() {
            laid += 1;
        }
    }
    laid
}

/// On a flat rock world (floor at y = 5, so every block dug is a stone), a burst of orders near
/// the first dwarf with a stockpile of `cells` cells laid out 4 cells east of him at the start
/// (some orders may dig its floor away): the stones are hauled to it as they come,
/// digging first. At the end nobody hauls, and `Watch::end` checks that no stone a dwarf can
/// walk to lies loose while the stockpile has room he can walk to: with enough room every such
/// stone is in it; with too little it is full and the rest stays loose.
fn stockpile(seed: u64, dwarves: usize, orders: usize, cells: usize) -> Outcome {
    let world = rock_world(Pos::new(24, 10, 24), 4);
    let start = Pos::new(12, 5, 12);
    let out = play(Scenario {
        name: format!(
            "stockpile of {cells} cells, {orders} orders, seed {seed}, {dwarves} dwarves"
        ),
        sim: Sim::with_world(seed, world.clone(), &spawns(&world, start, dwarves)),
        orders: &|sim, t| {
            if t > 0 {
                return Vec::new();
            }
            let at = sim.dwarves()[0].pos;
            let laid = stockpile_near(sim, at.offset(4, 0, 0), cells);
            assert_eq!(laid, cells, "room for the stockpile");
            orders_near(sim, at, orders, &KINDS)
        },
        ticks: 400,
        drain: 8000,
    });
    let sim = &out.sim;
    assert!(!hauling(sim), "still hauling at the end");
    let stacked: u32 = (sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .sum();
    assert!(
        stacked > 0,
        "seed {seed}, {dwarves} dwarves: nothing hauled"
    );
    out
}

#[test]
fn stones_are_hauled_to_the_stockpile_as_they_are_dug() {
    let mid_carry = std::cell::Cell::new(0);
    each(&[7, 42], &[1, 3, 12, 50], |s, n| {
        let out = stockpile(s, n, (2 * n + 8).min(40), 12);
        mid_carry.set(mid_carry.get() + usize::from(out.carrying_at_save));
        out
    });
    let mid_carry = mid_carry.get();
    assert!(mid_carry > 0, "some game saved mid-carry");
    println!("{mid_carry} of 8 games saved mid-carry");
}

#[test]
fn a_stockpile_too_small_fills_and_the_rest_stays_loose() {
    each(&[7, 42], &[1, 3, 12], |s, n| stockpile(s, n, 20, 1));
}

/// On a generated world larger than the default one (`--world=128`), a stockpile of 12 cells
/// beside the first dwarf and 20 dig orders on the rock nearest the first rock east of him on his
/// level (the cliff, some 30 cells across the meadow): dug, and the stones hauled back.
fn larger_world(seed: u64, dwarves: usize) -> Outcome {
    let size = Pos::new(128, worldgen::DEFAULT_SIZE.y, 128);
    let out = play(Scenario {
        name: format!("larger world, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_size(seed, size, dwarves, true),
        orders: &|sim, t| {
            if t > 0 {
                return Vec::new();
            }
            let at = sim.dwarves()[0].pos;
            assert_eq!(stockpile_near(sim, at, 12), 12, "room for the stockpile");
            let face = (at.x..size.x)
                .map(|x| Pos::new(x, at.y, at.z))
                .find(|&p| sim.world().get(p) == BlockKind::Rock)
                .expect("rock east of the dwarves");
            orders_near(sim, face, 20, &[OrderKind::Dig])
        },
        ticks: 400,
        drain: 8000,
    });
    let stacked: u32 = (out.sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .sum();
    assert!(
        out.given == 20 && out.completed > 0 && stacked > 0,
        "seed {seed}, {dwarves} dwarves: {} given, {} done, {stacked} stacked",
        out.given,
        out.completed
    );
    out
}

#[test]
fn a_larger_world_is_dug_and_hauled() {
    each(&[42], &[3, 12], larger_world);
}

/// Two rooms open to the sky joined by a corridor one cell wide, walled two blocks high so
/// nobody climbs over: the west room x 1 to 6, the east room x 17 to 22, both z 2 to 9; the
/// corridor along z = 5. Floor at y = 3.
fn corridor_world() -> World {
    let mut w = rock_world(Pos::new(24, 8, 12), 4);
    let mut open = |x: i32, z: i32| {
        w.set(Pos::new(x, 4, z), BlockKind::Air);
        w.set(Pos::new(x, 3, z), BlockKind::Air);
    };
    for z in 2..=9 {
        for x in (1..=6).chain(17..=22) {
            open(x, z);
        }
    }
    for x in 7..=16 {
        open(x, 5);
    }
    w
}

/// Half the dwarves in each room; orders in the east room for everyone, then in the west room
/// at the top priority while the first walk is under way: they cross in both directions.
fn corridor(seed: u64, dwarves: usize) -> Outcome {
    let world = corridor_world();
    let west = spawns(&world, Pos::new(3, 3, 5), dwarves.div_ceil(2));
    let east = spawns(&world, Pos::new(20, 3, 5), dwarves / 2);
    let all: Vec<Pos> = west.into_iter().chain(east).collect();
    // The north wall of a room, at foot level, from x0 on: dug from the room.
    let wall = |sim: &mut Sim, x0: i32, n: usize| {
        let mut given = Vec::new();
        for x in x0..x0 + 6 {
            if given.len() < n
                && let Ok(id) = sim.order(Pos::new(x, 3, 1), OrderKind::Dig)
            {
                given.push(id);
            }
        }
        given
    };
    let out = play(Scenario {
        name: format!("corridor, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(seed, world, &all),
        orders: &|sim, t| match t {
            0 => wall(sim, 17, dwarves.min(6)),
            60 => {
                let given = wall(sim, 1, dwarves.min(6));
                for &id in &given {
                    sim.set_priority(id, Priority::MOST);
                }
                given
            }
            _ => Vec::new(),
        },
        ticks: 400,
        drain: 4000,
    });
    assert_eq!(out.completed, out.given, "every wall block dug");
    out
}

#[test]
fn dwarves_cross_in_a_one_cell_corridor() {
    each(&[1, 2], &[2, 6, 12], corridor);
}

/// Dwarves in the first cells of a dead-end corridor, one cell wide, and a dig down under the
/// first: his neighbour makes room for the digger, and with nine the nearest free cell is eight
/// moves on, a longer walk than free time's own (stepping aside, `ROOM_MOVES`). With `rise`, the
/// corridor climbs that many blocks a cell from its second cell on.
fn crowded_dead_end(seed: u64, dwarves: usize, rise: i32) -> Outcome {
    let floor = |x: i32| 2 + rise * (x - 1).max(0);
    let top = floor(15) + 2;
    let mut world = rock_world(Pos::new(16, top + 4, 3), top);
    for x in 0..16 {
        for y in floor(x) + 1..=top {
            world.set(Pos::new(x, y, 1), BlockKind::Air);
        }
    }
    let all: Vec<Pos> = (0..dwarves as i32)
        .map(|x| Pos::new(x, floor(x) + 1, 1))
        .collect();
    let out = play(Scenario {
        name: format!("crowded dead end rising {rise}, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(seed, world, &all),
        orders: &|sim, t| match t {
            0 => vec![sim.order(Pos::new(0, 2, 1), OrderKind::DigDown).unwrap()],
            _ => Vec::new(),
        },
        // Up the stair, long enough to watch the whole walk aside.
        ticks: if rise == 0 { 200 } else { 400 },
        drain: 2000,
    });
    assert_eq!(out.completed, out.given, "the dig down done");
    out
}

#[test]
fn a_crowd_in_a_dead_end_makes_room_for_a_dig() {
    each(&[1, 2], &[9], |s, n| crowded_dead_end(s, n, 0));
}

/// The same up a stair of whole-block steps, eleven dwarves: the walk aside is ten climbs,
/// longer than any wander of free time's own (`Free::max_ticks`).
#[test]
fn a_crowd_on_a_dead_end_stair_makes_room_for_a_dig() {
    each(&[1, 2], &[11], |s, n| crowded_dead_end(s, n, 1));
}

/// Six dwarves shut in a pit of 3 by 4 cells (walls three blocks high: nobody climbs out) for
/// two days, with nothing to do but live: two days of rations lie loose in piles of
/// `STACK_MAX` on most cells, two cells are stockpile. A crowd where every walk aside is long,
/// every free cell holds a pile, nobody finds a bed and the rations are hauled to the stockpile
/// between meals (audit of 20 Dec 2026, T3: where C2 and I1 lived). Each eats two to four times a
/// day and sleeps, no gauge runs empty with food at hand, and `Watch` holds every tick.
fn narrow_room(seed: u64, dwarves: usize) -> Outcome {
    const DAYS: u32 = 2;
    let mut world = rock_world(Pos::new(7, 10, 8), 7);
    let room = rectangle(5, (2, 2), (4, 5));
    for &p in &room {
        for y in 5..=7 {
            world.set(Pos::new(p.x, y, p.z), BlockKind::Air);
        }
    }
    let (stockpile, rest) = (&room[room.len() - 2..], &room[..room.len() - 2]);
    let sim = Sim::with_world(seed, world, &rest[..dwarves]);
    let rations = (dwarves as u32 * MEALS_PER_DAY * DAYS).div_ceil(STACK_MAX) + 1;
    let mut save: serde_json::Value = serde_json::from_str(&sim.save_json()).unwrap();
    let loose = save["sim"]["items"]["loose"].as_array_mut().unwrap();
    for at in rest.iter().rev().take(rations as usize) {
        loose.push(serde_json::json!([[at, "Ration"], STACK_MAX]));
    }
    let mut sim = Sim::load_json(&save.to_string()).unwrap();
    for &c in stockpile {
        sim.designate_stockpile(c, c).unwrap();
    }
    let out = play(Scenario {
        name: format!("narrow room, seed {seed}, {dwarves} dwarves"),
        sim,
        orders: &no_orders,
        ticks: (DAYS * NEEDS_DAY_TICKS) as u64,
        drain: 2000,
    });
    let n = dwarves as u32;
    assert!(
        (n * DAYS * 2..=n * DAYS * 4).contains(&out.eaten),
        "{} meals for {n} dwarves in {DAYS} days",
        out.eaten
    );
    assert!(
        out.sleeps.iter().all(|&s| s >= 1),
        "sleeps {:?}",
        out.sleeps
    );
    assert_eq!(out.emptied, 0, "a gauge ran empty");
    out
}

#[test]
fn six_dwarves_live_two_days_in_a_narrow_room() {
    each(&[1, 2], &[6], narrow_room);
}

/// A staircase of ramps down `DEPTH` levels, each ordered when the one before is carved, then
/// digs at its foot as long as orders come; for 1 to 12 dwarves.
fn staircase(seed: u64, dwarves: usize) -> Outcome {
    const DEPTH: i32 = 6;
    const TOP: i32 = 12;
    let world = rock_world(Pos::new(20, 16, 12), TOP);
    let start = Pos::new(2, TOP + 1, 6);
    let ramps: Vec<Pos> = (0..DEPTH).map(|k| Pos::new(4 + k, TOP - k, 6)).collect();
    let foot = Pos::new(4 + DEPTH, TOP + 1 - DEPTH, 6);
    let out = play(Scenario {
        name: format!("staircase, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(seed, world.clone(), &spawns(&world, start, dwarves)),
        orders: &|sim, _| {
            if !sim.tasks().is_empty() {
                return Vec::new();
            }
            match ramps.iter().find(|&&r| sim.world().ramp(r).is_none()) {
                Some(&r) => vec![
                    sim.order(r, OrderKind::RampDown(Dir::MinusX))
                        .unwrap_or_else(|e| panic!("ramp at {r:?}: {e}")),
                ],
                None => orders_near(sim, foot, 4, &[OrderKind::Dig]),
            }
        },
        ticks: 2500,
        drain: 4000,
    });
    assert!(
        ramps
            .iter()
            .all(|&r| out.sim.world().ramp(r) == Some(Dir::MinusX)),
        "the staircase is carved"
    );
    assert!(out.completed > ramps.len(), "digs at its foot");
    out
}

#[test]
fn a_staircase_dug_down_then_orders_at_its_foot() {
    each(&[1, 2], &[1, 3, 12], staircase);
}

/// A ladder down `DEPTH` levels, ordered whole at the start (`ladder_steps`), then, once it
/// is carved, a corridor dug from its foot (one area order); every stone hauled to a stockpile
/// on the surface, those of the corridor up the ladder; for 1 to 12 dwarves.
fn ladder_in_use(seed: u64, dwarves: usize) -> Outcome {
    const DEPTH: i32 = 6;
    const TOP: i32 = 12;
    let world = rock_world(Pos::new(20, 16, 12), TOP);
    let start = Pos::new(2, TOP + 1, 6);
    let top = Pos::new(8, TOP + 1, 6);
    let foot = Pos::new(8, TOP + 1 - DEPTH, 6);
    let mut sim = Sim::with_world(seed, world.clone(), &spawns(&world, start, dwarves));
    let (a, b) = (Pos::new(1, TOP + 1, 1), Pos::new(4, TOP + 1, 3));
    sim.designate_stockpile(a, b).unwrap();
    let steps = ladder_steps(sim.world(), top, DEPTH, false);
    let corridor: Vec<Pos> = (1..=6).map(|k| foot.offset(k, 0, 0)).collect();
    let out = play(Scenario {
        name: format!("ladder in use, seed {seed}, {dwarves} dwarves"),
        sim,
        orders: &|sim, t| {
            if t == 0 {
                return (sim.order_ladder(&steps).into_iter())
                    .map(|(p, r)| r.unwrap_or_else(|e| panic!("ladder at {p:?}: {e}")))
                    .collect();
            }
            if !sim.world().is_ladder(foot) || sim.designated_blocks().next().is_some() {
                return Vec::new();
            }
            if !sim.world().get(corridor[0]).is_solid() {
                return Vec::new();
            }
            (sim.order_area(&corridor, OrderKind::Dig).into_iter())
                .map(|r| r.expect("the corridor is dug from the foot"))
                .collect()
        },
        ticks: 1500,
        drain: 6000,
    });
    assert!(
        (steps.iter()).all(|&(p, _)| out.sim.world().is_ladder(p)),
        "the ladder is carved"
    );
    let column: Vec<Pos> = (1..=DEPTH).rev().map(|k| top.offset(0, -k, 0)).collect();
    assert_eq!(
        out.sim.ladder_at(top),
        Some(column),
        "one ladder, foot to top"
    );
    assert_eq!(out.completed, steps.len() + corridor.len());
    let stacked: u32 = (out.sim.stockpile())
        .filter_map(|(_, s)| s.map(|(_, n)| n))
        .sum();
    assert_eq!(
        stacked,
        (steps.len() + corridor.len()) as u32,
        "every stone hauled, the corridor's up the ladder"
    );
    out
}

#[test]
fn a_ladder_dug_down_then_used_to_haul_from_its_foot() {
    each(&[1, 2], &[1, 3, 12], ladder_in_use);
}

/// Two digs side by side at the floor of a two-cell pocket one step below the ground: each
/// block's only spot is the cell on the other. Before, neither was ever taken (a spot on a
/// task's block was never free) and both waited forever. Now a dwarf stands on the second
/// block, nobody's task yet, to dig the first; the second is then left one spot, in the pit the
/// first leaves, from which it would trap its digger: it fails. Nothing waits.
fn digs_worked_from_each_others_block(seed: u64, dwarves: usize) -> Outcome {
    let mut world = rock_world(Pos::new(14, 10, 14), 5);
    let (a, b) = (Pos::new(7, 4, 7), Pos::new(8, 4, 7));
    world.set(a.up(), BlockKind::Air);
    world.set(b.up(), BlockKind::Air);
    let start = Pos::new(3, 6, 7);
    let given = std::cell::RefCell::new(Vec::new());
    let out = play(Scenario {
        name: format!("digs from each other's block, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(seed, world.clone(), &spawns(&world, start, dwarves)),
        orders: &|sim, t| {
            if t > 0 {
                return Vec::new();
            }
            for (block, spot) in [(a, b.up()), (b, a.up())] {
                assert_eq!(dig_spots(sim.world(), block), vec![spot]);
            }
            let ids: Vec<OrderId> = [a, b].map(|p| sim.order_dig(p).unwrap()).into();
            given.borrow_mut().clone_from(&ids);
            ids
        },
        ticks: 1,
        drain: 2000,
    });
    let [first, second] = given.borrow()[..] else {
        panic!("two orders")
    };
    assert_eq!(out.completed, 1, "the first is dug");
    assert!(out.sim.world().is_air(a));
    assert_eq!(out.failed.get(&second), Some(&DigError::WouldTrap));
    assert!(!out.failed.contains_key(&first));
    out
}

#[test]
fn digs_worked_only_from_each_others_block_do_not_wait_forever() {
    each(&[1, 2], &[1, 3], digs_worked_from_each_others_block);
}

/// A flat rock world, floor at y = 9, over a sealed cavern three levels down (y 4 to 6, x 9 to
/// 13, z 4 to 8) that nobody knows.
fn cavern_world() -> World {
    let mut w = rock_world(Pos::new(20, 14, 14), 8);
    for y in 4..=6 {
        for z in 4..=8 {
            for x in 9..=13 {
                w.set(Pos::new(x, y, z), BlockKind::Air);
            }
        }
    }
    w
}

/// Ramps down towards the cavern, a dig down over it, digs around: some find it at their first
/// swing and fail, some open onto it; then orders near its mouth once it is found.
fn cavern(seed: u64, dwarves: usize) -> Outcome {
    let start = Pos::new(3, 9, 6);
    let out = play(Scenario {
        name: format!("cavern, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(
            seed,
            cavern_world(),
            &spawns(&cavern_world(), start, dwarves),
        ),
        orders: &|sim, t| {
            let mut given = Vec::new();
            let mut order = |sim: &mut Sim, p: Pos, kind: OrderKind| {
                if let Ok(id) = sim.order(p, kind) {
                    given.push(id);
                }
            };
            match t {
                0 => {
                    // A staircase heading for the cavern's west wall, and a dig down onto its roof.
                    order(sim, Pos::new(6, 8, 6), OrderKind::RampDown(Dir::MinusX));
                    order(sim, Pos::new(11, 8, 6), OrderKind::DigDown);
                    order(sim, Pos::new(11, 8, 7), OrderKind::DigDown);
                }
                _ if t % 100 == 50 && t < 1500 => {
                    // Down the staircase as far as it goes, then the cavern's ceiling and walls.
                    for k in 1..4 {
                        let r = Pos::new(6 + k, 8 - k, 6);
                        if sim.world().ramp(r.offset(-1, 1, 0)).is_some() {
                            order(sim, r, OrderKind::RampDown(Dir::MinusX));
                        }
                    }
                    let at = sim.dwarves()[(t / 100) as usize % dwarves].pos;
                    given.extend(orders_near(sim, at, 2, &KINDS));
                }
                _ => {}
            }
            given
        },
        ticks: 1600,
        drain: 4000,
    });
    let found = out.sim.known().contains(Pos::new(11, 5, 6));
    assert!(found, "the cavern was found");
    out
}

#[test]
fn digging_into_a_hidden_cavern() {
    each(&[1, 2], &[1, 3, 12], cavern);
}

/// A ladder dug down from the floor over the hidden cavern, 6 levels: its top level is carved,
/// the next one's first swing finds the cavern under it. The ladder stops there: the rest of it
/// is dropped in one go, nothing waits, and the level carved stays, played through the watcher's
/// reloads.
fn ladder_over_a_hidden_cavern(seed: u64, dwarves: usize) -> Outcome {
    let start = Pos::new(3, 9, 6);
    let top = Pos::new(11, 9, 6);
    let steps = ladder_steps(&cavern_world(), top, 6, false);
    let out = play(Scenario {
        name: format!("ladder over a hidden cavern, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(
            seed,
            cavern_world(),
            &spawns(&cavern_world(), start, dwarves),
        ),
        orders: &|sim, t| {
            if t > 0 {
                return Vec::new();
            }
            (sim.order_ladder(&steps).into_iter())
                .map(|(p, r)| r.unwrap_or_else(|e| panic!("ladder at {p:?}: {e}")))
                .collect()
        },
        ticks: 1,
        drain: 3000,
    });
    assert_eq!(out.completed, 1, "its top level carved");
    assert_eq!(out.failed.len(), 5, "the rest dropped");
    assert!((out.failed.values()).all(|&r| r == DigError::CavernBelow));
    assert!(out.sim.tasks().is_empty());
    assert_eq!(out.sim.ladder_at(top), Some(vec![top.down()]));
    out
}

#[test]
fn a_ladder_over_a_hidden_cavern_stops_where_it_finds_it() {
    each(&[1, 2], &[1, 3, 12], ladder_over_a_hidden_cavern);
}

/// Orders that another order makes impossible while they are under way: a ramp down whose high
/// end (where it is carved from) another dwarf digs out, a wall whose only spot at the end of a
/// trench another dwarf digs down, a ramp up whose low end goes.
fn undermined(seed: u64, dwarves: usize) -> Outcome {
    // Rock up to y = 4, floor at y = 5; a trench one deep along z = 8 from x = 4 to 9, its east
    // end a wall at (10, 4, 8) reached only from the trench's last cell (9, 4, 8).
    let mut world = rock_world(Pos::new(20, 10, 14), 4);
    for x in 4..=9 {
        world.set(Pos::new(x, 4, 8), BlockKind::Air);
    }
    let start = Pos::new(3, 5, 4);
    let out = play(Scenario {
        name: format!("undermined, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_world(seed, world.clone(), &spawns(&world, start, dwarves)),
        orders: &|sim, t| {
            let mut given = Vec::new();
            let mut order = |sim: &mut Sim, p: Pos, kind: OrderKind| {
                if let Ok(id) = sim.order(p, kind) {
                    given.push(id);
                }
            };
            match t {
                0 => {
                    order(sim, Pos::new(10, 4, 3), OrderKind::RampDown(Dir::MinusX));
                    order(sim, Pos::new(10, 3, 8), OrderKind::Dig);
                    order(sim, Pos::new(12, 4, 11), OrderKind::RampDown(Dir::PlusZ));
                    order(sim, Pos::new(14, 5, 5), OrderKind::Dig);
                }
                // While those are walked to or dug: their spots' ground goes.
                12 => {
                    order(sim, Pos::new(9, 4, 3), OrderKind::DigDown);
                    order(sim, Pos::new(9, 3, 8), OrderKind::DigDown);
                    order(sim, Pos::new(12, 4, 12), OrderKind::DigDown);
                    order(sim, Pos::new(13, 4, 5), OrderKind::DigDown);
                }
                40 => {
                    order(sim, Pos::new(8, 3, 8), OrderKind::DigDown);
                    order(sim, Pos::new(14, 4, 4), OrderKind::RampDown(Dir::MinusZ));
                    order(sim, Pos::new(13, 4, 4), OrderKind::DigDown);
                }
                _ => {}
            }
            given
        },
        ticks: 300,
        drain: 4000,
    });
    assert!(out.given >= 8, "{} orders given", out.given);
    assert!(!out.failed.is_empty() || out.completed == out.given);
    out
}

#[test]
fn orders_made_impossible_while_under_way() {
    // Seed 1 with 12 dwarves found a trap, seed 2 and seed 9 a livelock (see docs/rules.md: trap
    // rule and free time).
    each(&[1, 2, 9], &[1, 3, 12], undermined);
}

/// The corners (x, z) of the area `area` orders: 4 by 3 blocks.
const AREA: [(i32, i32); 2] = [(6, 6), (9, 8)];

/// The blocks of the rectangle between `a` and `b` (x and z, inclusive) on level `y`, row by row,
/// as a drag orders them.
fn rectangle(y: i32, a: (i32, i32), b: (i32, i32)) -> Vec<Pos> {
    (a.1..=b.1)
        .flat_map(|z| (a.0..=b.0).map(move |x| Pos::new(x, y, z)))
        .collect()
}

/// `blocks` ordered all at once with `kind`, as a drag of the dig tools orders them
/// (`Sim::order_area`, through `TerrierSim.order_area`), in `world` with `dwarves` dwarves
/// around `start`, then played for `ticks` at least (saved and loaded halfway: 100 lands while
/// they dig), until every task went. Every block ordered is dug, nothing fails, and nobody is cut
/// off (`Watch` checks the trap rule as they dig; at the end, everyone can still walk to
/// everyone). Gives the outcome, the blocks ordered, the tick the last task went and the most
/// dwarves seen digging (each his own block: a task has one dwarf) in one tick of the first
/// `ticks`.
fn dig_area(
    name: &str,
    (seed, dwarves): (u64, usize),
    (world, start): (&World, Pos),
    (blocks, kind): (&[Pos], OrderKind),
    ticks: u64,
) -> (Outcome, Vec<Pos>, u64, usize) {
    let sim = Sim::with_world(seed, world.clone(), &spawns(world, start, dwarves));
    let ordered: Vec<Pos> = (blocks.iter().zip(sim.clone().order_area(blocks, kind)))
        .filter_map(|(&b, r)| r.is_ok().then_some(b))
        .collect();
    let done_at = std::cell::Cell::new(None);
    let most = std::cell::Cell::new(0);
    let name = format!("{name}, seed {seed}, {dwarves} dwarves");
    let out = play(Scenario {
        name: name.clone(),
        sim,
        orders: &|sim, t| {
            if t == 0 {
                return (sim.order_area(blocks, kind).into_iter())
                    .filter_map(Result::ok)
                    .collect();
            }
            let digging = (sim.dwarves().iter())
                .filter(|d| d.activity() == Activity::Digging)
                .count();
            most.set(most.get().max(digging));
            if sim.tasks().is_empty() && done_at.get().is_none() {
                done_at.set(Some(t));
            }
            Vec::new()
        },
        ticks,
        drain: 4000,
    });
    assert_eq!(out.given, ordered.len(), "{name}");
    assert_eq!(out.completed, out.given, "{name}: {:?} failed", out.failed);
    assert!(
        (ordered.iter()).all(|&b| out.sim.world().get(b) == BlockKind::Air),
        "{name}: every block ordered dug"
    );
    assert_eq!(out.sim.reaches().len(), 1, "{name}: a dwarf cut off");
    // Done during the drain: the game ended the tick the last task went.
    let done_at = done_at.get().unwrap_or(out.sim.tick_count());
    (out, ordered, done_at, most.get())
}

/// A rock outcrop one block high over `AREA`, on a flat rock floor (y = 4, so dwarves stand at
/// y = 5 and the outcrop is a wall on their level, as on the map), ordered dug all at once. Its
/// middle blocks are dug from the cells of the blocks around them once those are gone. Gives the
/// tick the last task went and the most dwarves seen digging in one tick.
fn area(seed: u64, dwarves: usize) -> (u64, usize) {
    let mut world = rock_world(Pos::new(16, 8, 16), 4);
    let blocks = rectangle(5, AREA[0], AREA[1]);
    for &b in &blocks {
        world.set(b, BlockKind::Rock);
    }
    let start = Pos::new(3, 5, 7);
    let (_, ordered, done_at, most) = dig_area(
        "area",
        (seed, dwarves),
        (&world, start),
        (&blocks, OrderKind::Dig),
        2400,
    );
    assert_eq!(ordered, blocks, "the whole area ordered");
    (done_at, most)
}

/// A cliff: rock up to y = 3 for x < 8 (a ledge: dwarves stand at y = 4) and up to y = 7 from
/// x = 8 on (its face along x = 8, its top four levels up, out of reach). Inside it the colony
/// knows only the face. With `chasm`, a cleft two blocks wide across the cliff at x = 13 and 14,
/// open from the bedrock to the sky: nobody gets down into it, nor across it.
fn cliff_world(chasm: bool) -> World {
    let size = Pos::new(24, 10, 16);
    let mut w = rock_world(size, 3);
    for y in 1..=7 {
        for z in 0..size.z {
            for x in 8..size.x {
                let cleft = chasm && (13..=14).contains(&x);
                if y >= 4 && !cleft {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                } else if cleft {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
    }
    w
}

/// Where the dwarves start on the cliff's ledge.
const LEDGE: Pos = Pos::new(3, 4, 7);

/// A room `wide` blocks along the cliff's face and `deep` into it, on the dwarves' level, ordered
/// in one drag: only its face is in reach when it is ordered.
fn room(seed: u64, dwarves: usize, (wide, deep): (i32, i32)) -> (u64, usize) {
    let blocks = rectangle(4, (8, 5), (8 + deep - 1, 5 + wide - 1));
    let (_, ordered, done_at, most) = dig_area(
        &format!("room {wide} by {deep}"),
        (seed, dwarves),
        (&cliff_world(false), LEDGE),
        (&blocks, OrderKind::Dig),
        2400,
    );
    assert_eq!(ordered, blocks, "the whole room ordered");
    (done_at, most)
}

#[test]
fn a_room_dragged_into_a_rock_face_is_ordered_and_dug_whole() {
    for (wide, deep) in [(3, 3), (5, 4)] {
        for seed in [1, 42] {
            let (alone, _) = room(seed, 1, (wide, deep));
            for dwarves in [3, 4] {
                let (together, most) = room(seed, dwarves, (wide, deep));
                println!(
                    "room {wide} by {deep}, seed {seed}: 1 dwarf {alone} ticks, {dwarves} dwarves \
                     {together} ticks, at most {most} digging at once"
                );
                assert!(
                    most >= 2,
                    "seed {seed}, {dwarves} dwarves: never two at once"
                );
                assert!(
                    together * 2 < alone,
                    "seed {seed}, {dwarves} dwarves: {together} ticks against {alone} alone"
                );
            }
        }
    }
}

/// A room drawn in the rock behind the cliff's face, one block in, before its entrance: ordered
/// whole, it waits, nothing dug, the dwarves on free time; once the entrance block in the face is
/// ordered (a click, at tick 300) and dug, the room is dug whole by the usual rules.
#[test]
fn a_room_drawn_before_its_entrance_waits_then_is_dug_whole() {
    let world = cliff_world(false);
    let room = rectangle(4, (9, 5), (12, 8));
    let entrance = Pos::new(8, 4, 7);
    for seed in [1, 42] {
        for dwarves in [1, 3] {
            let name = format!("sealed room, seed {seed}, {dwarves} dwarves");
            let out = play(Scenario {
                name: name.clone(),
                sim: Sim::with_world(seed, world.clone(), &spawns(&world, LEDGE, dwarves)),
                orders: &|sim, t| match t {
                    0 => (sim.order_area(&room, OrderKind::Dig).into_iter())
                        .map(|r| r.expect("ordered, to wait"))
                        .collect(),
                    300 => {
                        assert!(
                            (room.iter()).all(|&b| sim.world().get(b) == BlockKind::Rock),
                            "dug while sealed"
                        );
                        assert!(
                            (sim.dwarves().iter()).any(|d| d.pastime().is_some()),
                            "free time while only waiting orders are left"
                        );
                        vec![sim.order(entrance, OrderKind::Dig).expect("in reach")]
                    }
                    _ => Vec::new(),
                },
                ticks: 301,
                drain: 4000,
            });
            assert_eq!((out.given, out.completed), (17, 17), "{name}");
            assert!(out.failed.is_empty(), "{name}: {:?}", out.failed);
            assert!(
                (room.iter().chain([&entrance])).all(|&b| out.sim.world().get(b) == BlockKind::Air),
                "{name}: the room dug whole"
            );
        }
    }
}

/// A 4 by 4 room dragged into the cliff's face, cancelled whole at tick 150 while dwarves walk to
/// and dig its blocks (`Sim::cancel`, as the cancel tool's drag does), and a room behind it waiting
/// for a way in, cancelled with it. Its orders are not counted as given (they neither complete
/// nor fail); the watch checks everything else as the dwarves drop them, at once, for free time,
/// and as they take a dig given at tick 200. Nothing more of the rooms is dug after the cancel;
/// the save, made just before it, loads to a copy that cancels and goes on the same way.
#[test]
fn a_room_cancelled_while_dwarves_dig_it_is_dropped_at_once() {
    let world = cliff_world(false);
    let near = rectangle(4, (8, 5), (11, 8));
    let sealed = rectangle(4, (14, 5), (16, 8));
    let other = Pos::new(8, 4, 12);
    for seed in [1, 42] {
        for dwarves in [1, 3] {
            let name = format!("cancelled room, seed {seed}, {dwarves} dwarves");
            let dug_at_cancel = std::cell::Cell::new(None);
            let dug = |sim: &Sim| -> Vec<Pos> {
                (near.iter().chain(&sealed))
                    .filter(|&&b| sim.world().get(b) == BlockKind::Air)
                    .copied()
                    .collect()
            };
            let out = play(Scenario {
                name: name.clone(),
                sim: Sim::with_world(seed, world.clone(), &spawns(&world, LEDGE, dwarves)),
                orders: &|sim, t| match t {
                    0 => {
                        for blocks in [&near, &sealed] {
                            let given = sim.order_area(blocks, OrderKind::Dig);
                            assert!(given.iter().all(Result::is_ok), "{given:?}");
                        }
                        Vec::new()
                    }
                    150 => {
                        assert!(
                            (sim.dwarves().iter()).any(|d| d.job_target().is_some()),
                            "{name}: someone on the room at the cancel"
                        );
                        let picked = sim.orders_on(|p| near.contains(&p) || sealed.contains(&p));
                        assert_eq!(sim.cancel(&picked).len(), 16 + 12 - dug(sim).len());
                        assert!(sim.tasks().is_empty(), "{name}");
                        assert!(sim.dwarves().iter().all(|d| d.job_target().is_none()));
                        dug_at_cancel.set(Some(dug(sim)));
                        Vec::new()
                    }
                    200 => vec![sim.order(other, OrderKind::Dig).expect("in reach")],
                    _ => Vec::new(),
                },
                ticks: 301,
                drain: 2000,
            });
            let at_cancel = dug_at_cancel.take().expect("cancelled");
            assert!(!at_cancel.is_empty(), "{name}: some of it dug before");
            // Done: the blocks dug before the cancel, and the dig given after it.
            assert_eq!(
                (out.given, out.completed),
                (1, at_cancel.len() + 1),
                "{name}"
            );
            assert!(out.failed.is_empty(), "{name}: {:?}", out.failed);
            assert_eq!(dug(&out.sim), at_cancel, "{name}: nothing dug after");
            assert_eq!(out.sim.world().get(other), BlockKind::Air);
        }
    }
}

/// Only the face of the cliff is in reach. A drag from the face across the chasm orders the
/// blocks digging the rest opens up, up to the chasm's edge, and those beyond it too, which no
/// digging of the area brings in reach: they wait, their tasks kept, while the near side is dug
/// and the dwarves go on to free time.
#[test]
fn an_area_past_a_chasm_digs_the_near_side_and_the_far_side_waits() {
    let world = cliff_world(true);
    let blocks = rectangle(4, (8, 6), (16, 8));
    let sim = Sim::with_world(1, world.clone(), &spawns(&world, LEDGE, 3));
    let results = sim.clone().order_area(&blocks, OrderKind::Dig);
    for (b, r) in blocks.iter().zip(&results) {
        match b.x {
            13 | 14 => assert_eq!(*r, Err(DigError::NotSolid), "{b:?}"),
            _ => assert!(r.is_ok(), "{b:?}: {r:?}"),
        }
    }
    let far: Vec<Pos> = blocks.iter().copied().filter(|b| b.x > 14).collect();
    for seed in [1, 42] {
        for dwarves in [1, 3] {
            let name = format!("past the chasm, seed {seed}, {dwarves} dwarves");
            let out = play(Scenario {
                name: name.clone(),
                sim: Sim::with_world(seed, world.clone(), &spawns(&world, LEDGE, dwarves)),
                orders: &|sim, t| match t {
                    0 => (sim.order_area(&blocks, OrderKind::Dig).into_iter())
                        .filter_map(Result::ok)
                        .collect(),
                    _ => Vec::new(),
                },
                ticks: 1600,
                drain: 0,
            });
            assert_eq!((out.given, out.completed), (21, 15), "{name}");
            assert!(out.failed.is_empty(), "{name}: {:?}", out.failed);
            for b in &blocks {
                let dug = out.sim.world().get(*b) == BlockKind::Air;
                assert_eq!(dug, b.x <= 14, "{name}: {b:?}");
            }
            let waiting: Vec<Pos> = out.sim.tasks().iter().map(|t| t.target).collect();
            assert_eq!(waiting, far, "{name}");
        }
    }
}

/// The unknown is rock to an area as to a click: a room drawn over a hidden pocket of air is
/// ordered as over plain rock (the same answer, nothing revealed); digging finds it as a cavern,
/// and the orders on its open blocks fail ("nothing to dig there"), the rest are dug.
#[test]
fn an_area_over_hidden_space_tells_nothing_until_dug() {
    let plain = cliff_world(false);
    let mut hollow = plain.clone();
    for z in 6..=7 {
        hollow.set(Pos::new(10, 4, z), BlockKind::Air);
    }
    let blocks = rectangle(4, (8, 5), (11, 9));
    let answer = |world: &World| {
        let mut sim = Sim::with_world(1, world.clone(), &spawns(world, LEDGE, 3));
        let known = sim.known().clone();
        let results = sim.order_area(&blocks, OrderKind::Dig);
        assert_eq!(*sim.known(), known, "ordering revealed something");
        results
    };
    let results = answer(&hollow);
    assert!(results.iter().all(Result::is_ok));
    assert_eq!(results, answer(&plain));
    for (seed, dwarves) in [(1, 1), (42, 3)] {
        let sim = Sim::with_world(seed, hollow.clone(), &spawns(&hollow, LEDGE, dwarves));
        let out = play(Scenario {
            name: format!("hidden pocket, seed {seed}, {dwarves} dwarves"),
            sim,
            orders: &|sim, t| match t {
                0 => (sim.order_area(&blocks, OrderKind::Dig).into_iter())
                    .filter_map(Result::ok)
                    .collect(),
                _ => Vec::new(),
            },
            ticks: 200,
            drain: 4000,
        });
        assert_eq!(out.given, blocks.len());
        assert_eq!(out.failed.len(), 2, "{:?}", out.failed);
        assert!((out.failed.values()).all(|&r| r == DigError::NotSolid));
        assert_eq!(out.completed, blocks.len() - 2);
        assert!(
            blocks
                .iter()
                .all(|&b| out.sim.world().get(b) == BlockKind::Air)
        );
    }
}

/// Dig down on an area: a 3 by 3 and a 5 by 4 hole one block deep in a flat rock floor. Its
/// middle blocks are in reach from on top of the others when ordered, and dug from inside the
/// hole once those are gone.
#[test]
fn a_dig_down_area_is_dug_whole() {
    let world = rock_world(Pos::new(16, 8, 16), 4);
    for (wide, deep) in [(3, 3), (5, 4)] {
        let blocks = rectangle(4, (6, 5), (6 + deep - 1, 5 + wide - 1));
        for (seed, dwarves) in [(1, 1), (42, 3), (1, 4)] {
            let (_, ordered, ..) = dig_area(
                &format!("dig down {wide} by {deep}"),
                (seed, dwarves),
                (&world, Pos::new(3, 5, 7)),
                (&blocks, OrderKind::DigDown),
                200,
            );
            assert_eq!(ordered, blocks);
        }
    }
}

/// Idle dwarves and a room: 5 dwarves, a 6 by 6 room dragged in the cliff behind a corridor 3
/// blocks long and one wide (two drags at once), a stockpile on the ledge or none. Every tick,
/// under `Watch` (whose work-first rule fails the game if a free task a free dwarf could reach
/// waits `WORK_FIRST` ticks), it counts the dwarves digging, on their way to a task, hauling and
/// idle, the faces (tasks some dwarf has a spot to work from, `who_could_do`) and the free tasks
/// a free dwarf could reach. Prints the means and gives the longest stretch of ticks with an
/// idle dwarf while such a free task waited.
fn room_behind_a_corridor(seed: u64, stockpile: bool) -> u64 {
    let world = cliff_world(false);
    let corridor = rectangle(4, (8, 7), (10, 7));
    let room = rectangle(4, (11, 5), (16, 10));
    let mut sim = Sim::with_world(seed, world.clone(), &spawns(&world, LEDGE, 5));
    if stockpile {
        sim.designate_stockpile(Pos::new(1, 4, 11), Pos::new(4, 4, 13))
            .unwrap();
    }
    let given: Vec<OrderId> = (sim.order_area(&corridor, OrderKind::Dig).into_iter())
        .chain(sim.order_area(&room, OrderKind::Dig))
        .map(|r| r.expect("the whole room is ordered"))
        .collect();
    assert_eq!(given.len(), 39);
    let name = format!("room behind a corridor, seed {seed}, stockpile {stockpile}");
    let mut watch = Watch::new(name.clone(), &sim);
    watch.given.extend(given);
    // Dwarf-ticks while tasks remain: digging, on the way to a task, hauling, idle; faces.
    let mut counts = [0u64; 5];
    let mut digging_hist = [0u64; 6];
    let (mut ticks, mut idle_beside_a_face, mut longest, mut run) = (0u64, 0u64, 0u64, 0u64);
    loop {
        assert!(ticks < 6000, "{name}: the room not dug in 6000 ticks");
        let report = sim.tick();
        watch.tick(&sim, &report);
        ticks += 1;
        if sim.tasks().is_empty() {
            break;
        }
        let mut c = [0u64; 5];
        for d in sim.dwarves() {
            let k = match (d.activity(), work_of(d)) {
                (Activity::Digging, _) => 0,
                (_, Some(Work::Task(_))) => 1,
                (_, Some(Work::Haul | Work::Berries)) => 2,
                (_, None | Some(Work::Need)) => 3,
            };
            c[k] += 1;
        }
        c[4] = (sim.tasks().iter())
            .filter(|t| who_could_do(&sim, t, false).is_some())
            .count() as u64;
        digging_hist[c[0] as usize] += 1;
        let free_face = (sim.tasks().iter())
            .filter(|t| sim.reserved_by(t.id).is_none())
            .any(|t| who_could_do(&sim, t, true).is_some());
        if c[3] > 0 && free_face {
            idle_beside_a_face += c[3];
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
        for k in 0..5 {
            counts[k] += c[k];
        }
    }
    // The stones still loose are hauled before the end checks.
    for _ in 0..4000 {
        if !hauling(&sim) && item_to_haul(&sim).is_none() {
            break;
        }
        let report = sim.tick();
        watch.tick(&sim, &report);
    }
    watch.end(&sim);
    let mean = |k: usize| counts[k] as f64 / ticks as f64;
    println!(
        "{name}: dug in {ticks} ticks; mean faces {:.2}, dwarves digging {:.2}, on the way to a \
         task {:.2}, hauling {:.2}, idle {:.2}; ticks with 0..5 digging {digging_hist:?}; idle \
         dwarf-ticks while a free task was in reach {idle_beside_a_face}, longest stretch \
         {longest} ticks",
        mean(4),
        mean(0),
        mean(1),
        mean(2),
        mean(3),
    );
    longest
}

/// Dwarves left idle in a room order wait for a face: never more than a move's end
/// (`WORK_FIRST`, a free-time walk ends its move before he takes a task) while a free task is in
/// reach. Run with `--nocapture` for the numbers.
#[test]
fn idle_dwarves_wait_for_a_face_not_while_one_is_free() {
    for seed in [7, 42] {
        for stockpile in [true, false] {
            let longest = room_behind_a_corridor(seed, stockpile);
            assert!(
                longest <= WORK_FIRST,
                "seed {seed}: idle beside a free face"
            );
        }
    }
}

#[test]
fn several_dwarves_dig_an_ordered_area_at_once() {
    for seed in [1, 42] {
        let (alone, _) = area(seed, 1);
        for dwarves in [3, 4] {
            let (together, most) = area(seed, dwarves);
            println!(
                "seed {seed}: 1 dwarf {alone} ticks, {dwarves} dwarves {together} ticks, \
                 at most {most} digging at once"
            );
            assert!(
                most >= 2,
                "seed {seed}, {dwarves} dwarves: never two digging at once"
            );
            assert!(
                together * 2 < alone,
                "seed {seed}, {dwarves} dwarves: {together} ticks against {alone} alone"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Felling.

/// Trees on a flat rock floor (`rock_world`, 16 by 16, floor at y = 4: dwarves and trees stand at
/// y = 5, their tops at 7 or 8 under the sky at 11), at `cells` (x, z).
fn grove(cells: &[(i32, i32)]) -> World {
    let mut w = rock_world(Pos::new(16, 12, 16), 4);
    for &(x, z) in cells {
        w.add_object(ObjectKind::Tree, Pos::new(x, 5, z));
    }
    w
}

/// Six trees, none next to another (as generated worlds place them).
const TREES: [(i32, i32); 6] = [(6, 4), (9, 4), (12, 4), (6, 9), (9, 9), (12, 9)];
/// Where the dwarves start in the grove, west of the trees.
const MEADOW: Pos = Pos::new(3, 5, 7);

fn tree_cell((x, z): (i32, i32)) -> Pos {
    Pos::new(x, 5, z)
}

/// Fell orders on each of `trees`, one at a time as clicks give them.
fn fell(sim: &mut Sim, trees: &[(i32, i32)]) -> Vec<OrderId> {
    (trees.iter())
        .map(|&t| {
            sim.order(tree_cell(t), OrderKind::Fell)
                .expect("a tree in reach")
        })
        .collect()
}

/// A tree ordered felled: a dwarf walks to it, chops it in `FELL_HITS` hits `DIG_HIT_TICKS`
/// apart (as long as a rock block), and it is gone: its cell is ground to stand on, with
/// `LOGS_PER_TREE` logs lying in it. What he says he does, on the way and chopping.
#[test]
fn a_tree_ordered_is_felled_into_logs_on_its_cell() {
    let tree = tree_cell(TREES[1]);
    let world = grove(&TREES);
    let mut sim = Sim::with_world(1, world.clone(), &spawns(&world, MEADOW, 1));
    sim.set_free_time(false);
    let top = tree.y + tree_height(tree) - 1;
    let trunk = |sim: &Sim| {
        (tree.y..=top)
            .filter(|&y| sim.world().trunk_at(Pos::new(tree.x, y, tree.z)) == Some(tree))
            .count() as i32
    };
    assert_eq!(
        trunk(&sim),
        tree_height(tree),
        "its trunk, from its base to its top"
    );
    assert_eq!(
        sim.world().crown(tree).count(),
        16,
        "a whole crown over open ground"
    );
    let order = sim.order(tree, OrderKind::Fell).unwrap();
    let mut hits = Vec::new();
    let mut said = BTreeSet::new();
    let mut felled = Vec::new();
    while sim.tasks().iter().any(|t| t.id == order) {
        assert!(sim.tick_count() < 400, "never felled");
        let report = sim.tick();
        felled.extend(report.felled);
        for e in report.events {
            if let Event::DigHit {
                hit, hits_needed, ..
            } = e
            {
                hits.push((sim.tick_count(), hit, hits_needed));
            }
        }
        let why = sim.dwarves()[0].why();
        if matches!(why, Why::Task { .. }) {
            said.insert(sim.why_text(why).split(" (").next().unwrap().to_owned());
        }
    }
    assert_eq!(felled, vec![tree]);
    assert_eq!(hits.len() as u32, FELL_HITS, "{hits:?}");
    assert!(hits.iter().all(|&(_, _, n)| n == FELL_HITS));
    assert!(
        hits.windows(2)
            .all(|w| w[1].0 - w[0].0 == DIG_HIT_TICKS as u64)
    );
    assert_eq!(
        said,
        BTreeSet::from([
            "going to fell a tree".to_owned(),
            "felling a tree".to_owned()
        ])
    );
    assert!(sim.world().object_at(tree).is_none(), "the tree is gone");
    assert_eq!(trunk(&sim), 0, "its trunk off every level at once");
    assert_eq!(sim.world().crown(tree).count(), 0, "its crown with it");
    assert!(sim.world().is_standable(tree), "its cell is ground now");
    assert_eq!(sim.world().objects().len(), TREES.len() - 1);
    assert_eq!(
        sim.loose_items().collect::<Vec<_>>(),
        vec![(tree, ItemKind::Log, 3)],
        "three logs, one stack's room (`STACK_MAX`)"
    );
    // The same under `Watch`, with more dwarves on free time around, saved and loaded halfway.
    for (seed, dwarves) in [(1, 1), (42, 3), (7, 12)] {
        let out = play(Scenario {
            name: format!("one tree, seed {seed}, {dwarves} dwarves"),
            sim: Sim::with_world(seed, world.clone(), &spawns(&world, MEADOW, dwarves)),
            orders: &|sim, t| {
                if t == 0 {
                    fell(sim, &[TREES[1]])
                } else {
                    Vec::new()
                }
            },
            ticks: 60,
            drain: 2000,
        });
        assert_eq!((out.given, out.completed), (1, 1));
        let logs: Vec<_> = out.sim.loose_items().collect();
        assert_eq!(logs, vec![(tree, ItemKind::Log, LOGS_PER_TREE)]);
    }
}

/// A tree no dwarf can reach is ordered to wait, as an unreachable dig is; a cell with no tree
/// (bare ground, a boulder, the block under a tree) has nothing to fell; a tree ordered already
/// is refused again; the block under a standing tree cannot be dug.
#[test]
fn a_tree_no_dwarf_can_reach_waits() {
    let mut world = cliff_world(false);
    let on_top = Pos::new(12, 8, 7); // on the cliff's top, four levels over the ledge
    let on_ledge = Pos::new(4, 4, 3);
    let boulder = Pos::new(4, 4, 11);
    world.add_object(ObjectKind::Tree, on_top);
    world.add_object(ObjectKind::Tree, on_ledge);
    world.add_object(ObjectKind::Boulder, boulder);
    let mut sim = Sim::with_world(1, world.clone(), &spawns(&world, LEDGE, 2));
    assert!(sim.known().contains(on_top), "the cliff's top is in sight");
    assert_eq!(
        sim.check_order(on_top, OrderKind::Fell),
        Err(DigError::Unreachable)
    );
    // In an area as for a click, the one on top is ordered, to wait: digging nothing brings it
    // in reach.
    let area = sim.clone().order_area(&[on_top, boulder], OrderKind::Fell);
    assert!(
        area[0].is_ok() && area[1] == Err(DigError::NoTree),
        "{area:?}"
    );
    assert_eq!(sim.order(boulder, OrderKind::Fell), Err(DigError::NoTree));
    assert_eq!(
        sim.order(Pos::new(5, 4, 7), OrderKind::Fell),
        Err(DigError::NoTree)
    );
    assert_eq!(
        sim.order(on_ledge.down(), OrderKind::Fell),
        Err(DigError::NoTree)
    );
    assert_eq!(
        sim.order(on_ledge.down(), OrderKind::Dig),
        Err(DigError::UnderTree)
    );
    assert_eq!(
        DigError::UnderTree.to_string(),
        "a tree stands on it: fell the tree first"
    );
    assert_eq!(
        sim.order(Pos::new(4, 40, 3), OrderKind::Fell),
        Err(DigError::OutOfBounds)
    );
    assert!(sim.tasks().is_empty());
    sim.order(on_ledge, OrderKind::Fell).unwrap();
    assert_eq!(
        sim.order(on_ledge, OrderKind::Fell),
        Err(DigError::AlreadyOrdered)
    );
    let top = sim.order(on_top, OrderKind::Fell).unwrap();
    let reaches = sim.reaches();
    assert!(sim.waits_for_way_in(on_top, &reaches));
    assert!(!sim.waits_for_way_in(on_ledge, &reaches));
    // The tree on the ledge is felled; the one on top waits, its task kept.
    for _ in 0..400 {
        sim.tick();
    }
    assert!(sim.world().object_at(on_ledge).is_none(), "felled");
    assert_eq!(
        sim.tasks().iter().map(|t| t.id).collect::<Vec<_>>(),
        vec![top]
    );
    assert!(sim.world().object_at(on_top).is_some());
}

/// A tree of height `h` in a grove of one, east of `MEADOW` on its row: its cell.
fn tree_of_height(h: i32) -> Pos {
    (7..12)
        .map(|x| Pos::new(x, 5, MEADOW.z))
        .find(|&p| tree_height(p) == h)
        .expect("both heights among 5 cells")
}

/// A dwarf walks round a trunk, never through it, whatever its height; under its crown he walks
/// and stands as anywhere: the cells around the trunk are ground as before, and so is a raised
/// floor in a crown cell (a step up beside a short tree, its lower crown level at the dwarf's
/// height). `Watch` holds it for every walk: no dwarf in a trunk cell.
#[test]
fn a_dwarf_walks_round_a_trunk_and_under_its_crown() {
    for h in TREE_HEIGHTS {
        let tree = tree_of_height(h);
        let mut world = grove(&[(tree.x, tree.z)]);
        let step = Pos::new(tree.x + 1, 5, tree.z + 1);
        world.set(step, BlockKind::Rock);
        let (from, to) = (
            Pos::new(tree.x - 3, 5, tree.z),
            Pos::new(tree.x + 3, 5, tree.z),
        );
        let path = terrier_sim::path::find_path(&world, from, &[to]).expect("a way round");
        assert!(
            path.iter().all(|&p| world.trunk_at(p).is_none()),
            "h {h}: {path:?}"
        );
        assert_eq!(path.len(), 6 + 2, "h {h}: one step aside and back");
        for (dx, dz) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1)] {
            assert!(
                world.is_standable(tree.offset(dx, 0, dz)),
                "h {h}: under the crown"
            );
        }
        let terrace = step.up();
        assert!(world.is_standable(terrace));
        assert_eq!(
            world.crown(tree).any(|c| c == terrace),
            h == 3,
            "h {h}: a short tree's crown fills the raised floor's cell"
        );
        // A block to dig on the far side: the dwarves walk round the trunk to it, then wander.
        let far = Pos::new(to.x + 1, 5, to.z);
        world.set(far, BlockKind::Rock);
        let out = play(Scenario {
            name: format!("round a trunk {h} tall"),
            sim: Sim::with_world(7, world.clone(), &spawns(&world, from, 3)),
            orders: &|sim, t| {
                if t == 0 {
                    vec![sim.order(far, OrderKind::Dig).expect("in reach")]
                } else {
                    Vec::new()
                }
            },
            ticks: 600,
            drain: 600,
        });
        assert_eq!(out.completed, 1);
        assert!(out.sim.dwarves().iter().all(|d| d.pos != tree));
    }
}

/// Beside a tree. A stockpile dragged over it skips the tree's cell ("a tree or boulder stands
/// there") and takes the ground around it, under the crown. The block under the tree is refused,
/// "fell the tree first": the tree stands on it, and digging it would leave the tree on nothing.
/// A block beside the trunk, on any level, is dug as any other: the tree stands on its own
/// block only, and its crown, which blocks nothing, takes the cell dug out (as the map shows).
#[test]
fn beside_a_tree_a_stockpile_skips_it_and_digs_go_on_but_under_it() {
    let tree = tree_of_height(3);
    let mut world = grove(&[(tree.x, tree.z)]);
    let wall = Pos::new(tree.x + 1, 6, tree.z); // beside the trunk, on its crown's lower level
    for y in 5..=7 {
        world.set(Pos::new(wall.x, y, wall.z), BlockKind::Rock);
    }
    let mut sim = Sim::with_world(1, world.clone(), &spawns(&world, MEADOW, 1));
    sim.set_free_time(false);
    assert_eq!(sim.check_stockpile(tree), Err(StockpileError::Object));
    let corner = |d: i32| Pos::new(tree.x + d, 5, tree.z + d);
    assert_eq!(
        sim.designate_stockpile(corner(-1), corner(1)),
        Ok(7),
        "9, less the tree and the wall"
    );
    assert!(sim.stockpile().all(|(c, _)| c != tree));
    assert_eq!(
        sim.order(tree.down(), OrderKind::Dig),
        Err(DigError::UnderTree)
    );
    assert_eq!(
        sim.order(tree.down(), OrderKind::DigDown),
        Err(DigError::UnderTree)
    );
    assert!(!sim.world().crown(tree).any(|c| c == wall));
    sim.order(wall, OrderKind::Dig)
        .expect("a block beside the trunk");
    while !sim.tasks().is_empty() {
        assert!(sim.tick_count() < 600, "not dug");
        sim.tick();
    }
    assert!(sim.world().is_air(wall));
    assert!(
        sim.world().crown(tree).any(|c| c == wall),
        "the crown takes the cell"
    );
    assert!(sim.world().object_at(tree).is_some(), "the tree stands");
}

/// An area order over the grove and a boulder takes the trees and nothing else; several dwarves
/// fell them at once, each his own tree, sooner than one alone.
#[test]
fn an_area_order_takes_only_trees_and_several_dwarves_fell_them_at_once() {
    let mut world = grove(&TREES);
    world.add_object(ObjectKind::Boulder, Pos::new(3, 5, 12));
    let cells = rectangle(5, (2, 2), (13, 12));
    let sim = Sim::with_world(1, world.clone(), &spawns(&world, MEADOW, 3));
    for (c, r) in cells
        .iter()
        .zip(sim.clone().order_area(&cells, OrderKind::Fell))
    {
        if TREES.contains(&(c.x, c.z)) {
            assert!(r.is_ok(), "{c:?}: {r:?}");
        } else {
            assert_eq!(r, Err(DigError::NoTree), "{c:?}");
        }
    }
    for seed in [1, 42] {
        let grove_area = |dwarves| {
            let (out, ordered, done_at, most) = dig_area(
                "grove",
                (seed, dwarves),
                (&world, MEADOW),
                (&cells, OrderKind::Fell),
                600,
            );
            let trees: Vec<Pos> = TREES.iter().map(|&t| tree_cell(t)).collect();
            assert_eq!(ordered, trees);
            let left: Vec<ObjectKind> = out.sim.world().objects().iter().map(|o| o.kind).collect();
            assert_eq!(left, vec![ObjectKind::Boulder], "every tree felled");
            let logs: u32 = (out.sim.loose_items())
                .map(|(p, k, n)| {
                    assert!(k == ItemKind::Log && trees.contains(&p), "{p:?} {k:?}");
                    n
                })
                .sum();
            assert_eq!(logs, LOGS_PER_TREE * trees.len() as u32);
            (done_at, most)
        };
        let (alone, _) = grove_area(1);
        for dwarves in [3, 4] {
            let (together, most) = grove_area(dwarves);
            println!(
                "grove, seed {seed}: 1 dwarf {alone} ticks, {dwarves} dwarves {together} ticks, \
                 at most {most} felling at once"
            );
            assert!(
                most >= 2,
                "seed {seed}, {dwarves} dwarves: never two at once"
            );
            assert!(
                together * 2 < alone,
                "seed {seed}, {dwarves} dwarves: {together} ticks against {alone} alone"
            );
        }
    }
}

/// Dig orders and fell orders are one class: the same task list, priority, then the nearest,
/// then the oldest. A tree nearer than a block to dig goes first though ordered later, and the
/// other way round; at the same distance the older order goes first.
#[test]
fn dig_and_fell_orders_are_taken_nearest_first_whatever_their_kind() {
    let started = |near_tree: bool, tree_first: bool| {
        let (tree, pillar) = if near_tree {
            ((5, 7), Pos::new(3, 5, 12))
        } else {
            ((12, 7), Pos::new(3, 5, 9))
        };
        let mut world = grove(&[tree]);
        world.set(pillar, BlockKind::Rock);
        let mut sim = Sim::with_world(1, world.clone(), &[MEADOW]);
        let (t, d) = if tree_first {
            let t = sim.order(tree_cell(tree), OrderKind::Fell).unwrap();
            (t, sim.order(pillar, OrderKind::Dig).unwrap())
        } else {
            let d = sim.order(pillar, OrderKind::Dig).unwrap();
            (sim.order(tree_cell(tree), OrderKind::Fell).unwrap(), d)
        };
        let mut order = Vec::new();
        while !sim.tasks().is_empty() {
            assert!(sim.tick_count() < 1000);
            for e in sim.tick().events {
                if let Event::OrderStarted { order: o, .. } = e {
                    order.push(if o == t { "fell" } else { "dig" });
                }
            }
        }
        let _ = d;
        order
    };
    assert_eq!(
        started(true, false),
        ["fell", "dig"],
        "the nearer tree first"
    );
    assert_eq!(
        started(false, true),
        ["dig", "fell"],
        "the nearer block first"
    );
    // A tree and a block both 2 blocks away: the older order first.
    for tree_first in [true, false] {
        let mut world = grove(&[(5, 7)]);
        world.set(Pos::new(3, 5, 9), BlockKind::Rock);
        let mut sim = Sim::with_world(1, world, &[MEADOW]);
        let fell_order = |sim: &mut Sim| sim.order(Pos::new(5, 5, 7), OrderKind::Fell).unwrap();
        let dig_order = |sim: &mut Sim| sim.order(Pos::new(3, 5, 9), OrderKind::Dig).unwrap();
        let first = if tree_first {
            let f = fell_order(&mut sim);
            dig_order(&mut sim);
            f
        } else {
            let d = dig_order(&mut sim);
            fell_order(&mut sim);
            d
        };
        let took = (sim.tick().events.into_iter())
            .find_map(|e| match e {
                Event::OrderStarted { order, .. } => Some(order),
                _ => None,
            })
            .expect("a task taken");
        assert_eq!(took, first, "tree first: {tree_first}");
    }
}

/// One dwarf, a stockpile, trees to fell and blocks to dig, all ordered at once: he hauls no log
/// while an order is left (orders come first, as for stones), then hauls every item.
#[test]
fn hauling_waits_while_orders_remain() {
    let mut world = grove(&TREES[..3]);
    for x in [5, 7] {
        world.set(Pos::new(x, 5, 12), BlockKind::Rock);
    }
    for seed in [1, 42] {
        let out = play(Scenario {
            name: format!("orders before hauling, seed {seed}"),
            sim: Sim::with_world(seed, world.clone(), &[MEADOW]),
            orders: &|sim, t| {
                if t == 0 {
                    sim.designate_stockpile(Pos::new(1, 5, 1), Pos::new(2, 5, 4))
                        .unwrap();
                    let mut given = fell(sim, &TREES[..3]);
                    for x in [5, 7] {
                        given.push(sim.order(Pos::new(x, 5, 12), OrderKind::Dig).unwrap());
                    }
                    return given;
                }
                assert!(
                    !(hauling(sim) && !sim.tasks().is_empty()),
                    "tick {t}: hauling while orders are left"
                );
                Vec::new()
            },
            ticks: 1500,
            drain: 4000,
        });
        assert_eq!(out.completed, 5);
        assert!(out.sim.loose_items().next().is_none(), "everything hauled");
    }
}

/// Stones and logs to one stockpile: every stack holds one kind, so a zone with both ends up
/// with each kind in its own cells. Room enough (8 cells for 2 stones and 9 logs): all stacked,
/// the logs in two cells, the stones in one. One cell short of that (2 cells): each cell takes
/// one kind, the rest stays loose (`Watch::end`: none left with room for its kind).
#[test]
fn logs_are_hauled_and_stack_apart_from_stones() {
    let mut world = grove(&TREES[..3]);
    for x in [5, 7] {
        world.set(Pos::new(x, 5, 12), BlockKind::Rock);
    }
    for (cells, b) in [(8, Pos::new(2, 5, 4)), (2, Pos::new(1, 5, 2))] {
        for (seed, dwarves) in [(1, 1), (42, 3), (7, 12)] {
            let out = play(Scenario {
                name: format!("stones and logs, {cells} cells, seed {seed}, {dwarves} dwarves"),
                sim: Sim::with_world(seed, world.clone(), &spawns(&world, MEADOW, dwarves)),
                orders: &|sim, t| {
                    if t > 0 {
                        return Vec::new();
                    }
                    assert_eq!(sim.designate_stockpile(Pos::new(1, 5, 1), b), Ok(cells));
                    let mut given = fell(sim, &TREES[..3]);
                    for x in [5, 7] {
                        given.push(sim.order(Pos::new(x, 5, 12), OrderKind::Dig).unwrap());
                    }
                    given
                },
                ticks: 400,
                drain: 6000,
            });
            let sim = &out.sim;
            let name = format!("{cells} cells, seed {seed}, {dwarves} dwarves");
            assert_eq!(out.completed, 5, "{name}");
            let stacks: Vec<(ItemKind, u32)> = sim.stockpile().filter_map(|(_, s)| s).collect();
            let count = |kind| -> (u32, usize) {
                let of: Vec<u32> = (stacks.iter())
                    .filter(|s| s.0 == kind)
                    .map(|s| s.1)
                    .collect();
                (of.iter().sum(), of.len())
            };
            let loose = |kind| -> u32 {
                (sim.loose_items())
                    .filter(|i| i.1 == kind)
                    .map(|i| i.2)
                    .sum()
            };
            let (stones, logs) = (count(ItemKind::Stone), count(ItemKind::Log));
            if cells == 8 {
                assert_eq!((stones, logs), ((2, 1), (9, 2)), "{name}");
                assert!(sim.loose_items().next().is_none(), "{name}");
            } else {
                assert_eq!(stones.1 + logs.1, 2, "{name}: both cells used");
                let total = stones.0 + logs.0 + loose(ItemKind::Stone) + loose(ItemKind::Log);
                assert_eq!(total, 11, "{name}");
            }
        }
    }
}

/// A game saved while a dwarf chops a tree (after its second hit), and again while one carries a
/// log, then loaded: each copy goes on exactly as the game itself, to the same end.
#[test]
fn a_game_saved_mid_fell_or_mid_carry_goes_on_the_same() {
    let world = grove(&TREES[..2]);
    for (seed, dwarves) in [(1, 1), (42, 3)] {
        let mut sim = Sim::with_world(seed, world.clone(), &spawns(&world, MEADOW, dwarves));
        sim.designate_stockpile(Pos::new(1, 5, 1), Pos::new(2, 5, 2))
            .unwrap();
        fell(&mut sim, &TREES[..2]);
        let (mut mid_fell, mut mid_carry) = (false, false);
        let mut copies: Vec<Sim> = Vec::new();
        let mut last_hit = 0;
        for _ in 0..3000 {
            let carrying = (sim.dwarves().iter()).any(|d| d.carrying() == Some(ItemKind::Log));
            if (last_hit == 2 && !mid_fell) || (carrying && !mid_carry) {
                mid_fell |= last_hit == 2;
                mid_carry |= carrying;
                let loaded = Sim::load_json(&sim.save_json()).expect("loads");
                assert_eq!(loaded, sim);
                copies.push(loaded);
            }
            let report = sim.tick();
            for copy in &mut copies {
                assert_eq!(copy.tick(), report, "tick {}", sim.tick_count());
            }
            last_hit = (report.events.iter())
                .find_map(|e| match e {
                    Event::DigHit { hit, .. } => Some(*hit),
                    _ => None,
                })
                .unwrap_or(0);
            if sim.tasks().is_empty() && !hauling(&sim) && sim.loose_items().next().is_none() {
                break;
            }
        }
        assert!(
            mid_fell && mid_carry,
            "seed {seed}: saved mid-fell {mid_fell}, mid-carry {mid_carry}"
        );
        assert!(sim.loose_items().next().is_none(), "every log stacked");
        assert!(
            copies
                .iter()
                .all(|c| *c == sim && c.save_json() == sim.save_json())
        );
    }
}

/// On the generated world: the trees nearest the first dwarf ordered felled (up to `trees`), a
/// stockpile of 12 cells beside him and a few dig orders of every kind near him, all at once.
/// Every tree ordered is felled and its logs hauled with the stones (`Watch` and `Watch::end`).
fn forest(seed: u64, dwarves: usize, trees: usize) -> Outcome {
    let out = play(Scenario {
        name: format!("forest, seed {seed}, {dwarves} dwarves"),
        sim: Sim::with_dwarves(seed, dwarves, true),
        orders: &|sim, t| {
            if t > 0 {
                return Vec::new();
            }
            let at = sim.dwarves()[0].pos;
            stockpile_near(sim, at, 12);
            let mut near: Vec<Pos> = (sim.world().objects().iter())
                .filter(|o| o.kind == ObjectKind::Tree)
                .map(|o| o.pos)
                .collect();
            near.sort_by_key(|p| ((p.x - at.x).abs() + (p.z - at.z).abs(), *p));
            let mut given: Vec<OrderId> = (near.into_iter())
                .filter_map(|p| sim.order(p, OrderKind::Fell).ok())
                .take(trees)
                .collect();
            given.extend(orders_near(sim, at, 6, &KINDS));
            given
        },
        ticks: 600,
        drain: 8000,
    });
    let felled = (out.sim.world().objects().iter()).filter(|o| o.kind == ObjectKind::Tree);
    let before = (Sim::with_dwarves(seed, 1, true).world().objects().iter())
        .filter(|o| o.kind == ObjectKind::Tree)
        .count();
    assert!(
        before - felled.count() >= trees.min(4),
        "seed {seed}, {dwarves} dwarves: too few trees felled"
    );
    out
}

#[test]
fn trees_on_the_generated_world_are_felled_and_hauled() {
    each(&[7, 42], &[1, 3, 12, 50], |s, n| {
        forest(s, n, (n + 4).min(12))
    });
}

#[test]
#[ignore = "long: more seeds, more trees"]
fn trees_on_the_generated_world_are_felled_and_hauled_long() {
    each(&[1, 2, 3, 5, 7, 42, 99], &[1, 3, 12, 50], |s, n| {
        forest(s, n, (2 * n + 6).min(40))
    });
}

/// The hand-built scenarios over more seeds (names and free-time draws change with the seed).
#[test]
#[ignore = "long: more seeds"]
fn hand_built_scenarios_over_more_seeds() {
    let seeds: Vec<u64> = (3..=12).collect();
    each(&seeds, &[2, 6, 12], corridor);
    each(&seeds, &[1, 3, 12], staircase);
    each(&seeds, &[1, 3, 12], cavern);
    each(&seeds, &[1, 3, 6, 12], undermined);
    let room = rectangle(4, (8, 5), (11, 9));
    each(&seeds, &[1, 4, 12], |seed, dwarves| {
        let world = cliff_world(false);
        let at = (&world, LEDGE);
        dig_area("room", (seed, dwarves), at, (&room, OrderKind::Dig), 200).0
    });
}

/// A dwarf alone, through each kind of scenario.
#[test]
fn a_dwarf_alone() {
    free_time_only(3, 1, 1200);
    burst(3, 1, 12);
    orders_over_time(3, 1, 900, 100);
    staircase(3, 1);
    cavern(3, 1);
    undermined(3, 1);
}

#[test]
fn the_level_as_text_uses_the_maps_signs() {
    let mut sim = Sim::with_world(
        1,
        corridor_world(),
        &[Pos::new(3, 3, 5), Pos::new(20, 3, 5)],
    );
    sim.order(Pos::new(4, 3, 1), OrderKind::Dig).unwrap();
    let text = level_text(&sim, 3, (0, 0), (8, 6));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "level 3, tick 0");
    assert_eq!(lines[1], "     0        ");
    // (8, 3, 1) is unknown: no open cell is next to it.
    assert_eq!(lines[3], "   1 ####x### ");
    assert_eq!(lines[7], "   5 #..a.....");
    assert_eq!(lines[8], "   6 #......##");
}
