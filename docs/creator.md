# Character creator

A test scene for modular dwarves. It defines a dwarf's identity: base body, skin colour, hair
style, beard, moustache, eyebrows, hair colour, eye colour and underwear colour. It also previews
equipment (outfit, headwear, top, bottom, footwear, gloves, back, hand item, accessory). Pieces are recoloured from curated palettes, and the dwarf plays every clip.
The game uses its rig, catalogue and pieces (see ["Dwarf looks"](dwarves.md#dwarf-looks)), not its scene.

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
  foot placement on. Face (a base with a face rig, see ["Face rig"](dwarves.md#face-rig-male_v3)): the expression, random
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
layers (`12_*`, see ["Head layers"](#head-layers)), the start preset's face under its hard hat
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
on `Head`; they cover hair regions, see ["Head layers"](#head-layers), so the bun, which has no region map, still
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
