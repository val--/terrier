//! What the views need to show a pickaxe hit, engine-free, derived from the tick that reported
//! it: which face of the target the dwarf strikes and what the target is made of. The sim's
//! `DigHit` gives the target and the hit count; these two follow from the dwarf's cell and the
//! tick's block changes.

use terrier_sim::{BlockChange, BlockKind, Pos, World};

/// Outward normal of the face of `target` that a dwarf standing in cell `dwarf` strikes. A dwarf
/// digs from a cell horizontally next to the target, one level up, level or one level down (see
/// `terrier_sim::sim::dig_spots`): the side facing its column if that side is open, else the
/// top (dwarf above) or bottom (dwarf below) if open, else that side anyway (a buried block).
/// A ramp has no face on its low side: a dwarf there strikes its slope, reported as the top
/// (`(0, 1, 0)`; the views know the block is a ramp and tilt it).
pub fn struck_face(world: &World, dwarf: Pos, target: Pos) -> Pos {
    let side = Pos::new(
        (dwarf.x - target.x).signum(),
        0,
        (dwarf.z - target.z).signum(),
    );
    if let Some(d) = world.ramp(target) {
        let (dx, dz) = d.opposite().delta();
        if (side.x, side.z) == (dx, dz) {
            return Pos::new(0, 1, 0);
        }
    }
    let open = |n: Pos| !world.is_full(target.offset(n.x, n.y, n.z));
    if open(side) {
        return side;
    }
    let vertical = Pos::new(0, (dwarf.y - target.y).signum(), 0);
    if vertical.y != 0 && open(vertical) {
        vertical
    } else {
        side
    }
}

/// Kind of the block a hit landed on, given the same tick's block changes: what that tick removed
/// (or carved into a ramp) at `target` if the hit finished it, else what is there now.
pub fn struck_kind(world: &World, changed: &[BlockChange], target: Pos) -> BlockKind {
    changed
        .iter()
        .find(|c| c.pos == target)
        .map_or_else(|| world.get(target), |c| c.from.kind())
}

/// What a foot in `cell` comes down on: the ramp or the stairs in it, else the block under it. Air: nothing.
pub fn trodden_kind(world: &World, cell: Pos) -> BlockKind {
    let within = world.get(cell);
    if within.is_solid() {
        within
    } else {
        world.get(cell.down())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{Event, Sim};

    /// 8 x 8 x 8, rock up to y = 2: a dwarf at (2, 3, 2) stands on it.
    fn flat() -> World {
        let mut w = World::new(Pos::new(8, 8, 8));
        for y in 0..3 {
            for z in 0..8 {
                for x in 0..8 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        w
    }

    const DWARF: Pos = Pos::new(2, 3, 2);

    #[test]
    fn a_ramp_is_struck_on_its_slope_from_below_or_above_and_on_its_side_from_beside() {
        let mut w = flat();
        let ramp = Pos::new(3, 3, 2); // rising to +x, leaning on (4, 3, 2)
        w.set(Pos::new(4, 3, 2), BlockKind::Rock);
        w.set_ramp(ramp, BlockKind::Rock, terrier_sim::Dir::PlusX);
        let up = Pos::new(0, 1, 0);
        assert_eq!(
            struck_face(&w, Pos::new(2, 3, 2), ramp),
            up,
            "from its foot"
        );
        assert_eq!(struck_face(&w, Pos::new(4, 4, 2), ramp), up, "from its top");
        assert_eq!(
            struck_face(&w, Pos::new(3, 3, 3), ramp),
            Pos::new(0, 0, 1),
            "from beside"
        );
    }

    #[test]
    fn foot_level_target_is_struck_on_the_side_facing_the_dwarf() {
        let mut w = flat();
        w.set(Pos::new(3, 3, 2), BlockKind::Dirt);
        w.set(Pos::new(2, 3, 1), BlockKind::Dirt);
        assert_eq!(
            struck_face(&w, DWARF, Pos::new(3, 3, 2)),
            Pos::new(-1, 0, 0)
        );
        assert_eq!(struck_face(&w, DWARF, Pos::new(2, 3, 1)), Pos::new(0, 0, 1));
    }

    #[test]
    fn floor_level_target_is_struck_on_top() {
        // The block diagonally below: its side toward the dwarf is the dwarf's own floor.
        let w = flat();
        assert_eq!(struck_face(&w, DWARF, Pos::new(3, 2, 2)), Pos::new(0, 1, 0));
    }

    #[test]
    fn head_level_target_is_struck_on_the_side_or_from_below() {
        let mut w = flat();
        let target = Pos::new(3, 4, 2);
        w.set(target, BlockKind::Rock);
        assert_eq!(struck_face(&w, DWARF, target), Pos::new(-1, 0, 0));
        // A low ceiling over the dwarf closes that side; the bottom is open over (3, 3, 2).
        w.set(Pos::new(2, 4, 2), BlockKind::Rock);
        assert_eq!(struck_face(&w, DWARF, target), Pos::new(0, -1, 0));
    }

    #[test]
    fn buried_target_falls_back_to_the_side() {
        let mut w = flat();
        w.set(Pos::new(3, 3, 2), BlockKind::Rock);
        assert_eq!(
            struck_face(&w, DWARF, Pos::new(3, 2, 2)),
            Pos::new(-1, 0, 0)
        );
    }

    #[test]
    fn a_foot_treads_the_block_under_it_or_the_ramp_it_is_in() {
        let mut w = flat();
        w.set(Pos::new(2, 2, 2), BlockKind::Grass);
        w.set_ramp(Pos::new(3, 3, 2), BlockKind::Grass, terrier_sim::Dir::PlusX);
        let trodden = |x, y| trodden_kind(&w, Pos::new(x, y, 2));
        assert_eq!(trodden(2, 3), BlockKind::Grass);
        assert_eq!(trodden(1, 3), BlockKind::Rock);
        assert_eq!(trodden(3, 3), BlockKind::Grass, "a slope of the meadow");
        assert_eq!(trodden(1, 5), BlockKind::Air);
    }

    /// Every hit of a real dig reports the target's kind, the breaking one too (the block is air
    /// by then).
    #[test]
    fn kind_is_known_on_every_hit_including_the_break() {
        let mut w = flat();
        let target = Pos::new(4, 3, 2);
        w.set(target, BlockKind::Dirt);
        let mut sim = Sim::with_world(1, w, &[DWARF]);
        sim.order_dig(target).unwrap();
        let mut hits = Vec::new();
        for _ in 0..200 {
            let report = sim.tick();
            for e in &report.events {
                if let Event::DigHit {
                    hit, hits_needed, ..
                } = *e
                {
                    let kind = struck_kind(sim.world(), &report.changed_blocks, target);
                    hits.push((hit, hits_needed, kind, sim.world().get(target)));
                }
            }
        }
        let needed = BlockKind::Dirt.dig_hits().unwrap();
        assert_eq!(hits.len(), needed as usize);
        for &(hit, hits_needed, kind, now) in &hits {
            assert_eq!((hits_needed, kind), (needed, BlockKind::Dirt), "hit {hit}");
            assert_eq!(now == BlockKind::Air, hit == needed, "hit {hit}");
        }
    }
}
