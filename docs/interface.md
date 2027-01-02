# Playing: controls and what the screen shows

## Controls

The game opens on the 3D view of the whole world, to look only (the tool bar's eye, key 0), with a mini-map top right (see ["Layout"](#layout)
below). Controls: Space pauses the game and resumes it (see
["Pause"](#pause) below): the world stands still, the views, the camera and the orders do not. Orders are
given in the 3D view (see ["Tools in 3D"](orders.md#tools-in-3d)): left click there gives the current tool's order (the highlight is yellow
when it is possible, red with a message when refused); with Dig, Dig down, Fell, Smooth and Cancel a drag
gives it over a rectangle.
The 3D view takes them while its level cut is on; over the whole world (where the game opens; 0 or L
goes back to it) a click gives no order and says so, and the tools are greyed until one is picked,
which cuts at the level. A dig marker over a ramp is a wedge.
0 shows the whole world, to look only; again, the colony as a model (see ["Levels and the order tools"](orders.md#levels-and-the-order-tools)). PgUp / PgDn
from there go through the levels with no tool in hand (`main.gd` `looking`): a click orders nothing until a tool is picked, 0 comes back. Looking
only, at any level, outdoors or at the model, nothing that helps with building lies over the scene (the orders' orange, the rooms' outlines and tags, the block being dug): small signs
(`work_signs.gd`), one for the blocks ordered side by side, more along a wide work (`sites.rs`), tell where work goes on. A room being dug has a single
one, on clear floor (`room_site`), with how many of its blocks are dug; on its levels a line runs round it on the ground cut there and what is left to dig is lightly
hatched, as are the blocks of that level ordered in no room (`loose_orders`), on their sides in the open too (`open_sides`: the whole block goes), and until it is done its walls are all cut at the level, whatever is dug over it (`tall.rs`, `Sim::rooms_at_work`), with a tool in hand too; outdoors, work out of sight under the ground has its own beside the opening that leads to it (`mouths.rs`). The other digit keys pick the tool, as the tool bar shows them, bottom left
(see ["Tool bar"](#tool-bar)): 1 dig (the default), 2 dig down, 3 stairs: click, PgDn / PgUp to say how far they go, click (see ["Levels and the
order tools"](orders.md#levels-and-the-order-tools)), 5 ladder: click a cell, PgDn / PgUp to its depth, click (below), 6 fell trees, 7
stockpile: drag a rectangle (see ["Rules in this version"](rules.md#rules-in-this-version), stockpile), 8 smooth walls and floors: drag over a room
(below), 9 cancel: click or drag over
orders to take them off (below), B a whole room, U fill a hole or lay a block; R turns
the stairs. Wheel or + / - zoom (by the character on the key, keypad too; hold to repeat), WASD / arrows or middle /
right drag pan, F3 shows the performance readout, F4 sets the camera shake on digs (full, half,
off), F6 the map's look
(lively or plain) and F7 its scanlines (see ["Lively map"](#lively-map)), F8 the ghost terrain over the 3D level
cut outdoors (see ["Levels and the order tools"](orders.md#levels-and-the-order-tools)). In 3D, Q / E rotate the camera by 45°, a corner of the rooms towards the player and a side in turn (`camera_rig.gd` `turn_view`), C changes its angle, X lowers or raises the level's walls (see ["Tools in 3D"](orders.md#tools-in-3d)) and F follows the first dwarf (the view glides after him;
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

## 2D map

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
| `○` | a tree's trunk, on the levels above the tree up to its top (trees are 3 or 4 levels tall, see ["Rules in this version"](rules.md#rules-in-this-version), felling), in a bark brown; from higher up its top, dimmed like anything lower |
| `♧` | leaves: a tree's crown, on the 8 cells around its trunk on its top two levels where there is air, only at its edge (inside a grove, the ground under it), in a shaded green dimmer than every sign of the level's own, so a grove recedes behind them; from higher up dimmed like anything lower |
| `▪` | items lying there: a stone, quiet grey, dimmed below the level like trees and boulders; lying loose under cover (`slice::loose`: on a floor under cover, off the stockpile) smaller (60 %, `LOOSE_SIZE`) and dimmer (`LOOSE_STONE`), so a dug-out hall full of them stays quiet, a stack on the stockpile whole and lighter; with more than one, how many, a small light digit on a dark plate in the cell's bottom right corner (`+` past 9), on cells 20 px wide or more (`view2d` `COUNT_MIN_PX`; smaller, the digit is illegible); small at a dwarf's bottom right, the item he carries (both looks, gliding with him in the lively one) |
| `=` | logs lying there, from a felled tree, in a warm brown; counted and carried as stones are |
| `□`, `☼` | a wall a dwarf worked smooth (see ["Rules in this version"](rules.md#rules-in-this-version), smoothing), on the same band as its `#`; `☼`, in a flame's yellow, one with a torch |
| `+` | a floor a dwarf worked smooth |
| blank, rock or dirt tint | solid ground with no open space beside it (`slice::Cell::buried`), the mass: a quiet flat fill, a cool grey for rock, a brown for dirt (`ROCK_MASS`, `DIRT_MASS`), no sign, a little lighter than a dug floor and the unknown's black and far darker than a wall's band: dug rooms and corridors read as dark holes in it, ringed by their walls' light bands. Without caverns (the default) "beside it" is on the level: none of the 8 blocks round it there is open, whatever lies over or under it (8, not 4: the cell diagonal to a room's corner keeps its `#`, so outlines close round corners and follow diagonal corridors), so a `#` always faces something open on the shown level; ground under a dip of the surface is this fill. Under dug-out space just over it (`slice::open_above`: air under cover, a room or tunnel one level up, or a cut-in ramp; never the open sky over a dip, nor a block the colony does not know) the fill is 1.3 times lighter again (`BURIED_OPEN_ABOVE_LIFT`), still no sign and darker than every `#`, so the outline of what lies just above shows when looked for. With caverns, in any direction (the block and the 26 around it full cubes, as the colony knows a wall only next to open space it has seen), rarely shown (blocks made known by an order's first swing) and left out of the legend, which lists the unknown in its place (one legend height either way) |
| blank, black | unknown to the colony, only in a world with hidden caverns (`--caverns`); in the legend only there |
| orange background | a queued order on the block the cell shows: plain orange, the ground's own sign (`#`, floor, ramp) dropped, so one ordered cell reads as an order at any zoom; what stands there (a dwarf, an item) keeps its sign on top. A tree ordered felled: its `♣` (its `○` on the levels above), dark, on the same orange |
| orange tint | a queued order given from the level just above or below (`slice::ORDER_REACH`, 1), on a column showing none of its own (`slice::order_offset`: a dig's, a ramp up's, a ladder level's and a felling's own level, one over the block for a dig down and a ramp down): the cell's own fill mixed half and half with the orders' orange (`slice::off_level_tint`), no number, no frame, drawn under the cell's sign, so the ground's sign (`#`, a floor's, a ramp's, a ladder's) and whatever stands there stay on top; the nearest one per column, the higher on a tie. The hover names it: "dig ordered 1 level below", "ramp up ordered 1 level above" (`slice::off_level_text`). Orders 2 or more levels off are not shown. A ladder still to dig shows instead, on each level it links, the sign it will have there (see ["Levels and the order tools"](orders.md#levels-and-the-order-tools)) |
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
  or `▼` in yellow. A dig hit flashes the cell (see ["Dig feel"](models.md#dig-feel)).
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
  boulders) is one canvas item, repainted only when the level or a block changes; orders and items near what is
  shown are drawn over it when they change, those that blink, the dwarves and the hover each frame
  (`cargo test --release -p terrier-gd map_paint_timing -- --ignored --nocapture`, see
  ["Performance"](performance.md)).
- The blink (table above) is drawn in that per-frame pass, so it repaints nothing more: which
  cells blink is `slice::taken` (from `Sim::taken_blocks` and the haulers' jobs), how deep
  `slice::TAKEN_DIM`, the rhythm `lively::blink` from the map's clock (`TerrierSlice.blink_clock`,
  game time). Measured with `--world=128 --dwarves=50` and 410 queued orders, 23 to 30 of them
  taken (16 Dec 2026, xvfb, llvmpipe, debug build): the map's draw time stays within the
  run-to-run spread (plain about 0.46 to 0.65 ms, lively 0.67 to 0.76 ms, median, before and
  after alike). The 3D view's order markers do not pulse; the block a dwarf has taken does (`work_marks.gd`). Shots: `--blink-only` (`shots/blink.gd`).

## Layout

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
- While a room is laid out its section is under it (see ["Room tool"](orders.md#room-tool)).
- There is one `TerrierSlice`: the mini-map draws it in a `SubViewport` of its own, the full-screen
  map in the window (`main.gd` `_apply_view` moves it). The full-screen map has its own zoom (0.6 to
  10, `map_camera.gd`), the 3D view its own (8 to 160 m tall, `camera_rig.gd`).
- The mini-map and the side view are sized by their left and bottom edges and the corner between, marked in gold
  (`godot/panel_sizer.gd`): as wide as each other (14 to 45 % of the window), each as high as pulled; a double click puts both back. Kept, as
  shares of the window, in `user://view.cfg`.
- Where the HUD goes (`main.gd` `_layout_hud`, every frame, so a window resize keeps it right): the
  help top left, wrapped clear of the mini-map, a key and what it does never broken across two lines
  (`_whole_groups`); the "New game" button beside it; the level line under it, then the F3 readout; the side view under the mini-map; while
  paused the "Paused" label on the level line's row at the window's centre (see ["Pause"](#pause)); the tool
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

## Saving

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
  (see `SAVE_FORMAT` in ["Rules in this version"](rules.md#rules-in-this-version)). When to save and what to go on from: `godot/save_game.gd`.
  A new game starts the scene afresh (`main.gd` `_start_new_game`), so nothing of the old one is left.
- Shots: `--saving-only --save=<file of its own>` (`shots/saving.gd`, `81*.png`, in no other run): a colony
  saved, resumed, resumed from the save before when the last is damaged, left for a new one.

## Tool bar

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

## Pause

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

## Sounds

`godot/sounds.gd` plays what is heard, out of files made by `tools/make-sounds` (plain Python: noise and ringing modes, nothing recorded or downloaded; the
same script gives the same files, `godot/sounds/`). To change one: change its recipe there, run it, then the import. How loud each is and how far it
carries is set in `sounds.gd` `KINDS`.

- **The pickaxe**: each stroke (the sim's `dig_hit`), on rock, on earth or in a trunk; the last one is the block that comes apart. On a wall worked
  smooth, a lighter one.
- **A tree**: its trunk cracks as it starts to go (`tree_crowns.gd` `_fell_prop`), its crown thumps and rustles where it lands.
- **The footsteps**: a foot that comes down in the clip, as placed (`feet.rs`, the signal `landed`), on grass, earth or rock (`TerrierSim.trodden`). None on
  a ladder, nor from a dwarf nobody sees, whose feet are not worked out.

The meadow has its own, in `godot/ambience.gd`:

- **The wind**: the open air, louder from high up, and the leaves, as loud as there are trees round the point looked at. Near enough to see a gust go
  through them, they rise with it: `gust_at` is the same sum as `lean` in `wind.gdshaderinc`, and changes with it.
- **The birds** (blackbird, robin, great tit, chaffinch, sparrows, a cuckoo in the morning): each sings a few phrases from a tree that stands near
  there. Many at dawn, few at noon, some in the evening, none at night (`SINGERS`, `BIRDS`). Where the trees are felled there are none.

Under the meadow both go, level by level, duller and softer, until nothing is left four levels down. They keep to the player's time: at 4x no bird hurries.
The check is `--ambience-only` (`shots/ambience.gd`, no picture, in no other run).

The ear is over the point looked at, as far back as the view is tall: zoomed out, the steps are lost first. A dig out of sight, under the ground or on
another level, is heard dull, through the rock. The pause holds the sounds. At 2x and 4x the steps are softer, not higher.
The key after those of the speed (`sound_key.gd`) goes from full to low to off; the choice is kept with those of the view. The shots and the benches
play everything with the machine silent. Shots: `--sounds-only` (`shots/sounds.gd`, `134*.png`, in no other run), which tells that each stroke, step and
tree is heard once and as what it is, not how it sounds.
With 30 dwarves at work (`--bench-busy`, 192 wide) a frame takes 13.4 ms on average with them as without, two runs each in turn.

## Lively map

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
