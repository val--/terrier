//! What the model and the planning view show of the ground's inside (`TerrierView::update_model`): the cells open and known to the colony, under
//! a roof or lower than the ground nobody dug. Kept by column, and looked through again only in the tiles where something changed. Engine-free.

use std::collections::BTreeSet;

use terrier_sim::{Known, Pos, World};

use crate::slice;
use crate::tiles::TileStamps;

#[derive(Default)]
pub struct ModelCells {
    size: (i32, i32, i32),
    /// 255 for such a cell, 0 for another: x first, then y, then z.
    cells: Vec<u8>,
    /// Of each column, x first, the highest such cell, and the lowest and the highest under the ground as it was; -1 for none.
    columns: Vec<[i32; 3]>,
    /// The stamp of each tile when it was looked through.
    stamps: Vec<u64>,
}

impl ModelCells {
    /// Looks through the tiles whose stamp moved, or all of them; the rows (z) in which a cell changed, all of them for another world.
    pub fn sync(
        &mut self,
        world: &World,
        known: &Known,
        grounds: &[i32],
        stamps: &TileStamps,
        all: bool,
    ) -> BTreeSet<i32> {
        let size = world.size();
        let anew = self.size != (size.x, size.y, size.z);
        if anew {
            self.size = (size.x, size.y, size.z);
            self.cells = vec![0; (size.x * size.y * size.z) as usize];
            self.columns = vec![[-1; 3]; (size.x * size.z) as usize];
        }
        let all = all || anew || self.stamps.len() != stamps.stamps().len();
        let mut rows = BTreeSet::new();
        for (i, stamp) in stamps.stamps().iter().enumerate() {
            if !all && self.stamps[i] == *stamp {
                continue;
            }
            for (x, z) in stamps.area(i).columns() {
                if self.look(world, known, grounds, x, z) {
                    rows.insert(z);
                }
            }
        }
        self.stamps = stamps.stamps().to_vec();
        if all {
            rows.extend(0..size.z);
        }
        rows
    }

    /// Looks through a column; whether it changed.
    fn look(&mut self, world: &World, known: &Known, grounds: &[i32], x: i32, z: i32) -> bool {
        let (wide, high, _) = self.size;
        let column = (z * wide + x) as usize;
        let ground = grounds[column];
        let roof = slice::roof(world, x, z).unwrap_or(0);
        let surface = world.surface_level(x, z).unwrap_or(0);
        let mut ends = [-1; 3];
        let mut changed = false;
        for y in 0..high {
            let p = Pos::new(x, y, z);
            let under = surface > y + 1 || y < ground && roof < ground;
            let of_it = under && !world.is_full(p) && known.contains(p);
            if of_it {
                ends[0] = y;
                if y < ground {
                    ends[1] = if ends[1] < 0 { y } else { ends[1] };
                    ends[2] = y;
                }
            }
            let cell = &mut self.cells[((z * high + y) * wide + x) as usize];
            let value = 255 * u8::from(of_it);
            changed |= *cell != value;
            *cell = value;
        }
        self.columns[column] = ends;
        changed
    }

    /// The cells of the row `z`, x first, the lowest level first.
    pub fn layer(&self, z: i32) -> &[u8] {
        let len = (self.size.0 * self.size.1) as usize;
        &self.cells[z as usize * len..][..len]
    }

    /// The level of the highest cell, 0 for none.
    pub fn top(&self) -> i32 {
        self.columns.iter().map(|c| c[0]).max().unwrap_or(0).max(0)
    }

    /// The lowest and the highest corner of the box round those under the ground as it was.
    pub fn dug(&self) -> Option<(Pos, Pos)> {
        let mut ends: Option<(Pos, Pos)> = None;
        for (i, &[_, low, high]) in self.columns.iter().enumerate().filter(|(_, c)| c[1] >= 0) {
            let (x, z) = (i as i32 % self.size.0, i as i32 / self.size.0);
            let (a, b) = ends.get_or_insert((Pos::new(x, low, z), Pos::new(x, high, z)));
            *a = Pos::new(a.x.min(x), a.y.min(low), a.z.min(z));
            *b = Pos::new(b.x.max(x), b.y.max(high), b.z.max(z));
        }
        ends
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::BlockKind;

    /// Digging, block by block, tells the same as looking through all of the world: a cave, a pit open to the sky, then all of it filled again.
    #[test]
    fn a_change_is_seen_by_its_tile_alone() {
        let size = Pos::new(40, 8, 24);
        let mut world = World::new(size);
        for x in 0..size.x {
            for z in 0..size.z {
                for y in 0..6 {
                    world.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        let (known, grounds) = (Known::all(size), vec![6; (size.x * size.z) as usize]);
        let mut stamps = TileStamps::new(size, 1);
        let mut kept = ModelCells::default();
        let rows = kept.sync(&world, &known, &grounds, &stamps, false);
        assert_eq!((rows.len(), kept.dug(), kept.top()), (24, None, 0));
        assert!(
            kept.sync(&world, &known, &grounds, &stamps, false)
                .is_empty()
        );
        let digs = [(3, 2, 20), (3, 3, 20), (39, 1, 23), (17, 5, 0), (17, 4, 0)];
        let digs = digs.map(|(x, y, z)| (Pos::new(x, y, z), BlockKind::Air));
        let fills = digs.map(|(p, _)| (p, BlockKind::Rock));
        for (n, (p, kind)) in digs.into_iter().chain(fills).enumerate() {
            world.set(p, kind);
            stamps.mark([(p.x, p.z)], n as u64 + 2);
            let rows = kept.sync(&world, &known, &grounds, &stamps, false);
            assert!(rows.contains(&p.z) && rows.len() == 1, "{p:?}: {rows:?}");
            let mut anew = ModelCells::default();
            anew.sync(&world, &known, &grounds, &stamps, true);
            assert!(kept.cells == anew.cells && kept.columns == anew.columns);
            if n == 4 {
                let ends = (Pos::new(3, 1, 0), Pos::new(39, 5, 23));
                assert_eq!((kept.dug(), kept.top()), (Some(ends), 5));
            }
        }
        assert_eq!(kept.dug(), None);
    }
}
