# Performance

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
godot --path godot -- --bench-play     # ~12 s: the game as it is played (192 x 192 x 48, level cut, mini-map, 10 dwarves, noon)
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

On 2 Jan 2027, parts of the dwarves switched off every 30 frames within one run: what the 30 wear cost 1.0 ms a frame in clothes alone, drawn as
eight surfaces in every pass; joined in one (`creator/joined.gd`), 0.3. Their feet cost 1.1 ms, 0.7 once the ground is asked for in one
borrow of the world, once per foot, and the hips left alone on flat ground. The logs near a dwarf are looked for when he changes cell. In all 13.5 ms a
frame against 14.9 (3 runs of each, in turn). What is left is spread out over the other pieces, the bones and the scripts.

CPU cost from the timing tests (14 Dec 2026, release build, seed-42 world, one run each with the
machine's load average at 3 to 4.5 on 14 cores; the commands are under ["Build and test"](../README.md#build-and-test), one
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
  load average 0.3); what the drag itself costs is under ["Levels and the order tools"](orders.md#levels-and-the-order-tools). Without skipping the tasks out of every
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
- `many_orders_timing` (64 by 64 blocks dragged at once, 48 levels; 2 January 2027, Ryzen 9 5950X, release, two runs, the first told; the second
  gave up to 15% more, and up to half as much again for the rooms with no order). In ms; a room: mean / worst of 49 places. The regions where the dwarves can walk are given to
  the previews, as the bridge keeps them. `reachable`: 3,400 orders on the ground they stand on; `waiting`: 4,096 in rock with no way in.

  | | 192, 10 dwarves: none | reachable | waiting | 256, 50 dwarves: none | reachable | waiting |
  |---|---|---|---|---|---|---|
  | the drag's preview / its order | | 16 / 20 | 14 / 17 | | 22 / 32 | 23 / 29 |
  | the tick after the order | | 5.9 | 3.8 | | 23 | 8.2 |
  | ticks: mean / worst of 600 | 0.01 / 3.3 | 0.26 / 1.3 | 0.50 / 1.2 | 0.06 / 6.4 | 0.94 / 4.3 | 1.2 / 3.0 |
  | the preview of a room | 2.3 / 2.4 | 2.7 / 7.4 | 3.1 / 3.5 | 3.7 / 3.9 | 3.7 / 4.6 | 4.3 / 4.9 |
  | the same, with stairs | 2.5 / 3.0 | 5.1 / 29 | 3.3 / 4.0 | 4.3 / 14 | 7.9 / 27 | 5.0 / 14 |
  | the cancel of all that is left: preview / cancel | | 0.4 / 0.5 | 0.5 / 0.6 | | 0.3 / 0.3 | 0.5 / 0.6 |

  The rooms were measured again the same day, once what their plans have in common is worked out once (`trials.rs`). Before, with stairs under the
  orders at the surface: 60 / 358 at 192, 67 / 560 at 256. A room is planned whole for each place its stairs could have, up to 37 times for one of 7 by 7, and each
  plan did all the orders of the colony on a copy of the world, then flooded it to tell whether they cut the ground from the open air. That is now asked only
  when the way in comes first to ground that is not under the sky, and told from what the plan itself changes.
  So was the cancel: 15 to 27 at 192 before, each order picked being looked for among all the others to find the ladder it may be part of (`with_ladders`).
- `hover_query_timing_with_orders` (128 by 128 world, the hover check over the blocks around the
  first dwarf): on a block out of reach, the check also runs the trap rule on the world with every
  queued order done, as a drag does, so that a click refuses what would trap once reachable:
  0.14 ms with 50 orders queued, 0.076 ms with none; 0.016 to 0.018 ms on the other blocks.

The Compatibility renderer (`--rendering-method gl_compatibility`) runs but looks washed out until its colours
are tuned.

`godot --path godot` always loads `target/debug` (the editor binary has the `debug` feature
tag; `target/release` is only for release exports). Since 16 Dec 2026 the dev profile builds
`terrier-sim` and `terrier-gd` optimised (see ["World size"](#world-size)). In the unoptimised debug build before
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
with an error. Without it, a normal game starts on 192 by 192 (`GAME_WORLD_SIDE` in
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

The orders' boxes are drawn all at once since 2 Jan 2027 (`order_boxes.gd`, a multimesh), where each was an object drawn twice. At 192 by 192 with 10
dwarves (`--bench-busy` for 7 s, RTX 4070, 1846 x 1040, two runs each in turn): with 1,846 orders 9.5 ms a frame against 10.6, 12.8 against 15.8 at
the 95th percentile, 1,632 draws against 2,748; with 500, no gain that can be told from the noise. What they still cost is mostly their nodes.

What the levels cost at 128 by 128 (`depth_timing`, 30 Dec 2026, release, ticks mean / max in ms):

| levels | 24 | 48 | 64 | 96 | 128 |
|---|---|---|---|---|---|
| a dig order | 2.0 ms | 2.1 | 2.3 | 2.6 | 2.9 |
| tick, 3 dwarves, 10 orders | 0.013 / 2.1 | 0.020 / 2.3 | 0.024 / 2.4 | 0.031 / 2.7 | 0.040 / 3.0 |
| tick, 50 dwarves, 200 orders | 1.3 / 17 | 1.8 / 24 | 2.2 / 30 | 2.9 / 40 | 3.7 / 50 |
| save: size, save / load | 0.9 MB, 3 / 8 ms | 1.8 MB, 5 / 14 | 2.5 MB, 6 / 19 | 3.7 MB, 9 / 28 | 4.9 MB, 12 / 37 |

Cost by size (16 Dec 2026, seed 42, one run each): `world_size_timing`,
`world_size_mesh_timing` and `world_size_map_paint_timing` (commands under ["Build and test"](../README.md#build-and-test)),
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
(`Sim::reaches`, 2.0 ms at 128, 16 unoptimised). A dig order cost about one until 2 Jan 2027; it now uses the regions and the copy of the world the
sim keeps (`check_click`): 4.5 ms before and under 0.3 after at 192, 8 and under 0.3 at 256 (release, the median of some 60 clicks in reach, a game going on between them). Only the
first after a change that drops them floods. On rock nobody reaches, 9 ms before and 5 after at 192, 17 and 9 at 256: the world is flooded with every order done (`later`). A tick seldom needs
one: the regions follow each block changed, and the trap rule seldom goes far (how it tells, and which plans still flood the
world: the hover check under the CPU timings above). The map repaint (the whole level, on each block
change) and the 3D level cut's caps (the whole world) grow the same way. Rendering frames grow
less (the view shows as many cells); xvfb is software rendering, so only those ratios mean
anything.

A normal game starts on 192 by 192 with 10 dwarves since 2 Jan 2027, on 128 by 128 with 3 before. Measured then with 10 dwarves (Windows, RTX 4070,
debug build, one run each; `--bench-busy` at 1280 x 720, `--bench-play` at 1846 x 1040), ms a frame:

| | 128 | 192 | 256 |
|---|---|---|---|
| at work (`--bench-busy`): mean / 95th percentile / worst | 6.5 / 8.6 / 15 | 7.3 / 11 / 17 | 7.4 / 14 / 21 |
| as played (`--bench-play`): median / 99th percentile | 5.0 / 6.5 | 5.0 / 7.2 | 6.0 / 8.8 |
| every chunk's mesh, at the start | 205 | 430 | 765 |

At 256 the frames where a block goes pass the 16.7 ms of 60 fps. With 3 dwarves the median at 128 was 2.9 ms.

A busy colony again, later that day (`--bench-busy --world=192`, same machine and build, two runs each in turn), the whole frame in ms, mean / 95th
percentile, before and after the debris of the digs in Rust (`debris.rs`), one skin for the clothes and the body (`dwarf_rig.gd` `_shared_skin`),
nothing placed again that did not move, the map's orders and items out of sight left out (`view2d.rs` `Near`), and a block dug looked at by its tile
(`tall.rs` `Block`):

| dwarves | before | after |
|---|---|---|
| 10 | 6.7 / 10.3 | 5.8 / 8.2 |
| 30 | 15.2 / 22.2 | 13.6 / 19.8 |
| 50 | 23.1 / 32.2 | 20.6 / 28.4 |

Where the median frame goes with 50 dwarves, 19 ms: 7.5 in the `_process` of all nodes (main's loop 4.6), 3.7 in the bones and what poses them after
the clips (posture, feet, clearance and face 2, the rest their skeletons), 7 in the drawing (the HUD 1.7, the dwarves 1.9, the sun's shadows 0.5).
No part stands out any more: following a dwarf costs 29 us, his clip 17, his gestures 9, and no question to the sim more than 2.2.
gdext's lighter checks (`safeguards-dev-balanced`) change nothing. **A bench that prints a line a frame measures the printing**: 27 ms each when the output goes
to a file, and the same for Godot's own errors.

Recommended before that, with the sim unoptimised and then not (16 Dec 2026), `--world=128`: at its opening zoom the map is 1741 px square, so it fills a
1280 x 720 window and nearly a 1846 x 1160 one; a new game's world takes about 0.12 s (generation and meshes), a dig
order 2 ms and the worst tick about 10 ms (50 dwarves with 200 orders queued; 17 and 60 ms
unoptimised, which set this limit). At 192 orders, block changes and the worst ticks double
(17 ms), at 256 again (31 ms, and a map repaint 38 ms). What grows is the whole-world flood fills
and repaints; bounding those flood fills to where the change is, or repainting only the changed
map cells, are bigger changes.

The haul's path search used to start from new arrays the size of the world for every walk (its
first tick, where every idle dwarf takes a haul, took 151 ms at 256 in release); `Sim` now keeps
them (`walk_paths`), as assignment does within a pass: 11 ms. At 48 nothing changes but the time.
