//! The trap rule: an order must not cut a dwarf off from ground he can walk to now (see
//! `Sim::check_order`). The world with orders done, and whether each region stays joined in it.

use std::collections::{BTreeMap, VecDeque};

use super::set_block;
use super::tasks::{OrderKind, check_blocks, order_blocks};
use crate::path::{Reach, moves};
use crate::world::{Block, HORIZONTAL, Pos, World};

/// A copy of `world` with orders done one after another, and the blocks they changed. An order
/// its block rules (`check_blocks`) no longer allow by its turn is left out: it would fail.
pub fn world_after(world: &World, orders: &[(Pos, OrderKind)]) -> (World, Vec<Pos>) {
    let mut after = world.clone();
    let mut undo = Vec::new();
    do_orders(&mut after, orders, &mut undo);
    (after, undo.into_iter().map(|(p, _)| p).collect())
}

/// Does orders on `world` as `world_after` does, pushing each block it changes, with what it was,
/// onto `undo`, in the order they change.
pub(super) fn do_orders(
    world: &mut World,
    orders: &[(Pos, OrderKind)],
    undo: &mut Vec<(Pos, Block)>,
) {
    for &(target, kind) in orders {
        if check_blocks(world, target, kind).is_err() {
            continue;
        }
        for p in order_blocks(world, target, kind) {
            let to = match kind.ramp() {
                Some(rise) if p == target => Block::ramp(world.get(p).cut_into(), rise),
                _ => Block::AIR,
            };
            undo.push((p, world.block(p)));
            set_block(world, p, to);
        }
    }
}

/// What the blocks `do_orders` changed (`undo`) are now in `world`: with the world they were
/// done on, it tells the world they give.
pub(super) fn changes(world: &World, undo: &[(Pos, Block)]) -> BTreeMap<Pos, Block> {
    undo.iter().map(|&(p, _)| (p, world.block(p))).collect()
}

/// Puts back the blocks `do_orders` changed, last first, and empties `undo`.
pub(super) fn undo_orders(world: &mut World, undo: &mut Vec<(Pos, Block)>) {
    while let Some((p, was)) = undo.pop() {
        set_block(world, p, was);
    }
}

/// True when every cell of `region` (where some dwarves can walk now) that is still ground to
/// stand on in `after` (the world with orders done, `changed` the blocks they turn) can still
/// reach every other: no dwarf there is cut off from ground he walks to now. False too when no
/// cell of it is left: its dwarves would stand on nothing. Moves are two-way (a climb up and down
/// the same step need the same headroom), so one flood fill from any kept cell decides it;
/// `joined_nearby` usually answers first without one.
pub(super) fn stays_joined(after: &World, changed: &[Pos], region: &Reach) -> bool {
    joined_nearby(after, changed, region) || joined_by_flood(after, region)
}

/// How far around the changed blocks `joined_nearby` looks: horizontally, and up or down.
const NEARBY: (i32, i32) = (6, 3);

/// True when the cells of `region` whose moves an order can change are still joined in `after`
/// by paths that stay near the changed blocks. A move depends only on the blocks at, under and
/// over its two cells, so every other move between cells of `region` is the same in `after`; a
/// path between two cells of `region` that are still standable then only needs its changed
/// moves replaced, by these paths. So every such cell still reaches every other, from any spot:
/// nothing is cut off, and `stays_joined` needs no flood fill of the whole world (the hover check
/// runs every frame). False proves nothing.
fn joined_nearby(after: &World, changed: &[Pos], region: &Reach) -> bool {
    let (around, ends, joined) = ends_joined(after, changed, |c| region.contains(c));
    if ends.is_empty() {
        // No changed move between cells left standing. Cells away from the change are left
        // (and joined) unless the change took every cell of the region.
        return region.len() > around;
    }
    joined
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
    let in_a_region = |p: Pos| reaches.iter().any(|r| r.contains(p));
    if (touched.iter()).any(|&(t, was)| !was && in_a_region(t) && after.is_standable(t)) {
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

/// The cells `keep` accepts among those next to the `changed` blocks (`around`, a count), the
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
    // Every changed move has an end in `touched` (the changed blocks, the ones under and over
    // them) and the other next to it (moves go to one of the four neighbours, one level up, down
    // or the same).
    let (mut around, mut ends) = (0, Vec::new());
    for t in changed.iter().flat_map(|&b| [b.down(), b, b.up()]) {
        let next = HORIZONTAL
            .iter()
            .flat_map(move |&(dx, dz)| [-1, 0, 1].map(|dy| t.offset(dx, dy, dz)));
        for c in next.chain([t]) {
            if keep(c) && cells.mark(c, Cells::AROUND) {
                around += 1;
                if after.is_standable(c) {
                    cells.mark(c, Cells::END);
                    ends.push(c);
                }
            }
        }
    }
    let Some(&start) = ends.first() else {
        return (around, ends, true);
    };
    let mut left = ends.len();
    cells.mark(start, Cells::SEEN);
    let mut queue = VecDeque::from([start]);
    while let Some(p) = queue.pop_front() {
        if cells.has(p, Cells::END) {
            left -= 1;
            if left == 0 {
                return (around, ends, true);
            }
        }
        for (q, _) in moves(after, p) {
            if cells.has(q, Cells::NEAR) && cells.mark(q, Cells::SEEN) {
                queue.push_back(q);
            }
        }
    }
    (around, ends, false)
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
            flags: vec![0; (size.x * size.y * size.z) as usize],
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
        ((0..self.size.x).contains(&d.x)
            && (0..self.size.y).contains(&d.y)
            && (0..self.size.z).contains(&d.z))
        .then(|| ((d.y * self.size.z + d.z) * self.size.x + d.x) as usize)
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

/// `stays_joined` by a flood fill of `after`: exact, whatever the orders.
fn joined_by_flood(after: &World, region: &Reach) -> bool {
    let mut keep = region.cells().filter(|&c| after.is_standable(c));
    let Some(first) = keep.next() else {
        return false;
    };
    let reach = Reach::new(after, &[first]);
    keep.all(|c| reach.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{DigError, Sim, order_spots};
    use crate::world::Dir;

    /// The local shortcut of the trap rule gives the flood fill's answer, on the orders around
    /// the generated world's dwarf and on a dug-out staircase whose last ramp is a trap.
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
                            assert_eq!(
                                stays_joined(&after, &changed, region),
                                joined_by_flood(&after, region),
                                "{target:?} {kind:?}"
                            );
                        }
                    }
                }
            }
        };
        let sim = Sim::new(42);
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
}
