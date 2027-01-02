//! Orders and the colony's task list: the rules an order must pass (`Sim::check_order`), and
//! the assignment of free tasks to idle dwarves (`assign`).

mod assign;
mod checks;
mod orders;

use std::collections::BTreeSet;
use std::sync::Arc;

use super::trap::{do_orders, stays_joined, undo_orders, update_regions, world_after};
use super::{DigStage, DwarfId, Event, Idle, Job, OrderId, RoomTurn, Sim, TickReport, walked};
use crate::level::Level;
use crate::path::Reach;
use crate::world::{Dir, HORIZONTAL, Pos, World};
use checks::{Roofs, takes_away, takes_later};
pub use checks::{TORCH_STEPS, dig_spots, in_sight, is_floor, order_spots, wall_column};
pub(super) use checks::{
    block_after, check_blocks, manhattan, order_blocks, out_of_reach, torch_side,
};
pub use orders::{
    DigError, LADDER_WALLS, OrderKind, Priority, Task, ladder_steps, ladder_stop_reason,
    ladder_wall_for,
};

impl Sim {
    /// The dwarf who took the task, if any.
    pub fn reserved_by(&self, order: OrderId) -> Option<DwarfId> {
        self.dwarves
            .iter()
            .find(|d| d.dig_job().is_some_and(|j| j.order == order))
            .map(|d| d.id)
    }

    /// Sets a task's priority; false when there is no such task (done or failed). A dwarf who
    /// took it keeps it.
    pub fn set_priority(&mut self, order: OrderId, priority: Priority) -> bool {
        match self.tasks.iter_mut().find(|t| t.id == order) {
            Some(task) => {
                task.priority = priority;
                true
            }
            None => false,
        }
    }

    /// The ladder `cell` is part of, read from the blocks: the column of ladder blocks, built or
    /// ordered (`OrderKind::Ladder`), through `cell` or, for its open top, through the block
    /// under it; lowest first. `None` when there is none.
    pub fn ladder_at(&self, cell: Pos) -> Option<Vec<Pos>> {
        self.ladder_among(cell, |p| {
            (self.tasks.iter()).any(|t| t.target == p && t.kind.is_ladder())
        })
    }

    /// `ladder_at`, `ordered` telling the blocks a ladder is ordered in.
    fn ladder_among(&self, cell: Pos, ordered: impl Fn(Pos) -> bool) -> Option<Vec<Pos>> {
        let part = |p: Pos| self.world.in_bounds(p) && (self.world.is_ladder(p) || ordered(p));
        let mut low = [cell, cell.down()].into_iter().find(|&p| part(p))?;
        while part(low.down()) {
            low = low.down();
        }
        Some(
            (0..)
                .map(|k| low.offset(0, k, 0))
                .take_while(|&p| part(p))
                .collect(),
        )
    }

    /// Every block a task will change, reserved or not, with the direction of the ramp it
    /// becomes (`None` when it is dug out or carved into a ladder): a ramp order's target, and
    /// the block above it while that is solid.
    pub fn designations(&self) -> impl Iterator<Item = (Pos, Option<Dir>)> + '_ {
        self.tasks.iter().flat_map(move |t| {
            order_blocks(&self.world, t.target, t.kind)
                .into_iter()
                .map(move |p| (p, if p == t.target { t.kind.ramp() } else { None }))
        })
    }

    /// Every block with a task, reserved or not.
    pub fn designated_blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        self.designations().map(|(p, _)| p)
    }

    /// Those a task takes away or carves, which nobody should stand on: not the walls and floors to smooth, which stay (a
    /// room whose whole floor is ordered would leave no spot to work it from); nor a room's level whose
    /// turn has not come (`later_turns`), which those over it are dug from, but for a block a dwarf digs already.
    pub(super) fn leaving_blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        let later = self.later_turns();
        let dug: Vec<OrderId> = self.orders_dug().collect();
        (self.tasks.iter())
            .filter(move |t| !t.kind.is_smoothing() && (!later(t) || dug.contains(&t.id)))
            .flat_map(|t| order_blocks(&self.world, t.target, t.kind))
    }

    /// The orders whose block a dwarf digs now, by dwarf.
    fn orders_dug(&self) -> impl Iterator<Item = OrderId> + '_ {
        (self.dwarves.iter())
            .filter_map(|d| d.dig_job())
            .filter(|j| matches!(j.stage, DigStage::Digging { .. }))
            .map(|j| j.order)
    }

    /// `leaving_blocks` as a set, the one kept when nothing it is made from has changed: every walk, bed and assignment asks
    /// for it, and it can hold hundreds of blocks.
    pub(super) fn leaving_set(&self) -> Arc<BTreeSet<Pos>> {
        let key = (
            self.tasks.stamp(),
            self.world.stamp(),
            self.orders_dug().collect(),
        );
        let mut kept = self.leaving.0.borrow_mut();
        match &*kept {
            Some((of, blocks)) if *of == key => blocks.clone(),
            _ => {
                let blocks: Arc<BTreeSet<Pos>> = Arc::new(self.leaving_blocks().collect());
                *kept = Some((key, blocks.clone()));
                blocks
            }
        }
    }

    /// True when a task changes `block` and waits for a way in: no cell next to its target is
    /// ground a dwarf walks on (`reaches`, `self.reaches()` of this state), so assignment passes
    /// it by until digging opens one (a room ordered in the rock before its entrance).
    pub fn waits_for_way_in(&self, block: Pos, reaches: &[Reach]) -> bool {
        (self.tasks.iter())
            .filter(|t| order_blocks(&self.world, t.target, t.kind).contains(&block))
            .any(|t| out_of_reach(&self.world, t.target, t.kind, reaches))
    }

    /// The blocks of every task a dwarf has taken (as `designations` lists them), each with the
    /// index of that dwarf, from when he takes it until it is done, failed or released.
    pub fn taken_blocks(&self) -> impl Iterator<Item = (Pos, usize)> + '_ {
        (self.dwarves.iter().enumerate())
            .filter_map(|(i, d)| Some((i, d.dig_job()?)))
            .flat_map(move |(i, j)| {
                (order_blocks(&self.world, j.target, j.kind).into_iter()).map(move |p| (p, i))
            })
    }

    /// Checks a dig order without giving it.
    pub fn check_dig(&self, target: Pos) -> Result<(), DigError> {
        self.check_order(target, OrderKind::Dig)
    }

    /// Checks an order without giving it. Besides the rules of each kind, an order is refused
    /// when it would trap a dwarf (`DigError::WouldTrap`): for every dwarf, the world after it
    /// must still let him walk between all the cells he can walk between now that are still
    /// ground to stand on. That covers "he could not get back to where he is now", digging
    /// himself into a pocket he already stands in, and digging away the only ground a dwarf has.
    /// It costs walks from the ground round the order until they meet (`stays_joined`). `Unreachable` (every rule passes, the trap
    /// rule included, but no dwarf reaches a cell to work it from now) refuses nothing
    /// (`DigError::refuses`): `order` gives it, and it waits. The trap rule is checked for such an
    /// order on the world with every task done too (`check_order_with`).
    pub fn check_order(&self, target: Pos, kind: OrderKind) -> Result<(), DigError> {
        self.check_order_with(target, kind, &self.kept_reaches())
    }

    /// Same answer as `check_order`, given `self.reaches()` of this same state: many checks (hover
    /// feedback every frame) then cost no path search, and the trap rule's walks only for orders
    /// that pass every other rule.
    ///
    /// An order no dwarf can reach now is checked as `order_area` checks a block of an area: on
    /// the world with every task done (`later`), where the trap rule refuses it if a dwarf reaches
    /// it there (`WouldTrap`, as a drag over it says at once); else `Unreachable`, it waits. With
    /// no task queued that world is this one, where no dwarf reaches it: nothing more to check.
    pub fn check_order_with(
        &self,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        check_blocks(&self.world, target, kind)?;
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        self.check_order_among(&mut None, &designated, target, kind, reaches)
    }

    /// `check_order_with`, on what several checks of this same state share: see `check_order_in`.
    pub(super) fn check_order_among(
        &self,
        scratch: &mut Option<World>,
        designated: &BTreeSet<Pos>,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        match self.check_order_in(scratch, designated, target, kind, reaches) {
            Err(DigError::Unreachable) if !self.tasks.is_empty() => {
                let (mut later, regions) = self.later(&[]);
                takes_later(&mut later, &regions, target, kind)?;
                Err(DigError::Unreachable)
            }
            checked => checked,
        }
    }

    /// `check_order_with`, `designated` being every block with a task (`designated_blocks`), with
    /// these not ordered yet as if they were. `scratch` is `None`, or a copy of `self.world` kept
    /// from an earlier check (each check does the order on it and undoes it): many checks then
    /// copy the world once.
    fn check_order_in(
        &self,
        scratch: &mut Option<World>,
        designated: &BTreeSet<Pos>,
        target: Pos,
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Result<(), DigError> {
        check_blocks(&self.world, target, kind)?;
        // What a spiral starts on. Not a rule of the blocks: one carved from its top has rock under its treads.
        if self.world.wind(target.up()).is_some() && self.world.is_full(target) && takes_away(kind)
        {
            return Err(DigError::SupportsRamp);
        }
        if kind == OrderKind::Fill && self.world.is_ladder(target) {
            return Err(DigError::OnLadder);
        }
        if kind == OrderKind::Fill && !super::fill::is_held(&self.world, target) {
            return Err(DigError::NothingHolds);
        }
        if order_blocks(&self.world, target, kind)
            .iter()
            .any(|p| designated.contains(p))
        {
            return Err(DigError::AlreadyOrdered);
        }
        // One tread dug, the whole staircase goes (`push_dig`).
        let whole: Vec<_> = (self.whole_dig(target, kind).into_iter())
            .map(|p| (p, kind))
            .collect();
        if whole.iter().any(|(p, _)| designated.contains(p)) {
            return Err(DigError::AlreadyOrdered);
        }
        let after = scratch.get_or_insert_with(|| World::clone(&self.world));
        if whole.len() > 1 {
            let joined = super::spiral::leaves_joined(after, &whole, reaches);
            let beside = |p: &Pos| [*p, p.up()].into_iter().any(|q| walked(reaches, q));
            return match whole.iter().any(|(p, _)| beside(p)) {
                _ if !joined => Err(DigError::WouldTrap),
                true => Ok(()),
                false => Err(DigError::Unreachable),
            };
        }
        let mut undo = Vec::new();
        do_orders(after, &[(target, kind)], &mut undo);
        let changed: Vec<Pos> = undo.iter().map(|&(p, _)| p).collect();
        let spots = order_spots(&self.world, after, target, kind);
        // The trap rule holds for an order no dwarf reaches too: it is given, to wait
        // (`DigError::refuses`). Far from every dwarf, it is cleared at once.
        let result = if spots.is_empty() && kind.ramp().is_some() && !kind.is_step() {
            Err(DigError::NoRampSide)
        } else if !reaches.iter().all(|r| stays_joined(after, &changed, r)) {
            Err(DigError::WouldTrap)
        } else if reaches.iter().any(|r| spots.iter().any(|&q| r.contains(q))) {
            Ok(())
        } else {
            Err(DigError::Unreachable)
        };
        undo_orders(after, &mut undo);
        result
    }

    /// Queues a dig order, or says why it cannot be done.
    pub fn order_dig(&mut self, target: Pos) -> Result<OrderId, DigError> {
        self.order(target, OrderKind::Dig)
    }

    /// Adds an order to the task list at `Priority::DEFAULT`, or says why it cannot be done
    /// (`check_order`). One no dwarf can reach now is added too (`DigError::refuses`): it waits
    /// until digging opens a way to it, as a room drawn in the rock before its entrance is; unless
    /// it would trap a dwarf once the queued orders open that way (`WouldTrap`), as in an area.
    pub fn order(&mut self, target: Pos, kind: OrderKind) -> Result<OrderId, DigError> {
        match self.check_click(target, kind) {
            Err(e) if e.refuses() => Err(e),
            _ => Ok(self.push_whole(target, kind)),
        }
    }

    /// `check_order`, with the regions and the copy of the world the sim keeps, left for the next: a click floods and copies the world
    /// only when they are missing.
    fn check_click(&mut self, target: Pos, kind: OrderKind) -> Result<(), DigError> {
        check_blocks(&self.world, target, kind)?;
        let reaches = self.take_reaches();
        let (of, world) = self.take_scratch_world();
        let mut scratch = Some(world);
        let designated: BTreeSet<Pos> = self.designated_blocks().collect();
        let checked = self.check_order_among(&mut scratch, &designated, target, kind, &reaches);
        self.keep_scratch_world((of, scratch.expect("given back")));
        self.keep_reaches(reaches);
        checked
    }

    /// What goes with `target` when it is dug, itself included: all the treads of a spiral staircase, from its top.
    fn whole_dig(&self, target: Pos, kind: OrderKind) -> Vec<Pos> {
        let spiral =
            (kind == OrderKind::Dig).then(|| super::spiral::spiral_at(&self.world, target));
        (spiral.flatten()).map_or(vec![target], |treads| treads.into_iter().rev().collect())
    }

    /// `push_task`, with the rest of the staircase when it digs a tread of a spiral: one after the other, from its top, and cancelled together.
    fn push_whole(&mut self, target: Pos, kind: OrderKind) -> OrderId {
        let whole = self.whole_dig(target, kind);
        let first = OrderId(self.next_order);
        for (turn, &p) in whole.iter().enumerate() {
            if whole.len() > 1 {
                let (room, turn) = (first, turn as u16);
                self.push_room_task(p, kind, RoomTurn { room, turn });
            } else {
                self.push_task(p, kind);
            }
        }
        first
    }

    /// The tasks one of whose blocks (`designations`; a felling's is the tree's cell) passes
    /// `keep`, in task order: the orders a player picks on the map (the cancel tool's drag).
    pub fn orders_on(&self, keep: impl Fn(Pos) -> bool) -> Vec<OrderId> {
        (self.tasks.iter())
            .filter(|t| {
                order_blocks(&self.world, t.target, t.kind)
                    .into_iter()
                    .any(&keep)
            })
            .map(|t| t.id)
            .collect()
    }

    /// The tasks `cancel` takes off for `orders`, in task order: each of them still in the list
    /// and, for a ladder still to dig (one of its levels, or the dig over its top: the way in of
    /// one dug down, the way out of one dug up), every level of it still queued and that dig. Its
    /// levels are worked one from the next, so a level left alone under one cancelled would wait
    /// forever: one cancelled cancels what is left of the ladder.
    ///
    /// One of a room's orders cancels what is left of the room, its ladder included.
    pub fn cancelled_with(&self, orders: &[OrderId]) -> Vec<OrderId> {
        let orders: BTreeSet<OrderId> = orders.iter().copied().collect();
        let rooms: BTreeSet<u64> = (self.tasks.iter())
            .filter(|t| orders.contains(&t.id))
            .filter_map(|t| Some(t.room?.room.0))
            .collect();
        let of_room = |t: &Task| t.room.is_some_and(|r| rooms.contains(&r.room.0));
        let all: BTreeSet<OrderId> = (self.tasks.iter())
            .filter(|t| orders.contains(&t.id) || of_room(t))
            .map(|t| t.id)
            .collect();
        self.with_ladders(&all)
    }

    /// `orders` with what is left to dig of the ladders they are part of. A drag may take thousands: nothing here looks through all the
    /// orders for each of them.
    fn with_ladders(&self, orders: &BTreeSet<OrderId>) -> Vec<OrderId> {
        let ordered: BTreeSet<Pos> = (self.tasks.iter())
            .filter(|t| t.kind.is_ladder())
            .map(|t| t.target)
            .collect();
        // The levels of those ladders, and the block over each.
        let (mut levels, mut tops) = (BTreeSet::new(), BTreeSet::new());
        for t in self.tasks.iter().filter(|t| orders.contains(&t.id)) {
            if let Some(ladder) = self.ladder_among(t.target, |p| ordered.contains(&p)) {
                tops.extend(ladder.last().map(|p| p.up()));
                levels.extend(ladder);
            }
        }
        let of_ladder = |t: &Task| {
            (t.kind.is_ladder() && levels.contains(&t.target))
                || (t.kind == OrderKind::Dig && tops.contains(&t.target))
        };
        (self.tasks.iter())
            .filter(|t| orders.contains(&t.id) || of_ladder(t))
            .map(|t| t.id)
            .collect()
    }

    /// Cancels orders: takes `orders` off the task list, with the rest of a ladder they belong to
    /// (`cancelled_with`), whether they wait for a way in, are free or taken. A dwarf who took one
    /// drops it at once, as when it fails: he finishes the step under way and is idle (the hits he
    /// landed go with it; a ramp's headroom already dug stays dug). Nothing else changes: no block,
    /// no item, no event. The orders taken off, in task order.
    pub fn cancel(&mut self, orders: &[OrderId]) -> Vec<OrderId> {
        let gone = self.cancelled_with(orders);
        self.drop_tasks(&gone);
        gone
    }

    /// Takes `gone` off the task list (a cancel, or a ladder's orders gone with one that failed,
    /// `fail_task`): a dwarf who took one drops it at once, idle.
    pub(super) fn drop_tasks(&mut self, gone: &[OrderId]) {
        let gone: BTreeSet<OrderId> = gone.iter().copied().collect();
        self.tasks.retain(|t| !gone.contains(&t.id));
        for i in 0..self.dwarves.len() {
            let d = &mut self.dwarves[i];
            if (d.job.as_ref().and_then(Job::dig)).is_some_and(|j| gone.contains(&j.order)) {
                let job = d.job.take();
                d.idle = Idle::NoTask;
                self.lay_down(i, job.as_ref().and_then(Job::dig));
                self.stops.sync(i, &self.dwarves[i]);
            }
        }
    }

    pub(super) fn push_task(&mut self, target: Pos, kind: OrderKind) -> OrderId {
        let id = OrderId(self.next_order);
        self.next_order += 1;
        self.tasks.push(Task {
            id,
            target,
            kind,
            priority: Priority::DEFAULT,
            progress: None,
            room: None,
        });
        id
    }

    /// `push_task`, as part of a room, at its `turn` there.
    pub(super) fn push_room_task(&mut self, target: Pos, kind: OrderKind, turn: RoomTurn) {
        self.push_task(target, kind);
        let task = self.tasks.last_mut().expect("just pushed");
        task.room = Some(turn);
    }

    /// Orders `kind`, a dig, a dig down or a felling, on each of `targets` (an area the player
    /// dragged), as `order` would one by one, with one more rule: a block no dwarf can reach now
    /// that a dwarf can reach once every task is done, the area's own included, passes the trap
    /// rule there too. So a room drawn into a rock face is ordered whole, and dug from its open
    /// face inward; a room drawn in the rock with no way in yet is ordered whole too, and waits
    /// until its entrance is dug, as a click there does.
    ///
    /// It goes in waves: first every block as `check_order_with` takes it now; then, on the world
    /// as the colony knows it (the unknown is the rock it looks like, so this tells nothing a
    /// click does not) with every task done, a block left out for reach is taken when a dwarf's
    /// region there reaches a spot to dig it from and the trap rule passes there; again with
    /// those done, until a wave takes none; then, last, the blocks still out of reach. A task
    /// taken after the first wave waits in the list like one whose way was cut: idle dwarves pass
    /// it by (`assign` finds it next to no region in constant time) until a block next to it is
    /// dug. Each target's order, or why it was refused, in order; the targets are distinct.
    pub fn order_area(
        &mut self,
        targets: &[Pos],
        kind: OrderKind,
    ) -> Vec<Result<OrderId, DigError>> {
        let reaches = self.kept_reaches();
        let (of, world) = self.take_scratch_world();
        let mut scratch = Some(world);
        let waves = self.area_waves(&mut scratch, targets, kind, &reaches);
        self.keep_scratch_world((of, scratch.expect("given back")));
        // The tasks in the order the waves take them, each wave's in the targets' order.
        let mut taken: Vec<(usize, usize)> = (waves.iter().enumerate())
            .filter_map(|(i, w)| Some((*w.as_ref().ok()?, i)))
            .collect();
        taken.sort();
        let mut results: Vec<Result<OrderId, DigError>> = (waves.into_iter())
            .map(|w| w.map(|_| OrderId(u64::MAX)))
            .collect();
        for (_, i) in taken {
            results[i] = Ok(self.push_whole(targets[i], kind));
        }
        results
    }

    /// What `order_area` would answer for each of `targets`, ordering nothing: `Ok` where it
    /// would order, else why not. `reaches` is `self.reaches()` of this state. For a drag's
    /// preview: the same rule, without a copy of the sim.
    pub fn check_area(
        &self,
        targets: &[Pos],
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Vec<Result<(), DigError>> {
        let waves = self.area_waves(&mut None, targets, kind, reaches);
        waves.into_iter().map(|w| w.map(|_| ())).collect()
    }

    /// `order_area`'s rule, ordering nothing: for each target, the wave that takes it (0: now,
    /// as a click would; 1 and on: once the tasks and the waves before are done; `usize::MAX`:
    /// out of reach even then, it waits), or why not. `scratch` as in `check_order_in`.
    fn area_waves(
        &self,
        scratch: &mut Option<World>,
        targets: &[Pos],
        kind: OrderKind,
        reaches: &[Reach],
    ) -> Vec<Result<usize, DigError>> {
        assert!(kind.ramp().is_none(), "an area takes digs only");
        debug_assert_eq!(
            targets.iter().collect::<BTreeSet<_>>().len(),
            targets.len(),
            "distinct targets"
        );
        let mut designated: BTreeSet<Pos> = self.designated_blocks().collect();
        // The orders taken so far, in the order they would be given.
        let mut taken: Vec<(Pos, OrderKind)> = Vec::new();
        let mut results: Vec<Result<usize, DigError>> = Vec::with_capacity(targets.len());
        for &p in targets {
            let result = self.check_order_in(scratch, &designated, p, kind, reaches);
            if result.is_ok() {
                designated.extend(order_blocks(&self.world, p, kind));
                let whole = self.whole_dig(p, kind);
                designated.extend(&whole);
                taken.extend(whole.into_iter().map(|p| (p, kind)));
            }
            results.push(result.map(|()| 0));
        }
        // The world of the next wave and the regions in it, made from the last one's by the orders not done on it yet.
        let mut regions: Vec<Reach> = Vec::new();
        let later = scratch.get_or_insert_with(|| World::clone(&self.world));
        let mut undo = Vec::new();
        let mut to_do: Vec<(Pos, OrderKind)> = (self.tasks.iter())
            .map(|t| (t.target, t.kind))
            .chain(taken)
            .collect();
        for wave in 1.. {
            if !results.contains(&Err(DigError::Unreachable)) {
                break;
            }
            let done = undo.len();
            do_orders(later, &to_do, &mut undo);
            let changed: Vec<Pos> = undo[done..].iter().map(|&(p, _)| p).collect();
            if wave == 1
                || !update_regions(later, &changed, &mut regions)
                || !self.are_regions_in(later, &regions)
            {
                regions = self.regions_in(later);
            }
            to_do.clear();
            let mut took = Vec::new();
            for (i, &p) in targets.iter().enumerate() {
                if results[i] != Err(DigError::Unreachable) {
                    continue;
                }
                match takes_later(later, &regions, p, kind) {
                    Ok(true) => took.push(i),
                    Ok(false) => {}
                    Err(reason) => results[i] = Err(reason),
                }
            }
            if took.is_empty() {
                break;
            }
            for i in took {
                results[i] = Ok(wave);
                to_do.push((targets[i], kind));
            }
        }
        undo_orders(later, &mut undo);
        // Out of reach even with every task done: ordered last, to wait for a way in.
        for r in &mut results {
            if *r == Err(DigError::Unreachable) {
                *r = Ok(usize::MAX);
            }
        }
        results
    }

    /// Orders a ladder (the ladder tool's order): `steps` (block and order, each worked from the
    /// one before: `ladder_steps`, its ladder blocks with a dig at one end) in turn, each as
    /// `order` would, with `order_area`'s rule added: a step no dwarf can reach now
    /// (`Unreachable`: the level next to it is not carved yet) must pass the trap rule once every
    /// task is done, the ladder's earlier steps included, if a dwarf can reach it then; one out of
    /// reach even then is taken, to wait for a way in. Stops at the first step refused: each step
    /// tried, with its order or why it was refused (the last one, when it stopped). When not one
    /// ladder level passes, nothing is ordered, not the dig at one end either: the answer is the
    /// step refused alone (`check_ladder`).
    ///
    /// Its levels take the wall of a ladder level already ordered right under its foot or over its
    /// top, when it goes on from one (`ladder_steps` takes that of a dug one): one ladder, one wall.
    pub fn order_ladder(
        &mut self,
        steps: &[(Pos, OrderKind)],
    ) -> Vec<(Pos, Result<OrderId, DigError>)> {
        let steps = self.join_ordered_ladder(steps);
        let reaches = self.take_reaches();
        let tried = self.check_ladder(&steps, &reaches);
        self.keep_reaches(reaches);
        (tried.into_iter().zip(&steps))
            .map(|((p, result), &(_, kind))| (p, result.map(|()| self.push_task(p, kind))))
            .collect()
    }

    /// `steps` with their ladder levels against the wall of a ladder level ordered (not dug yet)
    /// right under the lowest of them or over the highest, if there is one.
    fn join_ordered_ladder(&self, steps: &[(Pos, OrderKind)]) -> Vec<(Pos, OrderKind)> {
        let carved = || steps.iter().filter(|(_, k)| k.is_ladder()).map(|&(p, _)| p);
        let ends = [
            carved().min_by_key(|p| p.y).map(Pos::down),
            carved().max_by_key(|p| p.y).map(Pos::up),
        ];
        let ordered = ends.into_iter().flatten().find_map(|end| {
            (self.tasks.iter())
                .find(|t| t.target == end)
                .and_then(|t| t.kind.ladder_wall())
        });
        (steps.iter())
            .map(|&(p, k)| match (k, ordered) {
                (OrderKind::Ladder(_), Some(wall)) => (p, OrderKind::Ladder(wall)),
                _ => (p, k),
            })
            .collect()
    }

    /// What `order_ladder` would answer, ordering nothing: each step tried, `Ok` where it would
    /// order; the step refused alone when no ladder level would be. `reaches` is `self.reaches()`
    /// of this state. For the ladder tool's preview, as `check_area`.
    pub fn check_ladder(
        &self,
        steps: &[(Pos, OrderKind)],
        reaches: &[Reach],
    ) -> Vec<(Pos, Result<(), DigError>)> {
        assert!(
            (steps.iter()).all(|&(_, k)| matches!(k, OrderKind::Dig | OrderKind::Ladder(_))),
            "a ladder takes ladder levels and digs"
        );
        let mut scratch = None;
        let mut designated: BTreeSet<Pos> = self.designated_blocks().collect();
        let mut taken: Vec<(Pos, OrderKind)> = Vec::new();
        let mut tried = Vec::with_capacity(steps.len());
        for &(p, kind) in steps {
            let result = match self.check_order_in(&mut scratch, &designated, p, kind, reaches) {
                Err(DigError::Unreachable) => {
                    let (mut later, regions) = self.later(&taken);
                    // Taken whether a dwarf reaches it then or not: out of reach, it waits.
                    takes_later(&mut later, &regions, p, kind).map(|_| ())
                }
                checked => checked,
            };
            let stop = result.is_err();
            if !stop {
                designated.extend(order_blocks(&self.world, p, kind));
                taken.push((p, kind));
            }
            tried.push((p, result));
            if stop {
                break;
            }
        }
        // No level passes: nothing is ordered, not the dig at its end either (a way in to no
        // ladder). Only the step that stopped it is told.
        let levels = (tried.iter().zip(steps)).any(|((_, r), (_, k))| r.is_ok() && k.is_ladder());
        if !levels {
            tried.retain(|(_, r)| r.is_err());
        }
        tried
    }

    /// The world as the colony knows it with every task done, then `more` orders, and the
    /// regions the dwarves walk in there, one per group who can walk to each other.
    fn later(&self, more: &[(Pos, OrderKind)]) -> (World, Vec<Reach>) {
        let tasks: Vec<(Pos, OrderKind)> = (self.tasks.iter())
            .map(|t| (t.target, t.kind))
            .chain(more.iter().copied())
            .collect();
        let (later, _) = world_after(&self.world, &tasks);
        let regions = self.regions_in(&later);
        (later, regions)
    }

    /// The regions the dwarves walk in were the world `later`, but for those with no ground under them there.
    fn regions_in(&self, later: &World) -> Vec<Reach> {
        let mut regions: Vec<Reach> = Vec::new();
        for d in &self.dwarves {
            if later.is_standable(d.pos) && !walked(&regions, d.pos) {
                regions.push(Reach::new(later, &[d.pos]));
            }
        }
        regions
    }

    /// Whether `regions`, brought up to date to `later`, are those of the dwarves (`regions_in`): each who has ground under
    /// him is in one, and none is left without a dwarf.
    fn are_regions_in(&self, later: &World, regions: &[Reach]) -> bool {
        let standing = || (self.dwarves.iter()).filter(|d| later.is_standable(d.pos));
        standing().all(|d| walked(regions, d.pos))
            && (regions.iter()).all(|r| standing().any(|d| r.contains(d.pos)))
    }

    /// Whether a dwarf can get to a cell on the level of block `target`, or under it, to dig it from.
    fn faced(&self, target: Pos, reaches: &[Reach]) -> bool {
        (HORIZONTAL.into_iter()).any(|(dx, dz)| {
            [0, -1]
                .into_iter()
                .any(|dy| walked(reaches, target.offset(dx, dy, dz)))
        }) || (self.world.is_ladder(target.down()) && walked(reaches, target.down()))
    }

    /// The free tasks left for the digging to come to them (`assign`): dug now, it would be from above.
    pub fn waiting_for_digging(&self) -> BTreeSet<OrderId> {
        let free: Vec<Task> = (self.tasks.iter())
            .filter(|t| self.reserved_by(t.id).is_none())
            .copied()
            .collect();
        let roofs = Roofs::new(self, &free, &self.kept_reaches());
        (free
            .iter()
            .filter(|t| roofs.waits(roofs.roofed(t), t.priority)))
        .map(|t| t.id)
        .collect()
    }

    /// True when a dwarf has a task (walks to it or works on it).
    pub(super) fn anyone_digs(&self) -> bool {
        (self.dwarves.iter()).any(|d| d.dig_job().is_some())
    }

    fn task(&self, order: OrderId) -> &Task {
        (self.tasks.iter())
            .find(|t| t.id == order)
            .expect("a reserved or candidate task is in the list")
    }

    /// Takes a task off the list as failed (`OrderFailed`). One of a ladder's orders (a level, or
    /// the dig over its top with levels still to dig) takes the rest of that ladder with it, as a
    /// cancel does (`with_ladders`): its levels are worked one from the next, so a level left
    /// under one that failed would wait forever, or be carved into a stub of ladder nobody asked
    /// for. The levels dug stay, a shorter ladder. One event for it all, `LadderStopped`. The
    /// orders taken off (a dwarf who took one of the others drops it, idle).
    pub(super) fn fail_task(
        &mut self,
        order: OrderId,
        reason: DigError,
        report: &mut TickReport,
    ) -> Vec<OrderId> {
        let task = *self.task(order);
        let gone = self.with_ladders(&BTreeSet::from([order]));
        self.upset.extend(task.room.map(|r| r.room));
        let event = match self.ladder_at(task.target) {
            Some(column) if task.kind.is_ladder() || gone.len() > 1 => {
                self.ladder_stopped(&task, reason, &column, gone.len())
            }
            _ => Event::OrderFailed {
                order,
                target: task.target,
                reason,
            },
        };
        self.drop_tasks(&gone);
        report.events.push(event);
        gone
    }

    /// The journal's line for a `LadderStopped`: which ladder, how far it got, why it stopped,
    /// "Ladder 6 → 1 stopped at level 4: a cavern opens under level 3", or "Ladder 6 → 1 dropped:
    /// a cavern opens under level 5" when not one level was dug. `None` for any other event.
    pub(super) fn ladder_stopped_line(&self, event: &Event) -> Option<String> {
        let Event::LadderStopped {
            target,
            reason,
            from,
            to,
            reached,
            ..
        } = *event
        else {
            return None;
        };
        let why = ladder_stop_reason(&self.world, target, reason);
        let (from, to) = (Level(from), Level(to));
        Some(match reached.map(Level) {
            None => format!("Ladder {from} → {to} dropped: {why}"),
            Some(r) => format!("Ladder {from} → {to} stopped at level {r}: {why}"),
        })
    }

    /// The `LadderStopped` of `task`, one of the orders of the ladder whose blocks are `column`
    /// (`ladder_at`, lowest first), failed for `reason`, `dropped` orders going with it. Which way
    /// it was dug is read from its blocks: down when its dug levels are above the one that failed
    /// (or none is dug and the failed one is not its foot: a ladder dug down starts at its top),
    /// up otherwise. Its dug levels are those next to the end it was dug from, one after another.
    fn ladder_stopped(
        &self,
        task: &Task,
        reason: DigError,
        column: &[Pos],
        dropped: usize,
    ) -> Event {
        let (low, high) = (column[0].y, column[column.len() - 1].y);
        let dug = |p: &&Pos| self.world.is_ladder(**p);
        let down = match column.iter().filter(dug).map(|p| p.y).max() {
            Some(y) => y > task.target.y,
            None => task.target.y != low || column.len() == 1,
        };
        let (from, to, run) = if down {
            let run = column.iter().rev().take_while(|p| dug(p)).count() as i32;
            (high + 1, low, -run)
        } else {
            (
                low,
                high + 1,
                column.iter().take_while(|p| dug(p)).count() as i32,
            )
        };
        Event::LadderStopped {
            order: task.id,
            target: task.target,
            reason,
            from,
            to,
            reached: (run != 0).then_some(from + run),
            dropped: dropped as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::assign::PLANS;
    use super::*;
    use crate::ObjectKind;
    use crate::world::BlockKind;

    /// Open ground at level 3, and from x = 8 on a mountain three blocks high.
    fn mountain() -> World {
        let mut world = World::new(Pos::new(32, 8, 32));
        for z in 0..32 {
            for x in 0..32 {
                for y in 0..=if x >= 8 { 5 } else { 2 } {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        world
    }

    /// A 20 x 20 room drawn in a mountain two blocks behind its face waits at no planning cost:
    /// with ten dwarves idle every tick, its 400 tasks never reach `plan` (no trap check, no path
    /// search), only `assign`'s lookup of the cells next to each in the cached regions. Once its
    /// entrance is ordered, the way in is found and the digging starts.
    #[test]
    fn a_large_waiting_room_costs_no_plan_a_tick() {
        let world = mountain();
        let spawns: Vec<Pos> = (0..10)
            .map(|i| Pos::new(1 + i % 5, 3, 13 + i / 5))
            .collect();
        let mut sim = Sim::with_world(42, world, &spawns);
        let room: Vec<Pos> = (6..26)
            .flat_map(|z| (10..30).map(move |x| Pos::new(x, 3, z)))
            .collect();
        assert!(
            sim.order_area(&room, OrderKind::Dig)
                .iter()
                .all(Result::is_ok)
        );
        assert_eq!(sim.tasks().len(), 400);
        for _ in 0..100 {
            let before = PLANS.with(|n| n.get());
            sim.tick();
            assert_eq!(PLANS.with(|n| n.get()), before, "tick {}", sim.tick_count());
        }
        assert_eq!(sim.tasks().len(), 400);
        for x in [8, 9] {
            sim.order_dig(Pos::new(x, 3, 15)).unwrap();
        }
        let before = PLANS.with(|n| n.get());
        for _ in 0..300 {
            sim.tick();
        }
        assert!(PLANS.with(|n| n.get()) > before);
        assert!(sim.tasks().len() < 400, "the room's digging began");
    }

    /// `area_waves` told plainly: the regions found anew, and each wave on a new copy of the world.
    fn plain_waves(sim: &Sim, targets: &[Pos], kind: OrderKind) -> Vec<Result<usize, DigError>> {
        let reaches = sim.reaches();
        let mut clicks = sim.clone();
        let mut taken = Vec::new();
        let mut results: Vec<Result<usize, DigError>> = (targets.iter())
            .map(|&p| {
                let designated = clicks.designated_blocks().collect();
                clicks.check_order_in(&mut None, &designated, p, kind, &reaches)?;
                clicks.push_whole(p, kind);
                taken.push((p, kind));
                Ok(0)
            })
            .collect();
        for wave in 1.. {
            let (mut later, regions) = sim.later(&taken);
            let before = taken.len();
            for (result, &p) in results.iter_mut().zip(targets) {
                if *result == Err(DigError::Unreachable) {
                    match takes_later(&mut later, &regions, p, kind) {
                        Ok(true) => {
                            *result = Ok(wave);
                            taken.push((p, kind));
                        }
                        Ok(false) => {}
                        Err(reason) => *result = Err(reason),
                    }
                }
            }
            if taken.len() == before {
                break;
            }
        }
        for r in &mut results {
            if *r == Err(DigError::Unreachable) {
                *r = Ok(usize::MAX);
            }
        }
        results
    }

    /// Drags given one on top of the other in a colony at work at the foot of a mountain, one dwarf apart on its top, which has its regions and its
    /// copy of the world kept: each gives the orders `plain_waves` tells, in its order, and leaves the copy as it was.
    #[test]
    fn an_area_is_ordered_from_what_is_kept_as_from_scratch() {
        let mut world = mountain();
        for (x, z) in (0..32).flat_map(|x| (0..32).map(move |z| (x, z))) {
            if (x * 7 + z * 3) % 11 == 0 && x != 1 {
                world.add_object(ObjectKind::Tree, Pos::new(x, if x >= 8 { 6 } else { 3 }, z));
            }
        }
        let spawns: Vec<Pos> = (0..5)
            .map(|i| Pos::new(1, 3, 10 + 2 * i))
            .chain([Pos::new(20, 6, 20)])
            .collect();
        let start = Sim::with_world(42, world, &spawns);
        let mut sim = start.clone();
        let mut seed: u64 = 7;
        let mut next = |n: i32| {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        let (mut warm, mut waiting, mut refused) = (0, 0, 0);
        let mut taken = [0; 3];
        // Drags with a second wave or more while dwarves are apart, and drags to smooth that gave an order.
        let (mut apart, mut smoothed) = (0, 0);
        for round in 0..300 {
            if round % 10 == 0 {
                sim = start.clone(); // before the digs join the two groups for good
            }
            let (kind, y) = [
                (OrderKind::Dig, 3),
                (OrderKind::Dig, 4),
                (OrderKind::DigDown, 2),
                (OrderKind::DigDown, 5),
                (OrderKind::Fell, 3),
                (OrderKind::Fell, 6),
                (OrderKind::Smooth, 3),
                (OrderKind::Smooth, 5),
            ][next(8) as usize];
            let low = Pos::new(next(24), y, next(24));
            let (w, h) = (1 + next(9), 1 + next(9));
            let targets: Vec<Pos> = (0..h)
                .flat_map(|z| (0..w).map(move |x| low.offset(x, 0, z)))
                .filter(|&p| sim.world.in_bounds(p))
                .collect();
            let waves = plain_waves(&sim, &targets, kind);
            let mut plain: Vec<(usize, Pos)> = (waves.iter().zip(&targets))
                .filter_map(|(w, &p)| Some(((*w).ok()?, p)))
                .collect();
            plain.sort_by_key(|&(w, _)| w);
            let deep = waves
                .iter()
                .any(|w| w.is_ok_and(|w| (2..usize::MAX).contains(&w)));
            apart += usize::from(deep && sim.reaches().len() > 1);
            smoothed += usize::from(kind == OrderKind::Smooth && !plain.is_empty());
            let queued = sim.tasks.len();
            warm += usize::from(sim.reach_cache.0.is_some());
            let results = sim.order_area(&targets, kind);
            assert_eq!(
                (results.iter().map(|r| r.err())).collect::<Vec<_>>(),
                (waves.iter().map(|w| w.err())).collect::<Vec<_>>(),
                "round {round}"
            );
            assert_eq!(
                (sim.tasks[queued..].iter().map(|t| t.target)).collect::<Vec<_>>(),
                (plain.iter().map(|&(_, p)| p)).collect::<Vec<_>>(),
                "round {round}"
            );
            sim.assert_scratch_is_the_world();
            for wave in waves {
                *match wave {
                    Ok(usize::MAX) => &mut waiting,
                    Ok(w) => &mut taken[w.min(2)],
                    Err(_) => &mut refused,
                } += 1;
            }
            for _ in 0..100 {
                sim.tick();
            }
        }
        let seen = [warm, taken[0], taken[1], taken[2], waiting, refused];
        assert!(seen.iter().all(|&n| n > 20), "{seen:?}");
        assert!(apart > 10 && smoothed > 3, "{apart} {smoothed}");
    }

    /// Clicks of every kind in a game under way are answered as by the same game with nothing kept, where the world is flooded and copied
    /// for each; what is kept after them is what it would be anew, and the game goes on the same.
    #[test]
    fn a_click_is_answered_from_what_is_kept_as_anew() {
        let mut sim = Sim::with_size(42, Pos::new(48, 24, 48), 8, true);
        let d = sim.dwarves[0].pos;
        let mut seed: u64 = 11;
        let mut next = |n: i32| {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % n as u64) as i32
        };
        let mut told = [0; 4];
        for round in 0..1500 {
            let kind = [
                OrderKind::Dig,
                OrderKind::Dig,
                OrderKind::DigDown,
                OrderKind::RampDown(Dir::ALL[next(4) as usize]),
                OrderKind::Fell,
                OrderKind::Smooth,
            ][next(6) as usize];
            let p = d.offset(next(24) - 12, next(7) - 5, next(24) - 12);
            let mut anew = sim.clone();
            (anew.reach_cache, anew.scratch) = Default::default();
            let reaches = anew.reaches();
            let plain = anew.check_order_with(p, kind, &reaches);
            assert_eq!(
                sim.check_order(p, kind),
                plain,
                "round {round}: {kind:?} {p:?}"
            );
            told[0] += usize::from(sim.reach_cache.0.is_some());
            told[1] += usize::from(plain.is_ok());
            told[2] += usize::from(plain == Err(DigError::Unreachable));
            told[3] += usize::from(plain.is_err_and(|e| e.refuses()));
            assert_eq!(sim.order(p, kind), anew.order(p, kind), "round {round}");
            assert!(sim == anew, "round {round}");
            sim.assert_scratch_is_the_world();
            for _ in 0..next(12) {
                assert_eq!(sim.tick(), anew.tick(), "round {round}");
            }
            assert!(sim == anew, "round {round}");
        }
        assert!(told.iter().all(|&n| n > 50), "{told:?}");
    }
}
