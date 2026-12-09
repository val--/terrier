//! One horizontal level of the world seen from above, Dwarf Fortress style, engine-free: what
//! each cell shows, which block a click on it digs, what can be seen standing where, and the
//! map image.
//!
//! Level `l` is what a dwarf standing at height `l` sees. A solid block at `l` is a wall cut by
//! the level. An open cell shows the first solid block below it: one level down, that is the
//! floor a dwarf on this level walks on; further down it is a drop, painted darker the deeper
//! it goes, so a slope reads as steps going down. A ramp is not a wall: at the level, or seen
//! below it, it shows as ground shading from dark at its foot to light at its top, with a
//! chevron pointing uphill.

use terrier_sim::world::HORIZONTAL;
use terrier_sim::{BlockKind, Dir, Pos, World};

use crate::palette::{block_color, jitter};

/// Map image pixels per cell.
pub const CELL_PX: usize = 8;

/// Colour open cells fade to as the ground below them gets deeper (sRGB).
pub const DEPTH_FOG: [f32; 3] = [0.13, 0.16, 0.21];

/// The block cell `(x, z)` shows on `level`, which is also the block a click there digs: the
/// block at the level if there is one (cube or ramp), else the first block below it. `None`
/// outside the map or when the column is open down to the bottom of the world.
pub fn seen_block(world: &World, level: i32, x: i32, z: i32) -> Option<Pos> {
    let size = world.size();
    if x < 0 || z < 0 || x >= size.x || z >= size.z {
        return None;
    }
    (0..=level.min(size.y - 1))
        .rev()
        .map(|y| Pos::new(x, y, z))
        .find(|&p| !world.is_air(p))
}

/// For something standing in cell `p` (a dwarf, tree or boulder), how many levels below `level`
/// it stands if a viewer on `level` can see it: 0 on the level itself, more when it stands on
/// the ground seen through an open cell. `None` above the level or under a wall or overhang.
/// Standing on a ramp, it stands in the ramp's own cell.
pub fn visible_depth(world: &World, level: i32, p: Pos) -> Option<i32> {
    let ground = if world.ramp(p).is_some() { p } else { p.down() };
    (p.y <= level && seen_block(world, level, p.x, p.z) == Some(ground)).then_some(level - p.y)
}

/// How far ground `depth` levels below the viewer fades into `DEPTH_FOG`: not at all for walls
/// and floors (depth 0 and 1), then more with each level further down.
pub fn fog(depth: i32) -> f32 {
    if depth <= 1 {
        0.0
    } else {
        (1.0 - 0.8f32.powi(depth - 1)).min(0.8)
    }
}

pub fn fogged(color: [f32; 3], depth: i32) -> [f32; 3] {
    let t = fog(depth);
    std::array::from_fn(|i| color[i] + (DEPTH_FOG[i] - color[i]) * t)
}

/// RGBA8 (sRGB) map of one level: `CELL_PX` pixels per cell, x to the right, z downward.
pub struct MapImage {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn paint(world: &World, level: i32) -> MapImage {
    let size = world.size();
    let (width, height) = (size.x as usize * CELL_PX, size.z as usize * CELL_PX);
    let mut rgba = vec![0u8; width * height * 4];
    let seen: Vec<Option<Pos>> = (0..size.z)
        .flat_map(|z| (0..size.x).map(move |x| (x, z)))
        .map(|(x, z)| seen_block(world, level, x, z))
        .collect();
    let seen_at = |x: i32, z: i32| {
        (x >= 0 && z >= 0 && x < size.x && z < size.z)
            .then(|| seen[(z * size.x + x) as usize])
            .flatten()
    };
    // Height of the ground a cell shows along its side towards `side`, in half blocks.
    let edge = |b: Pos, side: Dir| match world.ramp(b) {
        None => 2 * (b.y + 1),
        Some(d) if d == side => 2 * (b.y + 1),
        Some(d) if d == side.opposite() => 2 * b.y,
        Some(_) => 2 * b.y + 1,
    };
    let last = CELL_PX - 1;
    for z in 0..size.z {
        for x in 0..size.x {
            let block = seen[(z * size.x + x) as usize];
            let ramp = block.and_then(|b| world.ramp(b).map(|d| (b, d)));
            let is_wall = block.is_some_and(|b| b.y == level && ramp.is_none());
            // Colours are worked out once per cell; pixels only pick among them.
            let tile = match block {
                None => [srgb8(DEPTH_FOG); 4],
                Some(b) if is_wall => {
                    let open_beside = HORIZONTAL.iter().any(|&(dx, dz)| {
                        seen_at(x + dx, z + dz)
                            .is_some_and(|n| n.y < level || world.ramp(n).is_some())
                    });
                    wall_colors(world.get(b), b, open_beside)
                }
                Some(b) => {
                    let top = scale(block_color(world.get(b), true), jitter(b));
                    let base = fogged(top, level - b.y);
                    [base, scale(base, 0.7), scale(base, 0.9), base].map(srgb8)
                }
            };
            // Open cells: a neighbour whose ground is higher along the shared side shades a 2 px
            // strip on that side, so steps read as steps (and a ramp's foot and top as flush).
            let higher = |side: Dir| {
                let (dx, dz) = side.delta();
                match (block, seen_at(x + dx, z + dz)) {
                    (Some(b), Some(n)) => edge(n, side.opposite()) > edge(b, side),
                    _ => false,
                }
            };
            let sides = [
                higher(Dir::MinusX),
                higher(Dir::PlusX),
                higher(Dir::MinusZ),
                higher(Dir::PlusZ),
            ];
            for py in 0..CELL_PX {
                let row = ((z as usize * CELL_PX + py) * width + x as usize * CELL_PX) * 4;
                for px in 0..CELL_PX {
                    let edge_px = px == 0 || py == 0 || px == last || py == last;
                    let shaded = (px < 2 && sides[0])
                        || (px + 2 > last && sides[1])
                        || (py < 2 && sides[2])
                        || (py + 2 > last && sides[3]);
                    let i = row + px * 4;
                    if let (Some((b, d)), false) = (ramp, is_wall) {
                        rgba[i..i + 4]
                            .copy_from_slice(&ramp_pixel(world, level, b, d, px, py, shaded));
                        continue;
                    }
                    let pick = if is_wall {
                        if !edge_px && (px + py) % 4 == 0 {
                            3 // hatch
                        } else if px == 0 || py == 0 {
                            1 // lit bevel
                        } else if px == last || py == last {
                            2 // shadow bevel
                        } else {
                            0
                        }
                    } else if shaded {
                        1 // shade
                    } else if px == last || py == last {
                        2 // faint tile grid
                    } else {
                        0
                    };
                    rgba[i..i + 4].copy_from_slice(&tile[pick]);
                }
            }
        }
    }
    MapImage {
        width,
        height,
        rgba,
    }
}

/// One pixel of a ramp's cell: its top colour (fogged by depth like any ground), dark at the
/// foot and light at the top, with a light chevron pointing uphill. `(px, py)` are the pixel's
/// place in the cell (x right, z down).
fn ramp_pixel(
    world: &World,
    level: i32,
    b: Pos,
    d: Dir,
    px: usize,
    py: usize,
    shaded: bool,
) -> [u8; 4] {
    let last = CELL_PX - 1;
    // Along the rise (0 at the foot) and across it.
    let (along, across) = match d {
        Dir::PlusX => (px, py),
        Dir::MinusX => (last - px, py),
        Dir::PlusZ => (py, px),
        Dir::MinusZ => (last - py, px),
    };
    let base = scale(block_color(world.get(b), true), jitter(b));
    let ramp = scale(base, 0.72 + 0.4 * along as f32 / last as f32);
    let tip = CELL_PX - 3; // the chevron's point, near the top
    let reach = (2 * across).abs_diff(last) / 2; // 0 in the middle rows, more towards the sides
    let chevron = (1..last).contains(&across) && (along + reach == tip || along + reach + 1 == tip);
    let c = if chevron {
        scale(base, 1.3)
    } else if shaded {
        scale(ramp, 0.7)
    } else {
        ramp
    };
    srgb8(fogged(c, level - b.y))
}

/// Wall colours: body, lit bevel, shadow bevel, hatch. Walls are the block's side colour,
/// darkened: bevelled where they border open ground (the edge of a cliff or tunnel), flat and
/// darker inside solid mass, with a faint cut-stone hatch.
fn wall_colors(kind: BlockKind, p: Pos, open_beside: bool) -> [[u8; 4]; 4] {
    let base = scale(block_color(kind, false), jitter(p));
    let body = scale(base, if open_beside { 0.62 } else { 0.4 });
    let (lit, shadow) = if open_beside {
        (scale(base, 0.8), scale(base, 0.42))
    } else {
        (body, body)
    };
    [body, lit, shadow, scale(body, 0.85)].map(srgb8)
}

fn srgb8(c: [f32; 3]) -> [u8; 4] {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [b(c[0]), b(c[1]), b(c[2]), 255]
}

fn scale(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| v * k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::Sim;

    /// 8 x 8 x 8, bedrock layer plus the given extra solid blocks.
    fn world(blocks: &[(i32, i32, i32)]) -> World {
        let mut w = World::new(Pos::new(8, 8, 8));
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
            }
        }
        for &(x, y, z) in blocks {
            w.set(Pos::new(x, y, z), BlockKind::Rock);
        }
        w
    }

    #[test]
    fn a_cell_shows_the_wall_at_its_level_else_the_first_block_below() {
        // Column (1, 1): solid up to y = 3. Column (2, 2): an overhang at y = 5 over bedrock.
        let w = world(&[(1, 1, 1), (1, 2, 1), (1, 3, 1), (2, 5, 2)]);
        assert_eq!(
            seen_block(&w, 3, 1, 1),
            Some(Pos::new(1, 3, 1)),
            "wall cut by the level"
        );
        assert_eq!(
            seen_block(&w, 4, 1, 1),
            Some(Pos::new(1, 3, 1)),
            "floor one level down"
        );
        assert_eq!(
            seen_block(&w, 7, 1, 1),
            Some(Pos::new(1, 3, 1)),
            "drop, several levels down"
        );
        assert_eq!(
            seen_block(&w, 4, 2, 2),
            Some(Pos::new(2, 0, 2)),
            "what lies above the level is ignored"
        );
        assert_eq!(seen_block(&w, 6, 2, 2), Some(Pos::new(2, 5, 2)));
        assert_eq!(
            seen_block(&w, 50, 1, 1),
            seen_block(&w, 7, 1, 1),
            "above the world top"
        );
        assert_eq!(seen_block(&w, -1, 1, 1), None);
        assert_eq!(seen_block(&w, 3, 8, 1), None, "outside the map");
    }

    #[test]
    fn digging_the_wall_a_cell_shows_turns_it_into_walkable_floor() {
        // Ground at y = 1 everywhere, one wall block on level 2, the dwarf two cells away.
        let mut w = world(&[]);
        for z in 0..8 {
            for x in 0..8 {
                w.set(Pos::new(x, 1, z), BlockKind::Dirt);
            }
        }
        w.set(Pos::new(4, 2, 3), BlockKind::Rock);
        let mut sim = Sim::with_world(1, w, &[Pos::new(2, 2, 3)]);
        let target = seen_block(sim.world(), 2, 4, 3).expect("the wall");
        assert_eq!(target, Pos::new(4, 2, 3));
        sim.order_dig(target)
            .expect("a wall next to the dwarf can be dug");
        for _ in 0..500 {
            sim.tick();
        }
        let now = seen_block(sim.world(), 2, 4, 3).expect("the ground");
        assert_eq!(2 - now.y, 1, "the cell now shows floor");
        assert!(sim.world().is_standable(now.up()));
    }

    #[test]
    fn things_show_on_their_level_and_through_open_cells_only() {
        // (1, 1) is open down to bedrock; (3, 3) has a roof at y = 4.
        let w = world(&[(3, 4, 3)]);
        assert_eq!(
            visible_depth(&w, 1, Pos::new(1, 1, 1)),
            Some(0),
            "on the level"
        );
        assert_eq!(
            visible_depth(&w, 5, Pos::new(1, 1, 1)),
            Some(4),
            "seen from above"
        );
        assert_eq!(
            visible_depth(&w, 0, Pos::new(1, 1, 1)),
            None,
            "above the level"
        );
        assert_eq!(
            visible_depth(&w, 6, Pos::new(3, 1, 3)),
            None,
            "under a roof"
        );
        assert_eq!(visible_depth(&w, 3, Pos::new(3, 1, 3)), Some(2));
    }

    #[test]
    fn walls_floors_and_drops_paint_apart_and_deeper_is_darker() {
        // Rock at height 1..=k in column (k, 0) for k = 1..=5; viewed from level 6, the
        // columns show floor (k = 5) and drops 2..=5 levels deep; column (6, 0) is a wall.
        let mut blocks = Vec::new();
        for k in 1..=6 {
            for y in 1..=k {
                blocks.push((k, y, 0));
            }
        }
        let w = world(&blocks);
        let img = paint(&w, 6);
        assert_eq!((img.width, img.height), (8 * CELL_PX, 8 * CELL_PX));
        let brightness = |x: usize| -> f32 {
            let mut sum = 0.0;
            for py in 0..CELL_PX {
                for px in 0..CELL_PX {
                    let i = (py * img.width + x * CELL_PX + px) * 4;
                    sum += img.rgba[i..i + 3].iter().map(|&v| v as f32).sum::<f32>();
                }
            }
            sum
        };
        let floor = brightness(5);
        let drops: Vec<f32> = (1..=4).rev().map(brightness).collect();
        assert!(floor > drops[0], "a drop is darker than the floor");
        assert!(
            drops.windows(2).all(|d| d[0] > d[1]),
            "each level down is darker: {drops:?}"
        );
        assert!(
            brightness(6) < floor * 0.8,
            "a wall stands out from the floor"
        );
    }

    /// Mean brightness of the pixels of cell `(cx, cz)` with `pick(px, py)`.
    fn mean(img: &MapImage, cx: usize, cz: usize, pick: impl Fn(usize, usize) -> bool) -> f32 {
        let (mut sum, mut n) = (0.0, 0.0);
        for py in 0..CELL_PX {
            for px in 0..CELL_PX {
                if pick(px, py) {
                    let i = ((cz * CELL_PX + py) * img.width + cx * CELL_PX + px) * 4;
                    sum += img.rgba[i..i + 3].iter().map(|&v| v as f32).sum::<f32>();
                    n += 1.0;
                }
            }
        }
        sum / n
    }

    #[test]
    fn a_ramp_shows_as_ground_rising_uphill_not_as_a_wall() {
        // Ground at y = 1 (floor level 2) for x < 4, one higher from x = 4; a ramp at (3, 2, 3)
        // rising towards +x, and one at (3, 2, 5) rising towards -z.
        let mut blocks = Vec::new();
        for z in 0..8 {
            for x in 0..8 {
                blocks.push((x, 1, z));
                if x >= 4 {
                    blocks.push((x, 2, z));
                }
            }
        }
        let mut w = world(&blocks);
        w.set_ramp(Pos::new(3, 2, 3), BlockKind::Rock, Dir::PlusX);
        w.set_ramp(Pos::new(2, 2, 5), BlockKind::Rock, Dir::MinusZ);
        // From level 2, the ramp is on the level but no wall: it is ground, like the floor
        // beside it, and its top half is brighter than its foot.
        assert_eq!(seen_block(&w, 2, 3, 3), Some(Pos::new(3, 2, 3)));
        let img = paint(&w, 2);
        let floor = mean(&img, 2, 3, |_, _| true);
        let wall = mean(&img, 5, 3, |_, _| true);
        let ramp = mean(&img, 3, 3, |_, _| true);
        assert!(
            ramp > wall * 1.2,
            "not painted as a wall ({ramp} vs wall {wall})"
        );
        assert!(
            (ramp - floor).abs() < floor * 0.25,
            "close to the floor's brightness"
        );
        let uphill = mean(&img, 3, 3, |px, _| px >= 4);
        let downhill = mean(&img, 3, 3, |px, _| px < 4);
        assert!(uphill > downhill * 1.1, "lighter towards the top");
        // The other ramp rises towards -z: lighter at the top of its cell (py small).
        assert!(mean(&img, 2, 5, |_, py| py < 4) > mean(&img, 2, 5, |_, py| py >= 4) * 1.1);
        // Its foot is flush with the floor: no step shade on the floor next to it.
        // (Column 6 would carry the shade; the last row and column are the faint grid.)
        let foot = mean(&img, 2, 3, |px, py| px == CELL_PX - 2 && py < CELL_PX - 1);
        let middle = mean(&img, 2, 3, |px, py| px == 3 && py < CELL_PX - 1);
        assert!((foot - middle).abs() < 1.0, "no shade at the ramp's foot");
        // A dwarf standing on it is seen on the level, and from above.
        assert_eq!(visible_depth(&w, 2, Pos::new(3, 2, 3)), Some(0));
        assert_eq!(visible_depth(&w, 4, Pos::new(3, 2, 3)), Some(2));
    }

    /// Cost of a full map repaint (on a level change or a dug block), in the build profile used.
    /// `cargo test -p terrier-gd map_paint_timing -- --ignored --nocapture` (debug, as Godot loads it)
    #[test]
    #[ignore = "timing, run on demand"]
    fn map_paint_timing() {
        let sim = Sim::new(42);
        let rounds = 20;
        let start = std::time::Instant::now();
        for level in 0..rounds {
            std::hint::black_box(paint(sim.world(), 4 + level % 12));
        }
        println!("{:?} per full map repaint", start.elapsed() / rounds as u32);
    }
}
