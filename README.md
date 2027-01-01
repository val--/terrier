# Terrier

A cute colony sim inspired by Dwarf Fortress, in 3D: a few dwarves dig, settle and grow a home under a meadow. The player lays rooms,
stairs and digs out; the dwarves share the work among themselves, eat, sleep, chat and wander. A prototype in active development, played with the mouse
in one 3D view. The interface is in English; the design notes ([`DESIGN.md`](DESIGN.md), [`PISTES.md`](PISTES.md)) are in French.

![Dwarves chatting and wandering on the meadow, by the stockpile](docs/screenshots/meadow.jpg)

| | |
|---|---|
| ![Twenty dwarves dig a room, what is left of it hatched](docs/screenshots/digging.jpg) Twenty dwarves on one room: what is left to dig is hatched | ![The planning view: the land opened over the colony](docs/screenshots/planning.jpg) Planning: the land opens over all that is dug |
| ![Night on the meadow, by the light of the headlamps](docs/screenshots/night.jpg) Night, by the light of the headlamps | ![The colony at work seen from near, a spiral stair in the room](docs/screenshots/crew.jpg) At the rock face, round a spiral stair |
| ![The looks of a dwarf, and what he sees](docs/screenshots/looks.jpg) A dwarf's looks, and the world through his eyes | |

## Where it stands (31 December 2026)

What can be played today:

- **Digging**: blocks one by one or dragged, straight down, ramps, trees to fell, holes to fill, walls and floors worked smooth, with torches on the
  walls. The rock crumbles hit by hit.
- **Rooms and stairs**: a room is drawn, stretched and moved with the mouse, before it is ordered or once it is dug; it is reached by a ladder, a
  flight of stairs or a spiral, and can have more ways out. Anything out of reach waits for its way in.
- **One view to understand it all**: the whole world, the level cut, and the planning view that opens the land over the colony. Signs, outlines and
  hatching say where work is going on and how far it is.
- **Dwarves**: three to start with (it runs with 50), each with his name, face and clothes. They pick their tasks by priority and distance and can say why,
  haul to the stockpile, keep out of each other's way on the stairs, get hungry and tired, rest and chat. Follow one, dress him, or look through his eyes.
- **Time**: day and night, a light for each hour, mist, clouds, falling leaves and fireflies; pause, 1x, 2x and 4x.
- **Supplies** always in sight: the food in days left, the logs and the stones.
- **Saving** by itself, every minute and on leaving.

What is missing most: food runs out and nothing makes more, stone has little use yet, there is no danger, no goal and no sound.

## Ideas / to come

Nothing here is a promise, nor in a fixed order. The longer notes are in [`PISTES.md`](PISTES.md) (in French).

Small, under study:

- [ ] Sounds: pickaxe, footsteps, wind and birds by day, crickets at night
- [ ] Berries to pick on the bushes, a first way to get food
- [ ] A game opens on the dwarves at work, not on an empty meadow

Next:

- [ ] Dwarves sleep at night
- [ ] The miner's new boots and trousers for the three other outfits
- [ ] The planning view alone, without the 2D section beside it
- [ ] Morning butterflies, a shooting star

Later:

- [ ] Tiredness and happiness: ladders wear out who climbs them all day, high rooms please
- [ ] A dwarf's dreams, seen through his eyes as he sleeps
- [ ] Wild beasts at night
- [ ] Building outdoors: walls, roofs, doors and windows
- [ ] Fair dangers that give warning: a ceiling too wide, water behind the rock
- [ ] A scholar dwarf whose discoveries unlock things
- [ ] Crafts and trade, and the Dwarf Merchants' Guild that sends out expeditions

## How it is made

- `crates/sim` (`terrier-sim`): the simulation, plain Rust, no engine types. World grid,
  generation, what the colony has seen of it (`known.rs`), pathfinding, and the sim itself
  (`sim.rs`: dwarves and fixed ticks; in `sim/`, the orders, the task list and its assignment to
  dwarves in `tasks.rs` and `tasks/`, the trap rule in `trap.rs`, what digging leaves on the ground in
  `items.rs`, save/load in `save.rs`). Tested with `cargo test`.
- `crates/gd` (`terrier-gd`): the Godot extension (godot-rust / gdext), three classes.
  `TerrierSim` (`bridge.rs`) owns the sim and is shared by both views: runs ticks from frame
  time, gives orders, answers dig checks, interpolates dwarf poses, keeps what changed until a
  view asks. The views see one moment: the latest tick plus the clock's fraction of the next, the
  move under way carried that far (a move always runs to its end), so the activity and hit timer
  never run ahead of the pose. `TerrierView` (`view3d.rs`) is the 3D view: one mesh per 16³ chunk, rebuilt only
  for changed chunks and only while shown, plus ray picking. `TerrierSlice` (`view2d.rs`, logic
  in `slice.rs`) is the 2D map of one level. Both views' picks give the same dictionary
  (`pick_dict` in `lib.rs`). GDScript gets coarse data only.
- `godot/`: the Godot 4.7 project: `main.tscn`, thin GDScript (`main.gd` glue; what it holds of one thing is in a file of its own: `ground_items.gd`, `tree_crowns.gd`,
  `order_markers.gd`, `room_layout.gd` the room or stairs laid out, `room_view.gd` how they are drawn, `ladder_plan.gd`;
  `camera_rig.gd` and `map_camera.gd`, `props.gd` the trees, boulders and items' shapes, `dwarf_view.gd` the 3D
  dwarf, `dwarf_looks.gd`, `wardrobe.gd`, `portrait.gd` and `gestures.gd` his looks and his gestures, `dig_feel.gd` the dig effects, `debug_shots.gd` scripted screenshots, one script per scenario
  in `shots/` with shared helpers in `shots/kit.gd`), `environment.tres` and `sun.tscn` (the
  lighting, shared with the character creator; the ambient light is 30 % sky and 70 % a warm grey:
  with more sky, shadows on rock were navy blue, white flowers in shade blue and dirt walls in shade black), the dwarves' base, pieces and catalogue in `models/`
  (see "Dwarf looks"), and `fonts/DejaVuSansMono.ttf`, the 2D map's
  font (Bitstream Vera licence, in `fonts/LICENSE.txt`).
- `tools/blender/`: the Blender scripts that build the dwarf, tree, rock and log models from Tripo's downloads, and the food crates.

## Requirements

- Rust stable (`rustup`), on Linux or Windows, x86_64.
- Godot 4.7.2 standard build, as `godot` on the PATH (any path works in the commands below; on Windows `godot_console` prints to the terminal).

## Build and test

```sh
cargo build                         # builds target/debug/libterrier_gd.so, loaded by the project
cargo test                          # sim, mesher and 2D map tests, no window
cargo clippy --all-targets
cargo fmt --check
cargo test --release -p terrier-gd -- --ignored --nocapture   # chunk and level cap mesh timing
cargo test --release -p terrier-sim --test timing -- --ignored --nocapture   # hover check, tick timing
cargo test --release -p terrier-gd world_size_ -- --ignored --nocapture      # by world size (see "World size")
```

## Run

```sh
cargo build
godot --headless --path godot --import   # first time, or after adding a class_name script
godot --path godot                       # play (128 x 128 cells; see "World size")
godot --path godot -- --dwarves=50       # play with 50 dwarves (3 by default)
godot --path godot -- --world=48         # another world size: the old 48 x 48 here (see "World size")
godot --path godot -- --caverns          # a world with hidden caverns (none by default, see "Rules")
godot --path godot -- --broken-land      # the uneven lowland of the first versions
godot --path godot -- --save=my.save     # play another save than the usual one (see "Saving")
godot --path godot -e                    # editor
```

The project uses the Wayland display driver by default on Linux. On a Wayland desktop the X11
driver goes through XWayland, which here lacks DRI3, so Godot falls back to software rendering
(llvmpipe, about 15 fps); Wayland uses the GPU. Add `--display-driver x11` to override.

Known issue: on a fresh checkout (no `godot/.godot/`), the first `--import` finishes its work and
then segfaults inside Godot while exiting (exit code 134). It also happens with an empty project
holding only `terrier.gdextension`. Run the import a second time: it exits cleanly.

The game opens on the 3D view of the whole world, to look only (the tool bar's eye, key 0), with a mini-map top right (see "Layout"
below). Controls: Space pauses the game and resumes it (see
"Pause" below): the world stands still, the views, the camera and the orders do not. Orders are
given in the 3D view (see "Tools in 3D"): left click there gives the current tool's order (the highlight is yellow
when it is possible, red with a message when refused); with Dig, Dig down, Fell, Smooth and Cancel a drag
gives it over a rectangle.
The 3D view takes them while its level cut is on; over the whole world (where the game opens; 0 or L
goes back to it) a click gives no order and says so, and the tools are greyed until one is picked,
which cuts at the level. A dig marker over a ramp is a wedge.
0 shows the whole world, to look only; again, the colony as a model (see "Levels and the order tools"). PgUp / PgDn
from there go through the levels with no tool in hand (`main.gd` `looking`): a click orders nothing until a tool is picked, 0 comes back. Looking
only, at any level, outdoors or at the model, nothing that helps with building lies over the scene (the orders' orange, the rooms' outlines and tags, the block being dug): small signs
(`work_signs.gd`), one for the blocks ordered side by side, more along a wide work (`sites.rs`), tell where work goes on. A room being dug has a single
one, on clear floor (`room_site`), with how many of its blocks are dug; on its levels a line runs round it on the ground cut there and what is left to dig is lightly
hatched, as are the blocks of that level ordered in no room (`loose_orders`), and until it is done its walls are all cut at the level, whatever is dug over it (`tall.rs`, `Sim::rooms_at_work`), with a tool in hand too; outdoors, work out of sight under the ground has its own beside the opening that leads to it (`mouths.rs`). The other digit keys pick the tool, as the tool bar shows them, bottom left
(see "Tool bar"): 1 dig (the default), 2 dig down, 3 stairs: click, PgDn / PgUp to say how far they go, click (see "Levels and the
order tools"), 5 ladder: click a cell, PgDn / PgUp to its depth, click (below), 6 fell trees, 7
stockpile: drag a rectangle (see "Rules in this version", stockpile), 8 smooth walls and floors: drag over a room
(below), 9 cancel: click or drag over
orders to take them off (below), B a whole room, U fill a hole or lay a block; R turns
the stairs. Wheel or + / - zoom (by the character on the key, keypad too; hold to repeat), WASD / arrows or middle /
right drag pan, F3 shows the performance readout, F4 sets the camera shake on digs (full, half,
off), F6 the map's look
(lively or plain) and F7 its scanlines (see "Lively map"), F8 the ghost terrain over the 3D level
cut outdoors (see "Levels and the order tools"). In 3D, Q / E rotate the camera by 45°, a corner of the rooms towards the player and a side in turn (`camera_rig.gd` `turn_view`), C changes its angle, X lowers or raises the level's walls (see "Tools in 3D") and F follows the first dwarf (the view glides after him;
panning stops it, rotating and zooming do not). The view opens at zoom 24 (`camera_rig.gd`
`ZOOM_DEFAULT`, metres of view height: the dwarf about 35 px tall); four steps out show the whole
map. L turns the 3D level cut on and off; PgUp / PgDn (or T / G) go up and down a level in both
views. Letter keys are read by position, named here
after US QWERTY (on AZERTY: ZQSD pan, A / E rotate, the tool keys are
& é " ' ( - è _ …, and à for 0), and the on-screen help
shows the labels of the active layout. Clicks and hover do not go through the help text. It is one small
label, "H: keys", so the view stays clear; H, or a click on it,
opens and closes the whole help, a line for each kind of key (`main.gd` `HELP`, `HELP_ALL`,
`toggle_help`). L's
message ("Level 5 (L: whole world)") follows a level change while it shows.

In 3D a ramp is shaded dark at its low end and light at its high end, on its slope and on its
sides (the same convention as the map: lighter is uphill). The grade is baked into the chunk
mesh's vertex colours (`crates/gd/src/mesher.rs`, `RAMP_LOW` / `RAMP_HIGH`), so it reads from
all four camera turns and under any sun, with no extra material or draw call. The same vertex
colours carry the blocks' ambient occlusion: each face corner darkens by a third of
`AO_STRENGTH` (0.48, in `mesher.rs`) per blocked neighbour (the two cells beside it and the one
diagonal, in the layer in front of the face; a ramp blocks only along its high side), by all of
it when both cells beside it are blocked, and each
quad is split along the diagonal that keeps the shading symmetric.

The 2D map shows one level as a Dwarf Fortress-style character map: what a dwarf standing at
that height sees, one character a cell in DejaVu Sans Mono (`godot/fonts/`, with its licence).
It is the level the 3D cut shows too (one value, `TerrierSim.view_level`); it starts on the
dwarf's starting level and is shown top left with what the cursor is over. A legend lists the
signs: K shows it and hides it again.

| Sign | Meaning |
|---|---|
| `#` | a wall: a block cut by the level. Facing open space under cover on the shown level (`slice::Cell::indoor`: one of the 8 columns round it open there, with solid ground over it: a room, a corridor, a tunnel), a light band in its material's tint (`ROCK_BAND` a warm stone grey, `DIRT_BAND` a tan) with a bold near-white `#` (`ROCK_HASH`, `DIRT_HASH`, the map's font emboldened, `view2d` `WALL_EMBOLDEN`): at a small zoom a room's ring reads as a light band round a dark hole, at a large one it is still an ASCII wall. The band is 2.5 times (WCAG) the floor and the mass of its material at least, the `#` 4.5 times its band (`slice::tests`, the fort shots). Facing only the open sky (a hillside's face, a cliff), grey for rock, brown for dirt, on a dark tint of its colour, as outdoors always were; that tint lighter when dug-out space lies just over it (`slice::open_above`: known air under cover, a tunnel or room, or a ramp cut in with full blocks on two facing sides), so a tunnel or a cut-in ramp one level up shows through from below (without caverns, only where its walls face open space on the shown level; the rest of the ground under it is the fill below, a little lighter). Natural ramps in a one-block notch read the same (5 cells in the seed-42 world). A band is not lightened so (it would wash its `#` out) |
| `.` | floor on this level (the ground one level down, which a dwarf walks on): brown dirt, grey rock, in full colour on a faint fill of the same colour; under cover (`Cell::indoor`) the sign discreet, 60 % of its colour (`FLOOR_DOT`), the fill the same. Lower ground (2 or more levels down) keeps the sign on the plain near-black background: 45% of full colour 2 levels down, then 20% darker per level, down to 20% |
| `,` | grass floor, green, filled like the other floors |
| `▲` | a ramp on this level, going up to the next; on the floor's faint fill |
| `▼` | an open cell over a ramp one level down: the way down; on the floor's faint fill |
| `↓` / `↕` / `↑` | a ladder: the open cell over its top (the way down), a level in its middle, its foot (the way up), on a grey-blue fill; dark on the orders' orange while it is still to dig |
| `☺` | a dwarf, each in his own bright colour; two or more in a cell drawn side by side, smaller (`slice::shared_cells`, `lively::shared_layout`: two a quarter cell either side at 60 %, as the lively look's full push), and the hover names every dwarf on the cell with what he does. Never smaller on screen than 12 px (`view2d` `DWARF_MIN_PX`): at a small zoom a dwarf is drawn larger than his cell, in the bold font, two sharing a cell pushed further apart, so each stays a smiley of his own |
| `♣` / `•` | a tree / a boulder |
| `○` | a tree's trunk, on the levels above the tree up to its top (trees are 3 or 4 levels tall, see "Rules in this version", felling), in a bark brown; from higher up its top, dimmed like anything lower |
| `♧` | leaves: a tree's crown, on the 8 cells around its trunk on its top two levels where there is air, only at its edge (inside a grove, the ground under it), in a shaded green dimmer than every sign of the level's own, so a grove recedes behind them; from higher up dimmed like anything lower |
| `▪` | items lying there: a stone, quiet grey, dimmed below the level like trees and boulders; lying loose under cover (`slice::loose`: on a floor under cover, off the stockpile) smaller (60 %, `LOOSE_SIZE`) and dimmer (`LOOSE_STONE`), so a dug-out hall full of them stays quiet, a stack on the stockpile whole and lighter; with more than one, how many, a small light digit on a dark plate in the cell's bottom right corner (`+` past 9), on cells 20 px wide or more (`view2d` `COUNT_MIN_PX`; smaller, the digit is illegible); small at a dwarf's bottom right, the item he carries (both looks, gliding with him in the lively one) |
| `=` | logs lying there, from a felled tree, in a warm brown; counted and carried as stones are |
| `□`, `☼` | a wall a dwarf worked smooth (see "Rules in this version", smoothing), on the same band as its `#`; `☼`, in a flame's yellow, one with a torch |
| `+` | a floor a dwarf worked smooth |
| blank, rock or dirt tint | solid ground with no open space beside it (`slice::Cell::buried`), the mass: a quiet flat fill, a cool grey for rock, a brown for dirt (`ROCK_MASS`, `DIRT_MASS`), no sign, a little lighter than a dug floor and the unknown's black and far darker than a wall's band: dug rooms and corridors read as dark holes in it, ringed by their walls' light bands. Without caverns (the default) "beside it" is on the level: none of the 8 blocks round it there is open, whatever lies over or under it (8, not 4: the cell diagonal to a room's corner keeps its `#`, so outlines close round corners and follow diagonal corridors), so a `#` always faces something open on the shown level; ground under a dip of the surface is this fill. Under dug-out space just over it (`slice::open_above`: air under cover, a room or tunnel one level up, or a cut-in ramp; never the open sky over a dip, nor a block the colony does not know) the fill is 1.3 times lighter again (`BURIED_OPEN_ABOVE_LIFT`), still no sign and darker than every `#`, so the outline of what lies just above shows when looked for. With caverns, in any direction (the block and the 26 around it full cubes, as the colony knows a wall only next to open space it has seen), rarely shown (blocks made known by an order's first swing) and left out of the legend, which lists the unknown in its place (one legend height either way) |
| blank, black | unknown to the colony, only in a world with hidden caverns (`--caverns`); in the legend only there |
| orange background | a queued order on the block the cell shows: plain orange, the ground's own sign (`#`, floor, ramp) dropped, so one ordered cell reads as an order at any zoom; what stands there (a dwarf, an item) keeps its sign on top. A tree ordered felled: its `♣` (its `○` on the levels above), dark, on the same orange |
| orange tint | a queued order given from the level just above or below (`slice::ORDER_REACH`, 1), on a column showing none of its own (`slice::order_offset`: a dig's, a ramp up's, a ladder level's and a felling's own level, one over the block for a dig down and a ramp down): the cell's own fill mixed half and half with the orders' orange (`slice::off_level_tint`), no number, no frame, drawn under the cell's sign, so the ground's sign (`#`, a floor's, a ramp's, a ladder's) and whatever stands there stay on top; the nearest one per column, the higher on a tie. The hover names it: "dig ordered 1 level below", "ramp up ordered 1 level above" (`slice::off_level_text`). Orders 2 or more levels off are not shown. A ladder still to dig shows instead, on each level it links, the sign it will have there (see "Levels and the order tools") |
| blinking | a target a dwarf has taken and walks to: the orange cell of the block he goes to dig or the tree he goes to fell, or the `▪` / `=` of the item he goes to haul. It fades to 45 % of its brightness and back, a smooth pulse once a second in the lively look, on and dim every 1.4 s in the plain one, every such cell in phase; it stops when he starts digging (the hit flash takes over), picks the item up, or drops the task. The stockpile place a hauler is bound for does not blink |
| mauve background | a stockpile cell on this level (its floor sign, or its stack's `▪` and count, on top); stockpile cells further down are not marked |

Outside the world the map is a mid slate grey (`slice::OUTSIDE`), lighter than every background
it draws but the orders' orange and the walls' light bands (those of another colour, 10 or more
apart in CIE76), inside a thin grey outline: the world's edge reads against the rock's fill, the
unknown's black and the lower ground's near-black alike. It has no legend row.

- One table decides each cell's character and colours (`slice::glyph` in
  `crates/gd/src/slice.rs`), from the block at the level or the first block below and its
  depth, whether the colony knows it, and what stands there or is ordered. The floor you walk
  on at this level is the one filled tile (22% of its material's colour); lower ground has no fill
  and only its character darkens, so a raised strip stands out from the meadow below it. Orange is only for
  orders; dirt is a neutral brown. Ramps, natural or carved, are all drawn the same quiet way, in
  their floor's colour a little brighter (`▲` 8%, `▼` 3%), so walls, dwarves and orders stay the loudest.
- A click digs the block the cell shows: the wall if there is one (or the ramp), else the block
  below the open cell (the floor, or the bottom of a drop). The line under the level names it ("rock wall on
  this level", "grass floor", "dirt floor at level 5": ground seen through open air named by the
  level it is the floor of, as the HUD names levels) with its coordinates. Same checks, refusal
  reasons and feedback as in 3D. The hover highlights the cell (yellow when the order is
  possible, red when it is refused); the stairs tool shows the ramp it would carve there, `▲`
  or `▼` in yellow. A dig hit flashes the cell (see "Dig feel").
- Dwarves, trees, boulders and items show on their cell when they stand on the level, or lower down on
  ground seen through open cells (darker with depth: dwarves from 70% one level down to a floor of 50%, trees, boulders and items from
  60% to 30%; a dwarf is also drawn smaller, 80% one level down and 65% two or more, centred in his cell; on the level, full brightness, so a dwarf seen from above does not look on-level). Under a wall or
  an overhang, or above the level, they are hidden.
- A tree is several levels tall (`slice::tree_sign`, `slice::paint`): its `♣` on its own level,
  its trunk `○` on each level above up to its top, and from higher up the top of its trunk,
  dimmed like anything lower (one rule for both heights). Its leaves `♧` cover the cells of its
  crown (`World::crown`): in each column around the trunk, the crown cell nearest under the
  level, on the level itself in its shaded green (dimmer than any floor, wall, trunk or item
  sign, brighter than the lower ground it covers), lower down dimmed by its own depth like a thing
  standing there (a crown is higher than the ground under it, so brighter). Only a crown's edge
  shows them: a crown cell whose 4 side neighbours on its level are all foliage or trunks (where
  crowns merge in a grove) shows the ground under it, so a grove is outlined, not filled, and a
  lone tree's crown is all edge (4 neighbours, not 8: the outline still joins through corners and
  more of a grove opens up). All of it only where
  the column is open down to it, so a block in the way wins, and never on a cell the level shows
  as its own: a wall, its floor or a ramp on it or one level down, a stockpile cell (a step up
  beside a short tree, in its crown's cell, shows its floor). Dwarves, items and orders are drawn
  over trunks and leaves each frame from their own cell: a dwarf under the leaves is drawn there,
  smaller and dimmed with his depth as anywhere, and covers them (finding dwarves matters more);
  an order on the ground under the leaves shows that ground on the orange. A tree ordered felled
  shows its sign on the orange on every level from its base up (its `♣`, then its `○`). A felled
  tree goes from every level at once (the terrain is repainted). Shots: `--trees-only`
  (`shots/trees.gd`, `48*.png`).
- While the map is shown full screen, 3D rendering is off (`Viewport.disable_3d`) and chunk meshes are not
  rebuilt; changes made meanwhile are rebuilt when you switch back. The terrain (blocks, trees,
  boulders) is one canvas item, repainted only when the level or a block changes; orders, items,
  dwarves and the hover are drawn over it each frame
  (`cargo test --release -p terrier-gd map_paint_timing -- --ignored --nocapture`, see
  "Performance").
- The blink (table above) is drawn in that per-frame pass, so it repaints nothing more: which
  cells blink is `slice::taken` (from `Sim::taken_blocks` and the haulers' jobs), how deep
  `slice::TAKEN_DIM`, the rhythm `lively::blink` from the map's clock (`TerrierSlice.blink_clock`,
  game time). Measured with `--world=128 --dwarves=50` and 410 queued orders, 23 to 30 of them
  taken (16 Dec 2026, xvfb, llvmpipe, debug build): the map's draw time stays within the
  run-to-run spread (plain about 0.46 to 0.65 ms, lively 0.67 to 0.76 ms, median, before and
  after alike). The 3D view's order markers do not pulse. Shots: `--blink-only` (`shots/blink.gd`).

### Layout

One layout: the 3D view full screen, and over it, top right, the mini-map (`godot/minimap.gd`). The game opens on the first dwarf. The character map full screen has no key: only the
shots put it there (`main.gd` `set_view_2d`), to read it and to give orders on it.

- Every panel has one look (`godot/hud_style.gd`: a dwarves' forge, plates of hammered iron edged with gold, drawn by `godot/plate.gd`, titles in a serif face of the system's) and each corner one matter: top left, where one
  is and who is there; top right, the maps; bottom left, the tools; bottom right, the journal and what a dwarf sees.
- The level shown is named top left (`level_panel`), with a button up and one down (PgUp / PgDn), beside a depth gauge (`godot/dial.gd`; left out in the planning view, under the legend and, in a low window, by a dwarf's looks), and under it how deep it
  is, what the pointer is over and the dwarf followed.
- The dwarves' list under it (`godot/colony_list.gd`): each one's face (`godot/portraits.gd`, drawn once) ringed in his colour, his name and what he does, or what he lacks, in amber, in red
  when it is bad. A click on a row goes to him, shows what he sees and stays on him; one more leaves him. When not all fit, the one followed and the worst off come first, and all the others are small faces under them, with a dot in amber or red on one who lacks something: the pointer on one says his name and what he does, a click goes to him too. It gives way to the
  planning view, the legend, the help and a dwarf's looks. What a dwarf sees and his looks give way to what is laid out.

- The mini-map shows the level (named in its corner) as the character map, north up, centred on the
  point the 3D view looks at. Its outline is the ground the 3D view shows on that level, the arrow on
  it the way up the screen, so a turn of the camera (Q / E) reads on it. It is 24 % of the window
  wide, three quarters as tall (`WIDTH`, `ASPECT`), at 8 pixels a cell at the start.
- A click on it moves the 3D view there, a drag goes on moving it; the wheel over it zooms it alone.
  It takes no order, and an order's drag released over it is dropped. The hover, a drag, the orders
  and the ladder tool's preview of the 3D view show on it.
- While a room is laid out its section is under it (see "Room tool").
- There is one `TerrierSlice`: the mini-map draws it in a `SubViewport` of its own, the full-screen
  map in the window (`main.gd` `_apply_view` moves it). The full-screen map has its own zoom (0.6 to
  10, `map_camera.gd`), the 3D view its own (8 to 160 m tall, `camera_rig.gd`).
- The mini-map and the side view are sized by their left and bottom edges and the corner between, marked in gold
  (`godot/panel_sizer.gd`): as wide as each other (14 to 45 % of the window), each as high as pulled; a double click puts both back. Kept, as
  shares of the window, in `user://view.cfg`.
- Where the HUD goes (`main.gd` `_layout_hud`, every frame, so a window resize keeps it right): the
  help top left, wrapped clear of the mini-map, a key and what it does never broken across two lines
  (`_whole_groups`); the "New game" button beside it; the level line under it, then the F3 readout; the side view under the mini-map; while
  paused the "Paused" label on the level line's row at the window's centre (see "Pause"); the tool
  bar bottom left; the message bottom centre, moved right of the tool bar where it would come within
  12 px of it and there is room (`MESSAGE_ROOM`), over it and the journal when it is too long for that row; the journal bottom right, lifted above the tool bar
  when there is no room beside it; the legend (K, off at the start) above the tool bar, left out while
  it would cover another part (K then says there is no room).
- Zoomed far out over the whole world (`altitude.gd`, from 48 m of view height, whole at 105), or on a level high over the meadow (from +8, whole at +13), a haze and thin clouds come at the
  foot and on the sides of the screen, under the HUD; the middle stays clear. Not under the ground, nor in the planning view.
- The journal (`journal.gd`) tells the colony's events, newest at the foot: discoveries, orders
  given or cancelled ("Dig ordered on 12 blocks", "Cancelled 1 order"), orders the sim dropped (a
  ladder stopped in one line for the whole ladder), a full stockpile, needs, chats
  (a chat told right after another takes its line). The bottom
  message keeps what is about the key or click just made: a refusal ("Can't dig: …"), a drag's or
  the ladder's readout, a setting, a hint; an order given clears it, the journal saying what came
  of it. It is a box of its last 6 lines, the pointer passing through it. A line told again right
  after itself is not added: the line counts it ("Dig ordered ×7"); only lines one after the other
  merge. No game time on the lines: the clock at the top left tells it (`sky_clock.gd`).
- The shots and benches (but `--bench-play`) start without the mini-map, on the whole world, as most measure the screen
  (`minimap_on`); `shots/layout.gd` `open` gives the game's layout. They run at the window's size:
  1280 x 720 by default; for the player's 1846 x 1160,
  `XVFB_SCREEN=1846x1160x24 tools/xvfb-godot --path godot --resolution 1846x1160 -- --shots=<dir>
  --layout-only` (the virtual screen must be as large, or the pointer is held inside it).

### Saving

There is one game at a time, saved by itself every minute (`EVERY`) and when the window closes, and gone
on from at the next start: the same world, dwarves, orders, level and place on the map (the journal says
"Game resumed"; its older lines, the zoom and the tool are not saved). The "New game" button, beside
the help, asks first, then starts a new colony on another seed.

- The save is `game.save` in Godot's user folder (`user://`; on Windows
  `%APPDATA%\Godot\app_userdata\Terrier`), with the save before it beside it, `game.save.bak`: a save is
  written whole before it takes the last one's place, so a crash leaves one of the two, and that one is
  gone on from. A file that cannot be read is never written over: it is kept as
  `game.save.unreadable-<time>` and the journal says so, as it does when a save cannot be written.
- A new game keeps the colony it leaves as `game.save.previous`, until the next new game:
  `--save=<that file>` plays it (and saves it there).
- `--save=<file>` plays and saves another file, begun when there is none. A game started with `--world`,
  `--dwarves` or `--caverns` is not saved, nor are the shots and benches, unless `--save` is given too; a
  save found there wins over these options.
- The file (`crates/gd/src/save_file.rs`): a first line for the views (where the camera looked and the
  ground over each column as the game began, which digging has changed since), then the sim's own save
  (see `SAVE_FORMAT` in "Rules in this version"). When to save and what to go on from: `godot/save_game.gd`.
  A new game starts the scene afresh (`main.gd` `_start_new_game`), so nothing of the old one is left.
- Shots: `--saving-only --save=<file of its own>` (`shots/saving.gd`, `81*.png`, in no other run): a colony
  saved, resumed, resumed from the save before when the last is damaged, left for a new one.

### Tool bar

Bottom left (`godot/tool_bar.gd`, placed by `main.gd`
`_layout_hud`): first the eye (key 0, `main.gd` `look_only`: the tool put down, to look only through the levels, from the one shown;
again, the whole world, where the game opens; again, the colony as a model), then one cell per tool, left to right in the order of `Tool::ALL` in
`crates/gd/src/tool.rs`, the one table of tools (`TerrierSim.tool_info` gives each one's id,
name, key, verb, group and drag), in groups set apart: eye | Dig, Dig down, Room | Stairs, Ladder | Fell, Stockpile, Smooth | Cancel. A tool's key is in the table too (`Tool::key`): the
digits, then letters, B for Room, so the digits stayed where they were (4, the ramp up's, is free since the stairs are one tool). The bar, the
keys (`main.gd` `_unhandled_input`), the help's key lists (`_update_help`), the tips' "how"
(`tool_bar.gd` `how`, from what the tool's drag does) and the shots (`main.gd` `tool_index`, by
id) all come from it: a new tool is one entry in `Tool::ALL` and its arms in `tool.rs`. The
fireman pole (next) goes after Ladder, on a letter; its icon
(`godot/ui/icons/pole.svg`) is ready, unused.

- A cell: the tool's icon (`godot/ui/icons/<id>.svg`, solid white shapes the bar tints, 28 px
  for a 24-unit viewBox, imported at scale 1: drawn 1:1, never scaled), and its key digit under
  it, clear of the drawing. The selected tool's cell glows as iron out of the forge, its name
  at the bar's end (the bar keeps its width whichever is selected; under 1500 px wide the name is left out). A hovered cell is lighter
  and a tip above it gives its key, name and use ("5  Ladder: click, PgDn / PgUp, click").
  The backing is opaque: the map's glyphs do not show through.
- In the 3D view cut at the level the bar works as on the map. Over the whole world
  the eye is lit and the tools are greyed, under the line "Pick a tool (1-9, B, U) to give orders"; over a cell that line names it instead, no
  tip covering it. A tool key or a click on a cell there cuts at the level, with that tool.
- At 1280 x 720 the bar is about 630 by 66 px, from x 29, its bottom 44
  px above the window's.
- Shots: `--toolbar-only` (`shots/toolbar.gd`, `67*.png`, in no other run): on the full-screen map, Dig
  (`67a`, failing unless the backing is the same with the map and without), Fell picked by its key
  (`67b`), the tip over Stairs (`67c`); the 3D view, the bar active (`67e`),
  its tip over Stairs (`67f`) and Ladder's key (`67g`); a click on the eye, the whole world, the tools greyed with their line
  (`67h`), a click on Cancel's cell there, and 0 from the full-screen map; a sheet of the bar with each tool selected by its key (`67i_bar_each_tool_sheet.png`).
  Each fails when two parts of the HUD overlap (`layout.gd` `hud_shot`, which checks the bar, its
  line and its tip too).

### Room tool

Room (B) lays out a whole room and the dwarves dig it (`crates/sim/src/sim/rooms.rs`; `room_layout.gd` `room_click`):

- A drag over its floor, on the level shown, lays it out. PgUp / PgDn (T / G) then set its height, 2 to 6 levels
  (`ROOM_HEIGHTS`; 2 at first: a free block over a dwarf's head), the level shown staying; Enter or the section's button orders it, a click does not; Esc or a
  right click drops it. The line at the foot says its size, the ground left over it, its ladder or stairs, or why it is refused.
- Refused: no level of ground left over it, a hole in its floor (a spiral that comes up through it is none: the room is dug round it, and it is its way in), all open already, no wall for its ladder, no place for its stairs, a block that
  cannot be dug.
- A dwarf digs no higher than his head. A room 3 high or more gets a ladder in one of its walls (`room_ladder`), which stays, or
  stairs (below): its floor's level and the ladder or stairs are dug first, then the levels from the top down, each once the one before is done
  (`RoomTurn`, saved with the order). Cancelling one of its blocks cancels what is left of the room.
- In 3D it is a box over all of it, seen through the ground, a line at each level. The section (`godot/section_view.gd`,
  under the mini-map while a room is laid out) shows the ground cut upright, along its longer side or its stairs
  (`TerrierSim.section`), as the colony knows it: sky, soil, tunnels, the room with a dwarf for scale, its ladder or stairs, how high it is and
  how much is left over it; a line on the mini-map shows where it cuts. What is dug up to 12 blocks before or behind the room (`ASIDE`) is
  dashed there with how far it is (`TerrierSim.dug_aside`, `aside.rs`): the room it is laid out beside went missing once past it.
- The game is paused while a room is laid out, from its first corner until it is ordered or dropped, or closed when it is ordered already (`main.gd` `_hold_time`, `_tell_pause`); Space does not
  resume it then, and it stays paused after when the player had paused it before.
- The section has depth: the ground is cut at the room's front, what stands at its back is paler behind it, and the room is seen into like a stage. Its floor rises
  to the wall at the back, where ladders are smaller and darker; one in the front wall is larger, before the room and seen through; those at the ends stand as far
  back as they are; a yellow square on the floor shows where each is reached from. A way out is held by its foot: over the floor to the back, to an
  end, or down to the front wall. The levels over the ceiling are not in perspective, so they match the numbers. A line under what is said of the room tells what
  the mouse does where it points, and names the wall.
- Far under the ground the section leaves out the levels of bare ground between the room and the open air over it, when its cells would be small: a torn band says how
  many (`_bare`, `_draw_bands`), and the levels on both sides keep their numbers. What is dug over the room, and where its ways out end, is always shown. A ladder goes on
  through the band; pulled up to it, it comes out over it at once. A room dragged up to it opens it. Tunnels behind the cut are seen darker in the ground. Shots:
  `--room-deep-only` (`shots/room_deep.gd`, `108*.png`), in no other run.
- Laid out, it is dragged where it should be, in 3D, on the map or in the section (up and down too there, the level shown following), and so is its
  ladder or its stairs, to any wall (`_room_press`, `_put_room`, `_put_access`). A room dug already is not moved. Shots:
  `--room-move-only` (`shots/room_move.gd`, `106*.png`), in no other run.
- The mouse shapes the room in its section: pull the ceiling or a side by its grip; the wheel raises or lowers it; slide the
  ladder or the stairs along the wall at the back, or into the wall at either end; Turn (R) looks a quarter further round, so each of
  the four walls comes to the back; three buttons choose a ladder, stairs or a spiral. The access goes to
  the nearest place that takes it (`RoomWish.at`). The kind and the height are kept for the next room, not the place.
- More ways out (`sim/more.rs`, `RoomWish::more`, up to 6): "+ Ladder" and "+ Stairs" under the section, dragged into it where they should be, or clicked for
  the first place there is clear of the others. A ladder stands in a wall, stairs lead straight away from it. Each is slid from wall to wall, in the section, in 3D or on the map, pulled
  up or down by the grip at its top (it stops where it comes out, or at what cannot be dug), and taken off with its cross, a right click, or dragged out of the
  section. The room's own ladder and its spiral are pulled up over the ceiling the same way (`RoomWish::up`); its own stairs go to its top level only.
  They are dug after the room, but the one by which dwarves first get to it, which is its way in. A room already dug is given more the same way. Shots:
  `--room-ways-only` (`shots/room_ways.gd`, `107*.png`), in no other run.
- Where a way out comes out (`sim/outlets.rs`, `Sim::outlets`): the first cell past it one walks on already. The section's "Out" line says what is there (outside and on
  what ground, in a room, in a tunnel, or that it stops in the ground); O or the button beside it takes the view there (`room_layout.gd` `_see_out`), to
  the next one, then back to the room. There a yellow square marks it, with an arrow the way one walks, the room is a faint box, and the square is dragged where it
  should come out: the foot follows, in the wall nearest it (`_put_outlet`). Ordered or dropped, the view goes back. The stairs tool has it too. Shots:
  `--room-out-only` (`shots/room_out.gd`, `118*.png`), in no other run.
- Stairs (`Access::Stairs`, `room_stairs`): one flight a level, straight along the room up to a door dug in its wall on the top level,
  on rock the room leaves under them; the room must be longer than it is high less one, and two wide. Left to themselves they go along a side,
  clear of the ways in. Refused when dwarves only get to the room from high up and not at their door (dug, they would be cut off). A flight is a block
  of its own (`Shape::Step`, order `OrderKind::Step`): a ramp a dwarf may also step on and off by the side, and carve from any side. In 3D it has four real steps
  (`mesher/props.rs` `add_steps`).
- A spiral (`Access::Spiral`, `crates/sim/src/sim/spiral.rs`): one piece, 2 by 2 cells round a central post, half a turn a level, clockwise going up. Each cell is
  a quarter of a turn, of fan-shaped steps (`Shape::Wind`, orders `OrderKind::Wind` and `OrderKind::BuildWind`; `mesher/props.rs` `spiral`), and leads to the next one only; a level's floor is
  stepped on at the foot of each turn. At its top a stone landing, level with the ground, covers the quarter of the well past the last
  step (drawn only, `mesher::add_wind`). It is laid out, moved and dug away whole: a dig on any of its cells takes all of it, from the top. In a room it goes through the ceiling, to the floor there is over it (or else the first
  level over the ceiling: nothing leads out of there yet); it starts in the middle, and a drag puts it elsewhere. A floor of 2 by 2 is a stairwell alone, 2 to 40
  levels (`WELL_HEIGHTS`) from the level shown up: its ends, then as many of its levels as can be, open on what is dug or outdoors beside them. The section draws it up to where it
  comes out. In 3D it shows whole in its room (`tall.rs`, `mesher::build_lids`); alone it is cut as the rock is.
- What is left of a ceiling where nobody gets any more is brought down from the floor (`OrderKind::BringDown`), and so is the whole of it when a dug room is
  raised by one level: nobody could stand over it.
- A room already dug is changed the same way: a click on its floor with the tool (the hover says "click to change it") lays it out as it
  stands (`Sim::room_at`, read from the blocks, so any room, however it was dug, `crates/sim/src/sim/dug.rs`), and its section makes it larger or gives it
  another access. `TerrierSim.check_room` answers `as_is` while nothing changes, and `laid`, the stones to lay (pale boxes; the line counts them, and says
  how many there are when that is too few).
- Dwarves build (`crates/sim/src/sim/build.rs`): a block (`OrderKind::Fill`) or a flight (`OrderKind::Build`) where a new access has no rock under it, one stone each.
  Who takes the order fetches the nearest free stone, loose or stacked, carries it there and lays it; taken off the job he puts it down. With no
  stone the order waits. The order they are laid in is tried on a copy of the world first, so that nobody is shut in (`Sim::laying_order`).
- The new access is there before the old one goes: its old ladder is walled up, or taken down when the room now goes round it (`OrderKind::TakeLadder`); its old
  stairs are dug away from their top, their door walled up when it led nowhere else. A spiral that is moved is dug away and the ceiling closed where it was. One of the old kind
  (3 by 3, quarter turns) stays, and is walked as before.
- Not yet: ladders that tire.
- A cavern nobody knew of that opens in a room or its stairs: the room is planned again on what is known now (`Sim::replan_rooms`, `Event::RoomReplanned`),
  stones making good what is missing, with the access asked for or else a ladder; the journal says so.
- A room nobody could get to, with every order done, takes a way in with it (`sim/way_in.rs`, `RoomPlan::way_in`): the shortest of a gallery
  from its floor and a ladder up to where dwarves walk (its own taken on up first), or stairs when the room has stairs. None when the way is ordered already;
  none found: it is ordered all the same, and waits. One that loses its way in while it is dug gets another.
  It is dragged to another wall as the room's ladder is, in 3D, on the map or in the section, and goes to the nearest place that leads out (`RoomWish::entry`).
  A room asked for with stairs that nobody gets to has one staircase, not one in it and another out of it (`check_room_with`): in a room 2 high, dug from its
  floor, the stairs out start at that floor and it has no others; in a higher one they go on from its own past the door, straight on where the ground lets them, and then the door is one more flight, with no landing (it keeps one where they turn, or where it gives on a tunnel or a room of its level)
  (`RoomPlan::stairs_joined`; up to `ASIDE` cells from where they are put), and are dragged as one with them (`stairs_go_on`).
  Along a wall it stays what it is, stairs or a ladder, at the nearest place that takes it; it becomes another only in a wall that takes none of its kind.
- A room ordered on another level than the shown one has its tag only, and its place outlined on the ground, dashed (`site_mark.gdshader`), while that is pointed at; its tag says how far its floor is.
- Each room ordered has a tag beside it, tied to its side, in both views and from any level (`room_tags.gd`, `Sim::rooms_ordered`): green, being dug and by how many;
  amber, waiting (a free dwarf, a stone, its way in); red, nobody can get there or nothing left can be done. With what is done of it, and in 3D its box.
- A click on the tag ("Change this room"), or on the room with the room tool, lays it out as ordered: change it, give it a way in or cancel it with the buttons
  under the section (`Sim::change_room`: what is dug stays). The line under the section's title says first whether it can be.
- One with no whole level of ground over it is told as too high before anything else in its way, with what would do
  (`Sim::room_that_fits`): "Too high: go down 4 levels", or how high it can be; the button under the section does it. One dug already is not moved.
- "Drop it" under the section gives up a room not ordered yet, as Esc and a right click do; "Close", for one ordered or dug, changes nothing.
- A ladder that goes on up through the ceiling stays when the room is made larger round it.
- Known limit: when a cavern takes its floor away, what is left of the room waits, its tag red; cancel it then, or fill the hole.
- Shots: `--room-orders-only` (`shots/room_orders.gd`, `104*.png`), in no other run.
- A room or a staircase begun (one of its orders done, or a block of it struck: `RoomWork::begun`, kept when it is changed or planned again) is cancelled only once the player says so,
  by its button or by the cancel tool (`_cancel_sure`, `TerrierSim.cancel_stops`): how much is done is told, the game waits, and Enter keeps it. One nobody has begun goes at once.
- Shots: `--rooms-only` (`shots/rooms.gd`, `99*.png`), `--room-stairs-only` (`shots/room_stairs.gd`, `100*.png`), `--room-spiral-only` (`shots/room_spiral.gd`, `101*.png`), `--room-change-only` (`shots/room_change.gd`, `102*.png`), in no other run.

A tall room shows whole from its floor's level (`crates/gd/src/tall.rs`): a roofed, known region 2 to 8 levels high
(`MOST`), of 4 cells or more, most of it standing on that level; a cavern too. The walls that face the camera rise to the
ceiling, those on its side stay cut, whichever way it turns. One opens (`view3d/shaders.rs` `raised`) on a
ladder alone, from foot to top. Pointed at over the shown level, it gives the floor at its foot, or for a ladder or stairs its own block. Its stairs show whole, with the rock
they stand on and their door. The dwarves up in
the room show too (`TerrierView.is_in_tall_room`). From its upper levels it shows the same, down to its floor, as bright and lit by the same
lamps and torches (`tall::sunk`): only the ground round it is cut higher, and a pale line on its walls goes on from that ground's contour, to tell
the height shown. Cut and darkened level by level, it was another room at each step. A block left to dig at its ceiling hides nothing under it.

### Tools in 3D

In the 3D view cut at the level, every tool works as on the map: the pointer gives a
cell of the shown level (`TerrierView.pick_level`), and hover, click, drag, R, the ladder's
PgDn / PgUp and the refusals are the map's own code on that cell (`pick_cell` in `lib.rs`).

- What the pointer gives (`slice::pointed_column`): a wall by its cut top; a floor or a ramp by
  itself; the side of a wall by the open cell at its foot, never the wall. Seen tilted, the near
  wall hides the floor of a one-cell corridor and the far wall's side fills its opening: pointing
  there gives the corridor. Open space the colony does not know gives the rock it looks like.
- The hover is a box over the whole block, its edges seen through the ground (`main.gd` `_aim_box`), a flat tile on a floor, and with the room
  tool all of a room already dug; a tag by the pointer names it and its level (`_tell_aim`).
- Four angles, C going from one to the next (`camera_rig.gd` `ANGLES`): 35° over the ground, 45° (the default, `main.gd` `START_ANGLE`), 60°, and from above. From above
  the grid is turned as on the map, north up, so a rectangle of cells is one on screen; Q / E turn it
  by quarters, by eighths at the others. The angle glides and never changes on its own.
- The view has a slight perspective (`camera_rig.gd` `LENS`): what is farther down is drawn a little smaller, a dwarf three levels
  under the shown one about 7 % less at 18 m of view height. The zoom stays the height seen at the point looked at.
- A level step and a zoom step glide (`GLIDE_RATE`, `ZOOM_RATE`), and the cut's rim goes with the view, its walls growing or
  sinking to the new level (`main.gd` `_move_rim`, `TerrierView.set_rim`). Pointing goes by where the view is going, at once.
- Low walls, X lowering the level's walls and raising them back to full height, the default (`TerrierView.set_low_walls`,
  `walls.rs`): the whole shown level, walls, hills and slopes alike, is drawn at 0.3 of its height
  (`walls::LOW_WALL`), so it hides little of the floors behind. Nothing is meshed again: the cut's shaders
  squash it (`view3d/shaders.rs` `drawn`), and what stands on it or points at it goes by the same rule
  (`walls::Cut`: `drawn_height` and the ray's `raycast`). Ladders of the level and
  trees stand whole, so does a dwarf. (Cut low round the dug cells only, before, the level had two
  heights, and steps between them.) An order on the shown level is a slab on its block's top
  (`order_markers.gd` `_fit_under_cut`), and a drag's rectangle lies on the same tops. The floor of a one-cell corridor in sight, measured by `shots/tools_3d.gd`:

  | Angle | Full walls | Low walls |
  |---|---|---|
  | 35° | 0 % | 80 % |
  | 45° | 20 % | 80 % |
  | 60° | 60 % | 80 % |
  | from above | 100 % | 100 % |

- The angle and the walls last chosen are kept for the next game (`main.gd` `VIEW_FILE`). The shots
  and benches (but `--bench-play`) start at 35° with full walls, as they were made.
- The felling tool gives the tree the pointer meets, by its trunk or its crown
  (`slice::pointed_tree`).
- A drag follows the pointer at the height its rectangle is drawn at (`pick_level_at`), so its
  corner stays under the pointer over walls and lower ground.
- The line under the level says what is pointed at, as the map's level line does. A press stops the
  follow mode, so the view stays where the order is given.
- Shots: `--tools-3d-only` (`shots/tools_3d.gd`, `74*.png`, in no other run): at the four
  angles (`75*.png`) and from the four turns of the camera the cells in sight give what the map gives,
  then each tool is used by real clicks and
  drags, a ladder and a corridor dug underground. The cells and the corridor are checked again with
  low walls (`77*.png`).

### Pause

Space pauses the game and Space resumes it; it starts running, and the pause is not saved.
The keys beside the hour (`speed_keys.gd`) pause it too, or have time go once, twice or four times as fast, as `,` (slower) and `.` (faster)
do; the one in use glows. Picked while paused, a speed has the game go on; while a room is laid out, only once it is ordered or dropped. Shots: `--speed-only`
(`shots/speed.gd`, `127*.png`, in no other run).
At the end of that row, what the colony has (`supplies.gd`, `TerrierSim.supplies`): its rations and how many days they last (`Sim::food_days`, in days of the
clock, amber under two, red under one), its logs and its stones, lying, stacked or carried. A narrow window keeps the food alone; the whole help open, it goes.
`godot/game_speed.gd` holds the game's speed, one value (0 paused, 1 normal, 2 or 4; not saved), applied as `Engine.time_scale`, the one switch of
game time. The shots stop game time the same way (`shots/kit.gd` `stop_time`, `step`); how the
two compose is written once, at the top of `game_speed.gd`. The sim is untouched.

- What game time moves holds still where it is: the sim's ticks (dwarves mid-step, digs, needs,
  chats), the dwarves' clips (walk, dig swing, ladder climb) and carried items, a tree falling,
  the dig effects, the map's lively look (its chat signs and their timers) and its blink. On
  resume it all goes on from there: a paused frame adds no game time, so there is nothing to
  catch up, and the next dig hit is the next one.
- What belongs to the player goes on, on real time (`GameSpeed.real`): panning, zoom, levels,
  the 3D view's turn, the mini-map, hover and its readouts, tools,
  orders given or cancelled (they show at once: the map's cells and signs, the 3D markers, the
  journal; the ladder tool's answer is asked again on each order, `main.gd` `_orders_stamp`), the
  journal, the legend, the help, the F3 readout. The bottom message keeps fading, the refused
  flash ends and a camera shake under way settles (`dig_feel.gd`), on real time too; dwarves take
  the orders on resume.
- The marks, while paused, in both views (`main.gd` `_build_pause_mark`, `_layout_hud`): a thin gold
  edge around the window, and a "Paused" label in gold with "Space to
  resume", on the HUD's dark panel as the help and the level line are (no border: nothing to
  click). The label is at the window's top centre, under the help, on the level line's row (the
  level line wraps before it), its height following the help's. The help names the key in every
  view.
- Shots: `--underground-only` (`shots/underground.gd`, `72*.png`, in no other run): the
  full-screen map on a small fort dug by 4 dwarves on the seed-42 world, a ladder
  from the meadow (level 7) to level 4, a room at its foot, a corridor east into the rock under
  the cliff and a room there, stones on its floor and one dig pending; once with hidden caverns
  (`72a` level 4, `72c` zoomed out, `72e` the meadow's level), once without, as a game starts
  (`72b`, `72d`, `72f`), the same camera; then the legend on, without caverns (`72g`, `72h`). It
  fails unless every order is done, none dropped and no cavern found in either game, unless
  without caverns the colony knows the whole world and no pixel of the map's world is black (the
  unknown's fill) while with caverns some are, and unless without caverns the mean brightness of
  the fort's dug floor cells and of the solid ground two to four cells from it differ by 0.04 at
  least (sRGB luma, each cell's middle 80 %; printed with the walls', in both games). Also,
  without caverns, on level 4 and on the meadow's: unless the map paints `#` exactly on the full
  blocks with an open block among the 8 round them on the level (`TerrierSlice.level_cells`, the
  terrain layer's signs; prints the `#` with nothing open round them and the open-faced walls
  without `#`, 0 and 0, and with caverns 215 and 0 on level 4); and in every shot of both games,
  unless the median luma of the map's pixels 3 or more clear of the world's rectangle is 0.15 or
  more from the rock fill's (the legend's colour) and, with caverns, the unknown's black (0.405
  against 0.226 and 0; 0.186 before the outside's grey).
  Last, without caverns, the hints about the levels next to the shown one: a 3 by 3 dig ordered on
  level 3 under the corridor's north side (its south row under the corridor's walls), a dig on
  level 1 (3 under the fort; level 0, 4 under, takes no order) and one on level 8 (4 over, in the
  mountain), left pending; shown from level 4 (`72i`), level 2 (`72j`) and level 3 (`72k`). It
  fails unless every cell over an order one level off is tinted (its mean's red minus blue over the
  same ground's untinted cell beside it by 0.08 or more) and the cells over the digs 2 or more
  levels off are not (within 0.01); unless the tinted `#` keep their sign (`#` in
  `level_cells`, and 0.8 of the bright pixels at least of the untinted `#` beside them); unless
  the hover says "dig ordered 1 level below" on level 4 and "… above" on level 2; and unless on
  level 3 the solid ground under the rooms and corridor is lighter than the same ground's plain
  fill by 0.03 or more (sRGB luma), and darker than a `#` sign's bright pixels on level 4. And it
  fails unless the unknown's black (with caverns) is 10 or more (CIE76) from the fort's dug floor
  on `72a` (10.5) and from the rock and dirt fills as painted on level 4 without caverns (19.1,
  18.2).
- Then `shots/fort.gd` (`73*.png`, same run): the fort of the player's level 2 screenshot (23 Dec
  2026) rebuilt on the seed-42 world, a new game with 3 dwarves and no caverns: a ladder from the
  meadow to level 4, a dirt room with a 2 by 3 stockpile, a corridor into the rock, a hall, two
  rooms north and one south behind one-cell doorways, dug by the dwarves; stones hauled until two
  dwarves share a cell, the rest left lying; six digs pending in the hall's east wall and three
  from the levels next to it. Lively look at 32 px cells (`73a`), the start zoom's 14 px (`73b`)
  and the smallest zoom's 4.8 px (`73c`); plain look at the same zooms (`73d` to `73f`). Every
  check runs and prints its measure; the run fails at its end on any. On `73d`, measured on
  screen (each kind of cell, from `TerrierSlice.level_cells`, as the mean of its cells' median
  colours, a band's on its cells' outer 15 %, clear of its `#`): each wall band 2.5 (WCAG) or more
  against the floor and the mass of its material (rock 3.27 and 2.76, dirt 3.21 and 2.70), its
  `#` 4.5 or more against it (the brightest 3 % of the band cells' pixels: 4.52, 4.84), the floor
  and the mass 5 or more apart (CIE76: 7.6, 7.7); the orders' orange, the ladder and an empty
  stockpile cell 20 or more from every band, floor and mass (the closest: the ladder, 23.2 from
  the rock mass); a loose stone with its count over 0.12 of its floor cell at most (pixels off the
  floor's fill by 0.06 of luma: 0.086 at most, 0.069 on average) and a stack on the stockpile 1.5
  times that or more (0.224). On `73e` and `73f`, every indoor wall's cell whole as a band: each of
  its pixels lighter than the midpoint between the darkest band and the lightest floor or mass
  (cells a dwarf's glyph may cover left out; 69 and 59 cells, no gap). On `73a` and `73d`, the two
  dwarves sharing a cell two smileys side by side: each the largest patch of his colour's hue
  (within 18°, saturation 0.35 and value 0.55 or more) 9 px or more both ways, 0.7 as wide as tall
  or more, the two overlapping by 0.1 of the smaller at most (12 by 12 px and 0 in the lively
  look, 11 by 12 and 0 in the plain one). On `73c` and `73f`, every dwarf such a patch 6 px or
  more both ways, every two 5 px apart or more (8 to 9 px across, 9 px apart at the closest).
  Each check was seen to fail once on a build that breaks what it guards (the old dark walls, no
  least size, no side by side, the old stones, a dim `#`, the floor's colour as the mass's, the
  orange as a band's, the old ladder fill).
- Shots: `--pause-only` (`shots/pause.gd`, `71*.png`, in no other run): a dwarf digging and one
  walking, paused (`71a`): fails unless over 12 frames the tick, every dwarf's place, turn and clip
  position and the whole frame stay the same (the message masked), and unless panning, the 3D
  view's turn and the hover work with no tick; resumed: fails unless the first frame runs no more
  game time than a frame before the pause (1.25 times the longest of 10) and no more ticks than a
  frame that long runs, the walker's step and clip no further, the digger's hits going on one by
  one. Orders while paused (`71b`): a dig area, a ladder, a cancel, each shown at once with no
  tick, the ladder tool's kept answer the sim's after an order; a dwarf takes one on resume. Two
  games given the same orders at one tick, one paused for them, one with time stopped by the
  shots: the same save text (`TerrierSim.save_text`) 600 ticks on. A tree falling (`71c`) and a
  chat with its sign (`71d`), paused and resumed. A camera shake under way when Space pauses
  (`71j`): fails unless the camera is back at no offset within 0.6 real seconds, the frame then
  the unshaken one. The marks, without and with a toast (`71e`, `71f`), failing unless the label is at
  the top centre under the help, the gold edge around the window and the toast clear of both the label and
  the tool bar; running, none (`71g`); each shot fails when two parts of the HUD overlap.

### Lively map

The map opens in its lively look: the glyph grid stays as it is and as readable, and motion and
light are drawn over it. F6 switches to the plain look (the map exactly as drawn before) and
back; F7 adds scanlines and a vignette to the lively look (off by default). Everything is
view-only, driven by what the sim shows (moves, chats, dig hits, a found cavern), with the view's
own random numbers: the sim never sees it. A dwarf standing alone on the shown level, and a map
with nothing going on, is drawn exactly as in the plain look, still. The state and every tuning value are in
`crates/gd/src/lively.rs` (engine-free, tested); `view2d.rs` paints it.

- Glide: the `☺` moves between cells with the move's progress, a little slower into and out of
  each cell (half a smoothstep mixed in), over the backgrounds of the two cells: the floor glyph
  he reaches hides over the first third of the move, the one he leaves shows again over the
  last, so his glyph never covers half a sign. Leaving or reaching the
  shown level (a ramp, a climb), he fades and shrinks by up to 30 %, his colour blending between
  the two cells'. All dwarves are drawn, diggers on top; hover, picks and clicks still act on the
  cells, never on where a dwarf is drawn.
- Below the level: a dwarf seen on lower ground is dimmed as in the plain look, drawn smaller
  (80 % one level down, 65 % two or more, centred in his cell, the motion on top; the plain look
  draws him as small too) and gives no glow, so the glow marks the dwarves on the shown level.
  His chat signs, sparks and dust are as small and as dim as he is.
- Squash and stretch, bounce: walking, up to 14 % longer along the move (thinner across) and a
  0.8 unit hop per cell (a cell is 8 units: about 1.5 px at the default zoom); stopping, a 12 %
  squash that wobbles out in 0.35 s. A dig hit jolts him 1.2 units towards the block, with a
  12 % squash, for 0.14 s.
- Crossing: two dwarves passing through one cell or swapping two are drawn aside as in 3D
  (`TerrierSim.dwarf_offsets`, a quarter cell at most) and smaller both ways, to 60 % at the full
  offset (`lively::share_size`), so two sharing a cell are two whole smileys side by side, then
  regain their size; at a small zoom pushed further apart with the least size (see the `☺` row).
- Chat: each leans the way the sim has him look (moved 0.7 units, eased in and out; looking east
  or west slanted 0.3 rad, north or south 18 % taller), so face to face they lean in, side by
  side the same way. Each pair shows one sign, a `…` (three round dots: the font's are square)
  or `♪`, so it shows who talks to whom; it fades in and out over 1.3 s, 0.3 to 1.2 s into the
  chat, then every 2.2 to 4.5 s, drawn over the dwarves. An east–west pair's is at half size on
  the border between the two (halfway between where both are drawn), so it never lies on a third
  dwarf's cell. A north–south pair's rims nearly touch there, so theirs goes, from where the map
  shows the other dwarves: above the northern one if the cell north of him is
  on the map and no dwarf outside the pair is drawn within 1.2 cells (centre of the cell he is in,
  start and end of a move) of the sign, else beside the pair at the height of the border between
  them where both cells on that side are on the map and no outsider is within 1.2 cells of the
  sign (east, then west), both at three-quarter size, clear of the rims, so the sign never sits
  next to a dwarf of another pair; else at half size a little east of halfway, in the notch between the rims. While the chat lasts the sign
  keeps its place as long as that place is free, and moves only when it is taken (by that order, never
  back to a better roomy place that has freed up), except the notch, a last resort, which gives way to
  the first roomy place that is free; after the chat it fades where it was. Sparks and dust are
  drawn under the dwarves, so they never hide one.
- Dig sparks: on each hit, 4 sparks (`·`, `'`, `*`, the block's colour whitened) fly from the
  struck face out to either side of the digger, arc and fall (gone in under 0.7 s); on the break 7,
  with the cell's flash (`dig_feel.gd`) and a `░` dust puff of 5 that shows 0.2 s later, as the
  flash fades (it would hide it), then spreads, grows and fades in about 0.45 s.
- Discovery: the cells a found cavern shows on the level appear in a wave from the breach, all
  within 1 s (6 cells a second at least), each flashing as it shows (0.25 s). The map now also
  repaints when a reveal changes no block (the bridge bumps `world_version` on reveals), which a
  found cavern never did before.
- Glow: dwarves on the shown level, queued orders and the hover add light around them like an
  old screen, soft additive sprites (1 cell of radius, so a group of dwarves does not merge into
  a fog) on a canvas item over the map; floors and walls give none. One more canvas item and a 32 px sprite, no post-processing, so it works on Mobile,
  Compatibility and under xvfb.
- Scanlines (F7): one screen row in three darkened by 22 % and a vignette to 50 % in the corners,
  a canvas shader on one rectangle over the view.

## Levels and the order tools

In 3D the whole world shows by default. A tool or L cuts it at the shared level: level `l` shows what a
dwarf standing at height `l` sees, as on the map. Everything above the level is gone (terrain,
ramps, boulders, dig markers, the dwarf when he is higher; trees greyed, below), the blocks the level cuts
(those at height `l`) are capped with a dark top (below), and the floor (height `l - 1`) and
anything lower shows (darkened by depth).
The view goes to the level's height on every change. PgUp / PgDn (T / G) step it, and the column of the ground under the pointer
stays under it (`main.gd` `_hold_column`, `camera_rig.gd` `hold`); with the pointer over the HUD or off the ground the view only glides. Shots: `--level-hold-only`
(`shots/level_hold.gd`, `105*.png`), in no other run. In the whole
world the first press only turns the cut on at the current level. In follow mode (F) the level
follows the dwarf; changing it by hand turns follow off.

- The wall of a room several levels high shows whole behind it, and Dig takes any block of it, whatever the level shown: the one pointed at lights up on
  the wall's side, a click orders it, a drag a rectangle of it over as many levels as it covers; dragged off the wall, it goes on flat, on the level it began on.
  The view then goes to the level of what was ordered (`_go_to`), up or down, so that the way on from it is on that level too. What a wall hides of a
  drag shows through it, fainter. An order in rock over the shown level does not show: it would look given on that level.
  Cancel takes its orders the same way (`tall.rs` `pointed_wall`, `order_markers.gd` `_lay_on_wall`). A block out of a dwarf's reach waits, as any.
- The rock and the walls before a tunnel or a room stay whole, from wherever the camera is: opened on what is behind, they looked split, notched or holed, and the holes
  moved with the view. The contour tells the way, dwarves and stones behind show through hatched (`xray.gd`), and X lowers the walls.
  That rock is pointed at and dug as before. Shots of both: `--tall-walls-only` (`shots/tall_walls.gd`, `112*.png`), in no other run.
- The planning view (`planning.gd`), the 3D view while the room tool or the stairs tool is held: all the colony at once, the land as it is round a pit open on what is dug
  and on the room laid out. It opens on all of it, or round the middle of the view when nothing is dug, on a level a room fits in under the ground; the room laid out keeps clear of the section; the right button dragged goes round it at any angle (Q / E and C still turn by steps), the wheel zooms,
  WASD or the middle button pans. PgUp / PgDn choose the storey the room is drawn on (a grid on its floor, a band of light round the pit), then the room's
  height. X leaves out what is dug over it, but for its outline. A click on a room dug opens it, whatever its level. P puts it off or on, kept from game
  to game. With nothing laid out, Esc or the "Close" button beside the level line puts the room tool down, for the tool and the view there were before (Esc drops a drag first); L leaves it for the level cut, another tool too, the camera back where it was. The room's section stays beside it, and the game is paused while a room is laid out, as before.
  Loose stones, and what lies on the land, are not drawn there, nor trees and boulders, nor their shadows; the land itself is dark and nearly grey, with a pale line where the pit opens in it, so that the eye goes to what is dug. The land is opened by the model's shader
  (`MODEL_ONLY`, `sees_pit`; `pit.rs` is the same test in Rust), the far walls and the bottom are a mesh of their own. A room laid out is shaped there by its grips (`room_grips.gd`, pulled by `_pull_grip` in room_layout.gd): its sides, its ceiling, its level, the top of each way out, and two pills dragged to a wall for one more. The cross on the way in it is given takes that off (`_drop_entry`): it is refused until a ladder or stairs added lead to it, or an access is chosen again. Where each way out comes out is marked and written beside it (`_arrivals`): green, with the outline of the room it joins; red when it stops in the ground. Beside it a card (`room_card.gd`) says its size, the ground left over it, whether it can be and what it takes, and has its access and the buttons that order it, make it fit, drop it or cancel it, as the section does, which stays; a pale dwarf stands in it for scale (`room_ghost.gd`). Stairs have the card too, without the access, in place of their tag. The line at the bottom then says only what the card does not (`_beside_card`). The grips written on stay over the tool bar (`lowest`), and the view brings what is laid out over it too. The nearest room over what is drawn and the nearest under it, dug or ordered, are marked in dashes on its floor, from the pointer on (`planning.gd` `_find_guides`): a side in line with one of theirs is a whole green line. Cards, tags, grips, the section's buttons and the questions asked (`HudStyle.dress_dialog`) are plates, edged in the colour of what they say. Shots: `--room-card-only` (`shots/room_card.gd`, `124*.png`), in no other run. Shots: `--room-grips-only` (`shots/room_grips.gd`, `120*.png`), in no other run. Shots: `--planning-only` (`shots/planning.gd`, `119*.png`), in no other
  run; the other shots and the benches use the room tool in the level cut (`plan_rooms`).
  Stairs are laid out there too: a click on a room dug starts them on its floor, whatever the level shown, elsewhere on the storey. Three grips: their end, pulled
  up or down, all of them up or down, and Turn; dragged, they move. A click in ground nothing is dug in brings them down to the level shown from the surface over it
  (`TerrierSim.stairs_down_to`). A room they lead to is outlined in green and told. The level stays on the ground with the stairs tool, which
  starts there, and goes under it with the room tool (`_sink_level`). Shots: `--stairs-plan-only` (`shots/stairs_plan.gd`, `123*.png`), in no other run.
- The colony as a model (0 over the whole world; 0 again goes back outdoors, a tool to the level cut): all that is dug or known under the ground at
  once, its rooms, stairs and caverns, with who is in them, under the lie of the land as dark blue glass, which never veils them. No tree nor grass shows. A
  room under another is darker, a level at a time, and a pale line ends each floor before the camera and each wall at its top. It draws the same chunks
  (`TerrierView::set_model`, `view3d/shaders.rs` `MODEL_ONLY`: only the sides that face a cell of a 3D texture, `update_model`), the glass a second pass
  (`GLASS_SHADER`). To look only. Shots: `--model-only` (`shots/model.gd`, `111*.png`), in no other run.
- Trees are not cut (`mesher::tree_clip`, `TerrierView.tree_clip`, `tree.gdshader`): a tree
  standing above the level is hidden, as the ground it stands on; one standing on the level or
  under it shows whole, what rises above the cut greyed (desaturated, a little lighter, still lit;
  `above_cut.gdshaderinc`), so outdoors the trees keep their shape. The rule is in the shader (a
  height per tree), so any tree mesh follows it. Underground, the trees on the surface above stand
  above the level: hidden.
- Ghost terrain (F8 or `--ghost-terrain`; a trial, off by default): outdoors (the level at or
  above the surface at the view centre, as the level line says) the terrain above the cut shows as
  a grey ghost, 60 % of its pixels left out in a fixed pattern (`ghost.gdshader`, a second pass on
  the chunk meshes, `TerrierView.set_ghost`), over the caps, which stay; underground, none. It casts
  and receives no shadow and is not picked; a dwarf or an order it hides shows on it as its
  see-through silhouette. It costs a second terrain pass (`shots/outdoor.gd`, `--outdoor-only`).
- Matter of rock and earth (`view3d/shaders.rs` `matter`, in both ground shaders, so outdoors too): no texture, drawn
  from the place in the world: rock in broad beds of large facets, with cracks that come and go (whole, they made
  a mason's wall); earth in uneven layers with grey pebbles (brown ones on straight layers read as knotted
  planks). At 0.4 of it on the floors, where things lie; none on the grass, the ladders and the caps; it fades
  out from afar, where it would be a grain. The facets turn the normal, so the sun and the lamps play on them.
  About 0.1 ms of GPU time at most on an RTX 4070 at 1280 x 720. Shots: `--matter-only` (`shots/matter.gd`, `84*.png`,
  without it then with it, in no other run).
- Under the open sky (`view3d/shaders.rs` `SHARED`, in both ground shaders): the mountain's rock drifts in hue, its beds in
  brightness, and moss grows here and there on its flats (`mountain`), but on no raw floor under a roof (`mesher::SHELTERED_ALPHA`); faint shadows of clouds cross the country with
  the wind (`clouds.gdshaderinc`: in the cut well under a level's step, so they are not read as a hollow; still while paused or
  with `--no-wind`, where they lie); the turf over the side of a grass block hangs in blades of uneven length over
  its earth (`bare`, on the faces the mesher marks `FRINGE`), a plain edge from afar. Where turf meets bare ground at
  its height (dug earth, the mountain's rock), it grows over the edge in a wavy border of blades with a thin shade
  under it (`mesher/borders.rs` `add_overgrown_edges`), or dug earth lay in the meadow as tiles cut with a ruler.
- The cut mass round the rooms (`view3d/shaders.rs` `mass`, in the caps' shader) is sawn rock in cracked blocks, or earth with
  clods and pebbles, in broad patches a little lighter and darker, which alone are left from afar. It stays as dark as
  its colour (`cut_style::CAP_EARTH`, `CAP_ROCK`), so that what is dug stands out: `readability.gd` measures it.
- A hill's top in the cut is tufted turf (`view3d/shaders.rs` `sward`) that grows in blades over the mass beside it, up to
  about half a block (`mesher/borders.rs` `build_fringes`): square by square, its outline was a flight of steps.
  Earth runs over the edge of rock the same way, without blades.
- The meadow and its slopes have the same tufts, fainter (`view3d/shaders.rs` `lawn`), in the whole world and in the cut.
- Day and night (`daylight.gd`, main.gd `_light_hour`): a day is 9,000 ticks, 15 minutes at normal speed (`crates/sim/src/day.rs`: told from the game's
  tick, so it is saved with it; no rule of the game depends on it yet), and a new game starts at 8. `HOURS` has the sun, the ambient light, the sky,
  the mist, the dew and the fireflies hour by hour: a pink dawn with a thin mist on the meadow (`mist.gdshader`, four sheets), lilac shades and dew that
  glints from near, a fresh morning, clouds whose shadows cross the noon (`clouds.gdshaderinc`, `cloud_shade`; on the trees too, and fainter in the cut,
  `CUT_CLOUD`), pollen in the afternoon and in the evening a few leaves off the round trees (`motes.gdshader`), blue shades, a violet dusk, a blue night only
  just seen, with fireflies (`firefly.gdshader`). What moment it is stands
  at the top left (`sky_clock.gd`), the hour in its tooltip. The sun turns with the hour in the whole world; in the cut and the planning view it stays that of
  noon and what is out of doors is darkened instead (`TerrierView.set_sky`), as what is underground has no hour. At night the engine's light stays up
  in the whole world too, and the ground, the trees and the dwarves are darkened (`outdoors`, `open_light`), so that a lamp's light shows on the
  dwarves. Out of doors the dwarves light their lamps as it gets dark, one after the other (`DwarfView.dusk`), a hand to the hat when it is free
  (`Gestures.light_up`), and see by them in their own view, which has the mist from inside.
  `--hour=23` holds the hour; the shots and the benches are at noon. No cost to speak of: GPU time 1.1 to 1.4 ms at any hour over the whole world at
  2560 x 1440 (RTX 4070). Shots: `--hours-only` (`shots/hours.gd`, `126*.png`, in no other run).
- A click on a torch, in the level cut with no tool in hand (0), puts it out, one more lights it again (main.gd `torch_at`, `switch_torch`;
  `Sim::light_torch`, saved with the wall's block). The line under the level says so when the pointer is on one.
- A dwarf followed in the whole world who goes under ground takes the view with him, cut at his level, and back up when he comes out
  (main.gd `_dive`); a cut the player chose himself stays.
- Lamps on the hats (F9 or `--no-lamps`; a trial, on by default): in the level cut, what is dug with ground
  over it keeps only `cut_style::GLOOM` of the day's light (its walls turned away from the sun `GLOOM_LEE` more:
  they were black), and the hard hat's lamp of each dwarf awake
  there, on the shown level, lights the floors and walls ahead of him (`main.gd` `_shine`, `DwarfView.lamp`), where his
  head is turned; the glow on its glass is drawn before the hat, or behind it when he looks away (`_place_glow`).
  No engine light: Mobile takes 8 per mesh, and a chunk is one mesh. The cut shader adds up to
  `cut_style::LAMPS` (40) of them itself, the level's torches after them, only on covered pixels in reach, and walks the level's blocks
  (`TerrierView.update_solid`, a texel a column) from the pixel to the lamp, so a wall stops the light.
  A dwarf puts his lamp out where a torch in sight lights him (`TerrierView.torch_lit`,
  `cut_style::TORCH_LIT`), or the day (`DAY_LIT`), and anywhere in a room with torches, up to 10 steps from one (`torch_room.rs`;
  a room ends at its doors), or he would dazzle the others for nothing.
  The day comes in through what is open to the sky (`crates/gd/src/daylight.rs`): down a ladder's hole or a shaft it keeps
  0.82 of itself a level, nearly all in a wide pit, and 0.74 from a cell to the next out of the sky's sight, round corners
  too, so a room is light by its ladder and dark at its end, a tunnel by its mouth. When a block is dug or laid, worked out again only in
  the columns within `REACH` (13) of it; for the whole world when that is another one, or its highest block is higher or lower than before. The shader
  has the shown level's (`day`, a texel a column).
  A torch's light dances a little (`cut_style::dance`: its strength, and how far its flame leans) and the dwarves
  cast their shadows in it (`TerrierView.set_figures`, the shader's `past_figures`): no shadow map, each dwarf is an
  upright board facing the flame, on which the shader draws his trunk, head, hat and limbs from where his bones
  are (`DwarfView.figure`), so his shadow moves as he does, on the floors and up the walls, softer farther from him. 24 dwarves in one room lit by torches: 0.27 ms of GPU time, 0.20 without shadows (RTX 4070 at 1280 x 720).
  It is cast from `SHADOW_FROM` over the floor, higher than the flame, or it would have no end. The flame itself moves in the shader (`flicker`),
  and is left out on a full wall with its back to the camera (`turned_away`), over whose top only its tip came. All hold still
  while paused.
  Past a corner the light ends softly (`seen`: a lamp has a width). What a dwarf holds is in his shadow too.
  Dwarves, what lies there, chips and dust take the light of where they are (`TerrierView.figure_fade_at`,
  `cut_style::figure_light`: the same sum, on the CPU, one factor each; the items' every `RELIGHT_EVERY`), but never as
  dark as the ground, to stay easy to read; the caps keep the even light. Under a stone, a crate or a pile of logs
  the sun does not reach, a soft dark disc (`ground_items.gd` `_ground_items`), without which it seemed to float; a little fainter in the sun,
  whose shadow falls behind it. On an RTX 4070 at 1280 x 720, GPU
  time 0.22 ms with 3 lamps and 0.63 with 40 in one room (0.2 without any). Shots: `--lamps-only`
  (`shots/lamps.gd`, `83*.png`, in no other run).
- A crown between the camera and a dwarf, an item or an order in sight (`TerrierView.is_out_of_sight`:
  nothing under the shown floor or the ground) is thinned (`tree_crowns.gd`
  `_thin_crowns`: 60 % of its pixels left out in a fixed pattern, its shadow whole), so the player
  sees who chops under it and what lies there. Only when its leaves are on the line from the
  thing to the camera (`Props.crown_meets`; a dwarf's head, the middle of a crate): a tree
  beside it stays whole.
- The cut is at `l + 0.999` (`mesher::CUT_HEIGHT`), drawn lower with low walls (X, see
  "Tools in 3D"); what follows is with full walls, as tall as the
  dwarves (just under 1: at exactly 1 the caps fought with the cut blocks' own tops). From the
  isometric camera a wall hides the floor behind it (all of a one-wide tunnel's floor); what it
  hides of a dwarf (his ground ring too), a stone or an order marker's top shows through it as a
  hatched silhouette, a dwarf in his map colour (`xray.gd`, `xray.gdshader`: a second pass drawn
  only where the object is hidden, never over a dwarf or a stone that shows, nor a tuft of grass or what else is wild: `view3d.rs` `WILD_STENCIL`). In the whole world a
  tree, a slope or a cliff in front is seen through the same way, but not the ground over a dwarf, a stone or an order
  (`slice::buried`, from `TerrierView.roofs`): a digger levels down, drawn over the grass, read as
  standing on it, and trees thinned for him; the journal and the level cut tell of him. In level mode
  what is under the level's floor stays hidden, a dwarf with all he holds by where his feet are
  (and a pickaxe swung up through a low wall's top is not drawn that long: `dwarf_view.gd` `_keep_under_cut`). The floor itself does not show through. The
  level's own ramps are not cut: their low end is on the level's floor and they lead up out of
  it, so they stand whole, up to the level above, uncapped (the chunk meshes flag a ramp's faces
  in UV.y and the cut shader keeps those of the shown level; where a cut cube beside the ramp hid
  one of its sides or its high end, `mesher::build_caps` adds that face above the cut). The
  hover's wedge and a queued ramp order's follow the same rule.
- No remesh on a level change. The chunk meshes carry each vertex's block height (UV.x); in level
  mode they draw with one shader material (`view3d/shaders.rs` `CUT_SHADER`) that collapses blocks above
  the level and discards fragments above the cut; the chunks wholly above it are hidden (`show_chunks`), but
  with the ghost terrain, which draws them. The caps are one mesh per tile of
  the map (`mesher::build_caps`), one extra draw call each (plus its shadow). Those of the last 4 levels left are
  kept and put back when one is shown again, but for the tiles where something changed since (`turn_cut`): 1 to
  1.6 MB a level at 128 by 128. `--caps-only` (`shots/caps.gd`, no shot, in no other run) checks that they are those made all anew. In the whole world the chunks draw with `WHOLE_SHADER`.

The whole world's look (`crates/gd/src/meadow_style.rs`): at its blocks' own light green, the flat
ground, the slopes and the trees ran together. The grass is deeper (`MEADOW`) and drifts between
two greens (`TINTS`); its slopes are darker than any flat ground, whichever way they face (`SLOPE`);
it gets lighter level by level (`RISE`, from the land's median height, so a plateau on one side does
not darken the plain); faint tile lines on the flat tops (`GRID`). The crowns are darker than their
models (`Props.CROWN_SHADE`), in the level cut too. The trunks spread at the foot and have plates of bark,
drawn by the shader (`tree.gdshaderinc`, `bark`), less orange than their models' (`Props.BARK_HUE`), or they
read as dug earth. The sun is strong and the ambient light low
(`sun.tscn`, `environment.tres`), but for the level cut, whose pale floors it washed out
(`main.gd` `CUT_SUN`). A step of the country, over grass or in a column nobody dug, is green all over (`mesher::is_bank`): of
bare earth, the corner between two slopes read as a hole and the mountain was spotted with brown. Where a step is two blocks high, the earth under
its turf is green too. Only under the open sky: the walls of a room dug under a hill are earth. Brown sides mean someone dug.
Rock and earth turned away from the sun are lifted and warmed (`LEE`): under the blue sky alone, half the turns of the
camera showed cliffs in navy blue.

A grass ramp and the angles between two are drawn as one rounded bank (`World::bank`, `world::bank_height`,
`mesher::add_bank`), darkest where it is steepest (`BANK_STEEP`): wedge by wedge, corners were a clutter of triangles. Between a
straight slope and a round one (`BANK_ROUND`). Only where a ramp leads up: a step without one is a wall, for a slope that nobody
can climb would lie. Looks and feet only, the rules know wedges. Shots 109: `--meadow-only --world=128 --calm-land` (`shots/meadow.gd`).

The sun's shadows: an orthogonal camera's far plane bounds Godot's shadow map, whatever the sun's own distance, so `_fit_shadows`
sets both planes to what is on screen (`TerrierSim.view_depths`), about 36 m deep instead of 360 in a usual view: some ten times finer
for the same 4096 px. The sun stands high and aside of the camera (`main.tscn`): lower, a crown's shadow lay apart from its tree and seemed to float.

The leafy trees and the bushes are tufts with ragged rims over a dark heart (`tools/blender/make_trees.py`, `wild.rs` `tuft`), light
above and dark below; as balls of facets they read as green balloons. A crown is narrowed where another tree is
near (`tree_crowns.gd` `_tree_room`, `Props.CROWN_NARROW`): two cells apart, they went through each other.

The cut's look (`crates/gd/src/cut_style.rs`; not the whole world's, L off, nor the 2D map's):

- neighbouring greens, the hills the deeper: the grass of the floors is a little paler and greyer
  (`cut_style::MEADOW`), the level's own slopes softer than their own green (`HILL`; at its full hue
  they caught the eye before the dwarves and the orders), a hill's top (a grass block with
  nothing over it, `mesher::is_turf`) a little deeper than the floors (`CAP_TURF`), its tile lines as faint as the floors', bordered by a
  dark green line (`TURF_EDGE`), with the contour only along what is dug in it. All one green, before, floors,
  slopes, tops and trees ran together; dark tops on pale floors, after, were too hard on the eye. Brown means ground goes on above: with every cap brown, a
  low hill read as a field of soil or a pit. But only a hill has a green top (`hills.rs`): a patch no wider than the meadow it stands on. One level under
  the meadow, the whole country is such a patch: it is cut in brown, or a stairwell seemed to go down through a lawn. Under the land's middle height a turf cap is darker (`HOLLOW`): a hollow
  of the country, seen from a room, was the brightest thing on screen. Trees are a little greyer too (`tree.gdshaderinc`)
  and the sun's shadows lighter (`main.gd` `CUT_SHADOW`; over the whole world a little, `WHOLE_SHADOW`).
- the grass drifts between two close greens, a warmer and a cooler, in broad patches (`cut_style::TINTS`,
  `TINT_PATCHES`; the floors, the slopes and the hills' tops alike), in hue and hardly in brightness: brightness
  tells the hollows.
- tile lines: hardly any on the meadow (7 % darker, `cut_style::MEADOW_GRID`), 16 % on the other floors and the hills'
  tops, and 30 % more on every ground round the pointer, fading out over 5 blocks (`POINTER_GRID`, `POINTER_REACH`,
  `TerrierView.set_pointer`; not over the HUD), so the cells count where one aims and the country stays calm.
- tufts of grass (`crates/gd/src/grass.rs`): a few low blades on about one meadow cell in seven, in
  patches, a little greener and darker than the ground, and now and then a pale flower. They give the
  scale and show the ground nobody touched. On the floors only (not on the hills cut by the level), fixed by the place,
  part of no rule. A tuft goes with its block; it does not show in a cell with an order, a stockpile or
  an item on the ground's top (`TerrierView::update_mown`), nor from so far that a cell is under 14 px. One
  mesh a chunk, built with it, casting no shadow; in the whole world too.
- what else is wild on the meadow (`crates/gd/src/wild.rs`), by the tufts' rules and in their mesh: bushes and
  clumps of flowers in patches (one kind of flower to a patch), and rarer flat mossy stones and old grey stumps.
  Looks only: nothing in the game counts them, dwarves walk through, and a cell with an order, a stockpile or
  an item is bare. At most 0.42 block high, greener and lower than boulders and dug stones; no bush or stump beside
  a ramp or a ladder. Seen until a cell is under 9 px. Under 0.1 ms of GPU time on an RTX 4070
  (shots 85, `--wild-only`).
- wind (`godot/wind.gdshaderinc`, `main.gd` `set_wind`; `--no-wind` for none): a light breeze whose gusts cross
  the country, in the trees (a third of what they first did and slower than the grass: trunk and crown lean together, the leaves stir, their shadows follow), the grass, the
  flowers and, less, the bushes; stones and stumps keep still (`wild::STILL`). It blows on game time: paused, all
  holds still. Drawn only: a tree picked, felled or cut by the level is where it stands. No cost to be measured
  (under 0.05 ms of GPU time on an RTX 4070).
- dark caps and a contour: every other cap in a dark tint of its material, brown for earth (under grass
  too, so no cap reads as grass), grey for rock (`cut_style::cap_color`), under faint tile lines
  (30 % darker, `cut_style::CAP_GRID`), so the mass reads as solid ground whose cells can be counted
  before digging; one near-black for every material, before, read as a pit. The two are as bright as
  that one was: the floors stand out as much (`shots/readability.gd`). And a
  contour (0.1 block wide, about 2 px) on each cap along every side that borders open space at
  the level, plus a square in a room's inner corner: white and straight on a smoothed block (`RIM`), dull, brown
  or grey, and broken along its inner side on a raw one (`raw_rim`, `CHIPS`; the same white on both, before, hid which
  was which); a corner's is that of the walls that meet there. A cube beside a ramp rising along it gets
  it only along the ramp's lower `CUT_HEIGHT` (where its slope is under the cut); none towards a
  ramp's high end, nor along a hill's slope (a grass ramp not cut in between two blocks,
  beside earth: `Layer::is_hillside`; rock over a slope keeps it), where it broke into dashes. The
  contour is part of the cap meshes, lifted 0.003 over the caps (`mesher::RIM_LIFT`), so caps stay
  one draw call per tile. Their material (`view3d/shaders.rs` `CAP_SHADER`) is the chunks' plain one with the tile
  lines and receiving no shadow: nothing above the
  cut is left to cast one, and the caps' own shadow banded them across the screen at a shadow
  split.
- the floor grid, the depth steps and the depth badges below.

Under its turf a grass block is earth, in the whole world too: its sides are brown (dirt's colour)
with a green edge along the top (`mesher::TURF`, 0.15 block; none where a block lies on it), so a
corridor dug in a hill reads as dug. A ramp's sides, and what shows of a block's side beside a ramp,
stay green: brown there spotted every slope. On grass they are as bright as the turf, evenly
(`mesher::FLANK`): darkened, the sides of slopes going down away from the camera read as holes.

The floor grid and depth steps are in the chunks' cut shader (`view3d/shaders.rs` `CUT_SHADER`, level
mode only): faint tile lines (above; about 2 px, from the world position) on the tops of
the blocks at and under the level's floor, and under that floor a fade by steps, so one, two and
three or more levels down read apart: 78, 60 and 45 % of the perceived brightness, the deepest
step also cooled (less red and green), walls going from step to step (`cut_style::depth_factor`
and its constants, which the shader gets as uniforms). It only ever darkens: every factor is at
most 1, and the specular reflection fades with it (left alone, the sky's reflection lifted the
darkened floors into a pale haze, which is why the first version's fade, which also greyed the
colours, read lighter than the floor). Ground under the open sky where nobody dug takes one clear step, 89 %
and a little cooler, so a hollow of the meadow shows, then hardly fades: 86 and 84 %
(`cut_style::OPEN_STEPS`, `OPEN_COOL`). Before, from a few levels up, the whole country
was as dark as the bottom of a shaft. A column is dug once its ground is lower than when the game
began (`TerrierSim` `grounds`, the green of `TerrierView.roofs`); its hole, and what lies under any ground, keep the full steps.
Boulders, dwarves, what they carry and items fade as the ground they are on (`TerrierView.fade_at`),
dwarves and items never under 53 % (`figure_fade_at`; at the deepest step they were black shapes):
an overlay material multiplying what is drawn (`main.gd` `_fade_overlay`, `dwarf_view.gd` `_darken`;
`set_fade`: the Mobile renderer halves it, so it is given twice), the
items by their instances' colours (`_refresh_items`). A dwarf's ring does not, so he is found at
once. Trees fade in their shader by height, as open ground does, each
part as deep as it is (`tree.gdshader`, the factors from `TerrierView.open_fade_color`). Each hollow (open cells side by side whose bottom is under
the level's floor) at least three levels deep, counted from the level, gets one depth badge,
`↓3`, over its deepest cell nearest the middle of its deepest cells (`mesher::deep_openings`):
white on a dark backing, drawn over everything. The world's outer sides take no fade: they sink into the
sky's colour towards their foot, in the whole world too (`view3d/shaders.rs` `misty`). One and two levels down read by the fade's steps
and get none; past three the fade stops changing, and the bottom of a narrow shaft cannot be seen.

Levels are named from the meadow, 0: `+4` in the hills, `−3` three levels under the grass, the same number everywhere (`sim::level`; the meadow is
the commonest ground in the lower half of the heights, before anything was dug). Inside, and in what this file says of the check scenes,
they count from the bottom of the world.

In A and B the level line also says where the level is against the surface at the view centre,
`Level −3 · 7 below the surface` (nothing more under the meadow, where the level says it; `surface level` at it,
`2 above the surface` over it). The view centre is the camera's look-at point, so the dwarf's
column in follow mode: the number answers "how deep is what I look at", and it changes as the
view pans from the meadow to the mountain. The surface there is the
highest of the surface levels (the level just above a column's highest block,
`World::surface_level`) of the column and the eight around it, so a dug hole, shaft or ladder does
not read as the surface; under a hill or the mountain it is its top. Under the
mini-map, the side view (`side_view.gd`, `side.rs`) shows the whole colony from the side: all that is dug or ordered dug, however
far before or behind, over the ground of the row the 3D view looks at, higher ground behind in grey green; the dwarves, the levels'
numbers and the one shown lit. It looks to the quarter
nearest the 3D view's and keeps it at a corner (`TURN_AT`), its letters at the top corners; an eye shows where the 3D view is seen from. A click goes to a level, and to the room there if there is one;
the wheel goes a level up or down. While a room is laid out its section takes that place. Shots: `--side-view-only` (`121*.png`), in no other run. The help and level line sit on opaque dark panels. The 2D map's
line is unchanged.

The tools, in the tool bar's order (their keys: see "Tool bar";
`Tool::ALL` in `crates/gd/src/tool.rs`):

- 1 Dig: a wall of the shown level becomes air. Never the ground underfoot: a stray click there would
  drop a level.
- 2 Dig down: a floor block with open air above it, seen under the shown level, becomes air. Never a wall.
  Each refuses the other's blocks, on the map as in 3D, before the click (the hover grey, the level line "Can't
  dig: this is the floor, Dig down (2) takes it"), and a drag stays on its tool's level wherever it was
  begun: Dig's on the shown one, Dig down's on the floor under it (`Tool::wrong_level`, `drag_level`; a rule of the
  pointer only: the sim takes either order on either block). A mound rising on the shown level is a wall.
- 3 Stairs: a click places them on the floor pointed at, going down, or in a wall of the level, going up; PgDn / PgUp (G / T) then say how far
  they go, a level at a time, down below their start and up above it, while the shown level stays; R puts them in the next place there is
  round their start; a click on another cell moves them there, Enter or their button orders them (no click does), Esc or a right click drops them. A click beside stairs ordered already, and opened, leaves them as they are and lays out others there. The game is paused meanwhile, as for a room.
  All of them is drawn through the ground, the cell they lead to in yellow, with a tag at their end (`stairs_tag.gd`): "Down 4 levels: 7 → 3", "10 blocks to
  dig". Too far, they are red, with the blocks that stop them and why, "6 at most here: the bottom of the world"; Enter then takes them as far as they can go.
  The section beside shows them too (`section_view.gd`): their end is pulled there with the mouse, or the wheel turned.
  One level is a ramp: down, a floor block becomes a ramp of its material, its high end on the dwarf's side; up, a wall at his feet becomes a ramp rising away
  from him, and the block above it is cleared in the same job (headroom). At the foot of a step to another floor, a level up, they
  are laid on the cell pointed at, with a stone, and so are they at the head of a flight that comes up to that step (`tool::links`, `OrderKind::Build`; the tag says when there is none left), and R carves them in the step instead; from its top, they are
  carved in it, going down. Two levels or more, 39 at most, are a spiral of 2 by 2 cells, the stairwell of the room tool, dug and
  changed as one: its tag, or a click on it with this tool, opens it again.
  Under ground, "Up to the surface" on their card, or Home, leads them out: from their cell, or the nearest of its level they can go up from (by a wall: over the middle of
  a room there is only air), as many levels as it takes (`TerrierSim.stairs_to_surface`); moved by a click, they still go there.
  Rules: `crates/gd/src/stairs.rs` (`TerrierSim.check_stairs`, `order_stairs`), places: `tool::flights`, `tool::wells`. Shots: `--stairs-only` (`shots/stairs.gd`, `113*.png`, in no other run).
- 5 Ladder: a click places a ladder on the cell (the HUD: "Ladder · level 7: PgDn / PgUp to set
  the depth"), PgDn / PgUp take it down or up to the shown level ("Ladder · level 7 → 3 · 4
  levels"), the next click orders it; Esc or a right click drops it ("Ladder dropped"), as does
  a change of tool or view. It is no drag: a level change sets its depth. The hover is yellow
  where one can be placed (below).
- 6 Fell: a click on the ground a tree stands on (on the map, the tree's cell) orders the tree
  felled; a drag orders every tree in the rectangle (below). A dwarf walks next to it and chops it
  down like a dig, `FELL_HITS` hits (see "Rules in this version", felling); the tree goes, its cell
  is ordinary ground, and its logs lie there. Refused where there is no tree ("no tree to fell
  there"); a tree no dwarf can reach yet is ordered and waits, as a dig does (see the drags
  below). The cancel tool takes it off, as a dig.
- U Fill (`Sim::order_fill`, `crates/sim/src/sim/fill.rs`): a stone laid by a dwarf, one each. On a hole in the shown level's floor, however deep, it gives that
  floor back; on a floor, it puts a block on it. A drag begun over a hole takes the holes of its rectangle only, one begun on a floor the
  cells whose floor is whole. In 3D a hole is pointed at by its opening (`slice::pointed_hole`). The line counts the stones, and says when there are too few: the
  orders wait for rock to be dug. A drag's are cancelled as one, and laid from a hole's edge inward, from a floor's far end
  back. Refused: a block there already, no rock beside it or under it, a ladder's way, or a dwarf cut off (then none of the drag is
  ordered). It is rock again, and can be dug. Shots: `--fill-only` (`shots/fill.gd`, `103*.png`), in no other run.
- 7 Stockpile: press on a floor, drag, release: the rectangle between the cells on the two blocks
  picked, on the first one's level, becomes stockpile where it is known flat floor (the rest is
  skipped); while dragging, a rectangle shows it (on the map in the stockpile's mauve with a light
  edge, in 3D yellow). A drag that starts on a stockpile cell takes the rectangle's stockpile
  cells out instead (while dragging, on the map a dark veil with a grey edge, in 3D grey-blue):
  the cancel tool takes off orders only, and this needs no other key. The HUD says how many
  cells were laid out or taken out, or, when none could be, "Stockpile dropped:" and why
  (`StockpileError`, the first corner's reason). The hover is yellow where a drag may start.
- 8 Smooth: a drag over a room, begun on its floor or a wall, orders each wall of the shown level in it,
  and each of its floors under a roof, that is not smooth yet; a click, the wall or floor clicked. The HUD counts
  both: "Smooth: 6 × 6, 16 walls and 16 floors to smooth", "Smooth ordered on 16 walls and 16 floors". Refused on
  what is no wall of a room ("smoothing takes a wall, with open ground beside it"), no floor under a roof, or is
  smooth already. The wall of a room several levels high is taken up to its ceiling, pointed at anywhere on its height; it is marked on the side
  that shows (`TerrierView.wall_shown`). A dwarf works it with his pickaxe, `SMOOTH_HITS` hits, and
  hangs a torch now and then (see "Rules in this version", smoothing).
- 9 Cancel: a click takes off the orders the map shows in the cell, on the shown level (its
  orange, or a ladder's sign still to dig there); a drag those in the rectangle, the preview a dark
  veil around them, as the stockpile's taking out, the HUD counting them ("Cancel: 4 × 4, 16
  orders to cancel"), then "Cancelled 16 orders", or "Can't cancel: no order here". Waiting or
  not, taken or not: a dwarf walking to a cancelled block, or digging it, drops it at once (the
  hits done are lost, the block stays as it is), and goes on to other work. One step of a ladder
  cancels the whole ladder still to dig: its levels not carved yet, and the dig over its top, so no
  half ladder is left that leads nowhere; the levels already carved stay (`Sim::cancel`,
  `crates/sim/tests/waiting.rs`). No undo.

In 3D a drag's second corner (stockpile or dig tool) is, over a block above the first one's level
(a cliff face, a rise), that block's column, as it is over a block of that level when the drag was
pressed on a side face (a drag along a wall's faces); otherwise it is the cell under the cursor on
the horizontal plane through the press point (for a press on a top, that top as drawn), not the
block the cursor ray meets: past that plane (ground dipping a level, a slope, a cliff's rock under
the ground at its foot) that block lies a row or more aside, and a drag along a row gave a
rectangle two rows wide (`_drag_end` in `main.gd`). A wall that steps back (a concave corner)
still gives a wider rectangle when the drag follows it: a rectangle cannot follow it.

What an area order leaves out because something stands on it (a tree, a boulder, a ramp or a ladder,
`crates/gd/src/blocked.rs`) is marked, as the level cut often hides the thing itself: while dragging, a red tile
with its icon on the block (`main.gd` `_show_blocked`; a red cell with its sign on the map), and the readout
says "8 blocks to dig, 1 under a tree"; the order's message says why, "Dig ordered on 8 of 9 blocks: a tree
stands on 1", and the marks stay 4 s (`BLOCKED_TIME`), or until the level changes or another drag starts. A
click refused for the same reason marks its block too. Blocks already dug or ordered are not marked. Nobody
fells the tree by himself: that is the player's order. Shots: `--blocked-only` (`shots/blocked.gd`,
`80*.png`, in no other run).

Dig, Dig down, Fell and Smooth also take a drag: press on a block, drag, release on another: the tool's order
goes on every block of the rectangle between the two, on the first one's level, that the sim
accepts as an area (`Sim::order_area`, through `TerrierSim::order_area`); the others are skipped,
with no message each (but see below: something in the way). A block a click would take is taken; so is one no dwarf can reach now that
a dwarf can reach once the rectangle's other blocks and the orders already queued are dug, so a
room drawn into a rock face is ordered whole in one drag and dug from its face inward. A block
that stays out of reach even then is ordered too and waits for a way in, as a click on a block
out of reach is (`DigError::refuses`: "no dwarf can reach it" refuses nothing): so a room drawn in
the rock before its entrance (or beyond a chasm) is ordered whole, nothing of it is dug, and once
the player orders its entrance, or anything else opens a way to it (a ramp, a ladder), it is dug
by the usual rules (`crates/sim/tests/waiting.rs`). The sim takes them in waves: first what a click takes now, then, on the world
as the colony knows it with every queued order done, each block left out whose cells around it a
dwarf's region reaches there and that passes the trap rule there, again with those done, until a
wave takes none, then last the blocks still out of reach (about 2.5 ms for a 20 by 20 room into a
face, 0.8 ms for one with no way in: the two `_area_tick_timing_50_dwarves` of "Performance", release build, 31 Dec 2026). The trap rule holds for an order out of
reach as for any (checked when given, when taken and at its last hit); a click on a block out of
reach is refused at once, as the drag leaves it out, when it would trap a dwarf once a dwarf can
reach it, with every queued order done (`Sim::check_order`: "a dwarf would be cut off from
ground he can reach now"). Ordered before its way in is, it is checked when a dwarf takes it. It reads the unknown as the rock it looks like, as a click does, so the count tells
nothing about what is hidden; a cavern the digging opens shows as any cavern does, and an order
on a block it turns out to be open space fails ("nothing to dig there"). A block waiting this way
is a queued task like any other (its marker shows; on the map an unknown one is a blank orange
cell), kept however long it waits and saved with the game: no dwarf takes it until a block next to
it is dug, and it costs idle dwarves no plan and no path search per tick (`assign` skips tasks
next to no region a dwarf walks in, a dozen cell lookups each in the cached regions); they go on to
other work, hauls and free time ("no task he can reach"). The hover line over it says so: "Dig:
rock wall on this level, ordered, waiting: no way in yet"; over a block not ordered yet whose
order would wait, "…, no way in yet: the order would wait" (the hover stays yellow: it is given). With Dig a drag
orders the walls on the level, with Dig down the floor blocks under it. While dragging,
once the cursor has left the first block, a rectangle shows the blocks the order would take, in
the orders' orange (on the map their fill with a light edge; in 3D a translucent box over the
blocks, a deeper orange than the queued markers, with a strong edge, cut like the hover box:
`drag_box.gdshader`): the box around them, asked of the sim without ordering (`TerrierSim.check_area`,
again when the rectangle, a block, the items or the orders change), so air or refused blocks at its edges are left out; when
there are none, the whole rectangle veiled on the map, grey-blue in 3D. The HUD says the
rectangle's size and that count while dragging: "Dig: 1 × 4, 4 blocks to dig", or "Dig: 5 × 1,
nothing to dig here". Like the count on release, it reads the unknown as the rock it looks like.
The HUD says how many blocks were ordered, "of" how many when some were skipped, or, when none
could be, "Can't dig:" and the first block's reason. A release on the block pressed is a click:
the order there, as before. A drag over queued blocks skips them, as a click on one refuses it
("already ordered"); the cancel tool takes them off. A drag under way is dropped, with no order, when the view,
the level, the level cut or the tool changes, on Esc, or when it is
released over the HUD, the mini-map too; the HUD says so ("Drag cancelled", "Nothing ordered:
released over a panel"). The stairs take no drag: a click places them. Fell's drag takes the trees the map shows in the rectangle's columns at the shown
level (on it or below it, as their `♣` or trunk `○` is drawn), whatever their height; one no dwarf can reach is
ordered and waits, and the HUD counts trees: "Fell: 4 × 3, 5 trees to fell", "Fell: 2 × 2, nothing to fell
here", "Fell ordered on 5 trees". Dwarves spread over such an area by the usual assignment, each on his own block
(`several_dwarves_dig_an_ordered_area_at_once` in `crates/sim/tests/scenarios.rs`: a 4 by 3
rock outcrop, 460 ticks for one dwarf, 180 for three digging at once, 189 for four;
`a_room_dragged_into_a_rock_face_is_ordered_and_dug_whole`: a 3 by 3 room into a cliff, 359 ticks
for one, 165 for three or four, and a 5 wide, 4 deep one, 788 for one, 330 for three, 242 for
four).

Ladder (the ladder tool): a ladder block (`Shape::Ladder`, `Block::ladder`), one cell stacked over
several levels: a dwarf moves in place, one level a move, to the ladder block above or below
(`MoveKind::LadderUp`, `LadderDown`, `LADDER_STEP_TICKS` 12 both ways at either pace; the
cheapest route by `MoveKind::cost` picks it over a longer way round by ramps). A ladder block
rests on a cube or another ladder block (`World::set` panics on taking its support away); the
air over the top one is where it leads. A level of it is the top (`↓` on the map, it leads
down), the middle (`↕`) or the foot (`↑`), on a grey-blue fill. The hover line names it and,
as a ladder takes no order, says the tool's refusal as a click would ("Can't dig: a ladder passes
there (ladder in rock on this level, block …)", "…, its top" over its top block). A dwarf on a
ladder's cell hides its sign, as he does a ramp's or an item's, and the cell keeps the ladder's
grey-blue fill. In 3D a ladder cell is an open shaft, uncapped by the level cut and outlined by
the cut's contour like any open cell, with a wooden ladder up it (`mesher::add_ladder`): two
light oak rails (`LADDER_RAIL_WOOD`, 0.45 m apart, wider than the dwarf's shoulders so they show
on both sides of a climber) and eight paler rungs a level (`RUNG_WOOD`, a step of 1/8 m, under
the dwarf's knee), both lighter than dirt and warmer than rock, against one wall of the shaft
from its foot to its top, where its rails stick out 0.45 over the way out, so the mouth shows
from the surface. The level cut draws the ladder going up out of the shown level whole over the
cut, as the level's ramps (`mesher::build_ladder_exits`, with the caps), so a dwarf climbing out
of the level is drawn on a ladder, and a white rim outlines the way out's floor edges where the
ground around is open. Beside each ladder it shows, the cut puts the map's sign (`↓ ↕ ↑`, light on
grey-blue; `mesher::ladder_marks`), a badge 1.3 blocks from the shaft on the side of the ladder's wall, so off the ladder and a dwarf on
it, facing the camera and drawn over everything (it and the depth badges keep their size on screen from near,
`TerrierView.size_badges`: full size, it hid the dwarf beside it): from above a ladder is a dark hole, and from the
other angles a slope or a wall may hide most of it (`tools_3d.gd`, `76*.png`). The whole world has
none. The wall is the ladder's own, fixed when it is ordered and saved with its
blocks and orders (`Shape::Ladder(Dir)`, `OrderKind::Ladder(Dir)`): the side with a cube beside
the ladder's cells on the most of its levels, ties going east, north, south, west (east and north
are the far sides from the starting camera, so it shows down the shaft;
`sim::ladder_wall_for`), or the wall of the ladder or ladder order it continues. Whatever is dug
later, a room beside it or the rock behind it, it stays on that wall. A dwarf on it faces it and
is drawn against it (see "Dwarf model"). From a camera turned so its wall is near, the shaft's
near rim hides the ladder of the level shown; the level's ladder over the cut still shows, from
behind (its rails' backs are drawn). Placed on a cell of
level `a` and the map shown at `b`, the ladder links the two (`tool::ladder_levels`,
`sim::ladder_steps`): down, the cell's block dug when solid, then each block under it carved
into a ladder block (`OrderKind::Ladder`, a dig task: a rock block gives its stone), down to
`b`; up, the cell and the blocks over it carved, then the block over the top dug when solid
(the way out); an open floor is not carved upward ("nothing to dig there"). Every level but the
first is worked from the one before it, so no dwarf can reach it now: as for an area, such a level
passes the trap rule once every queued order, the ladder's earlier levels included, is dug, if a
dwarf can reach it then, and is ordered to wait if not (a ladder from a cell nobody reaches yet
waits whole) (`Sim::order_ladder`, `order_area`'s rule); the ladder stops at its first level refused,
for any reason a click gives, the levels before it ordered, none after
(`crates/sim/tests/ladder.rs`); when not one level passes, nothing is ordered, not the dig at its
end either. A level needs something solid under it (a cube or a ladder level): the ladder tool
says where that fails by the level's number, as the HUD names levels (`sim::ladder_stop_reason`).
The HUD counts levels ("Ladder · level 7 → 3 · 4 levels", or "Ladder · level 7 → 5 · 2 of 4
levels; stops at level 5: open air under level 4"), and the click says "Ordered: " and the same;
when no level would be carved, the preview and the click both refuse it, "Can't carve a ladder:
open air under level 6", as a click placing it on a cell where no level down or up can be carved
does. On each level's map the cell shows the sign the
ladder will have there, on the orders' orange, with how far its nearest level is; in 3D a box
over each block it would order, and a grey-blue one over the block where it stops.
Ordered over the unknown (read as rock), a ladder may find open air under a level when that
level's first swing reveals it: that level fails (`a cavern opens under level 4`), and with it
every order of the ladder not done yet, as a cancel takes them (`Sim::cancelled_with`), so no
level is left waiting under a cavern nobody can enter. The levels already dug stay, a shorter
ladder. One event (`Event::LadderStopped`, instead of `OrderFailed`), one journal line:
"Ladder 6 → 1 stopped at level 4: a cavern opens under level 3", or "Ladder 5 → 1 dropped: a
cavern opens under level 4" when not one level was dug (`crates/sim/tests/ladder_cavern.rs`). An
order merely out of reach is no failure: it waits. Once ordered, until dug, its cell shows on each level the sign
it will have there, dark on the orders' orange (`slice::queued_ladder_sign`), and in 3D each
level's order box holds a pale ghost of the ladder to come against its wall
(`TerrierView::ladder_ghost`), up to the level shown. A ladder cell
takes no item, stockpile or other order ("a ladder passes there"; the block a ladder rests on:
"a ladder rests on this block"), and free time keeps off it. The sim keeps no list of ladders: a
ladder is the column of ladder blocks and ladder orders it is part of, read from the world
(`Sim::ladder_at`), so two ladders one over the other with a level between them are two, and one
once joined. The hover over a ladder outlines it, with how far its nearest level is, and names
its levels and how many it climbs, as placing it said ("Ladder · levels 3 ↔ 7 · 4 levels",
`TerrierSim::ladder_hover`). Shots: `shots/ladder.gd`, `--ladder-only` (58 to 62).
Saves before format 11 had no wall: on load each ladder (its blocks and orders, column by column)
gets the wall the rule above gives it in the loaded world, the same on every load.

Direction rule: a ramp's entrance is the side a dwarf walks onto it from, its high end for a ramp
down (he comes from one level up), its low end for a ramp up. On a block, the stairs tool proposes,
among the directions the sim accepts there (so the entrance is on a side some dwarf can reach),
the one that goes on from the ramps beside it, carved, natural or ordered: the next step of a
staircase (in line, a level up or down, rising the same way), then a wider ramp (side by side,
rising the same way; `tool::ramp_fit`); with none, the one whose entrance is nearest a dwarf, ties
going east, south, west, north (`tool::default_rise`). A block at the foot of a ramp and of its
level can take no ramp that joins it: there, pointed at on its own level, the stairs go on down, with the next step
one level down (`TerrierSim::stairs_proposed`). A ramp that joins
none of those beside it is told before the click, at the bottom ("This ramp does not join the one
beside it (R turns it)"; at the foot of a ramp only ordered yet, to wait until it is dug). Where the cursor is within the cell plays no part, and the proposal stays
while the cursor stays on the block, even as dwarves walk (`TerrierSim::tool_order`). R turns it
to the next accepted direction, clockwise, and says the way they go up
now ("No other way" when there is none). The click places exactly what is shown.

The block each dwarf is digging has a light box over all that hides it, beating (`work_marks.gd`). When it is over the shown level, a frame on the floor
under it stands for it; one deep under the land, seen from outdoors, has none, only the way down to it is marked. One he has only taken is marked as ordered, like the others.

In the 3D view the stairs tool's hover shows the future ramp as it will be: the terrain around the block is meshed from a
copy of the world with the order done (`TerrierView.set_ramp_preview`: the block turned into the
ramp, the block above cleared when solid; only the chunks around it and the level caps, again
whenever the hover or the world changes), and a translucent yellow wedge lies over that ramp
(its geometry and level cut rule in Rust, `TerrierView.ramp_wedge` from `mesher::ramp_wedge`,
which `order_markers.gd` `_wedge_for` only draws). So the ramp sits at its level with a ramp's proportions, in the
space it will clear, cut by the level like any ramp, and whatever stands in front hides it. A
queued dig or smoothing is a box with a light orange fill and strong edges (`ORDER_FILL`,
`ORDER_EDGE`: more fill hid the hall it covers); the ladder tool's preview is drawn the same way.
A queued ramp order leaves the terrain as it is until the dwarves carve it: its marker is an orange
box on the block above when the order clears it, as for a dig, and an orange wedge where the ramp
will be, depth-tested where the view ray enters the blocks the order clears, so the block it is
carved from does not hide it but terrain in front does (`order_wedge.gdshader`). A carved ramp looks like any
other ramp of its material: carving cuts through the turf, so a ramp carved from a grass block is
dirt, like a trench floor (`BlockKind::cut_into`); only the world's own ramps are grass. Where the order is refused the block shows in a thick frame of a deep, nearly opaque red
(`main.gd` `REFUSED_COLOR`, also the refused click's flash; a lighter, half transparent red read as
orange, like the dig markers), and the reason comes with the click (the message, on the HUD's dark
panel like the help lines, sits at the bottom centre, sized to its text, and wraps only when wider
than the screen). The map keeps its wedge, rising the way the ramp would.

Trap rule: an order is refused ("a dwarf would be cut off from ground he can reach now") when, for
any dwarf, the world after it no longer lets him walk between all the cells he can walk between
now that are still ground to stand on, or leaves him none. That covers digging away the way back
(a two-deep hole between him and the stairs, a ramp he came down), and also cutting off empty
ground from him, which is refused too (a deliberate simplification: it is one rule, and it never
leaves a dwarf stranded). Dwarves who can walk to each other share one check (`Sim::reaches` gives
one region per such group). It is checked when the order is given, and again when a dwarf takes
the task, then with every task other dwarves are working on done too: they dig at the same time,
and two orders each harmless alone can trap together (the task then fails with the same reason).
It is checked once more just before each block of an order changes, as the world and the dwarves
are then: an order done meanwhile can open ground (a ramp) that this one cuts off again, with a
dwarf on it. There ground nobody stands on may be cut off (a ramp up's headroom opens the top of
the wall it is carved into, and its carving closes it again), but no dwarf from the others or
from the sky (`Sim::change_traps` in `trap.rs`); otherwise the task fails with the same reason.

## Performance

F3 toggles a readout: FPS, frame time, GPU and render CPU time, the bridge's sim and hover
times (on the map also its draw time and look), the mini-map's render times and those of what a dwarf sees, draw calls, primitives, renderer, GPU name and the quality settings in effect.

Benchmark (fixed 10 s camera path with no cap on the frame rate, then a summary on stdout; it moves the mouse
to the window centre):

```sh
cargo build
godot --path godot -- --bench                                     # project renderer (Mobile)
godot --path godot --rendering-method forward_plus -- --bench     # to compare
godot --path godot -- --bench-matrix   # ~1 min: one line per setting changed alone (bench.gd CONFIGS)
godot --path godot --rendering-method forward_plus -- --bench-matrix  # same under Forward+
godot --path godot -- --bench-levels   # the same path with the level cut on, one level lower each turn
godot --path godot -- --bench-layout   # ~20 s, camera still: 3D alone, with the mini-map, the full-screen map
godot --path godot -- --bench-layout --dwarves=50
godot --path godot -- --bench-play     # ~12 s: the game as it is played (128 x 128 x 48, level cut, mini-map, 3 dwarves, noon)
godot --path godot -- --bench-play --eye --down=8  # with what a dwarf sees open, the cut 8 levels lower
godot --path godot -- --bench-busy --dwarves=50 --world=256  # ~35 s: a colony digging, felling, hauling; CPU ms per frame
```

Layout (`--bench-layout`, 25 Dec 2026, Windows, RTX 4070, debug build, 1846 x 1160, vsync off, 3
dwarves, the level cut on, camera still): the 3D view alone 0.87 ms a frame, with the mini-map 1.11, the
full-screen map 0.70. Not measured on the owner's Intel laptop.

Settings: Mobile renderer, no SSAO (Mobile has none), MSAA 2x (Godot's docs warn MSAA can be
significantly slower on integrated graphics), sun shadows in one 4096 px map fitted to
the depth on screen (`main.gd` `_fit_shadows`: the camera stands far back, so four splits left all the ground in the
last one) with the default (low) soft filter, hardly blurred (`main.tscn`), low-poly props sharing meshes.

Vsync is mailbox (`project.godot`): no tearing, and a frame that misses a refresh does not wait for the next. With the plain
one, play stood at 31 to 33 fps on the owner's laptop (31 Dec 2026, `--bench-play`, 5 runs); with mailbox, 89 to 94 (3 runs). The game
is capped at 60 fps (`project.godot` `run/max_fps`): mailbox alone caps nothing and kept that GPU about 99 % busy. The benches lift the cap
(`bench.gd` `_ready`). Where the driver has no mailbox, Godot falls back to the plain one; that laptop's
(Vulkan, Wayland) has neither adaptive nor off, so the benches keep mailbox too: asked for no vsync, they got the plain one and 60 fps at most.

Measured by the owner on 9 Dec 2026 (Intel Meteor Lake integrated GPU, 1280x720, Wayland, GPU ms
per frame from `--bench-matrix`): Mobile 7.39 ms; Forward+ 16.57 ms with SSAO, 13.93 without, so
about 30 fps in play. The renderer is the cost, not the settings. Under Mobile: shadow map 2048
5.10, 3D scale 0.75 5.91, MSAA off 6.89, 1 split 7.17, 2 splits 7.23, filter medium 7.97, high
8.42, ultra 9.53.

Level cut, measured under xvfb (llvmpipe, debug build, 10 Dec 2026; the owner's GPU is the real
judge): a level change rebuilds no chunk, only the caps' meshes, 2.1 to 4.8 ms per change in the debug
build including the upload (`level_cut` lines of `--bench-levels`). The cut's look (gated runs at
load < 1.5, 10 Dec 2026): in the game, `level_cut` 1.7 to 7.0 ms per change (median 3.7) against
1.1 to 5.4 (median 3.1) for the plain caps used before it (since removed), three alternated runs
each. The caps are
one mesh per tile; the grid and depth fade are shader settings. In
level mode each tile's caps add one draw call and its shadow; on llvmpipe the cut view drew faster than
the whole world (GPU 45.6 against 62.8 ms per frame, fewer faces left). The whole world is
unchanged (GPU 62.8 ms against 62.5 before levels). The old text tool bar added 11 (2D) draw calls; the icon bar (22 Dec 2026)
was not measured.

A busy colony (`--bench-busy --dwarves=30 --world=128`, 27 Dec 2026, Windows, debug build): main.gd's
`_process` 1.7 ms on average and 8.1 at the 95th percentile, against 2.2 and 14 before three things were kept
from one frame to the next instead of found again after every block dug: where the dwarves can walk, for the hover
(`Sim::kept_reaches`), the crowns hiding each order and item (`_thin_points`), and the grass's meshes
(`TerrierView` `growth`).

The same on 1 Jan 2027, the whole frame timed too, nothing told on the console meanwhile (its lines alone took `_process` from 9 to 33 ms
at the 95th percentile): 18 ms a frame, 24 at the 95th percentile, against 4 with 3 dwarves. `_process` is 4 of them. A dwarf costs
about half a millisecond a frame, most of it scripts turning his bones: his feet on the ground 3 ms for the 30, his gestures 1.6, his
clips and what he does 1.5, the skeletons themselves 2. One skin shared by the pieces he wears was tried: no gain.
Then his feet went from a script to Rust (`feet.rs`), each pose the same as the script's to 0.0001 of the model's unit: 16.2 ms a frame against 18.6
(2 runs of 12 s each, in turn). Then what his gestures do to his bones (`posture.rs`), every bone the same as the script's to 0.0002 over
16,000 postures drawn at random: 15.1 ms a frame against 16.2, as measured. Then the bones of his face (`face.rs`; 1.3 ms in the script, counted above
with the skeletons), the same to 0.0001 over 54,000 faces, still for who is out of sight, and his body moved only when it changes: 12.8 ms
a frame against 14.1 (the machine quicker that day, both measured in turn).

CPU cost from the timing tests (14 Dec 2026, release build, seed-42 world, one run each with the
machine's load average at 3 to 4.5 on 14 cores; the commands are under "Build and test", one
case at a time with `<case> -- --ignored --nocapture --exact`):

- Mesh data, without the Godot upload (`terrier-gd` `chunk_rebuild_timing`): a chunk 0.078 ms on
  average; the level cut's cap mesh 0.052 ms per level change in the current style, 0.056 in A
  and B; finding the deep openings B marks, 0.053 ms more per level change.
- The 2D map (`map_paint_timing`): the glyph table over a whole level 0.078 ms (14 Dec 2026,
  release, load average 4.8). In the game (debug build, under xvfb) a repaint including the Godot
  draw calls of every glyph logs `map_repainted` at 1.1 to 2.2 ms, up to 9 ms the first time
  a level shows new glyphs (the font builds them).
- The map's lively look (`lively_timing`: the effects' state for 50 dwarves walking, some
  chatting, sparks flying, without the drawing): 0.002 ms a frame in release, 0.011 in debug
  (15 Dec 2026). In the game (debug build, under xvfb, 50 dwarves, 21 on the shown level, zoom
  3; `shots/lively.gd` prints it, and F3 shows the map's draw time): the map's draw 0.23 ms
  plain against 0.44 ms lively, frame time within the run's noise (14 to 16 ms either way),
  render CPU unchanged (0.22 ms).
- The hover check (`hover_query_timing`, on the 11 083 hits of the default camera's rays):
  `Sim::check_dig` 0.31 ms on average (p99 0.43, max 1.26); `check_order_with`, given the flood
  fills of where the dwarves can walk (`Sim::reaches`) as the bridge keeps them (`dig_check.rs`),
  0.0049 ms (p99 0.017, max 0.37): nearly all of a check is those flood fills. The trap rule
  walks from the cells around each changed block until they meet, or one has nowhere left to go:
  usually close by, the whole world at worst (`stays_joined` in `crates/sim/src/sim/trap.rs`).
  Plans of rooms, spirals and fills, and digging out a whole spiral, are looked at near their blocks,
  then by a flood fill of the world when that does not tell (`stays_joined_whole`).
- Ticks, 600 per case:
  `tick_timing` (3 dwarves, 10 dig orders) 0.006 ms on average (max 0.56);
  `crowd_tick_timing_50_orders` (50 dwarves, 50 orders) 0.030 ms (p99 0.55, max 1.6);
  `crowd_tick_timing_200_orders` (50 dwarves, 200 orders) 0.19 ms (p99 1.3, max 2.7);
  `free_time_tick_timing_50_dwarves` (50 dwarves, no order, all on free time) 0.013 ms (p99 0.07,
  max 0.6 to 0.8 on the first tick, where all 50 choose at once);
  `waiting_area_tick_timing_50_dwarves` (50 dwarves at the foot of a cliff, a 20 by 20 room
  dragged into it: 20 blocks in reach, 380 waiting) 0.25 ms (p99 0.54, max 1.2; 15 Dec 2026,
  load average 0.3); what the drag itself costs is under "Levels and the order tools". Without skipping the tasks out of every
  dwarf's reach when pairing them with idle dwarves, the same case took 0.99 ms a tick.
  `sealed_area_tick_timing_50_dwarves` (the same room drawn two blocks behind the face, no way in:
  400 waiting, nobody digs) 0.16 ms (p99 0.49; 22 Dec 2026, load average 7, against 0.02 ms with
  no order on the same machine then). Before an idle dwarf's check for a block
  to step off (`step_aside`) began skipping tasks more than two blocks from him, it gathered every
  task's blocks each tick: 2.2 ms a tick here.
  `sealed_area_tick_timing_25_asleep` (the same, 25 of the 50 asleep through the 600 ticks)
  0.086 ms (p99 0.22), against 0.098 ms with none asleep in the same run (22 Dec 2026, load
  average 2.6). Before a sleeper's check that a task changes the block he lies on or the one
  under it began with the tasks within two blocks of him, it gathered every task's blocks each
  tick: 0.32 ms a tick here.
- `large_order_timing` (48 dwarves, 128 by 128 by 48, one drag over 35 by 35 blocks): 2.6 ms on the ground the dwarves
  stand on, 1.4 ms on a hillside, 3.1 ms in rock with no way in, 8 ms from the face of a cliff inward, where each row waits
  for the one before (31 Dec 2026, load average 2). It is the frame of the click; the tick after it takes about 3.5 ms.
  Most of the first two is the trap rule, asked for each block. Before the drag used the regions and the copy of the world
  the sim keeps, and followed the regions from row to row instead of finding them again, these were 8, 7, 7 and 29 ms.
- `hover_query_timing_with_orders` (128 by 128 world, the hover check over the blocks around the
  first dwarf): on a block out of reach, the check also runs the trap rule on the world with every
  queued order done, as a drag does, so that a click refuses what would trap once reachable:
  0.14 ms with 50 orders queued, 0.076 ms with none; 0.016 to 0.018 ms on the other blocks.

The Compatibility renderer (`--rendering-method gl_compatibility`) runs but looks washed out until its colours
are tuned.

`godot --path godot` always loads `target/debug` (the editor binary has the `debug` feature
tag; `target/release` is only for release exports). Since 16 Dec 2026 the dev profile builds
`terrier-sim` and `terrier-gd` optimised (see "World size"). In the unoptimised debug build before
that (the same tests without `--release`, 14 Dec 2026): the hover check given the kept regions 0.039 ms on average (p99 0.22,
max 4.8), the full `check_dig` 3.6 ms; a tick with 50 dwarves and 200 orders 2.0 ms on average
(p99 11.8, max 26), at 10 ticks a second.

Screenshots without a desktop (3D, then the 2D map, then dwarf close-ups idle (and the same spot
at the default zoom), walking, digging, and the dwarf at the default zoom after the dig; then quits; exit code 1 on failure, also when the dwarf model faces away
from its walk, plays the wrong clip,
shows the dig before the walk to it ends, or is not on the dig clip's impact frame when a hit
lands). The dig is shot in slow motion at
raise, strike, impact and recover (`14a_*`), then from the opposite side (`14b_*`, skipped with a
note if the block breaks first). Last come the dig effects as bursts of consecutive frames, 1/60 s
of game time apart in slow motion: a hit from the game camera (`16a`), a hit and a break close up
(`16b`, `16c`), a break from the game camera (`16d`) and the 2D map's flash (`17`, 1/30 s apart);
each is a contact sheet `<name>_sheet.png` (the first frame showing the impact framed in orange)
plus the crops in `feel/`, and the frame times from the impact are printed. The run fails if the
camera keeps a shake offset or debris is still alive a second later. Then ramps and climbs: the
sloped terrain zoomed out (`18_terrain_ramps`), the mountain from four sides (`18b_mountain_r0`
to `r3`, at a fixed seed-42 spot) and on the map (`19_map_ramps`); the dig marker on a ramp from
two camera turns (`25_ramp_marker_r*`, failing unless it is the ramp's wedge) and a burst of its
second hit
(`26_ramp_hit_close_sheet`); then, game time stopped and run by hand in 1/240 s steps (the same
moves whatever the frame rate), the dwarf walking down a ramp
(`20_ramp_down`), up one (`21_ramp_up`), climbing down into a one-block hole it dug
(`22_climb_down`) and back out (`23_climb_up`), each as `<name>_game_sheet.png` (game camera, zoom
12, for ramps a turn where the slope faces the camera) and `<name>_close_sheet.png` (3.5 m view,
terrain in front cut away; for ramps square from the side, between two of the player's views),
frames in `ramp/`. It fails if the dwarf's position jumps between steps (moves further in a step
than its move allows: 5 m/s while walking, 1.5 times the climb path's own peak speed while
climbing, plus 2 cm; `shots/moves.gd`), a climb does not start
where the dwarf stood, or the dwarf digs or the model plays another clip than the move's while a
move is shown. Then follow mode (`27a_follow`, `27b_follow`): F with the view off to one side,
failing unless the dwarf, walking to a dig, is kept within 6 % of the view height of the centre
and a pan key turns it off. Then the tools (`shots/carve.gd`, digs at 4x speed): the stairs tool's key and a
ramp down on the floor next to the dwarf, ordered (`28b`), the ramp (`28c`), the dwarf walking down it (`28d`), and two more ramps and a four-block tunnel at their
foot (`28e_staircase`). Last the level cut on them (`shots/levels.gd`): L at the surface (`29a`),
one level down with the caps (`29b`), the tunnel level with the dwarf in it (`29c`), the tunnel
floor dug down, one level lower the hole without the dwarf, who is above the cut (`29e`), digging
out the staircase's last ramp refused as a trap with its message (`29f`), the map on the same
level (`29g`) with a ramp preview (`29h`), a ramp up carved at the tunnel's end (`29i` ordered,
`29j`, `29k` from the level above), follow mode taking the
level to the dwarf (`29l`), then L back to the whole world. These
scenarios give theirs on the map, the 3D view hidden meanwhile (`kit.order_on_map`), and `terrain.gd` fails unless
a click on the whole world in 3D gives none and says so. Those scenarios film work with free
time off; the last one (`shots/free_time.gd`) starts a new game with 3 dwarves on free time and
shoots the 2D map while two of them chat, the journal telling it and the cursor on one of them
(`30_map_free_time_chat`), failing unless a chat starts and the journal and the hover line say so.
Then new games with free time off for one stopped dwarf per cell (`shots/cells.gd`): two dwarves
crossing in a one-cell corridor dug at the foot of a two-ramp staircase, close up at the moment
they share a cell (`31a_cross_in_corridor`, failing unless their models are drawn at least 0.3 m
apart), and 12 dwarves just after the spawn in 3D (`31b_spawn_12`) and on the map
(`31c_map_spawn_12`), failing if two stand on one cell. Then the feet (`shots/feet.gd`,
`65a_feet_paces` to `65c`; `--feet-only` runs it alone): a new game with two dwarves sent to dig
the mountain's west face, one made tired, so one hurries and one ambles; game time stands still
and the game is run by hand in steps of 1/240 s, so the result does not depend on the frame rate
(xvfb draws slowly). Per pace, a planted foot (ankle within 8 mm of the lowest seen, in the body's
own frame, as the build script measures the clip) must move over the ground at most a quarter of
the pace's speed, counted on flat steps with the model turned to its facing and 0.3 s after the
clip or its rate changes; the run fails above that, and when a pace has under 0.5 s of
planted-foot time to measure. It then checks the tired and the laden step as drawn (`_heavy`): planted
feet where the clip has them, the tired one's lifted at most 0.7 as high; and that
walk and run take at most 4 steps a second. On 26 Dec 2026 the run gave 9 % (0.18 m/s at 2 m/s) and the walk 3 %
(0.04 m/s at 1.25 m/s). Then the joints (`shots/joints.gd`, no shot; `--joints-only` runs it alone): 12 dwarves
stroll, talk, dig and take ramps for 90 game seconds, and as drawn no knee may bend backwards or fold flat, no
ankle or wrist turn past what one can do, no elbow a gesture holds bend off its hinge. Every map shot so far is in the plain look. Last, the lively map (`shots/lively.gd`, `lively/32*.png`; `--lively-only` runs it alone):
strips of frames a few frames apart, slowed down, of a walk and its stop (`32a`), dig sparks
(`32b`), the break's puff (`32c`), a found cavern's wave (`32d`), a group of 8 adjacent dwarves,
plain then lively (`32l`), two dwarves passing (`32e`), a chat (`32f`), dwarves on the level and
one and two levels below, plain then lively (`32j`), a north-south chat face to face (`32k`), one
with no other dwarf next to it (`32m`, the sign above) and one with a dwarf north of it (`32n`, the
sign beside), each found while the game is run by hand a tick at a time among chats that go on
2 s more at least (looked ahead on a copy of the sim), failing unless its first sign is up within
1.5 game seconds, whatever the frame rate (`kit.chat_with_sign`), the glow, plain and lively frames alternated (`32g`) and the scanlines (`32h`); and the map's cost
with 50 dwarves, plain against lively (printed). Then the items (`shots/items.gd`, `33*.png` to
`36*.png`; `--items-only` runs it alone): one dwarf digs four rock blocks of the mountain foot one
at a time, and the run fails unless four stones lie loose with one rock each in 3D; the
stones in 3D (`33a_stones_3d`) and on the map, plain (`33b`) and lively (`33c`). Then the stockpile tool's key and a
drag on the map over the meadow, as a player does: the drag's rectangle (`34a`), the stockpile
on the map (`34b`) and in 3D (`34c`); it fails unless the drag lays cells out and each gets a
tile. The dwarf, with nothing to dig, hauls the stones there: caught carrying one, time stopped,
in 3D (`35a_haul_3d`) and on the map, plain (`35b`) and lively (`35c`); then, once free time has
walked him off them, the stacks on the map (`36a_stacks_map`), in 3D (`36b`) and on the lively
map (`36c`); last a drag from a stockpile cell, which takes cells out, mid-drag (`36d`); it fails
unless he carries one and all four end up stacked. Last an area dug by dragging the dig tool
(`shots/area.gd`, `37*.png` to `39*.png`; `--area-only` runs it alone), a new game with 4
dwarves: on the map a drag over the meadow's floor, mid-drag (`37a`) and queued (`37b`), failing
unless all 12 blocks are ordered; on the map too, a 4 by 4 room drawn in one drag into the
mountain's west face (only its face in reach), mid-drag (`37c`) and queued, in 3D with the level
cut on (`37d`), failing unless all 16 blocks are ordered; then at least 3 dwarves caught
digging the room from its face inward, time stopped, in 3D (`38a`) and on the map (`38b`, the
unknown blocks ordered as blank orange cells); then all dug, on the map (`39a`) and in 3D
(`39b`). Then the blink of what a
dwarf has taken (`shots/blink.gd`, `42*.png`; `--blink-only` runs it alone), a new game with 2
dwarves, time stopped while they walk: a room ordered into the mountain's west face, the taken
blocks on and dim in the plain look (`42a`, `42b`) and at the top and bottom of the lively pulse
with the scanlines (`42c`, `42d`); then the room dug, a stockpile laid out, the stone a hauler
walks to on and dim (`42e`, `42f`); each pair fails unless its images differ, and only in the
blinking cells. Then the game's layout
(`shots/layout.gd`, `70*.png`; `--layout-only` runs it alone): the screen as a game opens it (`70a`,
failing unless the mini-map is in the top right corner on the 3D view's centre and level); the wheel over
the mini-map, a click and a drag on it (`70b`, failing unless they zoom it alone and move the 3D view
there, ordering nothing); the 3D view turned and panned, the mini-map following north up (`70c`); a dig
drag, shown on it, and dropped when released over it (`70d`); digs in a row, one journal line
(`70e`); all the keys and the legend (`70f`, `70g`); a dwarf's row clicked (`70k`) and the level's buttons; the map full screen, a dig clicked and the
level changed there, and the 3D view back on the same place and level (`70i`, `70j`); the whole world
(`70h`). It fails when two parts of the HUD overlap or one leaves the window. Last tree felling
(`shots/felling.gd`, `43*.png` to `47*.png`; `--felling-only` runs it alone), a new game with one
dwarf: two blocks of the west face dug for two stones, then a Fell drag on the map over
the 5 by 5 square holding the most trees of his level: its preview and readout (`43a`), the trees
queued, time stopped, plain, lively and with scanlines (`43b` to `43d`) and in 3D (`43e`); the
dwarf just after a hit, its chips in the air, in 3D and on the lively map (`44a`, `44b`); in slow
motion, frames and a contact sheet under `feel/`, a hit at the default zoom (`44d`) and a tree's
breaking hit and fall (`44e`), each reached with the game run by hand (time stopped) to 0.1 game
seconds before its hit, so no frame runs past it (`kit.step_until`), its frame mid-fall whole (`44c`); the logs on the ground in 3D,
close up and at the default zoom, and on the map (`45a`, `45c`, `45b`); a stockpile laid out, the
dwarf carrying a log, from two sides, sheets of him from the four turns and over a walk cycle,
and on the map (`46a`, `46c`, `46d`, `46b`), then stones and logs
stacked on separate cells, on the map, in 3D and on the lively map (`47a` to `47c`). It fails
unless the readout counts the trees and the release orders them, a hit throws chips, the tree
tips over as planned (away from the dwarf or to an open side, as far as its crown lets it) and
goes, three logs lie per tree felled with one drawn each in
3D, he carries a log and every item ends up stacked. `--trees-only` runs only the trees several
levels tall (`shots/trees.gd`, `48*.png`, in no other run): the 5 by 5 square with the most trees
of the dwarf's level seen from it, one, two, three and four levels up (through trunks and
crowns, then above them), plain and lively (`48a` to `48j`, the legend on `48c`), two up with
scanlines (`48k`), then a stone stacked next to one of them and the dwarf chopping another,
time stopped, from two levels up under the crowns (`48l` plain, `48m` lively). In 3D (`49*`):
the square whole, then cut at its level (through the trunks), one, two and four levels up
(through the crowns, above them) (`49a` to `49e`), the dwarf's walk to the tree followed (a
sheet, `49f`), him chopping (`49g`) and seen from behind the tree, through its thinned crown
(`49h`), and a
tree of each look and height felled in view, side on, a row of frames each (`49j`). The run fails
when an effect does not happen:

```sh
tools/xvfb-godot --path godot -- --shots="$PWD/out/screenshots"
```

The shots film one dwarf, so `--shots` starts the game with one (`--dwarves=N` overrides it).

Before all of these, on the untouched world, the run shoots the level cut at the opening view
(`shots/readability.gd`: `00_readability_level5` two levels under the spawn, the level of the
owner's screenshot, and `00_readability_level6` one level under it) and measures level 6 on the
pixels. It fails unless the cut gives a contrast of at least 3 (relative luminance, WCAG's
minimum for graphics) between the darkest floor of the level (10th percentile over block
interiors found by picking, away from the help, level line and side view) and the brightest caps
(90th percentile), and a contour (a point just inside an open cap edge at least 3 times as bright
as the cap's middle) on at least 60 % of the open edges on screen, at least 6 of them. A cap side
towards the high end of a ramp is no open edge: no contour is drawn there. On 21 Dec 2026: contrast
3.62, contour on 7 of 8 edges. It then checks that the level line says how far below the surface
at the view centre it is, and puts everything back.

With `--unknown-shots=<dir>` instead, the run shoots only the hidden underground for review
(`shots/unknown.gd`, seed 42, play zoom): the surface at game start (`c`), the level cut across
the cavern south-east of the spawn before it is found (`a`, plain rock), and the same view right
after a ramp down ordered into a trench's floor, over it, finds it at its first swing and is
dropped (`b`, with the HUD message `Order dropped: nothing solid under it: a cavern below`), and
`sheet.png`. It fails if that order finds no cavern or is not dropped for it:

```sh
tools/xvfb-godot --path godot -- --shots="$PWD/out/screenshots" --unknown-shots="$PWD/out/unknown"
```

`tools/xvfb-godot` runs Godot on a virtual X display with `--display-driver x11` and an
unreachable `WAYLAND_DISPLAY`: with the Wayland default, a plain `xvfb-run godot ...` would open
a real window on a Wayland desktop. `--shots` also refuses to run on any display but X11. Under
xvfb the renderer is llvmpipe (software), so frame rates there say nothing about the GPU.

**The same pictures twice.** With Godot's `--fixed-fps N` before the `--`, a frame lasts 1/N s of the
game however long it takes to draw, and two `--shots` runs of one build give the same pictures on every
pixel. For that the shots choose the seed of the global random numbers, wait on the frames' time
(`kit.msec`, never `Time.get_ticks_*` but to time something), and what beats on the player's own time
reads the clock of `game_speed.gd` (`usec`), the machine's in play and the frames' in the shots. One
residue: the first face of the dwarves' list may be a level of 255 off on some ten pixels from one run to
the next (drawn once, while Godot still compiles its shaders on the side); the golden set draws it again.

**The golden set** (`shots/golden.gd`, and two shots of the character creator): 18 shots of all the eye would
notice, to compare a build before and after a change that should not show. 1 min 30 s to 3 min, by what else
the machine is doing:

```sh
tools/golden-shots "$PWD/out/golden-before"     # then the change, cargo build, and:
tools/golden-shots "$PWD/out/golden-after"
tools/compare-shots "$PWD/out/golden-before" "$PWD/out/golden-after"   # needs Python's Pillow
```

`golden-shots` imports the models and textures first, so a changed one is what it draws. Last it runs
`--stale-only`, `--caps-only` and `--plants-only`, which take no shot and fail by themselves (under a minute more).
`compare-shots` prints for each shot how many pixels differ and by how much at most, and exits 1 on any
difference, and on a shot of the set (`tools/golden-set.txt`) that is in neither folder; `--pixels N` lets N pixels a shot differ, `--delta D` any number by D of 255 or less,
`--diff <dir>` saves where they are. Still pictures do not show a shimmer or a stutter.

### World size

`--world=N` starts on a world N by N cells across, `--world=XxZ` on one X cells east by Z south
(as many levels at any size), from 24 x 16 to 256 x 256 (`worldgen::check_size`); anything else quits
with an error. Without it, a normal game starts on 128 by 128 (`GAME_WORLD_SIDE` in
`godot/main.gd`; `--world=48` brings back the old size). The sim's own default, 48 by 48, stays for its tests, the shots (`--shots`,
every `--*-only`) and the benchmarks (`--bench*`, but `--bench-play`). It is the same mountainside at any size, not a stretched
one: the noise keeps its scale, so a larger world has more meadow, hills and slope, not bigger
ones, and as many trees, boulders and (with `--caverns`) caverns per area (cavern tries grow
with the area, 40 on the default world). The mountain rises 0.4 levels per cell east of the cliff, in the middle of the
world, up to its cap 4 levels under the sky (level 20), within about 25 cells of the cliff: further
east it is a high plateau of rock with grass patches, a strip on the default world, a third of
the world at 128 and over two fifths at 256 (the levels do not grow with the world). The
dwarves start a quarter of the way across, halfway north to south; the view opens on the world's
centre, moved just enough for the map to show the first dwarf 8 cells or more inside the edges of its
part of the screen (`main.gd` `open_view`).
`--shots=<dir> --big-world-only --world=128` shoots it (`shots/big_world.gd`).

A normal game has 48 levels (`GAME_WORLD_LEVELS` in `godot/main.gd`): the land is made on 24, as above, then `Sim::deepened`
(`crates/sim/src/sim/deepen.rs`, `TerrierSim.deepen`) puts 24 more of rock under it, so some 28 can be dug under the meadow (level 29 to 31) and the
mountain goes up to level 44. The land of a seed is the same, only higher. A game saved with fewer levels gets them when it is loaded: everything in it
goes up with the ground, and it plays on as it would have (`tests/deepen.rs`). Levels are added by `TREE_LEVELS` at a time: the look and the
height of a tree come from its cell. The caverns stay where the land was made. The shots, the benches (but `--bench-play`) and the tests keep 24, but with `--deep`.

A block dug, in the game (30 Dec 2026, dev build, 128 by 128, 1,000 blocks ordered; median frame in ms, 3 without a dig): 10 over the whole
world, 10 in the level cut (16 at most), 8 in the planning view; 27, 45 and 47 before. Only what changed is looked at again: the orders' marks
(`TerrierSim.changed_marks`), the model's cells (`model_cells.rs`), the tall rooms (`tall.rs` `Columns`) and the side view (`side.rs` `Depths`) by tile of the world; and what can wait
does, for the next frame: the light under ground, the rooms dug, the hover, the shadows' fit and the crowns that give way, or a few a frame, the marks' fitting to the cut (`order_markers.gd` `_fit_some`).
A line on the console took 1 to 19 ms: the game says nothing of its times (`main.gd` `_tells`). `kit.marks_agree` checks that the marks kept are those made all anew.

What the levels cost at 128 by 128 (`depth_timing`, 30 Dec 2026, release, ticks mean / max in ms):

| levels | 24 | 48 | 64 | 96 | 128 |
|---|---|---|---|---|---|
| a dig order | 2.0 ms | 2.1 | 2.3 | 2.6 | 2.9 |
| tick, 3 dwarves, 10 orders | 0.013 / 2.1 | 0.020 / 2.3 | 0.024 / 2.4 | 0.031 / 2.7 | 0.040 / 3.0 |
| tick, 50 dwarves, 200 orders | 1.3 / 17 | 1.8 / 24 | 2.2 / 30 | 2.9 / 40 | 3.7 / 50 |
| save: size, save / load | 0.9 MB, 3 / 8 ms | 1.8 MB, 5 / 14 | 2.5 MB, 6 / 19 | 3.7 MB, 9 / 28 | 4.9 MB, 12 / 37 |

Cost by size (16 Dec 2026, seed 42, one run each): `world_size_timing`,
`world_size_mesh_timing` and `world_size_map_paint_timing` (commands under "Build and test"),
and in the game under xvfb `--bench-layout --world=N` with its `terrain_rebuilt`, `level_cut` and
`map_repainted` lines (load average 5 to 8; two runs at 48 and 128). The game runs the dev build,
which optimises `terrier-sim` and `terrier-gd` (below), so its numbers are that build's; release
in brackets. Ticks: mean / max over 600, in ms. The frame row is from the unoptimised build.

| | 48 | 96 | 128 | 192 | 256 |
|---|---|---|---|---|---|
| generation | 14 ms (8) | 39 (21) | 66 (34) | 154 (73) | 269 (120) |
| blocks in memory | 0.1 MB | 0.4 | 0.8 | 1.8 | 3.1 |
| a dig order (`order_dig`) | 0.34 ms (0.18) | 1.1 (0.7) | 1.9 (1.2) | 4.5 (2.9) | 9.1 (5.7) |
| tick, 3 dwarves, 10 orders | 0.008 / 0.7 | 0.018 / 1.4 | 0.027 / 2.5 | 0.07 / 5.7 | 0.12 / 11 (0.08 / 7) |
| tick, 50 dwarves, 200 orders | 0.30 / 5.2 | 0.48 / 5.8 | 0.80 / 9.6 | 1.7 / 17 | 2.4 / 31 (1.6 / 20) |
| tick, 50 dwarves hauling | 0.04 / 4.0 | 0.03 / 5.6 | 0.05 / 6.6 | 0.05 / 10 | 0.06 / 16 (0.04 / 11) |
| save, 50 dwarves: size, save / load | 135 KB, 0.5 / 0.9 ms | 510 KB, 1.6 / 2.9 | 887 KB, 3.0 / 5.8 | 2.0 MB, 8 / 15 | 3.5 MB, 11 / 22 |
| every chunk's mesh, in game (release, no upload) | 10 to 14 ms (1.3) | 42 (4.4) | 43 to 52 (7.0) | 113 (15) | 211 (26) |
| a 3D level change, in game | 21 to 34 ms | 27 | 22 to 28 | 43 | 73 |
| a map repaint, in game | 1.5 to 2.1 ms | 5.6 | 7.9 to 9.9 | 13 | 38 |
| frame, map + a 3D inset (a layout since removed) / 3D, against 48 (llvmpipe) | 1 / 1 | 1.2 / 1.2 | 1.5 / 1.4 | 2.0 / 1.8 | 2.5 / 1.9 |

Before that, unoptimised (same day): a dig order 2.6 ms at 48, 16.5 at 128, 69 at 256; the worst
tick with 50 dwarves and 200 orders 31, 62 and 233 ms; generation 115, 508 and 1755 ms; every
chunk's mesh in game 28 and 189 ms at 48 and 128, a map repaint 1.7 and 11.7 ms. The 3D level
change is mostly Godot's (its caps' upload and labels) and hardly moved. The optimised crates
cost the player an incremental `cargo build` of 3 to 8 s after editing a sim file (1.2 to 1.5
unoptimised) and 1.7 to 3 s after a bridge file (0.8 to 1), and a clean build of 131 s (114).
`[profile.dev.package.<name>]` only changes the opt-level: debug assertions and overflow checks
stay on (cargo passes `-C debug-assertions=on`, which keeps overflow checks), so the sim takes 1.3 to
1.9 times its release time rather than the same. A debugger shows optimised code there.

Free time (50 dwarves, 0.01 to 0.02 ms a tick at any size) does not grow with the world, and the
hover check (given the bridge's kept walk regions, 0.002 ms on average at 48, 0.06 at 256) hardly:
they look near the dwarves. Everything else that
grows does so with the world's volume, from the flood fills of where the dwarves can walk
(`Sim::reaches`, 2.0 ms at 128, 16 unoptimised), redone for each click: a dig order costs about one. A tick seldom needs
one: the regions follow each block changed, and the trap rule seldom goes far (how it tells, and which plans still flood the
world: the hover check under the CPU timings above). The map repaint (the whole level, on each block
change) and the 3D level cut's caps (the whole world) grow the same way. Rendering frames grow
less (the view shows as many cells); xvfb is software rendering, so only those ratios mean
anything.

Recommended: `--world=128`: at its opening zoom the map is 1741 px square, so it fills a
1280 x 720 window and nearly a 1846 x 1160 one; a new game's world takes about 0.12 s (generation and meshes), a dig
order 2 ms and the worst tick about 10 ms (50 dwarves with 200 orders queued; 17 and 60 ms
unoptimised, which set this limit). At 192 orders, block changes and the worst ticks double
(17 ms), at 256 again (31 ms, and a map repaint 38 ms). What grows is the whole-world flood fills
and repaints; bounding those flood fills to where the change is, or repainting only the changed
map cells, are bigger changes.

The haul's path search used to start from new arrays the size of the world for every walk (its
first tick, where every idle dwarf takes a haul, took 151 ms at 256 in release); `Sim` now keeps
them (`walk_paths`), as assignment does within a pass: 11 ms. At 48 nothing changes but the time.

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

## Dwarf looks

Every dwarf of the game is made of pieces on one modular base, `male_v3` (see "Dwarf bases"): a
dwarf in his briefs, with hair, beard or moustache and eyebrows, dressed in a one-piece outfit
(from the neck to the feet) and a hat. The pieces and palettes are the character creator's
(`godot/models/catalogue.json`, see "Catalogue contract"), put on by the same `dwarf_rig.gd`.

- `godot/dwarf_looks.gd`: a look is plain data (pieces, colours, build). A dwarf is born with the
  looks his game's seed and his number give (`roll`): always the same, neighbours never alike,
  all in the miner's outfit in one of the sober sets of `WORKWEAR` (trousers, shirt, hard hat),
  leathers dark enough not to look like bare feet. A beard has its own moustache, so the two are
  not worn together. An outfit comes with the miner's hard hat and goes with it. Changed looks are
  kept beside the save in `<save>.looks.json`, by seed; the simulation knows nothing of them.
- `godot/birch_logs.gd`: which logs are birch, followed by the 3D view from the tree to the dwarf's shoulder and the pile, the
  top one of a pile taken first; kept in `<save>.birch.json`. The simulation knows only logs; without the file they are brown.
- `godot/wardrobe.gd`: the panel that changes them. V, or a click on a dwarf in the whole world,
  opens it on him; arrows for the next dwarf and for each piece, swatches for the colours, a slider
  for his build, "Surprise me", "As born"; Escape or V closes it. N (Shift+N: back), or the arrows under
  his portrait, has him go through all he does in the game.
- Followed, a dwarf is shown at his own level: the cut goes by his, and opened under the whole world, it cuts to him. Asleep, his eyelids close and what he sees is dark (`dwarf_eye.gd` `lids`).
- `godot/dwarf_eye.gd`: what that dwarf sees, drawn at most 30 times a second (`INTERVAL`: it is the whole world a second time), in a frame at the bottom right, opened with the wardrobe and kept until its ✕ (not over the
  map nor the planning view). It is the world as it is, whatever level the main view is cut at: `TerrierView.set_eye` gives it the ground
  whole, ceilings and all, on a layer of its own, dim under a roof but for a lantern where he stands (`EYE_SHADE`). It draws the layer `SEEN` only: a new thing of
  the world (a tree, an item, debris) must be put on it, or he does not see it; orders, signs, rings and silhouettes are not, and need nothing. Nor has his ground the tile lines.
  His head is over the ceiling of a passage one block high: `eyes.rs` keeps his eyes out of the rock, or the surface showed through it.
  Of himself he sees his arms and what they hold (`dwarf_arms.gd`): cut out of his body and his sleeves by the bones that carry them, once for all
  who wear the same, and closed at the shoulder. With a load he looks a little lower, to have it in his picture.
  Items the level cut hides from the player lie in his view all the same (`_eye_pebbles`, `_show_unseen`). Shots 122 (`--dwarf-eye-only`).
- `godot/portrait.gd`: the dwarf in that portrait. `MOVES` lists what he does: a clip, a mood of `gestures.gd`,
  what he carries, the blocks he needs (`creator/stage.gd` `blocks`), where he is seen from. A new clip or
  gesture gets a line there; `shots/looks.gd` plays them all (82h). The portrait
  has its own softer light (`wardrobe.gd` `_picture`): the game's, that close, washed out fair skin and
  drew a hat's shadow like black hair on dark skin.
- `godot/clearance.gd`: after his gestures and his feet, keeps his load and his hands out of the ground (`TerrierSim.way_out`). Up a stair a
  stone goes on his shoulder, and his feet rest on the treads as drawn (`tread_height`). Checked by `shots/joints.gd` (head and hands in the
  ground, `DEEP_SHARE`).
- `godot/gestures.gd`: what he does with his arms, back and head over the playing clip, before foot placement (two-bone
  reaches, no clips). The script chooses what he does and eases it; each `advance` ends by telling it (`_tell`) to the class it
  extends, `Posture` (`crates/gd/src/posture.rs`), which turns his bones every frame: what is set after `advance` shows at the next one:
  a block higher than his feet he strikes over him (`strikes_over`, `posture.rs` `strike_over`): he bends back, looks up at it and stretches as
  the pickaxe lands, chips fly from the block's foot (`dig_feel.gd`), and what he sees is that block (`dwarf_eye.gd` `OVER_LOOK`);
  the speaker of a chat moves his hands, the listener nods, they take turns; tired (energy under
  `dwarf_view.gd` `TIRED`) he stoops a little, rubs an eye and yawns; he chews.
  His face goes with it (`_feeling`): calm, happy when he greets, chats or eats (at times surprised at what he
  hears), tired, straining when he digs, climbs, carries a stone or a log, or is dazzled. Hands, back and head
  start and stop slowly (`_glide`), and his head never goes far down (`posture.rs` `HEAD_DOWN`), so his face stays in sight.
  His head is set back over his shoulders (`posture.rs` `HEAD_BACK`), and his elbows stay bent (`OPENS`): his arms are short, and
  one that went for a point out of its reach was held out straight.
  Elbows and knees are hinges, as in the clips: a forearm bends only within `posture.rs` `HINGE` round its upper arm, which else
  turns in its shoulder (its twist bones spread that), a wrist stays within `WRIST_BENDS` and `WRIST_TURNS`; a knee
  bends forwards about its thigh's own axis (`turns.rs` `leg`), an ankle turns at most `ANKLE_TURNS`.
  With nothing to do
  he shifts his weight from leg to leg, feet still, puts a hand on his hip or his thumbs in his belt, strokes his beard or
  stretches, and looks about: the eyes first, then the head, the shoulders a little (`gaze`). He
  watches the one he chats with and, with nothing to do, what goes on before him and in his sight (`dwarf_view.gd`
  `_notices`, `WATCH`): two who chat within 6 m, the one who speaks, in turn; one who digs or fells a tree within 8 m;
  one who walks by within 5 m. A few seconds, then not for a few. As he walks he
  only glances at it (`GLANCE`: 1 to 2 s, then not for 4 to 9), less far round, and lets go as he goes by; never running, on
  a ramp or a ladder, tired, or with a log on his shoulder (shots: `--watching-only`). A full hand does
  not move. Each gesture says how the hand is held (`HANDS`: where fingers and palm look, how far they curl).
  Who greets whom is `godot/greetings.gd`, a view only: one who comes to chat waves from a few steps away, the
  right hand open, palm ahead (`wave`), and the other answers a moment later with a hand up or a nod; two who
  pass by each other lift a hand or nod; side by side already, one just nods. The same two do not greet again for
  `AGAIN` seconds, though they chat many times (shots: `--greetings-only`). Underground, one who
  faces another's lit lamp within `DAZZLES` metres is dazzled: a hand before his eyes, his head down and aside, his eyes
  almost shut (`gestures.gd` `dazzle`; his hands full, his head alone), then not for `DAZZLED` seconds. His beard is stroked at the side of his
  jaw, not at the chin: his arms are short, and one that reaches there lies right across his chest. The mouth and brows come from the face rig.
  Walking, his hands are half closed; running, he makes fists (`STRIDE_CURL`).
  Walking tired he drags his feet, knees bent, swaying; under a load (`LOADS`: a stone, a log, less for a
  ration) he goes low, leaning back from it (`posture.rs` `tread`, over the walk clip: a planted foot stays where it is).
  He carries a stone or a loaf in both arms against his belly, a log on his right shoulder, that hand under it,
  leaning away (`CARRIES`); climbing, all on the shoulder, the left hand free (`SHOULDERED`). The item goes with
  his chest (`posture.rs` `place_item`), the hands reach for it; just taken, it is in them, on their way up from his sides. Hands at his face go with his head (`ON_HEAD`), and
  leave a very big beard alone (`dwarf_looks.gd` `BUSHY`). However bent his back, his arms hang down from
  it (`posture.rs` `HANG`).
- Outfits and hats: `tools/blender/make_clothes.py` cuts them from the body's own surface (`OUTFITS`,
  `HATS`: garments pushed out from the skin, with its weights; `--finish` writes
  `godot/models/parts/outfit/` and `parts/headwear/`). An outfit hides the body under it (`covers`)
  and takes the place of top, bottom, footwear and gloves (`conflicts`). Hats leave room for the hair.
  The limbs' pull fades out at the belt and the vest's armholes (`steady`), and the shirt moves with the
  vest over it (`move_with`): the script fails if the shirt comes through in a clip (`check_layers`).
  Before the shoulder the vest's edge goes a little with the arm (`before_shoulder`), or a point of it
  sticks out. A sleeve and its cuff are cut square to the forearm and leave the hand's pull to it
  (`sleeve_left`, `off_the_hand`), or a gap opens between them when the wrist turns. The belt's buckle is a
  frame with its prong, the belt showing through it (`buckle`).
  The vest's hem is a plain strip hung over the belt (`HEM`). Its armholes are evened out as a hanging, a raised or a
  loaded arm shows them (`fair_armholes`, `RAISED`), their edge going with the arm all round (`steady`) as one curve (`even_rims`), and the shirt tucked under them there (`tuck_in`); before the shoulder the edge lies on the shirt (`close_edge`), which goes with it (`go_with_edge`). What hangs on the tool belt keeps its shape (`stiffen`), at the sides of the hips (`POUCH_AT`), clear of the thighs when he sits, the shirt under the braces goes with the back, not the arm (`hold_back`), seated, the thighs stay under the belt (`keep_under`). The miner and the craftsman wear full trousers (`full_trousers`, `FULL`), held by place alone, hips, thigh and shin (`leg_weights`): with the skin's own weights, a bent leg showed no knee.
  Boots are not cut from the skin but drawn from a last (`tools/blender/footwear.py`, `SIDE`), ring after ring from the toe's tip over the
  instep and up the shaft, so that rings lie across where the foot bends; a toe cap, creases behind it, a welt, a heel, and laces (work boots), a
  strap (shoes) or a strap and a fur top (the coat's high ones). Trousers fall straight from the seat (`hang`) onto the boot, a little wider
  than it, with folds above the hem (`leg`), or go into the high ones (`tuck`). Boots and what covers them take their
  weights from one function of place (`shares`: shin, foot, toes), so that neither comes through the other; before, the hem goes with the instep. The
  miner's are his own (`STOUT`): short, round at the toes, on a thick sole, laced to the calf with the edge turned down, and stiff (`STOUT_LEAN`), so
  that the ankle bends without a crease; his trousers go into them, less full than the others' and flat under the belly (`flatten_front`). `make_clothes.py
  -- --finish --only miner` builds that outfit alone. The coat's skirt takes half a leg's swing (`SKIRT_PULL`).
  In the armpits the cloth is drawn smooth (`relax`), or a raised arm would unfold it into teeth.
  The arm's skin under the shortest sleeve is the torso's (`base_masks.py` `SHORT_SLEEVE`), hidden with it.
  Collars and the skin over them end along one line round the neck (`base_masks.py` `neck_line`).
  A turned head leaves both where they are: `finish_neck.py`, run after a rebuild of the base or of an outfit, gives
  what they owed the head to the chest, and lightens the throat, painted near black red (over a collar, a red scarf).
  Under the coat the thighs are slimmer and its skirt flares (`slim_under`, `flare`), so that knees stay inside.
  No garment goes with the jaw (`FACE_BONES` in `steady`): the chin is the nearest skin to a collar's front.
  Asleep, he lays his hat on the floor (`dwarf_view.gd` `doff`), clear of crates, stones, walls and edges (`HAT_AT`).
  They carry the base's joints: after `build_dwarf.py -- --base male_v3` run it again, or the rig
  refuses them. `tools/blender/trim_beard.py` takes the strand off the nose of the braided beard (run it after each `--finish`),
  `mend_braids.py` lays clean hair over the dark band at the nape of the braids and over the ears, flush with the hair above
  it, and takes out the torn hem's shreds: run it after `fit_identity.py -- --finish`, then `-- --regions` again.
- Shots: `--looks-only` (`shots/looks.gd`, `82*.png`, in no other run): fails unless 24 dwarves are
  born right and every piece fits, looks are read back, the click, keys and arrows work, and the
  dwarf in the game wears what the panel shows, in underwear, in outfit and hat, without his beard.

```sh
blender -b --factory-startup -P tools/blender/make_clothes.py               # preview, out/clothes.png
blender -b --factory-startup -P tools/blender/make_clothes.py -- --finish
godot --headless --path godot --import
```

Tripo's animations: its rig check is free, its rig and each preset animation are billed. The base
already has Tripo's rig and `idle`; every other clip and gesture is made here.

## Dwarf model

A dwarf is drawn `SIZE` (0.75, `dwarf_view.gd` and `build_dwarf.py`) of the 1.15 m his model, clothes and hats are made for
(`height_m` in the clips file; `drawn_m` is what the game shows, asserted): chosen on 30 Dec 2026, so that with his hat on he
stands under a ceiling one block up and two pass each other in a passage one block wide. His view's node is scaled by it: what is
placed in its axes follows, what is placed in the world is multiplied by it. What he meets keeps its size, so the climbs reach
a block that is higher by him (`up`, `far` in `climb_up_keys`), his strides are longer, he strikes from `DIG_NEARER` nearer the
block, and the ladder is made to his size. What he takes up shrinks to his hands on the way to them, and grows back where he puts it (`_grow_landed`, ground_items.gd).

This is the first miner, his clothes fused to him. The game's dwarves are `male_v3` now (see "Dwarf
looks"); he stays the reference the clips and `build_dwarf.py` are checked on, and a base of the
character creator.

`godot/models/dwarf.glb` is a rigged, animated dwarf made with [Tripo](https://developers.tripo3d.ai/)
from the concept `assets/concept/dwarf/miner-a.png`, then finished in Blender by
`tools/blender/build_dwarf.py`: about 4,900 triangles, one 2048 px base-colour texture, Tripo's
78-bone biped skeleton plus `R_Tool` (see below), a 112-triangle pickaxe, and eight in-place
clips: `idle` (Tripo's), `walk`, `dig`, `run`, `ramp_up`, `ramp_down`, `climb_up`, `climb_down` and
`ladder` (hand-keyed), plus two held carry poses. `dwarf_view.gd` draws it 0.86 m tall (a block is 1 m), turns it to face its walk or
its dig target, and plays `walk` while the sim reports `walking`, `dig` while `digging` and `idle`
otherwise (0.2 s blends, 0.2 s into the dig, 0.3 s out of it, 0.35 s from a walk to a stand). Walking onto or off a ramp plays
`ramp_up` or `ramp_down` at the rate where its stride matches the move; a climb plays `climb_up`
or `climb_down` (below). On a ladder he goes straight up or down with the sim, facing the
ladder's wall (the sim's facing), 0.23 from his cell's middle towards it (`LADDER_REACH`, the
distance the ladder clip is built for, asserted) as far as he is on the ladder: none on its
foot's floor and on its top, eased in over 0.4 of a level (`TerrierSim.dwarf_move`'s `ladder`,
`bridge::ladder_hold`), so he steps on and off with no jump; standing or digging in a ladder cell
off its foot he stays against it. While at least half on it he plays `ladder` (below), not run
free but put where his height says, so his feet are on the rungs and going down plays it
backwards; stepping on and off, the walk clip, blended. The ground ring lies on the slope; on a
ladder it is gone a third of the way on.
He goes down it from the side of its wall, so he never walks over the hole: the path search adds `HOLE_PENALTY` (eight flat
steps) to any other way into or out of the open cell over its top (`path::ladder_mouth`, `over_hole`), and he walks round;
over it only where there is no way round, as in a corridor one cell wide. There he turns his back to the hole, steps back to its edge
(`MOUTH_EDGE`, activity `edging`) and goes down facing the rungs; up, the same the other way (`dwarf_move`'s `mouth`, `_at_mouth`).

On his way, a foot that is down stays where it came down (`feet.rs` `holds`, let go as soon as the clip brings it forward; up to 0.2 m from
the clip's place, then it steps there): as he set off, turned a corner or changed gait his feet skated at up to his own speed.
And a foot that goes over the ground is lifted at least 0.04 m clear of it (`CLEAR`): the clips skim it. On a slope of 45 degrees his
short legs do not reach the foot uphill: it comes in towards the middle of him (`COMES_IN`), where the slope is lower, and its toes are
turned up out of the ground (`toes_out`). There his steps are short and quick (`FootPlacement.stride`, `RAMP_STRIDE` of the clip's length, played that much
faster), so a foot that is down is in reach all the while and stays put.
The gaits pass from one to the other in step (`dwarf_view.gd` `STRIDES`).

Every clip is made on flat ground. `FootPlacement` (`crates/gd/src/feet.rs`), a `SkeletonModifier3D` on the
skeleton, then puts each foot on the ground under it (`TerrierSim.ground_height`: the slope, or
the floor at either end of a ramp): the ankle moves up or down by that ground's height against
the ground under the body, the hips come down a little when a foot is lower, the leg bends to
reach (a two-bone solve, the knee keeping its bend plane) and the foot tilts with the slope. It is
faded out during climbs, whose clips place the feet on the step themselves. Every ramp move
crosses from a floor to a slope (and walks along a ramp row tilt the ground sideways), so clips
keyed on a 45° slope alone could not keep both feet on the ground; this one fix covers every
clip, which is why no foot sinks into a ramp. If the file is missing, the placeholder dwarf from
`props.gd` is shown instead (no foot placement), swinging its pickaxe on each hit. A soft ring under the dwarf (`dwarf_marker.gdshader`), in his map
colour (`TerrierSlice.dwarf_color`, as his see-through silhouette), keeps him easy to find
zoomed out and tells the dwarves apart (`shots/carry_ring.gd`, `--carry-ring-only`). The ground is darker under
each boot that is down (`_shade_soles`): the sun's shadow falls behind him, and he seemed to float. Needs
have their own shots (`shots/needs.gd`, `52*.png` to `55*.png`, `--needs-only`, in no other run):
the starting food in 3D and on the map, a dwarf eating, one asleep in 3D and on both maps, then
hovered with the journal's lines. A dwarf hurrying (see "Rules in this version") runs: the
`run` clip, at the rate of his shorter step; the 2D map's
lively glide follows the shorter step too. Its shot is a sheet of a hurried walk beside an amble
(`shots/pace.gd`, `57_paces_walk_sheet.png`, `--pace-only`, in no other run). The ladder tool
(see "Levels and the order tools") has its own (`shots/ladder.gd`, `58*.png` to `62*.png`,
`--ladder-only`, in no other run), on the full-screen map: first, the help (fails unless
two lines, more after H) and the tool bar naming Ladder, one cell per tool, within the window
less 12 px; a ladder placed and dropped (Esc, a
right click), placed again and taken four levels down (its preview on the map and in 3D),
ordered (fails unless the map shows the signs it will have, `↓` `↕` `↑`, on its levels), dug (its
middle, its foot and its top, the same signs; failing when L's message names another level),
hovered (fails unless the level line says "Can't dig: a ladder passes there" on its middle and
its top), the dwarf climbing it (59e, the dwarf full size on the ladder's fill; fails unless his cell is a ladder's), close in
the 3D view (59f), the same at the game's normal distance (59i) and close with the
camera turned half round, the ladder on the near wall (59j), a sheet of the ladder loop across a
level up (`59k_ladder_up_sheet.png`), off its top (61a); the ladder alone in 3D cut at its middle, its
foot and from the surface (60a to 60c: each fails unless its rungs' wood shows round the shaft);
the dwarf climbing down (61b), a sheet of a level down (`61f_ladder_down_sheet.png`), digging
beside the foot, standing at it (61c), an alcove past it, then a room dug in the rock behind the
ladder's foot (61e), then up from the foot after a walk to it (61d: fails unless the ladder kept
its wall). Those climbs run by hand in steps of 1/60 s and fail when the
drawn dwarf moves more than 5 cm in a step, or, wholly on the ladder, is not `LADDER_REACH` from his
column's middle towards its wall or (climbing) not facing it. Last a ladder up two levels into
the mountain's face, dug, its top shown on the level above (`59h`). Then, in a new game, ladders
over seed 42's hidden cavern south-east of the spawn (`62*.png`): ordered from a trench dug over it down to level 1 (`62a`), dropped
whole when its first swing finds the cavern (`62b`, `62c` on the cavern's level: fails unless the
journal tells it in one line, "Ladder 5 → 1 dropped: a cavern opens under level 4", and no order
or ladder sign is left on its column); the cavern known, not placed on the other trench cell
(`62d`), and from the wall beside it refused by the preview (`62e` one level down, the grey-blue
box over the block where it stops; `62f` down to level 1) and the click alike, nothing ordered
(`62g`: "Can't carve a ladder: open air under level 4"); from the meadow over that wall, ordered
part way and dug, one level of five (`62h`: "… · 1 of 5 levels; stops at level 5: open air under
level 4").
It runs the game by hand once ordered (kit.gd `step_until`). The drag guard is `shots/drag_guard.gd` (`64*.png`,
`--drag-guard-only`, in no other run): a drag under way in the 3D view, then L (and a release), the map full screen (and a
release on it), a level down, another tool's key, Esc, a release
over the tool bar, over the help and over the mini-map; each fails unless the drag is gone, no block was ordered, no
`SCRIPT ERROR` was printed and the HUD says the drag was dropped. Then the ladder tool, placed by a click, and a level down: it fails unless
the ladder is still placed, one level deep, nothing ordered, and unless Esc drops it.
The room drawn before its entrance is `shots/sealed_room.gd` (`66*.png`, `--sealed-room-only`, in
no other run; game time run by hand once the tool is picked): on the seed-42 map, a 4 by 4 room
dragged one block behind the mountain's west face: the level line over it first (fails unless it
says "no way in yet: the order would wait"), its preview (`66a`: fails unless the HUD counts
16 blocks) and queued (`66b`: fails unless all 16 are ordered and the level line over one says
"ordered, waiting: no way in yet"); a minute of game time, failing if any of it was dug or its
orders went; the face block in front of it clicked (`66c`: "Dig ordered", no waiting there, the
cursor away so the one ordered cell shows plain orange); a pocket ordered two levels under the
room's block behind the entrance, then on level 6 a click on the block between them, refused at
once (`66f`: fails unless the HUD gives the trap rule's reason and nothing was ordered); the
cancel tool over the waiting room: the level line (`66g`), the drag (`66h`: fails unless
the HUD counts 16 orders to cancel), released (`66i`: fails unless the HUD says "Cancelled 16
orders" and only the entrance and the pocket are left), then a click on the pocket on level 5
("Cancelled 1 order"); the room drawn again; run until every order is done, the room dug whole
on the map (`66d`) and in 3D (`66e`).

Dwarves never stop on one cell (see "Rules in this version"), but they walk through each other.
When two or more share a cell, pass through the same cell or swap two cells, they are drawn
aside, each the opposite way of the other, across the way one goes past the other, so that they pass shoulder to shoulder
(`TerrierSim.dwarf_offsets`, `side_offsets` in `crates/gd/src/bridge/side_by_side.rs`, `ABREAST`), whether they meet head on, cross, or one stands;
weighted by how close they are, eased in and out (`SIDE_EASE`), and two that walk together each keep the side they are drawn on, round corners too. One who sleeps or eats stays where he is, and who passes him goes all the way round; ring and dig effects follow the
model. The sim is unchanged by it. The hover line names every dwarf on the hovered cell
(`TerrierSim.who_on`: one dwarf gives his "why" line, several give each one's activity, as
`Halvar: digging · Dagna: walking`).

What the build script does to Tripo's download (`assets/characters/dwarf/source/04-retarget/model.glb`,
kept untouched):

- Right arm. Tripo's auto-rig put every right-hand joint on one point about 10 cm off the real
  wrist and skinned the whole right hand to `R_Forearm` (`R_Hand` holds almost no weight). The
  retargeted clips aim `R_Forearm` at that wrong point, so in `idle` and `walk` the right forearm
  stuck out sideways and backwards. Every `R_Forearm` key is turned by the same 39 degree rest-space
  correction, which puts the hand where the clip meant it (the left side is rigged right and is
  the reference).
- Tools. `R_Tool`, a bone without skin weights, sits in the right fist; the pickaxe hangs on it
  and `dig` turns it like a wrist. It is shown only while digging, and put away 0.3 s after.
- `dig`: 0.6 s, one loop per sim hit (`DIG_HIT_TICKS` = 6 ticks at 10 per second). A one-handed
  overhead chop, the left arm swinging against it, feet planted: lift (frame 3 of 18 at 30 fps),
  raise (5), cocked (8), a 3-frame strike, impact on frame 11 (0.367 s), held to 13, recover.
  The view does not let it run free: every frame it puts the clip where the sim's hit timer is
  (`TerrierSim.dwarf_next_hit_in`), so the impact frame lands on each hit, the first included. The
  `impact` signal of `dwarf_view.gd` fires on each hit, for effects to hook on.
- `climb_up` (2 s, 60 frames, the sim's 20 ticks): step to the wall, crouch, hop and catch the
  edge with both fists, feet scrabbling, pull up belly first and lean over, right foot then left
  foot onto the edge, stand, step to the middle of the upper cell. `climb_down` (1.2 s, 36 frames,
  12 ticks): step to the edge, crouch, hop off, land in a squat in the middle of the lower cell,
  stand. Both start and end on idle's first pose. Keyed in the script as targets for hips, lean,
  spine, head, fists and feet, solved with a two-bone IK per limb (the left fist is a point
  carried by `L_Forearm`, mirroring `R_Tool`, since the left wrist sits shorter). The clips are in
  place; the script records the body's path per frame (`root`, in blocks: along the move, up) and
  the spans where a fist or foot is planted.
- The view does not run the climb clips free either: every frame it puts the clip where the sim's
  progress through the move is, and moves the dwarf along the clip's `root` path from the start
  cell, so the planted hands and feet stay put in the world and the dwarf ends exactly in the
  next cell. The placeholder goes up then over (or over then down) on a smooth curve. A frame
  as long as the climb (a stall) runs the clip, which does not loop, to its end, which stops it:
  the view then plays it again where the move is.
- `walk` (40 frames, played about twice as fast; `_gait`, table `GAITS`, shared with `run` and
  `ramp_down`): one foot always down. The heel strikes with the toes up, the foot goes flat, then he
  rolls onto its ball, the toes staying flat on the ground (channels `ball_L`, `ball_R`: the toe bone
  bends); the arms hang and swing against the legs. About 3.6 steps a second at 1.25 m/s. The feet land and leave about as far ahead of the hips as behind (`back`), the heel lifts 25° at most: on legs this short a longer push behind reads as dragged. It replaced
  Tripo's, which at three times its speed looked frantic.
- `ramp_up` (26 frames, a loop of two steps): assertive, the torso leaning in about 13°, long
  pushing steps with high knees, fists pumping. `run` (36 frames, played about 2.3
  times as fast) and `ramp_down` (32 frames, 2.4 times) share the same table: a foot is
  down for about a third of the loop, so both leave the ground in turn and he goes far a step (3.9 steps a
  second at 2 m/s; the walk clip sped up took 4.5, the old careful walk down 6.6). A foot lands flat, rolls
  onto its ball and flicks up behind; bent arms swing against the legs. Downhill the weight is back, the
  feet lower, the arms further out, the head down to the footing.
  Keyed like the climbs (hips, lean, spine, head, fists, feet, two-bone IK), on flat ground; foot
  placement puts them on the slope in the game.
- `ladder` (24 frames, a loop of two rungs, 1/4 m; `ladder_keys`): hand over hand, the left fist
  with the right foot, then the right fist with the left foot, each moving two rungs a loop.
  Keyed like the climbs, in place, on the game's ladder (`LADDER_*`, mesher/props.rs's measures): the
  body moved onto the ladder's middle and raised, leaning back a little, head up; each foot planted
  half the loop with its toes on a rung, then swung up two rungs, out from the ladder and back in;
  each fist planted half the loop on a rail's face, from 0.15 model units over the shoulder down
  to just over it, then swung up on a straight arm, out from the ladder and over. This dwarf has
  no elbows to bend (shoulder to fist 0.32 model units, his belly 0.33 in front of his
  shoulders), so a straight arm only reaches the rails near shoulder height: the hips sway in and
  out and the shoulders turn (a spine `twist`, the ladder's alone) so each planted fist stays one
  arm from its shoulder, both at each hand-over. Built `LADDER_FRONT_M` (0.1875) from the ladder's
  front, the view's `LADDER_REACH` from the column's middle. The view places it by height:
  `loop_rise_m` a loop, frame 0 with his feet on a level's floor, so a planted foot is on a rung's
  top wherever he is, and down plays it backwards. A loop never ends, so the stall that can stop a
  climb clip (above) cannot stop it.
- `carry_stone`, `carry_log`: held right-arm poses for haulers, no longer played: `godot/gestures.gd` holds
  what he carries (see "Gestures" above). It still hangs on their bones without skin weights,
  `Carry_Stone` and `Carry_Log` (`DwarfView.hold_point`), which the gestures place.
- `godot/models/dwarf_clips.json`: the dig length and impact time, the ground speeds of `walk`,
  `run`, `ramp_up` and `ramp_down`, measured from each clip (the planted foot slides back at 0.489,
  0.770, 0.586 and 0.726 model heights per second), the climbs' length, root path and planted spans, and
  the dwarf height the clips were built for (the view asserts it matches), and the ladder loop's
  length, rise a loop, distance from the ladder's front and planted spans. The view plays each
  walk clip at the move's horizontal speed divided by its ground speed, so the feet do not slide:
  `walk` about 2x, `run` 2.3x, `ramp_up` 1.24x (1.2 s per move), `ramp_down` 2.4x (0.5 s per
  move).

On Windows, `winget install BlenderFoundation.Blender --version 5.3.1` puts it in
`C:\Program Files\Blender Foundation\Blender 5.3\blender.exe`: use that path for `blender` below.

To rebuild after changing the script (Blender 5.3.1, headless only, installed user-level as
`~/.local/opt/blender-5.3.1` with `blender` linked from `~/.local/bin`; the official Linux tarball
from <https://download.blender.org/release/Blender5.3/>):

```sh
blender -b --factory-startup -P tools/blender/build_dwarf.py   # writes dwarf.glb and dwarf_clips.json
blender -b --factory-startup -P tools/blender/check_dwarf.py   # mesh, weights, texture, idle/walk joints vs the source; dig loops; pickaxe vs body; climbs
blender -b --factory-startup -P tools/blender/render_dig.py -- "$PWD/out/dig"   # contact sheets of the dig (game angles, side)
blender -b --factory-startup -P tools/blender/render_climb.py -- "$PWD/out/climb" 3   # climb sheets, every 3rd frame
godot --headless --path godot --import
```

`check_dwarf.py` prints, per clip, where the hands sit relative to the chest before and after the
right-arm correction. For the climbs it fails if a clip does not start and end within 2 mm of
idle's first pose, if a planted fist or foot moves more than 2 mm in the world (root path
included), or if more than 40 body vertices go over 1 cm inside the step on a frame (up to about
30 brush the edge's corner); `CLIMB_DEBUG=1` names the bones inside, and makes `build_dwarf.py`
print each frame's IK misses. For `ladder` it fails if the loop does not close within 2 mm, a
planted fist or foot moves more than 2 mm once carried up at `loop_rise_m` a loop, a planted
sole is more than 5 mm off a rung's top, or more than 40 body vertices go over 1 cm into a rail,
a rung or the wall on a frame (about 20 do: the fists holding the rails, the belly brushing the
rungs). For `run`, `ramp_up` and `ramp_down` it fails if the loop does not close
within 2 mm or a planted foot slips once carried at the clip's ground speed. For the carry poses
it fails if the item (game size, on its carry bone) or the right forearm and hand go more than
1 cm into the body, or the item comes within 2 cm of the head, helmet or beard. `render_climb.py`
writes `climb_up_side.png`, `climb_up_iso.png` and the same for `climb_down`, with the step drawn,
and `ramp_up_side.png` / `ramp_down_side.png` (a loop, moved at the clip's ground speed), and
`ladder_side.png` / `ladder_iso.png` (a level of the ladder loop on the game's ladder, the dwarf
moved up as the game does). `render_dig.py` writes `dig_iso.png` (a row per camera turn, every frame)
and `dig_side.png`, with a block where the dwarf digs.

The GLB is tracked in git (1.8 MB): Tripo deletes outputs after 7 days, and a new generation
costs credits and gives a different model. The texture the import extracts next to it is
ignored and recreated by `--import`. Task ids, options and costs (85 credits, 0.85 USD) are in
`assets/characters/dwarf/manifest.json`, with the downloads under `assets/characters/dwarf/source/`.

To regenerate the Tripo model itself (with `tripo-cli`, `TRIPO_API_KEY` in the environment; prices
on <https://developers.tripo3d.ai/en/pricing>), then rebuild as above:

```sh
tripo make assets/concept/dwarf/miner-a.png --model H3.1 -p smart_low_poly=true -p face_limit=5000 -p pbr=false
tripo anim check <model task id>                                   # free; stop unless riggable
tripo anim rig <model task id> --model v3.0 --rig-type biped --spec tripo --out-format glb
tripo anim retarget <rig task id> --animation preset:idle preset:walk --animate-in-place --out-format glb
cp <retarget output>/model.glb assets/characters/dwarf/source/04-retarget/model.glb
```

A new rig may not have the right-hand fault: `build_dwarf.py` measures it and corrects the
forearm only when the right-hand joints are misplaced (see "Dwarf bases" below).

## Dwarf bases (`--base`)

`build_dwarf.py` and `check_dwarf.py` take `-- --base <id>`; without it they work on `legacy`, the
miner above. `base_masks.py` writes a creator base's colour zones and body regions and is
always run with `--base`. The bases, their Tripo downloads, outputs and body-dependent
settings (grip, climb grab, ramp strides, foot fix) are in `tools/blender/dwarf_bases.py`; the
clips' timing, poses and IK are shared, so every base gets the same seven clips at the same sim
timings, and `ladder` and the carry poses where `dwarf_bases.py` declares them (both do).

`male_v3` is the modular male base of the game's dwarves and the character creator: bald, in briefs, barefoot, with open
hands and five weighted fingers (Tripo task ids and costs in
`assets/characters/dwarf-male-v3/manifest.json`). It builds into `godot/models/bases/male_v3/`
(`male_v3.glb`, `clips.json`), where `base.json` puts it in the creator's catalogue with its colour
zones (`zones.png`) and body regions (`regions.png`). What differs from the miner:

- No forearm fix: its right-hand joints mirror the left ones (the build measures this and logs
  it).
- Feet: Tripo's `idle` puts the toes under the floor.
  The build pitches each such foot about its ankle, toes or heel up, by the smallest angle that
  brings it back; every foot vertex then stays within 6 mm of the floor, which the check enforces.
- Pickaxe grip: the handle lies across the open palm in front of the fingers' roots, and `dig`
  closes each finger round it joint by joint (the angles that hug the handle closest without
  entering it), the thumb swung across the palm and over the handle. The check fails unless,
  seen down the handle, every finger turns at least 80° round it and the thumb at least 45° the
  other way (a fist with the handle pushed through the fingers fails).
- Climbs: the hands hold on by the middle of the curled fingers (`R_Hold` and its mirror image,
  points carried by the hands), and close half way on the ledge; the check fails unless every
  fingertip rests on the ledge's top near its edge while the hands hold it.
- Ladder: his arms bend, and his legs are short: his fists are 0.89 of an arm from his shoulders
  (`ladder_arm`), elbows out and down, which brings his feet onto the rungs (with straight arms a
  planted foot slid 34 mm; nearer, his nose goes into the rungs). Each hand, its palm turned to its rail and
  the wrist straight (`ladder_hands`), closes round its rail and opens on the way to the next hold,
  so the check does not count the hands' vertices inside the rails.
- Hands: Tripo's `idle` folds the thumb into the palm and hooks the fingers; the build
  holds them as modelled, a little bent (`relaxed`). It also turns the hand 88° about the forearm,
  all at the wrist, which creased the skin: it is now shared with the forearm's two twist bones,
  which Tripo leaves without weight (`forearm_twist`; the check counts a forearm, its twist bones
  and hand as one). Clothes take the body's weights, so sleeves turn with it.
- Feet: Tripo's `idle` slides them up to 5 cm along the floor while the hips stand still; the build
  holds them where its first frame has them (`idle_still`, `plant_idle`).
- Digging, both hands hold the pickaxe (`dig` in `dwarf_bases.py`, `make_two_handed_dig`): each key
  places the pickaxe, the hands go where it is held, the arms follow. His arms are short: he turns his
  back, his right foot behind (`feet`), and cocks it behind his right shoulder, that hand up the handle
  (`slide`), never over his head; it slides back down as he strikes, his knees bent, the point going into
  the block's face. The places were searched for both hands to reach them, clear of the belly and head. The check wants both hands wrapped round the handle all along.
- A foot on a stone (`dwarf_view.gd` `_use_stone`): standing idle by a loose dug stone, a wild mossy one or a stump
  (`TerrierView.footrest`), he takes a step, at most 0.5 m and never off his floor, so that it is before one of his
  feet, and rests that foot flat on it (`feet.rs` `perch`). The leg opens to his side, turned in the hip
  (`PERCH_OUT`), the shin upright and the thigh level; the other leg is straight under him (`posture.rs` `PROP_OVER`). His body turns
  `STONE_TURN` away from what he faces, so the knee points there and his head turns back to it. The leg is the one
  that opens his body to the camera (`_seen_from`): from the other side one saw his seat. One hand is on his
  hip, the other on the knee, at his beard or talking (`PROP_HANDS`). He takes the foot down when he turns or
  leaves. Only the view moves him: the rules know nothing of it.
- A hand at his face (`gestures.gd` `ON_HEAD`: at his jaw, his mouth for a yawn, his eye) goes with his head. Turned away
  from it, the head took the arm across his chest and wrung the sleeve: he uses the hand on the side he looks to
  (`_near_hand`), and turns his head at most `HEAD_AWAY` from it.
- His back on a wall or a tree (`dwarf_view.gd` `_lean_on`): standing idle for `LEAN_AFTER`, alone or in a chat, with no
  stone for his foot, he turns his back to what stands beside his cell, steps to it and leans on it (`posture.rs`
  `lean_back`), ankles crossed or feet apart, his hands at his belt, on his hip or in his beard; a speaker's go on
  talking. `TerrierView.backrest` (`backrest.rs`) says what he can lean on and how far it is, a raw wall's facets counted
  (`mesher::stands_out`): a full wall without a torch or a ladder, or a tree, and nothing an order is on: dug, carved,
  smoothed or felled. It is asked every frame, so he is off a wall as soon as it is ordered, before it goes. In a chat
  the other must be within `LEAN_SIDE` of straight ahead: his back stays on it and his head turns. Not with the walls
  drawn low, nor sitting down: he steps back to his place first. Shots: `--lean-only` (`shots/lean.gd`, `97*.png`, in no other run).
- Looking out (`dwarf_view.gd` `_look_out`, `TerrierSim.dwarf_lookout`): on a height with a view, his hands free and not tired, he
  turns to it, steps to its edge (`LOOKOUT_STEP`) and looks along the horizon (`gestures.gd` `HORIZON`), a hand over his eyes under his hat's
  brim (`visor`), one in his beard, or both on his hips (`LOOKOUTS`); his eyes still go to who works or talks before him.
- Standing where a pile, a crate or a bush is, a dwarf steps out of it, to a free side of his cell or its corner
  (`DwarfView._step_out`; `piles`, `TerrierView.bush_at`): in the 3D view only, the sim has him in the middle still.
  He keeps clear of where the others are drawn or go (`_alone_at`), and moves again when one comes too near.
  His body turns along his steps. To eat or sleep there he goes to the side his legs or his length pass it on (`_place_to_rest`).
- Going down to rest and getting up (`dwarf_view.gd` `_rest`): to eat he sits down in 1.1 s, bending ahead
  over his feet, his hands on his knees, slow at first and at the end, and has the loaf once he is down. To sleep he sits down the
  same way, lays his hat on the floor with his right hand and rolls onto his side in 1.2 s. He is up again by
  the end of the meal or the sleep (`TerrierSim.dwarf_rest_left`), as he may walk off at once; called away
  sooner, he gets up three times as fast.
  Getting up (`rise`), he pushes on his knees, his head comes up before his back (`RISE_HEAD`) and his arms fall
  to his sides (`RISE_PUSH`), where they stay a moment (`RISE_AFTER`): the clip left him bent double, a fist up.
- Resting (`eat`, `sleep`, `make_rests`): eating he sits on the floor, legs out, a loaf between
  his palms, elbows down, brought up to his mouth and tilted there (it hangs on the bone `Eat_Loaf`, shown by `dwarf_view.gd` only then); asleep he curls up and
  breathes slowly, eyes shut (`face_layer.gd` `shut`). The clip has him upright: the view lays him on his side.
- Arms: Tripo's `idle` rests the hands on the hips; the build swings both arms 11° out
  at the shoulders (`arms_out`) so they hang clear of a worn tunic and belt. The other clips start
  from `idle`'s first pose, so they start and end in it too; the check skips the arms when it
  compares `idle` with Tripo's.

```sh
blender -b --factory-startup -P tools/blender/build_dwarf.py -- --base male_v3
blender -b --factory-startup -P tools/blender/check_dwarf.py -- --base male_v3
blender -b --factory-startup -P tools/blender/base_masks.py -- --base male_v3   # zones.png and regions.png
godot --headless --path godot --import
tools/xvfb-godot --path godot res://probes/male_v3_shots.tscn -- --out="$PWD/out/male_v3"   # turntable, hands, dig grip, climb, ramp, game view
```

The legacy build must stay byte-identical when the shared code changes: compare the sha256 of
`dwarf.glb` and `dwarf_clips.json` before and after, and `check_dwarf.py`'s output.

### Face rig (`male_v3`)

`tools/blender/face_rig.py` gives a base with a `face` entry in `dwarf_bases.py` (only `male_v3`)
a face: bones, weights and expression poses. `build_dwarf.py` adds it before the clips and writes
`face.json` next to the GLB; `base.json` names it (`"face": "face.json"`) and the creator plays it
over any clip. The legacy miner has none.

- Bones: 13, appended after the base's own joints, which keep their names, rest and order
  (the build fails otherwise). All deforming, unconnected, children of `Head`: `Jaw` (pivot
  below the ear, tail at the chin), `L_/R_Eyeball` (at the eyeball's centre; the clips turn them),
  `L_/R_LidUpper`, `L_/R_LidLower` (also at the eyeball's centre, so a lid turning over the eye
  keeps its distance from it), `L_/R_BrowInner`, `L_/R_BrowOuter`, `L_/R_MouthCorner` (on the
  skin; they move, not turn).
- Weights (numpy, no weight paint; each face bone's share comes out of the vertex's `Head`
  weight): the chin and lower lip wholly on `Jaw`, the upper lip none of it, blended at the
  mouth line and towards the pivot over the cheek; corners a flat-topped falloff; lids by
  elevation about the eyeball's centre, per column of the eye's opening, so turning a lid by
  `blink`'s angle lands every lid vertex on the line where the lids meet (the eye's own surface
  folds under them); brows on the brow ridge, inner and outer; no side's bone on the other side;
  at most 4 influences.
- `face.json` (generated; model axes +X forward, +Y left, +Z up, model units): the bones' heads,
  and per pose and bone a turn (rotation vector, degrees, about the bone's head) and a move, as
  deltas in the head's rest frame. Poses: the expressions `neutral`, `calm`, `happy`,
  `surprised`, `angry`, `sad`, `tired`, `effort` (large, brows above all: a beard hides the mouth, and the
  brows are modelled stern, so `neutral` looks cross and the game shows `calm` instead); `blink` (a little past closed, so the lids overlap); `talk_jaw` (the jaw at
  its widest, 5°) and `talk_corners`. Poses blend linearly; the jaw's turn is kept within
  `jaw_max_deg`. The mouth corners follow the jaw at 0.5, baked into every pose that opens it;
  the lids follow the eyeballs at `lid_follow` (0.15), applied by the creator. `timing`: blinks
  2 to 6 s apart (2 frames closing, 1 held, 4 opening), expression changes over 0.35 s, talk
  syllables 0.11 to 0.22 s, opening the jaw 0.2 to 0.45 of its widest, an accent (0.75 to 1)
  every 3 to 6 syllables, a pause (0.25 to 0.5 s) every 6 to 11.
- Pieces follow the face: `face_rig.follow_face(piece, body, armature, bones)` skins a head
  piece from the body's weights at the nearest point of the head's skin, kept to the bones it
  should follow (the rest of its share on `Head`): beards and the moustache `Jaw` and the mouth
  corners, eyebrows their brow bones and the upper lids (the brows sit just over the lids' fold,
  which bulges forward as a blink turns it down). Such a piece is `skinned` in the catalogue.
  Hair and headwear stay rigid on `Head`. A new face piece (a modelled beard) calls the same
  function before its skinned export (`fit_pieces.write_skinned`).
- Layering: the glTF export writes a track for every bone in every clip (checked by importing
  `male_v3.glb`: every bone, the face's included, in each of the seven clips), the face bones at
  rest. So the creator does not mix clips: a
  `SkeletonModifier3D` (`godot/creator/face_layer.gd`, which says how much of each pose shows; `crates/gd/src/face.rs` `FacePoses` puts them on the bones), run after the AnimationPlayer has posed
  the skeleton, sets the face bones' poses from `face.json`, all but the eyeballs, which stay
  the clip's. The simplest layering that works on top of any clip; no AnimationTree, no blend
  masks, no second track set. The layer fails to load if a face bone is not where `face.json`
  puts it.
- Checks (`check_dwarf.py -- --base male_v3`): the weights are the source's with the face
  bones counted as `Head` (but the chin and lower lip, wholly the jaw's); the face bones on
  `Head`; at most 4 weights; no side leaks; chin on the jaw, upper lip off it; each pose folds no
  triangle over (in `blink` the eye's surface and the lids' edges fold under the closed lids and
  are left out); the jaw opens the mouth; in `blink` no ray from the front through the eyes'
  openings meets an eyeball (and with the eyes open some do). `fit_pieces.check_clips` also
  checks each face pose for contacts (counted with `idle` and `walk` for the 25 mm gate).
- Creator checks (`--shots`, `--only=face` alone): every face piece of the catalogue
  (placeholders aside) follows the face: per pose, its vertices within 6 mm of the skin, paired
  with the nearest skin vertex, move with that skin by at least half (a rigid piece scores 0); and
  each pose's close-up differs from neutral in at least 1 % of its pixels.

```sh
blender -b --factory-startup -P tools/blender/build_dwarf.py -- --base male_v3   # also face.json
blender -b --factory-startup -P tools/blender/check_dwarf.py -- --base male_v3
godot --headless --path godot --import
tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/face-rig" --only=face
```

### Pieces for `male_v3`

`tools/blender/fit_pieces.py` fits the B2 pieces (Tripo models from
`assets/concept/dwarf-variants/pieces-v1/`; tasks, costs and balances in each
`assets/characters/pieces/<id>/manifest.json`) to the built `male_v3` and writes them into the
catalogue: `top/tunic_a` (skinned: tunic, belt and buckle), `beard/beard_b` (skinned to follow
the face, see "Face rig") and `headwear/helmet_b` (rigid, on `Head`), each with a colour-zone mask.
`--finish` stops at the tunic's retexture check since the face rig went in (see ETUDE.md): `--beard`
writes the beard alone.

- Tunic: Tripo's garment scaled over the torso in the bind pose, then pushed out only where the
  skin comes within 6 mm, each push spread over 6 cm so the cloth keeps its own shape. Weights
  from the body; on the skirt (below just above the crotch) they are blended over 5 cm, so its
  two faces and the slits' edges move together. The belt is the tunic's own belt band lifted off it and thickened, with a
  buckle; both take their weights from the tunic. It covers `hips` only: the shoulders and upper
  back show past its straps and neckline.
- Its texture comes from one `tripo model texture` pass on body + tunic + belt + buckle, guided by
  `guide-tunic-a.png` (`assets/characters/pieces/tunic-a/retexture/`): `--finish` checks that
  Tripo kept our triangles and UVs, takes the tunic, belt and buckle images (the body keeps its
  own texture) and grows their islands into the gutters.
- Helmet: level, centred on the cranium and lowered until it rests on the skull, at the size
  that puts its brim just above the brows (eyes and brows visible, ears free, lamp looking
  ahead), then set 10 mm back and 5 mm up from that rest (brim at 0.866 m), so the brim no
  longer hides the eyebrows; the fit fails if the brim comes down over the brows, or if helmet
  and beard touch. Beard: slid back onto the jaw below the nose; its top narrowed toward the
  face's width over the jaw (never widened), the whole of it drawn back until the moustache meets the
  nose and lip (`hug_face`), then its rim and inside seated on the cheeks, jaw
  and upper lip (vertices within 40 mm of the skin moved to it, their neighbours following
  within 20 mm; not under the chin, where it met the chest in `idle`); the lips painted in its
  mouth recess are kept out of the hair zone.
- Checks, every clip: tunic, belt and buckle inside an uncovered body region, beard and helmet
  inside the body and the body inside them, by piece and region, with the count and the depth.
  It fails on a contact deeper than 25 mm in `idle` or `walk`; the other clips are reported
  (brief contacts in the extreme poses: the crouch at the top of `climb_up`, the beard against
  the chest when `dig` bends forward).

```sh
blender -b --factory-startup -P tools/blender/fit_pieces.py                 # fit and check; writes the retexture input
blender -b --factory-startup -P tools/blender/fit_pieces.py -- --finish     # also writes godot/models/parts/
godot --headless --path godot --import
```

The fitted scene is saved to `out/fit-pieces/fit_pieces.blend` to look at. A change to the tunic's
triangles or UVs needs a new retexture pass (10 credits); the finish step refuses a mismatch.

### Identity pieces for `male_v3`

Hair, beards, moustache and eyebrows, all for `male_v3` only, all coloured by the shared hair
colour (beards and moustache by `beard`, which follows it).

- `tools/blender/fit_identity.py`: two Tripo models, each of a sheet of four v3-b busts wearing
  the pieces in grey (`assets/characters/pieces/identity-h` and `identity-b`, concepts in
  `assets/concept/dwarf-variants/identity-v1/`). Each bust is split by its texels (grey: the
  piece; the rest: the head, dropped, as are the eyebrows Tripo painted), laid on male_v3's head
  by its skin (trimmed ICP, then a smooth warp onto his skull), its jagged rim trimmed, and pushed
  off the skin. Hair Tripo painted skin-coloured where it did not see it (the back of the head) is
  kept and greyed. The braids' front braid is cut off and the back one mirrored, and their front
  drawn down the forehead to the crop's hairline (Tripo's was high, the temples bare), the near
  white patch at their temples darkened (`BRIGHTEST`); the crop's lock in the ear is cut off
  (`IN_EAR`) and its rim cut round the ears (`EAR_ARCH`); crop, long hair and braids are lit by their own shape, Tripo's normals dropped (`own_normals`); the topknot's nape is pressed flat above the brim line (`PRESSED`), to stay under the tighter hats; the long hair's right side, torn open over the ear, is his left one mirrored. `-- --regions` writes only the region maps again, the pieces left alone.
  - `hair/hair_topknot`: rigid on `Head`. `hair/hair_crop` (rigid, the neck came out through its nape
    when he bowed his head; its pitted crown is evened, `even_crown`), `hair_long`, `hair_braids`: skinned
    on `Head`, the neck and the spine (rigid, they went 30 to 35 mm into the upper back in
    `walk`). Each has a region map (see "Head layers"): below the brim line `hair_long`, above it
    the crown `hair_top`, the back `hair_back`, the rest `hair_sides` (the brim line is 20 mm
    over hard hat B's brim, 0.866 m, 10 mm for the topknot: where the hat meets the head, so the
    cut edge is out of sight; the fit fails if the helmet's brim moves); hair standing more than
    25 mm off the skull above the brim line is `hair_top` too, and so is all of the topknot's
    hair above it (its shaved sides hug the skull: a hat's shell came down through them).
  - `beard/beard_short`, `beard_braided`, `beard_forked`, `moustache/moustache_handlebar`:
    skinned to follow the face (`Jaw` and the mouth corners, "Face rig"); the mouth is left open. The three beards' rim and inside are seated on the face
    as beard B's are (their gaps were up to 17 to 30 mm). The moustache of the sheet was two torn halves
    with bare skin between them: `tools/blender/make_moustache.py` models it instead (two lobes that meet under
    the nose, no texture, material `moustache`) into the same GLB. Run it after `fit_identity.py -- --finish`,
    which writes the torn one, its texture and its mask back (delete those two, and give the sidecar's
    colour `"material": "moustache"` again).
  - `tools/blender/finish_beards.py` finishes the four beards on their built GLBs: run it again after a rebuild
    (a second run changes nothing). Their sideburns stopped in a stump on the cheek: it lays a strip of hair on
    the skin before the ear, from inside the beard up to a round end at the temple, under the hair or the hat's brim.
    The moustache of `beard_short`, `beard_forked` and `beard_braided` was two stubs beside the nose, the lip
    bare between them: it sinks them in the skin and lays two lobes that meet under the nose, as the handlebar's.
    From above, as the game shows them, the nose and the brim hid all of these three but a strip of one cheek, which
    read as a moustache put on askew: it brings the chin's beard out past the nose (`CHIN_OUT`). Their moustache, and
    the handlebar, are as far out as the nose and wider than it: thinner, they showed from the front only, and from
    above the face was bare skin over a black lump.
  - `tools/blender/finish_hair.py` finishes the topknot and the braids the same way (the braids after
    `mend_braids.py`): they stopped above the temples, the sideburns alone on bare skin once the hat was off. A lock
    comes down from inside the hair over each sideburn's end (`LOCKS`).
  - Every piece is an open shell (double-sided) with a mask, `r` on the whole piece.
  - Checks: each hair piece against each beard and the moustache, beards and moustache against
    hard hat B, and every clip (only pieces going into the body: the body under an open shell is
    not "inside" it), and every face pose. It fails on a contact deeper than 25 mm in `idle`,
    `walk` or a face pose. Long hair and
    braids touch the full beards along the sideburns, as hair does.
- `tools/blender/make_eyebrows.py`: three eyebrows modelled in Blender, no Tripo (`eyebrows/brows_bushy`,
  `brows_thin`, `brows_stern`): strips cast onto the brow ridge from the front, skinned to follow
  the brow bones and upper lids ("Face rig"), one material `brow` tinted by the hair colour, low
  enough that hard hat B's brim leaves them visible and high enough to clear the upper lids' fold
  (the fit fails if one comes below 0.819 m). Checked against hard hat B, the square beard,
  every clip and every face pose.

```sh
blender -b --factory-startup -P tools/blender/fit_identity.py -- --finish   # fit, check, write
blender -b --factory-startup -P tools/blender/make_eyebrows.py -- --finish
godot --headless --path godot --import
```

The fitted (unrigged) pieces are saved to `out/fit-identity/fit_identity.blend`. The textures are
Tripo's 2048 px sheet, shared by the four pieces of a sheet: close up they are soft (see ETUDE.md).

Procedural beards (shelved 10 Dec 2026): `tools/blender/make_beards.py` models a beard in Blender
from `male_v3`'s own face, no Tripo. Three iterations of one test, `beard_short_proc`, were judged
by an independent visual review: placement and proportions pass, but in close-up the surface
reads as carved wood and the moustache as stuck on, and the approach stopped converging. Its
output is not in `godot/models/parts/`; run the script to rebuild it. The Tripo beards stay
until close-up quality matters (first-person view). It is two closed shells laid on the skin: a band from sideburn to sideburn
round the chin (cheek line, neckline and thickness are curves in the script's `STYLES`; the
sideburn's length, width and taper are parameters of their own), and a moustache of two round
lobes parted under the nose, mirrored left to right, which pass over the mouth's corners and
end in the band; the lower lip shows under them. The rims lie under the skin and the thickness
starts from nothing at the cheek line and at the back of the jaw. The band is cut into locks of
uneven width and length. One material, `beard`, with a small generated grey texture (each lock
lighter at its top, darker at its lower end and in its creases, fine hairs; never under 0.6 of
its mean) that the beard colour multiplies. Rigid on `Head`.
The script fails if a vertex is in the nose or above the nostril line under it, if a rim or an
inside sheet floats more than 2 mm off the skin, if the mesh is not closed, over 6000
triangles, if the moustache is not symmetric or stands more than 5 mm in front of the lips in
profile, or if the beard goes more than 25 mm into the body below the head in `idle` or `walk`
(the other clips are reported: the beard under the chin meets the chest by up to 23 mm in
`climb_down` and `ramp_down`). `godot/creator/tests/beard_shots.gd` shoots close-ups of beards
in the creator, in the bind pose (head straight).

```sh
blender -b --factory-startup -P tools/blender/make_beards.py -- --finish
godot --headless --path godot --import
tools/xvfb-godot --path godot --script res://creator/tests/beard_shots.gd -- \
    --out="$PWD/out/beard-proc/v3" --beards=beard_short,beard_short_proc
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
  the bites taken out of it, more and bigger with each hit (`damage`), the first where the pickaxe lands, and paints the broken rock at their back, along flat facets, with cracks
  round them: the ground's mesh is not touched, so a block costs one small draw while it is dug. A flash and a slight bulge on each hit; gone at the
  break. A ramp has cracks alone, on a wedge.
- Pieces as big as the bites come off with the chips, 2 a hit and 7 on the break (`CHUNKS_HIT`).
- Struck over him: grit and a veil of dust come down from the block's foot (`_spawn_grit`), or from the level cut when that hides the block, so that one sees
  what he is at.
- 2D map: the cell flashes on a hit, stronger and growing on a break (one `ColorRect`).

The struck face is the side facing the dwarf's cell, or the top for a block at its floor level;
on a ramp it is the slope when the dwarf is on its low side (or above it), else the side facing
him, and the crack overlay, flash and ghost are a wedge over the ramp, the chips and dust thrown
from the slope (`crates/gd/src/hit.rs`, tested; the bridge adds `face`, `kind`, `color` and `top_color` to each
`dig_hit`). The swing lands at knee height, or over his head for a block above (`gestures.gd` `strikes_over`): the
effects are placed on the real target's face, not on the pickaxe.

## Character creator

A test scene for modular dwarves. It defines a dwarf's identity: base body, skin colour, hair
style, beard, moustache, eyebrows, hair colour, eye colour and underwear colour. It also previews
equipment (outfit, headwear, top, bottom, footwear, gloves, back, hand item, accessory). Pieces are recoloured from curated palettes, and the dwarf plays every clip.
The game uses its rig, catalogue and pieces (see "Dwarf looks"), not its scene.

```sh
godot --path godot res://creator/creator.tscn
```

- It opens on the "Modular miner" preset (`creator.gd` `START_PRESET`: `male_v3` in the belted
  tunic, square beard and hard hat); if that preset is missing or does not load, on the
  catalogue's default base, bare.
- Left panel, in two sections (the catalogue's `sections`): "Identity" (the base body, every
  base in the catalogue listed, the default base first; then hair style, beard, moustache,
  eyebrows) and "Equipment (preview)" (headwear, top, bottom, footwear, gloves, back, hand item,
  accessory). One row per slot: ‹ › step through the pieces that fit the base, with "None"
  between the last and the first; a name too long for the row ends in "…" (the whole name in its
  tooltip). PLACEHOLDER pieces (stand-ins for pieces not made yet) are left out of the rows and
  of Randomise unless "Show placeholders" is ticked; a placeholder worn anyway (from a preset)
  still shows, with its tag, and ‹ › step from it as from "None". Tags under a worn piece say if
  it is a placeholder, rigid (and on which bone) or skinned, if another piece hides it, and which
  of its own regions are covered (hair under a hat).
- Right panel, colours in the same split. Identity colours: skin, hair, the base's own zones
  (underwear and eyes on `male_v3`; the fused tunic on the legacy miner) and the identity pieces'
  own zones. The hair colour drives hair, beard, moustache and eyebrows; "Separate beard colour"
  gives the beard and moustache their own (its "·" swatch puts them back on the hair colour).
  Equipment colours: each worn equipment piece's zones. The "·" swatch is the original or the
  piece's default. Views: Turntable
  (drag to orbit, right drag to pan, wheel to zoom, auto-spin), Game view (the game camera:
  its lens and its 35° angle, at the game's default zoom (`camera_rig.gd` `ZOOM_DEFAULT`, read
  from there), the dwarf on grass with his ground ring; Q / E
  or the buttons turn it) and Hands (left, right or both, following them through the clip).
  "Reset view" puts the current view back. Animation: any clip of the base, play / pause (Space),
  speed, frame scrub, and the clip's prop (a one-block ledge for the climbs, a 45° ramp, a rock
  block for dig, in the game's block colours: `TerrierSim.block_palette` and `block_jitter`, the
  chunk mesher's own; the lighting is the game's `environment.tres` and `sun.tscn`). Climbs follow their root path from
  `dwarf_clips.json`; ramp clips walk up or down the ramp at the clip's own ground speed with
  foot placement on. Face (a base with a face rig, see "Face rig"): the expression, random
  blinks (on by default) and talk, over whatever clip plays. Presets: save, load, randomise,
  reset.
- The game view is at true size only at the game's window height (720 px by default): the UI
  scales up with bigger windows, the 3D view does not.

Screenshots and checks without a desktop (exit code 1 on failure): the UI as it opens
(`00_ui_at_start`), then, with "Show placeholders" ticked, the UI with the legacy dwarf, rigid
placeholders on (walking, and at the dig's impact), the skinned binding test (below), the game
view (default zoom, a 4x crop of the dwarf, zoom 12), the hands, contact sheets of both climbs,
both ramps and the dig with their props (frames alone in a folder each), the regions test (below:
`10_regions_shell`, and `10b_*` with the shell's own mesh turned off, showing the hole), the head
layers (`12_*`, see "Head layers"), the start preset's face under its hard hat
(`13_face_under_hat`, and `13b_face_under_hat_<eyebrows>` for an eyebrow piece the hat hides), a sheet of every skin swatch per base (`11_skin_<base>`: top
row as the creator shows it, bottom row the swatch colour itself as a flat albedo), and a
randomised dwarf. It fails on a catalogue problem, a creator that does not open on its start
preset and the default base (listed first) or offers a placeholder before "Show placeholders" is
ticked, a piece that does not go on, a skinned mesh not bound to the base's skeleton, a hidden
piece still shown, a broken conflict or covering rule, hair drawn under a hat that covers it (or
the hair it leaves out not drawn), a beard, moustache or eyebrows hidden by headwear that does not
say so, a game view not at the game's default zoom, a body region drawn under a piece covering it
(or a region next to it not drawn; only pixels the region itself changes count), skin in the hat's
shadow more than 10° of hue off the lit skin or keeping less than 0.7 of its saturation, an eyebrow
piece showing less than 70 % of its pixels under the start preset's hat (counted with the sun's
shadows off, so its own cast shadow does not count), skin swatches that do not get darker in the palette's order,
are not skin-like (red over green over blue), show more than 2 % more near-white skin than the
flat swatch colour does, render more than 8° of hue off the swatch, or keep a smaller share of the
swatch's saturation than the base's original texture keeps of its own skin albedo in the same view
and light (less 0.05), or a preset that does not load back the same (format 2, identity and
equipment apart, with a separate beard colour) or does not load whole:

```sh
tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/creator"
```

### Catalogue contract

Everything the creator offers is read from files; nothing in its code names a base or a piece.
New files need `godot --headless --path godot --import` once (GLBs and textures are imported).

- `godot/models/catalogue.json`: `default_base` (the id of the base the creator starts on and
  resets to, listed first in the base selector; the others follow by name; missing, or naming no
  base that loaded, is a catalogue problem, and the creator then falls back to the first base),
  `sections` (`identity` then `equipment`, the preset format's two parts, each with a label and
  an optional note), `slots` (id, label and section, in display order: hair, beard, moustache,
  eyebrows in identity; headwear, top, bottom, footwear, gloves, back, hand_item, accessory in
  equipment), `shared_colours` (colours the whole dwarf shares, each with a palette: `skin`,
  `hair`, and `beard`, which has `"follows": "hair"`: it takes the hair colour unless chosen
  apart; a following colour must follow one that follows none), `piece_regions` (the region names
  a piece's own region map may use: `hair_top`, `hair_sides`, `hair_back`, `hair_long`) and
  `palettes` (name: list of `{name, colour}`, sRGB hex).
- `godot/models/bases/<id>/base.json`: a base body. The folder name is its id.
- `godot/models/parts/<slot>/<id>.json` next to `<id>.glb`: a piece. The folder is its slot, the
  file name its id (unique within the slot).

Paths in a sidecar are relative to the sidecar's folder, or `res://...`. Every sidecar has
`"format": 1`. A sidecar that breaks a rule below is left out, with the reason in the log and on
screen.

Base (`base.json`): `name`, `note` (shown under the selector), `placeholder` (optional), `model`
(a GLB with one Skeleton3D, its skinned body and an AnimationPlayer), `clips` (the
`dwarf_clips.json` format: `height_m` scales the model; climb root paths and ramp ground speeds
are used when present), `facing` (the model's forward axis: `+X` for Tripo), `hands` (two bones
the hands view frames, left then right), `dig_tool` (optional: a node shown only during `dig`),
`mask` (optional: an RGB texture, one colour zone per channel), `colours` (zones, below) and
`regions` (optional: the body's regions, for hiding them under pieces: `map`, a texture in the
model's UV space holding 25 times the region id per texel, read unfiltered; `channel`, `r`, `g` or
`b`; `ids`, region name to id, 1 to 10, 0 meaning no surface). The legacy miner points at
`models/dwarf.glb`, its clips and the probe's `dwarf_regions.png`, and has no regions; `male_v3`
has nine (`head`, `torso`, `upper_arms`, `forearms`, `hands`, `hips`, `thighs`, `shins`, `feet`).

Piece (`<id>.json`):

| Field | |
| --- | --- |
| `name`, `slot` | Display name; `slot` must match the folder. |
| `placeholder` | `true` shows a PLACEHOLDER tag, and leaves it out of the slot rows unless "Show placeholders" is ticked. |
| `mode` | `rigid` or `skinned`. |
| `bone` | Rigid only: the bone it follows. |
| `offset`, `base_offsets` | Rigid only, optional: `{position: [m, m, m], rotation_deg: [x, y, z], scale}` applied after placing; `base_offsets` overrides it per base id. |
| `model` | Optional, default `<id>.glb`. |
| `mask` | Optional, as for a base. |
| `colours` | Colour zones, below. |
| `hides` | Slots still worn but not shown while this is worn: true exclusions only (a full helm hiding the beard and moustache). Headwear does not hide the hair: it covers hair regions. |
| `conflicts` | Slots taken off when this goes on (checked both ways). |
| `bases` | Base ids it fits; empty or absent: every base. Required for skinned pieces. |
| `covers` | Optional: regions not drawn while this is shown. Body regions (a tunic covers `torso` and `upper_arms`, so the body does not poke through): each must be a region of every base it fits that has regions; bases without regions ignore it. Piece regions (`piece_regions`: a hard hat covers `hair_top` and `hair_sides`): drawn off every worn piece that has them; pieces without them ignore it. A piece hidden by another covers nothing. |
| `regions` | Optional: the piece's own regions, as a base's (`map` in the piece's UV space, `channel`, `ids`), named from the catalogue's `piece_regions`. Hair pieces have them so headwear can cover part of the hair. |

- Rigid GLB: modelled in metres, Y up, facing +Z (in Blender: Z up, facing -Y, which the glTF
  export turns into Godot's axes), with its origin at the bone's joint as the base stands in bind
  pose. The creator hangs it on a `BoneAttachment3D` of that bone; a piece modelled about the
  joint fits any base whose joint is in a similar place.
- Skinned GLB: exported with the base's armature (same bone names, same rest pose, same units as
  the base's GLB, at the origin) and weights on it. The creator moves its skinned meshes onto the
  base's `Skeleton3D` with a Skin bound by bone name, so every clip drives them. A bound bone
  missing from the base, or a rest joint more than 0.001 model units off, is refused.
- Colour zones: `{id, label, palette}` or `{id, label, shared}` (`shared`: `skin` or `hair`, takes
  that colour and palette), plus `default` (optional sRGB hex; without one the zone keeps its
  texture's colour until a colour is chosen). With a `mask`, each zone names a `channel` (`r`,
  `g`, `b`); without, each zone names the `material` it tints (one zone may cover every surface
  by leaving `material` out). Recolouring keeps the texture's shading and its own colour
  variation: each channel of the colour is scaled by that channel of the texel over the zone's
  mean colour, worked out from the texture in linear light, so the zone's average texel gets the
  chosen colour and a texel warmer than the average (cheeks, lips, knuckles) stays warmer. A
  texel's colour may stray from the mean's by a factor of 0.5 to 2 per channel (brightness divided
  out), so a speck of another colour does not blow up. (Scaling by luminance alone, as before,
  gave every texel the chosen colour's exact chroma: the skin lost the texture's warmth and read
  grey under the game's sky light.) No channel is pushed past 1: once the brightest channel
  passes 0.45 (linear light), it eases towards 0.78 without reaching it, so a light colour keeps its
  hue and its highlights in the sun instead of clipping to white (skin eases towards a lower
  luminance, so that a darker skin always stays the darker one); a hat keeps little of its texture's own
  hues, its paint looked stained (`own_hue`, `godot/creator/tint.gdshader`). Every zone must match a surface.

Example, `godot/models/parts/headwear/hat_placeholder.json`:

```json
{
  "format": 1,
  "name": "Wide hat",
  "slot": "headwear",
  "placeholder": true,
  "mode": "rigid",
  "bone": "Head",
  "colours": [
    {"id": "felt", "label": "Felt", "material": "felt", "palette": "cloth", "default": "#7a5a9e"},
    {"id": "band", "label": "Band", "material": "band", "palette": "leather", "default": "#553623"}
  ],
  "hides": ["hair"]
}
```

There are two bases. `male_v3` is the default; the legacy miner ("Miner (legacy, fused clothes)":
`dwarf.glb`), listed after it, wears his
helmet, beard and clothes as one mesh, so he takes no tops, bottoms or footwear (those slots show
"None (no pieces yet)"). `male_v3`, the modular base (see "Pieces for `male_v3`"),
wears the belted tunic, square beard and hard hat fitted to it. The legacy miner's pieces are
rigid placeholders built from him by
`tools/blender/build_creator_placeholders.py` (Blender, headless): hood and wide hat (headwear,
on `Head`; they cover hair regions, see "Head layers", so the bun, which has no region map, still
shows under them), bun (hair), long beard (beard, `Head`), backpack (back, `Spine02`), mallet
(hand item, `R_Tool`).

```sh
blender -b --factory-startup -P tools/blender/build_creator_placeholders.py
blender -b --factory-startup -P tools/blender/build_creator_placeholders.py -- --binding-test
godot --headless --path godot --import
```

Skinned binding test: `--binding-test` also builds three shells cut from the dwarf's own mesh by
bone weight (top, bottom, footwear), pushed out about 9 mm, with his weights, into
`godot/creator/tests/skinned/<slot>/`. That folder is not part of the catalogue: only the
creator's `--shots` loads it, puts the shells on, checks they are bound to the base's skeleton,
shoots them walking and mid-climb (`02c`, `02d`) and takes them out again. On a base with fused
clothes a shell only paints a second, ragged layer over what he already wears, so it is not
offered to the user.

Regions test: `godot/creator/tests/build_region_shell.gd` cuts a shell from the `male_v3` body
where its region map says `torso` (about 9 mm out, with the base's weights, skin and skeleton) and
writes it with its sidecar (`"covers": ["torso"]`) into `godot/creator/tests/regions/top/`, outside
the catalogue. The creator's `--shots` puts it on and checks, with the sun's shadows off, that no
pixel of the torso is drawn while the head, upper arms and hips still are, and that a piece hiding
the shell, or taking it off, brings the torso back. Rebuild it after the base's mesh or rest pose
changes (the creator refuses a skinned piece whose joints are off the base's rest):

```sh
tools/xvfb-godot --headless --path godot --script res://creator/tests/build_region_shell.gd
tools/xvfb-godot --headless --path godot --import
```

### Head layers

Hair is drawn in layers under headwear: a hat or helmet does not hide the hair, it stops drawing
the parts of it that it covers, the same way pieces stop drawing body regions. Long hair at the
back and sides stays visible under a helmet. Beard, moustache and eyebrows are never covered by
headwear; only a piece that says so hides them (`hides`, e.g. a full helm: `"hides": ["beard",
"moustache"]`).

- Region names (catalogue `piece_regions`), on the hair piece:
  - `hair_top`: the crown, the part a cap or a hat's crown sits on;
  - `hair_sides`: the temples and the sides above the ears, down to the brim line of a hat;
  - `hair_back`: behind the head, from the crown down to the same brim line;
  - `hair_long`: everything below the brim line (back and sides): long hair, a ponytail, hair on
    the neck. It shows under any hat or helmet unless one covers it. A short cut leaves it out.
- The map, in the hair piece's sidecar: `"regions": {"map": "<id>_regions.png", "channel": "r",
  "ids": {"hair_top": 1, "hair_sides": 2, "hair_back": 3, "hair_long": 4}}`, the format of a
  base's regions: a texture in the piece's UV space (UV0, the one its colour texture uses), the
  chosen channel holding 25 times the region id per texel (ids 1 to 10, any order, names from
  `piece_regions` only; 0 means no region: always drawn). It is read unfiltered (nearest), so
  paint whole texels, no blending between ids, and bleed each island's id a few texels into the
  UV gutters. Import it lossless without mipmaps (`compress/mode=0`, `mipmaps/generate=false`,
  as `models/bases/male_v3/regions.png.import`), or the ids blend.
- The headwear's sidecar lists what it covers: `"covers": ["hair_top", "hair_sides"]` for a hard
  hat or helmet, `["hair_top"]` for a wide hat, `["hair_top", "hair_sides", "hair_back"]` for a
  hood (a hood over long hair: add `hair_long`). Each texel of a covered region is discarded
  (`tint.gdshader`); the rest of the hair is drawn. A hair piece without regions is drawn whole
  under any headwear. Body regions and hair regions can be listed together in one `covers`.
- Check: the creator's `--shots` puts a test hair cap (`godot/creator/tests/head/`, built by
  `res://creator/tests/build_head_pieces.gd`, outside the catalogue) under a hard hat covering
  `hair_top` and `hair_sides`, and fails if any `hair_top` pixel is drawn or under 98 % of the
  `hair_back` pixels are (`12_*` shots); a test full helm must hide the beard and moustache.

### Presets

`godot/creator/presets/<name>.json`, one look each: `modular_miner.json` (the look the creator
opens on: `male_v3` with the square beard, "Tan" skin; the belted tunic and hard hat as
equipment) and `example_hooded_miner.json` (the legacy miner in placeholders, still in format 1).

The creator writes format 2: identity and equipment apart, each slot's piece under its section.

```json
{
  "format": 2,
  "name": "Modular miner",
  "identity": {
    "base": "male_v3",
    "shared": {"skin": "#c08a6d", "hair": "#6b4126"},
    "base_colours": {},
    "parts": {"beard": {"id": "beard_b", "colours": {}}}
  },
  "equipment": {
    "parts": {
      "top": {"id": "tunic_a", "colours": {}},
      "headwear": {"id": "helmet_b", "colours": {}}
    }
  }
}
```

Format 1 (one flat look: `base`, `shared`, `base_colours`, `parts`) still loads; its pieces are
sorted into their sections. Colours are sRGB hex; a colour left out is the default (the piece's
`default`, else the texture's own). `shared.beard` is there only when the beard colour is chosen
apart from the hair. Loading leaves out, and says, what the catalogue no longer has, and a piece
filed under the wrong section.

Not in the sim yet. The two parts have different owners:

- `identity` belongs to the sim, one per dwarf, set at creation: something like `Identity {
  base: String, shared: BTreeMap<String, [u8; 3]>, base_colours: BTreeMap<String, [u8; 3]>,
  parts: BTreeMap<String, Part { id: String, colours: BTreeMap<String, [u8; 3]> }> }`. Ids stay
  strings in saves (adding pieces never renumbers old saves) and could be interned when loaded;
  the sim stores and saves it (and could roll random ones from the same palettes), while the
  view checks it against the catalogue as the creator does.
- `equipment` belongs to the game: what a dwarf wears comes from his items (armour, warm
  clothes, gloves, tools), equipped and taken off in play, each item naming its piece and
  colours. The creator only previews it.

## Rules in this version

- 10 ticks per second. Moves go to one of the 4 neighbouring cells. Walking on the level takes 8
  ticks per block (1.25 blocks per second), or 5 hurrying (2 blocks per second, `Pace` in
  `path.rs`, chosen in `sim/pace.rs`). A dwarf hurries on his way to the work spot of an order
  (dig, dig down, ramp, fell), to an item he goes to haul, empty-handed, or to eat with his hunger
  urgent; he walks carrying an item, going to sleep, going to eat when only hungry, in his free
  time (wander, chat, rest, stepping aside), and whenever he is tired (sleep below its low mark).
  The pace is chosen as each step starts, from why he walks and how he is then: a hauler who picks
  up his item walks from his next step on. `Sim::set_fast_walk(false)` (a test switch) walks
  every step as before (a ramp down in 6 ticks too): a test checks that the scripted games then
  end as recorded before.
- Ramps are blocks (Dwarf Fortress style): a wedge of grass, dirt or rock rising towards one of
  the 4 directions, resting on a full block. A dwarf stands in the ramp's cell, on its slope
  (feet half a block up at the centre). Generation puts them on one-block steps of the ground,
  where the cell below the step and the one above it are both open floor; a rise of two or more
  stays a cliff. Ramps beside a ramp of the same direction are placed first, so most form rows
  along the contour; no ramp leads onto another. On the mountain (rock) a ramp then stays only in
  a row of at least 3 (`MOUNTAIN_ROW`) or as a link of a path (another ramp starts at its top or
  ends at its foot); lone ones go back to plain steps, and so does any ramp that would cut off a
  cell its neighbours could reach without it (a ramp's sides are walls). Seed 42: 346 ramps, 128
  of them rock (471 and 191 before this thinning); the tests check that every column reachable
  without ramps still is with them.
- The lowland of a new game is calm (`worldgen::Land::Calm`, `calm_lowland`): broad flats a level apart, long even
  edges with a ramp up nearly each, no lone bump or pit, trees at least 3 cells apart. The land of the first versions
  (`Land::Broken`, `--broken-land`) stays the sim's own default and that of the shots and the benches (but `--bench-play`), whose tests are made for it;
  `--calm-land` gives them the new one. A game saved before keeps its land. Tests: `crates/sim/tests/land.rs`.
- On stairs they go one behind the other (`Sim::headway`, `sim/pace.rs`): before a step on stairs a dwarf waits until the one ahead of him, the same
  way, is most of a tread off, and those who come to them are in a line from a few cells before, each in his cell. He waits for nobody who stands or comes the other way, so
  nobody is stuck. Two who meet there are drawn each on his right (`stair_lanes`, `bridge/side_by_side.rs`).
- A dwarf nobody sees, out of the picture, over the cut or under the ground (`TerrierSim.dwarf_buried`), goes on with all he does; only his limbs are
  not moved (`DwarfView.be_seen`), and he is back in his pose the moment he is seen (`Gestures.settle`; checked by `--carry-ring-only`). One whom only a cliff or a hill hides keeps moving: his silhouette shows through it.
- Moves and their ticks: walk 8 (5 hurrying); onto or off a ramp going up 12, going down 5, at
  either pace (each is half a block of rise, so walking up a ramp row is 2 moves: 0.83 blocks per
  second up, 2 down, 1.25 on the level); up or down a level of a ladder 12 (`LADDER_STEP_TICKS`);
  climb up a one-block step without a ramp 20, climb down
  one 12. The path search counts each at its ticks before two paces (a ramp down 6, the same at
  both paces), so the routes did not change with them. Climbs need open floor on both sides and headroom. Rises or drops
  of two or more are not traversable, so a one-block hole never traps a dwarf, a two-block one
  does. Every walk, work and free time, takes the cheapest route by `MoveKind::cost` (`path.rs`):
  a move's ticks, plus 128 (`CLIMB_PENALTY`, sixteen flat steps) for a whole-block climb or drop. So
  a dwarf keeps to flat ground, then ramps, and walks round a climb when that is at most about
  sixteen cells longer; he climbs when the way round is longer, or there is none. In his free time he
  climbs only when he can go nowhere without (`Sim::wander_path`): he does not hop in and out of a room. Reachability is unchanged.
  `Sim::set_route_preference(false)` gives the routes chosen before (by ticks alone, free-time
  walks by moves): a test checks that with it the scripted games end as recorded before it
  (re-recorded once since, when one stopped dwarf per cell came; `tests/tasks.rs`).
- `Dwarf::movement` gives a dwarf's move under way (kind, from, to, elapsed ticks): the views
  draw from it, through the bridge's `TerrierSim.dwarf_move`.
- Orders (`OrderKind`): dig, dig down, ramp up, ramp down, fell (see "Levels and the order tools").
  A dig order needs a solid block above the bottom layer, with nothing resting on it (a tree:
  `a tree stands on it: fell the tree first`; a boulder; a ramp: dig the ramp first), next to a cell a dwarf can reach (target at the dwarf's
  floor, foot or head level), or will once digging opens a way: an order no dwarf can reach yet
  is given all the same and waits (`DigError::refuses`, `Sim::waits_for_way_in`; every order
  kind, see the drags in "Levels and the order tools"). Refusals say why. A ramp digs like a
  block of its material.
  Removing a ramp's support directly through `World::set` panics.
- A ramp order needs a cube that is not a ramp already, on a solid block, with nothing resting on
  the block above it, and a spot a dwarf can stand on (reachable now, or it waits) from which, once it is carved, he walks
  onto it the way it faces (`order_spots`: the move rules decide, so a carved ramp is always
  walkable from where it was carved). The block above it, if solid, is dug first in the same job
  (a hit count per block, one `OrderCompleted`). Any order that would leave the dwarf unable to
  reach ground he reaches now is refused (`WouldTrap`, see "Trap rule").
- Hits land every 6 ticks; grass takes 2, dirt 3, rock 5. Blocks do not fall.
- Trees (`world.rs`). A tree stands in one cell (its base, a `WorldObject`, saved as before) and
  is 3 or 4 levels tall (`TREE_HEIGHTS`, `tree_height`): a number drawn from its cell alone
  (`tree_variant`, which the views also pick its look from), never from the world generator's
  random streams, so terrain, caverns and tree positions of a seed are what they were, and
  nothing new is saved. Its trunk fills its base and the cells above it to its top, one cell
  wide (`World::trunk_at`); its crown the 8 cells around the trunk on its top two levels
  (`CROWN_LEVELS`), where the world is air and no trunk stands (`World::crown`: terrain and other
  trunks win, and a block dug there joins it). Both are derived, never stored. In 3D
  (`props.gd`) a tree is as many metres tall, its trunk 0.26 to 0.3 m across at its foot, by
  `tree_variant` one of six (`Props.MODELS`, scaled to its height): a round tree and a conifer of three
  tiers (`godot/models/tree_a.glb` and `tree_b.glb`, built by `tools/blender/build_tree.py` from Tripo
  downloads), an oak, a birch with a pale trunk, a slim spruce and a pine (`tree_c` to `tree_f`, modelled by
  `tools/blender/make_trees.py`), about 1.3 to 3.2 m across, from about half its height up. Its turn and
  its crown's shade of green (`TINT_LIGHT`, `TINT_WARM`) are by it too. All give the same logs, a birch's drawn white (`birch_logs.gd`). The base blocks
  walking as an object always has (`World::is_standable`); above it a trunk cell is open air
  over open air, never ground, so no walk, stop, chat, haul drop or falling item ever reaches it:
  no rule of its own is needed (`Watch` in `tests/scenarios.rs` checks every tick that no dwarf
  is in a trunk). The crown blocks nothing: the ground under it, and a raised floor in one of
  its cells, is walked and stood on as anywhere. Generation is unchanged: no tree within 2 cells
  of the spawn, none next to another tree, a boulder or a ramp's ends; so no trunk is on a start
  cell and the trees never shut the dwarves off from ground near them
  (`trees_never_shut_the_dwarves_in_at_the_start` in `tests/sim.rs`, 40 seeds at 48 by 48 and 6
  at 128, 400 and 100 in its long variant: no tree had to be removed). A stockpile laid out over
  a tree skips its cell (`a tree or boulder stands there`) and takes the ground under its crown.
  Digging the block under a tree is refused (`a tree stands on it: fell the tree first`: the tree
  would rest on nothing, and felling it is one order away); a block beside its trunk, on any
  level, is dug as any other (the tree stands on its own block only).
- Smoothing (`OrderKind::Smooth`). Walls are raw as they are dug; a dwarf can work one smooth, so that a
  hole becomes a room. It takes a wall (`is_wall`: a full block beside a cell of its level a dwarf can stand in, or over
  one, up to the ceiling of the room before it),
  rock or earth, worked from the floor in `SMOOTH_HITS` (6) hits. It is a task like a dig. The block stays what
  it was but for its shape (`Shape::Smooth`): still full, dug as any other (what is behind it is raw), so it
  traps nobody, reveals nothing and leaves no stone. As he ends one the dwarf hangs a torch on its side, for
  nothing, where `torch_side` says: under a roof, no torch in sight within `TORCH_STEPS` (5) blocks, the wall
  going on both ways (never in a doorway), and not in a corner when the wall goes on past it. The torch is part of the
  block and saved with it, and goes when the wall is dug. The hover line says `smoothing a wall (…)`; over the
  wall, `smooth rock wall on this level, a torch on it`.
  A floor is smoothed the same way (`OrderKind::SmoothFloor`, `is_floor`: rock or earth under a cell a dwarf
  can stand in, under a roof), from a cell beside the one on it; no torch comes with it. Unlike the other tasks'
  blocks, dwarves stand on it meanwhile (`Sim::leaving_blocks`), or a room ordered whole would leave no spot to
  work from; and on top of a wall being smoothed, which stays too. A block can be the wall of a level and the floor of the next: its sides and its top are smooth each
  for itself (`Finish`).
  In 3D a raw floor under a roof is uneven (`mesher::add_rough_floor`; not drawn over a block of the shown level, whose cap it pierced): lower facets, nearer in shade, that sink
  under the floor's plane by up to `ROUGH_FLOOR`, never over it, so feet, marks and what lies there stay whole. A
  smooth one is paved by the shader (`paved`): slabs, on earth too, which is lined with the same stone as rock, a little warmer (tiles of baked clay under stone walls clashed).
  In 3D a raw wall under a roof is sculpted as it was hacked (`mesher::add_rough`: `ROUGH_CELLS` by
  `ROUGH_CELLS` leaning facets a block, standing out by up to `ROUGH_ROCK` or `ROUGH_EARTH`; its top stays in its
  plane, where the caps end). Of a smooth one the shader dresses the sides (`view3d::SHARED` `dressed`): in rock two courses of blocks between a plinth and
  a frieze, on earth as on rock. A torch (`mesher::add_torch`) shines all around, as the hats'
  lamps do and with them (`TerrierView::set_lamps`, `cut_style::TORCH`; F9 puts both out). Shots: `--smooth-only`
  (`shots/smooth.gd`, `95*.png`, in no other run).
- Felling (`OrderKind::Fell`, its target the tree's own cell). A fell order needs a tree there
  (`no tree to fell there`) and a cell next to it a dwarf can reach (or it waits), found as for a dig of that
  cell (`dig_spots`). It is a task like a dig, in the same class: same priority (4), ranked with
  the digs by distance, then task id, one dwarf per task and per work spot (a dig and a fell order
  at the same distance go to the older one first). The dwarf chops it `FELL_HITS` (5) hits, 3 s,
  as long as a rock block, the longest dig, so a tree is real work but no longer than the
  hardest block. Then the tree goes (`World::remove_object`), its trunk and crown off every level
  at once, its cell is ordinary ground, and `LOGS_PER_TREE` (3, one stack's room) logs lie on that
  cell (`TickReport.felled`), where a dwarf can always walk;
  no block changes, so felling never traps anybody and runs no trap check. The hover line says
  `felling a tree (priority 4, the nearest: 3 blocks)` or `going to fell a tree (…)`. In 3D the
  order's marker is a band of orange round the trunk and the edge of its cell on the ground, and the
  tree's prop tips over away from the dwarf, or to the open side across when a block stands where
  it would sweep or land (`TerrierSim.tree_fall`: never through terrain, never back on him; with
  no side open it sinks into its foot), in 0.6 s, until its crown rests on the ground
  (`Props.rest_angle`: at least 76 degrees from upright; its crown, wider than its bare trunk
  is tall, sinks into the ground rather than prop it up at 45 to 68 degrees). There its leaves come
  off facet by facet, drop and shrink away (`shed`, `tree.gdshaderinc`), and the bare trunk is cut
  into its three logs, which hop to their pile on the tree's cell (`_roll_logs`), their bark the
  trunks' brown, or a birch's, white with dark scars (`Props._barked`, `_scar`), 1.8 s in all (`tree_crowns.gd` `_fell_prop`; its crown receives no shadow while it falls,
  `tree_falling.gdshader`: tipped, its tiers' soft shadows on each other showed as a dithered
  comb); the hits throw chips of pale wood
  and bark to both sides of the trunk, with no crack box, and its crown raises dust where it
  lands (`dig_feel.gd`); on the map
  each hit flashes its cell as a dig does. No regrowth, stumps or species yet, and nothing uses
  the wood.
- Dwarves and tasks: a new game has 3 dwarves (`START_DWARVES`) on the cells nearest the spawn,
  each with an id and a name drawn from the seed; everything about a dwarf is in his `Dwarf`
  (so he can later leave for another game). An order becomes a task in the colony's list
  (`Sim::tasks`) at priority 4, from 1 (most urgent) to 7 (`Sim::set_priority`). Each tick, idle
  dwarves take free tasks: every (idle dwarf, free task) pair is ranked by priority, then the
  Manhattan distance from the dwarf to the block, then task and dwarf id, and taken in that order,
  each dwarf and task once (`OrderStarted`: the task is reserved by that dwarf's job). A block to dig
  sideways is dug standing before it (or lower) rather than bent from the ground over it: that
  counts as 32 more steps (`FROM_ABOVE_COST`), so he climbs down into the gallery or walks round to the
  hill's foot when it is near. A block with no such side open yet counts as 16 blocks farther, and
  waits while someone digs into its area (orders side by side on one level; not a more urgent one): an area is dug from
  its open side inwards, not through its roof, so slower by several dwarves when its way in is narrow. From above he digs what
  has no side open (the first block of a cellar), or when the cells before it are taken. A dwarf with
  no free spot to work from where he can walk skips the task, which goes to the next dwarf or
  waits; a task whose blocks no longer allow it, or that would trap a dwarf, fails
  (`OrderFailed`). A dwarf who finds his way cut mid-walk releases his task (`TaskReleased`). A
  spot on a block another task changes is not free; only when a pass gives nobody a task and
  nobody works on one may a task with no free spot be worked from the block of a task nobody has
  taken (two digs each worked only from the other's block would otherwise wait forever; tasks
  with a free spot come first). Nobody stands on a block when it goes: the
  digger holds the last hit while a dwarf stands on it or moves onto it, and an idle dwarf on such
  a block steps off, onto flat ground when he can. `Dwarf::why` says what he does and why, as
  data; `Sim::why_text` is its one English line (`going to dig (priority 4, the nearest: 3
  blocks)`, `idle, no task he can reach`, `chatting with Dagna`), which the hover shows under the
  level line. Same seed and
  same orders at the same ticks give the same state.
- One stopped dwarf per cell (`crates/sim/src/sim/stops.rs`). A dwarf holds the cell he stands
  on while stopped and the cell his walk under way ends on; no dwarf stops on a cell another
  holds. Walking dwarves still pass through each other (a one-cell corridor never blocks, no
  queues). Free-time walks, chats, joins and rests choose free cells; a task's work spot held by
  another dwarf is skipped for a free one, and with none free it is taken only if every dwarf
  holding it is idle and has room to step aside, else the task waits. A dwarf with no job who
  ends up stopped where another dwarf is stopped, or on a worker's cell, steps aside
  (`stepping aside`): to the nearest free neighbouring cell, flat first, else along a walk of up
  to 12 moves (`ROOM_MOVES`) through held cells to the nearest free flat cell; a worker never
  yields, and a dwarf whose way changed mid-walk walks on the same tick. The index of held cells
  is derived state, kept up to date move by move, never saved. A new game's dwarves start on
  distinct cells; `Sim::with_world` refuses a spawn given twice.
- Free time (`crates/sim/src/sim/free_time.rs`, its tuning in the constants at its top). A dwarf
  chooses, in order: work (assignment, unchanged, always first: it takes a resting or chatting
  dwarf at once, a walking one between two cells), needs (see Needs: below their low mark they
  take this slot), then free time, drawn with weights among
  what he can do: wander (4: a walk of up to 6 moves to a known flat cell, the cheapest such walk,
  ending within 8 cells of another dwarf, or of the colony's start for a dwarf alone, then a
  pause of 2 to 5 s; one wander in 3, a walk of up to 16 moves by the slopes to a height with a view, within 16 cells of
  the others, and 8 to 16 s there: `Sim::lookout_path`, `lookout.rs`: the land one level lower at least from 2 to 8 cells
  off, no tree near, no roof), join (2: walk to a flat cell beside a free dwarf within 6 cells, along x or
  z on his level; a chat starts there), chat (27: with a free dwarf on the next cell along x or
  z, same level, both cells flat, so two dwarves side by side nearly always chat; both stand for
  4 to 8 s, face to face: `Dwarf::chat_pose`; `Event::ChatStarted`) and rest (3: 3 to 8 s). Free time keeps off slopes and food:
  walks end, rests and chats happen on flat cells with no ration on them (he may walk through one),
  and a dwarf who becomes free elsewhere first walks off to the nearest such cell (he stays when none is near). No free walk crosses a
  block a task changes: its digger would hold his last hit for him. Taking a task ends a chat
  for both. Every draw comes from free time's
  own random stream of the seed. `Sim::chats_between` counts the chats of each pair (nothing
  reads it yet). `Sim::set_free_time(false)` gives the game as it was before free time, one
  stopped dwarf per cell included: a test checks that the scripted games end as recorded
  (`tests/tasks.rs`, recorded before free time, re-recorded once when one stopped dwarf per cell
  came). The
  HUD's journal (see "Layout") tells discoveries, a full stockpile, and chats,
  one line per pair a minute at most; in 3D a chatting dwarf turns to the way the sim has him look.
- The hidden underground (`crates/sim/src/known.rs`), in a world with caverns only. A world is
  generated with them or not (`worldgen::generate`'s `caverns`, `Sim::with_size`): a new game has
  none (`Sim::new`, the game's default; `--caverns` turns them on, `TerrierSim.new_game`; the
  shots run with them, the world they were made for, but for `shots/underground.gd`). Without
  caverns no open space is hidden, and the colony knows the whole world from the start
  (`Known::all`): nothing is unknown, no "Discovery" line ever comes, the world as known is the
  true world (dirt shows as dirt), and the rules below never find anything. The colony, not each
  dwarf, knows a block or not (`Sim::known`, one bit per block). A block is open when it is not a full cube. At the
  start it knows the open space joined to the sky or to a dwarf, and the 26 blocks around each of
  its cells. When a dwarf swings at an order for the first time, its blocks (a ramp's and the
  block above it) and the 26 around each become known, and the same when a block is dug or
  carved; an open block among them that was unknown opens onto a cavern, and the cavern's whole
  open space and the blocks around it become known at once, with an `Event::CavernFound` (its
  block next to the order's, its open blocks, the dwarf and the order: the seed of the "why it
  happened" journal; the journal says `Discovery: a cavern (N blocks)`, once). So a dwarf never stands next
  to the unknown and every block he can work on is known; no rule refuses an order on an unknown
  block, but none can be reached. An order is checked on the world as known, so the blocks
  around it may hide a cavern (two levels under a ramp-down's dwarf, the block it would rest on):
  when its first swing finds one, the order is checked again, every rule, and fails before any
  block changes if it no longer holds (`OrderFailed`: `nothing solid under it: a cavern below`
  for a ramp whose block below is the cavern, `WouldTrap` for a dig down whose hole would cut a
  way; a ladder level stops its whole ladder, `LadderStopped`, see "Levels and the order tools"). A dig or dig down that opens into the cavern and traps nobody goes on. `Sim::world` is the world as the colony knows it, every unknown block a rock cube:
  path search, reachability, task assignment and the trap rule plan on it, and the 3D view, the
  level caps and the 2D map draw it, so nothing shows of a cavern until it is found (dirt deeper
  than one block under open ground shows as rock too, until it is seen). The true world is kept
  beside it; a reveal copies what is seen into `Sim::world` and lists it in
  `TickReport.revealed`, whose chunks join `changed_chunks`.
- Caverns (`worldgen::carve_caverns`, with `caverns` only; own random stream from the seed,
  carved last, so the surface, strata, ramps, props and spawn are the same with or without them,
  `tests/unknown.rs`): 40 tries pick a column and a height; at depth `d` under the surface a try
  is kept with chance `(d - 2) / 16` and carves a flat ellipsoid of radius about `1.5 + d / 4`
  across and `1 + d / 12` up, so deeper caverns are more frequent and larger. A cavern block keeps
  2 solid blocks under the surface of its own and its 8 neighbouring columns, 2 blocks from the
  world's sides and above the bedrock layer, so none is known at the start. Seed 42: 8 caverns,
  1 332 blocks, one just south-east of the spawn, 3 levels under the meadow.
- Items (`crates/sim/src/sim/items.rs`). Every rock block a dwarf finishes with the pickaxe,
  dug out or carved into a ramp, by any order kind (dig, dig down, ramp up or down, a ramp's
  headroom included), leaves exactly one stone (`ItemKind::from_dug`); dirt and grass leave
  nothing. The stone lands on the cell the digger stands on as the block goes, whatever the
  order kind: a cell he walked to, so always one a dwarf can walk to again, never the block
  itself (nobody stands on a block when it goes). Loose items lie in a cell, any number of one
  kind, and block nothing (walks, digs, free time). They rest on flat floor only: open air on a
  cube, no ramp, tree or boulder, not a stockpile cell, and no item of another kind there,
  loose or stacked (`Items::landing`). An item put down (a dig's stone, a felled tree's logs, a
  hauler's load set down) or falling where it does not fit (when the ground under items goes,
  their floor dug out or carved into a ramp, they fall straight down to the first cell below
  that holds them, `rest_cell`) goes to the nearest cell, by walking moves, where it fits; when
  none does that way (they fell into a pit with no way out, onto another kind), to the nearest
  through open space, up the pit and over its rim. So no
  item is ever lost, doubled, inside a block, in the air, on a slope or among another kind, and
  only the cell above a changed block can lose its ground (a ramp's own cell keeps the cube
  under it); a save with items on a ramp (before this rule) still loads. Items only lie in cells the colony knows:
  they appear at a dwarf's feet and fall through space the dig that moved them has just revealed.
  A felled tree leaves its logs (`ItemKind::Log`) on its own cell, which fall, stack and are
  hauled as stones are, beside any stone already in that cell. The map shows stones as `▪`, logs as `=`; the 3D view a stone as a
  small faceted grey rock on the floor (one of four shapes, by where it lies: "Rock models"), the rations of a cell as a crate as full as they are many ("Log and food models"),
  a log as a brown log with pale ends on its side, about as thick as a
  trunk and two thirds of a block long, the stones and the logs of a cell piled (three, then two
  on top, well inside the cell: `pebbles_stay_inside_their_cell` in `bridge.rs`), up to 5 a cell (`TerrierSim.item_pebbles(kind)`, `ground_items.gd` `_refresh_items`), those of a cell where they lie
  loose towards one of its corners (`_strewn_stones`: clear of the boots of who stands or walks there), cut
  away above the level cut. With no stockpile, nothing else changes: the scripted games of `tests/tasks.rs` end as
  recorded before items, their save read as format 6 wrote it (and as format 7 did: format 8
  changed only the number in them).
- The stockpile (`items.rs`). A set of cells, each holding one stack of up to `STACK_MAX` (5)
  items of one kind. A stockpile cell is known flat floor: open air on a known cube, no ramp, no
  tree or boulder (`Sim::check_stockpile`); laying out a rectangle takes its cells that are and
  skips the others (`Sim::designate_stockpile`). Loose items on a cell when it joins stay loose.
  Dig orders may target a stockpile cell's floor; when its floor is dug or carved, the cell
  leaves the stockpile and its stack becomes loose items there, which fall by the rule above
  (`Sim::items_after_change`); taking cells out (`Sim::remove_stockpile`) leaves their stacks
  loose in place. The map gives a stockpile cell on the shown level a quiet mauve fill under its
  sign (`slice::STOCKPILE_BG`, part of the terrain layer, repainted when the stockpile changes);
  the 3D view a trodden floor (`stockpile.gdshader`: it darkens the ground, so it is lit as the ground is; `ground_items.gd`
  `TRODDEN_GRASS`, `TRODDEN_GROUND`), with logs laid end to end round the whole but along a wall (`RAIL_RADIUS`,
  `TerrierSim.stockpile_walls`), which the dwarves step over or on (`FootPlacement.low`, `DwarfView.rails`), the stack's
  pebbles on it.
- Hauling (`crates/sim/src/sim/haul.rs`, whose module doc holds the rules). A dwarf with no task
  once every task has been offered (idle or on free time, which he leaves) takes a haul: one loose item he
  can walk to and one place in a stockpile stack he can walk to, both his alone from the start
  (derived from the haulers' jobs, never stored); the pair is the nearest item to a hauler, then
  the free place in a stack begun (of that kind, or promised it by a hauler) nearest that item,
  else the empty cell nearest it: stacks fill up before new ones start
  (`hauled_items_top_up_a_begun_stack_before_starting_another` in `tests/haul.rs`). So digging always comes first and hauling before free time,
  and a hauler finishes his carry before he takes a task. He carries one item at a time: he
  hurries to the item's cell, picks it up on arrival, walks on with it at once to the
  stockpile cell and puts it on the stack on arrival. The item's cell and the stockpile cell are
  the ends of his walks, held as any walk's end (one stopped dwarf per cell); he never stops with
  the job, and he counts as a worker, so a free dwarf stopped there steps aside. Items in a
  stack are never hauled again; with no free place nobody hauls, and the rest stays loose. When
  the stockpile cell is taken out, dug, filled or out of reach, he takes the item to another free
  place he can reach, else puts it down loose on his own cell (before pickup he just lets it
  be); an item that fell with its floor he follows; one he can no longer reach he lets be. The
  delivery that fills the last place while items still lie loose tells the journal once
  (`Event::StockpileFull`, `Stockpile full: N left loose`). The hover line says `going to fetch
  a stone for the stockpile` or `carrying a log to the stockpile`; the 3D view puts a pebble in
  the carrier's arms or a log on his right shoulder (`gestures.gd` `CARRIES`; on the placeholder dwarf `main.gd` `CARRIED_AT`, `CARRIED_LOG_AT`; a log along
  his facing). A stack holds one kind only, so stones
  and logs go to separate cells (`logs_are_hauled_and_stack_apart_from_stones` in
  `tests/scenarios.rs`).
- Needs (`crates/sim/src/sim/needs.rs`, every number a named constant at its top). Each dwarf
  has two gauges, hunger and sleep, full when fine, falling one a tick (10 a second; a day is
  `NEEDS_DAY_TICKS`, 10 minutes): about three meals and one sleep a day. Below its low mark a need takes
  the free-time slot, before any pastime; below its urgent mark it comes before work: a worker
  leaves his task between two swings (never mid-swing; holding his last hit for a dwarf on the
  block is not mid-swing), its reservation released
  (`Event::TaskLeft`) and the hits he landed kept on the task (`Task::progress`, for a block or a
  tree; also when a digger loses his way to it): whoever takes it next goes on from there. A
  hauler puts his item down where he stands. Urgent sleep comes first, even
  on the way to eat (hunger stops while he sleeps). Hungry, he walks to the nearest ration he can
  reach and nobody else counts on (loose or stacked; two dwarves never go for the same one), to a
  free cell beside it (`Sim::seats`: on its own cell only when there is none, off tasks' blocks
  unless he is very hungry, has no other and nobody works on the task), takes it from there, carries it
  off the stockpile and the crates to the nearest free cell if he is on them (`Sim::way_to_eat`), eats
  it for `EAT_TICKS`, turned to the pile, and is full; so several eat at one pile at once; with none in reach the journal says so once
  (`is hungry and can reach no food`), and he looks again every 2 s. Tired, he lies down where
  he stands, else on the nearest flat cell off the stockpile, off tasks' blocks and with no food
  on it, until full (4 a tick); a task come to change his block gets him up to lie down
  elsewhere. Eating or asleep he is never given work. A new game's dwarves start with staggered
  gauges (`stagger_gauges`: spread over the first half of the way to low, none low), so they do
  not all eat, then sleep, on one tick. An empty gauge kills nobody: he digs 1.5
  times slower (`SLOW_SWING_TICKS`) and the journal says so. No food is produced yet: a new game
  puts `START_FOOD_DAYS` days of rations (3 a dwarf a day, piles of 5) on the nearest cells
  around the start, in rows with aisles between them and none by a ramp (`in_aisle`: heaped, they had dwarves walk through crates and sit in them), a third item kind (`Ration`, `%` on the map, crates in 3D), hauled and
  stacked as stones are. Dwarves walk round the crates: a cell with food costs every walk through it six flat steps
  more (`FOOD_PENALTY`), so they cross one only when the way round is longer or there is none; and round one who sleeps, twelve
  (`SLEEPER_PENALTY`), even if he lay down after they set out (`Sim::round_sleepers`). Who is tired lies down out of the others' way if he can: he looks
  up to 30 moves away (`Sim::berth`) for a place against a wall that is in no corridor one or two wide, before no door and by no way up (`roomy`),
  and in a narrow one only when there is nothing else. Passed close by, he rolls over and grumbles in his sleep, and who passes goes on tiptoe, his eyes on him
  (`dwarf_view.gd` `_past_a_sleeper`); a hauler takes and
  puts down a ration from the cell beside, unless the pile and the stockpile cell are two steps apart or less.
  The journal tells a need gone urgent or empty, food running low (one
  day left) and food run out; the hover line adds `hungry`, `very tired`, `starving` and so on,
  and says `eating`, `going to eat`, `sleeping`. A sleeper lies on his side in 3D with a `z`
  over him, and has a small `z` by his sign on the map. `Sim::set_needs(false)` (a test switch,
  not saved) takes the food away and keeps the gauges full: the recorded games play as before
  needs (`tests/tasks.rs`).
- Saves are JSON (`Sim::save_json` / `Sim::load_json`, `crates/sim/src/sim/save.rs`) with a format number checked on load:
  format 18 (`SAVE_FORMAT`; the true world under `truth`, its blocks one number, material plus 4
  times the shape: 0 a cube, 1 to 4 a ramp's direction, 5 to 8 a ladder block by its wall's
  direction (east, west, south, north), 9 a smooth wall, 10 to 13 one with a torch on that side, 14 a smooth floor, 15 to 19 both, 20 to 23 a flight of stairs' direction, 24 to 31 a quarter of a spiral (its direction, plus 4 the upper one of its level); what the colony knows, `known`, a bitset of
  64-bit words; the dwarves, each with his name, job and free time (`doing`, left out when he has
  none; a haul as `{kind, from, to, carrying, path}`); the task list with priorities; the move in progress is saved with its kind and elapsed
  ticks; a task's kept hits as `progress`, `[block, hits]`, left out when none; free time's setting, random stream, the colony's start and the chats per pair under
  `free`; the items under `items`, last: the loose ones as `[[cell, kind], count]`, then the
  stockpile's cells as `[cell, [kind, count] or null]`, left out when there are none; the world
  as known is rebuilt on load; a world without caverns saves its bitset whole, so nothing in the
  format says whether a world has caverns: saves from before caverns were a setting load as they
  were, caverns and unknown included). Format 17 added the spiral's blocks and orders (`Wind`, `BuildWind`); a format-16 save loads as it is. Format 16 added the orders that build (`"Fill"`,
  `{"Build": "PlusX"}`, `"TakeLadder"`) and the stone a dwarf brings; a format-15 save loads as it is. Format 14 added a room's stairs and their order (`{"Step": "PlusX"}`); a format-13 save loads
  as it is. Format 13 added smooth floors and their order (`"SmoothFloor"`); a format-12 save loads
  as it is. Format 12 added smooth walls and their order
  (`"Smooth"`); a format-11 save loads as it is. Format 11 gave a ladder its wall, on its blocks and on its orders
  (`{"Ladder": "PlusX"}`); a format-10 save loads with each ladder walled by `ladder_wall_for` in
  the loaded world (see "Ladder"). Format 10 added ladder blocks, the ladder order and moves, saved
  under their first names (`"Spiral"`, `"StairUp"`, `"StairDown"`); the first format-10 saves
  also listed the stairs given under `stairs`, ignored on load (a straight stair's ramps stay
  plain ramps; a ladder is read from its blocks, `Sim::ladder_at`); format 9 loads as it
  is (an old 3 × 3 helix of ramps loads as plain ramps). Format 9 added needs: a dwarf's gauges under `needs` (left out
  when both are full), meals and sleeps as jobs (`{"Eat": ...}`, `{"Sleep": ...}`) and rations
  (`"Ration"`); format 8 added the fell order and logs (`"Fell"`, `"Log"`); formats 7 and 8
  load with their dwarves full and the food a new colony starts with, there being none in them (`READS_FORMATS`: 7 to 17). Older formats (6 had no items) are
  refused with `UnsupportedFormat`, as are air ramps, ramps on nothing, a known bitset of the wrong size, a job
  whose task is missing, a task reserved twice, and free time out of its bounds (a chat not
  answered, or not beside his partner in the same pose with looks that fit it, a duration or a
  walk out of range, free time with a job), loose items counted zero or lying in a cell that
  is not known ground, a stockpile cell that is not known flat floor or holds a stack of 0 or
  more than `STACK_MAX`, and hauls that fetch more items than lie there, go to a cell off the
  stockpile, or overfill or mix a stack. `TickReport.changed_blocks` gives each change as the block before and
  after, so a carved ramp reports its material and shape.
