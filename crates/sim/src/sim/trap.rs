//! The trap rule: an order must not cut a dwarf off from ground he can walk to now (see
//! `Sim::check_order`). The world with orders done, and whether each region stays joined in it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::tasks::{OrderKind, block_after, check_blocks, order_blocks};
use super::{Sim, walked};
use crate::path::{Reach, moves};
use crate::world::{Block, HORIZONTAL, ObjectKind, Pos, World, grid_index, grid_volume};

impl Sim {
    /// The trap rule once more for one block of an order about to change, `pos` to `to`, as the
    /// world and the dwarves are now. The order passed the rule when it was given and taken, but
    /// what happened since can make the change a trap: another order done meanwhile opened ground
    /// (a ramp) that this change cuts off again, and a dwarf walked onto it. True when the change
    /// would cut a dwarf off from the others of his group, or from the sky.
    ///
    /// The full rule (`stays_joined`) answers first. When it refuses, the change may only cut off
    /// ground nobody stands on: ground the order's own first block opened (a ramp up's headroom
    /// opens the top of the wall it is carved into, and its carving closes it again), or another
    /// order's. That is no trap, so the dwarves themselves decide then (`dwarves_stay_joined`).
    ///
    /// Most changes are far from any dwarf's feet and leave the ground around them joined: then
    /// `stays_joined` holds for every region, which needs no region to tell (`ground_stays_joined`).
    pub(super) fn change_traps(&mut self, pos: Pos, to: Block) -> bool {
        let (of, mut after) = self.take_scratch_world();
        let was = after.block(pos);
        after.set_block(pos, to);
        let traps = self.traps_in(&after, pos);
        after.set_block(pos, was);
        self.keep_scratch_world((of, after));
        traps
    }

    /// `change_traps`, `after` being the world with the block at `pos` changed.
    fn traps_in(&mut self, after: &World, pos: Pos) -> bool {
        if self.ground_stays_joined(after, pos) {
            return false;
        }
        let reaches = self.take_reaches();
        let cells: Vec<Pos> = self.dwarves.iter().map(|d| d.pos).collect();
        let traps = reaches.iter().any(|r| {
            !stays_joined(after, &[pos], r) && !dwarves_stay_joined(&self.world, after, r, &cells)
        });
        self.keep_reaches(reaches);
        traps
    }

    /// Whether dwarves at `cells` stay joined (`dwarves_stay_joined`) after `others`, then each block of an order in turn, as `change_traps` will ask of it.
    pub(super) fn holds_block_by_block(
        &self,
        others: &[(Pos, OrderKind)],
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
        cells: &[Pos],
    ) -> bool {
        let mut after = world_after(&self.world, others).0;
        order_blocks(&after, target, kind).into_iter().all(|p| {
            let to = block_after(&after, p, target, kind);
            after.set_block(p, to);
            (reaches.iter()).all(|r| dwarves_stay_joined(&self.world, &after, r, cells))
        })
    }

    /// `stays_joined` for every region at once, told by paths near the change only, `after` being the world with `changed` changed:
    /// every dwarf still has ground under his feet, and paths near the change join all the cells
    /// around it still standable. Then in each region, its cells around the change are joined
    /// (moves are two-way, so all those cells are one group), or none is left and the region
    /// keeps its dwarves' cells, away from the change. False proves nothing.
    fn ground_stays_joined(&self, after: &World, changed: Pos) -> bool {
        self.dwarves.iter().all(|d| after.is_standable(d.pos))
            && ends_joined(after, &[changed], |_| true).2
    }
}

/// True when the dwarves among `cells` who stand in `region` (of `before`) still stand on ground
/// in `after`, can all walk to each other there, and to a cell open to the sky if they could in
/// `before`. Walks of `after` that stop as soon as they tell, and a scan of the region for the sky.
fn dwarves_stay_joined(before: &World, after: &World, region: &Reach, cells: &[Pos]) -> bool {
    let group: Vec<Pos> = (cells.iter().copied())
        .filter(|&c| region.contains(c))
        .collect();
    let Some(&first) = group.first() else {
        return true;
    };
    let sky = |world: &World, c: Pos| world.surface_level(c.x, c.z) == Some(c.y);
    group.iter().all(|&c| after.is_standable(c))
        && Walks::new(after).join(&group)
        && (!region.cells().any(|c| sky(before, c))
            || Walks::new(after).finds(first, |c| sky(after, c)))
}

/// A copy of `world` with orders done one after another, and the blocks they changed (a felled
/// tree's cell among them). An order
/// its block rules (`check_blocks`) no longer allow by its turn is left out: it would fail.
pub fn world_after(world: &World, orders: &[(Pos, OrderKind)]) -> (World, Vec<Pos>) {
    let mut after = world.clone();
    let mut undo = Vec::new();
    do_orders(&mut after, orders, &mut undo);
    (after, undo.into_iter().map(|(p, _)| p).collect())
}

/// What was where `do_orders` changed `world`.
#[derive(Clone, Copy)]
pub(super) enum Was {
    Block(Block),
    /// A tree, felled: its cell is ground to stand on now.
    Tree,
}

/// Does orders on `world` as `world_after` does, pushing each block it changes and each tree it
/// fells, with what was there, onto `undo`, in the order they change.
pub(super) fn do_orders(
    world: &mut World,
    orders: &[(Pos, OrderKind)],
    undo: &mut Vec<(Pos, Was)>,
) {
    for &(target, kind) in orders {
        if check_blocks(world, target, kind).is_err() {
            continue;
        }
        if kind == OrderKind::Fell {
            undo.push((target, Was::Tree));
            world.remove_object(target);
            continue;
        }
        for p in order_blocks(world, target, kind) {
            let to = block_after(world, p, target, kind);
            undo.push((p, Was::Block(world.block(p))));
            world.set_block(p, to);
        }
    }
}

/// What the blocks `do_orders` changed (`undo`) are now in `world`: with the world they were
/// done on, it tells the world they give.
pub(super) fn changes(world: &World, undo: &[(Pos, Was)]) -> BTreeMap<Pos, Block> {
    undo.iter().map(|&(p, _)| (p, world.block(p))).collect()
}

/// Puts back the blocks `do_orders` changed and the trees it felled, last first, and empties `undo`.
/// A tree comes back last in the list of objects: `world` is a scratch copy, never the one saved.
pub(super) fn undo_orders(world: &mut World, undo: &mut Vec<(Pos, Was)>) {
    while let Some((p, was)) = undo.pop() {
        match was {
            Was::Block(block) => world.set_block(p, block),
            Was::Tree => world.add_object(ObjectKind::Tree, p),
        }
    }
}

/// True when every cell of `region` (where some dwarves can walk now) that is still ground to
/// stand on in `after` (the world with orders done, `changed` the blocks they turn) can still
/// reach every other: no dwarf there is cut off from ground he walks to now. False too when no
/// cell of it is left: its dwarves would stand on nothing.
///
/// Exact, with no flood fill of the world. A move depends only on the blocks at, under and over its two cells, so every
/// other move between cells of `region` is the same in `after`. A path in `region` leaves what is the same only from a
/// cell round one site (changed blocks next to one another, `sites`) to another cell round the same site: it goes on in
/// `after` when these are still joined, by whatever way. So all is joined when, site by site, the cells left round it are;
/// and it is not when those of one site are not. Moves are two-way (a climb up and down the same step need the same
/// headroom), so walks from these cells, all at once, tell as soon as they meet, or as soon as one has nowhere left to go.
/// `region` must be one found in the world `after` was made from, by changing `changed` and nothing else
/// (`stays_joined_whole` when that is not sure).
pub(super) fn stays_joined(after: &World, changed: &[Pos], region: &Reach) -> bool {
    let mut walks = Walks::new(after);
    let mut any_left = false;
    for site in sites(changed) {
        let ends: Vec<Pos> = (site.into_iter().flat_map(|b| around(after, b)))
            .filter(|&c| region.contains(c) && after.is_standable(c))
            .collect();
        any_left |= !ends.is_empty();
        if !walks.join(&ends) {
            return false;
        }
    }
    // Cells away from the change are left (and joined) unless it took every cell of the region.
    any_left || {
        let near: BTreeSet<Pos> = (changed.iter().flat_map(|&b| around(after, b)))
            .filter(|&c| region.contains(c))
            .collect();
        region.len() > near.len()
    }
}

/// The cells where a move that a change of `block` can change has its ends, `world` being the one before or after: one is
/// at, under or over the block, and the other next to it (one of the four neighbours, one level up, down or the same). Up
/// and down a ladder both are among the first three, but for a ladder two under the block: what stands on it, a spiral's
/// quarter say, may need the block open over it.
fn around(world: &World, block: Pos) -> impl Iterator<Item = Pos> {
    let ladder = Some(block.offset(0, -2, 0)).filter(|&p| world.is_ladder(p));
    [block.down(), block, block.up()]
        .into_iter()
        .flat_map(|t| {
            (HORIZONTAL.into_iter())
                .flat_map(move |(dx, dz)| [-1, 0, 1].map(|dy| t.offset(dx, dy, dz)))
                .chain([t])
        })
        .chain(ladder)
}

/// `changed` in groups: two blocks are in one when a path can go from a cell at, under or over the one straight to such a
/// cell of the other, so that it crosses both changes with no cell between them that is sure to be left.
fn sites(changed: &[Pos]) -> Vec<Vec<Pos>> {
    let next_to =
        |a: &Pos, b: &Pos| (a.x - b.x).abs() + (a.z - b.z).abs() <= 1 && (a.y - b.y).abs() <= 3;
    let mut left = changed.to_vec();
    let mut sites = Vec::new();
    while let Some(first) = left.pop() {
        let mut site = vec![first];
        let mut looked = 0;
        while looked < site.len() {
            let b = site[looked];
            let (near, far): (Vec<Pos>, Vec<Pos>) = left.iter().partition(|&c| next_to(&b, c));
            site.extend(near);
            left = far;
            looked += 1;
        }
        sites.push(site);
    }
    sites
}

/// Walks over a world from several cells at once, for as long as it takes to tell whether they meet.
struct Walks<'a> {
    world: &'a World,
    /// Which walk came by each cell, 0 for none: `PAGE` cells at a time, made when one comes there. A walk seldom goes far.
    pages: Vec<Vec<u32>>,
    /// The walks begun so far, whatever they were for: a cell with the mark of an earlier search is as good as new.
    begun: u32,
}

const PAGE: usize = 1024;

impl<'a> Walks<'a> {
    fn new(world: &'a World) -> Self {
        Self {
            world,
            pages: vec![Vec::new(); grid_volume(world.size()).div_ceil(PAGE)],
            begun: 0,
        }
    }

    fn mark(&mut self, p: Pos) -> &mut u32 {
        let i = grid_index(self.world.size(), p);
        let page = &mut self.pages[i / PAGE];
        if page.is_empty() {
            page.resize(PAGE, 0);
        }
        &mut page[i % PAGE]
    }

    /// Whether each of `cells`, cells to stand on, the same more than once or not, can be walked to from every other. The walks go on one cell each in
    /// turn, so a small pocket cut off is found out at once however large the rest.
    fn join(&mut self, cells: &[Pos]) -> bool {
        let first = self.begun + 1;
        let mut open: Vec<VecDeque<Pos>> = Vec::new();
        for &c in cells {
            let next = self.begun + 1;
            let mark = self.mark(c);
            if *mark < first {
                *mark = next;
                self.begun = next;
                open.push(VecDeque::from([c]));
            }
        }
        // The walk each has joined, itself when none.
        let mut with: Vec<usize> = (0..open.len()).collect();
        let mut apart = open.len();
        while apart > 1 {
            for i in 0..with.len() {
                if with[i] != i {
                    continue;
                }
                let Some(p) = open[i].pop_front() else {
                    return apart == 1;
                };
                let world = self.world;
                let mut me = i;
                for (q, _) in moves(world, p) {
                    let mark = self.mark(q);
                    if *mark < first {
                        *mark = first + me as u32;
                        open[me].push_back(q);
                        continue;
                    }
                    let mut other = (*mark - first) as usize;
                    while with[other] != other {
                        other = with[other];
                    }
                    if other != me {
                        // The one with less left to look at goes with the other.
                        let (from, to) = if open[me].len() < open[other].len() {
                            (me, other)
                        } else {
                            (other, me)
                        };
                        let rest = std::mem::take(&mut open[from]);
                        open[to].extend(rest);
                        with[from] = to;
                        me = to;
                        apart -= 1;
                    }
                }
            }
        }
        true
    }

    /// Whether a cell that is `sought` can be walked to from `start`, a cell to stand on.
    fn finds(&mut self, start: Pos, sought: impl Fn(Pos) -> bool) -> bool {
        self.begun += 1;
        let mine = self.begun;
        *self.mark(start) = mine;
        let mut open = VecDeque::from([start]);
        while let Some(p) = open.pop_front() {
            if sought(p) {
                return true;
            }
            for (q, _) in moves(self.world, p) {
                let mark = self.mark(q);
                if *mark != mine {
                    *mark = mine;
                    open.push_back(q);
                }
            }
        }
        false
    }
}

/// `stays_joined` for a world that may differ from the one `region` was found in by more than `changed`, as those a room's
/// plan is tried on do: when `joined_nearby` does not answer, by a flood fill of `after` from any kept cell.
pub(super) fn stays_joined_whole(after: &World, changed: &[Pos], region: &Reach) -> bool {
    joined_nearby(after, changed, region) || joined_by_flood(after, region)
}

/// Whether the cells of `region` that are ground to stand on in `after` can all be walked to from one another, and there are some.
pub(super) fn joined_by_flood(after: &World, region: &Reach) -> bool {
    let mut keep = region.cells().filter(|&c| after.is_standable(c));
    let Some(first) = keep.next() else {
        return false;
    };
    let reach = Reach::new(after, &[first]);
    keep.all(|c| reach.contains(c))
}

/// Whether a change of the blocks `changed` made a cell of `region` ground to stand on that `known`, found before it, does not hold.
pub(super) fn new_ground(after: &World, changed: &[Pos], region: &Reach, known: &Reach) -> bool {
    (changed.iter())
        .flat_map(|b| [b.down(), *b, b.up()])
        .any(|c| region.contains(c) && !known.contains(c) && after.is_standable(c))
}

/// How far around the changed blocks `joined_nearby` looks: horizontally, and up or down.
const NEARBY: (i32, i32) = (6, 3);

/// True when the cells of `region` whose moves an order can change are still joined in `after`
/// by paths that stay near the changed blocks. A move depends only on the blocks at, under and
/// over its two cells, so every other move between cells of `region` is the same in `after`; a
/// path between two cells of `region` that are still standable then only needs its changed
/// moves replaced, by these paths. So every such cell still reaches every other, from any spot:
/// nothing is cut off. False proves nothing (`stays_joined` tells).
pub(super) fn joined_nearby(after: &World, changed: &[Pos], region: &Reach) -> bool {
    let (near, ends, joined) = ends_joined(after, changed, |c| region.contains(c));
    if ends.is_empty() {
        // No changed move between cells left standing. Cells away from the change are left
        // (and joined) unless the change took every cell of the region.
        return region.len() > near;
    }
    joined
}

/// Brings `regions` (`Sim::reaches()` before the blocks `changed` changed, to what `world` has
/// now) up to date without a flood fill of the world, or says it cannot. Only the cells at,
/// under and over a changed block can stop or start being ground to stand on, and every move
/// that changed has an end among them and the other next to them. So a region drops those of
/// these cells that are no ground any more; if the rest are still joined (`stays_joined`, the
/// trap rule), it is what it was minus them, plus what a flood fill from its cells
/// next to the change reaches through new moves. False (and `regions` half done) when a region
/// is cut in two, or grows into another: the caller drops them.
pub(super) fn update_regions(world: &World, changed: &[Pos], regions: &mut [Reach]) -> bool {
    let touched: Vec<Pos> = (changed.iter())
        .flat_map(|&b| [b.down(), b, b.up()])
        .filter(|&p| world.in_bounds(p))
        .collect();
    let near: Vec<Pos> = (changed.iter()).flat_map(|&b| around(world, b)).collect();
    for i in 0..regions.len() {
        for &t in &touched {
            if regions[i].contains(t) && !world.is_standable(t) {
                regions[i].set(t, false);
            }
        }
        if !stays_joined(world, changed, &regions[i]) {
            return false;
        }
        let mut stack: Vec<Pos> = (near.iter().copied())
            .filter(|&c| regions[i].contains(c))
            .collect();
        while let Some(p) = stack.pop() {
            for (q, _) in moves(world, p) {
                if regions[i].contains(q) {
                    continue;
                }
                if walked(regions, q) {
                    return false;
                }
                regions[i].set(q, true);
                stack.push(q);
            }
        }
    }
    true
}

/// `stays_joined` for every region of `reaches`, given that `after` is a world where they all
/// stay joined (`before`) with one more order done, which changed `changed`; `touched` holds the
/// blocks at, under and over them, with whether each was standable in `before`. The proof of
/// `joined_nearby`, from `before` to `after`: if no cell of a region becomes standable, every
/// one still standable was joined to the others in `before`, by paths whose changed moves have
/// both ends next to the change, as many ends still standable; those joined in `after`, whatever
/// their region, join them all again. False proves nothing.
pub(super) fn joined_after(
    after: &World,
    changed: &[Pos],
    touched: &[(Pos, bool)],
    reaches: &[Reach],
) -> bool {
    if (touched.iter()).any(|&(t, was)| !was && walked(reaches, t) && after.is_standable(t)) {
        return false;
    }
    let (_, ends, joined) = ends_joined(after, changed, |_| true);
    // A region keeps a cell to stand on: one of the ends, or any it had when the change
    // touches none of its cells.
    joined
        && reaches.iter().all(|r| {
            ends.iter().any(|&e| r.contains(e)) || touched.iter().all(|&(t, _)| !r.contains(t))
        })
}

/// The cells `keep` accepts among those next to the `changed` blocks (`near`, a count), the
/// ones still standable in `after` (the ends), and whether paths that stay near the changed
/// blocks join the ends (true when there are none).
fn ends_joined(
    after: &World,
    changed: &[Pos],
    keep: impl Fn(Pos) -> bool,
) -> (usize, Vec<Pos>, bool) {
    if changed.is_empty() {
        return (0, Vec::new(), true);
    }
    let mut cells = Cells::new(changed);
    let (mut near, mut ends) = (0, Vec::new());
    for c in changed.iter().flat_map(|&b| around(after, b)) {
        if keep(c) && cells.mark(c, Cells::AROUND) {
            near += 1;
            if after.is_standable(c) {
                cells.mark(c, Cells::END);
                ends.push(c);
            }
        }
    }
    let Some(&start) = ends.first() else {
        return (near, ends, true);
    };
    let mut left = ends.len();
    cells.mark(start, Cells::SEEN);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if cells.has(p, Cells::END) {
            left -= 1;
            if left == 0 {
                return (near, ends, true);
            }
        }
        for (q, _) in moves(after, p) {
            if cells.has(q, Cells::NEAR) && cells.mark(q, Cells::SEEN) {
                queue.push_back(q);
            }
        }
    }
    (near, ends, false)
}

/// Flags on the cells within `NEARBY` of some blocks, over their bounding box, for
/// `joined_nearby`: each lookup costs the same however many blocks there are (the orders of every
/// dwarf at work, for an assignment's trap check). Cells outside have no flag.
struct Cells {
    min: Pos,
    size: Pos,
    flags: Vec<u8>,
}

impl Cells {
    /// Within `NEARBY` of a block.
    const NEAR: u8 = 1;
    const AROUND: u8 = 2;
    const END: u8 = 4;
    const SEEN: u8 = 8;

    /// `NEAR` on the cells near `blocks`. Panics on no blocks.
    fn new(blocks: &[Pos]) -> Self {
        let (h, v) = NEARBY;
        let (mut min, mut max) = (blocks[0], blocks[0]);
        for b in blocks {
            min = Pos::new(min.x.min(b.x), min.y.min(b.y), min.z.min(b.z));
            max = Pos::new(max.x.max(b.x), max.y.max(b.y), max.z.max(b.z));
        }
        let min = min.offset(-h, -v, -h);
        let size = Pos::new(
            max.x - min.x + h + 1,
            max.y - min.y + v + 1,
            max.z - min.z + h + 1,
        );
        let mut cells = Self {
            min,
            size,
            flags: vec![0; grid_volume(size)],
        };
        for b in blocks {
            for y in b.y - v..=b.y + v {
                for z in b.z - h..=b.z + h {
                    let row = cells
                        .index(Pos::new(b.x - h, y, z))
                        .expect("inside the box");
                    cells.flags[row..=row + 2 * h as usize].fill(Self::NEAR);
                }
            }
        }
        cells
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let d = p.offset(-self.min.x, -self.min.y, -self.min.z);
        d.is_within(self.size).then(|| grid_index(self.size, d))
    }

    fn has(&self, p: Pos, flag: u8) -> bool {
        self.index(p).is_some_and(|i| self.flags[i] & flag != 0)
    }

    /// Sets `flag` on `p`, inside the box; true when it was not set.
    fn mark(&mut self, p: Pos, flag: u8) -> bool {
        let i = self.index(p).expect("marked cells are near the blocks");
        let new = self.flags[i] & flag == 0;
        self.flags[i] |= flag;
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{DigError, Sim, order_spots};
    use crate::world::Dir;

    /// The trap rule (`stays_joined`) and the one of room, spiral and fill plans, the local shortcut
    /// first (`stays_joined_whole`), both give the flood fill's answer, on the orders around the
    /// generated world's dwarf and on a dug-out staircase whose last ramp is a trap.
    #[test]
    fn joined_nearby_agrees_with_the_flood_fill() {
        let mut checked = 0;
        let mut shortcut = 0;
        let mut compare = |sim: &Sim, around: Pos, radius: i32| {
            let region = &sim.reaches()[0];
            for y in around.y - 3..=around.y + 1 {
                for z in around.z - radius..=around.z + radius {
                    for x in around.x - radius..=around.x + radius {
                        let target = Pos::new(x, y, z);
                        for kind in [
                            OrderKind::Dig,
                            OrderKind::DigDown,
                            OrderKind::RampUp(Dir::PlusX),
                            OrderKind::RampDown(Dir::MinusX),
                            OrderKind::RampDown(Dir::PlusZ),
                        ] {
                            if check_blocks(&sim.world, target, kind).is_err() {
                                continue;
                            }
                            let (after, changed) = world_after(&sim.world, &[(target, kind)]);
                            let spots = order_spots(&sim.world, &after, target, kind);
                            if !spots.iter().any(|&q| region.contains(q)) {
                                continue;
                            }
                            checked += 1;
                            if joined_nearby(&after, &changed, region) {
                                shortcut += 1;
                            }
                            let joined = joined_by_flood(&after, region);
                            let what = format!("{target:?} {kind:?}");
                            assert_eq!(stays_joined(&after, &changed, region), joined, "{what}");
                            let whole = stays_joined_whole(&after, &changed, region);
                            assert_eq!(whole, joined, "{what}, the shortcut first");
                        }
                    }
                }
            }
        };
        let sim = Sim::with_dwarves(42, crate::START_DWARVES, true);
        compare(&sim, sim.dwarves()[0].pos, 3);

        // A staircase three levels down (as in the carve tests) with the dwarf at its foot.
        let size = Pos::new(12, 10, 6);
        let mut world = World::new(size);
        for y in 0..7 {
            for z in 0..size.z {
                for x in 0..size.x {
                    world.set(Pos::new(x, y, z), crate::world::BlockKind::Rock);
                }
            }
        }
        for k in 0..3 {
            let r = Pos::new(3 + k, 6 - k, 2);
            world.set(r.up(), crate::world::BlockKind::Air);
            world.set_ramp(r, crate::world::BlockKind::Rock, Dir::MinusX);
        }
        world.set(Pos::new(6, 4, 2), crate::world::BlockKind::Air);
        world.set(Pos::new(7, 4, 2), crate::world::BlockKind::Air);
        let sim = Sim::with_world(1, world, &[Pos::new(7, 4, 2)]);
        assert_eq!(
            sim.check_order(Pos::new(5, 4, 2), OrderKind::Dig),
            Err(DigError::WouldTrap)
        );
        compare(&sim, Pos::new(5, 5, 2), 3);
        assert!(
            shortcut > 0 && shortcut < checked,
            "{shortcut} of {checked}"
        );
    }

    /// A spiral's quarter on a ladder, its headroom closed: the ladder under it loses its way up and is cut off. No order
    /// closes it (`check_open`); the trap rule tells all the same, as its walks look at the ladder too.
    #[test]
    fn a_ladder_two_under_the_change_is_looked_at() {
        use crate::world::{BlockKind, Wind};
        let mut world = World::new(Pos::new(5, 7, 5));
        for (x, z) in (0..5).flat_map(|x| (0..5).map(move |z| (x, z))) {
            for y in 0..3 {
                world.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
        let quarter = Pos::new(2, 3, 2);
        let wind = Wind {
            way: Dir::PlusX,
            high: false,
        };
        world.set_ladder(quarter.down(), BlockKind::Rock, Dir::PlusX);
        world.set_block(quarter, Block::wind(BlockKind::Rock, wind));
        let region = Reach::new(&world, &[quarter.down()]);
        assert!(region.contains(quarter) && region.len() > 2, "a way out");
        world.set(quarter.up(), BlockKind::Rock);
        assert!(!joined_by_flood(&world, &region));
        assert!(!stays_joined(&world, &[quarter.up()], &region));
        assert!(!ends_joined(&world, &[quarter.up()], |c| region.contains(c)).2);
    }

    /// `dwarves_stay_joined`, by a flood fill of `after`.
    fn dwarves_joined_by_flood(
        before: &World,
        after: &World,
        region: &Reach,
        cells: &[Pos],
    ) -> bool {
        let group: Vec<Pos> = (cells.iter().copied())
            .filter(|&c| region.contains(c))
            .collect();
        let Some(&first) = group.first() else {
            return true;
        };
        let reach = Reach::new(after, &[first]);
        let sky = |world: &World, c: Pos| world.surface_level(c.x, c.z) == Some(c.y);
        after.is_standable(first)
            && group.iter().all(|&c| reach.contains(c))
            && (!region.cells().any(|c| sky(before, c)) || reach.cells().any(|c| sky(after, c)))
    }

    /// The walks that meet answer as a flood fill of the world does, in small broken worlds of galleries, ledges and trees,
    /// for up to four orders done at once, of every kind, side by side or far apart: 1500 worlds, each with ladders and up to
    /// four orders done before.
    #[test]
    fn walks_that_meet_agree_with_the_flood_fill() {
        use crate::world::{BlockKind, Wind};
        use crate::worldgen::Rng;
        let mut rng = Rng::new(11);
        let mut draw = |n: i32| (rng.next_u64() % n as u64) as i32;
        let size = Pos::new(14, 7, 14);
        let (mut asked, mut cut, mut parted, mut far) = (0, 0, 0, 0);
        let (mut most, mut of_kind) = (0, std::collections::HashMap::new());
        for _ in 0..1500 {
            let mut world = World::new(size);
            let open = 25 + draw(40);
            for y in 0..size.y - 1 {
                for z in 0..size.z {
                    for x in 0..size.x {
                        if y == 0 || draw(100) >= open {
                            world.set(Pos::new(x, y, z), BlockKind::Rock);
                        }
                    }
                }
            }
            let mut cell = || Pos::new(draw(size.x), draw(size.y), draw(size.z));
            for _ in 0..12 {
                let p = cell();
                if world.is_standable(p) {
                    world.add_object(ObjectKind::Tree, p);
                }
            }
            let trees: Vec<Pos> = world.objects().iter().map(|o| o.pos).collect();
            let mut ladders = Vec::new();
            for _ in 0..12 {
                let p = cell();
                if world.is_full(p)
                    && check_blocks(&world, p, OrderKind::Ladder(Dir::PlusX)).is_ok()
                {
                    world.set_ladder(p, BlockKind::Rock, Dir::PlusX);
                    ladders.push(p);
                }
            }
            let around = cell();
            let spots: Vec<Pos> = (0..60).map(|_| cell()).collect();
            let near = draw(2) == 0;
            let orders: Vec<(Pos, OrderKind)> = (0..2 + draw(60))
                .map(|_| {
                    let p = if near {
                        around.offset(draw(4), draw(4) - 1, draw(4))
                    } else {
                        Pos::new(draw(size.x), draw(size.y), draw(size.z))
                    };
                    let dir = Dir::ALL[draw(4) as usize];
                    let wind = Wind {
                        way: dir,
                        high: draw(2) == 0,
                    };
                    let kinds = [
                        OrderKind::Dig,
                        OrderKind::DigDown,
                        OrderKind::RampUp(dir),
                        OrderKind::RampDown(dir),
                        OrderKind::Ladder(dir),
                        OrderKind::Step(dir),
                        OrderKind::BringDown,
                        OrderKind::Fill,
                        OrderKind::Fell,
                        OrderKind::Build(dir),
                        OrderKind::Wind(wind),
                        OrderKind::BuildWind(wind),
                        OrderKind::TakeLadder,
                        OrderKind::Smooth,
                        OrderKind::SmoothFloor,
                    ];
                    let kind = kinds[draw(15) as usize];
                    // A cell drawn is seldom one of these.
                    let among = match kind {
                        OrderKind::TakeLadder => &ladders[..],
                        OrderKind::Fell => &trees[..],
                        _ => &[],
                    };
                    let p = match among.len() {
                        0 => p,
                        n => among[draw(n as i32) as usize],
                    };
                    (p, kind)
                })
                .filter(|&(p, kind)| check_blocks(&world, p, kind).is_ok())
                .take(8)
                .collect();
            // Some orders are done first: ramps, ladders and stairs to walk on.
            let (first, orders) = orders.split_at(orders.len() / 2);
            let world = world_after(&world, first).0;
            let (after, changed) = world_after(&world, orders);
            most = most.max(orders.len());
            for (_, kind) in orders
                .iter()
                .filter(|o| check_blocks(&world, o.0, o.1).is_ok())
            {
                *of_kind.entry(std::mem::discriminant(kind)).or_insert(0) += 1;
            }
            let mut regions: Vec<Reach> = Vec::new();
            for &p in spots.iter().filter(|&&p| world.is_standable(p)) {
                if !regions.iter().any(|r| r.contains(p)) {
                    regions.push(Reach::new(&world, &[p]));
                }
            }
            for region in &regions {
                let joined = joined_by_flood(&after, region);
                assert_eq!(stays_joined(&after, &changed, region), joined, "{orders:?}");
                let whole = stays_joined_whole(&after, &changed, region);
                assert_eq!(whole, joined, "{orders:?}, the shortcut first");
                let dwarves = &spots[..30];
                let together = dwarves_joined_by_flood(&world, &after, region, dwarves);
                assert_eq!(
                    dwarves_stay_joined(&world, &after, region, dwarves),
                    together,
                    "{orders:?}"
                );
                asked += 1;
                cut += u32::from(!joined);
                parted += u32::from(!together);
                far += u32::from(joined && !joined_nearby(&after, &changed, region));
            }
        }
        assert!(
            cut > 100 && parted > 50 && far > 100,
            "{asked} asked: {cut} cut, {parted} of dwarves; {far} joined by a way not near"
        );
        assert_eq!((most, of_kind.len()), (4, 15), "orders at once, kinds");
        assert!(of_kind.values().all(|&n| n > 20), "{of_kind:?}");
    }

    /// The ground behind a tree to fell counts as reachable once every task is done: a block there
    /// that would cut a dwarf off is refused at once, by a click and by a drag, as with the tree gone.
    #[test]
    fn ground_behind_a_tree_to_fell_is_reachable_later() {
        use crate::known::Known;
        use crate::world::BlockKind;
        // A corridor between two walls, a tree across it, then a bridge over a drop.
        let size = Pos::new(12, 8, 3);
        let mut world = World::new(size);
        for x in 0..size.x {
            for y in 0..size.y {
                for z in [0, 2] {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
                if y == 0 || y == 4 || (y < 4 && x != 6) {
                    world.set(Pos::new(x, y, 1), BlockKind::Rock);
                }
            }
        }
        let (tree, bridge) = (Pos::new(4, 5, 1), Pos::new(6, 4, 1));
        let colony =
            |world: World| Sim::with_known(1, world, Known::all(size), &[Pos::new(1, 5, 1)]);
        let open = colony(world.clone());
        world.add_object(ObjectKind::Tree, tree);
        let mut sim = colony(world);
        let refused = |sim: &Sim| {
            let drag = sim.check_area(&[bridge], OrderKind::Dig, &sim.reaches());
            (sim.check_order(bridge, OrderKind::Dig), drag[0])
        };
        let trap = Err(DigError::WouldTrap);
        assert_eq!(refused(&open), (trap, trap), "with no tree");
        assert_eq!(refused(&sim).0, Err(DigError::Unreachable), "it stands");
        sim.order(tree, OrderKind::Fell).unwrap();
        assert_eq!(refused(&sim), (trap, trap), "it is to be felled");

        // Done on a scratch world, then undone, felling gives the tree back.
        let mut scratch = sim.world.clone();
        let mut undo = Vec::new();
        let orders = [(tree, OrderKind::Fell), (tree.down(), OrderKind::Dig)];
        do_orders(&mut scratch, &orders, &mut undo);
        assert!(scratch.object_at(tree).is_none() && scratch.is_air(tree.down()));
        undo_orders(&mut scratch, &mut undo);
        assert_eq!(scratch, sim.world);
    }

    /// The regions kept up to date change by change (`Sim::update_reaches`, after each block dug
    /// or carved and each tree felled) are exactly the ones a full `reaches()` finds, over a
    /// fixed-seed random sequence of digs, ramps and fellings around the dwarves of a generated
    /// world, the cache refilled only when a change dropped it; most changes keep it.
    #[test]
    fn regions_kept_up_to_date_are_the_full_flood_fill() {
        use crate::sim::{DwarfId, OrderId, TickReport};
        use crate::world::{BlockKind, ObjectKind};
        let mut sim = Sim::with_dwarves(5, 4, true);
        let mut seed: u64 = 0x1234_5678;
        let mut next = |n: i32| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        let (mut kept, mut dropped, mut fellings) = (0, 0, 0);
        for step in 0..1500 {
            if sim.reach_cache.0.is_none() {
                let reaches = sim.reaches();
                sim.keep_reaches(reaches);
            }
            let d = sim.dwarves[next(sim.dwarves.len() as i32) as usize].pos;
            let p = d.offset(next(13) - 6, next(5) - 3, next(13) - 6);
            let under_a_dwarf = (sim.dwarves.iter()).any(|d| p == d.pos || p == d.pos.down());
            if !sim.world.in_bounds(p) || !sim.known.contains(p) || under_a_dwarf {
                continue;
            }
            let mut report = TickReport::default();
            let tree = (sim.world.object_at(p)).is_some_and(|o| o.kind == ObjectKind::Tree);
            let block = sim.truth.block(p);
            if tree {
                sim.fell_tree(p, &mut report);
                fellings += 1;
            } else if block.kind().is_solid() && sim.world.ramp(p.up()).is_none() {
                let to = match next(3) {
                    0 if sim.world.is_full(p.down()) => {
                        Block::ramp(block.kind(), Dir::ALL[next(4) as usize])
                    }
                    _ => Block::cube(BlockKind::Air),
                };
                sim.change_block(p, to, (DwarfId(0), OrderId(0)), &mut report);
            } else {
                continue;
            }
            let Some(regions) = &sim.reach_cache.0 else {
                dropped += 1;
                continue;
            };
            let full = sim.reaches();
            assert_eq!(regions.len(), full.len(), "step {step}, {p:?}");
            for (a, b) in regions.iter().zip(&full) {
                assert_eq!(a.len(), b.len(), "step {step}, {p:?}");
                assert!(a.cells().eq(b.cells()), "step {step}, {p:?}");
            }
            kept += 1;
        }
        assert!(
            kept > 5 * dropped && dropped > 0 && fellings > 0,
            "{kept} kept, {dropped} dropped, {fellings} fellings"
        );
    }

    /// A copy given back after the world changed is not taken for the world: the next one asked for is a new copy.
    #[test]
    fn a_scratch_world_older_than_a_change_is_not_kept() {
        let mut sim = Sim::with_dwarves(5, 1, true);
        let ground = sim.dwarves[0].pos.down();
        let copy = sim.take_scratch_world();
        sim.change_world(|w| w.set_block(ground, Block::AIR));
        sim.keep_scratch_world(copy);
        let (_, copy) = sim.take_scratch_world();
        assert_eq!(copy.block(ground), Block::AIR);
        assert_eq!(copy, *sim.world);
    }

    impl Sim {
        /// Panics unless the copy of the world kept to try changes on is there and is the world.
        pub(in crate::sim) fn assert_scratch_is_the_world(&self) {
            let (of, copy) = self.scratch.world.as_ref().expect("a copy kept");
            assert_eq!(*of, self.world.stamp());
            // The objects may come in another order.
            let mut objects = copy.objects().to_vec();
            objects.sort_by_key(|o| o.pos);
            let mut real = self.world.objects().to_vec();
            real.sort_by_key(|o| o.pos);
            assert_eq!(objects, real);
            let size = self.world.size();
            let mut cells = (0..grid_volume(size)).map(|i| crate::world::grid_cell(size, i));
            assert!(cells.all(|p| copy.block(p) == self.world.block(p)
                && copy.object_at(p) == self.world.object_at(p)));
        }
    }

    /// The kept copy of the world is the world, after digs, ramps, fellings and the orders tried on it in between.
    #[test]
    fn the_scratch_world_follows_the_world() {
        let mut sim = Sim::with_dwarves(5, 6, true);
        let at = sim.dwarves[0].pos;
        for (dx, dz) in (-8..=8).flat_map(|x| (-8..=8).map(move |z| (x, z))) {
            for (dy, kind) in [
                (0, OrderKind::Fell),
                (0, OrderKind::Dig),
                (-1, OrderKind::RampDown(Dir::PlusX)),
            ] {
                sim.order(at.offset(dx, dy, dz), kind).ok();
            }
        }
        let (mut followed, mut changes, mut fellings) = (0, 0, 0);
        for _ in 0..3000 {
            let kept = sim.scratch.world.is_some();
            let report = sim.tick();
            let changed = !report.changed_blocks.is_empty() || !report.felled.is_empty();
            if sim.scratch.world.is_none() {
                continue;
            }
            changes += usize::from(changed && kept);
            fellings += usize::from(!report.felled.is_empty() && kept);
            sim.assert_scratch_is_the_world();
            followed += 1;
        }
        assert!(followed > 0 && changes > 50, "{changes} changes");
        assert!(fellings > 0, "no tree felled");
    }
}
