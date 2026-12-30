//! Where the ways out of a room laid out come out: the first cell one walks on already past each of them.

use std::collections::{BTreeSet, VecDeque};

use super::rooms::{RoomAccess, RoomPlan, in_box};
use super::trap::do_orders;
use super::{OrderKind, Sim};
use crate::path::{ladder_mouth, moves};
use crate::world::{BlockKind, Dir, Pos, World};

/// Which way out of a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutletOf {
    /// Its access, or the way in that goes on from it.
    Access,
    /// The way in dug with it, apart from its access.
    WayIn,
    /// So many in `RoomPlan::more`.
    More(usize),
}

/// What is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Under the sky, on this ground.
    Outside(BlockKind),
    Room,
    Gallery,
    /// It stops in the ground.
    Nowhere,
}

/// Where a way out comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outlet {
    pub of: OutletOf,
    /// Where one sets foot past it, or its last block when it leads nowhere.
    pub at: Pos,
    /// The way one walks there.
    pub towards: Option<Dir>,
    pub place: Place,
}

impl Sim {
    /// Where the ways out of `plan`, a room from `low` to `high`, come out. Its own access is left out when it only goes up inside.
    pub fn outlets(&self, low: Pos, high: Pos, plan: &RoomPlan) -> Vec<Outlet> {
        let mut after = self.world.clone();
        let orders: Vec<(Pos, OrderKind)> = plan.steps.iter().map(|s| (s.0, s.1)).collect();
        do_orders(&mut after, &orders, &mut Vec::new());
        let path = |access: &RoomAccess| {
            let mut path = access.blocks.clone();
            path.extend(&access.landings);
            path
        };
        let inner: Vec<Pos> = plan.access.iter().flat_map(&path).collect();
        let outlet = |of, path: &[Pos]| self.outlet(&after, (low, high), of, path, &inner);
        let mut found = Vec::new();
        let on = plan.stairs_go_on();
        if let Some(access) = plan.access.as_ref().filter(|_| !on) {
            let own = outlet(OutletOf::Access, &path(access));
            found.extend(own.filter(|o| o.place != Place::Nowhere));
        }
        if let Some(way) = &plan.way_in {
            let of = if on {
                OutletOf::Access
            } else {
                OutletOf::WayIn
            };
            // A ladder that goes on over its own is one with it.
            let out = outlet(of, &way.blocks);
            found.extend(out.filter(|o| !found.iter().any(|own: &Outlet| own.at == o.at)));
        }
        for (i, way) in plan.more.iter().enumerate() {
            found.extend(outlet(OutletOf::More(i), &path(way)));
        }
        found
    }

    /// From the last of `path` on, through what the orders open and not back by `inner`, to the first cell open already.
    fn outlet(
        &self,
        after: &World,
        (low, high): (Pos, Pos),
        of: OutletOf,
        path: &[Pos],
        inner: &[Pos],
    ) -> Option<Outlet> {
        let &last = path.last()?;
        let mut seen: BTreeSet<Pos> = path.iter().chain(inner).copied().collect();
        // A spiral's landing: the way its last tread leads.
        let before = (path.iter().rev()).find(|p| (p.x, p.z) != (last.x, last.z));
        let mut next = VecDeque::from([(last, before.and_then(|&p| side(p, last)))]);
        while let Some((p, towards)) = next.pop_front() {
            // Its last step or rung may be there already: it is past it.
            let on_it =
                after.is_ladder(p) || (p == last && (after.is_step(p) || after.wind(p).is_some()));
            if !on_it && self.known.contains(p) && self.world.is_standable(p) {
                // Off the ladder, on the side one climbs down from.
                let mouth = ladder_mouth(after, p).filter(|m| self.world.is_standable(*m));
                let at = mouth.unwrap_or(p);
                let towards = if at == p { towards } else { side(p, at) };
                return Some(Outlet {
                    of,
                    at,
                    towards,
                    place: self.place(at),
                });
            }
            // Off the top of stairs, straight on rather than aside.
            let mut on: Vec<Pos> = moves(after, p).map(|m| m.0).collect();
            on.sort_by_key(|&q| after.ramp(p).is_none_or(|rise| side(p, q) != Some(rise)));
            for q in on {
                if !in_box(q, low, high) && seen.insert(q) {
                    next.push_back((q, side(p, q).or(towards)));
                }
            }
        }
        Some(Outlet {
            of,
            at: last,
            towards: None,
            place: Place::Nowhere,
        })
    }

    /// What the cell `p` is part of, as far as the colony knows: nowhere when one cannot stand there.
    pub fn place(&self, p: Pos) -> Place {
        if !self.known.contains(p) || !self.world.is_standable(p) {
            Place::Nowhere
        } else if !self.world.is_roofed(p) {
            let under = if self.world.is_air(p) { p.down() } else { p };
            Place::Outside(self.world.block(under).kind())
        } else if self.room_at(p).is_some() {
            Place::Room
        } else {
            Place::Gallery
        }
    }
}

/// The way from `p` to the cell `q` beside it.
fn side(p: Pos, q: Pos) -> Option<Dir> {
    Dir::ALL
        .into_iter()
        .find(|d| d.step(p, 0) == Pos::new(q.x, p.y, q.z))
}
