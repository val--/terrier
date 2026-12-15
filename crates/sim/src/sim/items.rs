//! Items: what digging leaves on the ground. Every rock block a dwarf finishes with the pickaxe
//! (dug out, or carved into a ramp) leaves one stone on the cell he dug it from, the cell he
//! stands on (`Sim::change_block`): a cell he walked to, so one a dwarf can walk to again. Dirt
//! and grass leave nothing.
//!
//! Loose items lie in cells (any number, of any kind, on one cell) and block nothing: not a walk,
//! not a dig, not a free-time choice. A cell holds items when it is ground: open air on a cube,
//! or a ramp (`holds_items`). When the ground under items goes (the block under their cell dug
//! out, or carved into a ramp), they fall straight down to the first cell that holds them
//! (`rest_cell`): never lost, never doubled, never inside a block or floating. They only ever lie
//! in cells the colony knows: they appear at a dwarf's feet, and fall through space the dig that
//! moved them has just revealed (a cavern under it is found whole, its floor included).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::Sim;
use crate::world::{BlockKind, Pos, World};

/// Something a dwarf can pick up. Stone only for now; wood comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ItemKind {
    Stone,
}

impl ItemKind {
    pub const ALL: [ItemKind; 1] = [ItemKind::Stone];

    /// What finishing a block of `kind` with the pickaxe leaves: a stone for rock, nothing for
    /// dirt or grass.
    pub fn from_dug(kind: BlockKind) -> Option<ItemKind> {
        match kind {
            BlockKind::Rock => Some(ItemKind::Stone),
            BlockKind::Air | BlockKind::Grass | BlockKind::Dirt => None,
        }
    }

    /// Its name in the HUD's words: "stone".
    pub fn name(self) -> &'static str {
        match self {
            ItemKind::Stone => "stone",
        }
    }
}

/// The colony's items. Saved last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Items {
    /// Loose items: how many of each kind lie in each cell, never zero.
    #[serde(with = "listed")]
    loose: BTreeMap<(Pos, ItemKind), u32>,
}

impl Items {
    /// One more `kind` lying loose in `cell`.
    pub(super) fn add_loose(&mut self, cell: Pos, kind: ItemKind) {
        *self.loose.entry((cell, kind)).or_insert(0) += 1;
    }

    /// The loose items of `cell`: kind and count.
    fn loose_at(&self, cell: Pos) -> impl Iterator<Item = (ItemKind, u32)> + '_ {
        (ItemKind::ALL.into_iter())
            .filter_map(move |kind| self.loose.get(&(cell, kind)).map(|&n| (kind, n)))
    }

    /// The items in `cell` fall to `rest_cell` if the cell no longer holds them (its ground was
    /// just dug or carved). The cell they land in, if they moved.
    pub(super) fn settle(&mut self, world: &World, cell: Pos) -> Option<Pos> {
        let here: Vec<(ItemKind, u32)> = self.loose_at(cell).collect();
        if here.is_empty() || holds_items(world, cell) {
            return None;
        }
        let landing = rest_cell(world, cell);
        for (kind, n) in here {
            self.loose.remove(&(cell, kind));
            *self.loose.entry((landing, kind)).or_insert(0) += n;
        }
        Some(landing)
    }
}

/// True when items can lie in `p`: open air on a cube (a floor), or a ramp (on its slope).
pub fn holds_items(world: &World, p: Pos) -> bool {
    world.in_bounds(p) && (world.ramp(p).is_some() || world.is_floor(p))
}

/// Where items in `p` come to rest: `p` if it holds them, else the first cell below it that
/// does. Panics when nothing below holds them (open down through the bottom of the world, which
/// generated worlds never are: their bottom layer is bedrock, never dug).
pub fn rest_cell(world: &World, mut p: Pos) -> Pos {
    while !holds_items(world, p) {
        assert!(p.y > 0, "items fell out of the world at {p:?}");
        p = p.down();
    }
    p
}

impl Sim {
    /// Every loose item: its cell, kind and how many lie there, in cell order.
    pub fn loose_items(&self) -> impl Iterator<Item = (Pos, ItemKind, u32)> + '_ {
        (self.items.loose.iter()).map(|(&(cell, kind), &n)| (cell, kind, n))
    }
}

/// What `load_json` checks of the items: loose ones lie, a positive count, in known cells that
/// hold items.
pub(super) fn check_save(sim: &Sim) -> Result<(), &'static str> {
    let holds = |cell: Pos| holds_items(&sim.world, cell) && sim.known.contains(cell);
    if !(sim.items.loose.iter()).all(|(&(cell, _), &n)| n > 0 && holds(cell)) {
        return Err("loose items counted zero, or in a cell that is not known ground");
    }
    Ok(())
}

/// A map saved as a list of `[key, value]` pairs: JSON keys are strings.
mod listed {
    use std::collections::BTreeMap;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<K: Serialize, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }

    pub fn deserialize<'de, K, V, D>(d: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let list = Vec::<(K, V)>::deserialize(d)?;
        let len = list.len();
        let map: BTreeMap<K, V> = list.into_iter().collect();
        if map.len() != len {
            return Err(D::Error::custom("a key listed twice"));
        }
        Ok(map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Dir;

    /// 6 x 6 x 6: bedrock, rock at y = 1 and 2 under x < 3, a ramp at (3, 1, 1) rising east.
    fn world() -> World {
        let mut w = World::new(Pos::new(6, 6, 6));
        for z in 0..6 {
            for x in 0..6 {
                w.set(Pos::new(x, 0, z), BlockKind::Rock);
                if x < 3 {
                    w.set(Pos::new(x, 1, z), BlockKind::Rock);
                    w.set(Pos::new(x, 2, z), BlockKind::Rock);
                }
            }
        }
        w.set_ramp(Pos::new(3, 1, 1), BlockKind::Rock, Dir::MinusX);
        w
    }

    #[test]
    fn items_lie_on_floors_and_ramps_only() {
        let w = world();
        assert!(holds_items(&w, Pos::new(1, 3, 1)), "on the rock");
        assert!(holds_items(&w, Pos::new(4, 1, 1)), "on the bedrock");
        assert!(holds_items(&w, Pos::new(3, 1, 1)), "on a ramp");
        assert!(!holds_items(&w, Pos::new(1, 2, 1)), "inside a block");
        assert!(!holds_items(&w, Pos::new(4, 2, 1)), "in the air");
        assert!(!holds_items(&w, Pos::new(3, 2, 1)), "over a ramp");
        assert!(!holds_items(&w, Pos::new(1, 6, 1)), "outside the world");
    }

    #[test]
    fn items_rest_on_the_first_ground_below() {
        let w = world();
        assert_eq!(rest_cell(&w, Pos::new(1, 3, 1)), Pos::new(1, 3, 1));
        assert_eq!(rest_cell(&w, Pos::new(4, 4, 1)), Pos::new(4, 1, 1));
        assert_eq!(
            rest_cell(&w, Pos::new(3, 3, 1)),
            Pos::new(3, 1, 1),
            "the ramp"
        );
    }

    #[test]
    #[should_panic(expected = "fell out of the world")]
    fn items_never_fall_out_of_the_world_unnoticed() {
        rest_cell(&World::new(Pos::new(2, 2, 2)), Pos::new(0, 1, 0));
    }

    #[test]
    fn items_whose_ground_goes_fall_together_and_none_is_lost() {
        let mut w = world();
        let mut items = Items::default();
        let on = Pos::new(1, 3, 1);
        items.add_loose(on, ItemKind::Stone);
        items.add_loose(on, ItemKind::Stone);
        assert_eq!(items.settle(&w, on), None, "still on its ground");
        // Carved into a ramp: they slide into the ramp's cell.
        w.set_ramp(Pos::new(1, 2, 1), BlockKind::Rock, Dir::PlusX);
        assert_eq!(items.settle(&w, on), Some(Pos::new(1, 2, 1)));
        // The ramp dug out: its cell is a floor now, they stay.
        w.set(Pos::new(1, 2, 1), BlockKind::Air);
        assert_eq!(items.settle(&w, Pos::new(1, 2, 1)), None);
        // Its floor dug out: one level down.
        w.set(Pos::new(1, 1, 1), BlockKind::Air);
        assert_eq!(items.settle(&w, Pos::new(1, 2, 1)), Some(Pos::new(1, 1, 1)));
        let all: Vec<_> = items.loose.iter().map(|(&k, &n)| (k, n)).collect();
        assert_eq!(all, vec![((Pos::new(1, 1, 1), ItemKind::Stone), 2)]);
    }

    #[test]
    fn only_rock_leaves_a_stone() {
        assert_eq!(ItemKind::from_dug(BlockKind::Rock), Some(ItemKind::Stone));
        assert_eq!(ItemKind::from_dug(BlockKind::Dirt), None);
        assert_eq!(ItemKind::from_dug(BlockKind::Grass), None);
    }
}
