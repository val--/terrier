# What is left

As of 2 January 2027. What is done is taken off; the ideas further away are in the [README](../README.md#ideas--to-come) and, longer, in [`PISTES.md`](../PISTES.md) (in French). What waits for the owner is in
[`decisions.md`](decisions.md#waiting-for-the-owner).

## Next

1. **A few plain sounds**: the pickaxe, a tree falling, footsteps; then wind and birds by day, crickets at night. The game has none. Made here, or downloaded once the owner agrees.
2. **Berries to pick** on the bushes, without an order, growing again, counted with the supplies. Nothing makes food today: a long game runs out. Proposed, neither accepted nor refused: ask first.
3. Then, on his word: dwarves who sleep at night, a game that opens on the dwarves at work, the other outfits' boots and trousers.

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

Where the time goes is in [`performance.md`](performance.md). What is left, by what it may give:

- **The dwarves**: with 30 at work, some 10 of the 13.5 ms a frame are theirs, spread over their pieces, bones and scripts. In the scripts: `_rest` and `_place_marker` (`dwarf_view.gd`), `_look_about` and `_tell` (`gestures.gd`), 0.2 to 0.3 ms each for the 30. Each piece worn is a draw in every pass.
- **A block that goes** in a wide world: the map's repaint and the cut's caps grow with the whole level.
- A plain click works out again where the dwarves can walk in the whole world; so does the preview of a room. Finding a bed takes 2 to 3.5 ms.
- The lamps: each pixel goes through all of them (up to 40). A list by tile of the screen would spare it, but a lamp forgotten would draw a hard line. Measure first.

Never measured:

- the game as played on the owner's laptop (Intel graphics) since the shadows are 4096 pixels wide: `godot --path godot --print-fps`, then F3;
- there too: many lamps (`--bench-play --dwarves=50`), a dwarf's view open (`--bench-play --eye --down=8`), the morning mist (`--bench-play --hour=7`);
- a game with several thousand orders;
- what the game draws from a battery.

A bench opens no save of the player. The plain game does: to measure it apart on Linux, `XDG_DATA_HOME=$(mktemp -d) godot --path godot --print-fps`.

## The checks

- The golden set shows neither the smoothed walls, nor the chips of a dig, nor the food, nor the sign of stairs.
- No check tells that the side view, or the grass flattened under orders, is drawn again after a change.
- The whole run of pictures, without `--…-only`, takes over ten minutes on Windows: run its scenarios apart.
