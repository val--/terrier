//! The whole colony seen from the side, looking to one of the four quarters (`TerrierSim::side_view`, `side_view.gd`), engine-free: every column
//! of the world across the view, with all that is dug in it, however far before or behind.

use terrier_sim::{BlockKind, Known, Pos, World};

use crate::tiles::TileStamps;

/// What a cell of the side view shows, in the order of `side_view.gd`'s PALETTE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Seen {
    Sky,
    /// Ground higher than the slice's, before or behind it.
    Hills,
    Grass,
    Dirt,
    Rock,
    Dug,
    /// A ladder, or a flight or a quarter of stairs.
    Way,
    Ordered,
}

/// Where the side view looks to. A cell is told there by its column, from the left, and its row, along the look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

impl Facing {
    /// By quarters of a turn clockwise from the north.
    pub fn of_turn(turn: i32) -> Self {
        [Self::North, Self::East, Self::South, Self::West][turn.rem_euclid(4) as usize]
    }

    /// How many columns and rows the world has.
    pub fn extent(self, size: Pos) -> (i32, i32) {
        match self {
            Self::North | Self::South => (size.x, size.z),
            Self::East | Self::West => (size.z, size.x),
        }
    }

    /// The column and the row of `p`; the row counts the same way whichever way one looks.
    pub fn of(self, size: Pos, p: Pos) -> (i32, i32) {
        match self {
            Self::North => (p.x, p.z),
            Self::East => (p.z, p.x),
            Self::South => (size.x - 1 - p.x, p.z),
            Self::West => (size.z - 1 - p.z, p.x),
        }
    }

    /// The cell of a column and a row, at level `y`.
    pub fn cell(self, size: Pos, (column, row): (i32, i32), y: i32) -> Pos {
        match self {
            Self::North => Pos::new(column, y, row),
            Self::East => Pos::new(row, y, column),
            Self::South => Pos::new(size.x - 1 - column, y, row),
            Self::West => Pos::new(row, y, size.z - 1 - column),
        }
    }
}

/// What is dug in the whole world as seen looking to `facing`, and how high the ground goes, whichever row the view is at. Long to look for, so
/// it is kept by tile of the world, and only those where something changed are looked through again (`sync`).
pub struct Depths {
    pub facing: Facing,
    /// By column then level, what is dug there: a way before all else.
    dug: Vec<Option<Seen>>,
    /// The highest ground of each column.
    tops: Vec<i32>,
    /// Of each tile, its stamp when looked through, its first column across the view, and `dug` in it alone.
    tiles: Vec<(u64, i32, Vec<Option<Seen>>)>,
}

impl Depths {
    /// Over a ground `ground` high, that of a column before anything was dug; nothing dug is told until `sync`.
    pub fn new(size: Pos, ground: impl Fn(Pos) -> i32, facing: Facing) -> Self {
        let (wide, deep) = facing.extent(size);
        let top = |column: i32| {
            (0..deep)
                .map(|row| ground(facing.cell(size, (column, row), 0)).min(size.y))
                .max()
        };
        Self {
            facing,
            dug: Vec::new(),
            tops: (0..wide).map(|column| top(column).unwrap_or(0)).collect(),
            tiles: Vec::new(),
        }
    }

    /// Brings up to date what is dug under `ground`, and `known`, in the tiles whose stamp moved.
    pub fn sync(
        &mut self,
        world: &World,
        known: &Known,
        ground: impl Fn(Pos) -> i32,
        stamps: &TileStamps,
    ) {
        let (size, facing) = (world.size(), self.facing);
        let mut changed = self.tiles.len() != stamps.stamps().len();
        if changed {
            self.tiles = vec![(0, 0, Vec::new()); stamps.stamps().len()];
        }
        for (i, (&stamp, tile)) in (stamps.stamps().iter().zip(&mut self.tiles)).enumerate() {
            if tile.0 == stamp && !tile.2.is_empty() {
                continue;
            }
            changed = true;
            let area = stamps.area(i);
            let column = |x: i32, z: i32| facing.of(size, Pos::new(x, 0, z)).0;
            let ends = [column(area.x0, area.z0), column(area.x1 - 1, area.z1 - 1)];
            let (first, last) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            let mut dug = vec![None; ((last - first + 1) * size.y) as usize];
            for (x, z) in area.columns() {
                let from = ((column(x, z) - first) * size.y) as usize;
                let top = ground(Pos::new(x, 0, z)).min(size.y);
                for (y, seen) in (0..top).zip(&mut dug[from..]) {
                    let p = Pos::new(x, y, z);
                    if *seen == Some(Seen::Way) || world.is_full(p) || !known.contains(p) {
                        continue;
                    }
                    if is_way(world, p) {
                        *seen = Some(Seen::Way);
                    } else if world.is_air(p) {
                        *seen = Some(Seen::Dug);
                    }
                }
            }
            *tile = (stamp, first, dug);
        }
        if !changed {
            return;
        }
        self.dug = vec![None; self.tops.len() * size.y as usize];
        for (_, first, dug) in &self.tiles {
            let all = &mut self.dug[(first * size.y) as usize..];
            for (all, &seen) in all.iter_mut().zip(dug) {
                if seen.is_some() && *all != Some(Seen::Way) {
                    *all = seen;
                }
            }
        }
    }

    /// The world from there, its columns by `size.y` levels, the lowest level first: the ground of the row through `at`, then what is dug and
    /// `ordered`, the blocks to dig, of every row.
    pub fn view(
        &self,
        world: &World,
        ground: impl Fn(Pos) -> i32,
        at: Pos,
        ordered: impl Iterator<Item = Pos>,
    ) -> Vec<Seen> {
        let (size, facing) = (world.size(), self.facing);
        let (wide, deep) = facing.extent(size);
        let shown = facing.of(size, at).1.clamp(0, deep - 1);
        let mut all = vec![Seen::Sky; (wide * size.y) as usize];
        for column in 0..wide {
            let own = ground(facing.cell(size, (column, shown), 0));
            for y in 0..self.tops[column as usize] {
                // As the ground was: what nobody has seen is not told.
                let seen = match world.get(facing.cell(size, (column, shown), y)) {
                    _ if y >= own => Seen::Hills,
                    BlockKind::Grass => Seen::Grass,
                    BlockKind::Dirt => Seen::Dirt,
                    BlockKind::Air if y + 1 == own => Seen::Grass,
                    BlockKind::Rock | BlockKind::Air => Seen::Rock,
                };
                let dug = self.dug[(column * size.y + y) as usize];
                all[(y * wide + column) as usize] = dug.unwrap_or(seen);
            }
        }
        for p in ordered.filter(|&p| world.in_bounds(p)) {
            all[(p.y * wide + facing.of(size, p).0) as usize] = Seen::Ordered;
        }
        all
    }
}

/// What a click on the side view leads to: the cell nearest the row through `at` that is dug, or one of `ordered`, in the column and at the
/// level `(column, y)`.
pub fn place_of(
    world: &World,
    known: &Known,
    ground: impl Fn(Pos) -> i32,
    facing: Facing,
    (column, y): (i32, i32),
    at: Pos,
    ordered: impl Iterator<Item = Pos>,
) -> Option<Pos> {
    let size = world.size();
    let shown = facing.of(size, at).1;
    let dug = (0..facing.extent(size).1)
        .map(|row| facing.cell(size, (column, row), y))
        .filter(|&p| world.in_bounds(p) && y < ground(p) && known.contains(p))
        .filter(|&p| world.is_air(p) || is_way(world, p));
    dug.chain(ordered.filter(|&p| (facing.of(size, p).0, p.y) == (column, y)))
        .min_by_key(|&p| (facing.of(size, p).1 - shown).abs())
}

fn is_way(world: &World, p: Pos) -> bool {
    world.is_ladder(p) || world.is_step(p) || world.wind(p).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six levels of rock on 8 × 8, two more over its northern rows.
    fn hill() -> (World, impl Fn(Pos) -> i32 + Copy) {
        let ground = |p: Pos| if p.z < 2 { 8 } else { 6 };
        let mut w = World::new(Pos::new(8, 10, 8));
        for z in 0..8 {
            for x in 0..8 {
                for y in 0..ground(Pos::new(x, 0, z)) {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        (w, ground)
    }

    fn at(seen: &[Seen], x: i32, y: i32) -> Seen {
        seen[(y * 8 + x) as usize]
    }

    /// `Depths::view`, looked at anew.
    fn side_view(
        world: &World,
        known: &Known,
        ground: impl Fn(Pos) -> i32 + Copy,
        facing: Facing,
        at: Pos,
        ordered: impl Iterator<Item = Pos>,
    ) -> Vec<Seen> {
        let mut depths = Depths::new(world.size(), ground, facing);
        depths.sync(world, known, ground, &TileStamps::new(world.size(), 1));
        depths.view(world, ground, at, ordered)
    }

    const NORTH: Facing = Facing::North;

    #[test]
    fn all_that_is_dug_shows_whatever_its_row() {
        let (mut w, ground) = hill();
        for p in [(2, 3, 7), (5, 1, 2), (6, 7, 0)] {
            w.set(Pos::new(p.0, p.1, p.2), BlockKind::Air);
        }
        let known = Known::all(w.size());
        let ordered = || [Pos::new(3, 3, 6)].into_iter();
        let seen = side_view(&w, &known, ground, NORTH, Pos::new(0, 0, 4), ordered());
        assert_eq!(at(&seen, 2, 3), Seen::Dug);
        assert_eq!(at(&seen, 5, 1), Seen::Dug);
        assert_eq!(at(&seen, 6, 7), Seen::Dug); // in the hill behind
        assert_eq!(at(&seen, 3, 3), Seen::Ordered);
        assert_eq!(at(&seen, 0, 5), Seen::Rock);
        assert_eq!(at(&seen, 0, 6), Seen::Hills);
        assert_eq!(at(&seen, 0, 8), Seen::Sky);
        // From the other sides: the north is on the left looking east, on the right looking west.
        let to = |facing| side_view(&w, &known, ground, facing, Pos::new(4, 0, 4), ordered());
        let (east, south, west) = (to(Facing::East), to(Facing::South), to(Facing::West));
        assert_eq!(
            (at(&east, 7, 3), at(&east, 6, 3)),
            (Seen::Dug, Seen::Ordered)
        );
        assert_eq!(
            (at(&west, 0, 3), at(&west, 1, 3)),
            (Seen::Dug, Seen::Ordered)
        );
        assert_eq!(
            (at(&south, 5, 3), at(&south, 4, 3)),
            (Seen::Dug, Seen::Ordered)
        );
        assert_eq!((at(&east, 1, 7), at(&east, 2, 7)), (Seen::Rock, Seen::Sky));
        assert_eq!((at(&west, 6, 7), at(&west, 5, 7)), (Seen::Rock, Seen::Sky));
    }

    /// What only a tile's stamp tells of is found, in a world of several tiles, from all sides, as by one who looks through all of it.
    #[test]
    fn a_change_is_seen_by_its_tile_alone() {
        let size = Pos::new(40, 6, 24);
        let ground = |_: Pos| 5;
        let mut w = World::new(size);
        for (x, z) in crate::tiles::Area::whole(size).columns() {
            for y in 0..5 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
        let known = Known::all(size);
        let mut stamps = TileStamps::new(size, 1);
        let mut all: Vec<Depths> = (0..4)
            .map(|turn| Depths::new(size, ground, Facing::of_turn(turn)))
            .collect();
        let digs = [(3, 2, 20), (39, 1, 23), (17, 3, 0), (3, 2, 5), (20, 4, 15)];
        for (n, (x, y, z)) in digs.into_iter().enumerate() {
            w.set(Pos::new(x, y, z), BlockKind::Air);
            stamps.mark([(x, z)], n as u64 + 2);
            for depths in &mut all {
                depths.sync(&w, &known, ground, &stamps);
                let at = Pos::new(0, 0, 9);
                let none = std::iter::empty;
                let seen = depths.view(&w, ground, at, none());
                assert_eq!(
                    seen,
                    side_view(&w, &known, ground, depths.facing, at, none())
                );
                let column = depths.facing.of(size, Pos::new(x, y, z)).0;
                let wide = depths.facing.extent(size).0;
                assert_eq!(seen[(y * wide + column) as usize], Seen::Dug);
            }
        }
        // Filled again.
        w.set(Pos::new(3, 2, 20), BlockKind::Rock);
        w.set(Pos::new(3, 2, 5), BlockKind::Rock);
        stamps.mark([(3, 20), (3, 5)], 9);
        all[0].sync(&w, &known, ground, &stamps);
        let seen = all[0].view(&w, ground, Pos::new(0, 0, 9), std::iter::empty());
        assert_eq!(seen[2 * 40 + 3], Seen::Rock);
    }

    #[test]
    fn a_cell_is_found_back_from_its_column_and_row() {
        let size = Pos::new(5, 4, 9);
        let p = Pos::new(1, 2, 7);
        for turn in 0..4 {
            let facing = Facing::of_turn(turn);
            assert_eq!(facing.cell(size, facing.of(size, p), p.y), p);
        }
        assert_eq!(Facing::of_turn(-1), Facing::West);
    }

    #[test]
    fn a_cave_nobody_has_seen_is_not_told() {
        let (mut w, ground) = hill();
        w.set(Pos::new(2, 3, 4), BlockKind::Air);
        let unknown = Known::new(w.size());
        let from = Pos::new(0, 0, 4);
        let none = std::iter::empty;
        let seen = side_view(&w, &unknown, ground, NORTH, from, none());
        assert_eq!(at(&seen, 2, 3), Seen::Rock);
        let place = place_of(&w, &unknown, ground, NORTH, (2, 3), from, none());
        assert_eq!(place, None);
    }

    #[test]
    fn a_click_leads_to_the_nearest_row_dug() {
        let (mut w, ground) = hill();
        for z in [0, 6] {
            w.set(Pos::new(2, 3, z), BlockKind::Air);
        }
        let known = Known::all(w.size());
        let place = |facing, column: i32, y: i32, from: Pos| {
            let ordered = [Pos::new(4, 3, 5)].into_iter();
            place_of(&w, &known, ground, facing, (column, y), from, ordered)
        };
        let row = |x, z| place(NORTH, x, 3, Pos::new(0, 0, z)).map(|p| p.z);
        assert_eq!((row(2, 1), row(2, 4)), (Some(0), Some(6)));
        assert_eq!((row(4, 0), row(7, 0)), (Some(5), None));
        assert_eq!(place(NORTH, 2, 99, Pos::new(0, 0, 0)), None);
        let west = place(Facing::West, 1, 3, Pos::new(0, 0, 0));
        assert_eq!(west, Some(Pos::new(2, 3, 6)));
    }
}
