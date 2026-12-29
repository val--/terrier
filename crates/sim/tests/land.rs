//! The calm lowland of a new game, and the rounded rises of the meadow.

use terrier_sim::world::{HORIZONTAL, ObjectKind, World, bank_height};
use terrier_sim::worldgen::{Land, generate_land};
use terrier_sim::{BlockKind, Pos};

const SIZE: Pos = Pos::new(128, 24, 128);
/// West of the mountain's foot on every seed tried.
const LOWLAND: i32 = 50;

fn floor(w: &World, x: i32, z: i32) -> i32 {
    (0..SIZE.y)
        .rev()
        .find(|&y| w.is_full(Pos::new(x, y, z)))
        .unwrap()
        + 1
}

/// How many cells of the lowland lie under a step up, and how many of those have no ramp.
fn steps(w: &World) -> (usize, usize) {
    let (mut under, mut bare) = (0, 0);
    for z in 1..SIZE.z - 1 {
        for x in 1..LOWLAND {
            let y = floor(w, x, z);
            if HORIZONTAL
                .iter()
                .any(|&(dx, dz)| floor(w, x + dx, z + dz) > y)
            {
                under += 1;
                bare += w.ramp(Pos::new(x, y, z)).is_none() as usize;
            }
        }
    }
    (under, bare)
}

#[test]
fn the_calm_land_has_far_fewer_steps_and_a_ramp_up_nearly_each() {
    for seed in [1, 7, 42, 99] {
        let of = |land| steps(&generate_land(seed, SIZE, false, land).world);
        let ((calm, bare), (broken, _)) = (of(Land::Calm), of(Land::Broken));
        assert!(calm > 0, "seed {seed}: all flat");
        assert!(
            2 * calm < broken,
            "seed {seed}: {calm} steps, {broken} on the broken land"
        );
        assert!(
            20 * bare <= calm,
            "seed {seed}: {bare} of {calm} steps without a ramp"
        );
    }
}

#[test]
fn the_ground_is_the_same_on_both_sides_of_an_edge_between_banks() {
    let w = generate_land(42, SIZE, false, Land::Broken).world;
    let mut seen = 0;
    for z in 1..SIZE.z - 1 {
        for x in 1..LOWLAND {
            let p = Pos::new(x, floor(&w, x, z), z);
            for (q, east) in [(p.offset(1, 0, 0), true), (p.offset(0, 0, 1), false)] {
                if w.bank(p).is_none() || w.bank(q).is_none() {
                    continue;
                }
                seen += 1;
                for t in [0.0, 0.3, 0.5, 0.8, 1.0] {
                    let (a, b) = if east {
                        (w.feet_height(p, 1.0, t), w.feet_height(q, 0.0, t))
                    } else {
                        (w.feet_height(p, t, 1.0), w.feet_height(q, t, 0.0))
                    };
                    assert!((a - b).abs() < 1e-4, "{p:?} {q:?} at {t}: {a} {b}");
                }
            }
        }
    }
    assert!(seen > 100, "{seen}");
}

#[test]
fn a_bank_goes_from_its_low_corners_to_its_high_ones() {
    for n in 0..16 {
        let up = [0, 1, 2, 3].map(|i| n >> i & 1 == 1);
        for (i, (x, z)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                bank_height(up, x, z),
                up[i] as u8 as f32,
                "{up:?} corner {i}"
            );
        }
        for k in 0..=100 {
            let h = bank_height(up, (k % 10) as f32 / 10.0, (k / 10) as f32 / 10.0);
            assert!((0.0..=1.0).contains(&h), "{up:?}: {h}");
        }
    }
}

#[test]
fn a_step_is_drawn_as_a_slope_only_where_a_ramp_leads_up_it() {
    let mut w = generate_land(42, SIZE, false, Land::Calm).world;
    let mut taken = 0;
    for z in 1..SIZE.z - 1 {
        for x in 1..LOWLAND {
            let p = Pos::new(x, floor(&w, x, z), z);
            if w.ramp(p).is_some() && w.bank(p).is_some() {
                w.set(p, BlockKind::Air);
                assert_eq!(w.bank(p), None, "{p:?}");
                taken += 1;
            }
        }
    }
    assert!(taken > 100, "{taken}");
}

#[test]
fn the_trees_of_the_calm_land_stand_clear_of_each_other() {
    for seed in [1, 7, 42] {
        let w = generate_land(seed, SIZE, false, Land::Calm).world;
        let trees: Vec<Pos> = (w.objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .map(|o| o.pos)
            .collect();
        assert!(trees.len() > 100, "seed {seed}: {} trees", trees.len());
        for (i, a) in trees.iter().enumerate() {
            for b in &trees[i + 1..] {
                let (dx, dz) = (a.x - b.x, a.z - b.z);
                assert!(dx * dx + dz * dz >= 9, "seed {seed}: {a:?} {b:?}");
            }
        }
    }
}
