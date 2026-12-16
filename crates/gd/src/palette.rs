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

/// sRGB colour of a block cut by the shown level, as the 3D level cutaway paints its cap: the
/// block's side colour, darkened, less so where it borders open ground (the edge of a cliff,
/// tunnel or room), so the cut reads as a floor plan.
pub fn cut_color(kind: BlockKind, p: Pos, open_beside: bool) -> [f32; 3] {
    let k = if open_beside { 0.62 } else { 0.4 };
    block_color(kind, false).map(|c| c * jitter(p) * k)
}

/// Small stable per-block brightness jitter so flat areas do not look like plastic.
pub fn jitter(p: Pos) -> f32 {
    let h = (p.x as u32).wrapping_mul(73_856_093)
        ^ (p.y as u32).wrapping_mul(19_349_663)
        ^ (p.z as u32).wrapping_mul(83_492_791);
    0.95 + (h % 1000) as f32 / 1000.0 * 0.08
}
