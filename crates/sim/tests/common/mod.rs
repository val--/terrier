//! What several test files build the same way.

use terrier_sim::{BlockKind, Pos, World};

/// A box of rock up to `top` (dwarves stand at `top + 1`), open above.
pub fn rock_world(size: Pos, top: i32) -> World {
    let mut w = World::new(size);
    for y in 0..=top {
        for z in 0..size.z {
            for x in 0..size.x {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
    }
    w
}
