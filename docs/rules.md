# The rules of the world and the dwarves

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
- Orders (`OrderKind`): dig, dig down, ramp up, ramp down, fell (see ["Levels and the order tools"](orders.md#levels-and-the-order-tools)).
  A dig order needs a solid block above the bottom layer, with nothing resting on it (a tree:
  `a tree stands on it: fell the tree first`; a boulder; a ramp: dig the ramp first), next to a cell a dwarf can reach (target at the dwarf's
  floor, foot or head level), or will once digging opens a way: an order no dwarf can reach yet
  is given all the same and waits (`DigError::refuses`, `Sim::waits_for_way_in`; every order
  kind, see the drags in ["Levels and the order tools"](orders.md#levels-and-the-order-tools)). Refusals say why. A ramp digs like a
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
- Dwarves and tasks: a new game has 10 dwarves (`GAME_DWARVES` in `godot/main.gd`; 3 in the sim's own, `START_DWARVES`) on the cells nearest the spawn,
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
  HUD's journal (see ["Layout"](interface.md#layout)) tells discoveries, a full stockpile, and chats,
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
  way; a ladder level stops its whole ladder, `LadderStopped`, see ["Levels and the order tools"](orders.md#levels-and-the-order-tools)). A dig or dig down that opens into the cavern and traps nobody goes on. `Sim::world` is the world as the colony knows it, every unknown block a rock cube:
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
  small faceted grey rock on the floor (one of four shapes, by where it lies: ["Rock models"](models.md#rock-models)), the rations of a cell as a crate as full as they are many (["Log and food models"](models.md#log-and-food-models)),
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
  hauler puts his item down where he stands. When each thing he does can be left, what it keeps and what he puts down
  is said in one place, whatever takes him off it: the table at the top of `crates/sim/src/sim/leave.rs`. Urgent sleep comes first, even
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
  times slower (`SLOW_SWING_TICKS`) and the journal says so. A new game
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
- Berries (`crates/sim/src/sim/berries.rs`), the one food the colony finds for itself, without an order. One bush of the meadow in three bears
  them (`wild::bears`, fixed by the place, so an older save has them too), red in the 3D view. A dwarf with no task, no haul and no need goes to the nearest
  ripe one while there are fewer rations than a new colony has (15 a dwarf, `STORED_DAYS`), 64 cells away at most and never so far that he
  would be very hungry before he is back. Once the food is low (one day left, as the journal says), berries come before orders and hauls, for half of the dwarves at most.
  He picks from the cell beside for 4 s (`PICK_TICKS`), which gives one ration; the bush is bare, in flower, and bears again a day later
  (`BERRIES_GROW_TICKS`). He takes it to the stockpile if it has room, else to the crate with room nearest the colony's start, else starts one there.
  No two go for one bush. A bush with an order, an item or the stockpile on it is left alone, as it does not show. The needs off, nobody picks;
  `Sim::set_berries(false)` is a switch for the tests.
- Saves are JSON (`Sim::save_json` / `Sim::load_json`, `crates/sim/src/sim/save.rs`) with a format number checked on load:
  format 19 (`SAVE_FORMAT`; the true world under `truth`, its blocks one number, material plus 4
  times the shape: 0 a cube, 1 to 4 a ramp's direction, 5 to 8 a ladder block by its wall's
  direction (east, west, south, north), 9 a smooth wall, 10 to 13 one with a torch on that side, 14 a smooth floor, 15 to 19 both, 20 to 23 a flight of stairs' direction, 24 to 31 a quarter of a spiral (its direction, plus 4 the upper one of its level); what the colony knows, `known`, a bitset of
  64-bit words; the dwarves, each with his name, job and free time (`doing`, left out when he has
  none; a haul as `{kind, from, to, carrying, path}`); the task list with priorities; the move in progress is saved with its kind and elapsed
  ticks; a task's kept hits as `progress`, `[block, hits]`, left out when none; free time's setting, random stream, the colony's start and the chats per pair under
  `free`; the bushes picked and when under `bushes`, left out when all bear; the items under `items`, last: the loose ones as `[[cell, kind], count]`, then the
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
