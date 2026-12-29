//! Spiral stairs (`Access::Spiral`): 3 by 3 cells round a pillar, a quarter turn a level. A flight (`Shape::Step`) lies in
//! the middle of each side, a landing on each corner; the rock left under them holds them. In a room they go from its floor through
//! its ceiling to the floor above; alone, a stairwell (a "room" of 3 by 3), from its lowest level to its highest.

use std::collections::BTreeSet;

use super::rooms::{Access, Found, RoomAccess, RoomError, RoomPlan, entered_high, in_box};
use super::tasks::manhattan;
use super::trap::{do_orders, stays_joined, undo_orders};
use super::{DigError, OrderKind, Sim, check_blocks};
use crate::path::Reach;
use crate::world::{Dir, Pos, World};

/// The least and the most levels of a stairwell alone.
pub const WELL_HEIGHTS: (i32, i32) = (2, 40);
/// How many levels over a room its spiral looks for a floor to come out on; none: on the first over its ceiling.
const FINDS: i32 = 3;

/// The corners round the pillar, and the way from each to the next.
const CORNERS: [(i32, i32); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
const WAYS: [Dir; 4] = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];

/// Whether a box is a stairwell's: the spiral alone, no room round it.
pub fn is_well(low: Pos, high: Pos) -> bool {
    (high.x - low.x, high.z - low.z) == (2, 2)
}

/// One way to wind round a pillar.
struct Winding {
    /// From the lowest, one a level, with the way each rises.
    flights: Vec<(Pos, Dir)>,
    /// The cells before each flight and after the last, one a level.
    landings: Vec<Pos>,
    /// The rock left: the pillar, and the block under each flight and landing, open under it.
    mass: BTreeSet<Pos>,
}

/// Round `foot` (the pillar's cell on the lowest level) up to level `top`, from the corner `start`, to the
/// right or to the left.
fn wind(foot: Pos, top: i32, start: usize, left: bool) -> Winding {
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
    let landings: Vec<Pos> = (0..=count).map(|j| corner(j).1).collect();
    let flights: Vec<(Pos, Dir)> = (0..count)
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
    let mut mass: BTreeSet<Pos> = (0..top - foot.y).map(|y| foot.offset(0, y, 0)).collect();
    for (j, p) in
        (flights.iter().map(|f| f.0).enumerate()).chain(landings.iter().copied().enumerate())
    {
        if j > 0 {
            mass.insert(p.down());
        }
    }
    Winding {
        flights,
        landings,
        mass,
    }
}

/// Whether the block `p` is the pillar of a spiral: a flight runs past it on one side, and the next or the one before on the next side.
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

/// Whether the cell `p` is of a spiral, its pillar or round it.
pub(super) fn winds_through(world: &World, p: Pos) -> bool {
    (-1..=1).any(|dz| {
        (-1..=1).any(|dx| {
            is_pillar(world, p.offset(dx, 0, dz)) || is_pillar(world, p.offset(dx, -1, dz))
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

/// Whether the winding parts the floor of the room from `low` to `high`: some of it is out of reach from the rest.
fn parts(low: Pos, high: Pos, w: &Winding) -> bool {
    let floor: BTreeSet<Pos> = (low.z..=high.z)
        .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)))
        .filter(|p| !w.mass.contains(p) && *p != w.flights[0].0)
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
fn leaves_joined(scratch: &mut World, carved: &[(Pos, OrderKind)], reaches: &[Reach]) -> bool {
    let mut undo = Vec::new();
    do_orders(scratch, carved, &mut undo);
    let changed: Vec<Pos> = undo.iter().map(|&(p, _)| p).collect();
    let joined = (reaches.iter()).all(|r| stays_joined(scratch, &changed, r));
    undo_orders(scratch, &mut undo);
    joined
}

impl Sim {
    /// Whether this winding can be carved: its rock there, its flights and landings to dig or, for landings, open already.
    fn winds(&self, w: &Winding, going: &BTreeSet<Pos>) -> bool {
        let world = &self.world;
        let holds = |p: Pos| world.is_full(p) && !going.contains(&p);
        let foot = w.landings[0];
        w.mass.iter().all(|&p| holds(p))
            && holds(foot.down())
            && holds(w.flights[0].0.down())
            && w.flights.iter().all(|&(p, rise)| {
                holds(p)
                    && !going.contains(&p.up())
                    && check_blocks(world, p, OrderKind::Step(rise)).is_ok()
            })
            && w.landings.iter().all(|&p| {
                !going.contains(&p)
                    && (world.is_floor(p) || check_blocks(world, p, OrderKind::Dig).is_ok())
            })
    }

    /// The access of a winding round `foot`, its orders from the foot up.
    fn wound(&self, w: &Winding, foot: Pos) -> (RoomAccess, Vec<(Pos, OrderKind)>) {
        let mut carved = Vec::new();
        for (j, &p) in w.landings.iter().enumerate() {
            if self.world.is_full(p) {
                carved.push((p, OrderKind::Dig));
            }
            carved.extend(
                w.flights
                    .get(j)
                    .map(|&(p, rise)| (p, OrderKind::Step(rise))),
            );
        }
        let top = *w.landings.last().expect("one at least");
        let access = RoomAccess {
            kind: Access::Spiral,
            foot,
            blocks: (w.flights.iter().map(|f| f.0)).chain([top]).collect(),
            rises: w.flights.iter().map(|f| f.1).collect(),
            landings: w.landings.clone(),
        };
        (access, carved)
    }

    /// Whether dwarves walk on the cell `p`, or beside it out of the 3 by 3 round `foot`.
    fn comes_out(p: Pos, foot: Pos, reaches: &[Reach]) -> bool {
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        walked(p)
            || (Dir::ALL.iter().map(|d| d.step(p, 0)))
                .any(|q| (q.x - foot.x).abs().max((q.z - foot.z).abs()) > 1 && walked(q))
    }

    /// A stairwell from `low` to `high`, 3 by 3: its landings at both ends on ways dwarves walk where they
    /// can be, then as many of the others as can be.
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
        let foot = low.offset(1, 0, 1);
        let mut windings: Vec<_> = (0..8)
            .map(|k| (k, wind(foot, high.y, k % 4, k > 3)))
            .filter(|(_, w)| self.winds(w, going))
            .collect();
        windings.sort_by_key(|(k, w)| {
            let out = |p: &Pos| Self::comes_out(*p, foot, reaches);
            let ends = [w.landings.first(), w.landings.last()];
            let shut = ends.into_iter().flatten().filter(|p| !out(p)).count();
            (shut, w.landings.iter().filter(|p| !out(p)).count(), *k)
        });
        let mut scratch = self.world.clone();
        let (access, carved) = (windings.iter())
            .map(|(_, w)| self.wound(w, foot))
            .find(|(_, carved)| leaves_joined(&mut scratch, carved, reaches))
            .ok_or(RoomError::NoSpiral)?;
        Ok(RoomPlan {
            steps: carved.into_iter().map(|(p, kind)| (p, kind, 0)).collect(),
            access: Some(access),
        })
    }

    /// The spiral of a room from `low` to `high`, through its ceiling: up to a floor already there over it (`FINDS`), or to the first level
    /// over the ceiling. Nearest to `at`, or to the middle of the room; then one that finds a floor, then one that
    /// stands before no way in.
    pub(super) fn room_spiral(
        &self,
        low: Pos,
        high: Pos,
        at: Option<Pos>,
        going: &BTreeSet<Pos>,
        reaches: &[Reach],
    ) -> Result<Found, RoomError> {
        let world = &self.world;
        let walked = |p: Pos| reaches.iter().any(|r| r.contains(p));
        let high_up = entered_high(low, high, reaches);
        let (mut windings, mut cut_off) = (Vec::new(), false);
        let feet = (low.z + 1..high.z)
            .flat_map(|z| (low.x + 1..high.x).map(move |x| Pos::new(x, low.y, z)));
        for foot in feet {
            for k in 0..8 {
                let winding = |top: i32| wind(foot, top, k % 4, k > 3);
                let first = high.y + 2;
                let top = (first..first + FINDS).find(|&top| {
                    world.is_floor(*winding(top).landings.last().expect("one at least"))
                });
                let w = winding(top.unwrap_or(first));
                let entry = w.landings[0];
                // From the room's floor, one steps to its foot.
                let opens = (Dir::ALL.iter().map(|d| d.step(entry, 0))).any(|q| {
                    in_box(low, high, q) && (q.x - foot.x).abs().max((q.z - foot.z).abs()) > 1
                });
                if !opens || !self.winds(&w, going) || parts(low, high, &w) {
                    continue;
                }
                if high_up
                    && !w
                        .landings
                        .iter()
                        .any(|&p| Self::comes_out(p, foot, reaches))
                {
                    cut_off = true;
                    continue;
                }
                let bars = (w.mass.iter())
                    .flat_map(|&p| Dir::ALL.map(|d| d.step(p, 0)))
                    .any(|q| q.y <= high.y && !in_box(low, high, q) && walked(q));
                let far = match at {
                    Some(at) => 2 * manhattan(at, foot),
                    None => {
                        (2 * foot.x - low.x - high.x).unsigned_abs()
                            + (2 * foot.z - low.z - high.z).unsigned_abs()
                    }
                };
                let lost = top.is_none();
                let key = (at.map(|_| far), lost, bars, far, k, foot.z, foot.x);
                windings.push((key, w, foot));
            }
        }
        windings.sort_by_key(|(key, _, _)| *key);
        let mut scratch = world.clone();
        let (w, (access, carved)) = (windings.into_iter())
            .map(|(_, w, foot)| {
                let wound = self.wound(&w, foot);
                (w, wound)
            })
            .find(|(_, (_, carved))| leaves_joined(&mut scratch, carved, reaches))
            .ok_or(if cut_off {
                RoomError::StairsCutOff
            } else {
                RoomError::NoSpiral
            })?;
        let mut kept = w.mass;
        kept.extend(w.flights.iter().flat_map(|&(p, _)| [p, p.up()]));
        kept.extend(w.landings);
        Ok((Some(access), carved, kept))
    }
}
