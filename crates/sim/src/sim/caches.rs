//! What the sim keeps between ticks and no save holds: it is worked out anew when it is missing, and two sims that differ by it alone are equal.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use super::OrderId;
use super::tasks::OrderKind;
use crate::path::{PathSearch, Reach};
use crate::world::{Pos, World};

/// A cached `Sim::reaches()`: derived state, so two sims that differ only in it are equal.
#[derive(Clone, Debug, Default)]
pub(super) struct ReachCache(pub(super) Option<Vec<Reach>>);

impl PartialEq for ReachCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The free orders of rooms refused by the trap rule, which are offered again (`Sim::tried_again`), and the other dwarves'
/// orders they were refused with: refused still as long as these, the world and the regions are the same. Each with whether it was
/// when nobody digs (`Sim::plan`, `stuck`). Derived state.
#[derive(Clone, Debug, Default)]
pub(super) struct Trapping {
    pub(super) others: Vec<(Pos, OrderKind)>,
    pub(super) orders: Vec<((Pos, OrderKind), bool)>,
    /// Where dwarves stand in rooms ordered: there they keep others from cutting ground off (`Sim::cuts_off_leftovers`).
    pub(super) in_rooms: Vec<Pos>,
}

impl PartialEq for Trapping {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The set of `Sim::leaving_blocks`, with what it was built from: the stamps of the tasks and the world, and the orders
/// being dug, by dwarf. Derived state.
#[derive(Clone, Debug, Default)]
pub(super) struct LeavingCache(pub(super) RefCell<Option<(LeavingKey, Arc<BTreeSet<Pos>>)>>);

type LeavingKey = (u64, u64, Vec<OrderId>);

impl PartialEq for LeavingCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A copy of the world to do orders on and undo them, and the arrays of a path search: new ones cost the size of the
/// world, for each dwarf who looks for a task. The copy is the world as long as it has its stamp; a change to the world
/// is made to both (`Sim::change_world`), and one made otherwise, or while the copy is out, only costs a new copy.
/// Derived state.
#[derive(Debug, Default)]
pub(super) struct KeptScratch {
    pub(super) world: Option<(u64, World)>,
    pub(super) path: PathSearch,
}

/// Empty: made again when needed.
impl Clone for KeptScratch {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for KeptScratch {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A kept `PathSearch`: scratch space, so two sims that differ only in it are equal.
#[derive(Debug, Default)]
pub(super) struct PathCache(pub(super) PathSearch);

/// Empty: a search reads nothing the ones before it left, and sizes the arrays when they do not fit.
impl Clone for PathCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for PathCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
