//! Parts of the state that others are derived from and kept (`Kept`): each change to one gives it a new stamp, so what
//! was derived from it holds as long as its stamp is the same.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A value and its stamp. Two with the same stamp are the same: a stamp is given once in the whole process, and a copy
/// keeps its own until it changes. Any `&mut` to the value counts as a change. Saved and compared as the value alone.
#[derive(Clone, Debug)]
pub(super) struct Kept<T> {
    value: T,
    stamp: u64,
}

fn new_stamp() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed)
}

impl<T> Kept<T> {
    pub(super) fn new(value: T) -> Self {
        Self {
            value,
            stamp: new_stamp(),
        }
    }

    pub(super) fn stamp(&self) -> u64 {
        self.stamp
    }
}

impl<T> Deref for Kept<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Kept<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.stamp = new_stamp();
        &mut self.value
    }
}

impl<T: PartialEq> PartialEq for Kept<T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<T: Serialize> Serialize for Kept<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.value.serialize(to)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Kept<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        T::deserialize(from).map(Self::new)
    }
}
