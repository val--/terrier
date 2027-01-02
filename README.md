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

## Where it stands (2 January 2027)

What can be played today:

- **Digging**: blocks one by one or dragged, straight down, ramps, trees to fell, holes to fill, walls and floors worked smooth, with torches on the
  walls. The rock crumbles hit by hit.
- **Rooms and stairs**: a room is drawn, stretched and moved with the mouse, before it is ordered or once it is dug; it is reached by a ladder, a
  flight of stairs or a spiral, and can have more ways out. Anything out of reach waits for its way in.
- **One view to understand it all**: the whole world, the level cut, and the planning view that opens the land over the colony. Signs, outlines and
  hatching say where work is going on and how far it is.
- **Dwarves**: ten to start with (it runs with 50), each with his name, face and clothes. They pick their tasks by priority and distance and can say why,
  haul to the stockpile, keep out of each other's way on the stairs, get hungry and tired, rest and chat. Follow one, dress him, or look through his eyes.
- **Time**: day and night, a light for each hour, mist, clouds, falling leaves and fireflies; pause, 1x, 2x and 4x.
- **Supplies** always in sight: the food in days left, the logs and the stones.
- **Saving** by itself, every minute and on leaving.

What is missing most: food runs out and nothing makes more, stone has little use yet, there is no danger, no goal and no sound.

## Ideas / to come

The [next work](docs/todo.md#next) comes before new rules: fill the gaps in the measurements, mend a hungry miner slow to see food, make orders and
dwarves cheaper, give the game its first sounds, then simplify how dwarves interrupt work for their needs.

The game ideas below are provisional. The longer notes are in [`PISTES.md`](PISTES.md) (in French).

Small, under study:

- [ ] Sounds: pickaxe, footsteps, wind and birds by day, crickets at night
- [ ] Berries to pick on the bushes, a first way to get food
- [ ] A game opens on the dwarves at work, not on an empty meadow

Other ideas under study:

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
  (see ["Dwarf looks"](docs/dwarves.md#dwarf-looks)), and `fonts/DejaVuSansMono.ttf`, the 2D map's
  font (Bitstream Vera licence, in `fonts/LICENSE.txt`).
- `tools/blender/`: the Blender scripts that build the dwarf, tree, rock and log models from Tripo's downloads, and the food crates.

## The details

What the code does and why, by subject. The comments in the code refer to these by file and section. Whoever works on the game, a person or an AI agent,
starts with [`AGENTS.md`](AGENTS.md): the rules of the work, the checks to run and the traps met.

| | |
|---|---|
| [`docs/decisions.md`](docs/decisions.md) | What was settled, tried or refused, and why; what waits for the owner's word |
| [`docs/todo.md`](docs/todo.md) | What is next, the faults known, what was never measured |
| [`docs/rules.md`](docs/rules.md) | What the simulation does: the world, tasks, moves, needs, stockpiles, the save |
| [`docs/interface.md`](docs/interface.md) | Keys and mouse, the 2D map and its signs, the layout of the screen, saving, pause |
| [`docs/orders.md`](docs/orders.md) | Rooms, stairs, ladders, digging, the level cut and the planning view |
| [`docs/dwarves.md`](docs/dwarves.md) | Their clothes, gestures, clips, feet, faces, and how their models are built |
| [`docs/creator.md`](docs/creator.md) | The test scene where a dwarf is dressed, its catalogue and its files |
| [`docs/models.md`](docs/models.md) | The other models, and what is seen and shaken when a block goes |
| [`docs/performance.md`](docs/performance.md) | What was measured, when and how; the size of the world |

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

The game also plays itself and takes pictures to check what is seen: `tools/xvfb-godot` and `tools/golden-shots` on Linux, `tools/win-shots` on Windows
(["Build, run, check"](AGENTS.md#build-run-check)).

## Run

```sh
cargo build
godot --headless --path godot --import   # first time, or after adding a class_name script
godot --path godot                       # play (192 x 192 cells; see "World size")
godot --path godot -- --dwarves=50       # play with 50 dwarves (10 by default)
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
