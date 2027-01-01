//! What the level cut's badges tell of: the deep openings of a level, and its ladders.

use terrier_sim::world::HORIZONTAL;
use terrier_sim::{Pos, World};

use super::props::ladder_span;
use crate::slice::ladder_level_sign;

/// A hollow of the level cut at least `DEEP_OPENING_MIN_DEPTH` deep (see `deep_openings`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeepOpening {
    /// Where its badge goes: the middle of its deepest cell nearest the middle of all of them,
    /// world x and z.
    pub x: f32,
    pub z: f32,
    /// Levels from the cut level down to its bottom (a hole whose bottom you stand on one level
    /// lower is 1 deep).
    pub depth: i32,
}

/// Hollows shallower than this get no badge: one and two levels down read by the depth fade's
/// steps; from three down the steps stop (3 and more are one step).
pub const DEEP_OPENING_MIN_DEPTH: i32 = 3;

/// The hollows of the level cut at `level` that get a depth badge: groups (side by side) of open
/// cells of the level (air, so not capped) whose bottom, the first block under them, lies lower
/// than the level's floor (the tops of the blocks one level down), whose deepest cell is at least
/// `DEEP_OPENING_MIN_DEPTH` levels down. One per hollow, however many pits it holds; with no
/// block under a cell, its bottom is the world's.
pub fn deep_openings(world: &World, level: i32) -> Vec<DeepOpening> {
    let size = world.size();
    if level < 1 || level >= size.y {
        return Vec::new();
    }
    let (w, d) = (size.x as usize, size.z as usize);
    // Levels down from the floor to the bottom; 0 for capped cells and cells on the floor.
    let mut depth = vec![0; w * d];
    for z in 0..size.z {
        for x in 0..size.x {
            if !world.is_air(Pos::new(x, level, z)) {
                continue;
            }
            let mut y = level - 1;
            while y >= 0 && world.is_air(Pos::new(x, y, z)) {
                y -= 1;
            }
            depth[z as usize * w + x as usize] = level - 1 - y;
        }
    }
    let mut seen = vec![false; w * d];
    let mut openings = Vec::new();
    for start in 0..w * d {
        if seen[start] || depth[start] < 1 {
            continue;
        }
        // The cells of this hollow, by flood fill.
        seen[start] = true;
        let mut cells = vec![start];
        let mut next = 0;
        while next < cells.len() {
            let (x, z) = (cells[next] % w, cells[next] / w);
            next += 1;
            for (dx, dz) in HORIZONTAL {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if nx < 0 || nz < 0 || nx >= size.x || nz >= size.z {
                    continue;
                }
                let n = nz as usize * w + nx as usize;
                if !seen[n] && depth[n] >= 1 {
                    seen[n] = true;
                    cells.push(n);
                }
            }
        }
        let deepest = cells.iter().map(|&c| depth[c]).max().unwrap_or(0);
        if deepest < DEEP_OPENING_MIN_DEPTH {
            continue;
        }
        let centre = |c: usize| ((c % w) as f32 + 0.5, (c / w) as f32 + 0.5);
        let bottom: Vec<(f32, f32)> = cells
            .iter()
            .filter(|&&c| depth[c] == deepest)
            .map(|&c| centre(c))
            .collect();
        let k = bottom.len() as f32;
        let (mx, mz) = (
            bottom.iter().map(|c| c.0).sum::<f32>() / k,
            bottom.iter().map(|c| c.1).sum::<f32>() / k,
        );
        let distance = |c: &(f32, f32)| (c.0 - mx).powi(2) + (c.1 - mz).powi(2);
        let at = bottom
            .iter()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
            .copied()
            .unwrap_or((mx, mz));
        openings.push(DeepOpening {
            x: at.0,
            z: at.1,
            depth: deepest,
        });
    }
    openings
}

/// The sign beside a ladder of the level cut (`ladder_marks`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LadderMark {
    /// The ladder's column.
    pub cell: (i32, i32),
    /// Where its badge goes, world x and z: `LADDER_MARK_OUT` from the shaft's middle, in the
    /// wall the ladder stands against, so it hides neither the ladder nor a dwarf on it.
    pub x: f32,
    pub z: f32,
    /// The map's sign there: `↓`, `↕` or `↑` (`slice::ladder_level_sign`).
    pub sign: char,
}

/// How far from the middle of its shaft a ladder's badge stands, in blocks: far enough to clear the
/// ladder's posts on screen at 35 degrees (0.95 hid half the rungs over a low wall).
pub const LADDER_MARK_OUT: f32 = 1.3;

/// The ladders the map shows on `level`, those with a block on it or their top one level down (an
/// open way out), each with the map's sign: from above a ladder is a dark hole, and from the other
/// angles a wall or a slope hides most of it.
pub fn ladder_marks(world: &World, level: i32) -> Vec<LadderMark> {
    let size = world.size();
    let mut marks = Vec::new();
    for z in 0..size.z {
        for x in 0..size.x {
            let p = Pos::new(x, level, z);
            let at = if world.is_ladder(p) {
                p
            } else if !world.get(p).is_solid() {
                p.down()
            } else {
                continue;
            };
            let (Some(wall), Some((low, high))) = (world.ladder_wall(at), ladder_span(world, at))
            else {
                continue;
            };
            let (dx, dz) = wall.delta();
            marks.push(LadderMark {
                cell: (x, z),
                x: x as f32 + 0.5 + dx as f32 * LADDER_MARK_OUT,
                z: z as f32 + 0.5 + dz as f32 * LADDER_MARK_OUT,
                sign: ladder_level_sign(low, high, level),
            });
        }
    }
    marks
}
