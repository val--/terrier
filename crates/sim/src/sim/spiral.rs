//! Spiral stairs (`Access::Spiral`): 2 by 2 cells round a post, half a turn a level (`Shape::Wind`), clockwise going up. In a room they
//! go from its floor through its ceiling to the floor above; alone, a stairwell (a "room" of 2 by 2), from its lowest level to its highest.
//! One steps on and off at each level, where its treads are level with the ground beside them (`Wind::opens`).
//!
//! Those of before were flights round a pillar of rock, 3 by 3 (`old_wind`): they stay where they were dug, and none is made any more.

use std::collections::BTreeSet;

use super::dug::{Scratch, in_the_room_one_by_one};
use super::rooms::{
    Access, Found, RoomAccess, RoomError, RoomPlan, RoomWish, entered_high, in_box,
};
use super::tasks::manhattan;
use super::trap::{do_orders, stays_joined, undo_orders};
use super::{DigError, OrderKind, Sim, check_blocks};
use crate::path::Reach;
use crate::world::{Dir, Pos, Wind, World};

/// The least and the most levels of a stairwell alone.
pub const WELL_HEIGHTS: (i32, i32) = (2, 40);
/// How many levels over a room its spiral looks for a floor to come out on; none: on the first over its ceiling.
const FINDS: i32 = 3;
/// The levels over its room's top one where a spiral may come out.
pub(super) const CLIMBS: std::ops::RangeInclusive<i32> = 2..=MOST_UP;
/// The highest over it one may be asked to come out (`RoomWish::up`).
const MOST_UP: i32 = 16;

/// The cells round the post, from the one with the least x and z, clockwise, and the way from each to the next.
const CELLS: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
const WAYS: [Dir; 4] = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];

/// Whether a box is a stairwell's: the spiral alone, no room round it.
pub fn is_well(low: Pos, high: Pos) -> bool {
    (high.x - low.x, high.z - low.z) == (1, 1)
}

/// A spiral, laid out.
pub(super) struct Winding {
    /// From the lowest, two a level.
    pub(super) treads: Vec<(Pos, Wind)>,
    /// The cells one steps off to: beside its foot, under its own treads, then at the end of each level.
    pub(super) landings: Vec<Pos>,
}

/// On the 2 by 2 cells from `foot`, the one with the least x and z, up to level `top`, from the cell `start` of `CELLS`.
pub(super) fn wind(foot: Pos, top: i32, start: usize) -> Winding {
    let count = 2 * (top - foot.y) as usize;
    let cell = |k: usize, y: i32| foot.offset(CELLS[k % 4].0, y, CELLS[k % 4].1);
    let treads: Vec<(Pos, Wind)> = (0..count)
        .map(|j| {
            let wind = Wind {
                way: WAYS[(start + j) % 4],
                high: j % 2 == 1,
            };
            (cell(start + j, j as i32 / 2), wind)
        })
        .collect();
    let ends = (treads.iter())
        .filter(|(_, w)| w.high)
        .map(|&(p, w)| w.enters().step(p, 1));
    let landings = std::iter::once(cell(start + 3, 0)).chain(ends).collect();
    Winding { treads, landings }
}

impl Winding {
    /// The two cells of its lowest level under its treads: one walks in there to its foot.
    fn under(&self) -> [Pos; 2] {
        let foot = self.landings[0];
        let (_, w) = self.treads[0];
        [foot, w.way.step(foot, 0)]
    }
}

/// The spiral the cell `p` is a tread of, from its lowest.
pub fn spiral_at(world: &World, p: Pos) -> Option<Vec<Pos>> {
    let mut at = (p, world.wind(p)?);
    let before = |(p, w): (Pos, Wind)| {
        let wind = Wind {
            way: w.way.anticlockwise(),
            high: !w.high,
        };
        let q = wind.way.opposite().step(p, -(wind.high as i32));
        (world.wind(q) == Some(wind)).then_some((q, wind))
    };
    while let Some(q) = before(at) {
        at = q;
    }
    let mut treads = vec![at.0];
    loop {
        let (q, w) = at.1.next(at.0);
        if world.wind(q) != Some(w) {
            return Some(treads);
        }
        at = (q, w);
        treads.push(q);
    }
}

/// The access of a winding on `foot`.
pub(super) fn wound(w: &Winding, foot: Pos) -> RoomAccess {
    let top = *w.landings.last().expect("one at least");
    RoomAccess {
        kind: Access::Spiral,
        foot,
        blocks: (w.treads.iter().map(|t| t.0)).chain([top]).collect(),
        rises: w.treads.iter().map(|t| t.1.way).collect(),
        landings: w.landings.clone(),
    }
}

/// Whether the cell `p` is of a spiral, its treads or the open air over them; of one of before, its pillar or round it.
pub(super) fn winds_through(world: &World, p: Pos) -> bool {
    world.wind(p).is_some()
        || world.wind(p.down()).is_some()
        || (-1..=1).any(|dz| {
            (-1..=1).any(|dx| {
                is_pillar(world, p.offset(dx, 0, dz)) || is_pillar(world, p.offset(dx, -1, dz))
            })
        })
}

/// Whether a spiral from below comes up through the floor at the cell `p`: a tread right under it, or the open air over one or under one
/// of the same spiral.
pub(super) fn climbs_into(world: &World, p: Pos) -> bool {
    let under = p.down();
    let comes_up = |q: Pos| spiral_at(world, q).is_some_and(|t| t.iter().any(|q| q.y == under.y));
    world.wind(under).is_some()
        || (world.is_air(under) && [under.down(), p].into_iter().any(comes_up))
}

/// Whether the winding parts the floor of the room from `low` to `high`: some of it is out of reach from the rest.
/// Only the floor near it is looked at: past that, a room is all one, however large (it is asked of every place in it).
fn parts(low: Pos, high: Pos, w: &Winding) -> bool {
    let near = [w.treads[0].0, w.treads[1].0, w.landings[0]];
    let (xs, zs) = (near.map(|p| p.x), near.map(|p| p.z));
    let ends = |of: [i32; 3]| {
        let (least, most) = (of.iter().min(), of.iter().max());
        (least.expect("three") - 2, most.expect("three") + 2)
    };
    let ((west, east), (north, south)) = (ends(xs), ends(zs));
    let low = Pos::new(low.x.max(west), low.y, low.z.max(north));
    let high = Pos::new(high.x.min(east), high.y, high.z.min(south));
    parts_all(low, high, w)
}

/// `parts`, the whole floor looked at.
fn parts_all(low: Pos, high: Pos, w: &Winding) -> bool {
    let floor: BTreeSet<Pos> = (low.z..=high.z)
        .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)))
        .filter(|p| w.treads[..2].iter().all(|t| t.0 != *p))
        .collect();
    let mut seen = BTreeSet::from([w.landings[0]]);
    let mut next = vec![w.landings[0]];
    while let Some(p) = next.pop() {
        for q in Dir::ALL.map(|d| d.step(p, 0)) {
            if floor.contains(&q) && seen.insert(q) {
                next.push(q);
            }
        }
    }
    seen.len() < floor.len()
}

/// Whether a spiral carved leaves in one piece the ground dwarves walk on: where it comes out it opens the floor.
/// `scratch`: a copy of the world.
pub(super) fn leaves_joined(
    scratch: &mut World,
    carved: &[(Pos, OrderKind)],
    reaches: &[Reach],
) -> bool {
    let mut undo = Vec::new();
    do_orders(scratch, carved, &mut undo);
    let changed: Vec<Pos> = undo.iter().map(|&(p, _)| p).collect();
    let joined = (reaches.iter()).all(|r| stays_joined(scratch, &changed, r));
    undo_orders(scratch, &mut undo);
    joined
}

impl Sim {
    /// The orders of this winding from the foot up, then the digs `open` and the one of its last landing: a tread is carved in rock, built in
    /// the open, left when it is there. `None` when it cannot be.
    fn winds(
        &self,
        w: &Winding,
        open: &[Pos],
        going: &BTreeSet<Pos>,
    ) -> Option<Vec<(Pos, OrderKind)>> {
        let world = &self.world;
        let holds = |p: Pos| world.is_full(p) && !going.contains(&p);
        let last = *w.landings.last()?;
        let ends = [w.landings[0], w.treads[0].0, w.treads[1].0, last];
        if !ends.iter().all(|p| holds(p.down())) {
            return None;
        }
        let mut orders = Vec::new();
        for &(p, wind) in &w.treads {
            if world.wind(p) == Some(wind) && !going.contains(&p) {
                continue; // there already
            }
            let kind = if world.is_full(p) {
                OrderKind::Wind(wind)
            } else {
                OrderKind::BuildWind(wind)
            };
            if going.contains(&p)
                || going.contains(&p.up())
                || check_blocks(world, p, kind).is_err()
            {
                return None;
            }
            orders.push((p, kind));
        }
        // Its top level open all round its post: the corners it does not wind through there.
        let top = w.treads[0].0.offset(0, last.y - w.treads[0].0.y, 0);
        let (px, pz) = w.treads[0].1.post();
        let round = [(0, 0), (px, 0), (0, pz), (px, pz)].map(|(dx, dz)| top.offset(dx, 0, dz));
        let round = round.into_iter().filter(|&p| {
            world.is_full(p)
                && world.is_full(p.up())
                && !going.contains(&p)
                && check_blocks(world, p, OrderKind::Dig).is_ok()
                && !w.treads.iter().any(|t| t.0 == p.down())
        });
        let round: Vec<Pos> = round.collect();
        for &p in open.iter().chain([&last]).chain(&round) {
            if going.contains(&p) {
                return None;
            }
            if world.is_full(p) {
                check_blocks(world, p, OrderKind::Dig).ok()?;
                orders.push((p, OrderKind::Dig));
            } else if !world.is_floor(p) || (p == last && !world.is_standable(p)) {
                return None;
            }
        }
        Some(orders)
    }

    /// A stairwell from `low` to `high`, 2 by 2: its ends on ways dwarves walk where they can be, then as many of the levels between
    /// as can be.
    pub(super) fn check_well(
        &self,
        low: Pos,
        high: Pos,
        going: &BTreeSet<Pos>,
        reaches: &[Reach],
    ) -> Result<RoomPlan, RoomError> {
        if !(WELL_HEIGHTS.0..=WELL_HEIGHTS.1).contains(&(high.y - low.y + 1)) {
            return Err(RoomError::Height);
        }
        for p in [low, high] {
            if !self.world.in_bounds(p) {
                return Err(RoomError::Block(p, DigError::OutOfBounds));
            }
        }
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let mut windings: Vec<_> = (0..4)
            .map(|k| (k, wind(low, high.y, k)))
            .filter_map(|(k, w)| {
                let carved = self.winds(&w, &w.under(), going)?;
                (carved.iter().all(|(_, kind)| !kind.builds())).then_some((k, w, carved))
            })
            .collect();
        windings.sort_by_key(|(k, w, _)| {
            let foot = (w.under().iter())
                .flat_map(|&p| Dir::ALL.map(|d| d.step(p, 0)))
                .chain(w.under())
                .any(walked);
            let shut = w.landings[1..].iter().filter(|&&p| !walked(p)).count();
            let last = w.landings.last().is_some_and(|&p| walked(p));
            (u8::from(!foot) + u8::from(!last), shut, *k)
        });
        let mut scratch = self.world.clone();
        let (access, carved) = (windings.into_iter())
            .map(|(_, w, carved)| (wound(&w, low), carved))
            .find(|(_, carved)| leaves_joined(&mut scratch, carved, reaches))
            .ok_or(RoomError::NoSpiral)?;
        Ok(RoomPlan {
            steps: carved.into_iter().map(|(p, kind)| (p, kind, 0)).collect(),
            access: Some(access),
            way_in: None,
            more: Vec::new(),
            shut: false,
        })
    }

    /// The spiral of a room from `low` to `high`, through its ceiling: up to a floor already there over it (`FINDS`), or to the first level
    /// over the ceiling. Nearest to `at`, or to the middle of the room; then one that finds a floor, then one that
    /// stands before no way in.
    pub(super) fn room_spiral(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        going: &BTreeSet<Pos>,
        old: &BTreeSet<(i32, i32)>,
        reaches: &[Reach],
    ) -> Result<Found, RoomError> {
        let world = &self.world;
        let at = wish.at;
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let high_up = entered_high(low, high, reaches);
        let (mut windings, mut cut_off) = (Vec::new(), false);
        let feet =
            (low.z..high.z).flat_map(|z| (low.x..high.x).map(move |x| Pos::new(x, low.y, z)));
        let on_old = |p: &Pos| {
            CELLS
                .iter()
                .any(|&(x, z)| old.contains(&(p.x + x, p.z + z)))
        };
        for foot in feet.filter(|p| !on_old(p)) {
            for k in 0..4 {
                let first = high.y + 2;
                // As high as asked, or as the rock over the room goes: nothing is built in the open.
                let rock = |top: &i32| {
                    let over = |p: Pos| p.y <= high.y || world.is_full(p);
                    wind(foot, *top, k).treads.iter().all(|&(p, _)| over(p))
                };
                let most = high.y + wish.up.clamp(2, MOST_UP);
                let asked = (wish.up > 0).then(|| (first..=most).rev().find(rock).unwrap_or(first));
                let finds = asked.map_or(first..first + FINDS, |top| top..top + 1);
                let top = finds.into_iter().find(|&top| {
                    world.is_floor(*wind(foot, top, k).landings.last().expect("one at least"))
                });
                let height = top.or(asked).unwrap_or(first);
                let w = wind(foot, height, k);
                if !rock(&height) || parts(low, high, &w) {
                    continue;
                }
                let Some(carved) = self.winds(&w, &[], going) else {
                    continue;
                };
                if high_up && !w.landings[1..].iter().any(|&p| walked(p)) {
                    cut_off = true;
                    continue;
                }
                let bars = (w.treads.iter())
                    .filter(|(p, _)| p.y <= high.y)
                    .flat_map(|&(p, wind)| {
                        Dir::ALL
                            .into_iter()
                            .filter(move |&d| !wind.opens(d, 0))
                            .map(move |d| d.step(p, 0))
                    })
                    .any(|q| !in_box(low, high, q) && walked(q));
                let far = match at {
                    Some(at) => 2 * manhattan(at, foot),
                    None => {
                        (2 * foot.x + 1 - low.x - high.x).unsigned_abs()
                            + (2 * foot.z + 1 - low.z - high.z).unsigned_abs()
                    }
                };
                let lost = top.is_none();
                let key = (at.map(|_| far), lost, bars, far, k, foot.z, foot.x);
                windings.push((key, w, foot, carved));
            }
        }
        windings.sort_by_key(|(key, ..)| *key);
        let mut scratch: Scratch = None;
        let (w, access, carved) = (windings.into_iter())
            .find_map(|(_, w, foot, carved)| {
                let world = scratch.get_or_insert_with(|| world.clone());
                let builds = carved.iter().any(|(_, kind)| kind.builds());
                let can_be =
                    !builds || in_the_room_one_by_one(world, (low, high), &[], &carved, reaches);
                (can_be && leaves_joined(world, &carved, reaches))
                    .then(|| (wound(&w, foot), w, carved))
            })
            .map(|(access, w, carved)| (w, access, carved))
            .ok_or(if cut_off {
                RoomError::StairsCutOff
            } else {
                RoomError::NoSpiral
            })?;
        let kept = w.treads.iter().flat_map(|&(p, _)| [p, p.up()]).collect();
        Ok((Some(access), carved, kept))
    }

    /// The orders that take the spiral `access` of the room from `low` to `high` away once `before` is done, from its top, and close the ceiling
    /// over it. `None` when that would shut someone off, or leave a shaft open over the room: it stays then.
    pub(super) fn unwind(
        &self,
        low: Pos,
        high: Pos,
        access: &RoomAccess,
        before: &[(Pos, OrderKind)],
        reaches: &[Reach],
    ) -> Option<Vec<(Pos, OrderKind)>> {
        let top = access.landings.last()?;
        if top.y != high.y + 2 {
            return None;
        }
        let treads = access.blocks[..access.rises.len()].iter().rev();
        let mut orders: Vec<_> = treads.map(|&p| (p, OrderKind::Dig)).collect();
        // The nearest to where one stands on the level over it last.
        let mut hole =
            CELLS.map(|(x, z)| Pos::new(access.foot.x + x, top.y - 1, access.foot.z + z));
        hole.sort_by_key(|p| std::cmp::Reverse(manhattan(*p, *top)));
        orders.extend(hole.map(|p| (p, OrderKind::Fill)));
        let mut world = self.world.clone();
        let mut after = before.to_vec();
        after.extend(&orders);
        (in_the_room_one_by_one(&mut world, (low, high), before, &orders, reaches)
            && leaves_joined(&mut world, &after, reaches))
        .then_some(orders)
    }
}

/// The corners round the pillar of a spiral of before.
const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];

/// A spiral of before: one flight a level (`Shape::Step`) in the middle of each side of 3 by 3 cells, a landing on each corner, the rock left
/// under them.
pub(super) struct OldWinding {
    pub(super) flights: Vec<(Pos, Dir)>,
    pub(super) landings: Vec<Pos>,
}

/// Round `foot` (the pillar's cell on the lowest level) up to level `top`, from the corner `start`, to the
/// right or to the left.
pub(super) fn old_wind(foot: Pos, top: i32, start: usize, left: bool) -> OldWinding {
    let count = (top - foot.y) as usize;
    let corner = |j: usize| {
        let k = if left {
            start + 4 * count - j
        } else {
            start + j
        } % 4;
        let (dx, dz) = CORNERS[k];
        (k, foot.offset(dx, j as i32, dz))
    };
    let landings = (0..=count).map(|j| corner(j).1).collect();
    let flights = (0..count)
        .map(|j| {
            let (k, at) = corner(j);
            let rise = if left {
                WAYS[(k + 3) % 4].opposite()
            } else {
                WAYS[k]
            };
            (rise.step(at, 0), rise)
        })
        .collect();
    OldWinding { flights, landings }
}

/// Whether the block `p` is the pillar of a spiral of before: a flight runs past it on one side, and the next or the one before on the next side.
/// A landing has two flights beside it too, but they come up to it or leave it.
pub fn is_pillar(world: &World, p: Pos) -> bool {
    let past = |side: Dir, dy: i32| {
        let q = side.step(p, dy);
        world.is_step(q)
            && (world.ramp(q)).is_some_and(|rise| rise != side && rise != side.opposite())
    };
    world.is_full(p)
        && (0..4).any(|k| {
            past(WAYS[k], 0)
                && [1, 3].into_iter().any(|turn| {
                    let next = WAYS[(k + turn) % 4];
                    past(next, 1) || past(next, -1)
                })
        })
}

/// Whether a flight of stairs comes up to the cell `p`: the block under it holds its landing.
pub fn is_landing(world: &World, p: Pos) -> bool {
    Dir::ALL.into_iter().any(|d| {
        let q = d.opposite().step(p, -1);
        world.is_step(q) && world.ramp(q) == Some(d)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_is_parted_near_the_spiral_or_not_at_all() {
        let low = Pos::new(3, 2, 5);
        let mut parted = 0;
        for (x, z) in (1..9).flat_map(|x| (1..9).map(move |z| (x, z))) {
            let high = low.offset(x, 3, z);
            for foot in (0..x).flat_map(|i| (0..z).map(move |k| low.offset(i, 0, k))) {
                for start in 0..4 {
                    let w = wind(foot, high.y + 2, start);
                    let all = parts_all(low, high, &w);
                    assert_eq!(parts(low, high, &w), all, "{foot:?} in {low:?}..{high:?}");
                    parted += i32::from(all);
                }
            }
        }
        assert!(parted > 0, "some do part it");
    }
}
