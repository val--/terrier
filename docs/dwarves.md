# The dwarves: looks, model and animation

## Dwarf looks

Every dwarf of the game is made of pieces on one modular base, `male_v3` (see ["Dwarf bases"](#dwarf-bases---base)): a
dwarf in his briefs, with hair, beard or moustache and eyebrows, dressed in a one-piece outfit
(from the neck to the feet) and a hat. The pieces and palettes are the character creator's
(`godot/models/catalogue.json`, see ["Catalogue contract"](creator.md#catalogue-contract)), put on by the same `dwarf_rig.gd`.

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

This is the first miner, his clothes fused to him. The game's dwarves are `male_v3` now (see ["Dwarf
looks"](#dwarf-looks)); he stays the reference the clips and `build_dwarf.py` are checked on, and a base of the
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
hovered with the journal's lines. One picking berries bends over his bush, a hand after the other (`gestures.gd` `picks`), then holds them before him
(`props.gd` `berries`); shots 135, `shots/berries.gd`, `--berries-only`. A dwarf hurrying (see ["Rules in this version"](rules.md#rules-in-this-version)) runs: the
`run` clip, at the rate of his shorter step; the 2D map's
lively glide follows the shorter step too. Its shot is a sheet of a hurried walk beside an amble
(`shots/pace.gd`, `57_paces_walk_sheet.png`, `--pace-only`, in no other run). The ladder tool
(see ["Levels and the order tools"](orders.md#levels-and-the-order-tools)) has its own (`shots/ladder.gd`, `58*.png` to `62*.png`,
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

Dwarves never stop on one cell (see ["Rules in this version"](rules.md#rules-in-this-version)), but they walk through each other.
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
  what he carries (see ["Gestures"](#dwarf-looks) above). It still hangs on their bones without skin weights,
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
forearm only when the right-hand joints are misplaced (see ["Dwarf bases"](#dwarf-bases---base) below).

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
the face, see ["Face rig"](#face-rig-male_v3)) and `headwear/helmet_b` (rigid, on `Head`), each with a colour-zone mask.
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
    `walk`). Each has a region map (see ["Head layers"](creator.md#head-layers)): below the brim line `hair_long`, above it
    the crown `hair_top`, the back `hair_back`, the rest `hair_sides` (the brim line is 20 mm
    over hard hat B's brim, 0.866 m, 10 mm for the topknot: where the hat meets the head, so the
    cut edge is out of sight; the fit fails if the helmet's brim moves); hair standing more than
    25 mm off the skull above the brim line is `hair_top` too, and so is all of the topknot's
    hair above it (its shaved sides hug the skull: a hat's shell came down through them).
  - `beard/beard_short`, `beard_braided`, `beard_forked`, `moustache/moustache_handlebar`:
    skinned to follow the face (`Jaw` and the mouth corners, ["Face rig"](#face-rig-male_v3)); the mouth is left open. The three beards' rim and inside are seated on the face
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
  the brow bones and upper lids (["Face rig"](#face-rig-male_v3)), one material `brow` tinted by the hair colour, low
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
