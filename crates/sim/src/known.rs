//! What the colony has seen of the world: one bit per block, colony-wide (dwarves share what
//! they see; nothing here belongs to a dwarf).
//!
//! The reveal rule. A block is "open" when it is not a full cube (air, a ramp, stairs, a
//! spiral or a ladder).
//! - At the start the colony knows the open space joined to the sky (the top layer) or to a
//!   dwarf's cell, and every block around it (the 26 neighbours of each of its cells).
//! - When a dwarf swings at an order for the first time, and when a block is dug or carved, the
//!   order's blocks (or the block) and the 26 blocks around each become known. An open block
//!   among them that was unknown opens onto space nobody had seen (a cavern): all the open space
//!   joined to it, and the blocks around that space, become known at once (`look_around`).
//!
//! So every known open cell has its 26 neighbours known: a dwarf, who only walks known open
//! cells, never stands next to the unknown, and every block he can work on is known. And from
//! an order's first swing on, the blocks around it are known too: the block under a ramp, for
//! one, which may be unknown when it is ordered (the order is then checked again, `Sim`).
//!
//! A world generated without caverns (the game's default, `worldgen::generate`) hides no open
//! space: its colony knows all of it from the start (`Known::all`), and the rule above never
//! finds anything.

use serde::{Deserialize, Serialize};

use crate::world::{BlockKind, Pos, World, grid_index, grid_volume};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    size: Pos,
    /// Bit `i % 64` of word `i / 64` for the block at index `i`, in `World`'s storage order.
    bits: Vec<u64>,
}

impl Known {
    /// Nothing known.
    pub fn new(size: Pos) -> Self {
        Self {
            size,
            bits: vec![0; grid_volume(size).div_ceil(64)],
        }
    }

    /// Everything known: what a colony knows on arrival in a world that hides no open space (a
    /// world generated without caverns, `worldgen::generate`).
    pub fn all(size: Pos) -> Self {
        let volume = grid_volume(size);
        let mut bits = vec![u64::MAX; volume / 64];
        if !volume.is_multiple_of(64) {
            bits.push((1 << (volume % 64)) - 1);
        }
        Self { size, bits }
    }

    /// What a colony knows on arrival: the open space joined to the sky or to one of `cells`
    /// (the dwarves'), and the blocks around it.
    pub fn at_start(world: &World, cells: &[Pos]) -> Self {
        let s = world.size();
        let mut known = Self::new(s);
        let sky = (0..s.z).flat_map(|z| (0..s.x).map(move |x| Pos::new(x, s.y - 1, z)));
        let mut newly = Vec::new();
        for p in sky.chain(cells.iter().copied()) {
            known.look_around(world, p, &mut newly);
            newly.clear();
        }
        known
    }

    /// What is known of the same world on `levels` more levels of rock: these too when it is known whole, else nothing of them.
    pub(crate) fn deepened(&self, levels: i32) -> Self {
        let size = self.size.offset(0, levels, 0);
        if self.is_complete() {
            return Self::all(size);
        }
        let mut deeper = Self::new(size);
        let under = grid_volume(Pos::new(size.x, levels, size.z));
        for i in (0..grid_volume(self.size)).filter(|i| self.bits[i / 64] >> (i % 64) & 1 == 1) {
            deeper.bits[(under + i) / 64] |= 1 << ((under + i) % 64);
        }
        deeper
    }

    /// Made for a world of this size (checked on load).
    pub fn fits(&self, world: &World) -> bool {
        self.size == world.size() && self.bits.len() == grid_volume(self.size).div_ceil(64)
    }

    /// False outside the world.
    pub fn contains(&self, p: Pos) -> bool {
        self.index(p)
            .is_some_and(|i| self.bits[i / 64] & (1 << (i % 64)) != 0)
    }

    /// Number of known blocks.
    pub fn count(&self) -> usize {
        self.bits.iter().map(|w| w.count_ones() as usize).sum()
    }

    /// Every block of the world known: nothing is hidden.
    pub fn is_complete(&self) -> bool {
        self.count() == grid_volume(self.size)
    }

    /// Marks `p` known; true if it was not (false outside the world).
    pub fn insert(&mut self, p: Pos) -> bool {
        let Some(i) = self.index(p) else {
            return false;
        };
        let (word, bit) = (&mut self.bits[i / 64], 1 << (i % 64));
        let new = *word & bit == 0;
        *word |= bit;
        new
    }

    /// Makes `p` and the 26 blocks around it known, adding those that were not to `newly`. Each
    /// open block among them that was unknown opens onto unseen space: it, the open blocks joined
    /// to it and the blocks around them become known too. Returns one `(first block, open
    /// blocks)` per such space, in a fixed order.
    pub fn look_around(&mut self, world: &World, p: Pos, newly: &mut Vec<Pos>) -> Vec<(Pos, u32)> {
        let mut found = Vec::new();
        for q in around(p) {
            if self.insert(q) {
                newly.push(q);
                if !world.is_full(q) {
                    found.push((q, self.spread(world, q, newly)));
                }
            }
        }
        found
    }

    /// From the open block `start`, just made known: every open block joined to it (through
    /// their 26 neighbours) and the blocks around them. Returns the open blocks, `start` included.
    fn spread(&mut self, world: &World, start: Pos, newly: &mut Vec<Pos>) -> u32 {
        let mut stack = vec![start];
        let mut open = 0;
        while let Some(c) = stack.pop() {
            open += 1;
            for q in around(c) {
                if self.insert(q) {
                    newly.push(q);
                    if !world.is_full(q) {
                        stack.push(q);
                    }
                }
            }
        }
        open
    }

    /// `world` as the colony knows it: every unknown block a rock cube, whatever it is.
    pub fn masked(&self, world: &World) -> World {
        let mut seen = world.clone();
        let s = self.size;
        for y in 0..s.y {
            for z in 0..s.z {
                for x in 0..s.x {
                    let p = Pos::new(x, y, z);
                    if !self.contains(p) {
                        seen.set(p, BlockKind::Rock);
                    }
                }
            }
        }
        seen
    }

    fn index(&self, p: Pos) -> Option<usize> {
        p.is_within(self.size).then(|| grid_index(self.size, p))
    }
}

/// `p` and its 26 neighbours, in a fixed order.
fn around(p: Pos) -> impl Iterator<Item = Pos> {
    (-1..=1).flat_map(move |dy| {
        (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| p.offset(dx, dy, dz)))
    })
}
