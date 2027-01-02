//! What the plans of one room have in common, tried one after the other for the places its stairs could have: up to 37 for a room of 7 by 7.
//! With thousands of orders, what it takes to do them all on a copy of the world is most of a plan: it is done once.

use std::collections::BTreeSet;

use super::dug::Scratch;
use super::trap::{Was, do_orders, joined_by_flood, joined_nearby, new_ground};
use super::way_search::sky;
use super::{OrderKind, Sim, order_blocks};
use crate::path::Reach;
use crate::world::{Pos, World};

/// Good for one state of the sim, and one `reaches` of it.
pub(super) struct Trials {
    /// The blocks with an order, and those of them that will not stay (smoothing leaves its block where it is).
    pub(super) ordered: BTreeSet<Pos>,
    pub(super) going: BTreeSet<Pos>,
    /// The world with every order given done. A plan does its own on it, then undoes them.
    after: Scratch,
    /// The world as it is, to try orders on.
    now: Scratch,
    /// Whether dwarves walk in the open air now.
    sky: Option<bool>,
    /// By region of `reaches`, where one gets from it in `after`; `None` when what is left of one is no longer in one piece.
    left: Option<Option<Vec<Reach>>>,
}

impl Trials {
    pub(super) fn new(sim: &Sim) -> Self {
        Self {
            ordered: sim.designated_blocks().collect(),
            going: (sim.tasks.iter())
                .filter(|t| !t.kind.is_smoothing())
                .flat_map(|t| order_blocks(&sim.world, t.target, t.kind))
                .collect(),
            after: None,
            now: None,
            sky: None,
            left: None,
        }
    }

    /// The world with every order given done: leave it as it was.
    pub(super) fn after(&mut self, sim: &Sim) -> &mut World {
        self.after.get_or_insert_with(|| {
            let orders: Vec<_> = sim.tasks.iter().map(|t| (t.target, t.kind)).collect();
            let mut after = World::clone(&sim.world);
            do_orders(&mut after, &orders, &mut Vec::new());
            after
        })
    }

    /// Whether `p` is whole in `after`, a plan being done on it.
    pub(super) fn is_full_after(&self, p: Pos) -> bool {
        self.after.as_ref().is_some_and(|after| after.is_full(p))
    }

    /// A copy of the world: leave it as it was.
    pub(super) fn now(&mut self, sim: &Sim) -> &mut World {
        self.now.get_or_insert_with(|| World::clone(&sim.world))
    }

    /// Whether dwarves walk in the open air now.
    pub(super) fn under_the_sky(&mut self, sim: &Sim, reaches: &[Reach]) -> bool {
        *self
            .sky
            .get_or_insert_with(|| (reaches.iter()).any(|r| r.cells().any(|p| sky(&sim.world, p))))
    }

    /// Whether the orders given leave each region of `reaches` in one piece. Call it with nothing else done on `after`.
    pub(super) fn find_left(&mut self, sim: &Sim, reaches: &[Reach]) {
        if self.left.is_some() {
            return;
        }
        let after = &*self.after(sim);
        let left = (reaches.iter())
            .map(|region| {
                let mut keep = region.cells().filter(|&c| after.is_standable(c));
                let reach = Reach::new(after, &[keep.next()?]);
                keep.all(|c| reach.contains(c)).then_some(reach)
            })
            .collect();
        self.left = Some(left);
    }

    /// Whether each region of `reaches` is still in one piece in `after`, a plan's own orders (`own`, what they changed) done on it
    /// too: what `leaves_joined` tells of all of them on a copy of the world. When those given before leave it so (`find_left`), a look
    /// around the plan's own is mostly enough; else the world is flooded.
    pub(super) fn leaves_joined(&self, own: &[(Pos, Was)], reaches: &[Reach]) -> bool {
        let after = self.after.as_ref().expect("a plan is done on it");
        let changed: Vec<Pos> = own.iter().map(|&(p, _)| p).collect();
        let left = self.left.as_ref().and_then(Option::as_ref);
        reaches.iter().enumerate().all(|(i, region)| {
            let near = left.is_some_and(|left| {
                joined_nearby(after, &changed, &left[i])
                    && !new_ground(after, &changed, region, &left[i])
                    && region.cells().any(|c| after.is_standable(c))
            });
            near || joined_by_flood(after, region)
        })
    }
}

/// The blocks that `orders` take.
pub(super) fn blocks_of(sim: &Sim, orders: &[(Pos, OrderKind)]) -> BTreeSet<Pos> {
    (orders.iter())
        .flat_map(|&(p, kind)| order_blocks(&sim.world, p, kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::trap::undo_orders;
    use crate::sim::{Access, RoomWish};

    /// Rooms planned one after the other with one `Trials` get the plans each gets alone, and leave its worlds as they were; and what
    /// it tells of the regions is what a flood of the world tells. Over ground ordered away, and near rooms dug.
    #[test]
    fn plans_that_share_their_trials_are_those_made_alone() {
        let size = Pos::new(64, 24, 64);
        let mut sim = Sim::with_size(42, size, 8, true).deepened(16);
        let d = sim.dwarves()[0].pos;
        let stairs = RoomWish {
            access: Some(Access::Stairs),
            ..RoomWish::default()
        };
        let low = d.offset(0, -6, 0);
        sim.order_room(low, low.offset(5, 2, 5), stairs)
            .expect("a room under the ground");
        (0..3000).for_each(|_| drop(sim.tick()));
        let ground: Vec<Pos> = (-15..15)
            .flat_map(|x| (-15..15).map(move |z| (d.x + x, d.z + z)))
            .filter_map(|(x, z)| Some(Pos::new(x, sim.world().surface_level(x, z)? - 1, z)))
            .collect();
        sim.order_area(&ground, OrderKind::DigDown);
        assert!(sim.tasks().len() > 300, "the ground is ordered");

        let reaches = sim.reaches();
        let mut shared = Trials::new(&sim);
        let (after, now) = (shared.after(&sim).clone(), shared.now(&sim).clone());
        shared.find_left(&sim, &reaches);
        let mut planned = 0;
        for (i, k) in (-2..=2).flat_map(|i| (-2..=2).map(move |k| (i, k))) {
            for (down, access) in [(5, None), (6, Some(Access::Stairs)), (9, stairs.access)] {
                let low = d.offset(8 * i, -down, 8 * k);
                let (high, wish) = (low.offset(5, 2, 6), RoomWish { access, ..stairs });
                let alone = sim.check_room_with(low, high, wish, &reaches);
                let plan = sim.check_room_in(&mut shared, low, high, wish, &reaches);
                assert_eq!(plan, alone, "{low:?} {access:?}");
                let Ok(plan) = plan else { continue };
                planned += 1;
                let own: Vec<_> = plan.steps.iter().map(|&(p, kind, _)| (p, kind)).collect();
                let mut undo = Vec::new();
                do_orders(shared.after(&sim), &own, &mut undo);
                let told = shared.leaves_joined(&undo, &reaches);
                let flooded = (reaches.iter()).all(|r| joined_by_flood(shared.after(&sim), r));
                assert_eq!(told, flooded, "{low:?} {access:?}");
                undo_orders(shared.after(&sim), &mut undo);
            }
        }
        assert!(planned > 20, "{planned} rooms can be");
        assert!(*shared.after(&sim) == after && *shared.now(&sim) == now);
    }
}
