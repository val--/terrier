//! Rooms dug already: which one a cell is in, read from the blocks (`Sim::room_at`), so it can be ordered again, larger or with
//! another access; and the stones that access takes where the rock is gone (`Sim::laid`).

use std::collections::BTreeSet;

use super::rooms::{Access, RoomAccess, goes_through, in_box, wall_cells};
use super::spiral::{CLIMBS, is_landing, is_pillar, old_wind, spiral_at, wind, wound};
use super::tasks::{dig_spots, manhattan};
use super::trap::{do_orders, undo_orders};
use super::{OrderKind, ROOM_HEIGHTS, Sim, check_blocks};
use crate::path::{Reach, moves};
use crate::world::{Dir, Pos, World};

/// The farthest a room's walls are looked for from a cell of it.
const FAR: i32 = 24;

/// A room as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DugRoom {
    pub low: Pos,
    pub high: Pos,
    /// The way up to its top level, when it has one whole.
    pub access: Option<RoomAccess>,
}

/// Whether the block `p` of a room whose top level is `top` holds stairs of it, or the landing they come up to.
pub(super) fn bears(world: &World, p: Pos, top: i32) -> bool {
    (p.y..=top + 2)
        .map(|y| Pos::new(p.x, y, p.z))
        .find(|&q| !world.is_full(q))
        .is_some_and(|q| world.is_step(q) || (is_landing(world, q) && !world.is_ladder(q)))
        || is_pillar(world, p)
}

/// A scratch copy of the world, made when it is first needed.
pub(super) type Scratch = Option<World>;

impl Sim {
    /// The room dug round the cell `cell`: the largest box of open cells, stairs of its own included, on the floor
    /// under it; the squarer of two as large. `None` for a wall, a gallery one cell wide or open ground.
    pub fn room_at(&self, cell: Pos) -> Option<DugRoom> {
        let world = &self.world;
        let open = |p: Pos| world.is_air(p) && world.is_roofed(p) && self.known.contains(p);
        if !open(cell) && !world.is_step(cell) && world.wind(cell).is_none() {
            return None;
        }
        let floor = |p: Pos| {
            let mut at = p;
            while open(at.down()) {
                at = at.down();
            }
            let under = at.down();
            (open(p) && world.is_full(under) && !bears(world, under, at.y)).then_some(at)
        };
        // On its stairs or over them, a cell beside them.
        let mut near: Vec<(i32, i32)> = (-2..=2)
            .flat_map(|dz| (-2..=2).map(move |dx| (dx, dz)))
            .collect();
        near.sort_by_key(|&(dx, dz): &(i32, i32)| dx.abs() + dz.abs());
        let at = (near.into_iter()).find_map(|(dx, dz)| floor(cell.offset(dx, 0, dz)))?;
        let top = (at.y..)
            .find(|&y| !open(Pos::new(at.x, y + 1, at.z)))
            .unwrap_or(at.y);
        let part = |p: Pos| {
            open(p)
                || world.is_step(p)
                || world.wind(p).is_some()
                || goes_through(world, p, top)
                || (world.is_full(p) && bears(world, p, p.y + ROOM_HEIGHTS.1))
        };
        // On each row, how far it goes both ways on the column of `at`.
        let run = |z: i32| {
            let go = |way: i32| {
                (0..FAR)
                    .take_while(|k| part(Pos::new(at.x + way * k, at.y, z)))
                    .count() as i32
            };
            let (east, west) = (go(1), go(-1));
            (east > 0).then_some((at.x - west + 1, at.x + east - 1))
        };
        let rows = |way: i32| {
            let mut wide = (i32::MIN, i32::MAX);
            (0..FAR)
                .map_while(|k| run(at.z + way * k))
                .map(|(a, b)| {
                    wide = (wide.0.max(a), wide.1.min(b));
                    wide
                })
                .collect::<Vec<_>>()
        };
        let (south, north) = (rows(1), rows(-1));
        let (_, low, far) = (south.iter().enumerate())
            .flat_map(|(s, a)| (north.iter().enumerate()).map(move |(n, b)| (s, n, a, b)))
            .map(|(s, n, a, b)| {
                let (x0, x1) = (a.0.max(b.0), a.1.min(b.1));
                let (z0, z1) = (at.z - n as i32, at.z + s as i32);
                let (w, d) = (x1 - x0 + 1, z1 - z0 + 1);
                let size = w * d * w.min(d);
                (size, Pos::new(x0, at.y, z0), Pos::new(x1, at.y, z1))
            })
            .max_by_key(|&(size, low, _)| (size, std::cmp::Reverse(low)))?;
        if far.x == low.x || far.z == low.z {
            return None;
        }
        let whole =
            |y: i32| (low.z..=far.z).all(|z| (low.x..=far.x).all(|x| part(Pos::new(x, y, z))));
        let levels = (1..ROOM_HEIGHTS.1).take_while(|k| whole(low.y + k)).count() as i32;
        let high = Pos::new(far.x, low.y + levels, far.z);
        Some(DugRoom {
            low,
            high,
            access: self.room_access(low, high),
        })
    }

    /// All the rooms dug (`room_at`), none over another, the lowest first.
    pub fn dug_rooms(&self) -> Vec<DugRoom> {
        let (world, size) = (&self.world, self.world.size());
        let mut rooms: Vec<DugRoom> = Vec::new();
        for y in 1..size.y {
            for z in 0..size.z {
                for x in 0..size.x {
                    let p = Pos::new(x, y, z);
                    if !world.is_air(p) || !world.is_full(p.down()) || !world.is_roofed(p) {
                        continue;
                    }
                    if rooms.iter().any(|r| in_box(r.low, r.high, p)) {
                        continue;
                    }
                    let apart = |a: &DugRoom, b: &DugRoom| {
                        a.high.x < b.low.x
                            || b.high.x < a.low.x
                            || a.high.y < b.low.y
                            || b.high.y < a.low.y
                            || a.high.z < b.low.z
                            || b.high.z < a.low.z
                    };
                    if let Some(room) = self.room_at(p)
                        && rooms.iter().all(|r| apart(r, &room))
                    {
                        rooms.push(room);
                    }
                }
            }
        }
        rooms
    }

    /// The access a room from `low` to `high` has already, up to its top level: a ladder, else stairs, else a spiral.
    pub fn room_access(&self, low: Pos, high: Pos) -> Option<RoomAccess> {
        let world = &self.world;
        let up = high.y - low.y;
        let found = |kind, foot, blocks, rises, landings| RoomAccess {
            kind,
            foot,
            blocks,
            rises,
            landings,
        };
        for wall in super::LADDER_WALLS {
            for foot in wall_cells(low, high, wall) {
                let column: Vec<Pos> = (0..=up).map(|k| foot.offset(0, k, 0)).collect();
                if up > 0 && column.iter().all(|&p| world.is_ladder(p)) {
                    return Some(found(Access::Ladder, foot, column, vec![], vec![]));
                }
            }
        }
        // Or through its ceiling.
        let inside = (low.z..=high.z)
            .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)))
            .find(|&p| up > 0 && goes_through(world, p, high.y));
        if let Some(foot) = inside {
            let column = (0..=up).map(|k| foot.offset(0, k, 0)).collect();
            return Some(found(Access::Ladder, foot, column, vec![], vec![]));
        }
        for wall in super::LADDER_WALLS {
            let (dx, dz) = wall.delta();
            for foot in wall_cells(low, high, wall) {
                let door = foot.offset(0, up, 0);
                let flights: Vec<Pos> = (0..up)
                    .map(|i| foot.offset(dx * (i - up), i, dz * (i - up)))
                    .collect();
                if up > 0
                    && world.is_standable(door)
                    && (flights.iter()).all(|&p| world.is_step(p) && world.ramp(p) == Some(wall))
                {
                    let on = world.is_step(door) && world.ramp(door) == Some(wall);
                    let blocks = flights.into_iter().chain([door]).collect();
                    let rises = vec![wall; up as usize + usize::from(on)];
                    return Some(found(Access::Stairs, foot, blocks, rises, vec![]));
                }
            }
        }
        // Its treads are no floor: found by the lowest of them.
        let foot = (low.z..=high.z)
            .flat_map(|z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)))
            .find(|&p| world.wind(p).is_some_and(|w| !w.high));
        if let Some(treads) = foot.and_then(|p| spiral_at(world, p)) {
            let corner = Pos::new(
                treads.iter().map(|p| p.x).min().unwrap_or(low.x),
                low.y,
                treads.iter().map(|p| p.z).min().unwrap_or(low.z),
            );
            let last = treads.last().map_or(low.y, |p| p.y);
            let there = |k: &usize| {
                let w = wind(corner, last + 1, *k);
                w.treads.iter().all(|&(p, t)| world.wind(p) == Some(t))
            };
            if treads[0].y == low.y
                && last > high.y
                && let Some(k) = (0..4).find(there)
            {
                return Some(wound(&wind(corner, last + 1, k), corner));
            }
        }
        for z in low.z + 1..high.z {
            for x in low.x + 1..high.x {
                let foot = Pos::new(x, low.y, z);
                if !is_pillar(world, foot) {
                    continue;
                }
                for top in CLIMBS.map(|k| high.y + k) {
                    for k in 0..8 {
                        let w = old_wind(foot, top, k % 4, k > 3);
                        if (w.flights.iter())
                            .all(|&(p, rise)| world.is_step(p) && world.ramp(p) == Some(rise))
                        {
                            let last = *w.landings.last().expect("one at least");
                            let blocks = (w.flights.iter().map(|f| f.0)).chain([last]).collect();
                            let rises = w.flights.iter().map(|f| f.1).collect();
                            return Some(found(Access::OldSpiral, foot, blocks, rises, w.landings));
                        }
                    }
                }
            }
        }
        None
    }

    /// The orders of stairs from their foot up: `flights` one a level, the blocks `mass` left or laid under them, and
    /// `digs` that open their landings. Each block with rock where it is is left or carved, each open one laid. `None`
    /// when one can be neither.
    pub(super) fn laid(
        &self,
        flights: &[(Pos, Dir)],
        mass: &BTreeSet<Pos>,
        digs: &[Pos],
        going: &BTreeSet<Pos>,
        scratch: &mut Scratch,
    ) -> Option<Vec<(Pos, OrderKind)>> {
        let world = &self.world;
        let mut orders = Vec::new();
        for &p in mass.iter().filter(|&&p| !world.is_full(p)) {
            if world.is_ladder(p) || check_blocks(world, p, OrderKind::Fill).is_err() {
                return None;
            }
            orders.push((p, OrderKind::Fill));
        }
        if mass.iter().any(|p| going.contains(p)) {
            return None;
        }
        let fills = orders.len();
        for &(p, rise) in flights {
            if going.contains(&p) || going.contains(&p.up()) {
                return None;
            }
            let kind = if world.is_full(p) {
                OrderKind::Step(rise)
            } else {
                OrderKind::Build(rise)
            };
            orders.push((p, kind));
        }
        let steps_hold =
            |w: &World| (orders[fills..].iter()).all(|&(p, kind)| check_blocks(w, p, kind).is_ok());
        let hold = if fills == 0 {
            steps_hold(world)
        } else {
            let after = scratch.get_or_insert_with(|| world.clone());
            for &(p, kind) in &orders[..fills] {
                after.set_block(p, super::block_after(world, p, p, kind));
            }
            let hold = steps_hold(after);
            for &(p, _) in &orders[..fills] {
                after.set_block(p, world.block(p));
            }
            hold
        };
        if !hold {
            return None;
        }
        orders.extend(digs.iter().map(|&p| (p, OrderKind::Dig)));
        let flight = |y: i32| flights.iter().map(|f| f.0).find(|f| f.y == y);
        orders.sort_by_key(|&(p, kind)| Lay::default().key(p, kind, flight(p.y)));
        Some(orders)
    }

    /// The `orders` of stairs with stones to lay (`laid`), put in an order in which a dwarf of the room from `low` to `high`
    /// can do them one by one, never shutting ground off, then those that wall up `ladder` when they can be. `None` when there is
    /// no such order. As they are when nothing is to lay.
    pub(super) fn laying_order(
        &self,
        low: Pos,
        high: Pos,
        orders: &[(Pos, OrderKind)],
        reaches: &[Reach],
        scratch: &mut Scratch,
    ) -> Option<Vec<(Pos, OrderKind)>> {
        if !orders.iter().any(|(_, kind)| kind.builds()) {
            return Some(orders.to_vec());
        }
        let world = scratch.get_or_insert_with(|| self.world.clone());
        let flight = |y: i32| {
            (orders.iter())
                .find(|(p, kind)| kind.is_step() && p.y == y)
                .map(|o| o.0)
        };
        Lay::ALL.into_iter().find_map(|lay| {
            let mut sorted = orders.to_vec();
            sorted.sort_by_key(|&(p, kind)| lay.key(p, kind, flight(p.y)));
            one_by_one(world, low, high, &[], &sorted, reaches).then_some(sorted)
        })
    }

    /// The orders that wall the ladder `column` of the room from `low` to `high` up once `before` is done: from its top
    /// down, else from its foot up. `None` when that would shut someone off.
    pub(super) fn wall_up(
        &self,
        low: Pos,
        high: Pos,
        column: &[Pos],
        before: &[(Pos, OrderKind)],
        reaches: &[Reach],
    ) -> Option<Vec<(Pos, OrderKind)>> {
        let mut world = self.world.clone();
        let up: Vec<_> = column.iter().map(|&p| (p, OrderKind::Fill)).collect();
        let down: Vec<_> = up.iter().rev().copied().collect();
        [down, up]
            .into_iter()
            .find(|o| one_by_one(&mut world, low, high, before, o, reaches))
    }
}

/// How the orders of stairs with stones to lay are sorted, level by level: which way does depends on what rock is there.
#[derive(Clone, Copy, Default)]
struct Lay {
    /// The stones the nearest to the level's flight first, laid from where it goes or from the one before; else the farthest first, laid
    /// from the pillar's place.
    near: bool,
    /// The flight before them, when it is carved in rock: to stand there.
    flight_first: bool,
    /// A landing dug from the level under it, to stand there sooner.
    dig_ahead: bool,
}

impl Lay {
    const ALL: [Lay; 8] = {
        let mut all = [Lay {
            near: false,
            flight_first: false,
            dig_ahead: false,
        }; 8];
        let mut k = 0;
        while k < 8 {
            all[k] = Lay {
                near: k & 1 != 0,
                flight_first: k & 2 != 0,
                dig_ahead: k & 4 != 0,
            };
            k += 1;
        }
        all
    };

    fn key(self, p: Pos, kind: OrderKind, flight: Option<Pos>) -> (i32, u32, Pos) {
        let far = flight.map_or(0, |f| manhattan(f, p));
        match kind {
            // After the stone under it, which is the nearest.
            OrderKind::Dig if self.dig_ahead => (p.y - 1, 15, p),
            OrderKind::Dig => (p.y, 0, p),
            OrderKind::Fill if self.near => (p.y, 10 * far, p),
            OrderKind::Fill => (p.y, 100 - far, p),
            OrderKind::Step(_) if self.flight_first => (p.y, 1, p),
            _ => (p.y, 1000, p),
        }
    }
}

/// `one_by_one`, for a spiral.
pub(super) fn in_the_room_one_by_one(
    world: &mut World,
    (low, high): (Pos, Pos),
    before: &[(Pos, OrderKind)],
    orders: &[(Pos, OrderKind)],
    reaches: &[Reach],
) -> bool {
    one_by_one(world, low, high, before, orders, reaches)
}

/// Whether someone in the room from `low` to `high` can do `orders` one by one, `before` done: there is a place to do each from, and
/// none shuts off ground he walks on. `world` is given back as it was. True when nobody can stand in the room yet.
fn one_by_one(
    world: &mut World,
    low: Pos,
    high: Pos,
    before: &[(Pos, OrderKind)],
    orders: &[(Pos, OrderKind)],
    reaches: &[Reach],
) -> bool {
    let mut undo = Vec::new();
    do_orders(world, before, &mut undo);
    let top = orders
        .iter()
        .map(|o| o.0.y)
        .max()
        .unwrap_or(high.y)
        .max(high.y);
    let around = |p: Pos| {
        in_box(
            low.offset(-1, -1, -1),
            Pos::new(high.x + 1, top + 1, high.z + 1),
            p,
        )
    };
    let changed = |p: Pos| before.iter().chain(orders).any(|o| o.0 == p);
    let floor =
        || (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| Pos::new(x, low.y, z)));
    let stands = |w: &World, p: Pos| w.is_standable(p) && !changed(p);
    let start = floor()
        .find(|&p| stands(world, p) && reaches.iter().any(|r| r.contains(p)))
        .or_else(|| floor().find(|&p| stands(world, p)));
    let walk = |w: &World, from: Pos| {
        let mut seen = BTreeSet::from([from]);
        let mut next = vec![from];
        while let Some(p) = next.pop() {
            next.extend(
                moves(w, p)
                    .map(|m| m.0)
                    .filter(|&q| around(q) && seen.insert(q)),
            );
        }
        seen
    };
    let done = start.is_none_or(|start| {
        let mut ground = walk(world, start);
        orders.iter().all(|&(p, kind)| {
            if check_blocks(world, p, kind).is_err() {
                return false;
            }
            // Where he may stand for it: the kinds of `order_spots` all begin with these.
            let mut spots = dig_spots(world, p);
            spots.push(p.up());
            spots.retain(|q| ground.contains(q) && (*q != p.up() || world.is_ladder(p)));
            do_orders(world, &[(p, kind)], &mut undo);
            if !spots.iter().any(|&q| world.is_standable(q)) {
                return false;
            }
            let still = walk(world, start);
            let kept = ground
                .iter()
                .all(|&q| still.contains(&q) || !world.is_standable(q));
            ground = still;
            kept
        })
    });
    undo_orders(world, &mut undo);
    done
}

/// The turn of each of a stair's `orders` (`Sim::laid`): all at once when it is only carved. Else its first two levels, laid
/// from the floor, each at once but the second's flight, then one stone after the other: each is laid from those before.
pub(super) fn in_turn(orders: Vec<(Pos, OrderKind)>) -> Vec<(Pos, OrderKind, u16)> {
    let builds = orders.iter().any(|(_, kind)| kind.builds());
    let low = orders.iter().map(|(p, _)| p.y).min().unwrap_or(0);
    let (mut turn, mut together) = (0, true);
    (orders.into_iter())
        .map(|(p, kind)| {
            let at = match p.y - low {
                _ if !builds => 0,
                0 => 0,
                up => {
                    let with_last = together && up == 1 && kind == OrderKind::Fill && turn > 0;
                    together = up == 1 && kind == OrderKind::Fill;
                    turn += u16::from(!with_last);
                    turn
                }
            };
            (p, kind, at)
        })
        .collect()
}
