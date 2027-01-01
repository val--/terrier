//! What an order needs and changes: whether its block may be dug, laid, smoothed or felled, where from, and what is there after.

use std::collections::BTreeSet;

use super::orders::{DigError, OrderKind, Priority, Task};
use crate::path::{MoveKind, Reach, STEP_TICKS, move_between};
use crate::sim::trap::{do_orders, stays_joined, undo_orders};
use crate::sim::{OrderId, Sim, walked};
use crate::world::{
    Block, BlockKind, Dir, HORIZONTAL, ObjectKind, Pos, World, grid_index, grid_volume,
};

/// Whether the block is gone, or no longer whole, once the order is done.
pub(super) fn takes_away(kind: OrderKind) -> bool {
    !kind.is_smoothing() && !kind.builds() && kind != OrderKind::Fell
}

/// The cells next to `target`, one level up or down at most, the ladder block under it (dug from
/// below), and for a ladder level the cell on top of it: every spot to work a `kind` order on
/// it from in `world` is one (`order_spots`).
pub(super) fn beside(world: &World, target: Pos, kind: OrderKind) -> impl Iterator<Item = Pos> {
    let ring = HORIZONTAL
        .iter()
        .flat_map(move |&(dx, dz)| [-1, 0, 1].map(|dy| target.offset(dx, dy, dz)));
    let under = world.is_ladder(target.down()).then_some(target.down());
    let on =
        (kind.is_ladder() || (kind.builds() && world.is_ladder(target))).then_some(target.up());
    let floor = (kind == OrderKind::BringDown)
        .then(|| floor_under(world, target))
        .into_iter()
        .flatten();
    let foot = (kind == OrderKind::Smooth)
        .then(|| beside_wall(world, target))
        .into_iter()
        .flatten();
    ring.chain(under).chain(on).chain(floor).chain(foot)
}

/// The floor, or the flight of stairs, under a block left over open air, two levels down or more. Over a spiral's tread or a
/// ladder, the floor round it too: one left of what was taken away may lead nowhere.
fn floor_under(world: &World, target: Pos) -> Vec<Pos> {
    let under = (1..crate::sim::ROOM_HEIGHTS.1)
        .map(|k| target.offset(0, -k, 0))
        .find(|&q| !world.is_air(q) || world.is_floor(q))
        .filter(|&q| q.y < target.y - 1);
    let Some(q) = under else {
        return Vec::new();
    };
    if world.wind(q).is_some() || world.is_ladder(q) {
        let round = HORIZONTAL.iter().map(|&(dx, dz)| q.offset(dx, 0, dz));
        let floor = round.filter(|&c| world.is_floor(c));
        return [q].into_iter().chain(floor).collect();
    }
    let ground = world.is_floor(q) || world.is_step(q);
    ground.then_some(q).into_iter().collect()
}

/// True when no cell `beside` an order's target is in one of `regions`: no dwarf is anywhere
/// near a spot to work it from, so it waits (`Sim::waits_for_way_in`).
pub(in crate::sim) fn out_of_reach(
    world: &World,
    target: Pos,
    kind: OrderKind,
    regions: &[Reach],
) -> bool {
    !beside(world, target, kind).any(|q| walked(regions, q))
}

/// `order_area`'s later rule for `kind` on `p`, on `later` (`Sim::later`: the world with every
/// task done, given back unchanged) and its dwarves' `regions`: why its blocks refuse it there,
/// or whether a dwarf there reaches a spot to work it from (`order_spots`) and the trap rule
/// passes (`WouldTrap` when not).
pub(super) fn takes_later(
    later: &mut World,
    regions: &[Reach],
    p: Pos,
    kind: OrderKind,
) -> Result<bool, DigError> {
    check_blocks(later, p, kind)?;
    let before: Vec<Pos> = beside(later, p, kind)
        .filter(|&q| later.is_standable(q))
        .collect();
    let mut undo = Vec::new();
    do_orders(later, &[(p, kind)], &mut undo);
    let spots: Vec<Pos> = match kind {
        OrderKind::Dig
        | OrderKind::DigDown
        | OrderKind::BringDown
        | OrderKind::Fell
        | OrderKind::Ladder(_) => before,
        OrderKind::RampUp(_)
        | OrderKind::RampDown(_)
        | OrderKind::Step(_)
        | OrderKind::Fill
        | OrderKind::Build(_)
        | OrderKind::Wind(_)
        | OrderKind::BuildWind(_)
        | OrderKind::TakeLadder
        | OrderKind::Smooth
        | OrderKind::SmoothFloor => (order_spots(later, later, p, kind).into_iter())
            .filter(|q| before.contains(q))
            .collect(),
    };
    let reached = regions.iter().any(|r| spots.iter().any(|&q| r.contains(q)));
    let changed: Vec<Pos> = undo.iter().map(|&(q, _)| q).collect();
    let joined = !reached || regions.iter().all(|r| stays_joined(later, &changed, r));
    undo_orders(later, &mut undo);
    if joined {
        Ok(reached)
    } else {
        Err(DigError::WouldTrap)
    }
}

pub(in crate::sim) fn manhattan(a: Pos, b: Pos) -> u32 {
    a.x.abs_diff(b.x) + a.y.abs_diff(b.y) + a.z.abs_diff(b.z)
}

/// The rules on the blocks an order changes, whoever does it.
pub(in crate::sim) fn check_blocks(
    world: &World,
    target: Pos,
    kind: OrderKind,
) -> Result<(), DigError> {
    match kind {
        OrderKind::Dig | OrderKind::BringDown => {
            check_diggable(world, target)?;
            check_nothing_on(world, target)
        }
        OrderKind::DigDown => {
            check_diggable(world, target)?;
            check_nothing_on(world, target)?;
            if world.is_air(target.up()) {
                Ok(())
            } else {
                Err(DigError::NotFloor)
            }
        }
        OrderKind::Fell => {
            if !world.in_bounds(target) {
                return Err(DigError::OutOfBounds);
            }
            match world.object_at(target) {
                Some(o) if o.kind == ObjectKind::Tree => Ok(()),
                _ => Err(DigError::NoTree),
            }
        }
        OrderKind::RampUp(_) | OrderKind::RampDown(_) | OrderKind::Step(_) => {
            // A ramp is always inside the world and solid: this comes first, as it always has.
            if world.ramp(target).is_some() || world.wind(target).is_some() {
                return Err(DigError::AlreadyRamp);
            }
            check_diggable(world, target)?;
            if !world.is_full(target.down()) {
                return Err(DigError::NoSupport);
            }
            check_no_object_on(world, target)?;
            let head = target.up();
            if world.is_ladder(head) {
                return Err(DigError::OnLadder);
            }
            if world.get(head).is_solid()
                && (world.object_at(head.up()).is_some()
                    || world.ramp(head.up()).is_some()
                    || world.is_ladder(head.up()))
            {
                return Err(DigError::HeadroomBlocked);
            }
            Ok(())
        }
        OrderKind::Wind(_) | OrderKind::BuildWind(_) => {
            if kind.builds() {
                check_open(world, target, kind)?;
            } else {
                check_diggable(world, target)?;
                if !world.is_full(target) {
                    return Err(DigError::AlreadyRamp);
                }
            }
            check_no_object_on(world, target)?;
            let head = target.up();
            if world.is_air(head) {
                Ok(())
            } else if world.is_ladder(head) {
                Err(DigError::OnLadder)
            } else if !world.is_full(head) {
                Err(DigError::HeadroomBlocked)
            } else {
                check_diggable(world, head)?;
                check_nothing_on(world, head).map_err(|_| DigError::HeadroomBlocked)
            }
        }
        OrderKind::Ladder(_) => {
            if world.ramp(target).is_some() || world.wind(target).is_some() {
                return Err(DigError::AlreadyRamp);
            }
            check_diggable(world, target)?;
            if !world.is_full(target.down()) && !world.is_ladder(target.down()) {
                return Err(DigError::NoSupport);
            }
            check_no_object_on(world, target)?;
            if world.ramp(target.up()).is_some() {
                return Err(DigError::SupportsRamp);
            }
            Ok(())
        }
        OrderKind::Fill | OrderKind::Build(_) => {
            check_open(world, target, kind)?;
            if kind == OrderKind::Fill {
                return Ok(());
            }
            if !world.is_full(target.down()) {
                return Err(DigError::NoSupport);
            }
            let head = target.up();
            if world.is_air(head) {
                Ok(())
            } else if world.is_ladder(head) {
                Err(DigError::OnLadder)
            } else {
                check_diggable(world, head)?;
                check_nothing_on(world, head).map_err(|_| DigError::HeadroomBlocked)
            }
        }
        OrderKind::TakeLadder => {
            if !world.is_ladder(target) {
                Err(DigError::NoLadder)
            } else if world.is_ladder(target.up()) {
                Err(DigError::SupportsLadder)
            } else {
                Ok(())
            }
        }
        OrderKind::Smooth => {
            check_diggable(world, target)?;
            if world.is_smooth(target) {
                Err(DigError::AlreadySmooth)
            } else if !is_wall(world, target) {
                Err(DigError::NotWall)
            } else {
                Ok(())
            }
        }
        OrderKind::SmoothFloor => {
            check_diggable(world, target)?;
            if world.is_smooth_floor(target) {
                Err(DigError::AlreadySmooth)
            } else if !is_floor(world, target) {
                Err(DigError::NotRoomFloor)
            } else {
                Ok(())
            }
        }
    }
}

/// The cell of a stone to lay: open, or a ladder's level, with nothing in it but loose items, and nothing under it that needs it open.
fn check_open(world: &World, target: Pos, kind: OrderKind) -> Result<(), DigError> {
    if !world.in_bounds(target) {
        return Err(DigError::OutOfBounds);
    }
    if kind == OrderKind::Fill && world.is_ladder(target) {
        return Ok(());
    }
    if !world.is_air(target) {
        return Err(DigError::NotOpen);
    }
    let under = target.down();
    let walked = world.ramp(under).is_some() || world.wind(under).is_some();
    if world.object_at(target).is_some() || walked || world.is_ladder(under) {
        return Err(DigError::InTheWay);
    }
    Ok(())
}

/// Whether the block at `p` is a wall a dwarf can smooth, or did: a cube beside a cell of its level
/// he can stand in, or beside the open height of a room.
fn is_wall(world: &World, p: Pos) -> bool {
    world.is_full(p) && !beside_wall(world, p).is_empty()
}

/// Whether the block at `p` is a floor a dwarf can smooth, or did: a cube of rock or earth under a cell
/// he can stand in, itself under a roof.
pub fn is_floor(world: &World, p: Pos) -> bool {
    let on = p.up();
    world.is_full(p)
        && world.get(p) != BlockKind::Grass
        && world.is_air(on)
        && world.is_standable(on)
        && world.is_roofed(on)
}

/// How far (blocks along x and z added) a torch keeps the next one it can be seen from, on its level.
pub const TORCH_STEPS: u32 = 5;

/// Whether a dwarf standing at `from`, done smoothing the wall `target`, hangs a torch on its side
/// there, and which side that is: under a roof, no torch in sight within `TORCH_STEPS`, the wall going
/// on past it both ways (no torch in a doorway, where it would light neither room), and not in the room's corner while the wall beside goes on past it (a torch
/// there would light half as much).
pub(in crate::sim) fn torch_side(world: &World, target: Pos, from: Pos) -> Option<Dir> {
    let side = Dir::ALL.into_iter().find(|d| d.step(target, 0) == from)?;
    if !world.is_roofed(from) {
        return None;
    }
    let along = match side {
        Dir::PlusX | Dir::MinusX => [Dir::PlusZ, Dir::MinusZ],
        Dir::PlusZ | Dir::MinusZ => [Dir::PlusX, Dir::MinusX],
    };
    if !(along.into_iter()).all(|way| world.is_full(way.step(target, 0))) {
        return None;
    }
    let corner = |cell: Pos| {
        along
            .into_iter()
            .any(|way| world.is_full(way.step(cell, 0)))
    };
    let better = |way: Dir| {
        let (cell, wall) = (way.step(from, 0), way.step(target, 0));
        world.is_standable(cell) && world.is_full(wall) && !corner(cell)
    };
    if corner(from) && along.into_iter().any(better) {
        return None;
    }
    let reach = TORCH_STEPS as i32;
    let near = (-reach..=reach)
        .flat_map(|dz| (-reach..=reach).map(move |dx| from.offset(dx, 0, dz)))
        .filter(|&cell| manhattan(from, cell) <= TORCH_STEPS && !world.is_full(cell));
    let lit = |cell: Pos| {
        Dir::ALL
            .into_iter()
            .any(|way| world.block(way.step(cell, 0)).torch() == Some(way.opposite()))
    };
    (!near
        .into_iter()
        .any(|cell| lit(cell) && in_sight(world, from, cell)))
    .then_some(side)
}

/// Whether no cube stands between two cells of a level, going from middle to middle.
pub fn in_sight(world: &World, from: Pos, to: Pos) -> bool {
    let (dx, dz) = (to.x - from.x, to.z - from.z);
    let steps = 8 * dx.abs().max(dz.abs());
    // The cell `k` steps on, a middle being half a cell in: in halves of a step.
    let on = |start: i32, way: i32, k: i32| {
        (2 * steps * start + steps + 2 * way * k).div_euclid(2 * steps)
    };
    (1..steps).all(|k| !world.is_full(Pos::new(on(from.x, dx, k), from.y, on(from.z, dz, k))))
}

/// The cells a dwarf can stand in to smooth the wall `target`: beside it on its level, or, for one higher in a room, on the floor
/// right under the open cell beside it (as `BringDown` reaches a ceiling).
fn beside_wall(world: &World, target: Pos) -> Vec<Pos> {
    (HORIZONTAL.iter())
        .filter_map(|&(dx, dz)| {
            let q = target.offset(dx, 0, dz);
            if world.is_standable(q) {
                return Some(q);
            }
            if !world.is_air(q) || !world.is_roofed(q) {
                return None;
            }
            (1..crate::sim::ROOM_HEIGHTS.1)
                .map(|k| q.offset(0, -k, 0))
                .find(|&f| !world.is_air(f) || world.is_floor(f))
                .filter(|&f| world.is_floor(f) && world.is_standable(f))
        })
        .collect()
}

/// The wall `p` and those over it up to the ceiling of the room it is beside, from the lowest.
pub fn wall_column(world: &World, p: Pos) -> Vec<Pos> {
    let up = |k: i32| p.offset(0, k, 0);
    if !is_wall(world, p) {
        return Vec::new();
    }
    let height = (HORIZONTAL.iter())
        .map(|&(dx, dz)| p.offset(dx, 0, dz))
        .filter(|&q| world.is_standable(q) && world.is_roofed(q))
        .map(|q| {
            (0..crate::sim::ROOM_HEIGHTS.1)
                .take_while(|&k| world.is_air(q.offset(0, k, 0)))
                .count() as i32
        })
        .max()
        .unwrap_or(1);
    (std::iter::once(p))
        .chain((1..height).map(up).filter(|&q| is_wall(world, q)))
        .collect()
}

/// No tree or boulder stands on `target`: a tree is felled first (`UnderTree`, which says so).
fn check_no_object_on(world: &World, target: Pos) -> Result<(), DigError> {
    match world.object_at(target.up()) {
        Some(o) if o.kind == ObjectKind::Tree => Err(DigError::UnderTree),
        Some(_) => Err(DigError::SupportsObject),
        None => Ok(()),
    }
}

/// Every order's target: inside the world, solid, above the bedrock layer.
fn check_diggable(world: &World, target: Pos) -> Result<(), DigError> {
    if !world.in_bounds(target) {
        return Err(DigError::OutOfBounds);
    }
    let kind = world.get(target);
    if !kind.is_solid() {
        return Err(DigError::NotSolid);
    }
    if target.y == 0 || kind.dig_hits().is_none() {
        return Err(DigError::Undiggable);
    }
    if world.is_ladder(target) {
        return Err(DigError::OnLadder);
    }
    Ok(())
}

/// A dug block goes: nothing may rest on it.
fn check_nothing_on(world: &World, target: Pos) -> Result<(), DigError> {
    check_no_object_on(world, target)?;
    if world.ramp(target.up()).is_some() {
        return Err(DigError::SupportsRamp);
    }
    if world.is_ladder(target.up()) {
        return Err(DigError::SupportsLadder);
    }
    Ok(())
}

/// The blocks to dig sideways that can only be dug from above now, and the areas (orders side by side on
/// one level) someone digs into from their own level, which come to them (`Sim::assign`).
pub(super) struct Roofs {
    pub(super) above: BTreeSet<OrderId>,
    /// The number of the area each block to dig is in. Empty when `above` is.
    areas: Areas,
    /// Per area dug into, the most urgent of the tasks at work there.
    opening: Vec<Option<Priority>>,
}

impl Roofs {
    pub(super) fn new(sim: &Sim, free: &[Task], reaches: &[Reach]) -> Self {
        let above: BTreeSet<OrderId> = (free.iter())
            .filter(|t| !sim.plain_routes && t.kind == OrderKind::Dig)
            .filter(|t| !sim.faced(t.target, reaches))
            .map(|t| t.id)
            .collect();
        let mut digs: Vec<Pos> = Vec::new();
        if !above.is_empty() {
            digs.extend(
                (sim.tasks.iter())
                    .filter(|t| t.kind == OrderKind::Dig)
                    .map(|t| t.target),
            );
        }
        let areas = Areas::new(&digs);
        let mut roofs = Self {
            above,
            opening: vec![None; areas.count as usize],
            areas,
        };
        if roofs.above.is_empty() {
            return roofs;
        }
        for job in (sim.dwarves.iter()).filter_map(|d| d.dig_job()) {
            let task = sim.tasks.iter().find(|t| t.id == job.order);
            if let Some(task) = task.filter(|t| sim.faced(t.target, reaches)) {
                roofs.dug_into(task);
            }
        }
        roofs
    }

    /// `task` is worked on.
    pub(super) fn dug_into(&mut self, task: &Task) {
        if task.kind != OrderKind::Dig || self.above.contains(&task.id) {
            return;
        }
        if let Some(area) = self.areas.of(task.target) {
            let first = self.opening[area as usize].get_or_insert(task.priority);
            *first = task.priority.min(*first);
        }
    }

    /// The area of `task` when it can only be dug from above: the same for the whole pass.
    pub(super) fn roofed(&self, task: &Task) -> Option<u32> {
        (self.above.contains(&task.id)).then(|| self.areas.of(task.target))?
    }

    /// Whether a task is left for the digging to come to it, `roofed` and `priority` being its own: not when it is more
    /// urgent.
    pub(super) fn waits(&self, roofed: Option<u32>, priority: Priority) -> bool {
        (roofed.and_then(|area| self.opening[area as usize])).is_some_and(|first| first <= priority)
    }
}

/// Blocks in areas, those side by side on one level in the same, numbered from 0: a grid over the box round them (an
/// assignment asks for every block ordered).
struct Areas {
    min: Pos,
    size: Pos,
    /// 0 for no block of them, else the area's number and 1.
    cells: Vec<u32>,
    count: u32,
}

impl Areas {
    fn new(blocks: &[Pos]) -> Self {
        let (mut min, mut max) = (Pos::new(0, 0, 0), Pos::new(-1, -1, -1));
        if let Some(&first) = blocks.first() {
            (min, max) = (first, first);
        }
        for b in blocks {
            min = Pos::new(min.x.min(b.x), min.y.min(b.y), min.z.min(b.z));
            max = Pos::new(max.x.max(b.x), max.y.max(b.y), max.z.max(b.z));
        }
        let size = max.offset(1 - min.x, 1 - min.y, 1 - min.z);
        const UNNUMBERED: u32 = u32::MAX;
        let mut areas = Self {
            min,
            size,
            cells: vec![0; grid_volume(size)],
            count: 0,
        };
        for &b in blocks {
            let at = areas.index(b).expect("inside the box");
            areas.cells[at] = UNNUMBERED;
        }
        let mut open = Vec::new();
        for &b in blocks {
            open.push(b);
            let before = areas.count;
            while let Some(p) = open.pop() {
                let Some(at) = areas.index(p).filter(|&at| areas.cells[at] == UNNUMBERED) else {
                    continue;
                };
                areas.count = before + 1;
                areas.cells[at] = areas.count;
                open.extend(HORIZONTAL.map(|(dx, dz)| p.offset(dx, 0, dz)));
            }
        }
        areas
    }

    fn index(&self, p: Pos) -> Option<usize> {
        let d = p.offset(-self.min.x, -self.min.y, -self.min.z);
        d.is_within(self.size).then(|| grid_index(self.size, d))
    }

    /// The area of block `p`, if it is one of them.
    fn of(&self, p: Pos) -> Option<u32> {
        self.cells[self.index(p)?].checked_sub(1)
    }
}

/// What digging a block sideways (`OrderKind::Dig`) from the ground over it, bent to his feet, adds to
/// the way there (`MoveKind::cost`): 32 flat steps, more than a climb down. So he climbs down into the gallery, or walks round
/// to the hill's foot, and digs it standing before it, unless that is much farther or cannot be.
pub(super) const FROM_ABOVE_COST: u32 = 32 * STEP_TICKS;

/// The same in cells, where tasks are ordered by their distance (`Sim::assign`).
pub(super) const FROM_ABOVE_CELLS: u32 = 16;

/// Cells a dwarf can dig `target` from: horizontally next to it, with the target at
/// floor level, foot level or head level; or the ladder block under it (over his head).
pub fn dig_spots(world: &World, target: Pos) -> Vec<Pos> {
    let mut spots = Vec::new();
    for (dx, dz) in HORIZONTAL {
        for dy in [0, 1, -1] {
            let p = target.offset(dx, dy, dz);
            if world.is_standable(p) {
                spots.push(p);
            }
        }
    }
    if world.is_ladder(target.down()) && world.is_standable(target.down()) {
        spots.push(target.down());
    }
    spots
}

/// The blocks an order changes, in the order they are worked: a ramp order's headroom (the block
/// above its target, while solid), then its target.
pub(in crate::sim) fn order_blocks(world: &World, target: Pos, kind: OrderKind) -> Vec<Pos> {
    let mut blocks = Vec::with_capacity(2);
    if kind.needs_headroom() && world.get(target.up()).is_solid() {
        blocks.push(target.up());
    }
    blocks.push(target);
    blocks
}

/// What block `p`, one of `order_blocks`, becomes when the order is done: the ramp for a ramp
/// order's target, the ladder block for a ladder level (`BlockKind::cut_into` its material), the same
/// block smooth for a wall or a floor smoothed, air
/// otherwise (a felled tree's cell is air already: the order changes no block).
pub(in crate::sim) fn block_after(world: &World, p: Pos, target: Pos, kind: OrderKind) -> Block {
    match (kind, kind.ramp()) {
        (OrderKind::Fill, _) => Block::smooth(BlockKind::Rock, None),
        (OrderKind::BuildWind(w), _) if p == target => Block::wind(BlockKind::Rock, w),
        (OrderKind::Wind(w), _) if p == target => Block::wind(world.get(p).cut_into(), w),
        (OrderKind::Build(rise), _) if p == target => Block::step(BlockKind::Rock, rise),
        (OrderKind::Step(rise), _) if p == target => Block::step(world.get(p).cut_into(), rise),
        (_, Some(rise)) if p == target => Block::ramp(world.get(p).cut_into(), rise),
        (OrderKind::Ladder(wall), _) if p == target => Block::ladder(world.get(p).cut_into(), wall),
        (OrderKind::Smooth, _) => world.block(p).with_smooth_sides(None),
        (OrderKind::SmoothFloor, _) => world.block(p).with_smooth_floor(),
        _ => Block::AIR,
    }
}

/// Cells a dwarf can do an order from, standing there now and still in `after`, the world with
/// the order done. Digs and felling: `dig_spots` (a tree's cell is the target). A ladder level:
/// those, and the cell on top of it (he carves the ladder on down under his feet). A wall to smooth:
/// the cells beside it on its level (`beside_wall`); a floor, those beside the cell on it. Ramps: the
/// cell next to the target from which he walks onto the new ramp afterwards, by its low end for
/// a ramp up (onto it, going up) and by its high end for a ramp down (onto it, going down), any side for stairs; a
/// floor, or a ramp leading on in the same line.
pub fn order_spots(world: &World, after: &World, target: Pos, kind: OrderKind) -> Vec<Pos> {
    let (side, onto) = match kind {
        OrderKind::Dig | OrderKind::DigDown | OrderKind::Fell => return dig_spots(world, target),
        OrderKind::Fill
        | OrderKind::Build(_)
        | OrderKind::Wind(_)
        | OrderKind::BuildWind(_)
        | OrderKind::TakeLadder => {
            let mut spots = dig_spots(world, target);
            // A ladder's level is walled up from the one over it too.
            spots.extend(world.is_ladder(target).then_some(target.up()));
            spots.retain(|&q| world.is_standable(q) && after.is_standable(q));
            return spots;
        }
        OrderKind::BringDown => {
            let mut spots = dig_spots(world, target);
            spots.extend(
                floor_under(world, target)
                    .into_iter()
                    .filter(|&q| world.is_standable(q)),
            );
            return spots;
        }
        OrderKind::Ladder(_) => {
            let on = target.up();
            let mut spots = dig_spots(world, target);
            if world.is_standable(on) && after.is_standable(on) {
                spots.push(on);
            }
            return spots;
        }
        OrderKind::Smooth => return beside_wall(world, target),
        OrderKind::SmoothFloor => return beside_wall(world, target.up()),
        OrderKind::Step(_) => {
            return beside(world, target, kind)
                .filter(|&q| {
                    world.is_standable(q)
                        && after.is_standable(q)
                        && move_between(after, q, target).is_some()
                })
                .collect();
        }
        OrderKind::RampUp(rise) => (rise.opposite(), MoveKind::RampUp),
        OrderKind::RampDown(rise) => (rise, MoveKind::RampDown),
    };
    [0, 1, -1]
        .into_iter()
        .map(|dy| side.step(target, dy))
        .filter(|&q| {
            world.is_standable(q)
                && after.is_standable(q)
                && move_between(after, q, target) == Some(onto)
        })
        .collect()
}
