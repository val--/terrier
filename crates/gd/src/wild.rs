//! What grows or lies wild on the 3D view's meadow besides its tufts of grass (`grass.rs`), where the sim says (`terrier_sim::wild`:
//! of it all, the berries alone are part of the game), not where something is ordered, stored or
//! lying, engine-free: bushes and clumps of flowers in patches, flat mossy stones and old stumps here
//! and there. All low, in facets as the trees, and unlike what the game counts: the stones lie flat and
//! green, half sunk (those dug stand up, pale grey), the stumps are grey and rotten.

use std::sync::LazyLock;

pub use terrier_sim::wild::{Wild, on_a_way, wild};
use terrier_sim::wild::{bears, hash, share};
use terrier_sim::{CHUNK_SIZE, Pos};

use crate::bushes::BUSHES;
use crate::mesher::{GRASS_ALPHA, MeshData, cross};
use crate::palette::block_color;

/// `MeshData::ramps` of what stands here, by which the shaders know it: seen from further than the tufts.
pub const WILD: f32 = 4.0;
/// The same for a bush, which the wind bends less, and for a stone or a stump, which it leaves still.
pub const BUSH: f32 = 5.0;
pub const STILL: f32 = 6.0;
/// Nothing is higher than this over its ground, in blocks.
#[cfg(test)]
pub const HIGHEST: f32 = 0.42;
/// From so far that a block is under this many pixels, none of it shows, nor a tuft of grass, which goes sooner: `stands` in `view3d::SHARED`.
const PIXELS: f32 = 9.0;
/// A chunk's are left out a little further than that: they never come late.
const PIXELS_MARGIN: f32 = 0.9;

/// Whether nothing that grows in the chunk whose lowest corner is `low` shows to a camera at `eye`, `back` its backward axis: a block
/// one away from it along its view is `scale` pixels.
pub fn is_too_small(low: [f32; 3], eye: [f32; 3], back: [f32; 3], scale: f32) -> bool {
    // How far its nearest corner is, along the view.
    let near: f32 = (0..3)
        .map(|a| (eye[a] - low[a]) * back[a] - (CHUNK_SIZE as f32 * back[a]).max(0.0))
        .sum();
    near > 0.0 && scale / near < PIXELS * PIXELS_MARGIN
}

/// sRGB. The bushes' greens lie between the meadow's and the crowns'.
const LEAVES: [[f32; 3]; 3] = [[0.33, 0.53, 0.22], [0.40, 0.57, 0.23], [0.28, 0.48, 0.25]];
/// One bush in three bears berries (`terrier_sim::wild::bears`), or, picked, some of these till they are back.
const BLOSSOM: [[f32; 3]; 2] = [[0.95, 0.93, 0.86], [0.93, 0.86, 0.60]];
/// The flowers of a patch are of one kind. None near a dwarf's ring or an order's orange.
const PETALS: [[f32; 3]; 4] = [
    [0.96, 0.95, 0.92],
    [0.95, 0.86, 0.42],
    [0.76, 0.68, 0.84],
    [0.95, 0.93, 0.80],
];
/// Redder than an order's orange, and than anything else on the meadow.
const BERRIES: [[f32; 3]; 2] = [[0.80, 0.10, 0.16], [0.68, 0.06, 0.17]];
/// The heart of a blossom.
const EYE: [f32; 3] = [0.93, 0.74, 0.28];
/// The modelled light is that of the sky alone, darker than the greens are meant.
const LEAF_LIGHT: f32 = 1.15;
const STEM: [f32; 3] = [0.36, 0.55, 0.25];
const MOSSY: [[f32; 3]; 2] = [[0.45, 0.50, 0.42], [0.41, 0.49, 0.34]];
const ROTTEN_BARK: [f32; 3] = [0.33, 0.29, 0.24];
const ROTTEN_WOOD: [f32; 3] = [0.56, 0.50, 0.40];

/// Where a dwarf can rest a foot on the stone or the stump of the open grass block `p`: from the block's corner,
/// x and z, and how high over its top; `None` for what is too soft.
pub fn footrest(p: Pos) -> Option<[f32; 3]> {
    let what = wild(p)?;
    let at = origin(p, what);
    match what {
        Wild::Stone => {
            let (_, out, a) = STONES[0];
            let a = stones_turn(p) + a;
            Some([at[0] + a.cos() * out, 0.1, at[1] + a.sin() * out])
        }
        // On the highest of its ragged rim: lower, the boot was in it.
        Wild::Stump => {
            let rim = (0..STUMP_SIDES)
                .map(|i| share(p.x, p.z, 230 + i as u32))
                .fold(0.0, f32::max);
            Some([at[0], STUMP_TOP + STUMP_RAGGED * rim, at[1]])
        }
        Wild::Bush | Wild::Flowers => None,
    }
}

/// Where in its block what is wild there has its middle (x, z): stones and stumps towards a corner, clear of the boots of
/// who walks or stands there.
fn origin(p: Pos, what: Wild) -> [f32; 2] {
    let off = match what {
        Wild::Flowers | Wild::Bush => {
            return [110, 111].map(|salt| 0.45 + 0.1 * share(p.x, p.z, salt));
        }
        Wild::Stone => 0.26,
        Wild::Stump => 0.24,
    };
    let a = corner(p);
    [a.cos(), a.sin()].map(|way| 0.5 + off * way.signum())
}

/// The way from the middle of its block to the corner it is near.
fn corner(p: Pos) -> f32 {
    std::f32::consts::FRAC_PI_2 * ((hash(p.x, p.z, 112) & 3) as f32 + 0.5)
}

/// How a clump of stones is turned: the small ones along the sides of its block, not towards its middle.
fn stones_turn(p: Pos) -> f32 {
    corner(p) + 1.47 + 0.2 * (share(p.x, p.z, 170) - 0.5)
}

/// The stones of a clump: how big each is, how far from its middle and which way.
const STONES: [(f32, f32, f32); 3] = [(0.84, 0.05, 3.1), (0.57, 0.135, 0.0), (0.3, 0.21, 0.9)];

const STUMP_SIDES: usize = 7;
/// How high its top is, and how much higher its rim at most: low enough for a dwarf to bend his knee over it, his hip
/// being at 0.34 and his shin 0.14 long.
const STUMP_TOP: f32 = 0.09;
const STUMP_RAGGED: f32 = 0.035;

/// `ripe`: a bush that bears is full of berries.
pub fn add_wild(mesh: &mut MeshData, p: Pos, what: Wild, ripe: bool) {
    let r = |salt: u32| share(p.x, p.z, salt);
    let mut on = Ground {
        mesh,
        p,
        kind: match what {
            Wild::Flowers => WILD,
            Wild::Bush => BUSH,
            Wild::Stone | Wild::Stump => STILL,
        },
        at: origin(p, what),
    };
    match what {
        Wild::Bush => bush(&mut on, &r, ripe),
        Wild::Flowers => flowers(&mut on, &r),
        Wild::Stone => stones(&mut on),
        Wild::Stump => stump(&mut on, &r),
    }
}

const BERRY: f32 = 0.031;

/// One of the modelled ones (`bushes.rs`), turned its own way.
fn bush(on: &mut Ground, r: &impl Fn(u32) -> f32, ripe: bool) {
    let model = &BUSHES[hash(on.p.x, on.p.z, 113) as usize % BUSHES.len()];
    let leaf = LEAVES[hash(on.p.x, on.p.z, 112) as usize % LEAVES.len()];
    on.shade(0.36);
    let (sin, cos) = (std::f32::consts::TAU * r(114)).sin_cos();
    let size = 0.88 + 0.12 * r(121);
    let turn = |[x, y, z]: [f32; 3]| [x * cos - z * sin, y, x * sin + z * cos];
    let put = |at: [f32; 3]| turn(at).map(|v| v * size);
    for corners in &model.leaves {
        // Yellower in the light, bluer in the shade.
        let colors = corners.map(|c| {
            let warm = c.light - 0.8;
            let tint = [1.0 + 0.35 * warm, 1.0, 1.0 - 0.25 * warm];
            std::array::from_fn(|k| (leaf[k] * tint[k] * c.light * LEAF_LIGHT).min(1.0))
        });
        on.push_each(
            corners.map(|c| put(c.at)),
            corners.map(|c| turn(c.normal)),
            colors,
        );
    }
    if !bears(on.p) {
        return;
    }
    let petal = BLOSSOM[hash(on.p.x, on.p.z, 120) as usize % BLOSSOM.len()];
    for (k, &(at, bunch)) in model.berries.iter().enumerate() {
        let at = put(at);
        let out = unit([at[0], at[1] - 0.08, at[2]]);
        if ripe {
            on.berry(at, out, BERRIES[(k + bunch as usize) % BERRIES.len()]);
        } else if k % 3 != 2 {
            on.blossom(at, out, petal);
        }
    }
}

fn flowers(on: &mut Ground, r: &impl Fn(u32) -> f32) {
    // One kind to a patch: that of its middle.
    let near = |v: i32| v.div_euclid(6);
    let petal = PETALS[hash(near(on.p.x), near(on.p.z), 130) as usize % PETALS.len()];
    let count = 6 + hash(on.p.x, on.p.z, 131) % 4;
    for k in 0..count {
        let a = 2.4 * k as f32 + 6.0 * r(132);
        let out = 0.07 + 0.25 * ((k as f32 + r(140 + k)) / count as f32).sqrt();
        let (x, z) = (a.cos() * out, a.sin() * out);
        let high = 0.12 + 0.12 * r(150 + k);
        let (dx, dz) = (-a.sin() * 0.014, a.cos() * 0.014);
        on.blade(
            [[x - dx, 0.0, z - dz], [x + dx, 0.0, z + dz], [x, high, z]],
            STEM,
        );
        on.blade(
            [
                [x, 0.02, z],
                [x + 4.0 * dx, 0.07, z + 4.0 * dz],
                [x + dz, 0.0, z - dx],
            ],
            STEM,
        );
        on.flower([x, high, z], 0.058 + 0.014 * r(160 + k), petal);
    }
}

fn stones(on: &mut Ground) {
    on.shade(0.19);
    let turn = stones_turn(on.p);
    // The small ones together on one side: around it, they were a turtle's head and legs.
    for (k, (size, out, a)) in STONES.into_iter().enumerate() {
        let color = MOSSY[(hash(on.p.x, on.p.z, 171) as usize + k) % MOSSY.len()];
        let at = [(turn + a).cos() * out, (turn + a).sin() * out];
        on.lump(at, [0.19 * size, 0.13 * size], color, 172 + 10 * k as u32);
    }
}

fn stump(on: &mut Ground, r: &impl Fn(u32) -> f32) {
    const SIDES: usize = STUMP_SIDES;
    on.shade(0.2);
    let ring = |wide: f32, high: f32, ragged: f32, salt: u32| -> [[f32; 3]; SIDES] {
        std::array::from_fn(|i| {
            let a = std::f32::consts::TAU * i as f32 / SIDES as f32;
            let w = wide * (0.9 + 0.2 * r(salt + i as u32));
            [
                a.cos() * w,
                high + ragged * r(salt + 10 + i as u32),
                a.sin() * w,
            ]
        })
    };
    let (foot, neck, top) = (
        ring(0.21, 0.0, 0.0, 180),
        ring(0.145, 0.045, 0.0, 200),
        ring(0.13, STUMP_TOP, STUMP_RAGGED, 220),
    );
    let middle = [0.0, 0.08, 0.0];
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let bark = ROTTEN_BARK.map(|c| c * (0.88 + 0.24 * r(240 + i as u32)));
        for (low, up) in [(&foot, &neck), (&neck, &top)] {
            on.facet([low[i], low[j], up[j]], middle, bark);
            on.facet([low[i], up[j], up[i]], middle, bark);
        }
        on.facet(
            [top[i], top[j], [0.0, STUMP_TOP - 0.01, 0.0]],
            [0.0, -1.0, 0.0],
            ROTTEN_WOOD,
        );
    }
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let long = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    v.map(|x| x / long)
}

/// A point on the far side of `at` from `out`.
fn behind(at: [f32; 3], out: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| at[i] - out[i])
}

/// The twenty faces of a ball of radius 1.
static BALL: LazyLock<Vec<[[f32; 3]; 3]>> = LazyLock::new(|| {
    let g = (1.0 + 5f32.sqrt()) / 2.0;
    let tips: Vec<[f32; 3]> = (0..3)
        .flat_map(|axis| {
            [(-1.0, -g), (-1.0, g), (1.0, -g), (1.0, g)].map(|(a, b)| {
                let mut tip = [0.0; 3];
                (tip[axis], tip[(axis + 1) % 3]) = (a, b);
                unit(tip)
            })
        })
        .collect();
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f32>() > 0.4;
    let mut faces = Vec::new();
    for i in 0..12 {
        for j in i + 1..12 {
            for k in j + 1..12 {
                let (a, b, c) = (tips[i], tips[j], tips[k]);
                if near(a, b) && near(b, c) && near(a, c) {
                    faces.push([a, b, c]);
                }
            }
        }
    }
    faces
});

/// A block's top, to put facets on: `at`, their origin in it (x, z).
struct Ground<'a> {
    mesh: &'a mut MeshData,
    p: Pos,
    /// Its vertices' `MeshData::ramps`.
    kind: f32,
    at: [f32; 2],
}

impl Ground<'_> {
    fn push(&mut self, corners: [[f32; 3]; 3], normal: [f32; 3], color: [f32; 3], alpha: f32) {
        self.put(corners, [normal; 3], [color; 3], alpha);
    }

    /// A facet whose corners, in any order, have each a normal and a colour.
    fn push_each(&mut self, [a, b, c]: [[f32; 3]; 3], n: [[f32; 3]; 3], k: [[f32; 3]; 3]) {
        let (u, v): ([f32; 3], [f32; 3]) = (
            std::array::from_fn(|i| b[i] - a[i]),
            std::array::from_fn(|i| c[i] - a[i]),
        );
        let face = cross(u, v);
        let out: f32 = (0..3)
            .map(|i| face[i] * (n[0][i] + n[1][i] + n[2][i]))
            .sum();
        // Clockwise seen from outside (`MeshData::indices`).
        if out >= 0.0 {
            self.put([a, c, b], [n[0], n[2], n[1]], [k[0], k[2], k[1]], 1.0);
        } else {
            self.put([a, b, c], n, k, 1.0);
        }
    }

    fn put(
        &mut self,
        corners: [[f32; 3]; 3],
        normals: [[f32; 3]; 3],
        colors: [[f32; 3]; 3],
        alpha: f32,
    ) {
        let start = self.mesh.positions.len() as i32;
        let base = [
            self.p.x as f32 + self.at[0],
            self.p.y as f32 + 1.0,
            self.p.z as f32 + self.at[1],
        ];
        for ((c, normal), [r, g, b]) in corners.into_iter().zip(normals).zip(colors) {
            self.mesh
                .positions
                .push(std::array::from_fn(|i| base[i] + c[i]));
            self.mesh.normals.push(normal);
            self.mesh.colors.push([r, g, b, alpha]);
            self.mesh.levels.push(self.p.y as f32);
            self.mesh.ramps.push(self.kind);
        }
        self.mesh.indices.extend([0, 1, 2].map(|i: i32| start + i));
    }

    /// A flat triangle that faces away from `inside`.
    fn facet(&mut self, [a, b, c]: [[f32; 3]; 3], inside: [f32; 3], color: [f32; 3]) {
        let less = |p: [f32; 3], q: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - q[i]) };
        let (u, v) = (less(b, a), less(c, a));
        let n = cross(u, v);
        let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
        let long = dot(n, n).sqrt().max(1e-9);
        let out = dot(n, less(a, inside)) >= 0.0;
        let normal = n.map(|x| if out { x / long } else { -x / long });
        // Clockwise seen from outside (`MeshData::indices`).
        self.push(if out { [a, c, b] } else { [a, b, c] }, normal, color, 1.0);
    }

    /// A berry round `at`, on a bush whose leaves are behind it, away from `out`: what they hide is left out.
    fn berry(&mut self, at: [f32; 3], out: [f32; 3], color: [f32; 3]) {
        for corners in &*BALL {
            let middle = unit(std::array::from_fn(|i| {
                corners[0][i] + corners[1][i] + corners[2][i]
            }));
            if (0..3).map(|i| middle[i] * out[i]).sum::<f32>() < -0.35 {
                continue;
            }
            self.push_each(
                corners.map(|c| std::array::from_fn(|i| at[i] + BERRY * c[i])),
                *corners,
                // A little sky on its top, its own shade under it.
                corners.map(|c| color.map(|v| (v * (1.0 + 0.3 * c[1])).min(1.0))),
            );
        }
    }

    /// A flower of five petals round `at`, open towards `out`.
    fn blossom(&mut self, at: [f32; 3], out: [f32; 3], color: [f32; 3]) {
        const LONG: f32 = 0.040;
        let side = unit(cross(out, [0.13, 1.0, 0.07]));
        let up = cross(side, out);
        let to = |a: f32, long: f32, high: f32| -> [f32; 3] {
            let (sin, cos) = a.sin_cos();
            std::array::from_fn(|i| at[i] + (side[i] * cos + up[i] * sin) * long + out[i] * high)
        };
        let fifth = std::f32::consts::TAU / 5.0;
        for k in 0..5 {
            let a = k as f32 * fifth;
            let (root, left, right) = (
                to(a, 0.0, 0.004),
                to(a - 0.42 * fifth, LONG, 0.012),
                to(a + 0.42 * fifth, LONG, 0.012),
            );
            self.facet([root, left, right], behind(at, out), color);
        }
        let eye = [0.0, 1.0, 2.0].map(|k| to(k * std::f32::consts::TAU / 3.0, 0.012, 0.014));
        self.facet(eye, behind(at, out), EYE);
    }

    /// A triangle seen from both sides, lit as the ground.
    fn blade(&mut self, [a, b, c]: [[f32; 3]; 3], color: [f32; 3]) {
        for corners in [[a, b, c], [a, c, b]] {
            self.push(corners, [0.0, 1.0, 0.0], color, 1.0);
        }
    }

    /// The shadow of something `wide`, drawn on the ground away from the sun (`meadow_style::TO_SUN`): it casts none
    /// of its own.
    fn shade(&mut self, wide: f32) {
        const SIDES: usize = 9;
        let color = block_color(terrier_sim::BlockKind::Grass, true).map(|c| c * 0.62);
        let [to_x, _, to_z] = crate::meadow_style::TO_SUN;
        let (x, z) = (-0.6 * to_x * wide, -0.6 * to_z * wide);
        let at = |i: usize| {
            let a = std::f32::consts::TAU * i as f32 / SIDES as f32;
            [x + a.cos() * wide, 0.012, z + a.sin() * wide]
        };
        for i in 0..SIDES {
            let corners = [[x, 0.012, z], at(i), at(i + 1)];
            self.push(corners, [0.0, 1.0, 0.0], color, GRASS_ALPHA);
        }
    }

    /// A rounded lump of facets on the ground, `wide` (its radius) and `high`, its corners uneven.
    fn lump(&mut self, [x, z]: [f32; 2], [wide, high]: [f32; 2], color: [f32; 3], salt: u32) {
        const SIDES: usize = 6;
        let (px, pz) = (self.p.x, self.p.z);
        let r = |k: u32| share(px, pz, salt * 31 + k);
        let ring = |out: f32, up: f32, shift: f32, k: u32| -> [[f32; 3]; SIDES] {
            std::array::from_fn(|i| {
                let a = std::f32::consts::TAU * (i as f32 + shift) / SIDES as f32;
                let w = wide * out * (0.88 + 0.24 * r(k + i as u32));
                [
                    x + a.cos() * w,
                    high * up * (0.9 + 0.2 * r(k + 6 + i as u32)),
                    z + a.sin() * w,
                ]
            })
        };
        let (low, mid) = (ring(0.92, 0.0, 0.0, 0), ring(1.0, 0.45, 0.5, 20));
        let upper = ring(0.62, 0.86, 0.0, 40);
        let top = [
            x + wide * 0.2 * (r(60) - 0.5),
            high,
            z + wide * 0.2 * (r(61) - 0.5),
        ];
        let inside = [x, high * 0.4, z];
        // Darker towards the ground, as in its own shade.
        let shades = [0.74, 0.92, 1.06];
        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            let h = (i + SIDES - 1) % SIDES;
            for (corners, k) in [
                ([low[i], low[j], mid[i]], 0),
                ([low[i], mid[h], mid[i]], 0),
                ([mid[h], mid[i], upper[i]], 1),
                ([mid[i], upper[i], upper[j]], 1),
                ([upper[i], upper[j], top], 2),
            ] {
                let light = shades[k] * (0.96 + 0.08 * r(70 + (5 * i + k) as u32));
                self.facet(corners, inside, color.map(|c| (c * light).min(1.0)));
            }
        }
    }

    /// Two slim petals across each other, flat, seen from above.
    fn flower(&mut self, [x, y, z]: [f32; 3], long: f32, color: [f32; 3]) {
        let wide = long * 0.42;
        for (u, v) in [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0])] {
            let at = |a: f32, b: f32| [x + u[0] * a + v[0] * b, y + 0.01, z + u[1] * a + v[1] * b];
            for end in [long, -long] {
                self.blade([at(0.0, -wide), at(end, 0.0), at(0.0, wide)], color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_has_twenty_faces() {
        assert_eq!(BALL.len(), 20);
    }

    fn all() -> Vec<(Pos, Wild)> {
        (0..128)
            .flat_map(|z| (0..128).map(move |x| Pos::new(x, 3, z)))
            .filter_map(|p| Some((p, wild(p)?)))
            .collect()
    }

    /// What grows in a chunk is left out only where the shader folds every blade of it: whatever the view, and soon after.
    #[test]
    fn a_chunk_s_plants_go_once_none_of_them_shows() {
        assert!(crate::view3d::SHARED.contains(&format!("const float WILD_PIXELS = {PIXELS:?};")));
        let (_, tufts) = (crate::view3d::SHARED.split_once("TUFT_PIXELS = ")).unwrap();
        let tufts: f32 = tufts.split_once(';').unwrap().0.parse().unwrap();
        assert!(tufts >= PIXELS, "the grass goes first");
        let (size, low) = (CHUNK_SIZE as f32, [32.0, 16.0, 48.0]);
        for (pitch, turn) in [(0.25f32, 0.3f32), (0.6, 2.4), (1.1, 3.9), (1.57, 5.5)] {
            let back = [
                pitch.cos() * turn.sin(),
                pitch.sin(),
                pitch.cos() * turn.cos(),
            ];
            let mut gone = 0;
            for far in (1..60).map(|k| 5.0 * k as f32) {
                let eye: [f32; 3] = std::array::from_fn(|a| low[a] + 0.5 * size + far * back[a]);
                let pixels = (0..8).map(|k| {
                    let corner = |a: usize| low[a] + if k >> a & 1 == 1 { size } else { 0.0 };
                    let away: f32 = (0..3).map(|a| (eye[a] - corner(a)) * back[a]).sum();
                    1000.0 / away.max(0.1)
                });
                let most = pixels.fold(0.0, f32::max);
                let small = is_too_small(low, eye, back, 1000.0);
                assert!(!small || most < PIXELS, "{most} pixels at {far}");
                assert!(
                    small || most >= 0.89 * PIXELS,
                    "{most} pixels at {far} and there"
                );
                gone += i32::from(small);
            }
            assert!((1..59).contains(&gone), "{gone}");
        }
    }

    #[test]
    fn the_meadow_stays_open_with_some_of_each() {
        let all = all();
        let of = |w| all.iter().filter(|a| a.1 == w).count() as f32 / (128.0 * 128.0);
        let (bushes, flowers) = (of(Wild::Bush), of(Wild::Flowers));
        assert!((0.02..0.10).contains(&bushes), "{bushes}");
        assert!((0.02..0.14).contains(&flowers), "{flowers}");
        assert!((0.002..0.02).contains(&of(Wild::Stone)));
        assert!((0.002..0.012).contains(&of(Wild::Stump)));
    }

    #[test]
    fn a_foot_rests_on_the_stones_and_stumps() {
        for (p, what) in all() {
            let Some([x, high, z]) = footrest(p) else {
                assert!(matches!(what, Wild::Bush | Wild::Flowers));
                continue;
            };
            let mut m = MeshData::default();
            add_wild(&mut m, p, what, true);
            // Near its middle, what stands there is about as high.
            let top = (m.positions.iter())
                .filter(|q| (q[0] - p.x as f32 - x).hypot(q[2] - p.z as f32 - z) < 0.16)
                .map(|q| q[1] - 4.0)
                .fold(0.0, f32::max);
            assert!((top - 0.06..=top + 0.03).contains(&high), "{what:?} {top}");
        }
    }

    #[test]
    fn everything_is_low_in_its_cell_and_faces_out() {
        for (p, what) in all() {
            let mut m = MeshData::default();
            add_wild(&mut m, p, what, true);
            for q in &m.positions {
                assert!(
                    (q[0].floor(), q[2].floor()) == (p.x as f32, p.z as f32),
                    "{what:?} {q:?}"
                );
                assert!((4.0..=4.0 + HIGHEST).contains(&q[1]), "{what:?} {q:?}");
            }
            assert!(m.ramps.iter().all(|&r| (WILD..=STILL).contains(&r)));
            assert!(m.normals.iter().flatten().all(|n| n.is_finite()));
        }
    }
}
