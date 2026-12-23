//! The 2D map's terrain layer and the 3D level cut are drawn in square tiles of map columns
//! (x, z), `TILE` a side, each redrawn only when a change can show in it. `TileStamps` keeps, per
//! tile, the world version of the last change that can (the bridge marks them from each tick's
//! report); a view keeps the stamps of the tiles it drew and redraws those whose stamp moved, on
//! whatever level it shows. Engine-free.

use terrier_sim::{Pos, TickReport};

/// Columns a tile side.
pub const TILE: i32 = 16;

/// How many columns away (across or diagonally) a changed column can change what the map or the
/// cut shows, on any level. A block change makes the blocks around it known (one column away,
/// `Known::look_around`; a cavern's are around its revealed blocks); a column's look reads the
/// columns next to it (the map's `slice::open_above` and crown edges in `slice::paint`, the cut's
/// contours and `mesher::build_open_above`); a felled tree's crown spans the columns round its
/// trunk, and their edges one more.
pub const REACH: i32 = 2;

/// Columns `x0..x1` by `z0..z1` (ends excluded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x0: i32,
    pub z0: i32,
    pub x1: i32,
    pub z1: i32,
}

impl Area {
    /// Every column of a world of `size`.
    pub fn whole(size: Pos) -> Area {
        Area {
            x0: 0,
            z0: 0,
            x1: size.x,
            z1: size.z,
        }
    }

    pub fn width(self) -> i32 {
        self.x1 - self.x0
    }

    pub fn contains(self, x: i32, z: i32) -> bool {
        (self.x0..self.x1).contains(&x) && (self.z0..self.z1).contains(&z)
    }

    /// This area and `by` columns round it, inside `within`.
    pub fn grown(self, by: i32, within: Area) -> Area {
        Area {
            x0: (self.x0 - by).max(within.x0),
            z0: (self.z0 - by).max(within.z0),
            x1: (self.x1 + by).min(within.x1),
            z1: (self.z1 + by).min(within.z1),
        }
    }

    /// Its columns row by row (x to the right, then z).
    pub fn columns(self) -> impl Iterator<Item = (i32, i32)> {
        (self.z0..self.z1).flat_map(move |z| (self.x0..self.x1).map(move |x| (x, z)))
    }
}

/// Per tile of a world, row by row, the version of the last change that can show in it.
#[derive(Clone, Debug)]
pub struct TileStamps {
    size: Pos,
    across: i32,
    stamps: Vec<u64>,
}

impl TileStamps {
    /// The tiles of a world of `size`, all at `version`.
    pub fn new(size: Pos, version: u64) -> TileStamps {
        let tiles = |n: i32| (n + TILE - 1) / TILE;
        TileStamps {
            size,
            across: tiles(size.x),
            stamps: vec![version; (tiles(size.x) * tiles(size.z)) as usize],
        }
    }

    pub fn stamps(&self) -> &[u64] {
        &self.stamps
    }

    /// Tile `i`'s columns.
    pub fn area(&self, i: usize) -> Area {
        let (tx, tz) = (i as i32 % self.across, i as i32 / self.across);
        Area {
            x0: tx * TILE,
            z0: tz * TILE,
            x1: ((tx + 1) * TILE).min(self.size.x),
            z1: ((tz + 1) * TILE).min(self.size.z),
        }
    }

    /// The tiles a change of column `(x, z)`, in the world, can show in (`REACH`).
    pub fn near(&self, x: i32, z: i32) -> impl Iterator<Item = usize> + '_ {
        let column = Area {
            x0: x,
            z0: z,
            x1: x + 1,
            z1: z + 1,
        };
        let around = column.grown(REACH, Area::whole(self.size));
        let (tx0, tz0) = (around.x0 / TILE, around.z0 / TILE);
        let (tx1, tz1) = ((around.x1 - 1) / TILE, (around.z1 - 1) / TILE);
        (tz0..=tz1).flat_map(move |tz| (tx0..=tx1).map(move |tx| (tz * self.across + tx) as usize))
    }

    /// Stamps `version` on the tiles changes of `columns` can show in.
    pub fn mark(&mut self, columns: impl IntoIterator<Item = (i32, i32)>, version: u64) {
        for (x, z) in columns {
            let near: Vec<usize> = self.near(x, z).collect();
            for i in near {
                self.stamps[i] = version;
            }
        }
    }

    /// Stamps `version` on the tiles the changes of a tick's `report` can show in: its changed
    /// and revealed blocks and its felled trees.
    pub fn mark_report(&mut self, report: &TickReport, version: u64) {
        let blocks = (report.changed_blocks.iter().map(|c| c.pos))
            .chain(report.revealed.iter().copied())
            .chain(report.felled.iter().copied());
        self.mark(blocks.map(|p| (p.x, p.z)), version);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesher::{MeshData, build_caps, build_open_above, build_ramp_walls};
    use crate::slice::{self, Glyph, Painted, paint};
    use terrier_sim::{Dir, ObjectKind, OrderKind, Sim, World};

    /// The cut's caps of one tile (or of all the level), as `TerrierView::show_cut` builds them.
    fn cut(world: &World, sim: &Sim, level: i32, area: Area) -> MeshData {
        let mut data = build_caps(world, level, area);
        data.append(build_ramp_walls(world, level, area));
        let open = |x, z| slice::open_above(world, sim.known(), level, x, z);
        data.append(build_open_above(world, level, area, open));
        data
    }

    /// Every vertex of `data` (position, normal, colour, level, ramp), sorted: the same set of
    /// quads and triangles whatever order they were built in.
    fn vertices(data: &MeshData) -> Vec<String> {
        let mut v: Vec<String> = (0..data.positions.len())
            .map(|i| {
                format!(
                    "{:?} {:?} {:?} {} {}",
                    data.positions[i],
                    data.normals[i],
                    data.colors[i],
                    data.levels[i],
                    data.ramps[i]
                )
            })
            .collect();
        v.sort();
        v
    }

    /// Whether `sim`'s world hides something from its colony, as the map reads it
    /// (`slice::paint`): a world with caverns, whose colony never knows it all.
    fn hidden(sim: &Sim) -> bool {
        !sim.known().is_complete()
    }

    /// A view of one level drawn in tiles, as the map and the cut keep it: the stamp each tile was
    /// drawn at, the map's cells (all the level, row by row: glyphs, edge lines, hatch) and the
    /// cut's mesh per tile.
    struct Shown {
        level: i32,
        drawn: Vec<u64>,
        glyphs: Vec<Painted>,
        caps: Vec<MeshData>,
    }

    impl Shown {
        fn new(level: i32, stamps: &TileStamps, sim: &Sim) -> Shown {
            let size = sim.world().size();
            let n = stamps.stamps().len();
            let mut shown = Shown {
                level,
                drawn: vec![u64::MAX; n],
                glyphs: vec![
                    Painted {
                        glyph: Glyph {
                            ch: '?',
                            fg: [0; 3],
                            bg: [0; 3]
                        },
                        edges: 0,
                        line: [0; 3],
                        hatch: false,
                        above: None
                    };
                    (size.x * size.z) as usize
                ],
                caps: (0..n).map(|_| MeshData::default()).collect(),
            };
            assert_eq!(shown.refresh(stamps, sim), n, "a new view draws every tile");
            shown
        }

        /// Draws the tiles whose stamp moved again; how many.
        fn refresh(&mut self, stamps: &TileStamps, sim: &Sim) -> usize {
            let (world, size) = (sim.world(), sim.world().size());
            let stockpile: Vec<Pos> = sim.stockpile().map(|(c, _)| c).collect();
            let mut redrawn = 0;
            for i in 0..stamps.stamps().len() {
                if self.drawn[i] == stamps.stamps()[i] {
                    continue;
                }
                let area = stamps.area(i);
                let glyphs = paint(
                    world,
                    sim.known(),
                    hidden(sim),
                    self.level,
                    stockpile.iter().copied(),
                    area,
                );
                for ((x, z), g) in area.columns().zip(glyphs) {
                    self.glyphs[(z * size.x + x) as usize] = g;
                }
                self.caps[i] = cut(world, sim, self.level, area);
                self.drawn[i] = stamps.stamps()[i];
                redrawn += 1;
            }
            redrawn
        }

        /// What it shows is what drawing it all again shows.
        fn check(&self, stamps: &TileStamps, sim: &Sim, when: &str) {
            let world = sim.world();
            let stockpile: Vec<Pos> = sim.stockpile().map(|(c, _)| c).collect();
            let whole = paint(
                world,
                sim.known(),
                hidden(sim),
                self.level,
                stockpile,
                Area::whole(world.size()),
            );
            assert!(whole == self.glyphs, "map of level {} {when}", self.level);
            for (i, caps) in self.caps.iter().enumerate() {
                let fresh = cut(world, sim, self.level, stamps.area(i));
                assert!(
                    fresh == *caps,
                    "cut of level {} tile {i} {when}",
                    self.level
                );
            }
        }
    }

    /// The map painted tile by tile is the map painted whole, and the cut's tiles hold the whole
    /// cut's quads and triangles, on every level of the generated world (trees, their crowns
    /// across tile edges, hillside ramps, the unknown underground).
    #[test]
    fn tiles_draw_what_the_whole_level_draws() {
        let sim = Sim::with_size(
            42,
            Pos::new(40, terrier_sim::worldgen::DEFAULT_SIZE.y, 37),
            3,
            true,
        );
        let world = sim.world();
        let whole = Area::whole(world.size());
        let stamps = TileStamps::new(world.size(), 0);
        assert_eq!(
            stamps.stamps().len(),
            3 * 3,
            "partial tiles at the far edges"
        );
        for level in 0..world.size().y {
            let shown = Shown::new(level, &stamps, &sim);
            assert!(
                paint(world, sim.known(), hidden(&sim), level, [], whole) == shown.glyphs,
                "map of level {level}"
            );
            let mut tiled = MeshData::default();
            for caps in shown.caps {
                tiled.append(caps);
            }
            let all = cut(world, &sim, level, whole);
            assert_eq!(vertices(&all), vertices(&tiled), "cut of level {level}");
            assert_eq!(
                all.indices.len(),
                tiled.indices.len(),
                "cut of level {level}"
            );
        }
    }

    /// A game played with digs, ramps, felled trees, hauled stones and a stockpile changed, the
    /// tiles marked as the bridge marks them (`TerrierSim::advance`, `stockpile`): views of several
    /// levels, each drawing again only its tiles whose stamp moved, now and then (one often, one
    /// seldom, one after a long while: a level shown again), always show what drawing their whole
    /// level again shows.
    #[test]
    fn tiles_redrawn_by_stamp_show_what_a_full_redraw_shows() {
        let mut sim = Sim::with_size(
            7,
            Pos::new(48, terrier_sim::worldgen::DEFAULT_SIZE.y, 48),
            6,
            true,
        );
        let at = sim.dwarves()[0].pos;
        let floor = at.down();
        let mut version = 1;
        let mut stamps = TileStamps::new(sim.world().size(), version);
        let near =
            |r: i32| (-r..=r).flat_map(move |dz| (-r..=r).map(move |dx| floor.offset(dx, 0, dz)));
        // Digs down near the first dwarf, ramps down beside them, the trees within 12 columns.
        let digs: Vec<Pos> = near(3).collect();
        let dug = sim.order_area(&digs, OrderKind::DigDown);
        assert!(dug.iter().filter(|r| r.is_ok()).count() >= 10, "{dug:?}");
        let mut ramps = 0;
        for p in near(7).filter(|p| (p.x - floor.x).abs().max((p.z - floor.z).abs()) > 4) {
            for d in Dir::ALL {
                if ramps < 4 && sim.order(p, OrderKind::RampDown(d)).is_ok() {
                    ramps += 1;
                }
            }
        }
        assert_eq!(ramps, 4);
        let mut trees: Vec<Pos> = (sim.world().objects().iter())
            .filter(|o| o.kind == ObjectKind::Tree)
            .map(|o| o.pos)
            .filter(|p| (p.x - at.x).abs().max((p.z - at.z).abs()) <= 12)
            .collect();
        trees.sort_by_key(|p| (p.z, p.x, p.y));
        let felled = sim.order_area(&trees, OrderKind::Fell);
        assert!(
            felled.iter().filter(|r| r.is_ok()).count() >= 2,
            "{felled:?}"
        );
        let zone = (at.offset(4, 0, -6), at.offset(8, 0, -2));
        sim.designate_stockpile(zone.0, zone.1)
            .expect("a stockpile");
        let zone_columns = |(a, b): (Pos, Pos)| Area {
            x0: a.x.min(b.x),
            z0: a.z.min(b.z),
            x1: a.x.max(b.x) + 1,
            z1: a.z.max(b.z) + 1,
        };
        stamps.mark(zone_columns(zone).columns(), version);

        let levels = [at.y - 2, at.y - 1, at.y, at.y + 1];
        let mut views: Vec<Shown> = levels
            .iter()
            .map(|&l| Shown::new(l, &stamps, &sim))
            .collect();
        let (mut changes, mut fell, mut items, mut partial) = (0, 0, 0, 0);
        for tick in 1..=1600 {
            let report = sim.tick();
            if !report.changed_blocks.is_empty()
                || !report.revealed.is_empty()
                || !report.felled.is_empty()
            {
                version += 1;
                stamps.mark_report(&report, version);
                changes += report.changed_blocks.len();
                fell += report.felled.len();
            }
            items += usize::from(report.items_changed);
            if tick == 800 {
                // Part of the stockpile taken out, as a drag does.
                let out = (zone.0, zone.0.offset(2, 0, 2));
                sim.remove_stockpile(out.0, out.1);
                version += 1;
                stamps.mark(zone_columns(out).columns(), version);
            }
            for (k, view) in views.iter_mut().enumerate() {
                // The first level each tick, the others every 50, 200 and 1600 ticks.
                if tick % [1, 50, 200, 1600][k] == 0 {
                    let redrawn = view.refresh(&stamps, &sim);
                    partial += usize::from(redrawn > 0 && redrawn < stamps.stamps().len());
                    view.check(&stamps, &sim, &format!("after tick {tick}"));
                }
            }
        }
        assert!(
            changes >= 20 && fell >= 2 && items >= 20,
            "{changes} blocks, {fell} trees, {items}"
        );
        assert!(partial > 0, "some refreshes draw only part of the tiles");
    }

    /// Whatever the world's size, a multiple of `TILE` or not, every column lies in exactly one
    /// tile.
    #[test]
    fn tiles_cover_every_column_once() {
        for (x, z) in [(16, 16), (24, 16), (40, 33), (48, 48), (1, 17)] {
            let size = Pos::new(x, 8, z);
            let stamps = TileStamps::new(size, 0);
            let mut seen = vec![0; (x * z) as usize];
            for i in 0..stamps.stamps().len() {
                for (cx, cz) in stamps.area(i).columns() {
                    seen[(cz * x + cx) as usize] += 1;
                }
            }
            assert!(seen.iter().all(|&n| n == 1), "world {x} by {z}");
        }
    }

    /// A change of a column marks exactly the tiles holding a column within `REACH` of it, at
    /// the world's edges too, and stamps them, and only them, with the change's version.
    #[test]
    fn a_change_marks_the_tiles_within_reach_and_no_other() {
        let size = Pos::new(40, 8, 33);
        let whole = Area::whole(size);
        for (x, z) in whole.columns() {
            let mut stamps = TileStamps::new(size, 1);
            let reach = Area {
                x0: x,
                z0: z,
                x1: x + 1,
                z1: z + 1,
            }
            .grown(REACH, whole);
            let want: Vec<usize> = (0..stamps.stamps().len())
                .filter(|&i| {
                    stamps
                        .area(i)
                        .columns()
                        .any(|(cx, cz)| reach.contains(cx, cz))
                })
                .collect();
            assert_eq!(
                stamps.near(x, z).collect::<Vec<_>>(),
                want,
                "column {x}, {z}"
            );
            stamps.mark([(x, z)], 2);
            let marked: Vec<usize> = (0..stamps.stamps().len())
                .filter(|&i| stamps.stamps()[i] == 2)
                .collect();
            assert_eq!(marked, want, "column {x}, {z}");
        }
    }
}
