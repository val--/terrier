//! Which cells of the shown level are the floor of a tall room, and how high it is, so the 3D level cut shows
//! all of its height (`TerrierView::update_tall`): the walls over them that face the camera rise to their
//! ceiling (`view3d/shaders.rs`, `CUT_SHADER`), those on its side stay cut. Engine-free.

use terrier_sim::{Known, Pos, World, is_pillar};

use crate::tiles::{Area, TileStamps};
use crate::walls::Cut;

/// The most levels shown of a room, the shown one included; a higher cavern is cut there.
pub const MOST: i32 = 8;
/// A hollow of fewer cells is no room: the way out of a stair, a ladder's head.
const LEAST: usize = 4;

/// What a tall room's cells are to its stairs (`Tall::stairs`): nothing, the door up them, or the rock they are
/// cut in, which shows whole.
pub const DOOR: u8 = 128;
pub const STAIRS: u8 = 255;
/// Of these, a spiral's landing right over the shown level: its floor shows there, no cut.
pub const LANDING: u8 = 230;

/// The tall rooms of a level, per column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tall {
    pub heights: Vec<u8>,
    pub stairs: Vec<u8>,
    /// How many levels under the shown one the floor is, in a room seen from one of its upper levels (`sunk`); 0 elsewhere.
    pub sunk: Vec<u8>,
}

impl Tall {
    /// Whether stairs or a landing are among them, for the shaders to look for theirs (`has_stairs`); a door is none.
    pub fn has_stairs(&self) -> bool {
        self.stairs.iter().any(|&s| s >= LANDING)
    }
}

/// What a column holds from a level up, whatever stands round it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Column {
    /// Its block is a spiral's pillar (`is_pillar`), known.
    pillar: bool,
    /// The way to the post of the lower tread of a spiral's quarter, known.
    post: Option<(i8, i8)>,
    /// How far up a flight of stairs is on its rock, and how high that and the air over it go.
    flight: Option<(u8, u8)>,
    /// How many levels are open and known, under a roof: two or more, else 0. Of a ladder, or of a room.
    high: u8,
    ladder: bool,
    /// Open, known and roofed: how far under it the floor is (`floor_under`), 0 for none too.
    floor: Option<u8>,
    /// Whether it has one.
    stands: bool,
    block: Block,
}

/// What the shaders are told of a column's block on the shown level, and who looks for torches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    pub full: bool,
    pub step: bool,
    pub ladder: bool,
    /// Known, in the world and not full.
    pub open: bool,
    /// A torch hangs on it, burning or not.
    pub torch: bool,
}

impl Block {
    fn new(world: &World, known: &Known, p: Pos) -> Self {
        let inside = world.in_bounds(p);
        let full = inside && world.is_full(p);
        Self {
            full,
            step: world.is_step(p),
            ladder: world.is_ladder(p),
            open: inside && !full && known.contains(p),
            torch: world.block(p).torch().is_some(),
        }
    }
}

impl Column {
    fn new(world: &World, known: &Known, p: Pos) -> Self {
        let size = world.size();
        let mut column = Self {
            block: Block::new(world, known, p),
            ..Self::default()
        };
        let free = |p: Pos| {
            world.in_bounds(p) && known.contains(p) && (world.is_air(p) || world.is_ladder(p))
        };
        let inside = p.x > 0 && p.z > 0 && p.x < size.x - 1 && p.z < size.z - 1;
        if inside && known.contains(p) {
            column.pillar = is_pillar(world, p);
            column.post = (world.wind(p).filter(|w| !w.high)).map(|w| {
                let (dx, dz) = w.post();
                (dx as i8, dz as i8)
            });
        }
        // Rock up to a flight of stairs, and the air over it.
        let rock = (0..MOST)
            .take_while(|&up| world.is_full(p.offset(0, up, 0)))
            .count() as i32;
        let flight = p.offset(0, rock, 0);
        if world.is_step(flight) && known.contains(flight) {
            let over = (rock + 1..MOST)
                .take_while(|&up| free(p.offset(0, up, 0)))
                .count() as i32;
            column.flight = Some((rock as u8, (rock + 1 + over) as u8));
        }
        if rock > 0 || !known.contains(p) {
            return column;
        }
        let top = world.surface_level(p.x, p.z).unwrap_or(0);
        let high = (0..MOST).take_while(|&up| free(p.offset(0, up, 0))).count() as i32;
        if high >= 2 && top > p.y + high {
            column.high = high as u8;
            column.ladder = world.is_ladder(p);
        }
        if top > p.y + 1 {
            let floor = floor_under(world, known, p);
            column.floor = Some(floor.unwrap_or(0) as u8);
            column.stands = floor.is_some();
        }
        column
    }
}

/// The columns of the shown level, looked through again only in the tiles where something changed: a block dug on a wide map changes a few.
#[derive(Default)]
pub struct Columns {
    level: i32,
    size: (i32, i32),
    stamps: Vec<u64>,
    columns: Vec<Column>,
}

impl Columns {
    /// The tall rooms of `level` (`Tall`); those being dug, in the boxes `works`, are none yet: with their upper blocks dug here and not
    /// there, their walls were of any height.
    pub fn heights(
        &mut self,
        world: &World,
        known: &Known,
        level: i32,
        works: &[(Pos, Pos)],
        stamps: &TileStamps,
    ) -> Tall {
        let size = world.size();
        if (self.level, self.size) != (level, (size.x, size.z)) {
            (self.level, self.size) = (level, (size.x, size.z));
            self.stamps.clear();
            self.columns = vec![Column::default(); (size.x * size.z) as usize];
        }
        for (i, stamp) in stamps.stamps().iter().enumerate() {
            if self.stamps.get(i) != Some(stamp) {
                self.look(world, known, stamps.area(i));
            }
        }
        self.stamps = stamps.stamps().to_vec();
        let dug = |&&(low, high): &&(Pos, Pos)| (low.y..=high.y).contains(&level);
        if !works.iter().any(|work| dug(&work)) {
            return heights_of(world, known, level, &self.columns);
        }
        let mut columns = self.columns.clone();
        for (low, high) in works.iter().filter(dug) {
            for (x, z) in (low.z..=high.z).flat_map(|z| (low.x..=high.x).map(move |x| (x, z))) {
                if x >= 0 && z >= 0 && x < size.x && z < size.z {
                    columns[(z * size.x + x) as usize] = Column::default();
                }
            }
        }
        // As bright as ever from its upper levels.
        let sunk = sunk(size, &self.columns);
        Tall {
            sunk,
            ..heights_of(world, known, level, &columns)
        }
    }

    /// The blocks of the level `heights` was last asked for, row by row, x first.
    pub fn blocks(&self) -> impl ExactSizeIterator<Item = Block> + '_ {
        self.columns.iter().map(|column| column.block)
    }

    fn look(&mut self, world: &World, known: &Known, area: Area) {
        for (x, z) in area.columns() {
            self.columns[(z * self.size.0 + x) as usize] =
                Column::new(world, known, Pos::new(x, self.level, z));
        }
    }
}

/// Per column (row by row, x first), how many levels are shown from `level` up: 0 where the level cut is as
/// everywhere. A tall room's cells are open, known to the colony and roofed, two levels high or more, and
/// most of their region stands on a floor, the level's or one under it: from its upper levels a room shows as from its
/// floor's, so that it stays the same room as the player goes up. Its
/// ladders, in the wall, go as high as it, and so do the flights of its stairs and their door, and the columns
/// of a spiral in it.
fn heights_of(world: &World, known: &Known, level: i32, columns: &[Column]) -> Tall {
    let size = world.size();
    let at = |x: i32, z: i32| (z * size.x + x) as usize;
    let place = |i: usize| (i as i32 % size.x, i as i32 / size.x);
    let mut open = vec![0; columns.len()];
    let mut ladders = Vec::new();
    let mut flights = Vec::new();
    let mut spirals = Vec::new();
    let mut spiral = vec![false; open.len()];
    let mut well = spiral.clone();
    for (i, column) in columns.iter().enumerate() {
        let (x, z) = place(i);
        if column.pillar {
            let around: Vec<(i32, i32)> = (z - 1..=z + 1)
                .flat_map(|z| (x - 1..=x + 1).map(move |x| (x, z)))
                .collect();
            // In a room it is open under its stairs; alone, or beside one, only its own way is.
            let open = (around.iter())
                .filter(|&&(x, z)| world.is_air(Pos::new(x, level, z)))
                .count();
            if open < 3 {
                around.iter().for_each(|&(x, z)| well[at(x, z)] = true);
                continue;
            }
            around.iter().for_each(|&(x, z)| spiral[at(x, z)] = true);
            spirals.push(around);
        }
        // The 2 by 2 cells round a post, by the lower tread of this level.
        if let Some((dx, dz)) = column.post {
            let (dx, dz) = (i32::from(dx), i32::from(dz));
            let around: Vec<_> = [(0, 0), (dx, 0), (0, dz), (dx, dz)]
                .map(|(dx, dz)| (x + dx, z + dz))
                .into();
            around.iter().for_each(|&(x, z)| spiral[at(x, z)] = true);
            spirals.push(around);
        }
    }
    for (i, column) in columns.iter().enumerate().filter(|&(i, _)| !spiral[i]) {
        let (x, z) = place(i);
        if let Some((up, high)) = column.flight.filter(|_| !well[i]) {
            flights.push((Pos::new(x, level + i32::from(up), z), high));
        } else if column.ladder {
            ladders.push((x, z, column.high));
        } else {
            open[i] = column.high;
        }
    }
    let beside = |x: i32, z: i32| {
        ([(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter())
            .map(move |(dx, dz)| (x + dx, z + dz))
            .filter(move |&(x, z)| x >= 0 && z >= 0 && x < size.x && z < size.z)
    };
    let mut seen = vec![false; open.len()];
    let mut shown = vec![0; open.len()];
    for z in 0..size.z {
        for x in 0..size.x {
            if open[at(x, z)] == 0 || seen[at(x, z)] {
                continue;
            }
            seen[at(x, z)] = true;
            let mut region = vec![(x, z)];
            let mut next = 0;
            while next < region.len() {
                let (x, z) = region[next];
                next += 1;
                for (x, z) in beside(x, z) {
                    if open[at(x, z)] > 0 && !seen[at(x, z)] {
                        seen[at(x, z)] = true;
                        region.push((x, z));
                    }
                }
            }
            let floors = (region.iter())
                .filter(|&&(x, z)| columns[at(x, z)].stands)
                .count();
            if region.len() >= LEAST && 2 * floors > region.len() {
                for (x, z) in region {
                    shown[at(x, z)] = open[at(x, z)];
                }
            }
        }
    }
    let rooms = shown.clone();
    for (x, z, high) in ladders {
        let room = beside(x, z).map(|(x, z)| rooms[at(x, z)]).max();
        shown[at(x, z)] = high.min(room.unwrap_or(0));
    }
    let mut stairs = vec![0; shown.len()];
    for around in spirals {
        let room = (around.iter())
            .flat_map(|&(x, z)| beside(x, z))
            .filter(|&(x, z)| !spiral[at(x, z)])
            .map(|(x, z)| rooms[at(x, z)])
            .max();
        if let Some(room @ 2..) = room {
            for (x, z) in around {
                shown[at(x, z)] = room;
                let under = Pos::new(x, level, z);
                let landing = world.is_full(under) && world.is_floor(under.up());
                stairs[at(x, z)] = if landing { LANDING } else { STAIRS };
            }
        }
    }
    // From the lowest: each stands beside the room, or behind the one under it.
    flights.sort_by_key(|(p, _)| p.y);
    for (p, high) in flights {
        let i = at(p.x, p.z);
        let Some(room) = beside(p.x, p.z).map(|(x, z)| shown[at(x, z)]).max() else {
            continue;
        };
        if room < 2 {
            continue;
        }
        shown[i] = high.min(room);
        stairs[i] = STAIRS;
        let door = (world.ramp(p)).map(|rise| rise.step(p, 1));
        let door = door
            .filter(|&q| world.is_floor(q) && known.contains(q))
            .map(|q| at(q.x, q.z))
            .filter(|&q| shown[q] == 0);
        if let Some(q) = door {
            shown[q] = shown[i];
            stairs[q] = DOOR;
        }
    }
    Tall {
        heights: shown,
        stairs,
        sunk: sunk(size, columns),
    }
}

/// How many levels under `p`, an open cell the colony knows, the floor is, 0 when it stands on it; none within `MOST`.
fn floor_under(world: &World, known: &Known, p: Pos) -> Option<i32> {
    let open = |p: Pos| world.in_bounds(p) && known.contains(p) && !world.is_full(p);
    (0..MOST)
        .find(|&down| p.y - down == 0 || world.is_full(p.offset(0, -down - 1, 0)))
        .filter(|&down| (0..=down).all(|down| open(p.offset(0, -down, 0))))
}

/// Per column, how far under `level` the floor of the roofed room open there is, when most of the room is that way: it is
/// then as bright as from its floor's level. A pit in a room, whose floor is the level's, is not.
fn sunk(size: Pos, columns: &[Column]) -> Vec<u8> {
    let count = columns.len();
    let floors: Vec<Option<u8>> = columns.iter().map(|column| column.floor).collect();
    let mut sunk = vec![0; count];
    let mut seen = vec![false; count];
    for start in 0..count {
        if floors[start].is_none() || seen[start] {
            continue;
        }
        seen[start] = true;
        let mut region = vec![start];
        let mut next = 0;
        while next < region.len() {
            let (x, z) = (region[next] as i32 % size.x, region[next] as i32 / size.x);
            for (x, z) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                let i = (z * size.x + x) as usize;
                if x >= 0 && z >= 0 && x < size.x && z < size.z && floors[i].is_some() && !seen[i] {
                    seen[i] = true;
                    region.push(i);
                }
            }
            next += 1;
        }
        let under = region.iter().filter(|&&i| floors[i] > Some(0)).count();
        if region.len() >= LEAST && 2 * under > region.len() {
            for i in region {
                sunk[i] = floors[i].unwrap_or(0);
            }
        }
    }
    sunk
}

impl Tall {
    /// `sunk` in the column of `p`, in a world of `size`.
    pub fn sunk_at(&self, size: Pos, p: Pos) -> i32 {
        if p.x < 0 || p.z < 0 || p.x >= size.x || p.z >= size.z {
            return 0;
        }
        (self.sunk.get((p.z * size.x + p.x) as usize)).map_or(0, |&down| i32::from(down))
    }

    /// How many levels of the room show from the shown one up, over the column of `p`: `heights`, and the shown one alone on the
    /// highest level of a room whose floor is under it.
    fn shown_at(&self, size: Pos, p: Pos) -> i32 {
        let high = (self.heights.get((p.z * size.x + p.x) as usize)).map_or(0, |&high| high);
        i32::from(high).max(i32::from(self.sunk_at(size, p) > 0))
    }

    /// How many levels the wall `at`, a column of the shown level `level`, shows over the room before it, on a side `toward` the camera, and
    /// that side; 0 for none.
    pub fn wall_height(
        &self,
        world: &World,
        level: i32,
        at: (i32, i32),
        toward: [f32; 3],
    ) -> (i32, (i32, i32)) {
        let size = world.size();
        if self.heights.is_empty() || !world.in_bounds(Pos::new(at.0, level, at.1)) {
            return (0, (0, 0));
        }
        let sides = [
            (toward[0].signum() as i32, 0),
            (0, toward[2].signum() as i32),
        ];
        let on = |(x, z): (i32, i32)| x >= 0 && z >= 0 && x < size.x && z < size.z;
        (sides.into_iter())
            .filter(|&(dx, dz)| on((at.0 + dx, at.1 + dz)))
            .map(|(dx, dz)| {
                let before = Pos::new(at.0 + dx, level, at.1 + dz);
                (self.shown_at(size, before), (dx, dz))
            })
            .max_by_key(|&(high, _)| high)
            .unwrap_or((0, (0, 0)))
    }

    /// The block of a tall room's wall a ray of the 3D view meets, the shown level drawn as `cut`: where it goes out of the room into rock,
    /// under the shown level too in a room seen from one of its upper levels.
    pub fn pointed_wall(
        &self,
        world: &World,
        cut: Cut,
        origin: [f32; 3],
        dir: [f32; 3],
    ) -> Option<Pos> {
        /// Finer than how far a raw wall stands out.
        const STEP: f32 = 0.04;
        let (size, level) = (world.size(), cut.level);
        if dir[1] >= -1e-6 || self.heights.is_empty() {
            return None;
        }
        let mut t = ((level + MOST) as f32 - origin[1]) / dir[1];
        let mut inside = false;
        let mut bottom = level;
        loop {
            let mut q: [f32; 3] = std::array::from_fn(|a| origin[a] + dir[a] * t);
            q[1] = cut.real(q[1]);
            if q[1] < bottom as f32 {
                return None;
            }
            let (x, z) = (q[0].floor() as i32, q[2].floor() as i32);
            let on = x >= 0 && z >= 0 && x < size.x && z < size.z;
            let high = if on {
                self.shown_at(size, Pos::new(x, level, z))
            } else {
                0
            };
            let floor = level - self.sunk_at(size, Pos::new(x, level, z));
            let here = q[1] < (level + high) as f32 && q[1] >= floor as f32;
            if inside && !here {
                let p = Pos::new(x, q[1].floor() as i32, z);
                return (on && world.is_full(p)).then_some(p);
            }
            inside = here;
            bottom = if here { floor } else { level };
            t += STEP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terrier_sim::{BlockKind, Dir};

    /// Looked at anew.
    fn heights(world: &World, known: &Known, level: i32) -> Tall {
        let stamps = TileStamps::new(world.size(), 1);
        Columns::default().heights(world, known, level, &[], &stamps)
    }

    /// A room dug block by block, with its stairs, in a world of several tiles: what is kept of the others is what looking at all of it tells.
    #[test]
    fn a_change_is_seen_by_its_tile_alone() {
        let size = Pos::new(40, 14, 40);
        let mut w = World::new(size);
        for (x, z) in Area::whole(size).columns() {
            for y in 0..12 {
                w.set(Pos::new(x, y, z), BlockKind::Rock);
            }
        }
        let known = Known::all(size);
        let mut stamps = TileStamps::new(size, 1);
        let mut kept: Vec<Columns> = (0..12).map(|_| Columns::default()).collect();
        let room = (12..20)
            .flat_map(|x| (13..18).flat_map(move |z| (3..7).rev().map(move |y| Pos::new(x, y, z))));
        let mut tall = 0;
        for (n, p) in room.enumerate() {
            if p == Pos::new(19, 3, 15) {
                // A flight against the last wall.
                w.set_block(p, terrier_sim::Block::step(BlockKind::Rock, Dir::PlusX));
            } else {
                w.set(p, BlockKind::Air);
            }
            stamps.mark([(p.x, p.z)], n as u64 + 2);
            for (level, columns) in (0..).zip(&mut kept) {
                let all = heights(&w, &known, level);
                assert!(
                    columns.heights(&w, &known, level, &[], &stamps) == all,
                    "{p:?} seen from {level}"
                );
                let blocks = (0..size.z)
                    .flat_map(|z| (0..size.x).map(move |x| Pos::new(x, level, z)))
                    .map(|p| Block::new(&w, &known, p));
                assert!(columns.blocks().eq(blocks), "{p:?}, the blocks of {level}");
                tall = tall.max(all.heights.iter().filter(|&&high| high > 0).count());
            }
        }
        assert!(tall >= 35, "{tall}");
    }

    /// Rock with, on level 2, a 3 by 3 room 4 high at (2, 2), a ladder in its east wall up to its top, a corridor
    /// west of it one high, and a ladder shaft up to the open air away from it.
    fn world() -> World {
        let mut w = World::new(Pos::new(12, 12, 12));
        for y in 0..10 {
            for z in 0..12 {
                for x in 0..12 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        for y in 2..6 {
            for z in 2..5 {
                for x in 2..5 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
            w.set_ladder(Pos::new(5, y, 3), BlockKind::Rock, Dir::PlusX);
        }
        w.set(Pos::new(1, 2, 3), BlockKind::Air);
        for y in 2..10 {
            w.set_ladder(Pos::new(9, y, 9), BlockKind::Rock, Dir::PlusX);
        }
        w
    }

    #[test]
    fn a_tall_room_and_its_ladder_show_whole_from_each_of_its_levels() {
        let w = world();
        let known = Known::all(w.size());
        let of =
            |level: i32, x: i32, z: i32| heights(&w, &known, level).heights[(z * 12 + x) as usize];
        assert_eq!([of(2, 2, 2), of(2, 4, 4), of(2, 5, 3)], [4, 4, 4]);
        // The corridor, the rock and the shaft are cut as ever.
        assert_eq!([of(2, 1, 3), of(2, 7, 7), of(2, 9, 9)], [0, 0, 0]);
        // One and two levels up, what is left of its height, as bright as from its floor; its top level hides nothing.
        assert_eq!([of(3, 3, 3), of(4, 3, 3), of(3, 5, 3)], [3, 2, 3]);
        let sunk =
            |level: i32, x: i32, z: i32| heights(&w, &known, level).sunk[(z * 12 + x) as usize];
        assert_eq!([sunk(2, 3, 3), sunk(3, 3, 3), sunk(5, 3, 3)], [0, 1, 3]);
        assert_eq!([sunk(3, 1, 3), sunk(3, 9, 9)], [0, 0]);
        for level in [1, 5, 6] {
            assert!(
                heights(&w, &known, level).heights.iter().all(|&h| h == 0),
                "{level}"
            );
        }
    }

    #[test]
    fn the_wall_of_a_tall_room_is_pointed_at_on_all_its_height() {
        let w = world();
        let tall = heights(&w, &Known::all(w.size()), 2);
        // Down towards -x and -z, as the camera looks: the walls seen are those at x = 1 and z = 1.
        let dir = [-1.0, -1.0, -0.4];
        let at = |to: [f32; 3]| {
            let from: [f32; 3] = std::array::from_fn(|a| to[a] - 20.0 * dir[a]);
            let cut = Cut {
                level: 2,
                low: false,
            };
            tall.pointed_wall(&w, cut, from, dir)
        };
        for y in [2.3, 3.5, 4.5, 5.6] {
            assert_eq!(at([2.0, y, 2.5]), Some(Pos::new(1, y as i32, 2)), "{y}");
        }
        assert_eq!(at([3.5, 2.0, 3.5]), None); // its floor
        // From a level over its floor, the wall under that level too.
        let over = heights(&w, &Known::all(w.size()), 4);
        let below = |to: [f32; 3]| {
            let from: [f32; 3] = std::array::from_fn(|a| to[a] - 20.0 * dir[a]);
            let cut = Cut {
                level: 4,
                low: false,
            };
            over.pointed_wall(&w, cut, from, dir)
        };
        for y in [2.3, 3.5, 4.5, 5.6] {
            assert_eq!(below([2.0, y, 2.5]), Some(Pos::new(1, y as i32, 2)), "{y}");
        }
        assert_eq!(below([3.5, 2.0, 3.5]), None);
        assert_eq!(over.wall_height(&w, 4, (1, 4), [1.0, 1.0, 1.0]).0, 2);
        // From its highest level, one level high there, as well.
        let top = heights(&w, &Known::all(w.size()), 5);
        let cut = Cut {
            level: 5,
            low: false,
        };
        for y in [2.3, 4.5, 5.6] {
            let from: [f32; 3] = std::array::from_fn(|a| [2.0, y, 2.5][a] - 20.0 * dir[a]);
            assert_eq!(
                top.pointed_wall(&w, cut, from, dir),
                Some(Pos::new(1, y as i32, 2)),
                "{y}"
            );
        }
        assert_eq!(top.wall_height(&w, 5, (1, 4), [1.0, 1.0, 1.0]).0, 1);
        assert_eq!(at([8.0, 4.0, 8.0]), None); // the rock
        let seen = |x: i32, z: i32| tall.wall_height(&w, 2, (x, z), [1.0, 1.0, 1.0]).0;
        assert_eq!(
            [seen(1, 4), seen(3, 1), seen(5, 1), seen(7, 7)],
            [4, 4, 0, 0]
        );
    }

    #[test]
    fn a_room_being_dug_is_cut_as_everywhere() {
        let w = world();
        let known = Known::all(w.size());
        let stamps = TileStamps::new(w.size(), 1);
        let at = |level: i32, works: &[(Pos, Pos)]| {
            let all = Columns::default().heights(&w, &known, level, works, &stamps);
            all.heights.iter().filter(|&&high| high > 0).count()
        };
        let work = (Pos::new(2, 2, 2), Pos::new(4, 5, 4));
        assert!(at(2, &[]) >= 9);
        assert_eq!(at(2, &[work]), 0);
        let upper = Columns::default().heights(&w, &known, 4, &[work], &stamps);
        assert_eq!(upper.sunk_at(w.size(), Pos::new(3, 4, 3)), 2, "as bright");
        let under = (Pos::new(2, 0, 2), Pos::new(4, 1, 4));
        assert_eq!(at(2, &[under]), at(2, &[]), "one under it is another");
        let half = (work.0, Pos::new(2, 5, 4));
        assert_eq!(
            at(2, &[half]),
            at(2, &[]) - 3,
            "what is dug already stays high"
        );
    }

    #[test]
    fn neither_open_ground_nor_what_nobody_knows_is_a_tall_room() {
        let mut w = world();
        let known = Known::new(w.size());
        assert!(heights(&w, &known, 2).heights.iter().all(|&h| h == 0));
        for y in 6..10 {
            for z in 2..5 {
                for x in 2..5 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
        let known = Known::all(w.size());
        assert!(heights(&w, &known, 2).heights.iter().all(|&h| h == 0));
    }

    #[test]
    fn a_tall_rooms_stairs_show_whole_up_to_their_door() {
        let mut w = world();
        for x in 0..3 {
            for y in 2..=2 + x {
                w.set(Pos::new(2 + x, y, 2), BlockKind::Rock);
            }
            let p = Pos::new(2 + x, 2 + x, 2);
            w.set_block(p, terrier_sim::Block::step(BlockKind::Rock, Dir::PlusX));
        }
        w.set(Pos::new(5, 5, 2), BlockKind::Air);
        let tall = heights(&w, &Known::all(w.size()), 2);
        let of = |x: i32, z: i32| {
            (
                tall.heights[(z * 12 + x) as usize],
                tall.stairs[(z * 12 + x) as usize],
            )
        };
        assert_eq!([of(2, 2), of(3, 2), of(4, 2)], [(4, STAIRS); 3]);
        assert_eq!([of(5, 2), of(3, 3), of(6, 2)], [(4, DOOR), (4, 0), (0, 0)]);
    }

    #[test]
    fn stairs_and_a_landing_are_looked_for_and_a_door_is_not() {
        let of = |stairs: Vec<u8>| {
            Tall {
                stairs,
                ..Tall::default()
            }
            .has_stairs()
        };
        assert!(of(vec![0, STAIRS]) && of(vec![LANDING, DOOR]));
        assert!(!of(vec![0, DOOR]) && !of(Vec::new()));
    }

    #[test]
    fn a_spiral_in_a_room_shows_whole_and_alone_in_the_rock_is_cut() {
        let mut w = World::new(Pos::new(16, 14, 16));
        for y in 0..11 {
            for z in 0..16 {
                for x in 0..16 {
                    w.set(Pos::new(x, y, z), BlockKind::Rock);
                }
            }
        }
        // Round (4, 4) in a room from level 2 to 5, and round (12, 12) in the rock.
        for y in 2..6 {
            for z in 2..8 {
                for x in 2..8 {
                    if (x - 4i32).abs() > 1 || (z - 4i32).abs() > 1 {
                        w.set(Pos::new(x, y, z), BlockKind::Air);
                    }
                }
            }
        }
        for y in 2..5 {
            for z in 8..15 {
                for x in 9..11 {
                    w.set(Pos::new(x, y, z), BlockKind::Air);
                }
            }
        }
        let sides = [(0, -1), (1, 0), (0, 1), (-1, 0)];
        let rises = [Dir::PlusX, Dir::PlusZ, Dir::MinusX, Dir::MinusZ];
        for (cx, cz) in [(4, 4), (12, 12)] {
            for k in 0..4 {
                let p = Pos::new(cx + sides[k].0, 2 + k as i32, cz + sides[k].1);
                w.set(p.up(), BlockKind::Air);
                if cx == 4 && k > 1 {
                    w.set(Pos::new(p.x, 2, p.z), BlockKind::Air);
                    w.set(Pos::new(5 - 2 * (k as i32 - 2), 2, 5), BlockKind::Air);
                }
                w.set_block(p, terrier_sim::Block::step(BlockKind::Rock, rises[k]));
            }
        }
        let t = heights(&w, &Known::all(w.size()), 2);
        let of = |x: usize, z: usize| (t.heights[z * 16 + x], t.stairs[z * 16 + x]);
        for (x, z) in [(3, 3), (4, 4), (5, 5), (3, 5)] {
            assert_eq!(of(x, z), (4, STAIRS), "{x}, {z}");
        }
        assert_eq!(of(7, 7), (4, 0));
        assert_eq!(of(10, 12), (3, 0));
        for (x, z) in [(12, 12), (11, 11), (12, 11), (13, 12), (11, 12)] {
            assert_eq!(of(x, z), (0, 0), "{x}, {z}");
        }
        assert!(t.has_stairs());
        assert!(!heights(&w, &Known::all(w.size()), 9).has_stairs());
    }
}
