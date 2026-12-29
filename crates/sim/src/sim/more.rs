//! More ways out of a room than its access (`RoomWish::more`): ladders and stairs that leave it by its walls, each as many levels up as
//! asked; and its own ladder taken on up over its ceiling (`RoomWish::up`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::rooms::{Access, RoomAccess, RoomError, RoomPlan, RoomWish, wall_cells};
use super::trap::do_orders;
use super::way_in::{floor_cells, inside};
use super::{DigError, LADDER_WALLS, OrderKind, Sim, check_blocks, order_blocks};
use crate::path::Reach;
use crate::world::{Dir, Pos, World};

/// How many a room may have, and how many levels each goes up, at most.
pub const MORE_WAYS: usize = 6;
pub const MORE_LEVELS: i32 = 40;

/// One more way out of a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoreWay {
    /// `Ladder`, upright in the wall, or `Stairs`, straight away from the room.
    pub kind: Access,
    /// The cell of its wall, on the room's floor's level.
    pub at: Pos,
    /// How many levels it goes up, from the floor's; fewer when it comes out, or into what cannot be dug, before.
    pub levels: i32,
}

/// Its blocks from the foot up, the orders that make it, and why it stops short of what was asked.
type Way = (Vec<Pos>, Vec<(Pos, OrderKind)>, Option<(Pos, DigError)>);

impl Sim {
    /// `plan`, of a room from `low` to `high`, with the ways out `wish` asks for besides its access. They are made last, each from its foot
    /// up; but the one by which dwarves first get to the room is made before all, from its far end, as its way in.
    pub(super) fn with_more_ways(
        &self,
        low: Pos,
        high: Pos,
        wish: RoomWish,
        reaches: &[Reach],
        mut plan: RoomPlan,
    ) -> Result<RoomPlan, RoomError> {
        if wish.up <= 0 && wish.more.iter().all(Option::is_none) {
            return Ok(plan);
        }
        let world = &self.world;
        let orders: Vec<(Pos, OrderKind)> = (self.tasks.iter().map(|t| (t.target, t.kind)))
            .chain(plan.steps.iter().map(|&(p, kind, _)| (p, kind)))
            .collect();
        let mut after = world.clone();
        do_orders(&mut after, &orders, &mut Vec::new());
        let mut going: BTreeSet<Pos> = (orders.iter())
            .flat_map(|&(p, kind)| order_blocks(world, p, kind))
            .collect();
        let first = plan.steps.iter().map(|s| s.2 + 1).max().unwrap_or(0);
        let entered = |after: &World| inside(after, floor_cells(after, low, high), reaches).1;
        let mut open = entered(&after);
        let mut give = |steps: &mut Vec<(Pos, OrderKind, u16)>,
                        carved: &[(Pos, OrderKind)],
                        foot: Option<Pos>| {
            if !super::spiral::leaves_joined(&mut after, carved, reaches) {
                return Err(RoomError::Way(carved[0].0, DigError::WouldTrap));
            }
            do_orders(&mut after, carved, &mut Vec::new());
            for &(p, kind) in carved {
                going.extend(order_blocks(world, p, kind));
            }
            let leads = !open && entered(&after);
            open |= leads;
            if leads {
                steps.splice(0..0, carved.iter().rev().map(|&(p, kind)| (p, kind, 0)));
            } else {
                let turns = first..;
                steps.extend(carved.iter().zip(turns).map(|(&(p, kind), k)| (p, kind, k)));
            }
            // One gets to its foot from the room's floor, not from a corner cut off by the stairs in it.
            let cut_off = |foot: Pos| {
                let from_it = inside(&after, vec![foot], &[]).0;
                let floor = floor_cells(&after, low, high);
                !after.is_floor(foot)
                    || 2 * floor.iter().filter(|p| from_it.contains(p)).count() < floor.len()
            };
            if foot.is_some_and(cut_off) {
                return Err(RoomError::Way(carved[0].0, DigError::Unreachable));
            }
            Ok(going.clone())
        };
        let mut taken = give(&mut plan.steps, &[], None)?;
        let own = (plan.access.as_mut()).filter(|a| a.kind == Access::Ladder && wish.up > 0);
        if let Some(own) = own {
            let top = *own.blocks.last().expect("one level at least");
            let wall = (plan.steps.iter())
                .find_map(|&(p, kind, _)| kind.ladder_wall().filter(|_| p == top))
                .or_else(|| world.ladder_wall(top));
            if let Some(wall) = wall {
                let (blocks, carved, _) = self.rungs(top.up(), wall, wish.up, &taken);
                taken = give(&mut plan.steps, &carved, None)?;
                own.blocks.extend(blocks);
            }
        }
        for way in wish.more.into_iter().flatten() {
            let wall = (LADDER_WALLS.into_iter())
                .find(|&wall| wall_cells(low, high, wall).contains(&way.at))
                .ok_or(RoomError::Way(way.at, DigError::OutOfBounds))?;
            let levels = way.levels.clamp(1, MORE_LEVELS);
            let stairs = way.kind == Access::Stairs;
            let (blocks, carved, short) = if stairs {
                self.flights(way.at, wall, levels, &taken)
            } else {
                self.rungs(way.at, wall, levels, &taken)
            };
            if let (true, Some((p, e))) = (blocks.is_empty(), short) {
                return Err(RoomError::Way(p, e));
            }
            let before = wall.opposite().step(way.at, 0);
            taken = give(
                &mut plan.steps,
                &carved,
                (!carved.is_empty()).then_some(before),
            )?;
            plan.more.push(RoomAccess {
                kind: if stairs {
                    Access::Stairs
                } else {
                    Access::Ladder
                },
                foot: way.at,
                rises: if stairs {
                    vec![wall; blocks.len()]
                } else {
                    Vec::new()
                },
                landings: Vec::new(),
                blocks,
            });
        }
        Ok(plan)
    }

    /// Why the block `p` cannot be dug for a way out, when it cannot.
    fn bars_a_way(&self, p: Pos, going: &BTreeSet<Pos>) -> Option<DigError> {
        if going.contains(&p) {
            return Some(DigError::AlreadyOrdered);
        }
        // Older stairs start on it.
        if self.world.wind(p.up()).is_some() {
            return Some(DigError::SupportsRamp);
        }
        check_blocks(&self.world, p, OrderKind::Dig).err()
    }

    /// Up to `levels` levels of a ladder on `wall` from `foot` up; what is there of it already stays.
    fn rungs(&self, foot: Pos, wall: Dir, levels: i32, going: &BTreeSet<Pos>) -> Way {
        let (mut blocks, mut carved) = (Vec::new(), Vec::new());
        for k in 0..levels {
            let p = foot.offset(0, k, 0);
            if !self.world.is_ladder(p) {
                let bars = self.bars_a_way(p, going).or_else(|| {
                    (self.in_stockpile(p.up()) || self.world.ramp(p.up()).is_some())
                        .then_some(DigError::HeadroomBlocked)
                });
                // Stairs there are no ground for a ladder.
                let bars = bars.or_else(|| {
                    let there = self.world.ramp(p).is_some() || self.world.wind(p).is_some();
                    there.then_some(DigError::AlreadyRamp)
                });
                if let Some(e) = bars {
                    return (blocks, carved, Some((p, e)));
                }
                carved.push((p, OrderKind::Ladder(wall)));
            }
            blocks.push(p);
        }
        (blocks, carved, None)
    }

    /// Up to `levels` flights from `foot` up, straight out of the wall `out`, and the landing over the last.
    fn flights(&self, foot: Pos, out: Dir, levels: i32, going: &BTreeSet<Pos>) -> Way {
        let world = &self.world;
        let (dx, dz) = out.delta();
        let step = |k: i32| foot.offset(dx * k, k, dz * k);
        let (mut blocks, mut carved, mut short) = (Vec::new(), Vec::new(), None);
        for p in (0..levels).map(step) {
            if world.is_step(p) && world.ramp(p) == Some(out) {
                blocks.push(p);
                continue;
            }
            let kind = OrderKind::Step(out);
            let bars = (self.bars_a_way(p, going))
                .or_else(|| going.contains(&p.up()).then_some(DigError::AlreadyOrdered))
                .or_else(|| going.contains(&p.down()).then_some(DigError::NoSupport))
                .or_else(|| check_blocks(world, p, kind).err());
            if let Some(e) = bars {
                short = Some((p, e));
                break;
            }
            blocks.push(p);
            carved.push((p, kind));
        }
        let landing = step(blocks.len() as i32);
        if !carved.is_empty()
            && !going.contains(&landing)
            && world.is_full(landing.down())
            && check_blocks(world, landing, OrderKind::Dig).is_ok()
        {
            carved.push((landing, OrderKind::Dig));
        }
        (blocks, carved, short)
    }
}
