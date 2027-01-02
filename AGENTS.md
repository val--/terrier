# Working on Terrier

For whoever takes up the work, a person or an AI agent. Everything needed is in this repository. Read this file whole; the rest as the task asks.

Terrier is a colony sim in 3D: dwarves dig a home under a meadow. The simulation is plain Rust, drawn by Godot 4.7 through a Rust extension and
thin GDScript. One owner decides what the game is and plays it; he speaks French, and wants short answers in French. Code, comments,
commits and `docs/` are in English, `DESIGN.md` and `PISTES.md` in French.

## Where to look

| To know | Read |
|---|---|
| What the game is today, how it is built and run | [`README.md`](README.md) |
| What was decided or refused, and why; what waits for the owner's word | [`docs/decisions.md`](docs/decisions.md) |
| What is next, the faults known, what was never measured | [`docs/todo.md`](docs/todo.md) |
| What a part does and why it is so | the file of `docs/` named in the README's table, "The details" |
| The pillars of the game and its first rules (18 December 2026; where it differs, the code and `docs/rules.md` are right) | [`DESIGN.md`](DESIGN.md) |
| Ideas not decided yet | [`PISTES.md`](PISTES.md) |
| What changed lately, and the tone of a commit | `git log` |

The files of `docs/` are long (`orders.md` and `dwarves.md` above all): search them by section or by the name of the code. Comments in the code name the section
that explains them.

| Part | Where |
|---|---|
| The simulation, without Godot | `crates/sim/src` (`sim.rs`, then `sim/`), tests in `crates/sim/tests` |
| The bridge and the views: meshes, shaders of the ground, picking, the dwarves' bones | `crates/gd/src` (`bridge.rs` `TerrierSim`, `view3d.rs` `TerrierView`, `view2d.rs` `TerrierSlice`; `feet.rs`, `posture.rs`, `face.rs`) |
| The game's scripts | `godot/main.gd` holds them together; one file for each thing beside it |
| The scripted checks that take pictures | `godot/debug_shots.gd` (the list, at its top), `godot/shots/` |
| The dwarves' looks | `godot/creator/`, `godot/models/` |

## Rules

**What a player sees never gets worse.** Resolution, the dwarves' looks, the rendering as a whole: no loss the naked eye could see. A change said
to be "the same picture for less work" is shown to be so by pictures taken before and after. What could shimmer, pop or stutter does not show in
still pictures: say it, and the owner judges in play. In doubt, leave it out.

**Everything is understood at a glance.** What the player can do, what is under way, what blocks it: seen on the scene, set with the mouse, simple first.

**A sound and fast base comes first.** The game will grow. Before adding, see whether the place needs tidying. Speed is measured before and
after, never supposed. A slowness found on the way is told, and treated apart.

**The owner decides** of what is added to the game, of its looks, and of what is deleted. Ideas of `PISTES.md` and points of `docs/decisions.md` are not started without his word.

The code:

- `crates/sim` knows nothing of Godot, and plays the same game from the same seed and orders. Chance is drawn from the game's seed only.
- A faster or tidier simulation changes no recorded state in its tests. A bug mended may change some: each is recorded again one by one, saying why. Never all at once, and a test is never weakened.
- A bug mended comes with a test or a scripted check that failed before.
- The save format has a number (`SAVE_FORMAT`, `sim/save.rs`): a change to what is saved raises it and still reads the older ones.
- What runs for every dwarf or every frame goes in Rust; GDScript gets coarse data and says what to do.
- A comment says why, and is true of the code as it ends up. A change that makes a line of `docs/` false mends it.

Git:

- Commit straight on `master`: no branch, no pull request. Commit and push when the owner asks for it.
- One commit for one thing. Code moved without a change is never mixed with a change. Its title is a sentence that says what changes for the player or the developer, its body the reason and the
  figures, in short. End with a `Co-Authored-By:` line naming the model that wrote it.
- The repository is public: no personal path, name or address, no key, no note of a private talk.
- No `git stash`: the owner may have work in the folder.

Never:

- read, print or commit `.env` (keys of paid services), open `.tripo/`, or spend the owner's credits;
- use a paid or online service, or download a file, without asking;
- stop a running Godot you did not start, nor build the library while it runs: it is the owner, playing;
- open a window on the desktop for a check (below), or touch the player's saves (`user://`; on Windows `%APPDATA%/Godot/app_userdata/Terrier`);
- run the scripts of `tools/blender/` without need: they write over the models, some of which were touched up by hand afterwards
  (`godot/models/bases/male_v3/male_v3_Color_*.jpg`, its throat painted by `finish_neck.py`).

## Build, run, check

The commands are in the README: ["Build and test"](README.md#build-and-test), ["Run"](README.md#run). `cargo build` after each change of Rust, before running Godot; `godot --headless --path godot --import`
after a new `class_name`, script or asset (it writes the `.uid` and `.import` files, which are committed).

| What changed | What is run |
|---|---|
| Rust | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` |
| The simulation or what the player can do | that, and every scenario it touches |
| Scripts, shaders, scenes | the scenarios concerned, and the golden pictures before and after |
| Only looks or animations | the scenarios concerned (`dwarf`, `feet`, `looks`, the creator): not the whole set |
| Speed | the bench before and after, in turn, twice or more each ([`docs/performance.md`](docs/performance.md)) |

A scenario plays the game by itself, takes pictures in the folder given, and exits with an error when something is wrong: `--feet-only`, `--stairs-only`…

On Linux, on a virtual display:

```sh
tools/xvfb-godot --path godot --fixed-fps 10 -- --shots="$PWD/out/feet" --feet-only
tools/golden-shots "$PWD/out/before"            # 18 pictures, then the change, cargo build, and:
tools/golden-shots "$PWD/out/after"
tools/compare-shots out/before out/after
```

On Windows, in windows off the screen that take no key, from a copy in `out/trial/`, three at a time:

```sh
python tools/win-shots before golden            # then the change, cargo build, and:
python tools/win-shots after golden feet stairs "--bench-busy --world=128 --dwarves=30"
python tools/compare-shots out/trial/before/shots out/trial/after/shots
```

`compare-shots` counts a picture missing on either side as a fault, so compare runs of the same scenarios. Look at the pictures themselves before saying a change is fine.

`out/` is ignored by git: everything thrown away goes there.

## Traps met

- **Pictures are compared on one machine, from one run to the next.** `g16` and, when other programs are busy, a few more vary by 3 of 255 at most with nothing changed.
- **A speed told from one run means nothing**: the same code gave 13.5 to 18 ms within an hour. Take the two versions in turn, or switch the part measured on and off every 30 frames within one run.
- A scenario never uses the player's save: `saving` needs a `--save=<file>` of its own, which `win-shots` gives.
- `--levels-only` fails alone: it needs the staircase that `carve` digs before it.
- **Files may have CRLF ends** in a Windows checkout: a script that edits them keeps what each has.
- **gdext**: functions called from GDScript have no default arguments; `Basis::orthonormalized` panics on a zero axis; each `bind()` costs, so borrow the world once for many questions (`TerrierView::drawn`).
- **Bones**: reading a bone's pose in the skeleton after setting one makes Godot work out the bones again. Read first, write last. `SkeletonModifier3D`s start each frame again from the clip's pose.
- **GDScript** here treats a variable whose type is guessed from a `Variant` as an error, and takes no lambda of several lines within parentheses.
- **Surfaces cost more than triangles**: each material of a mesh is a draw in every pass, for every dwarf (`godot/creator/joined.gd`).
- **The textures Godot extracts from a `.glb` stay tracked**: their `.import` being tracked, Godot does not extract them again, and a fresh checkout would lack them.
- The first `--import` of a fresh checkout may crash on leaving: run it again.
