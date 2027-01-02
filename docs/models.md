# Rocks, logs, food and the feel of a dig

## Rock models

`tools/blender/build_rocks.py` makes the game's rocks from three Tripo downloads
(`assets/props/rock/`; prompts, task ids and costs in its `manifest.json`):

- `godot/models/boulder_a.glb` (squat, 54 triangles) and `boulder_b.glb` (a leaning rock with small
  ones at its foot, 150): the boulders on the ground. Look, turn and size (85 to 100 %) come from
  the boulder's cell (`Props.boulder`), so a boulder never changes between two games.
- `godot/models/stones.glb`: the stones dug rock leaves, four shapes of 26 triangles
  (`Props.item_shapes`, one multimesh each in `ground_items.gd` `_item_views`), also what a dwarf carries. The chips that fly
  off a dug block take the first one's shape, in the block's colour (`Props.chip`).

The script melts the downloads' small facets into a few large flat ones, in three greys held as
vertex colours (no texture), and keeps each rock inside its cell whatever way it is turned.

```sh
blender -b --factory-startup -P tools/blender/build_rocks.py -- --render out/rocks.png  # the render is optional
godot --headless --path godot --import   # needed once after a model changes, or after a pull that brings one
```

## Log and food models

`tools/blender/build_goods.py` makes the logs a felled tree leaves (`godot/models/logs.glb`, three
shapes of 160 triangles) from a Tripo download (`assets/props/log/`, with its `manifest.json`), rebuilt
as a few rings of ten points at the download's radii: bark in three browns, pale sawn ends.

It models the food itself, without Tripo. The rations of a cell lie in one open crate, which holds a
loaf for each, and apples: `godot/models/crates.glb`, `crate_1` (nearly empty) to `crate_5` (full), so
a stock is seen going down as the dwarves eat (`ground_items.gd` `_refresh_items`). A dwarf carries a loaf
(`godot/models/loaf.glb`), brown with three pale cuts: yellow and plain, they were gold nuggets. A small sack per ration, tried first, was noise at the game's zoom.

All in flat facets, their colours held as vertex colours like the stones' (an error in the log says so
when a model has none).

```sh
blender -b --factory-startup -P tools/blender/build_goods.py -- --render out/goods.png  # the render is optional
```

## Dig feel

`godot/dig_feel.gd` makes each pickaxe hit and each broken block read, from the dwarf view's
`impact` signal (one per sim `DigHit`). It is view-only: the sim, its fixed tick and its
determinism are untouched. Every value (durations, amplitudes, counts) is a constant at the top
of that file.

- Hit-stop: the swing, the debris and the block's flash hold still for 55 ms on a hit, 80 ms on a
  break. It is not `Engine.time_scale`: the sim keeps ticking on real frame time, the dig clip is
  held behind the hit timer (`dwarf_view.gd` `clip_lag`) and then plays 35 % faster until it is
  back on it, well before the next hit.
- Camera shake, only for a dig in view (on the shown level; in the whole world, not underground): `Camera3D.h_offset` / `v_offset` only (the rig never moves, so nothing drifts),
  2 px on a hit and 5 px on a break at 720 px tall whatever the zoom, back to exactly zero in
  0.16 / 0.3 s of real time (it settles through a pause), and only when the struck face is on
  screen. F4 cycles full, half, off
  (`SHAKE_STEPS`; set its first entry to 0.0 to start with no shake).
- Debris: 6 chips on a hit, 16 plus 8 dust puffs on a break, in the block's side and top colours,
  thrown from the struck face, falling, bouncing once on the dwarf's floor, shrinking away in under
  0.8 s. With the level cut, those of a dig above it do not show, but for the grit that falls from it (below). Break chips are 1.3 times bigger. Zoomed out, chips and puffs grow together so the
  smallest stays at least 5 px (chips) or 12 px (puffs) of a 720 px view (`CHIP_MIN_PX`,
  `DUST_MIN_PX`). One `MultiMeshInstance3D` each for chips and dust (no shadows), so at most two
  draw calls and about 800 triangles for 64 chips and 16 puffs, the pool caps.
- Dwarf: squash at impact (9 %, 13 % on a break) with a springy rebound, and a 4 % stretch while
  the pick is cocked, on a `Body` pivot at the feet over the clip (the clip and rig are unchanged).
- Struck block: it crumbles, in the 3D view and before the dwarf's own eyes. A box round it (`dig_block.gdshader`, unshaded, alpha) finds by a short ray
  the bites taken out of it, more and bigger with each hit (`damage`), the first where the pickaxe lands, going into the block as a whole (`SINKS`), and paints the broken rock at their back, darker than the wall and darker the deeper (`BROKEN`, `DEEPEST`: paler, they read as stones stuck on it), along flat facets, with cracks
  round them: the ground's mesh is not touched, so a block costs one small draw while it is dug. A flash and a slight bulge on each hit; gone at the
  break. A ramp has cracks alone, on a wedge.
- Pieces as big as the bites come off with the chips, 4 a hit and 7 on the break (`CHUNKS_HIT`).
- Struck over him: grit and a veil of dust come down from the block's foot (`_spawn_grit`), or from the level cut when that hides the block, so that one sees
  what he is at.
- 2D map: the cell flashes on a hit, stronger and growing on a break (one `ColorRect`).

The struck face is the side facing the dwarf's cell, or the top for a block at its floor level;
on a ramp it is the slope when the dwarf is on its low side (or above it), else the side facing
him, and the crack overlay, flash and ghost are a wedge over the ramp, the chips and dust thrown
from the slope (`crates/gd/src/hit.rs`, tested; the bridge adds `face`, `kind`, `color` and `top_color` to each
`dig_hit`). The swing lands at knee height, or over his head for a block above (`gestures.gd` `strikes_over`): the
effects are placed on the real target's face, not on the pickaxe.
