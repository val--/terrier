//! Hover feedback asks "can this order be given on this block?" every frame, for a block that
//! changes whenever the mouse or camera moves. `Sim::check_order` answers with a flood fill per
//! group of dwarves of where they can walk (`Sim::reaches`, the costly part; README,
//! "Performance"), plus, for the trap rule, one of the world with the order done when the check
//! near the changed blocks cannot clear it. So the view keeps the regions and the answers for the
//! last block asked about (a ramp tool asks for each of its four directions), and drops them only
//! when blocks change or are revealed, when a tree is felled, when a task completes or fails
//! (taking or releasing one changes no answer), when a dwarf changes region (`Sim::reaches_hold`;
//! a dwarf walking around his region changes nothing), or when an order is given or the sim
//! replaced (`invalidate`).
//! Engine-free.

use terrier_sim::path::Reach;
use terrier_sim::{DigError, Event, OrderKind, Pos, Sim, TickReport};

/// A check's answer for one order kind.
type Answer = (OrderKind, Result<(), DigError>);

#[derive(Default)]
pub struct DigCheckCache {
    reaches: Option<Vec<Reach>>,
    /// The last block asked about, and its answers so far, by order kind.
    last: Option<(Pos, Vec<Answer>)>,
}

impl DigCheckCache {
    /// Same answer as `sim.check_order(block, kind)`.
    pub fn check(&mut self, sim: &Sim, block: Pos, kind: OrderKind) -> Result<(), DigError> {
        if self.last.as_ref().is_none_or(|(b, _)| *b != block) {
            self.last = Some((block, Vec::new()));
        }
        let (_, answers) = self.last.as_mut().expect("set just above");
        if let Some(&(_, answer)) = answers.iter().find(|(k, _)| *k == kind) {
            return answer;
        }
        let reaches = self.reaches.get_or_insert_with(|| sim.kept_reaches());
        let answer = sim.check_order_with(block, kind, reaches);
        answers.push((kind, answer));
        answer
    }

    /// `sim.reaches()`, kept until it may change.
    pub fn reaches(&mut self, sim: &Sim) -> &[Reach] {
        self.reaches.get_or_insert_with(|| sim.kept_reaches())
    }

    /// Call after each tick.
    pub fn note_tick(&mut self, report: &TickReport, sim: &Sim) {
        // Taking or releasing a task changes no answer: the checks count every task, reserved
        // or not.
        let tasks_changed = report.events.iter().any(|e| {
            matches!(
                e,
                Event::OrderCompleted { .. }
                    | Event::OrderFailed { .. }
                    | Event::LadderStopped { .. }
                    | Event::RoomReplanned { .. }
            )
        });
        let world_changed = !report.changed_blocks.is_empty()
            || !report.revealed.is_empty()
            || !report.felled.is_empty();
        let regions_changed = (self.reaches.as_ref()).is_some_and(|r| !sim.reaches_hold(r));
        if world_changed || tasks_changed || regions_changed {
            self.invalidate();
        }
    }

    /// Forgets the flood fills and the last answer (call after giving an order).
    pub fn invalidate(&mut self) {
        self.reaches = None;
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{BlockKind, ObjectKind};

    /// Drives a sim the way the bridge does, comparing the cached answer with a fresh
    /// `check_dig` after every tick of a walk-and-dig order.
    #[test]
    fn cached_answer_follows_orders_digging_and_walking() {
        let mut sim = Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let s = sim.world().size();
        let d = sim.dwarves()[0].pos;
        let blocks: Vec<Pos> = (1..s.y)
            .flat_map(|y| (0..s.z).flat_map(move |z| (0..s.x).map(move |x| Pos::new(x, y, z))))
            .filter(|&p| sim.world().get(p) != BlockKind::Air)
            .collect();
        let distance = |p: &Pos| (p.x - d.x).abs() + (p.z - d.z).abs();
        let mut by_distance: Vec<Pos> = blocks
            .iter()
            .copied()
            .filter(|p| distance(p) >= 6)
            .collect();
        by_distance.sort_by_key(distance);
        let target = by_distance
            .into_iter()
            .find(|&p| sim.check_dig(p).is_ok())
            .expect("a diggable block a few steps away");
        let mut cache = DigCheckCache::default();
        let agree = |sim: &Sim, cache: &mut DigCheckCache, probes: &[Pos], when: &str| {
            for &p in probes {
                for kind in [
                    OrderKind::Dig,
                    OrderKind::DigDown,
                    OrderKind::RampDown(terrier_sim::Dir::PlusX),
                    OrderKind::RampDown(terrier_sim::Dir::MinusZ),
                    OrderKind::RampUp(terrier_sim::Dir::PlusZ),
                ] {
                    assert_eq!(
                        cache.check(sim, p, kind),
                        sim.check_order(p, kind),
                        "{p:?} {kind:?} {when}"
                    );
                }
            }
        };
        // Digging the target changes what can be reached around it.
        let around: Vec<Pos> = (-1..=1)
            .flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| target.offset(x, y, z))))
            .collect();
        let unreachable = blocks
            .iter()
            .copied()
            .find(|&p| sim.check_dig(p) == Err(DigError::Unreachable))
            .expect("an unreachable block");

        agree(&sim, &mut cache, &around, "at start");
        sim.order_dig(target).unwrap();
        cache.invalidate();
        agree(&sim, &mut cache, &[target, unreachable], "after the order");
        assert_eq!(
            cache.check(&sim, target, OrderKind::Dig),
            Err(DigError::AlreadyOrdered)
        );

        let mut ticks = 0;
        while sim.world().get(target) != BlockKind::Air {
            let report = sim.tick();
            cache.note_tick(&report, &sim);
            ticks += 1;
            let under = sim.dwarves()[0].pos.down();
            agree(
                &sim,
                &mut cache,
                &[target, under],
                &format!("after tick {ticks}"),
            );
            assert!(ticks < 2000, "dig never completed");
        }
        agree(&sim, &mut cache, &around, "after the dig");
        assert_eq!(
            cache.check(&sim, target, OrderKind::Dig),
            Err(DigError::NotSolid)
        );
    }

    /// A fell order, from the order to the tree gone: the cached answers for the tree's cell and
    /// the cells round it match a fresh check after every tick (a felled tree changes no block,
    /// only the world's objects), and once it is down the cell has no tree to fell.
    #[test]
    fn cached_answer_follows_a_felled_tree() {
        let mut sim = Sim::with_dwarves(42, terrier_sim::START_DWARVES, true);
        let tree = (sim.world().objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .map(|o| o.pos)
            .find(|&p| sim.check_order(p, OrderKind::Fell).is_ok())
            .expect("a tree a dwarf can fell");
        let probes: Vec<Pos> = (-1..=1)
            .flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| tree.offset(x, y, z))))
            .collect();
        let mut cache = DigCheckCache::default();
        let agree = |sim: &Sim, cache: &mut DigCheckCache, when: &str| {
            for &p in &probes {
                for kind in [OrderKind::Fell, OrderKind::Dig, OrderKind::DigDown] {
                    assert_eq!(
                        cache.check(sim, p, kind),
                        sim.check_order(p, kind),
                        "{p:?} {kind:?} {when}"
                    );
                }
            }
        };
        agree(&sim, &mut cache, "at start");
        sim.order(tree, OrderKind::Fell).unwrap();
        cache.invalidate();
        let mut ticks = 0;
        loop {
            let report = sim.tick();
            cache.note_tick(&report, &sim);
            ticks += 1;
            agree(&sim, &mut cache, &format!("after tick {ticks}"));
            if report.felled.contains(&tree) {
                break;
            }
            assert!(ticks < 2000, "the tree was never felled");
        }
        assert_eq!(
            cache.check(&sim, tree, OrderKind::Fell),
            Err(DigError::NoTree)
        );
    }
}
