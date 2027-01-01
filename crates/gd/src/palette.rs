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
    0x34 as f32 / 255.0,
    0x66 as f32 / 255.0,
    0x2c as f32 / 255.0,
];

/// sRGB colours of a ladder (`mesher::props::add_ladder`): its rails, a light seasoned wood, and its
/// rungs, peeled wood paler still. Both lighter than dirt (a87650) and warmer than rock (8b909c),
/// so the ladder reads against either wall, in the shade of a shaft too, and against the dwarf's
/// red and brown.
pub const LADDER_RAIL_WOOD: [f32; 3] = [
    0xc4 as f32 / 255.0,
    0x94 as f32 / 255.0,
    0x5a as f32 / 255.0,
];
pub const RUNG_WOOD: [f32; 3] = [
    0xe6 as f32 / 255.0,
    0xc8 as f32 / 255.0,
    0x92 as f32 / 255.0,
];

/// sRGB colours of a torch (`mesher::props::add_torch`): its iron, the iron where light catches it, the cloth
/// round its head, and its flame at its foot, middle and tip.
pub const TORCH_IRON: [f32; 3] = [0.24, 0.24, 0.27];
pub const TORCH_EDGE: [f32; 3] = [0.40, 0.40, 0.44];
pub const TORCH_CLOTH: [f32; 3] = [0.62, 0.50, 0.36];
pub const TORCH_FLAME: [[f32; 3]; 3] = [[1.0, 0.90, 0.50], [1.0, 0.66, 0.18], [0.95, 0.34, 0.08]];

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

/// One channel of an sRGB colour, linear.
pub fn linear(v: f32) -> f32 {
    if v < 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Whether `color` is one of grass (`block_color`).
pub fn is_grass(color: [f32; 3]) -> bool {
    [true, false]
        .map(|top| block_color(BlockKind::Grass, top))
        .contains(&color)
}

/// sRGB colour of the side of a full block of `kind`: under its grass, earth (the mesher adds the
/// turf's edge along its top, `mesher::TURF`). A ramp's sides keep `block_color`: they are the
/// hills' slopes, seen with their grass.
pub fn wall_color(kind: BlockKind) -> [f32; 3] {
    match kind {
        BlockKind::Grass => block_color(BlockKind::Dirt, false),
        _ => block_color(kind, false),
    }
}

/// Small stable per-block brightness jitter so flat areas do not look like plastic.
pub fn jitter(p: Pos) -> f32 {
    let h = (p.x as u32).wrapping_mul(73_856_093)
        ^ (p.y as u32).wrapping_mul(19_349_663)
        ^ (p.z as u32).wrapping_mul(83_492_791);
    0.95 + (h % 1000) as f32 / 1000.0 * 0.08
}
