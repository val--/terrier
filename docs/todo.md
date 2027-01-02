# What is left

As of 2 January 2027. What is done is taken off; the ideas further away are in the [README](../README.md#ideas--to-come) and, longer, in [`PISTES.md`](../PISTES.md) (in French). What waits for the owner is in
[`decisions.md`](decisions.md#waiting-for-the-owner).

## Next

Work through these in order. Keep the same seed, orders and recorded states for each refactor.
For each speed change, alternate the old and new versions at least twice each on the same machine ([performance.md](performance.md)).
If a suspected cost is small, record the result and move on. The margin aimed at and the machines are in [Speed](#speed).

1. **More sounds**: wind and birds by day, crickets at night. The pickaxe, the trees and the footsteps are there ([Sounds](interface.md#sounds)), to be judged by ear in play. Made here, or downloaded once the owner agrees.
2. **Simplify interruptions and needs**, just before the first new activity (berries, sleep at night), which will show what it has to allow.
   Give each activity one place to say when it can stop, what progress it keeps and what it releases.
   Check eating, sleeping and resuming work, including a save and reload.

Put off, as the measurements do not point there:

- **The cost of drawing dwarves**: profiled and cut by a tenth on 2 January 2027; what is left is in small pieces. To take up again if a slower machine or more dwarves ask for it.
- **Assigning tasks** (`assign_among`): with 50 dwarves and 200 orders at 192, a whole tick takes 0.3 ms on average, 7 at worst (release, one run, 2 January 2027).
  With 3,400 orders the mean stays at 1 ms; only the tick after such an order is long, 15 ms at 192 with 50 dwarves, 6 with 10.
  If it is taken up: count the pairs formed, sorted and tried; the same dwarves must take the same orders, ties included.
- **Searches for supplies**, not measured apart: a few stacks against many scattered ones, several hungry dwarves for the last ration. Say what makes each cache out of date, and test it against a fresh calculation.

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

## Speed

The measurements are in [`performance.md`](performance.md). These observations support the [priorities above](#next).

Measured on the owner's desktop (Ryzen 9 5950X, RTX 4070), which is fast: a comfortable margin stands for slower machines. Proposed aim: in
`--bench-busy` at 192 with 10 dwarves, 95 frames in 100 under 8 ms, half of the 16.7 of 60 a second (8.2 on 2 January 2027).
A second machine may serve as the slow one: Linux, Core i7-2600K, RTX 2060 SUPER. Nothing was run there yet.

- **The dwarves**: with 30 at work, most of the 13.6 ms a frame are theirs, spread over their pieces, bones and scripts ([where it goes](performance.md#world-size)). Each piece worn is a draw in every pass; one bound to the same bones as the body costs no more bones. The eyebrows bind three fewer and have a skin of their own.
- **A block that goes**: 5 to 8 ms at 192, of which 1.1 for each chunk meshed again (one to several) and 1 for the cut's caps. What still grows with the whole level: the tall rooms (0.3) and the hills (0.4).
- A click on rock nobody reaches works out where the dwarves could walk with every order done: 5 ms at 192, 9 at 256. Finding a bed takes 2 to 3.5 ms.
- The lamps: each pixel goes through all of them (up to 40). A list by tile of the screen would spare it, but a lamp forgotten would draw a hard line. Measure first.

Never measured:

- many lamps (`--bench-play --dwarves=50`), a dwarf's view open (`--bench-play --eye --down=8`), the morning mist (`--bench-play --hour=7`);
- what the game draws from a battery.

Put aside for now by the owner (2 January 2027): the game on his laptop (Intel graphics), not measured since the shadows are 4096 pixels wide.

A bench opens no save of the player. The plain game does: to measure it apart on Linux, `XDG_DATA_HOME=$(mktemp -d) godot --path godot --print-fps`.

## The checks

- The golden set shows neither the smoothed walls, nor the chips of a dig, nor the food, nor the sign of stairs.
- No check tells that the side view, or the grass flattened under orders, is drawn again after a change.
- The whole run of pictures, without `--…-only`, takes over ten minutes on Windows: run its scenarios apart.
