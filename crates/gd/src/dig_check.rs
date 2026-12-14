//! Hover feedback asks "can this order be given on this block?" every frame, for a block that
//! changes whenever the mouse or camera moves. `Sim::check_order` answers with a flood fill per
//! dwarf of where he can walk (about 4.5 ms unoptimised on the generated world), plus one more of
//! the world with the order done for the trap rule, so the view keeps the first (`Sim::reaches`)
//! and the answers for the last block asked about (a ramp tool asks for each of its four
//! directions), and redoes them only when the blocks, the orders or a dwarf's cell change.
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
        let reaches = self.reaches.get_or_insert_with(|| sim.reaches());
        let answer = sim.check_order_with(block, kind, reaches);
        answers.push((kind, answer));
        answer
    }

    /// Call after each tick with the dwarves' cells from before it.
    pub fn note_tick(&mut self, report: &TickReport, cells_before: &[Pos], sim: &Sim) {
        let orders_changed = report.events.iter().any(|e| {
            matches!(
                e,
                Event::OrderStarted { .. }
                    | Event::OrderCompleted { .. }
                    | Event::OrderFailed { .. }
            )
        });
        let dwarves_moved = sim
            .dwarves()
            .iter()
            .map(|d| d.pos)
            .ne(cells_before.iter().copied());
        if !report.changed_blocks.is_empty() || orders_changed || dwarves_moved {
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
    use terrier_sim::BlockKind;

    /// Drives a sim the way the bridge does, comparing the cached answer with a fresh
    /// `check_dig` after every tick of a walk-and-dig order.
    #[test]
    fn cached_answer_follows_orders_digging_and_walking() {
        let mut sim = Sim::new(42);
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
            let cells: Vec<Pos> = sim.dwarves().iter().map(|dw| dw.pos).collect();
            let report = sim.tick();
            cache.note_tick(&report, &cells, &sim);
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
}
