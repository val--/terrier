# Decisions

What was settled, tried or refused, and why, so that it is not proposed again or undone unawares. The rules of the work are in [`AGENTS.md`](../AGENTS.md); what is left to do in [`todo.md`](todo.md).

## The game

| Settled | Why |
|---|---|
| One main 3D view in which one acts; the ASCII map only as the mini-map | Two views at two angles were disturbing, and tools that did not work in the 3D one more so. The full-screen map is gone for the player; the checks still use it. |
| The map keeps its ASCII look | A flat look, lit rooms with edge lines, was chosen on pictures, built, and refused in play: "it was prettier before". Judge a look in play, not on a board. Under 14 pixels a cell, signs are not readable. |
| The screen's style is "forge and dial" (`plate.gd`, `hud_style.gd`, `dial.gd`) | The plain interface looked generic; this is a dwarves' hall with a touch of steam. The dial's legibility is kept under watch. |
| The depth gauge is flat and fixed on the screen | It does not tilt with the camera: a gauge is read, not looked at. |
| Rooms and stairs are laid out with the mouse, the game paused until they are ordered | Simple to understand, set at a glance, changed later in the same way. |
| The ladder is a makeshift way | In the long run dwarves who climb all day are to tire of it: stairs are the real access, so they come first in care. |
| Walls are raw when dug, smooth when worked | The difference shows the work. |
| A new game is 192 by 192 with 10 dwarves (2 January 2027) | 256 had frames of 21 ms when a block goes, past the 16.7 of 60 a second. |
| No hidden caverns unless `--caverns` | Solid ground is drawn as ground; nothing unknown is shown. |
| The morning mist is light | The first was too thick. |
| Hunger and tiredness only slow a dwarf | No death yet; see the pillars in `DESIGN.md`. |
| Berries are picked without an order, by who has nothing else to do; before work only when a day of food is left (2 January 2027) | Simple: the player has nothing to set. The colony keeps what it began with, no more. To be judged in play. |
| A hungry dwarf ends his stroke before he goes to eat | And looks for food at its end: else one at the end of his strength took four times as long to see some, and one very hungry up to 10 seconds. |
| Saves of formats 7 and 8 get 15 rations for each dwarf when read | As a new colony has. |
| A pillar: what is unknown looks like rock | Also in sections and side views: no guessed layer. |
| An order to dig shows as whole blocks, top and sides | A slab on the top read as digging the ceiling alone. Found right in play with Dig in hand (2 January 2027). |
| Looking only (0), the work's yellow stripes also cover the blocks' sides in the open | The whole block goes. The sides within the rock stay plain, to keep that view calm. |
| The room tool opens where the player looks | It went to the middle of all that is dug: he was carried to the other side of the mountain. |
| The broken rock of a block struck is darker than the wall, darker the deeper | Paler, each stroke seemed to stick stones on the block; it has to break and lose pieces. |
| The boots are high and laced, on the miner's clothes | The other three outfits keep the old ones until the owner says. |

## Rendering and speed

- **Before adding more rules (2 January 2027)**, measure where larger colonies slow down, including the time a player waits for an order or preview,
  and make it easier to change one activity without editing the others. Follow the [work in order](todo.md#next).
  Keep changes small enough to check behaviour and measure speed separately.
- **Speed is judged on the owner's desktop, with a comfortable margin (2 January 2027)**: no trial on his Intel laptop for now.

| Tried or settled | Outcome |
|---|---|
| The sun's shadow map at 2048 pixels | **Refused, not to be proposed again.** The shadows boiled when things moved; still pictures did not show it. It stays at 4096. |
| Mailbox vsync and a cap at 60 | Kept: 31 to over 60 frames a second on the owner's laptop. |
| Cheaper settings: shadow filter, antialiasing, 3D scale | Dropped: within 0.06 ms of the defaults on an RTX 4070, and they would show. |
| No noise worked out where the mist is invisible | Dropped: no gain. |
| Fewer corners in raw walls and grass edges | Dropped: 43,000 to 53,000 beside 590,000 of plants that cost 0.14 ms in all. |
| Two materials for trees, one without `discard` | Dropped: no difference beyond the noise. |
| One skin for all a dwarf wears | Dropped: no gain. His clothes as one surface: kept, 0.7 ms for 30 dwarves. |
| Mini-map or far dwarves drawn less often | Left out: it would show. Dwarves nobody sees are not moved at all (`be_seen`). |
| A block in one byte | Dropped: no gain above the noise. |
| A room asked with one Dictionary for its nine arguments (`check_room`) | Left: it would lose the checks of each. |
| The feet, gestures and faces in Rust | Kept: poses the same to 0.0002, 6 ms less for 30 dwarves. |

The figures are in [`performance.md`](performance.md).

## Waiting for the owner

- **The 2D section in the planning view**: to go once he has found the 3D one enough. It stays when the planning is off (P).
- **Light underground at night with the lamps off (F9)**: the ground stays in full daylight while dwarves and things are dark. The mend, tried but not run through the checks, is in
  `TerrierView::figure_fade_at` (`crates/gd/src/view3d.rs`): with `lamplight` off, `lamps` is `[1.0; 3]` instead of `cut_style::figure_light(near)`, and `day` is `day_at(at)` in level mode even then. It changes the dwarves' looks in that state.
- **The concept art** (`assets/concept/`, some 90 MB): leave, compress, or move out. Deleting it does not shrink the history.
- **The clips `carry_stone` and `carry_log`**: built by `build_dwarf.py`, never played. Stop making them at the next rebuild, but keep the bones `Carry_Stone` and `Carry_Log`, which are used.
- **`godot/ui/icons/pole.svg`**: kept for the fireman's pole, if it is made.
- **A font to ship with the game**: it takes Palatino from the system today (`hud_style.gd`), with others to fall back on. A free one has to be downloaded.
