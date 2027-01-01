//! The caps of the level cut and its marks: drawn tile by tile, kept for the levels left (`TerrierView`).

use std::collections::BTreeSet;

use godot::classes::{Font, Material, MeshInstance3D};
use godot::prelude::*;
use terrier_sim::{Known, World};

use super::badge::Badge;
use super::{KeptCut, ShownCut, TerrierView, to_array_mesh};
use crate::mesher::CUT_HEIGHT;
use crate::tiles::TileStamps;
use crate::{mesher, slice};

/// How many levels left keep their caps: a few steps up and back down. One takes 1 to 1.6 MB on a
/// 128 world, so some 6 MB at most.
const KEPT_CUTS: usize = 4;

/// The stamp of a tile that shows no world there was (`KeptCut`): never one of `TileStamps`.
const NEVER: u64 = 0;

impl TerrierView {
    /// Before `wanted` shows another level, or none: keeps the caps of the level left, and puts back
    /// those kept of the one to show. True when there were some: their tiles where something changed
    /// since are told by their stamps, as those of a level that stays.
    pub(super) fn turn_cut(&mut self, stamps: &TileStamps, wanted: &Option<ShownCut>) -> bool {
        if self.cap_tiles.len() != stamps.stamps().len() {
            self.kept_cuts.clear(); // another world, or no cut yet
            return false;
        }
        let wanted = wanted.as_ref().map(|(level, _)| *level);
        if self.shown_cut.as_ref().map(|(level, _)| *level) == wanted {
            return false;
        }
        let kept = (self.kept_cuts.iter())
            .position(|kept| Some(kept.level) == wanted)
            .map(|i| self.kept_cuts.remove(i));
        if let Some((level, carves)) = &self.shown_cut {
            let mut tiles: Vec<_> = (self.cap_tiles.iter())
                .map(|(node, caps, stamp)| (node.get_mesh(), *caps, *stamp))
                .collect();
            for i in (carves.iter()).flat_map(|(p, _)| stamps.near(p.x, p.z)) {
                tiles[i].2 = NEVER; // they show the ramp previewed
            }
            if self.kept_cuts.len() == KEPT_CUTS {
                self.kept_cuts.remove(0);
            }
            self.kept_cuts.push(KeptCut {
                level: *level,
                hills: self.hills.clone(),
                tiles,
            });
        }
        let Some(kept) = kept else {
            return false;
        };
        self.hills = kept.hills;
        for (tile, (mesh, caps, stamp)) in self.cap_tiles.iter_mut().zip(kept.tiles) {
            tile.0.set_mesh(mesh.as_ref());
            tile.0.set_visible(true);
            (tile.1, tile.2) = (caps, stamp);
        }
        true
    }

    /// The tiles of the cut to build again for `wanted` (see `shown_cut`): those whose stamp moved
    /// since they were built and those around the carves shown or to show, or all of them for
    /// another level or world, but one whose caps were put back (`turned`, `turn_cut`); any, to hide
    /// them, when the cut goes. None when the cut shown is up to date.
    pub(super) fn stale_cut_tiles(
        &self,
        stamps: &TileStamps,
        wanted: &Option<ShownCut>,
        turned: bool,
    ) -> Vec<usize> {
        let all = || (0..stamps.stamps().len()).collect();
        let shown = match (wanted, &self.shown_cut) {
            (Some((level, _)), _) if turned => &(*level, Vec::new()),
            (Some(_), Some(shown)) => shown,
            (None, None) => return Vec::new(),
            _ => return all(),
        };
        let Some(w) = wanted else { return all() };
        if w.0 != shown.0 || self.cap_tiles.len() != stamps.stamps().len() {
            return all();
        }
        let mut stale: BTreeSet<usize> = (self.cap_tiles.iter().zip(stamps.stamps()))
            .enumerate()
            .filter(|(_, ((_, _, built), stamp))| built != *stamp)
            .map(|(i, _)| i)
            .collect();
        if w.1 != shown.1 {
            for &(p, _) in w.1.iter().chain(&shown.1) {
                stale.extend(stamps.near(p.x, p.z));
            }
        }
        stale.into_iter().collect()
    }

    /// Shows `cut` (see `shown_cut`) of `world`, building the caps of its `tiles` again (all of
    /// them when it changes level); returns the number of caps.
    pub(super) fn show_cut(
        &mut self,
        world: &World,
        known: &Known,
        stamps: &TileStamps,
        cut: Option<ShownCut>,
        tiles: &[usize],
    ) -> i64 {
        if cut.is_some() != self.shown_cut.is_some() {
            let (ground, wild) = (self.override_material(), self.wild_override());
            for node in self.chunk_nodes.values_mut() {
                node.set_material_override(ground.as_ref());
            }
            for node in self.tuft_nodes.values_mut() {
                node.set_material_override(wild.as_ref());
            }
        }
        self.shown_cut = cut.clone();
        if let Some(lids) = &mut self.lids {
            lids.set_visible(cut.is_some());
        }
        let Some((level, _)) = cut else {
            for (node, _, _) in &mut self.cap_tiles {
                node.set_visible(false);
            }
            self.show_depth_marks(&[]);
            self.show_ladder_marks(Vec::new());
            return 0;
        };
        let at = (level as f32).to_variant();
        self.cut_material.set_shader_parameter("level", &at);
        self.cap_material.set_shader_parameter("level", &at);
        let cut_y = level as f32 + CUT_HEIGHT;
        self.cut_material
            .set_shader_parameter("cut_y", &cut_y.to_variant());
        let count = stamps.stamps().len();
        while self.cap_tiles.len() < count {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name(&format!("level_caps_{}", self.cap_tiles.len()));
            self.base_mut().add_child(&node);
            self.cap_tiles.push((node, 0, 0));
        }
        for (mut node, _, _) in self.cap_tiles.drain(count..) {
            node.queue_free();
        }
        let material: Gd<Material> = self.cap_material.clone().upcast();
        let open = |x, z| slice::open_above(world, known, level, x, z);
        for &i in tiles {
            let area = stamps.area(i);
            let mut data = mesher::build_caps(world, level, area, &self.hills);
            // Every item is a quad; caps have alpha 1 or `TURF_ALPHA`, the contour 0.
            let caps = (data.indices.iter().step_by(6))
                .filter(|&&i| data.colors[i as usize][3] > 0.5)
                .count() as i64;
            data.append(mesher::build_fringes(world, level, area, &self.hills));
            data.append(mesher::build_ramp_walls(world, level, area));
            data.append(mesher::build_ladder_exits(world, level, area));
            data.append(mesher::build_open_above(world, level, area, open));
            let (node, built_caps, built) = &mut self.cap_tiles[i];
            node.set_mesh(to_array_mesh(&data, &material).as_ref());
            node.set_visible(true);
            (*built_caps, *built) = (caps, stamps.stamps()[i]);
        }
        self.show_depth_marks(&mesher::deep_openings(world, level));
        self.show_ladder_marks(mesher::ladder_marks(world, level));
        self.lift_badges(level);
        self.cap_tiles.iter().map(|&(_, caps, _)| caps).sum()
    }

    /// Puts a depth badge ("↓3": three levels down) on each hollow, just over the cut at `level`:
    /// white text on a dark backing, drawn over everything; hides the badges left over.
    fn show_depth_marks(&mut self, openings: &[mesher::DeepOpening]) {
        while self.depth_marks.len() < openings.len() {
            let badge = Badge::new(
                &self.badge_shader,
                &format!("depth_badge_{}", self.depth_marks.len()),
                Color::from_rgba(0.08, 0.1, 0.13, 0.88),
                Color::WHITE,
            );
            self.base_mut().add_child(&badge.node);
            self.depth_marks.push(badge);
        }
        for (i, badge) in self.depth_marks.iter_mut().enumerate() {
            let Some(o) = openings.get(i) else {
                badge.node.set_visible(false);
                continue;
            };
            let at = Vector3::new(o.x, 0.0, o.z); // its height: `lift_badges`
            badge.show(at, &format!("\u{2193}{}", o.depth));
        }
    }

    /// Puts its sign beside each ladder the cut at `level` shows, in the map's colours, drawn over
    /// everything (a crown too) as the depth badges are; hides the badges left over.
    fn show_ladder_marks(&mut self, marks: Vec<mesher::LadderMark>) {
        let color = |c: [u8; 3]| Color::from_rgba8(c[0], c[1], c[2], 255);
        while self.ladder_badges.len() < marks.len() {
            let mut badge = Badge::new(
                &self.badge_shader,
                &format!("ladder_badge_{}", self.ladder_badges.len()),
                color(slice::LADDER_BG),
                color(slice::LADDER_FG),
            );
            // The map's font, for the same signs.
            if let Ok(font) = try_load::<Font>("res://fonts/DejaVuSansMono.ttf") {
                badge.label.set_font(&font);
            }
            self.base_mut().add_child(&badge.node);
            self.ladder_badges.push(badge);
        }
        for (i, badge) in self.ladder_badges.iter_mut().enumerate() {
            let Some(m) = marks.get(i) else {
                badge.node.set_visible(false);
                continue;
            };
            let at = Vector3::new(m.x, 0.0, m.z); // its height: `lift_badges`
            badge.show(at, &m.sign.to_string());
        }
        self.ladder_marks = marks;
    }
}
