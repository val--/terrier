# What is left

As of 2 January 2027. What is done is taken off; the ideas further away are in the [README](../README.md#ideas--to-come) and, longer, in [`PISTES.md`](../PISTES.md) (in French). What waits for the owner is in
[`decisions.md`](decisions.md#waiting-for-the-owner).

## Next

Work through these in order. Keep the same seed, orders and recorded states for each refactor.
For each speed change, alternate the old and new versions at least twice each on the same machine ([performance.md](performance.md)).
If a suspected cost is small, record the result and move on. The margin aimed at and the machines are in [Speed](#speed).

1. **Fill the gaps in the measurements.** `crates/sim/tests/timing.rs` already has 50 dwarves at 192 and 256 (`world_size_timing`), large
   orders (`large_order_timing`) and the preview of a room (`crowd_timing_128_world`), the last two at 128 only. Missing: both at 192 and 256,
   the cancelling of a large order, and several thousand orders, reachable and waiting. Some 50 dwarves is the scale aimed at.
2. **Mend the hungry miner.** After a look that found no food he looks every 20 ticks and swings every 6: on one block the two may never
   meet. The starving are mended already (`looks_for_food`, `needs.rs`). A test that fails first, then the fix alone.
3. **Work out less often where the dwarves can walk.** The flood of the whole world (`Sim::reaches`) takes some 3 ms at 192 and 6 at 256,
   and an order to dig costs about one. See whether the click and the preview of a room can use the regions kept (`kept_reaches`);
   they may come in another order, so check that the answers are the same.
4. **Reduce the cost of drawing dwarves**, the largest part of a busy frame. Profile scripts, bones and draw calls with 30 and 50 at work
   before choosing what to change. Check the same scenes and golden pictures before and after. Leave motion and stutter for judgement in play.
5. **A few plain sounds**: the pickaxe, a tree falling, footsteps; then wind and birds by day, crickets at night. The game has none. Made here, or downloaded once the owner agrees.
6. **Simplify interruptions and needs**, just before the first new activity (berries, sleep at night), which will show what it has to allow.
   Give each activity one place to say when it can stop, what progress it keeps and what it releases.
   Check eating, sleeping and resuming work, including a save and reload.

Only if the measurements of step 1 point there:

- **Assigning tasks** (`assign_among`): with 50 dwarves and 200 orders at 192, a whole tick takes 0.3 ms on average, 7 at worst (release, one run, 2 January 2027).
  Count the pairs formed, sorted and tried; the same dwarves must take the same orders, ties included.
- **Searches for supplies**: a few stacks against many scattered ones, several hungry dwarves for the last ration. Say what makes each cache out of date, and test it against a fresh calculation.

## Features after that

1. **Berries to pick** on the bushes, without an order, growing again, counted with the supplies. Nothing makes food today: a long game runs out. Proposed, neither accepted nor refused: ask first.
2. Then, on his word: dwarves who sleep at night, a game that opens on the dwarves at work, the other outfits' boots and trousers.

## Faults known

None keeps the game from being played.

- In a dwarf's own view, logs and rations above the level shown are missing (stones are not).
- In a very narrow staircase two dwarves side by side touch, by 30 to 40 cm.
- A hand at his face, on the side of what he watches, holds a dwarf's head back for a few seconds.
- The pieces of a dwarf's hatched silhouette behind a wall change order from one run to the next. Too close in shade to be seen; it disturbs the comparison of pictures.
- Short slides of the feet on turns.
- A dwarf's looks and face are kept by his place in the list (`dwarf_looks.gd` `change`, `portraits.gd` `_faces`): the day a dwarf can leave, those after him would take his neighbour's clothes.
- After a refused `--world` or `--dwarves`, two script errors are printed on leaving.
- `finish_neck.py` would paint the throat over its first painting if `male_v3` were built again.
- The legacy dwarf of the character creator takes its mask from `godot/probes/` (`dwarf_regions.png`): do not delete that folder whole.

Seen in the code, not measured in play:

- A very hungry dwarf, not yet at the end of his strength, may take too long to see food while he digs.

## Speed

The measurements are in [`performance.md`](performance.md). These observations support the [priorities above](#next).

Measured on the owner's desktop (Ryzen 9 5950X, RTX 4070), which is fast: a comfortable margin stands for slower machines. Proposed aim: in
`--bench-busy` at 192 with 10 dwarves, 95 frames in 100 under 8 ms, half of the 16.7 of 60 a second (11 on 2 January 2027).
A second machine may serve as the slow one: Linux, Core i7-2600K, RTX 2060 SUPER. Nothing was run there yet.

- **The dwarves**: with 30 at work, some 10 of the 13.5 ms a frame are theirs, spread over their pieces, bones and scripts. In the scripts: `_rest` and `_place_marker` (`dwarf_view.gd`), `_look_about` and `_tell` (`gestures.gd`), 0.2 to 0.3 ms each for the 30. Each piece worn is a draw in every pass.
- **A block that goes** in a wide world: the map's repaint and the cut's caps grow with the whole level.
- A plain click works out again where the dwarves can walk in the whole world; so does the preview of a room. Finding a bed takes 2 to 3.5 ms.
- The lamps: each pixel goes through all of them (up to 40). A list by tile of the screen would spare it, but a lamp forgotten would draw a hard line. Measure first.

Never measured:

- many lamps (`--bench-play --dwarves=50`), a dwarf's view open (`--bench-play --eye --down=8`), the morning mist (`--bench-play --hour=7`);
- a game with several thousand orders;
- what the game draws from a battery.

Put aside for now by the owner (2 January 2027): the game on his laptop (Intel graphics), not measured since the shadows are 4096 pixels wide.

A bench opens no save of the player. The plain game does: to measure it apart on Linux, `XDG_DATA_HOME=$(mktemp -d) godot --path godot --print-fps`.

## The checks

- The golden set shows neither the smoothed walls, nor the chips of a dig, nor the food, nor the sign of stairs.
- No check tells that the side view, or the grass flattened under orders, is drawn again after a change.
- The whole run of pictures, without `--…-only`, takes over ten minutes on Windows: run its scenarios apart.
