//! Items: what digging and felling leave on the ground. Every rock block a dwarf finishes with
//! the pickaxe (dug out, or carved into a ramp) leaves one stone on the cell he dug it from, the
//! cell he stands on (`Sim::change_block`): a cell he walked to, so one a dwarf can walk to again.
//! Dirt and grass leave nothing. A felled tree leaves `LOGS_PER_TREE` logs in its own cell
//! (`Sim::fell_tree`), ground a dwarf can stand on once the tree is gone. Every rule below holds
//! for every kind alike.
//!
//! Loose items lie in cells (any number, of any kind, on one cell) and block nothing: not a walk,
//! not a dig, not a free-time choice. A cell holds items when it is ground: open air on a cube,
//! or a ramp (`holds_items`). When the ground under items goes (the block under their cell dug
//! out, or carved into a ramp), they fall straight down to the first cell that holds them
//! (`rest_cell`): never lost, never doubled, never inside a block or floating. They only ever lie
//! in cells the colony knows: they appear at a dwarf's feet, and fall through space the dig that
//! moved them has just revealed (a cavern under it is found whole, its floor included).
//!
//! The stockpile is a set of cells the player lays out, each holding one stack: up to
//! `STACK_MAX` items of one kind. A stockpile cell is known flat floor: open air on a known cube,
//! no ramp, no tree or boulder (`Sim::check_stockpile`). Laying one out takes the valid cells of
//! a rectangle on one level and skips the others. Loose items on a cell that joins it stay loose
//! (dwarves haul them like any other). A cell leaves it when the player takes it out, or when its
//! floor is dug or carved (a dig order may target it): its stack is then loose items in the cell,
//! and falls by the rule above.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::Sim;
use crate::path::moves;
use crate::world::{BlockKind, Dir, Pos, World};

/// Something a dwarf can pick up: a stone (from rock), a log (from a felled tree) or a ration
/// of food (the starting stock, `needs`, and what the bushes give, `berries`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ItemKind {
    Stone,
    Log,
    Ration,
}

impl ItemKind {
    pub const ALL: [ItemKind; 3] = [ItemKind::Stone, ItemKind::Log, ItemKind::Ration];

    /// What finishing a block of `kind` with the pickaxe leaves: a stone for rock, nothing for
    /// dirt or grass.
    pub fn from_dug(kind: BlockKind) -> Option<ItemKind> {
        match kind {
            BlockKind::Rock => Some(ItemKind::Stone),
            BlockKind::Air | BlockKind::Grass | BlockKind::Dirt => None,
        }
    }

    /// Its name in the HUD's words: "stone", "log", "ration".
    pub fn name(self) -> &'static str {
        match self {
            ItemKind::Stone => "stone",
            ItemKind::Log => "log",
            ItemKind::Ration => "ration",
        }
    }
}

/// Most items a stockpile cell holds, all of one kind.
pub const STACK_MAX: u32 = 5;

/// A stockpile cell's stack: its kind and how many, 1 to `STACK_MAX`; `None` when it is empty.
pub type Stack = Option<(ItemKind, u32)>;

/// The colony's items. Saved last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Items {
    /// Loose items: how many of each kind lie in each cell, never zero.
    #[serde(with = "listed")]
    loose: BTreeMap<(Pos, ItemKind), u32>,
    /// The stockpile's cells and their stacks. Not written when there is none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "listed")]
    zone: BTreeMap<Pos, Stack>,
}

/// Why a cell cannot join the stockpile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockpileError {
    /// The cell or the block under it is unknown.
    Unknown,
    /// Not open air on a cube: a wall, a drop, a ramp or the cell over one, or outside the world.
    NotFloor,
    /// A tree or a boulder stands there.
    Object,
    /// It is a stockpile cell already.
    Already,
    /// A ladder's block or its open top: the ladder passes there.
    Ladder,
}

impl fmt::Display for StockpileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            StockpileError::Unknown => "the colony has not seen that ground",
            StockpileError::NotFloor => "a stockpile needs flat floor, not a wall, drop or ramp",
            StockpileError::Object => "a tree or boulder stands there",
            StockpileError::Already => "it is a stockpile already",
            StockpileError::Ladder => "a ladder passes there",
        })
    }
}

impl std::error::Error for StockpileError {}

impl Items {
    /// One more `kind` lying loose in `cell`.
    pub(super) fn add_loose(&mut self, cell: Pos, kind: ItemKind) {
        *self.loose.entry((cell, kind)).or_insert(0) += 1;
    }

    /// The loose items of `cell`: kind and count.
    fn loose_at(&self, cell: Pos) -> impl Iterator<Item = (ItemKind, u32)> + '_ {
        (ItemKind::ALL.into_iter())
            .filter_map(move |kind| self.loose.get(&(cell, kind)).map(|&n| (kind, n)))
    }

    /// True when an item of another kind than `kind` lies in `cell`, loose or stacked.
    pub(super) fn other_kind_at(&self, cell: Pos, kind: ItemKind) -> bool {
        self.loose_at(cell).any(|(k, _)| k != kind)
            || self.stack(cell).flatten().is_some_and(|(k, _)| k != kind)
    }

    /// Where a `kind` put down or falling in `cell` comes to rest: the first cell that holds
    /// items below it (`rest_cell`) if a `kind` fits there, else the cell nearest it, by walking
    /// moves, where one does (`fits`). When none does that way (they fell into a pit with no
    /// way out, onto another kind), the nearest through open space: up the pit and over its rim.
    /// `rest_cell` itself only when no open cell joined to it fits.
    pub(super) fn landing(&self, world: &World, cell: Pos, kind: ItemKind) -> Pos {
        let start = rest_cell(world, cell);
        let fits = |p: Pos| self.fits(world, p, kind);
        let walking = |p: Pos| {
            let standable = world.is_standable(p);
            moves(world, p).filter(move |_| standable).map(|(q, _)| q)
        };
        let open = |p: Pos| {
            let sides = Dir::ALL.map(|d| d.step(p, 0));
            (sides.into_iter().chain([p.up(), p.down()]))
                .filter(|&q| world.in_bounds(q) && !world.is_full(q))
        };
        nearest(start, fits, walking)
            .or_else(|| nearest(start, fits, open))
            .unwrap_or(start)
    }

    /// Whether a loose `kind` may lie in `cell`: flat floor (not a ramp) with no tree or boulder,
    /// not a stockpile cell (its stack is all it holds), and no item of another kind there.
    pub(super) fn fits(&self, world: &World, cell: Pos, kind: ItemKind) -> bool {
        world.is_floor(cell)
            && world.object_at(cell).is_none()
            && !self.zone.contains_key(&cell)
            && !self.other_kind_at(cell, kind)
    }

    /// One `kind` comes to rest from `cell` (`landing`); where it lies.
    pub(super) fn drop_at(&mut self, world: &World, cell: Pos, kind: ItemKind) -> Pos {
        let at = self.landing(world, cell, kind);
        self.add_loose(at, kind);
        at
    }

    /// The items in `cell` fall if the cell no longer holds them (its ground was just dug or
    /// carved), each kind to its `landing`. Each kind that moved and where it landed.
    pub(super) fn settle(&mut self, world: &World, cell: Pos) -> Vec<(ItemKind, Pos)> {
        let here: Vec<(ItemKind, u32)> = self.loose_at(cell).collect();
        if here.is_empty() || holds_items(world, cell) {
            return Vec::new();
        }
        for &(kind, _) in &here {
            self.loose.remove(&(cell, kind));
        }
        let mut landed = Vec::new();
        for (kind, n) in here {
            let at = self.landing(world, cell, kind);
            *self.loose.entry((at, kind)).or_insert(0) += n;
            landed.push((kind, at));
        }
        landed
    }

    /// The loose items of `cell`, a block now, go to `feet` or near (`landing`). Each kind that moved and where to.
    pub(super) fn push_out(&mut self, world: &World, cell: Pos, feet: Pos) -> Vec<(ItemKind, Pos)> {
        let here: Vec<(ItemKind, u32)> = self.loose_at(cell).collect();
        let mut landed = Vec::new();
        for (kind, n) in here {
            self.loose.remove(&(cell, kind));
            let at = self.landing(world, feet, kind);
            *self.loose.entry((at, kind)).or_insert(0) += n;
            landed.push((kind, at));
        }
        landed
    }

    /// How many `kind` lie loose in `cell`.
    pub(super) fn loose_count(&self, cell: Pos, kind: ItemKind) -> u32 {
        self.loose.get(&(cell, kind)).copied().unwrap_or(0)
    }

    /// Picks one `kind` up from `cell`, where one lies.
    pub(super) fn take_loose(&mut self, cell: Pos, kind: ItemKind) {
        let n = self
            .loose
            .get_mut(&(cell, kind))
            .expect("an item to pick up");
        *n -= 1;
        if *n == 0 {
            self.loose.remove(&(cell, kind));
        }
    }

    /// Takes one item off the stack of stockpile cell `cell`, which holds one.
    pub(super) fn take_from_stack(&mut self, cell: Pos) {
        let stack = self.zone.get_mut(&cell).expect("a stockpile cell");
        let (kind, n) = stack.expect("an item on the stack");
        *stack = (n > 1).then_some((kind, n - 1));
    }

    /// Takes every `kind` away, loose or stacked.
    pub(super) fn remove_kind(&mut self, kind: ItemKind) {
        self.loose.retain(|&(_, k), _| k != kind);
        for stack in self.zone.values_mut() {
            if stack.is_some_and(|(k, _)| k == kind) {
                *stack = None;
            }
        }
    }

    /// The stack of stockpile cell `cell`; `None` when it is not one.
    pub(super) fn stack(&self, cell: Pos) -> Option<Stack> {
        self.zone.get(&cell).copied()
    }

    /// Puts one `kind` on the stack of stockpile cell `cell`, which has room for it.
    pub(super) fn put_on_stack(&mut self, cell: Pos, kind: ItemKind) {
        let stack = self.zone.get_mut(&cell).expect("a stockpile cell");
        let n = stack.map_or(0, |(k, n)| {
            assert_eq!(k, kind, "one kind a stack");
            n
        });
        assert!(n < STACK_MAX, "a stack with room");
        *stack = Some((kind, n + 1));
    }

    /// Takes `cell` out of the stockpile, if it is in it: its stack lies loose there. True when
    /// it was in it.
    pub(super) fn unzone(&mut self, cell: Pos) -> bool {
        match self.zone.remove(&cell) {
            Some(stack) => {
                if let Some((kind, n)) = stack {
                    *self.loose.entry((cell, kind)).or_insert(0) += n;
                }
                true
            }
            None => false,
        }
    }
}

/// The first cell from `start`, breadth first through `next`, where `fits`.
fn nearest<I: Iterator<Item = Pos>>(
    start: Pos,
    fits: impl Fn(Pos) -> bool,
    next: impl Fn(Pos) -> I,
) -> Option<Pos> {
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if fits(p) {
            return Some(p);
        }
        queue.extend(next(p).filter(|&q| seen.insert(q)));
    }
    None
}

/// True when items can lie in `p`: open air on a cube (a floor), or a ramp (on its slope). Items
/// falling down a ladder stop on its blocks too, and are laid on the nearest floor from
/// there (`Items::landing`): no item rests on a ladder.
pub fn holds_items(world: &World, p: Pos) -> bool {
    world.in_bounds(p)
        && (world.ramp(p).is_some()
            || world.is_floor(p)
            || world.is_ladder(p)
            || world.wind(p).is_some())
}

/// Where items in `p` come to rest: `p` if it holds them, else the first cell below it that
/// does. Panics when nothing below holds them (open down through the bottom of the world, which
/// generated worlds never are: their bottom layer is bedrock, never dug).
pub fn rest_cell(world: &World, mut p: Pos) -> Pos {
    while !holds_items(world, p) {
        assert!(p.y > 0, "items fell out of the world at {p:?}");
        p = p.down();
    }
    p
}

/// Whether `cell` can be a stockpile cell in `world` (as the colony knows it): known flat floor
/// with nothing standing on it. Says nothing of whether it is one already.
fn stockpile_ground(
    world: &World,
    known: &crate::known::Known,
    cell: Pos,
) -> Result<(), StockpileError> {
    if !world.in_bounds(cell) || !world.in_bounds(cell.down()) {
        return Err(StockpileError::NotFloor);
    }
    if world.is_ladder(cell) || world.is_ladder(cell.down()) {
        return Err(StockpileError::Ladder);
    }
    // The unknown looks like rock in `world`: a cell the colony has not seen is never a floor
    // there, but the block under a seen cell may be unknown.
    if !world.is_floor(cell) {
        return Err(StockpileError::NotFloor);
    }
    if world.object_at(cell).is_some() {
        return Err(StockpileError::Object);
    }
    if !known.contains(cell) || !known.contains(cell.down()) {
        return Err(StockpileError::Unknown);
    }
    Ok(())
}

/// The cells of the rectangle from `a` to `b` on `a`'s level (`b`'s height is not used), row by
/// row.
fn rectangle(a: Pos, b: Pos) -> impl Iterator<Item = Pos> {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (z0, z1) = (a.z.min(b.z), a.z.max(b.z));
    (z0..=z1).flat_map(move |z| (x0..=x1).map(move |x| Pos::new(x, a.y, z)))
}

impl Sim {
    /// Every loose item: its cell, kind and how many lie there, in cell order.
    pub fn loose_items(&self) -> impl Iterator<Item = (Pos, ItemKind, u32)> + '_ {
        (self.items.loose.iter()).map(|(&(cell, kind), &n)| (cell, kind, n))
    }

    /// How many `kind` lie in `cell`, loose or stacked.
    pub(super) fn lying_at(&self, cell: Pos, kind: ItemKind) -> u32 {
        let stacked = match self.items.stack(cell).flatten() {
            Some((k, n)) if k == kind => n,
            _ => 0,
        };
        self.items.loose_count(cell, kind) + stacked
    }

    /// The stockpile: each cell and its stack, in cell order.
    pub fn stockpile(&self) -> impl Iterator<Item = (Pos, Stack)> + '_ {
        self.items.zone.iter().map(|(&cell, &stack)| (cell, stack))
    }

    pub fn in_stockpile(&self, cell: Pos) -> bool {
        self.items.zone.contains_key(&cell)
    }

    /// Every item on the ground, loose or stacked in the stockpile: cell, kind and how many, for
    /// the views. A cell may come twice (loose items on a stockpile cell).
    pub fn items_on_ground(&self) -> impl Iterator<Item = (Pos, ItemKind, u32)> + '_ {
        let stacked =
            (self.items.zone.iter()).filter_map(|(&cell, &s)| s.map(|(k, n)| (cell, k, n)));
        self.loose_items().chain(stacked)
    }

    /// Whether `cell` can join the stockpile (see `items`).
    pub fn check_stockpile(&self, cell: Pos) -> Result<(), StockpileError> {
        stockpile_ground(&self.world, &self.known, cell)?;
        if self.in_stockpile(cell) {
            return Err(StockpileError::Already);
        }
        Ok(())
    }

    /// Adds to the stockpile every cell of the rectangle from `a` to `b`, on `a`'s level, that
    /// can join it (`check_stockpile`); the others are skipped. How many joined, or, when none
    /// did, why `a` could not.
    pub fn designate_stockpile(&mut self, a: Pos, b: Pos) -> Result<usize, StockpileError> {
        let joining: Vec<Pos> = rectangle(a, b)
            .filter(|&c| self.check_stockpile(c).is_ok())
            .collect();
        if joining.is_empty() {
            return Err(self.check_stockpile(a).expect_err("a joins when it can"));
        }
        for &c in &joining {
            self.items.zone.insert(c, None);
        }
        Ok(joining.len())
    }

    /// Takes every stockpile cell of the rectangle from `a` to `b`, on `a`'s level, out of the
    /// stockpile: their stacks lie loose there, and haulers bound for them go elsewhere
    /// (`left_stockpile`). How many left it.
    pub fn remove_stockpile(&mut self, a: Pos, b: Pos) -> usize {
        let out: Vec<Pos> = rectangle(a, b).filter(|&c| self.items.unzone(c)).collect();
        for &c in &out {
            self.left_stockpile(c);
        }
        out.len()
    }

    /// After `pos` was dug or carved: a stockpile cell on it whose floor it was leaves the
    /// stockpile, and items on it whose ground it was fall (`Items::settle`), the haulers on
    /// their way to pick them up after them (`items_fell`). True when items moved or the
    /// stockpile changed.
    pub(super) fn items_after_change(&mut self, pos: Pos) -> bool {
        let cell = pos.up();
        let left =
            stockpile_ground(&self.world, &self.known, cell).is_err() && self.items.unzone(cell);
        if left {
            self.left_stockpile(cell);
        }
        let fell = self.items.settle(&self.world, cell);
        for &(kind, landing) in &fell {
            self.items_fell(cell, kind, landing);
            if kind == ItemKind::Ration {
                self.rations_fell(cell);
            }
        }
        !fell.is_empty() || left
    }
}

/// What `load_json` checks of the items: loose ones lie, a positive count, in known cells that
/// hold items; stockpile cells are known flat floor, their stacks 1 to `STACK_MAX` items.
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    let holds = |cell: Pos| holds_items(&sim.world, cell) && sim.known.contains(cell);
    if !(sim.items.loose.iter()).all(|(&(cell, _), &n)| n > 0 && holds(cell)) {
        return Err("loose items counted zero, or in a cell that is not known ground");
    }
    let valid = |(&cell, stack): (&Pos, &Stack)| {
        stockpile_ground(&sim.world, &sim.known, cell).is_ok()
            && stack.is_none_or(|(_, n)| (1..=STACK_MAX).contains(&n))
    };
    if !sim.items.zone.iter().all(valid) {
        return Err("a stockpile cell not on known flat floor, or a stack of 0 or over STACK_MAX");
    }
    Ok(())
}

/// A map saved as a list of `[key, value]` pairs: JSON keys are strings.
mod listed {
    use std::collections::BTreeMap;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }

    pub fn deserialize<'de, K, V, D>(d: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let list = Vec::<(K, V)>::deserialize(d)?;
        let len = list.len();
        let map: BTreeMap<K, V> = list.into_iter().collect();
        if map.len() != len {
            return Err(D::Error::custom("a key listed twice"));
        }
        Ok(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Dir;

    /// 6 x 6 x 6: bedrock, rock at y = 1 and 2 under x < 3, a ramp at (3, 1, 1) rising east.
    fn world() -> World {
        let mut w = World::new(Pos::new(6, 6, 6));
        for z in 0..6 {
            for x in 0..6 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
                if x < 3 {
                    w.set(Pos::new(x, 1, z), BlockKind::Rock);
                    w.set(Pos::new(x, 2, z), BlockKind::Rock);
                }
            }
        }
        w.set_ramp(Pos::new(3, 1, 1), BlockKind::Rock, Dir::MinusX);
        w
    }

    #[test]
    fn items_lie_on_floors_and_ramps_only() {
        let w = world();
        assert!(holds_items(&w, Pos::new(1, 3, 1)), "on the rock");
        assert!(holds_items(&w, Pos::new(4, 1, 1)), "on the bedrock");
        assert!(holds_items(&w, Pos::new(3, 1, 1)), "on a ramp");
        assert!(!holds_items(&w, Pos::new(1, 2, 1)), "inside a block");
        assert!(!holds_items(&w, Pos::new(4, 2, 1)), "in the air");
        assert!(!holds_items(&w, Pos::new(3, 2, 1)), "over a ramp");
        assert!(!holds_items(&w, Pos::new(1, 6, 1)), "outside the world");
    }

    #[test]
    fn items_rest_on_the_first_ground_below() {
        let w = world();
        assert_eq!(rest_cell(&w, Pos::new(1, 3, 1)), Pos::new(1, 3, 1));
        assert_eq!(rest_cell(&w, Pos::new(4, 4, 1)), Pos::new(4, 1, 1));
        assert_eq!(
            rest_cell(&w, Pos::new(3, 3, 1)),
            Pos::new(3, 1, 1),
            "the ramp"
        );
    }

    #[test]
    #[should_panic(expected = "fell out of the world")]
    fn items_never_fall_out_of_the_world_unnoticed() {
        rest_cell(&World::new(Pos::new(2, 2, 2)), Pos::new(0, 1, 0));
    }

    #[test]
    fn items_whose_ground_goes_fall_together_and_none_is_lost() {
        let mut w = world();
        let mut items = Items::default();
        let on = Pos::new(4, 2, 4);
        w.set(Pos::new(4, 1, 4), BlockKind::Rock);
        items.add_loose(on, ItemKind::Stone);
        items.add_loose(on, ItemKind::Stone);
        assert_eq!(items.settle(&w, on), vec![], "still on its ground");
        // Its floor dug out: one level down, together.
        w.set(Pos::new(4, 1, 4), BlockKind::Air);
        let down = Pos::new(4, 1, 4);
        assert_eq!(items.settle(&w, on), vec![(ItemKind::Stone, down)]);
        let all: Vec<_> = items.loose.iter().map(|(&k, &n)| (k, n)).collect();
        assert_eq!(all, vec![((down, ItemKind::Stone), 2)]);
    }

    /// Items rest on flat floor only, one kind a cell, never on a stockpile cell: where they
    /// would land otherwise (a ramp, a cell holding another kind, a stockpile cell), they go to
    /// the nearest cell by walking moves where they fit.
    #[test]
    fn items_never_rest_on_a_ramp_nor_beside_another_kind() {
        let mut w = world();
        let mut items = Items::default();
        let on = Pos::new(1, 3, 1);
        items.add_loose(on, ItemKind::Log);
        // Carved into a ramp under them: they do not stay on its slope.
        w.set_ramp(Pos::new(1, 2, 1), BlockKind::Rock, Dir::PlusX);
        let landed = items.settle(&w, on);
        let [(ItemKind::Log, at)] = landed[..] else {
            panic!("{landed:?}");
        };
        assert!(w.is_floor(at) && w.ramp(at).is_none(), "{at:?}");
        assert!(at != Pos::new(1, 2, 1));
        // A stone put down on the logs goes beside them; another log joins them.
        let stone = items.drop_at(&w, at, ItemKind::Stone);
        assert!(stone != at && w.is_floor(stone), "{stone:?}");
        assert_eq!(items.drop_at(&w, at, ItemKind::Log), at);
        // A stone put down on the ramp, or on a stockpile cell, rests on flat floor off it.
        assert!(w.is_floor(items.drop_at(&w, Pos::new(3, 1, 1), ItemKind::Stone)));
        let pile = Pos::new(4, 1, 4);
        items.zone.insert(pile, None);
        let off = items.drop_at(&w, pile, ItemKind::Stone);
        assert!(off != pile && w.is_floor(off), "{off:?}");
    }

    /// Items falling into a pit with no walking way out, onto another kind at its bottom, do
    /// not join it: they go to the nearest cell through open space where they fit, up the pit
    /// and over its rim.
    #[test]
    fn items_falling_into_a_closed_pit_onto_another_kind_land_over_its_rim() {
        let mut w = world();
        // A pit two deep in the rock at (1, 4), walled on every side: no walking move out.
        let (bottom, top) = (Pos::new(1, 1, 4), Pos::new(1, 3, 4));
        w.set(bottom, BlockKind::Air);
        assert!(w.is_standable(bottom) && moves(&w, bottom).next().is_none());
        let mut items = Items::default();
        items.add_loose(bottom, ItemKind::Stone);
        items.add_loose(top, ItemKind::Log);
        // The rock under the log dug out: the log falls onto the stone, and goes elsewhere.
        w.set(Pos::new(1, 2, 4), BlockKind::Air);
        let landed = items.settle(&w, top);
        let [(ItemKind::Log, at)] = landed[..] else {
            panic!("{landed:?}");
        };
        assert!(at != bottom && items.fits(&w, at, ItemKind::Log), "{at:?}");
        assert_eq!(at.y, top.y, "over the rim: {at:?}");
        assert_eq!(items.loose_count(bottom, ItemKind::Log), 0);
    }

    #[test]
    fn stockpile_cells_are_known_flat_floor_with_nothing_on_it() {
        let mut w = world();
        w.add_object(crate::world::ObjectKind::Boulder, Pos::new(1, 3, 4));
        let mut known = crate::known::Known::new(w.size());
        for y in 0..6 {
            for z in 0..6 {
                for x in 0..5 {
                    known.insert(Pos::new(x, y, z));
                }
            }
        }
        let at = |x, y, z| stockpile_ground(&w, &known, Pos::new(x, y, z));
        assert_eq!(at(1, 3, 1), Ok(()), "on the rock");
        assert_eq!(at(4, 1, 1), Ok(()), "on the bedrock");
        assert_eq!(at(3, 1, 1), Err(StockpileError::NotFloor), "a ramp");
        assert_eq!(at(3, 2, 1), Err(StockpileError::NotFloor), "over a ramp");
        assert_eq!(at(1, 2, 1), Err(StockpileError::NotFloor), "inside a block");
        assert_eq!(at(4, 2, 1), Err(StockpileError::NotFloor), "in the air");
        assert_eq!(at(1, 3, 4), Err(StockpileError::Object), "a boulder");
        assert_eq!(at(5, 1, 1), Err(StockpileError::Unknown), "not seen");
        assert_eq!(at(1, 0, 1), Err(StockpileError::NotFloor), "the bottom");
        assert_eq!(at(1, 6, 1), Err(StockpileError::NotFloor), "outside");
    }

    #[test]
    fn a_cell_taken_out_of_the_stockpile_leaves_its_stack_loose() {
        let mut items = Items::default();
        let cell = Pos::new(1, 3, 1);
        items.zone.insert(cell, Some((ItemKind::Stone, 3)));
        items.zone.insert(Pos::new(2, 3, 1), None);
        assert!(items.unzone(cell));
        assert!(items.unzone(Pos::new(2, 3, 1)));
        assert!(!items.unzone(cell), "out already");
        assert!(items.zone.is_empty());
        assert_eq!(
            items.loose_at(cell).collect::<Vec<_>>(),
            vec![(ItemKind::Stone, 3)]
        );
    }

    #[test]
    fn only_rock_leaves_a_stone() {
        assert_eq!(ItemKind::from_dug(BlockKind::Rock), Some(ItemKind::Stone));
        assert_eq!(ItemKind::from_dug(BlockKind::Dirt), None);
        assert_eq!(ItemKind::from_dug(BlockKind::Grass), None);
    }
}
