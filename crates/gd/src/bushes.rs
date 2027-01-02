//! The bushes of the meadow as modelled: `bushes.txt`, written by `tools/blender/make_bushes.py`, which tells what its lines hold.

use std::sync::LazyLock;

/// A corner of a leaf: where it is from the foot of the bush (blocks), its normal, and its light.
#[derive(Clone, Copy)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    pub light: f32,
}

#[derive(Default)]
pub struct Bush {
    pub leaves: Vec<[Corner; 3]>,
    /// Where a berry or a blossom goes, and which bunch it is of.
    pub berries: Vec<([f32; 3], u32)>,
}

pub static BUSHES: LazyLock<Vec<Bush>> = LazyLock::new(|| read(include_str!("bushes.txt")));

fn read(text: &str) -> Vec<Bush> {
    let mut all: Vec<Bush> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let kind = words.next();
        let n: Vec<f32> = words.map(|w| w.parse().expect("a number")).collect();
        let at = |k: usize| [n[k], n[k + 1], n[k + 2]].map(|v| v / 1000.0);
        match kind {
            Some("t") => {
                let corner = |k: usize| Corner {
                    at: at(k),
                    normal: [n[k + 3], n[k + 4], n[k + 5]].map(|v| v / 100.0),
                    light: n[k + 6] / 100.0,
                };
                let bush = all.last_mut().expect("a bush first");
                bush.leaves.push([corner(0), corner(7), corner(14)]);
            }
            Some("b") => {
                let bush = all.last_mut().expect("a bush first");
                bush.berries.push((at(0), n[3] as u32));
            }
            _ => all.push(Bush::default()),
        }
    }
    all
}
