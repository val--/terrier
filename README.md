# Terrier

Prototype of a cute, isometric, Dwarf Fortress-like colony sim.

- `crates/sim` (`terrier-sim`): the simulation, plain Rust, no engine types. World grid,
  generation, what the colony has seen of it (`known.rs`), pathfinding, and the sim itself
  (`sim.rs`: dwarves and fixed ticks; in `sim/`, the orders, the task list and its assignment to
  dwarves in `tasks.rs`, the trap rule in `trap.rs`, what digging leaves on the ground in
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
- `godot/`: the Godot 4.7 project: `main.tscn`, thin GDScript (`main.gd` glue,
  `camera_rig.gd` and `map_camera.gd`, `props.gd` placeholder shapes, `dwarf_view.gd` the 3D
  dwarf, `dig_feel.gd` the dig effects, `debug_shots.gd` scripted screenshots, one script per scenario
  in `shots/` with shared helpers in `shots/kit.gd`), `environment.tres` and `sun.tscn` (the
  lighting, shared with the character creator; the ambient light is 60 % sky and 40 % a warm grey:
  shaded walls keep some of the sky's blue while skin in shade stays warm, the most sky the
  creator's face-under-the-hat check allows), and two binaries, `models/dwarf.glb` with its
  `models/dwarf_clips.json` (see "Dwarf model") and `fonts/DejaVuSansMono.ttf`, the 2D map's
  font (Bitstream Vera licence, in `fonts/LICENSE.txt`).
- `tools/blender/`: the Blender scripts that build the dwarf model from Tripo's download.

## Requirements

- Rust stable (`rustup`), Linux x86_64.
- Godot 4.7.2 standard build, as `godot` on the PATH (any path works in the commands below).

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
godot --path godot -e                    # editor
```

The project uses the Wayland display driver by default on Linux. On a Wayland desktop the X11
driver goes through XWayland, which here lacks DRI3, so Godot falls back to software rendering
(llvmpipe, about 15 fps); Wayland uses the GPU. Add `--display-driver x11` to override.

Known issue: on a fresh checkout (no `godot/.godot/`), the first `--import` finishes its work and
then segfaults inside Godot while exiting (exit code 134). It also happens with an empty project
holding only `terrier.gdextension`. Run the import a second time: it exits cleanly.

The game opens in the map-first layout, a prototype (see "Map first (prototype)" below).
Controls: Tab switches between the 3D view and the 2D map at any time; the world, the dwarf
and the orders are the same and the sim keeps ticking. Space pauses the game and resumes it (see
"Pause" below): the world stands still, the views, the camera and the orders do not. Orders are
given on the map only: left click there gives the current tool's order (the highlight is yellow
when it is possible, red with a message when refused); with Dig, Dig down, Fell and Cancel a drag
gives it over a rectangle.
The full-screen 3D view is for looking (camera, level, cut): a click there gives no order and
says "Orders are given on the map (Tab)", and the tool bar stays, greyed, under the line "3D view
is look-only: press a tool key (1-8) or click a tool to go back to the map"; a tool key or a
click on a tool there goes back to the map with that tool. A dig marker over a ramp is a wedge.
The digit keys pick the map's tool, a key being the tool's place on the tool bar, bottom left
(see "Tool bar"): 1 dig (the default), 2 dig down, 3 ramp down, 4 ramp up (see "Levels and the
order tools"), 5 ladder: click a cell, PgDn / PgUp to its depth, click (below), 6 fell trees, 7
stockpile: drag a rectangle (see "Rules in this version", stockpile), 8 cancel: click or drag over
orders to take them off (below); R turns
the ramp a ramp tool would carve. Wheel or + / - zoom (by the character on the key, keypad too; hold to repeat; in the map-first layout one zoom for the map and the 3D view, see "Map first"), WASD / arrows or middle /
right drag pan, F3 shows the performance readout, F4 sets the camera shake on digs (full, half,
off), F6 the map's look
(lively or plain) and F7 its scanlines (see "Lively map"), F8 the ghost terrain over the 3D level
cut outdoors (see "Levels and the order tools"). In 3D, Q / E rotate the camera by 90° and F follows the first dwarf (the view glides after him;
panning stops it, rotating and zooming do not). The view opens at zoom 24 (`camera_rig.gd`
`ZOOM_DEFAULT`, metres of view height: the dwarf about 35 px tall); four steps out show the whole
map. L turns the 3D level cut on and off; PgUp / PgDn (or T / G) go up and down a level in both
views (on the map E / Q too; in 3D they rotate). Letter keys are read by position, named here
after US QWERTY (on AZERTY: ZQSD pan, A / E rotate or change level, the tool keys are
& é " ' ( - è _ …), and the on-screen help
shows the labels of the active layout. Clicks and hover do not go through the help text. In
the map-first split, where the map part has room for two lines, the help shows the main keys
and "H: all keys"; H toggles the whole help there (`main.gd` `HELP_SPLIT`, `help_full`). L's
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
signs while the map is shown (see "Map first"); K hides it and shows it again. It draws each sign
as the map does (`slice::legend`, `main.gd` `_build_map_legend`): a wall's mass with its line (3
px) on the swatch's side, the dwarf's disc, the unknown's hatch, the two hints from the next levels
in one striped row (an order's stripes left, dug-out space's right), loose items small and a stack
larger; each swatch in a light grey frame, so the dark mass reads on the legend's dark panel.
Its rows are 18 px with 4 px of panel above and below them, so its 24 rows fit between the
level line and the tool bar on a 720 px screen.

The look: rooms lit, the ground dark (`slice.rs`, its palette block). Every floor a dwarf walks
on is a clear mid-tone tinted by its material; solid ground is a dark mass of its material; and
walls are no characters but that mass with a thin bright line on each side and corner facing
open space on the shown level, as the 3D cut rims its floors. What is on the shown level is
drawn flat; what belongs to the level just above or below is striped, down to the right, in
screen pixels at every zoom (`slice::Pattern`, `view2d.rs` `PATTERN_SHADER`): orange for an
order, pale for dug-out space; the unknown's hatch runs the other way, dark on black.

| Sign | Meaning |
|---|---|
| dark fill, pale or tan line | a wall: a block cut by the level, the dark mass of its material (slate for rock, brown for dirt) with a line on every side whose neighbour on the level shows open ground (a floor, a drop, a ramp, a ladder; never the unknown nor outside the world) and on every corner whose diagonal neighbour does, so a room's, a corridor's or a hillside's outline is closed, corners and diagonal corridors included (`slice::Painted::edges`). Pale for rock, tan for dirt. The line is about a ninth of a cell, rounded to whole pixels, 1 px at least and 5 at most at any zoom (`view2d.rs` `EDGE_SHADER`, which reads one texel a cell: no repaint on zoom). Pale stripes over the fill (`slice::ABOVE`: one pixel every 6, down to the right, the fill 35 % of the way to its line's colour) when dug-out space lies just over it (`slice::open_above`: known air under cover, a tunnel or room, or a ramp cut in with full blocks on two facing sides), so a tunnel or a cut-in ramp one level up shows through from below, never as bright as a lit floor nor as a wall's line. Natural ramps in a one-block notch read the same (5 cells in the seed-42 world) |
| dark fill, no line | solid ground with no open space beside it (`slice::Cell::buried`): the same mass. Without caverns (the default) "beside it" is on the level (the 8 blocks round it); with caverns, in any direction, and the legend lists the unknown in its place (one legend height either way) |
| lit fill | floor on this level (the ground one level down, which a dwarf walks on): grey-blue rock, warm dirt, green grass, all of one brightness (relative luminance about 0.17), no sign |
| `.` / `,` | lower ground (2 or more levels down; `,` grass): its floor's fill darker the deeper (62 % 2 levels down, then 15 % less per level, down to 50 %) with its sign as dots a little lighter, so a raised strip stands out from the meadow below it |
| `▲` | a ramp on this level, going up to the next; dark ink on its floor's lit fill |
| `▼` | an open cell over a ramp one level down: the way down; dark ink on its floor's lit fill |
| `↓` / `↕` / `↑` | a ladder: the open cell over its top (the way down), a level in its middle, its foot (the way up), white on a saturated blue; dark on the orders' orange while it is still to dig |
| disc | a dwarf: a filled disc in his own colour with a dark ring, and a face (two eyes, a smile) when the disc is about 14 px or more. Every dwarf of a cell is drawn: two sharing it side by side, three or four in its quarters, each 60 % of a lone one's size, the digging dwarf first (`slice::shown_dwarves`, `slice::shared_spots`); the hover names every dwarf on the cell with what he does. A disc is 10 px across on screen at least, its ring 2 px (`slice::DISC_MIN_PX`, `RING_MIN_PX`): on small cells it overflows its cell, and dwarves sharing one move apart with their discs, still touching (`slice::disc_grow`). The six colours (cyan, magenta, lime, aquamarine, violet, pink) reach a WCAG contrast of 3 or more on every floor, 20 or more (CIE76) from each other and 25 or more from the ladder's blue, a stone's grey, the orders' orange and the stockpile's purple |
| `♣` / `•` | a tree / a boulder |
| `○` | a tree's trunk, on the levels above the tree up to its top (trees are 3 or 4 levels tall, see "Rules in this version", felling), in a bark brown; from higher up its top, dimmed like anything lower |
| `♧` | leaves: a tree's crown, on the 8 cells around its trunk on its top two levels where there is air, only at its edge (inside a grove, the ground under it), in a shaded green dimmer than a tree, a trunk, an item or a dwarf, so a grove recedes behind them; from higher up dimmed like anything lower |
| `▪` | items lying there: a stone, small (62 % of a cell's sign) in a quiet grey a little lighter than the floors, dimmed below the level like trees and boulders; with more than one, how many, a light digit on a dark plate in the cell's bottom right corner (`+` past 9), only on cells of 20 px or more, where a digit is legible; small at a dwarf's bottom right, the item he carries (both looks, gliding with him in the lively one) |
| `=` | logs lying there, from a felled tree, in a pale wood; counted and carried as stones are |
| black, thin slate hatch | unknown to the colony, only in a world with hidden caverns (`--caverns`); the hatch (`slice::UNKNOWN`: 1 px every 6, up to the right, the other way from the hints' stripes) keeps it apart from the dark mass and from outside the world; in the legend only there |
| orange background | a queued order on the block the cell shows: plain orange, the ground's own fill and line dropped, so one ordered cell reads as an order at any zoom; what stands there (a dwarf, an item) keeps its sign on top. A tree ordered felled: its `♣` (its `○` on the levels above), dark, on the same orange |
| orange stripes | a queued order given from the level just above or below (`slice::ORDER_REACH`, 1), on a column showing none of its own (`slice::order_offset`: a dig's, a ramp up's, a ladder level's and a felling's own level, one over the block for a dig down and a ramp down): thin stripes of a duller orange (`slice::HINT`, `OFF_LEVEL_STRIPE`: 2 px every 6, down to the right, a third of the cell), no number, no frame, drawn under the walls' lines and the cell's sign, so the ground shows between them and whatever stands there stays on top: orange at a glance, plainly weaker than the flat orange of an order on the level; the nearest one per column, the higher on a tie. The hover names it: "dig ordered 1 level below", "ramp up ordered 1 level above" (`slice::off_level_text`). Orders 2 or more levels off are not shown. A ladder still to dig shows instead, on each level it links, the sign it will have there (see "Levels and the order tools") |
| blinking | a target a dwarf has taken and walks to: the orange cell of the block he goes to dig or the tree he goes to fell, or the `▪` / `=` of the item he goes to haul. It fades to 45 % of its brightness and back, a smooth pulse once a second in the lively look, on and dim every 1.4 s in the plain one, every such cell in phase; it stops when he starts digging (the hit flash takes over), picks the item up, or drops the task. The stockpile place a hauler is bound for does not blink |
| purple background | a stockpile cell on this level; a stack on it is drawn larger (86 % of a cell's sign) and lighter than a loose item, with its count; stockpile cells further down are not marked |

Outside the world the map is a slate blue (`slice::OUTSIDE`), inside a thin grey outline: apart
from the dark mass, the unknown's black and the floors' mid-tones (CIE76 15 or more from every
ground background, `slice` test `outside_the_world_stands_apart_from_every_ground_background`),
so the world's edge reads against all of them. It has no legend row.

- One table decides each cell's character and colours (`slice::glyph` in
  `crates/gd/src/slice.rs`), from the block at the level or the first block below and its
  depth, whether the colony knows it, and what stands there or is ordered; `slice::paint` adds
  each wall's edge lines. The palette's contrasts are a test (`the_palette_keeps_its_contrasts`):
  every floor against every mass, and every dwarf against every floor, at a WCAG contrast of 3
  or more; the orders' orange, the stockpile and the ladder 20 or more (CIE76) from every floor
  and mass, each stripe of an order one level off 30 or more, its cell 15 or more and plainly
  less colourful than the orange; the dwarves 20 or more from each other and 25 or more from the
  marks and a stone; the pale stripes of dug-out space visible on the mass, the cell still far
  darker than a floor (`the_three_patterns_differ`: their ways). Orange is only for orders;
  dirt is a neutral brown. Ramps, natural or
  carved, are all drawn the same quiet way, dark ink on their floor's fill.
- A click digs the block the cell shows: the wall if there is one (or the ramp), else the block
  below the open cell (the floor, or the bottom of a drop). The line under the level names it ("rock wall on
  this level", "grass floor", "dirt floor at level 5": ground seen through open air named by the
  level it is the floor of, as the HUD names levels) with its coordinates. Same checks, refusal
  reasons and feedback as in 3D. The hover highlights the cell (yellow when the order is
  possible, red when it is refused); a ramp tool shows the ramp its order would carve there, `▲`
  or `▼` in yellow. A dig hit flashes the cell (see "Dig feel").
- Dwarves, trees, boulders and items show on their cell when they stand on the level, or lower down on
  ground seen through open cells (darker with depth: dwarves from 70% one level down to a floor of 50%, trees, boulders and items from
  60% to 30%; a dwarf is also drawn smaller, 80% one level down and 65% two or more, centred in his cell; on the level, full brightness, so a dwarf seen from above does not look on-level). Under a wall or
  an overhang, or above the level, they are hidden.
- A tree is several levels tall (`slice::tree_sign`, `slice::paint`): its `♣` on its own level,
  its trunk `○` on each level above up to its top, and from higher up the top of its trunk,
  dimmed like anything lower (one rule for both heights). Its leaves `♧` cover the cells of its
  crown (`World::crown`): in each column around the trunk, the crown cell nearest under the
  level, on the level itself in its shaded green (dimmer than a tree, a trunk, an item
  or a dwarf, brighter than the lower ground's dots it covers), lower down dimmed by its own depth like a thing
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
- While the map is shown, 3D rendering is off (`Viewport.disable_3d`) and chunk meshes are not
  rebuilt; changes made meanwhile are rebuilt when you switch back (unless the map-first inset
  shows the 3D world, below). The terrain (blocks, trees,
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

### Map first (prototype)

A prototype for the player to try, not the final interface: play on the map only, with the 3D
view beside it to look at. The map takes every tool; the 3D view shows the same place, in one of
three states, V going from one to the next:

- split (the start): the map on the left (60 % of the width), the right column split between the
  3D view on top (75 % of its height) and the journal under it, thin lines between them; nothing
  covers anything else (`main.gd` `SPLIT_RIGHT`, `SPLIT_3D`). At 1280 x 720 the map is 768 x 720,
  the 3D view 512 x 540 and the journal 512 x 180 (6 lines). The old split (the map in the left
  half, the 3D view the right half, full height) showed at the start zoom 2491 map cells and
  about 4740 m² of ground in 3D; this one 2990 cells and 2967 m², the 3D view at 0.93 times the
  map's scale (`shots/layout.gd` prints it);
- hidden: the map alone;
- small inset: the map fills the screen, the 3D view a third of its width in the top right
  corner (`INSET_SMALL_WIDTH`).

Tab: the full-screen 3D view, to look only (camera, level, level cut; it takes no order); Tab
again: back to the map in the state it was in. The shots and benches still start in the old
layout (Tab between two full-screen views, no 3D beside the map; `map_first` off in
`godot/main.gd`).

- The 3D view shows the map's level (the 3D level cut is turned on at it; PgUp / PgDn on the map
  move both) and looks at the centre of what the map shows, gliding after it when the map pans.
  Its turn is its own. The zoom is one (`main.gd` `_link_zoom`): the 3D view's pixels a metre are
  always `_zoom_link()` (0.93) times the map's pixels a cell, the factor at which, in the split,
  the 3D view and the map show the same area of ground (the 3D view's ground is its area stretched
  by 1 / sin 35.3° along the view). Both zoom about their shared centre. On the map the wheel or
  + / - (over the map or over the 3D view) zoom the map by its steps (1.15, 0.6 to 10) and the 3D
  view follows across all of it: the rig's limits are the map's in the 3D view shown (at 1280 x
  720, 7.2 to 120 m tall in the split, 3.2 to 54 m in the small inset, 9.7 to 161 m full screen;
  before, 8 to 100 m everywhere, which stopped the split's 3D view below map zoom 0.72 and above
  9.0 and the small inset's above 4.0); in the full-screen 3D view its wheel zooms it and the map
  follows, both stopping at the map's limits. Past 100 m the camera moves back and its far plane
  out with the view (`camera_rig.gd` `set_zoom`), so nothing near the view's lower edge is cut.
  Cost of the widest views (`--big-world-only`, which prints it; xvfb, llvmpipe, debug build, load
  average 5 to 10, 23 Dec 2026, one run each): on a 128 world none (the whole world fits, sky
  around it: 132 ms a frame at 161 m against 180 and 154 ms at 100 m before and after); on a 256
  world the full-screen 3D view 348 ms at 161 m against 313 and 265 ms at 100 m, the split 211 ms
  with its 3D view at 120 m against 176 ms at 100 m: about 1.2 times, under software rendering,
  for the laptop to confirm. V and Tab keep the scale: the full-screen 3D view opens at the
  pixels a metre the 3D view had beside the map. In the old layout (shots, benches) the two zooms
  stay apart.
- The map's hover box and drag preview (dig area, stockpile) show in 3D too; orders, dwarves,
  stones and stockpiles are the same 3D scene.
- The 3D view takes no order and shows no hover. With the pointer over it: the wheel or + / -
  zoom both views, Q / E turn it, a middle or right drag pans it and the map follows. A map drag
  released over it is dropped.
- In the split the map's view is its left part: the map camera shows its centre there (its
  `offset`, `map_camera.gd` `set_view_shift`), so zoom, pan, hover, picking and drags work on that
  part as on a full screen, and the lively look is told that part (`TerrierSlice.view_rect`): chat
  signs stay inside it, the scanlines and vignette cover it. At the start, the map keeps the first
  dwarf inside the map's part of the screen (`main.gd` `_map_rect`).
- Where the HUD goes (`main.gd` `_layout_hud`, every frame, so a window resize keeps it right),
  all of it inside the map's part of the screen but the split's journal: the help top left,
  wrapped clear of the small inset, a key and what it does never broken across two lines
  (`_whole_groups`); the level line under it, then the F3 readout; while paused the "Paused" label
  on the level line's row at the window's centre (see "Pause"); the tool bar bottom left (greyed
  in the full-screen 3D view, its line above it); the message bottom centre, moved right of the
  tool bar where it would come within 12 px of it and there is room (`MESSAGE_ROOM`);
  the journal docked under the 3D view in the split, elsewhere a box of its last 6 lines bottom
  right, lifted above the tool bar and the room its tip or line takes when there is no room
  beside it; the legend bottom left above the tool bar. The legend is off at the start, in every
  state (K shows and hides it, whatever V does), and left out while it would cover another part
  (the F3 readout: K then says there is no room); at 1280 x 720 it fits in the split and on the
  map alone. The shots (`shots/map_first.gd`, `shots/layout.gd`) fail when two parts overlap or
  one covers the 3D view.
- The journal (`journal.gd`) tells the colony's events, newest at the foot: discoveries, orders
  given or cancelled on the map (a click, a drag, a ladder: "Dig ordered on 12 blocks",
  "Cancelled 1 order"), orders the sim dropped (a ladder stopped in one line for the whole
  ladder), a full stockpile, needs, chats. The bottom
  message keeps what is about the key or click just made: a refusal ("Can't dig: …"), a drag's or
  the ladder's readout, a setting, a hint; an order given clears it, the journal saying what came
  of it. Docked in the split it keeps the last 200 lines, scrolls (a scroll bar when they do not
  fit) and stays on the newest unless the player scrolled up; the wheel over it scrolls it and
  zooms nothing, and the map is not hovered or ordered through it. Elsewhere it is the box of
  its last 6 lines, the pointer passing through it. A line told again right after itself is not
  added: the line counts it ("Dig ordered ×7"); only lines one after the other merge. No game time
  on the lines: the game shows no clock or day yet (a day, `DAY_TICKS`, only measures needs and
  food).
- The 3D view is a `SubViewport` sharing the main scene's 3D world, with its own camera copied from
  the rig's just before each draw (`main.gd`, `map_first`); the 3D tool and picking code is
  unchanged and reached only through Tab. Cost: `--bench-layout` under "Performance" (measured with
  the large inset this split replaced; not measured again).
- The shots run at the window's size: 1280 x 720 by default; for the player's 1846 x 1160,
  `XVFB_SCREEN=1846x1160x24 tools/xvfb-godot --path godot --resolution 1846x1160 -- --shots=<dir>
  --map-first-only` (the virtual screen must be as large, or the pointer is held inside it).

### Tool bar

Bottom left of the map's part of the screen (`godot/tool_bar.gd`, placed by `main.gd`
`_layout_hud`): one cell per tool, left to right in the order of `Tool::ALL` in
`crates/gd/src/tool.rs`, the one table of tools (`TerrierSim.tool_info` gives each one's id,
name, verb, group, ramp and drag), in groups split by a thin line: Dig, Dig down | Ramp down,
Ramp up, Ladder | Fell, Stockpile | Cancel. A tool's key is its place on the bar. The bar, the
keys (`main.gd` `_unhandled_input`), the help's key lists (`_update_help`), the tips' "how"
(`tool_bar.gd` `how`, from what the tool's drag does) and the shots (`main.gd` `tool_index`, by
id) all come from it: a new tool is one entry in `Tool::ALL` and its arms in `tool.rs`. The
fireman pole (next) goes after Ladder, and the keys after it shift by one; its icon
(`godot/ui/icons/pole.svg`) is ready, unused.

- A cell: the tool's icon (`godot/ui/icons/<id>.svg`, solid white shapes the bar tints, 28 px
  for a 24-unit viewBox, imported at scale 1: drawn 1:1, never scaled), and its key digit in a
  column of its own left of it, clear of the drawing. The selected tool's cell is gold, its name
  at the bar's end (the bar keeps its width whichever is selected). A hovered cell is outlined
  and a tip above it gives its key, name and use ("4  Ramp up: click (R turns the ramp)").
  The backing is the HUD's opaque panel: the map's glyphs do not show through.
- In the full-screen 3D view (Tab) the bar stays, greyed, the selected cell outlined in gold, under
  the line "3D view is look-only: press a tool key (1-8) or click a tool to go back to the map";
  over a cell that line names it instead ("3 Ramp down: click to go back to the map with this
  tool"), no tip covering it. A tool key or a click on a cell there goes back to the map with that
  tool; orders are still given only on the map. In the split the bar is the map part's, active.
- At 1280 x 720 the bar is 511 by 44 px, from x 12 (the map's left edge plus 12), its bottom 64
  px above the window's: inside the split's 768 px map part with a margin.
- Shots: `--toolbar-only` (`shots/toolbar.gd`, `67*.png`, in no other run): on the map, Dig
  (`67a`, failing unless the backing over the map is the panel's colour), Fell picked by its key
  (`67b`), the tip over Ramp up (`67c`); the split (`67d`, failing unless the bar ends 12 px or
  more inside the map part); the 3D view, greyed with its line (`67e`) and over Ramp down (`67f`);
  Ladder's key there and a click on Cancel's cell, each back on the map with that tool (`67g`,
  `67h`); a sheet of the bar with each tool selected by its key (`67i_bar_each_tool_sheet.png`).
  Each fails when two parts of the HUD overlap (`map_first.gd` `_shot`, which checks the bar, its
  line and its tip too).

### Pause

Space pauses the game and Space resumes it; it starts running, and the pause is not saved.
`godot/game_speed.gd` holds the game's speed, one value (0 paused, 1 normal; speeds such as 2 or
4 would be more values of it, with no key yet), applied as `Engine.time_scale`, the one switch of
game time. The shots stop game time the same way (`shots/kit.gd` `stop_time`, `step`); how the
two compose is written once, at the top of `game_speed.gd`. The sim is untouched.

- What game time moves holds still where it is: the sim's ticks (dwarves mid-step, digs, needs,
  chats), the dwarves' clips (walk, dig swing, ladder climb) and carried items, a tree falling,
  the dig effects, the map's lively look (its chat signs and their timers) and its blink. On
  resume it all goes on from there: a paused frame adds no game time, so there is nothing to
  catch up, and the next dig hit is the next one.
- What belongs to the player goes on, on real time (`GameSpeed.real`): panning, zoom, levels,
  V and Tab, the 3D view's turn and its gliding after the map, hover and its readouts, tools,
  orders given or cancelled (they show at once: the map's cells and signs, the 3D markers, the
  journal; the ladder tool's answer is asked again on each order, `main.gd` `_orders_stamp`), the
  journal, the legend, the help, the F3 readout. The bottom message keeps fading, the refused
  flash ends and a camera shake under way settles (`dig_feel.gd`), on real time too; dwarves take
  the orders on resume.
- The marks, while paused, in every view (the split, the map alone, the small inset, the
  full-screen 3D view; `main.gd` `_build_pause_mark`, `_layout_hud`): a thin gold edge around the
  map's part of the screen and around the 3D view, and a "Paused" label in gold with "Space to
  resume", on the HUD's dark panel as the help and the level line are (no border: nothing to
  click). The label is at the window's top centre, under the help, on the level line's row (the
  level line wraps before it): the help spans the top of every view, so it sits at the same x in
  all four, its height following the help's (67 px down in the split and the full-screen 3D view,
  93 on the map alone, 171 beside the small inset at 1280 x 720). The help names the key in every
  view.
- Shots: `--underground-only` (`shots/underground.gd`, `72*.png`, in no other run): the default
  screen (map, 3D view, journal) on a small fort dug by 4 dwarves on the seed-42 world, a ladder
  from the meadow (level 7) to level 4, a room at its foot, a corridor east into the rock under
  the cliff and a room there, stones on its floor and one dig pending; once with hidden caverns
  (`72a` level 4, `72c` zoomed out, `72e` the meadow's level), once without, as a game starts
  (`72b`, `72d`, `72f`), the same camera; then the legend on, without caverns (`72g`, `72h`). It
  fails unless every order is done, none dropped and no cavern found in either game, unless
  without caverns the colony knows the whole world and no pixel of the map's world is black (the
  unknown's fill) while with caverns some are, and unless without caverns the mean brightness of
  the fort's dug floor cells and of the solid ground two to four cells from it differ by 0.04 at
  least (sRGB luma, each cell's middle 80 %; printed with the walls', in both games: 0.442
  against 0.121 without caverns). Also, without caverns, on level 4 and on the meadow's: unless
  the edge lines the map paints (`TerrierSlice.level_cells`, the terrain layer's `edges`) are on
  exactly the sides and corners of full blocks whose neighbour on the level is open, and no full
  block shows a sign (prints the lines and corners, those with nothing open there and the open
  ones not lined: 90, 0 and 0 on level 4, 165, 0 and 0 on the meadow's, the same with caverns);
  and in every shot of both games, unless the median luma of the map's pixels 3 or more clear of
  the world's rectangle is 0.15 or more from the rock fill's (the legend's colour) and, with
  caverns, the unknown's black (0.289 against 0.120 and 0).
  Last, without caverns, the hints about the levels next to the shown one: a 3 by 3 dig ordered on
  level 3 under the corridor's north side (its south row under the corridor's walls), a dig on
  level 1 (3 under the fort; level 0, 4 under, takes no order) and one on level 8 (4 over, in the
  mountain), left pending; shown from level 4 (`72i`), level 2 (`72j`) and level 3 (`72k`). It
  fails unless every cell over an order one level off is striped (its middle 60 %'s mean red minus
  blue over the same ground's unstriped cell beside it, same fill and sign, by 0.08 or more:
  0.20 to 0.24) and the cells over the digs 2 or more levels off are not (within 0.01); unless the
  striped walls keep their edge line (lined on their south side in `level_cells`, and 0.8 of the
  line-coloured pixels at least of the unstriped wall beside them in the cell's southern quarter);
  unless the hover says "dig ordered 1 level below" on level 4 and "… above" on level 2; and
  unless on level 3 the solid ground under the rooms and corridor is striped (0.08 of its pixels
  or more in its pale stripes' colour, `TerrierSlice.pattern`: 0.17; none on the plain fill),
  lighter than the same ground's plain fill by 0.03 or more (sRGB luma; 0.037 dirt, 0.047 rock),
  darker than a lit floor by 0.15 or more (0.16 against 0.44) and darker than a wall's edge line
  on level 4. Last, unless the three patterns cannot be taken for one another, measured on screen
  (the way its lines run, from which neighbour of a lit pixel is lit too, and their mean colour):
  the unknown's hatch on `72a`, an order's stripes on `72i`, the pale ones on `72k`; the
  unknown's runs up to the right, both hints down, and every two differ by their way or by 20 or
  more (CIE76) in colour (the two hints: 66).
- Then `shots/fort.gd` (`73*.png`, same run): the fort of the player's level 2 screenshot (23 Dec
  2026) rebuilt on the seed-42 world, a new game with 3 dwarves and no caverns: a ladder from the
  meadow to level 4, a dirt room with a 2 by 3 stockpile, a corridor into the rock, a hall, two
  rooms north and one south behind one-cell doorways, dug by the dwarves; stones hauled until two
  dwarves share a cell; six digs pending in the hall's east wall and three from the levels next
  to it. Lively look at 32 px cells (`73a`), the start zoom's 14 px (`73b`) and the smallest
  zoom's 4.8 px (`73c`); plain look at the same zooms for the checks (`73d` to `73f`). On `73d`,
  measured on screen (each cell's median colour): it fails unless both floors reach a WCAG
  contrast of 3 against both masses (3.38 to 3.41), every dwarf colour 3 against both floors
  (3.03 to 3.68), each dwarf's own colour covers 0.04 of his cell or more (0.19 alone, 0.05 each
  of the two sharing one), the orders' orange, the stripes, the stockpile and the ladder are 20 or
  more (CIE76) from both floors and both masses (21 at the least: the stripes on the dirt
  floor), the stripes 20 or more from the orange and with 0.38 of its chroma at most (0.33; the
  order's own orange in the same stripes gives 0.42);
  every two dwarf colours 20 or more apart and each 25 or more from the ladder, the orange and
  the stockpile measured there and a stone's grey (the closest: magenta and violet, 21); on `73d`
  and `73f` unless every side of a wall facing open space has its edge line within the side's
  band along all its length and every corner of the outline turns, walls a dwarf's disc may
  cover left out (no gap over 73 sides and 17 corners, and 56 and 17); and on `73f` unless every
  dwarf is a blob of his own: his colour 4 px across or more both ways (5 to 6), ringed dark
  (luma 0.09 or less within 3.5 px past it) on each of 16 rays from its centre but those crossing
  the stone he carries (a quarter at most), the two sharing a cell two blobs.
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
  (`71j`): fails unless both cameras are back at no offset within 0.6 real seconds, the frame then
  the unshaken one. The marks in the four views (`71e` to `71h`), failing unless the label is at
  the same place in each, under the help and centred, the edges on the map's part and the 3D view,
  and the toast in three of them clear of the label and of the tool bar; none while running
  (`71i`); each shot fails when two parts of the HUD overlap.

### Lively map

The map opens in its lively look: the glyph grid stays as it is and as readable, and motion and
light are drawn over it. F6 switches to the plain look (the map exactly as drawn before) and
back; F7 adds scanlines and a vignette to the lively look (off by default). Everything is
view-only, driven by what the sim shows (moves, chats, dig hits, a found cavern), with the view's
own random numbers: the sim never sees it. A dwarf standing alone on the shown level, and a map
with nothing going on, is drawn exactly as in the plain look, still. The state and every tuning value are in
`crates/gd/src/lively.rs` (engine-free, tested); `view2d.rs` paints it.

- Glide: the disc moves between cells with the move's progress, a little slower into and out of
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
  (`TerrierSim.dwarf_offsets`, a quarter cell at most) and shrunk both ways, to 60 % of their
  size at the full offset, so two sharing a cell sit side by side, whole (their face drawn while
  the disc stays about 14 px or more), then regain their size. On small cells a disc keeps 10 px
  across (its mean of both ways, so a squash does not pulse) and its push aside grows with it.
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

In 3D the whole world shows by default. L cuts it at the shared level: level `l` shows what a
dwarf standing at height `l` sees, as on the map. Everything above the level is gone (terrain,
ramps, boulders, dig markers, the dwarf when he is higher; trees greyed, below), the blocks the level cuts
(those at height `l`) are capped with a dark top (below), and the floor (height `l - 1`) and
anything lower shows (darkened by depth).
The view glides to the level's height on every change. PgUp / PgDn (T / G) step it; in the whole
world the first press only turns the cut on at the current level. In follow mode (F) the level
follows the dwarf; changing it by hand turns follow off.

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
- A crown between the camera and a dwarf, an item or an order is thinned (`main.gd`
  `_thin_crowns`: 60 % of its pixels left out in a fixed pattern, its shadow whole), so the player
  sees who chops under it and what lies there. The check takes a dwarf's head and the crown's
  axis from where crowns start (half the tree's height) to its middle: a fir's low tier
  overhangs a dwarf beside its trunk while its middle is far above him.
- The cut is at `l + 0.999` (`mesher::CUT_HEIGHT`): the walls stand full height, as tall as the
  dwarves (just under 1: at exactly 1 the caps fought with the cut blocks' own tops). From the
  isometric camera a wall hides the floor behind it (all of a one-wide tunnel's floor); what it
  hides of a dwarf (his ground ring too), a stone or an order marker's top shows through it as a
  hatched silhouette, a dwarf in his map colour (`xray.gd`, `xray.gdshader`: a second pass drawn
  only where the object is hidden, never over a dwarf or a stone that shows). The same goes for
  any terrain in the whole world (a dwarf in a tunnel shows through the mountain); in level mode
  what is under the level's floor stays hidden. The floor itself does not show through. The
  level's own ramps are not cut: their low end is on the level's floor and they lead up out of
  it, so they stand whole, up to the level above, uncapped (the chunk meshes flag a ramp's faces
  in UV.y and the cut shader keeps those of the shown level; where a cut cube beside the ramp hid
  one of its sides or its high end, `mesher::build_caps` adds that face above the cut). The
  hover's wedge and a queued ramp order's follow the same rule.
- No remesh on a level change. The chunk meshes carry each vertex's block height (UV.x); in level
  mode they draw with one shader material (`view3d.rs` `CUT_SHADER`) that collapses blocks above
  the level and discards fragments above the cut. The caps are one mesh built for the level
  (`mesher::build_caps`), one extra draw call (plus its shadow). In the whole world the chunks keep
  their original material, so that view is unchanged.

The cut's look (`crates/gd/src/cut_style.rs`; the whole world, L off, and the 2D map are as they
are):

- dark caps and a contour: every cap in one cool dark grey "inside the rock" colour
  (`cut_style::CAP`, sRGB 0.155, 0.16, 0.175, the same for every material, so no cap reads as
  grass; a first near black-brown made deep levels, mostly cap, look like mud), and a white
  contour (0.1 block wide, about 2 px) on each cap along every side that borders open space at
  the level, plus a square in a room's inner corner. A cube beside a ramp rising along it gets
  it only along the ramp's lower `CUT_HEIGHT` (where its slope is under the cut); none towards a
  ramp's high end. The
  contour is part of the cap mesh, lifted 0.003 over the caps (`mesher::RIM_LIFT`), so caps stay
  one draw call. Their material is the chunks' plain one receiving no shadow: nothing above the
  cut is left to cast one, and the caps' own shadow banded them across the screen at a shadow
  split.
- the floor grid, the depth steps and the depth badges below.

The floor grid and depth steps are in the chunks' cut shader (`view3d.rs` `CUT_SHADER`, level
mode only): faint tile lines (16 % darker, about 2 px, from the world position) on the tops of
the blocks at and under the level's floor, and under that floor a fade by steps, so one, two and
three or more levels down read apart: 70, 50 and 34 % of the perceived brightness, the deepest
step also cooled (less red and green), walls going from step to step (`cut_style::depth_factor`
and its constants, which the shader gets as uniforms). It only ever darkens: every factor is at
most 1, and the specular reflection fades with it (left alone, the sky's reflection lifted the
darkened floors into a pale haze, which is why the first version's fade, which also greyed the
colours, read lighter than the floor). Boulders fade with the floor they stand on: an
overlay material multiplying what is drawn by the same factor (`main.gd` `_apply_cut`; the dwarf
does not, his model is left alone). Trees fade in their shader by height, as terrain does, each
part as deep as it is (`tree.gdshader`, the factors from `TerrierView.depth_fade_color`). Each hollow (open cells side by side whose bottom is under
the level's floor) at least three levels deep, counted from the level, gets one depth badge,
`↓3`, over its deepest cell nearest the middle of its deepest cells (`mesher::deep_openings`):
white on a dark backing, drawn over everything. One and two levels down read by the fade's steps
and get none; past three the fade stops changing, and the bottom of a narrow shaft cannot be seen.

In A and B the level line also says where the level is against the surface at the view centre,
`Level 5 · 10 below the surface at the view centre   L: whole world` (`surface level` at it,
`2 above the surface` over it). The view centre is the camera's look-at point, so the dwarf's
column in follow mode: the number answers "how deep is what I look at", and it changes as the
view pans from the meadow to the mountain, which the wording says. The surface there is the
highest of the surface levels (the level just above a column's highest block,
`World::surface_level`) of the column and the eight around it, so a dug hole, shaft or ladder does
not read as the surface; under a hill or the mountain it is its top. A gauge under the line
(`level_gauge.gd`) draws the world's height, one notch a level and a number every five, sky above
that surface and ground below it, with pointers to the shown level and the surface on its right;
close together the two labels are pushed apart in order, and on the same level they become one
(`level 6 = surface`). The help, level line and gauge sit on opaque dark panels. The 2D map's
line is unchanged.

The tools, in the tool bar's order (a tool's key is its place on the bar, see "Tool bar";
`Tool::ALL` in `crates/gd/src/tool.rs`):

- 1 Dig: the block becomes air (as before).
- 2 Dig down: like Dig, but only a floor block with open air above it. On the map a click picks
  the wall cut by the level when there is one, so digging the floor under it needs this tool;
  in 3D it keeps a stray click from taking a wall.
- 3 Ramp down: a floor block becomes a ramp of its material, its high end on the dwarf's side; he
  walks down it from the level above. Ordered again from the new ramp, it makes a sloped tunnel
  one level down per block, with the way back up built in.
- 4 Ramp up: a wall at the dwarf's feet becomes a ramp rising away from him, and the block above
  it is cleared in the same job (headroom: otherwise the ramp would lead into rock).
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
- 7 Stockpile: press on a floor, drag, release: the rectangle between the cells on the two blocks
  picked, on the first one's level, becomes stockpile where it is known flat floor (the rest is
  skipped); while dragging, a rectangle shows it (on the map in the stockpile's mauve with a light
  edge, in 3D yellow). A drag that starts on a stockpile cell takes the rectangle's stockpile
  cells out instead (while dragging, on the map a dark veil with a grey edge, in 3D grey-blue):
  the cancel tool takes off orders only, and this needs no other key. The HUD says how many
  cells were laid out or taken out, or, when none could be, "Stockpile dropped:" and why
  (`StockpileError`, the first corner's reason). The hover is yellow where a drag may start.
- 8 Cancel: a click takes off the orders the map shows in the cell, on the shown level (its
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

Dig, Dig down and Fell also take a drag: press on a block, drag, release on another: the tool's order
goes on every block of the rectangle between the two, on the first one's level, that the sim
accepts as an area (`Sim::order_area`, through `TerrierSim::order_area`); the others are skipped,
with no message each. A block a click would take is taken; so is one no dwarf can reach now that
a dwarf can reach once the rectangle's other blocks and the orders already queued are dug, so a
room drawn into a rock face is ordered whole in one drag and dug from its face inward. A block
that stays out of reach even then is ordered too and waits for a way in, as a click on a block
out of reach is (`DigError::refuses`: "no dwarf can reach it" refuses nothing): so a room drawn in
the rock before its entrance (or beyond a chasm) is ordered whole, nothing of it is dug, and once
the player orders its entrance, or anything else opens a way to it (a ramp, a ladder), it is dug
by the usual rules (`crates/sim/tests/waiting.rs`). The sim takes them in waves: first what a click takes now, then, on the world
as the colony knows it with every queued order done, each block left out whose cells around it a
dwarf's region reaches there and that passes the trap rule there, again with those done, until a
wave takes none, then last the blocks still out of reach (about 7 ms for a 20 by 20 room into a
face, 1.5 ms for one with no way in, release build). The trap rule holds for an order out of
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
order would wait, "…, no way in yet: the order would wait" (the hover stays yellow: it is given). On the map a drag from a wall
orders the walls on the level, one from a floor cell the floor blocks under it. While dragging,
once the cursor has left the first block, a rectangle shows the blocks the order would take, in
the orders' orange (on the map their fill with a light edge; in 3D a translucent box over the
blocks, a deeper orange than the queued markers, with a strong edge, cut like the hover box:
`drag_box.gdshader`): the box around them, asked of the sim without ordering (`TerrierSim.check_area`,
again only when the rectangle changes), so air or refused blocks at its edges are left out; when
there are none, the whole rectangle veiled on the map, grey-blue in 3D. The HUD says the
rectangle's size and that count while dragging: "Dig: 1 × 4, 4 blocks to dig", or "Dig: 5 × 1,
nothing to dig here". Like the count on release, it reads the unknown as the rock it looks like.
The HUD says how many blocks were ordered, "of" how many when some were skipped, or, when none
could be, "Can't dig:" and the first block's reason. A release on the block pressed is a click:
the order there, as before. A drag over queued blocks skips them, as a click on one refuses it
("already ordered"); the cancel tool takes them off. A drag under way is dropped, with no order, when the view
(Tab), the 3D view's state (V), the level, the level cut or the tool changes, or when it is
released over the HUD or the map-first 3D view; the HUD says so ("Drag cancelled", "Drag dropped
over the HUD"). The ramp tools stay click only: each ramp has its own
direction. Fell's drag takes the trees the map shows in the rectangle's columns at the shown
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
light oak rails (`LADDER_RAIL_WOOD`, 0.6 m apart, wider than the dwarf's shoulders so they show
on both sides of a climber) and six paler rungs a level (`RUNG_WOOD`, a step of 1/6 m, under
the dwarf's knee), both lighter than dirt and warmer than rock, against one wall of the shaft
from its foot to its top, where its rails stick out 0.45 over the way out, so the mouth shows
from the surface. The level cut draws the ladder going up out of the shown level whole over the
cut, as the level's ramps (`mesher::build_ladder_exits`, with the caps), so a dwarf climbing out
of the level is drawn on a ladder, and a white rim outlines the way out's floor edges where the
ground around is open. The wall is the ladder's own, fixed when it is ordered and saved with its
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
down (he comes from one level up), its low end for a ramp up. On a block, a ramp tool proposes,
among the directions the sim accepts there (so the entrance is on a side some dwarf can reach),
the one whose entrance is nearest a dwarf, ties going east, south, west, north
(`tool::default_rise`). Where the cursor is within the cell plays no part, and the proposal stays
while the cursor stays on the block, even as dwarves walk (`TerrierSim::tool_order`). R turns it
to the next accepted direction, a quarter turn clockwise or more, and says where the entrance is
now ("No other way" when there is none). The click orders exactly what is shown.

In the map-first layout's 3D view the map's hover shows the future ramp as it will be (the
full-screen 3D view hovers nothing): the terrain around the block is meshed from a
copy of the world with the order done (`TerrierView.set_ramp_preview`: the block turned into the
ramp, the block above cleared when solid; only the chunks around it and the level caps, again
whenever the hover or the world changes), and a translucent yellow wedge lies over that ramp
(its geometry and level cut rule in Rust, `TerrierView.ramp_wedge` from `mesher::ramp_wedge`,
which `main.gd` `_wedge_for` only draws). So the ramp sits at its level with a ramp's proportions, in the
space it will clear, cut by the level like any ramp, and whatever stands in front hides it. A
queued ramp order leaves the terrain as it is until the dwarves carve it: its marker is an orange
box on the block above when the order clears it, as for a dig, and an orange wedge where the ramp
will be, depth-tested where the view ray enters the blocks the order clears, so the block it is
carved from does not hide it but terrain in front does (`order_wedge.gdshader`). A carved ramp looks like any
other ramp of its material: carving cuts through the turf, so a ramp carved from a grass block is
dirt, like a trench floor (`BlockKind::cut_into`); only the world's own ramps are grass. Where the order is refused the block shows in a deep, nearly opaque red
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
times (on the map also its draw time and look), draw calls, primitives, renderer, GPU name and the quality settings in effect.

Benchmark (fixed 10 s camera path with vsync off, then a summary on stdout; it moves the mouse
to the window centre):

```sh
cargo build
godot --path godot -- --bench                                     # project renderer (Mobile)
godot --path godot --rendering-method forward_plus -- --bench     # to compare
godot --path godot -- --bench-matrix   # ~1 min: one line per setting changed alone (bench.gd CONFIGS)
godot --path godot --rendering-method forward_plus -- --bench-matrix  # same under Forward+
godot --path godot -- --bench-levels   # the same path with the level cut on, one level lower each turn
godot --path godot -- --bench-layout   # ~40 s, camera still: old 3D, old map, map + 3D (small inset, split, levers)
godot --path godot -- --bench-layout --dwarves=50
godot --path godot -- --bench-busy --dwarves=50 --world=256  # ~35 s: a colony digging, felling, hauling; CPU ms per frame
```

Map-first layout (`--bench-layout`, 16 Dec 2026, under xvfb: llvmpipe, debug build, a loaded
machine; software rendering, so only the ratios mean anything, and the owner's Intel laptop is the
judge). Frame time against the old full-screen 3D view (level cut on, camera still; the mean of
its first and last rows, which drift up to 30 %), with 3 dwarves (two runs): the old map 0.16 to
0.18, the map with the small inset 0.53, with the large one 0.63 to 0.73; with 50 dwarves 0.18,
0.64 and 0.81. Nearly all of the inset's cost is its draw (render CPU 0.3 to 0.7 ms). Levers on
the inset alone, against the same inset without: 3D scale 0.5 saves 0 to 7 % of the frame on the
small inset and 20 to 30 % on the large one (blurrier); drawing it every other frame saves 29 to
52 %, but halves its frame rate, so its glide after the map steps. Neither is applied: under
software rendering neither gain says what a GPU would see, and the bench keeps both rows to
judge on the laptop.

Settings: Mobile renderer, no SSAO (Mobile has none), MSAA 2x (Godot's docs warn MSAA can be
significantly slower on integrated graphics), sun shadows in four splits of a 4096 px map with
the default (low) soft filter, low-poly props sharing meshes.

Measured by the owner on 9 Dec 2026 (Intel Meteor Lake integrated GPU, 1280x720, Wayland, GPU ms
per frame from `--bench-matrix`): Mobile 7.39 ms; Forward+ 16.57 ms with SSAO, 13.93 without, so
about 30 fps in play. The renderer is the cost, not the settings. Under Mobile: shadow map 2048
5.10, 3D scale 0.75 5.91, MSAA off 6.89, 1 split 7.17, 2 splits 7.23, filter medium 7.97, high
8.42, ultra 9.53.

Level cut, measured under xvfb (llvmpipe, debug build, 10 Dec 2026; the owner's GPU is the real
judge): a level change rebuilds no chunk, only the cap mesh, 2.1 to 4.8 ms per change in the debug
build including the upload (`level_cut` lines of `--bench-levels`). The cut's look (gated runs at
load < 1.5, 10 Dec 2026): in the game, `level_cut` 1.7 to 7.0 ms per change (median 3.7) against
1.1 to 5.4 (median 3.1) for the plain caps used before it (since removed), three alternated runs
each. The caps stay
one mesh; the grid and depth fade are shader settings; the gauge adds about 6 (2D) draw calls. In
level mode the caps add one draw call and its shadow; on llvmpipe the cut view drew faster than
the whole world (GPU 45.6 against 62.8 ms per frame, fewer faces left). The whole world is
unchanged (GPU 62.8 ms against 62.5 before levels). The old text tool bar added 11 (2D) draw calls; the icon bar (22 Dec 2026)
was not measured.

CPU cost from the timing tests (14 Dec 2026, release build, seed-42 world, one run each with the
machine's load average at 3 to 4.5 on 14 cores; the commands are under "Build and test", one
case at a time with `<case> -- --ignored --nocapture --exact`):

- Mesh data, without the Godot upload (`terrier-gd` `chunk_rebuild_timing`): a chunk 0.078 ms on
  average; the level cut's cap mesh 0.052 ms per level change in the current style, 0.056 in A
  and B; finding the deep openings B marks, 0.053 ms more per level change.
- The 2D map (`map_paint_timing`): the glyph table over a whole level 0.078 ms (14 Dec 2026,
  release, load average 4.8). In the game (debug build, under xvfb) a repaint including the Godot
  draw calls of every glyph logs `map_repainted` at 1.1 to 2.2 ms, up to 9 ms the first time
  a level shows new glyphs (the font builds them). The lit look with edge lines (23 Dec 2026, a
  256 by 256 world, `map_repainted` medians of 10 full repaints, three runs alternated with the
  look before it, load average 6 to 7): 3 levels under the dwarves' 14.0 ms against 12.5, on their
  level 19.3 against 26.6 (fewer characters to draw); `world_size_map_paint_timing` at 256, release,
  4.9 to 5.8 ms against 4.4 to 5.2 without caverns. The edge lines cost the glyph table a lookup of
  the 8 neighbours of each wall that is not buried, and one more 4-byte texel a cell to upload.
- The map's lively look (`lively_timing`: the effects' state for 50 dwarves walking, some
  chatting, sparks flying, without the drawing): 0.002 ms a frame in release, 0.011 in debug
  (15 Dec 2026). In the game (debug build, under xvfb, 50 dwarves, 21 on the shown level, zoom
  3; `shots/lively.gd` prints it, and F3 shows the map's draw time): the map's draw 0.23 ms
  plain against 0.44 ms lively, frame time within the run's noise (14 to 16 ms either way),
  render CPU unchanged (0.22 ms).
- The hover check (`hover_query_timing`, on the 11 083 hits of the default camera's rays):
  `Sim::check_dig` 0.31 ms on average (p99 0.43, max 1.26); `check_dig_with`, given the flood
  fills of where the dwarves can walk (`Sim::reaches`) as the bridge keeps them (`dig_check.rs`),
  0.0049 ms (p99 0.017, max 0.37): nearly all of a check is those flood fills. The trap rule's
  flood fill of the world after the order runs only when the cells around the changed blocks do
  not stay joined nearby (`joined_nearby` in `crates/sim/src/sim/trap.rs`).
- Ticks, 600 per case:
  `tick_timing` (3 dwarves, 10 dig orders) 0.006 ms on average (max 0.56);
  `crowd_tick_timing_50_orders` (50 dwarves, 50 orders) 0.030 ms (p99 0.55, max 1.6);
  `crowd_tick_timing_200_orders` (50 dwarves, 200 orders) 0.19 ms (p99 1.3, max 2.7);
  `free_time_tick_timing_50_dwarves` (50 dwarves, no order, all on free time) 0.013 ms (p99 0.07,
  max 0.6 to 0.8 on the first tick, where all 50 choose at once);
  `waiting_area_tick_timing_50_dwarves` (50 dwarves at the foot of a cliff, a 20 by 20 room
  dragged into it: 20 blocks in reach, 380 waiting) 0.25 ms (p99 0.54, max 1.2; 15 Dec 2026,
  load average 0.3), and the drag itself 4.5 to 7 ms. Without skipping the tasks out of every
  dwarf's reach when pairing them with idle dwarves, the same case took 0.99 ms a tick.
  `sealed_area_tick_timing_50_dwarves` (the same room drawn two blocks behind the face, no way in:
  400 waiting, nobody digs) 0.16 ms (p99 0.49; 22 Dec 2026, load average 7, against 0.02 ms with
  no order on the same machine then), the drag 1.5 ms. Before an idle dwarf's check for a block
  to step off (`step_aside`) began skipping tasks more than two blocks from him, it gathered every
  task's blocks each tick: 2.2 ms a tick here.
  `sealed_area_tick_timing_25_asleep` (the same, 25 of the 50 asleep through the 600 ticks)
  0.086 ms (p99 0.22), against 0.098 ms with none asleep in the same run (22 Dec 2026, load
  average 2.6). Before a sleeper's check that a task changes the block he lies on or the one
  under it began with the tasks within two blocks of him, it gathered every task's blocks each
  tick: 0.32 ms a tick here.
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
and a pan key turns it off. Then the tools (`shots/carve.gd`, digs at 4x speed): the ramp-down tool's key and a
ramp down on the floor next to the dwarf, ordered (`28b`), the ramp (`28c`), the dwarf walking down it (`28d`), and two more ramps and a four-block tunnel at their
foot (`28e_staircase`). Last the level cut on them (`shots/levels.gd`): L at the surface (`29a`),
one level down with the caps (`29b`), the tunnel level with the dwarf in it (`29c`), the tunnel
floor dug down, one level lower the hole without the dwarf, who is above the cut (`29e`), digging
out the staircase's last ramp refused as a trap with its message (`29f`), the map on the same
level (`29g`) with a ramp preview (`29h`), a ramp up carved at the tunnel's end (`29i` ordered,
`29j`, `29k` from the level above), follow mode taking the
level to the dwarf (`29l`), then L back to the whole world. The 3D view takes no order: these
scenarios give theirs on the map, Tab and back (`kit.order_on_map`), and `terrain.gd` fails unless
a click in 3D gives none and says so. Those scenarios film work with free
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
planted-foot time to measure. On 21 Dec 2026 both paces gave 14 % (0.28 m/s hurrying at 2 m/s,
0.17 m/s ambling at 1.25 m/s), the same at every run; the walk clip's own planted foot sways
sideways and drifts about 5 % forward. Every map shot so far is in the plain look. Last, the lively map (`shots/lively.gd`, `lively/32*.png`; `--lively-only` runs it alone):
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
at a time, and the run fails unless four stones lie loose with one grey box each in 3D; the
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
blinking cells. Last the map-first layout
(`shots/map_first.gd`, `40*.png`; `--map-first-only` runs it alone; every scenario before it runs in
the old layout): the small inset top right (`40a`), a map hover and a map dig drag with their
boxes in the inset (`40b`, `40c`) and the orders' markers (`40d`), the split with a hover
(`40e`) and a drag (`40f`) shown in 3D, the drag released over the 3D view dropped, a level down
followed by the 3D cut (`40g`), the legend in the split (`40m`), the map alone (`40h`), with its
legend (`40i`), the small inset back, lively map, F3 on (`40j`), Tab to the full-screen 3D view
(`40k`), and a north-south chat in the split's map part by the 3D view (`40l`); it fails when two
parts of the HUD overlap or one covers the 3D view, the 3D view takes a hover or an order, leaves
the map's zoom (in any state), does not follow the map's level or centre (or overshoots it), the
split's map is not centred in its part or its view bounds are not that part, or Q over the 3D
view changes the level. `--layout-only` (`shots/layout.gd`, `70*.png`, in no other run): the
default screen (`70a`, failing unless the map, the 3D view and the journal are where `SPLIT_RIGHT`
and `SPLIT_3D` put them; it prints the map cells and the 3D ground in view against the old split
and the old start; the help in each view no taller than before its key groups were kept whole,
`HELP_BEFORE`), seven digs in
a row, one journal line "Dig ordered ×7" (`70l`), then orders of two tools in turn, a drag and a
cancel until the journal scrolls (`70b`, failing unless each was told, the digs in a row one line,
the newest last and shown, the bottom message empty), the wheel over the journal (`70c`, failing
unless it scrolls and the zoom, the centre and the hover stay), two zoom steps in (`70d`, `70e`)
and two out (`70f`, `70g`) by the wheel over the map, over the 3D view and the "-" key, each
failing unless both views changed scale by the step (to 0.5 %, measured on screen through each
view's camera), the 3D view's scale is still 0.93 times the map's (to 0.5 %), it looks at the
map's centre (to 0.05 cell) and its centre pixel shows the map's centre cell or a neighbour (the
look-at point is 0.6 m over the floor), then the wheel to the map's zoom limits (`70m`, `70n`),
failing unless the map stops there and the 3D view still agrees as above; the legend (`70h`,
failing unless it shows), the map alone (`70i`), the small inset (`70j`) and its zoom limits
(`70o`, `70p`), and the full-screen 3D view (`70k`, failing unless at the split's scale, its wheel
moving the map's zoom and stopping, out and in, with the map at its limits). Last tree felling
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
(`49h`), the map-first layout's small inset on the square at the map's zoom (`49i`), and a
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
interiors found by picking, away from the help, level line and gauge) and the brightest caps
(90th percentile), and a contour (a point just inside an open cap edge at least 3 times as bright
as the cap's middle) on at least 60 % of the open edges on screen, at least 6 of them. A cap side
towards the high end of a ramp is no open edge: no contour is drawn there. On 21 Dec 2026: contrast
3.62, contour on 7 of 8 edges. It then checks that the level line says how far below the surface
at the view centre it is, with the gauge, and puts everything back.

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

### World size

`--world=N` starts on a world N by N cells across, `--world=XxZ` on one X cells east by Z south
(24 levels at any size), from 24 x 16 to 256 x 256 (`worldgen::check_size`); anything else quits
with an error. Without it, a normal game starts on 128 by 128 (`GAME_WORLD_SIDE` in
`godot/main.gd`; `--world=48` brings back the old size). The sim's own default, 48 by 48, stays for its tests, the shots (`--shots`,
every `--*-only`) and the benchmarks (`--bench*`). It is the same mountainside at any size, not a stretched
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
| frame, map + small inset / old 3D, against 48 (llvmpipe) | 1 / 1 | 1.2 / 1.2 | 1.5 / 1.4 | 2.0 / 1.8 | 2.5 / 1.9 |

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
(`Sim::reaches`, 2.0 ms at 128, 16 unoptimised) and of the trap rule, redone after a block changes and
for each order: a dig order costs about one. The map repaint (the whole level, on each block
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
them (`haul_paths`), as assignment does within a pass: 11 ms. At 48 nothing changes but the time.

## Dwarf model

`godot/models/dwarf.glb` is a rigged, animated dwarf made with [Tripo](https://developers.tripo3d.ai/)
from the concept `assets/concept/dwarf/miner-a.png`, then finished in Blender by
`tools/blender/build_dwarf.py`: about 4,900 triangles, one 2048 px base-colour texture, Tripo's
78-bone biped skeleton plus `R_Tool` (see below), a 112-triangle pickaxe, and seven in-place
clips: `idle`, `walk` (Tripo's), `dig`, `ramp_up`, `ramp_down`, `climb_up`, `climb_down` and
`ladder` (hand-keyed), plus two held carry poses. `dwarf_view.gd` scales it to 1.15 m (a block is 1 m), turns it to face its walk or
its dig target, and plays `walk` while the sim reports `walking`, `dig` while `digging` and `idle`
otherwise (0.2 s blends, 0.15 s into the dig, 0.3 s out of it). Walking onto or off a ramp plays
`ramp_up` or `ramp_down` at the rate where its stride matches the move; a climb plays `climb_up`
or `climb_down` (below). On a ladder he goes straight up or down with the sim, facing the
ladder's wall (the sim's facing), 0.14 from his cell's middle towards it (`LADDER_REACH`, the
distance the ladder clip is built for, asserted) as far as he is on the ladder: none on its
foot's floor and on its top, eased in over 0.4 of a level (`TerrierSim.dwarf_move`'s `ladder`,
`bridge::ladder_hold`), so he steps on and off with no jump; standing or digging in a ladder cell
off its foot he stays against it. While at least half on it he plays `ladder` (below), not run
free but put where his height says, so his feet are on the rungs and going down plays it
backwards; stepping on and off, the walk clip, blended. The ground ring lies on the slope; on a
ladder it is gone a third of the way on.

Every clip is made on flat ground. `godot/foot_placement.gd`, a `SkeletonModifier3D` on the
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
zoomed out and tells the dwarves apart (`shots/carry_ring.gd`, `--carry-ring-only`). Needs
have their own shots (`shots/needs.gd`, `52*.png` to `55*.png`, `--needs-only`, in no other run):
the starting food in 3D and on the map, a dwarf eating, one asleep in 3D and on both maps, then
hovered with the journal's lines. A dwarf hurrying (see "Rules in this version") plays the walk
clip faster, as fast as his shorter step, and leans forward a little (`HURRY_LEAN`); the 2D map's
lively glide follows the shorter step too. Its shot is a sheet of a hurried walk beside an amble
(`shots/pace.gd`, `57_paces_walk_sheet.png`, `--pace-only`, in no other run). The ladder tool
(see "Levels and the order tools") has its own (`shots/ladder.gd`, `58*.png` to `62*.png`,
`--ladder-only`, in no other run), in the map-first split: first, the split's help (fails unless
two lines, more after H) and the tool bar naming Ladder, one cell per tool, within the map part
less 12 px; a ladder placed and dropped (Esc, a
right click), placed again and taken four levels down (its preview on the map and in 3D),
ordered (fails unless the map shows the signs it will have, `↓` `↕` `↑`, on its levels), dug (its
middle, its foot and its top, the same signs; failing when L's message names another level),
hovered (fails unless the level line says "Can't dig: a ladder passes there" on its middle and
its top), the dwarf climbing it (59e, the dwarf full size on the ladder's fill; fails unless his cell is a ladder's), close in
the full-screen 3D view (59f), the same at the game's normal distance (59i) and close with the
camera turned half round, the ladder on the near wall (59j), a sheet of the ladder loop across a
level up (`59k_ladder_up_sheet.png`), off its top (61a); the ladder alone in 3D cut at its middle, its
foot and from the surface (60a to 60c: each fails unless its rungs' wood shows round the shaft);
the dwarf climbing down (61b), a sheet of a level down (`61f_ladder_down_sheet.png`), digging
beside the foot from the ladder (61c), an alcove past it, then a room dug in the rock behind the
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
`--drag-guard-only`, in no other run): a map drag under way, then Tab (and a release in 3D), Tab
and a press, drag and release in 3D (no drag starts there), V, a level down, another tool's key, a release
over the tool bar and over the help; each fails unless the drag is gone, no block was ordered, no
`SCRIPT ERROR` was printed and the HUD says the drag was dropped (in 3D, that orders are given on
the map). Then the ladder tool, placed by a click, and a level down: it fails unless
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
When two or more share a cell, pass through the same cell or swap two cells, each is drawn about
a quarter of a block aside, across his move (`TerrierSim.dwarf_offsets`, `side_offsets` in
`crates/gd/src/bridge.rs`): the side is fixed by the move's axis and the pair's order of index,
weighted by how close they are, eased in and out (`SIDE_EASE`); ring and dig effects follow the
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
- `ramp_up` (26 frames, a loop of two steps): assertive, the torso leaning in about 13°, long
  pushing steps with high knees, fists pumping. `ramp_down` (16 frames): careful, weight back,
  short steps with bent knees and low feet, arms held out for balance, head down to the footing.
  Keyed like the climbs (hips, lean, spine, head, fists, feet, two-bone IK), on flat ground; foot
  placement puts them on the slope in the game.
- `ladder` (24 frames, a loop of two rungs, 1/3 m; `ladder_keys`): hand over hand, the left fist
  with the right foot, then the right fist with the left foot, each moving two rungs a loop.
  Keyed like the climbs, in place, on the game's ladder (`LADDER_*`, mesher.rs's measures): the
  body moved onto the ladder's middle and raised, leaning back a little, head up; each foot planted
  half the loop with its toes on a rung, then swung up two rungs, out from the ladder and back in;
  each fist planted half the loop on a rail's face, from 0.15 model units over the shoulder down
  to just over it, then swung up on a straight arm, out from the ladder and over. This dwarf has
  no elbows to bend (shoulder to fist 0.32 model units, his belly 0.33 in front of his
  shoulders), so a straight arm only reaches the rails near shoulder height: the hips sway in and
  out and the shoulders turn (a spine `twist`, the ladder's alone) so each planted fist stays one
  arm from its shoulder, both at each hand-over. Built `LADDER_FRONT_M` (0.25) from the ladder's
  front, the view's `LADDER_REACH` from the column's middle. The view places it by height:
  `loop_rise_m` a loop, frame 0 with his feet on a level's floor, so a planted foot is on a rung's
  top wherever he is, and down plays it backwards. A loop never ends, so the stall that can stop a
  climb clip (above) cannot stop it.
- `carry_stone`, `carry_log`: held poses for haulers, the item resting on the right shoulder and
  the right fist holding it (behind under the stone, under the log in front of the shoulder),
  keyed like the climbs; Tripo skinned the right arm below the shoulder to one bone, so it stays
  straight and the stone's fist reaches back rather than up; the rest is idle's first pose. `Carry_Stone` and `Carry_Log`, bones
  without skin weights carried by the right forearm, sit at the item's centre in that pose: the
  view hangs the item on them (`DwarfView.hold_point`), so it stays in the hand. A two-handed hold
  in front of the belly was the first aim, but this dwarf's arms are too short for it: shoulder to
  fist is 0.32 model units, and a stone clear of the belly and beard needs its fists about 0.4
  from the shoulders. `godot/carry_pose.gd`, a `SkeletonModifier3D` before foot placement, lays
  the pose over whatever clip plays on `R_Clavicle` and the bones under it only (legs, hips, head
  and the left arm's swing stay the clip's), blended in and out over 0.2 s at pickup and drop.
- `godot/models/dwarf_clips.json`: the dig length and impact time, the ground speeds of `walk`,
  `ramp_up` and `ramp_down`, measured from each clip (the planted foot slides back at 0.346,
  0.615 and 0.966 model heights per second), the climbs' length, root path and planted spans, and
  the dwarf height the clips were built for (the view asserts it matches), and the ladder loop's
  length, rise a loop, distance from the ladder's front and planted spans. The view plays each
  walk clip at the move's horizontal speed divided by its ground speed, so the feet do not slide:
  `walk` about 3.1x (5x hurrying), `ramp_up` 1.18x (1.2 s per move), `ramp_down` 1.8x (0.5 s per
  move).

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
rungs). For `ramp_up` and `ramp_down` it fails if the loop does not close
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
game's miner above. `base_masks.py` writes a creator base's colour zones and body regions and is
always run with `--base`. The bases, their Tripo downloads, outputs and body-dependent
settings (grip, climb grab, ramp strides, foot fix) are in `tools/blender/dwarf_bases.py`; the
clips' timing, poses and IK are shared, so every base gets the same seven clips at the same sim
timings, and `ladder` only where `dwarf_bases.py` declares it (`male_v3` does not).

`male_v3` is the modular male base for the character creator: bald, in briefs, barefoot, with open
hands and five weighted fingers (Tripo task ids and costs in
`assets/characters/dwarf-male-v3/manifest.json`). It builds into `godot/models/bases/male_v3/`
(`male_v3.glb`, `clips.json`), where `base.json` puts it in the creator's catalogue with its colour
zones (`zones.png`) and body regions (`regions.png`). What differs from the miner:

- No forearm fix: its right-hand joints mirror the left ones (the build measures this and logs
  it).
- Feet: Tripo's `idle` and `walk` put the toes, and in `walk` a heel, up to 85 mm under the floor.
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
- Arms: Tripo's `idle` and `walk` rest the hands on the hips; the build swings both arms 11° out
  at the shoulders (`arms_out`) so they hang clear of a worn tunic and belt. The other clips start
  from `idle`'s first pose, so they start and end in it too; the check skips the arms when it
  compares `idle` and `walk` with Tripo's.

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
  deltas in the head's rest frame. Poses: the expressions `neutral`, `happy`, `surprised`,
  `angry`, `sad`; `blink` (a little past closed, so the lids overlap); `talk_jaw` (the jaw at
  its widest, 5°) and `talk_corners`. Poses blend linearly; the jaw's turn is kept within
  `jaw_max_deg`. The mouth corners follow the jaw at 0.5, baked into every pose that opens it;
  the lids follow the eyeballs at `lid_follow` (0.15), applied by the creator. `timing`: blinks
  2 to 6 s apart (2 frames closing, 1 held, 4 opening), expression changes over 0.2 s, talk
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
  `SkeletonModifier3D` (`godot/creator/face_layer.gd`), run after the AnimationPlayer has posed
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
The catalogue's `beard_b` is still the earlier rigid one: `--finish` stops at the tunic's
retexture check since the face rig went in (see ETUDE.md), so it has not been rewritten.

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
  face's width over the jaw (never widened), then its rim and inside seated on the cheeks, jaw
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
  drawn down the forehead to the crop's hairline (Tripo's was high, the temples bare).
  - `hair/hair_crop`, `hair_topknot`: rigid on `Head`. `hair/hair_long`, `hair_braids`: skinned
    on `Head`, the neck and the spine (rigid, they went 30 to 35 mm into the upper back in
    `walk`). Each has a region map (see "Head layers"): below the brim line `hair_long`, above it
    the crown `hair_top`, the back `hair_back`, the rest `hair_sides` (the brim line is hard hat
    B's, 0.866 m; the fit fails if the helmet's brim moves off it); hair standing more than
    25 mm off the skull above the brim line is `hair_top` too, and so is all of the topknot's
    hair above it (its shaved sides hug the skull: a hat's shell came down through them).
  - `beard/beard_short`, `beard_braided`, `beard_forked`, `moustache/moustache_handlebar`:
    skinned to follow the face (`Jaw` and the mouth corners, "Face rig"); the mouth is left open. The three beards' rim and inside are seated on the face
    as beard B's are (their gaps were up to 17 to 30 mm). The moustache is scaled to two thirds (its width to
    0.54): the fit fails if its tips reach past the head's widest at their height or show past
    the head from behind (straight back and up to 10° off).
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
- Camera shake: `Camera3D.h_offset` / `v_offset` only (the rig never moves, so nothing drifts),
  2 px on a hit and 5 px on a break at 720 px tall whatever the zoom, back to exactly zero in
  0.16 / 0.3 s of real time (it settles through a pause), and only when the struck face is on
  screen. F4 cycles full, half, off
  (`SHAKE_STEPS`; set its first entry to 0.0 to start with no shake).
- Debris: 6 chips on a hit, 16 plus 8 dust puffs on a break, in the block's side and top colours,
  thrown from the struck face, falling, bouncing once on the dwarf's floor, shrinking away in under
  0.8 s. Break chips are 1.3 times bigger. Zoomed out, chips and puffs grow together so the
  smallest stays at least 5 px (chips) or 12 px (puffs) of a 720 px view (`CHIP_MIN_PX`,
  `DUST_MIN_PX`). One `MultiMeshInstance3D` each for chips and dust (no shadows), so at most two
  draw calls and about 600 triangles for 48 chips and 16 puffs, the pool caps.
- Dwarf: squash at impact (9 %, 13 % on a break) with a springy rebound, and a 4 % stretch while
  the pick is cocked, on a `Body` pivot at the feet over the clip (the clip and rig are unchanged).
- Struck block: a box just over it (`dig_block.gdshader`, unshaded, alpha) shows cracks that spread
  as hits land, so the remaining durability reads, plus a flash and a slight bulge on each hit; on
  the break a white ghost of the block flashes, grows and fades. One draw call, 12 triangles.
- 2D map: the cell flashes on a hit, stronger and growing on a break (one `ColorRect`).

The struck face is the side facing the dwarf's cell, or the top for a block at its floor level;
on a ramp it is the slope when the dwarf is on its low side (or above it), else the side facing
him, and the crack overlay, flash and ghost are a wedge over the ramp, the chips and dust thrown
from the slope (`crates/gd/src/hit.rs`, tested; the bridge adds `face`, `kind`, `color` and `top_color` to each
`dig_hit`). The swing itself always lands at knee height, whatever the target's height: the
effects are placed on the real target's face, not on the pickaxe.

## Character creator

A test scene for modular dwarves. It defines a dwarf's identity: base body, skin colour, hair
style, beard, moustache, eyebrows, hair colour, eye colour and underwear colour. It also previews
equipment (headwear, top, bottom, footwear, gloves, back, hand item, accessory), which the game
will put on later. Pieces are recoloured from curated palettes, and the dwarf plays every clip.
It is separate from the game: `main.tscn`, the sim and the probes do not use it.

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
  orthographic, true isometric, at the game's default zoom (`camera_rig.gd` `ZOOM_DEFAULT`, read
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
  passes 0.75 (linear light), it eases towards 1 without reaching it, so a light colour keeps its
  hue and its highlights instead of clipping to white (`godot/creator/tint.gdshader`). Every zone must match a surface.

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
- Moves and their ticks: walk 8 (5 hurrying); onto or off a ramp going up 12, going down 5, at
  either pace (each is half a block of rise, so walking up a ramp row is 2 moves: 0.83 blocks per
  second up, 2 down, 1.25 on the level); up or down a level of a ladder 12 (`LADDER_STEP_TICKS`);
  climb up a one-block step without a ramp 20, climb down
  one 12. The path search counts each at its ticks before two paces (a ramp down 6, the same at
  both paces), so the routes did not change with them. Climbs need open floor on both sides and headroom. Rises or drops
  of two or more are not traversable, so a one-block hole never traps a dwarf, a two-block one
  does. Every walk, work and free time, takes the cheapest route by `MoveKind::cost` (`path.rs`):
  a move's ticks, plus 32 (`CLIMB_PENALTY`, four flat steps) for a whole-block climb or drop. So
  a dwarf keeps to flat ground, then ramps, and walks round a climb when that is at most about
  four cells longer; he climbs when it is the only way. Reachability is unchanged.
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
  `tree_variant` a round crown of leaves or a conifer of three tiers (the models
  `godot/models/tree_a.glb` and `tree_b.glb`, built by `tools/blender/build_tree.py` from Tripo
  downloads and scaled to its height: about 2.4 to 3.2 m across, the conifer 2 to 2.6 m, from about
  half its height up), as is its turn. The base blocks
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
  order's marker is an orange sleeve around the trunk, up its bare part in its own cell, and the
  tree's prop tips over away from the dwarf, or to the open side across when a block stands where
  it would sweep or land (`TerrierSim.tree_fall`: never through terrain, never back on him; with
  no side open it sinks into its foot), in 0.6 s, until its crown rests on the ground
  (`Props.rest_angle`: at least 76 degrees from upright; its crown, wider than its bare trunk
  is tall, sinks into the ground rather than prop it up at 45 to 68 degrees), lies a moment and
  goes (`main.gd` `_fell_prop`; its crown receives no shadow while it falls,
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
  each dwarf and task once (`OrderStarted`: the task is reserved by that dwarf's job). A dwarf with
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
  pause of 2 to 5 s), join (2: walk to a flat cell beside a free dwarf within 6 cells, along x or
  z on his level; a chat starts there), chat (27: with a free dwarf on the next cell along x or
  z, same level, both cells flat, so two dwarves side by side nearly always chat; both stand for
  4 to 8 s, face to face or side by side looking the same way across the pair, drawn:
  `Dwarf::chat_pose`; `Event::ChatStarted`) and rest (3: 3 to 8 s). Free time keeps off slopes:
  walks end, rests and chats happen on flat cells, and a dwarf who becomes free on a ramp first
  walks off it to the nearest flat cell (he stays when none is near). No free walk crosses a
  block a task changes: its digger would hold his last hit for him. Taking a task ends a chat
  for both. Every draw comes from free time's
  own random stream of the seed. `Sim::chats_between` counts the chats of each pair (nothing
  reads it yet). `Sim::set_free_time(false)` gives the game as it was before free time, one
  stopped dwarf per cell included: a test checks that the scripted games end as recorded
  (`tests/tasks.rs`, recorded before free time, re-recorded once when one stopped dwarf per cell
  came). The
  HUD's journal (see "Map first") tells discoveries, a full stockpile, and chats,
  one line per pair a minute at most; in 3D a chatting dwarf turns to the way the sim has him look.
- The hidden underground (`crates/sim/src/known.rs`), in a world with caverns only. A world is
  generated with them or not (`worldgen::generate`'s `caverns`, `Sim::with_size`): a new game has
  none (`Sim::new`, the game's default; `--caverns` turns them on, `TerrierSim.set_caverns`; the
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
  hauled as stones are, beside any stone already in that cell. The map shows stones as `▪`, logs as `=`; the 3D view a stone as a small
  grey box on the floor, a log as a brown log with pale ends on its side, about as thick as a
  trunk and two thirds of a block long, the stones and the logs of a cell piled (three, then two
  on top, well inside the cell: `pebbles_stay_inside_their_cell` in `bridge.rs`), up to 5 a cell (`TerrierSim.item_pebbles(kind)`, `main.gd` `_refresh_items`), cut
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
  the 3D view a flat translucent mauve tile on its floor (`main.gd` `STOCKPILE_TINT`,
  `TerrierSim.stockpile_tiles`), the stack's pebbles on it.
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
  a stone for the stockpile` or `carrying a log to the stockpile`; the 3D view puts a pebble or a
  log on the carrier's right shoulder, held up by his right fist (`DwarfView.hold_point`, see
  "Dwarf model"; on the placeholder dwarf `main.gd` `CARRIED_AT`, `CARRIED_LOG_AT`; a log along
  his facing). A stack holds one kind only, so stones
  and logs go to separate cells (`logs_are_hauled_and_stack_apart_from_stones` in
  `tests/scenarios.rs`).
- Needs (`crates/sim/src/sim/needs.rs`, every number a named constant at its top). Each dwarf
  has two gauges, hunger and sleep, full when fine, falling one a tick (10 a second; a day is
  `DAY_TICKS`, 10 minutes): about three meals and one sleep a day. Below its low mark a need takes
  the free-time slot, before any pastime; below its urgent mark it comes before work: a worker
  leaves his task between two swings (never mid-swing; holding his last hit for a dwarf on the
  block is not mid-swing), its reservation released
  (`Event::TaskLeft`) and the hits he landed kept on the task (`Task::progress`, for a block or a
  tree; also when a digger loses his way to it): whoever takes it next goes on from there. A
  hauler puts his item down where he stands. Urgent sleep comes first, even
  on the way to eat (hunger stops while he sleeps). Hungry, he walks to the nearest ration he can
  reach and nobody else counts on (loose or stacked; two dwarves never go for the same one), eats
  it there for `EAT_TICKS` and is full; with none in reach the journal says so once
  (`is hungry and can reach no food`), and he looks again every 2 s. Tired, he lies down where
  he stands, else on the nearest flat cell off the stockpile, off tasks' blocks and with no food
  on it, until full (4 a tick); a task come to change his block gets him up to lie down
  elsewhere. Eating or asleep he is never given work. A new game's dwarves start with staggered
  gauges (`stagger_gauges`: spread over the first half of the way to low, none low), so they do
  not all eat, then sleep, on one tick. An empty gauge kills nobody: he digs 1.5
  times slower (`SLOW_SWING_TICKS`) and the journal says so. No food is produced yet: a new game
  puts `START_FOOD_DAYS` days of rations (3 a dwarf a day, piles of 5) on the nearest cells
  around the start, a third item kind (`Ration`, `%` on the map, sacks in 3D), hauled and
  stacked as stones are. The journal tells a need gone urgent or empty, food running low (one
  day left) and food run out; the hover line adds `hungry`, `very tired`, `starving` and so on,
  and says `eating`, `going to eat`, `sleeping`. A sleeper lies on his side in 3D with a `z`
  over him, and has a small `z` by his sign on the map. `Sim::set_needs(false)` (a test switch,
  not saved) takes the food away and keeps the gauges full: the recorded games play as before
  needs (`tests/tasks.rs`).
- Saves are JSON (`Sim::save_json` / `Sim::load_json`, `crates/sim/src/sim/save.rs`) with a format number checked on load:
  format 11 (`SAVE_FORMAT`; the true world under `truth`, its blocks one number, material plus 4
  times the shape: 0 a cube, 1 to 4 a ramp's direction, 5 to 8 a ladder block by its wall's
  direction (east, west, south, north); what the colony knows, `known`, a bitset of
  64-bit words; the dwarves, each with his name, job and free time (`doing`, left out when he has
  none; a haul as `{kind, from, to, carrying, path}`); the task list with priorities; the move in progress is saved with its kind and elapsed
  ticks; a task's kept hits as `progress`, `[block, hits]`, left out when none; free time's setting, random stream, the colony's start and the chats per pair under
  `free`; the items under `items`, last: the loose ones as `[[cell, kind], count]`, then the
  stockpile's cells as `[cell, [kind, count] or null]`, left out when there are none; the world
  as known is rebuilt on load; a world without caverns saves its bitset whole, so nothing in the
  format says whether a world has caverns: saves from before caverns were a setting load as they
  were, caverns and unknown included). Format 11 gave a ladder its wall, on its blocks and on its orders
  (`{"Ladder": "PlusX"}`); a format-10 save loads with each ladder walled by `ladder_wall_for` in
  the loaded world (see "Ladder"). Format 10 added ladder blocks, the ladder order and moves, saved
  under their first names (`"Spiral"`, `"StairUp"`, `"StairDown"`); the first format-10 saves
  also listed the stairs given under `stairs`, ignored on load (a straight stair's ramps stay
  plain ramps; a ladder is read from its blocks, `Sim::ladder_at`); formats 7, 8 and 9 load as they
  are (an old 3 × 3 helix of ramps loads as plain ramps). Format 9 added needs: a dwarf's gauges under `needs` (left out
  when both are full), meals and sleeps as jobs (`{"Eat": ...}`, `{"Sleep": ...}`) and rations
  (`"Ration"`); format 8 added the fell order and logs (`"Fell"`, `"Log"`); formats 7 and 8
  load with their dwarves full (`READS_FORMATS`: 7, 8, 9, 10). Older formats (6 had no items) are
  refused with `UnsupportedFormat`, as are air ramps, ramps on nothing, a known bitset of the wrong size, a job
  whose task is missing, a task reserved twice, and free time out of its bounds (a chat not
  answered, or not beside his partner in the same pose with looks that fit it, a duration or a
  walk out of range, free time with a job), loose items counted zero or lying in a cell that
  is not known ground, a stockpile cell that is not known flat floor or holds a stack of 0 or
  more than `STACK_MAX`, and hauls that fetch more items than lie there, go to a cell off the
  stockpile, or overfill or mix a stack. `TickReport.changed_blocks` gives each change as the block before and
  after, so a carved ramp reports its material and shape.
