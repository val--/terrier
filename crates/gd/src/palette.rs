//! Block colours of the 3D view, engine-free.

use terrier_sim::{BlockKind, Pos};

/// sRGB colours of a tree, as `props.gd` draws one: its trunk's bark and its crown's leaves (a
/// felling hit's chips and sparks).
pub const TREE_BARK: [f32; 3] = [
    0x7a as f32 / 255.0,
    0x52 as f32 / 255.0,
    0x36 as f32 / 255.0,
];
pub const TREE_LEAVES: [f32; 3] = [
    0x4f as f32 / 255.0,
    0x9a as f32 / 255.0,
    0x43 as f32 / 255.0,
];

/// sRGB colour of a ladder's rungs (`mesher::add_ladder`; its rails are `TREE_BARK`): peeled wood,
/// paler than the bark, so the rungs read against a dirt wall as well as a rock one.
pub const RUNG_WOOD: [f32; 3] = [
    0xc8 as f32 / 255.0,
    0xa0 as f32 / 255.0,
    0x6c as f32 / 255.0,
];

/// sRGB colour of a block face; `top` for the face seen from above.
pub fn block_color(kind: BlockKind, top: bool) -> [f32; 3] {
    let hex = match (kind, top) {
        (BlockKind::Grass, true) => 0x78bd52,
        (BlockKind::Grass, false) => 0x6fae4c,
        (BlockKind::Dirt, _) => 0xa87650,
        (BlockKind::Rock, true) => 0x9ea3ae,
        (BlockKind::Rock, false) => 0x8b909c,
        (BlockKind::Air, _) => unreachable!("air has no faces"),
    };
    [
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    ]
}

/// Small stable per-block brightness jitter so flat areas do not look like plastic.
pub fn jitter(p: Pos) -> f32 {
    let h = (p.x as u32).wrapping_mul(73_856_093)
        ^ (p.y as u32).wrapping_mul(19_349_663)
        ^ (p.z as u32).wrapping_mul(83_492_791);
    0.95 + (h % 1000) as f32 / 1000.0 * 0.08
}
