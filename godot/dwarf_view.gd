extends Node3D
## The dwarf in the 3D view: the character creator's modular base (dwarf_rig.gd; built by
## tools/blender/build_dwarf.py, see docs/dwarves.md "Dwarf bases") in his own looks (dwarf_looks.gd), playing
## idle, walk or dig, or the placeholder shapes from Props when the base does not load.
## main.gd turns this node, calls `follow_sim` every frame and forwards the sim's dig hits; the
## sim's activity and current move pick the clip. A soft ring on the ground, in his map colour, marks the dwarf when
## zoomed out; it lies on the slope on a ramp. A dwarf sharing a cell with another, or passing
## through one, is drawn a little aside (TerrierSim.dwarf_offsets), eased, so the two brush past
## instead of merging; the ring and the dig effects follow him there.
##
## Walking plays the walk clip at the rate where its stride matches the move's speed; when he
## hurries (TerrierSim.dwarf_move's `hurry`, a shorter step) he runs, the run clip played likewise.
## Walking up or down a ramp plays the ramp_up or ramp_down clip (leaning in and pushing, or
## weight back and careful), at the rate where its stride matches the move's speed. Every clip
## is made on flat ground; FootPlacement (feet.rs) then puts each foot on the ground under it (the
## slope, or the floor at either end), so no foot sinks into a ramp. A climb (a one-block step without a ramp) plays the
## climb_up or climb_down clip, placed by the sim's progress through the move like the dig clip
## below; the clip is in place and this node carries it along the clip's own root path (from
## the clips file), so hands and feet stay where the clip plants them. On a ladder he goes
## straight up or down with the sim (TerrierSim.dwarf_position) against it, facing it (the sim's
## facing is its wall, TerrierSim.dwarf_facing): drawn LADDER_REACH from his cell's middle towards
## the wall as far as he is on it (dwarf_move's `ladder`: none on its foot's floor and on its top,
## so he steps on and off), eased, his ring shrinking away while he is on it. There he plays the
## ladder clip, a loop of climbing hand over hand (fists on the rails, feet on the rungs), not run
## free but put where his height says (`_place_ladder`), so his feet stay on the rungs and going
## down plays it backwards; where he is less than half on the ladder (stepping on at its foot, off
## at its top) the walk clip takes over, blended.
##
## The dig clip is not free-running: every frame it is placed where the sim's hit timer says, so
## its impact frame lands on each hit (`dwarf_next_hit_in`). Each hit also emits `impact`, which
## dig_feel.gd hooks for its effects; that script drives `body` (squash and stretch) and
## `clip_lag` (hit-stop) from outside.

## A pickaxe hit landed: the sim's `dig_hit` event (target, hit, hits_needed, face, kind, color,
## top_color; see TerrierSim.advance), one per hit, on the frame the view learns of it.
signal impact(hit: Dictionary)
## A foot of his comes down after a step, its toes at `at` (FootPlacement; not while nobody sees him, `be_seen`).
signal landed(at: Vector3)

const DwarfEye := preload("res://dwarf_eye.gd")
const DwarfArms := preload("res://dwarf_arms.gd")
const Clearance := preload("res://clearance.gd")
const Gestures := preload("res://gestures.gd")
const DwarfRig := preload("res://creator/dwarf_rig.gd")
const DwarfLooks := preload("res://dwarf_looks.gd")
const MARKER_SHADER := preload("res://dwarf_marker.gdshader")
const XRay := preload("res://xray.gd")
## He looks this long at the one he greets, in seconds.
const GREET_LOOKS := 1.8
## Under this much sleep (of 1) he looks tired: before the need has him lie down (needs.rs SLEEP_LOW).
const TIRED := 0.2
## How long one of two chatting dwarves speaks, in ticks.
const TURN_TICKS := 45.0
## The game draws him this much of the size his model, clothes and hats are made for (the clips file's `height_m`): with
## his hat on he stands under a ceiling one block up. This node is scaled by it, so what is placed in its own axes is
## in metres of that size, and what is placed in the world is multiplied by it.
const SIZE := 0.75
## Metres from his feet to the top of his head. A block is 1 m.
const HEIGHT := 1.15 * SIZE
const BLEND := 0.2
## From a walk to a stand.
const STOP_BLEND := 0.35
## Into the dig: short, the first swing starts at once. Out of it: the last strike settles.
const DIG_BLEND_IN := 0.2
const DIG_BLEND_OUT := 0.3
## His arms are short of a block's side from the middle of his cell: he strikes from this much nearer it (metres), gone
## there and back at this rate (a second).
const DIG_NEARER := 0.5 * (1.0 - SIZE)
const DIG_NEARER_EASE := 9.0
const MARKER_SIZE := 0.9
## How dark the ground is under a boot that is down, and the heights of its toes (metres over the ring) between which
## that goes as it is lifted.
const SOLE_DARK := 0.62
const SOLE_DOWN := 0.05 * SIZE
const SOLE_UP := 0.22 * SIZE
const RAMPS := ["ramp_up", "ramp_down"]
## The gaits build_dwarf.py makes, in place, each with its ground speed in the clips file.
const GAITS := ["run", "ramp_up", "ramp_down"]
## The activities that walk. He goes from one gait to another in step (all begin as the left foot lands), and sets
## off with that foot under him, the other passing.
const STRIDES := ["walking", "hurrying", "ramp_up", "ramp_down"]
## His steps on a ramp, of its clips' (FootPlacement.stride).
const RAMP_STRIDE := 0.6 / SIZE
const SET_OFF := 0.18  # of the loop
## One level up or down a ladder: the ladder clip (`_place_ladder`), and the feet are not placed
## (no floor under them in the shaft).
const LADDERS := ["ladder_up", "ladder_down"]
## On a ladder, how far his feet are drawn from his cell's middle towards the ladder's wall, in
## blocks: as far from the ladder's front (LADDER_FRONT out of the middle) as the ladder clip is
## built for (the clips file's `front_m`, asserted), his belly at the rungs.
const LADDER_REACH := 0.23
## How far the ladder's front stands out of its column's middle, in blocks (mesher/props.rs: 0.5 less
## LADDER_DEPTH).
const LADDER_FRONT := 0.4175
## How far onto a ladder (of LADDER_REACH) the ring is gone: it would lie on the floor far under
## him.
const RING_OFF := 0.3
## How fast the drawn offset towards a ladder follows dwarf_move's `ladder`, per second: a
## smoothing (that offset is already continuous along a climb); it takes up a climb started from
## a ladder cell he walked into from the side.
const LADDER_EASE := 16.0
## By the ladder's side (TerrierSim.dwarf_move's `mouth`), he stands this far from the middle of its hole at its edge,
## where he turned his back to it; from there he is on the ladder after MOUTH_IN of a level down (metres, levels).
const MOUTH_EDGE := 0.64
const MOUTH_IN := 0.45
## How fast foot placement fades out into a climb and back in after it, per second.
const FEET_FADE := 8.0
## How fast the drawn offset aside follows the sim's (TerrierSim.dwarf_offsets), per second: the
## offset eases in and out with the distance between the dwarves, this smooths a turn.
const SIDE_EASE := 14.0
## How far under the low blocks' tops the pickaxe stops being drawn (`_keep_under_cut`): what it rises in a
## frame.
const CUT_ROOM := 0.2
## How fast he darkens or lightens, per second (`_darken`).
const FADE_EASE := 8.0
## How much each weighs on him (Gestures.load).
const LOADS := {"stone": 1.0, "log": 0.8, "ration": 0.35}
## Eating (TerrierSim.dwarf_need), he sits down on the floor (`eat`), and once down has a loaf in his hands,
## LOAF_SIZE of one as it is carried. To sleep he sits down, lays his hat on the floor and rolls onto his
## side, the body turned a quarter about his facing and raised so his shoulder rests on the floor, while he
## curls up (`sleep`); a "z" floats over him. He gets up the same way, in time to stand when the need is
## over (`_rest`). Seconds to sit down, or up, and to roll over; each starts and ends slowly.
const SIT := 1.1
const ROLL := 1.2
## Woken or called away before that, he is up this much faster.
const HURRIED := 3.0
## Getting up, his back is straight this far from standing.
const RISEN := 0.2
## How high his hips are over his feet's floor in `eat` and in `sleep`, before he is laid on his side, in metres.
const HIPS := Vector2(0.19, 0.415)
## Standing by a loose stone, a wild one or a stump, he puts a foot on it (`_use_stone`): where it is from him then, to the side of that
## foot and ahead, and how high a dug one's top is, under his sole; he goes at most STONE_FAR for that, at STONE_PACE (metres,
## a second), once he has stood facing one way for STONE_AFTER seconds.
const STONE_SPOT := [Vector2(0.28, 0.105) * SIZE, Vector2(-0.125, 0.105) * SIZE]  # for his left foot, his right: he does not stand in his middle
const STONE_TOP := 0.16
const STONE_HIGH := 0.19  # the highest his foot goes on
## His body turns away from what he faces by this much (degrees) then, so that his knee and foot point there, his
## head turned back to it; at this rate (a second).
const STONE_TURN := 40.0
const STONE_TURNS := 5.0
## The leg he puts up is the one that opens his body to the camera: from the other side one saw his back and his seat,
## and the leg went off behind them. He changes when the camera is this far past him on the other side (its sine).
const STONE_SEEN := 0.25
const STONE_FAR := 0.5
const STONE_CLEAR := 0.27  # and no other loose stone this near him there
const STONE_PACE := 0.45
## Standing on a height with a view (`TerrierSim.dwarf_lookout`), he turns to it, goes this much nearer the edge (metres) and looks out.
const LOOKOUT_AFTER := 0.3
const LOOKOUT_STEP := 0.2
## Standing longer (LEAN_AFTER) by a wall or a tree (`TerrierView.backrest`), he turns his back on it, steps to it and leans on it:
## how far his back is behind him then (metres, of a model at scale 1), and how far at most what he faces in a chat is from
## straight ahead of it (degrees): he looks at the other over his shoulder, turned LEAN_TOWARDS to him.
const LEAN_AFTER := 1.2
const LEAN_BACK := 0.29
const LEAN_SIDE := 95.0
const LEAN_TOWARDS := 18.0
## He leans back once turned within this of it (radians).
const LEAN_TURNED := 0.6
const STONE_AFTER := 0.4
## Standing this long where a pile or a bush is (`piles`, TerrierView.bush_at), he steps out of it: to one side of his cell, or its
## corner when things lie all round, so far from its middle; no other dwarf stands ASIDE_CLEAR from him there. One who comes
## nearer than ASIDE_NEAR sends him to another place, or back; he looks for one this often (seconds).
const ASIDE_AFTER := 0.25
## To pick berries he goes this far towards the bush, whose middle is a block away.
const PICK_STEP := 0.42
const ASIDE := 0.47
const ASIDE_CORNER := 0.45
const ASIDE_CLEAR := 0.56
const ASIDE_NEAR := 0.54
const ASIDE_AGAIN := 0.5
## To sit or lie he goes this much farther, and has had his need this long: what he puts down first is in `piles` then.
const REST_AFTER := 0.1
const REST_ASIDE := 1.17
## The room he needs about him where he stands then, from his middle, in metres.
const ROOM := 0.22
## His hat leaves his head as he sits, this far down, and is on the floor this far into the roll.
const HAT_OFF := [0.75, 1.35]
## Where his right hand holds it on the way: the right of its brim, in the hat's own axes.
const HAT_HOLD := Vector3(-0.24, 0.21, 0.05)
const LOAF_SIZE := 0.75
const LIE_LIFT := 0.18
const LIE_SHIFT := 0.5  # from his feet to his middle: he lies over his own cell
## Where his hat stands while he sleeps: on the floor behind his back, or the next of these places where it is on no
## crate, stone, wall or edge.
const HAT_AT := [Vector3(-0.34, 0.0, -0.36), Vector3(-0.1, 0.0, -0.38), Vector3(-0.56, 0.0, -0.34), Vector3(0.14, 0.0, -0.38),
	Vector3(-0.72, 0.0, -0.2), Vector3(-0.76, 0.0, 0.06)]
## From its middle to its brim's edge, a crate's half sides (build_goods.py `CRATE`) and how far a stone reaches.
const HAT_WIDE := 0.2 * SIZE
const CRATE_HALF := Vector2(0.31, 0.23)
const STONE_WIDE := 0.12
## The hat with a lamp, and how long the lamp takes to light or go out, in seconds.
const LAMP_HAT := "helmet_b"
const LAMP_EASE := 0.3
## He puts his hand to it first (gestures.gd `light_up`), but not when he put it out less than that many seconds ago, by a torch he goes past.
const LAMP_WAIT := 0.2
const LAMP_AGAIN := 12.0
## Where the lamp shines from, how far before the hat's middle and over it; its own glow, on its glass, and how wide, in
## metres (`_place_glow`).
const LAMP_FRONT := Vector2(0.17, 0.02) * SIZE
const GLOW_AT := Vector2(0.21, -0.005) * SIZE
const GLOW_SIZE := 0.42
const GLOW_NEARER := 0.3 * SIZE
const GLOW_HIDES := -0.45  # the cosine from where the lamp points to the view
## His pickaxe in his shadow: its handle and its head, in its own axes (build_dwarf.py `build_pickaxe`), and how
## thick; a stone or a ration he carries.
const PICKAXE_BARS := [[Vector3(0, 0, 0.06), Vector3(0, 0, -0.27), 0.022 * SIZE], [Vector3(-0.1, 0, -0.255), Vector3(0.16, 0, -0.245), 0.03 * SIZE]]
const SHADOW_LOAD := 0.12 * SIZE
## He goes on tiptoe, his eyes on who sleeps, this near him (metres), in steps this much shorter; the sleeper stirs when one comes this near,
## not again for so long (seconds), and grumbles.
const SNEAKS_BY := 1.7
const SNEAK_STRIDE := 0.7
const STIRS_BY := 1.05
const STIRS_AGAIN := 7.0
const GRUMBLE := "hmf"
## He rolls that far and back as he does (degrees), twice.
const STIRS_ROLL := 16.0
const SLEEP_Z_AT := Vector3(0.0, 0.75, 0.0)
## What he looks at with nothing to do (`_notices`): how far off he notices it (metres), how much it draws him, and how
## long he looks (seconds, at least and at most).
const WATCH := {"chat": [6.0, 3.0, 4.0, 8.0], "work": [8.0, 3.0, 3.0, 6.0], "walk": [5.0, 0.7, 2.5, 5.0]}
## How high he looks at another (metres), how far ahead of him that one must be (the cosine: his head turns no further),
## how long he looks once it is over, and then looks at nothing (seconds).
const WATCH_AT := 0.85 * SIZE
const WATCH_AHEAD := 0.2
const WATCH_AFTER := 0.8
const WATCH_PAUSE := [1.5, 4.0]
## The same as he walks, only glances: how long (at least and at most), the pause after, how far ahead of him it must be
## when he turns to it, and when he lets go of it as he goes by (the cosines).
const GLANCE := [1.0, 2.0]
const GLANCE_PAUSE := [4.0, 9.0]
const GLANCE_AHEAD := 0.6
const GLANCE_LOSES := 0.4

## The TerrierSim, set by main.gd before this node enters the tree.
var sim: TerrierSim
## The terrain, for the heights it is drawn at (a low level's slopes, TerrierView.drawn_height); set as `sim`.
var world: TerrierView
## His feet's height in the world, whatever height he is drawn at (`follow_sim`).
var real_y := 0.0
## The depth fade of the ground he is on (TerrierView.figure_fade_at), over his meshes and what he carries
## (main.gd), never his ring, which keeps him easy to find; null without a fade.
var overlay: StandardMaterial3D = null
## Which sim dwarf this shows.
var index := 0
## His looks (dwarf_looks.gd), set as `sim`, changed by `dress`.
var look := {}
## His own colour (the map's, TerrierSlice.dwarf_color), set by main.gd before this node enters the
## tree: his see-through silhouette's (xray.gd).
var tint := Color.WHITE
## Pivot at the feet holding the model (or placeholder), not the ground ring: dig_feel.gd scales
## it for squash and stretch.
var body: Node3D
## Seconds the dig clip is held behind the sim's hit timer: hit-stop. Visual only.
var clip_lag := 0.0

## The stone or ration, and the log, he carries when they are visible (main.gd).
var load_node: MeshInstance3D
var log_node: MeshInstance3D
var _lamp := 0.0
## A torch lights where he is (TerrierView.torch_lit): his lamp is out.
var torch_lit := false
var _glow: Sprite3D
var _wait := 0.0  # seconds before it lights
var _unlit := INF  # seconds it has been out
## Where his hat's lamp points, when lit.
var lamp_way := Vector3.BACK
## His model and clothes; null for the placeholder.
var _rig: DwarfRig
var _player: AnimationPlayer
## His gestures (gestures.gd), and seconds to the next look at his needs.
var _gestures: Gestures
var _clear: Clearance
## He goes up a stair with what he carries on his shoulder: before him it was in the treads. Kept there this long after (seconds), over a landing.
const SHOULDER_KEEPS := 0.8
var _up_stairs := 0.0
var _needs_in := 0.0
var _tired := false
var _pickaxe: Node3D
var _activity := ""
## The walk clip's ground speed in metres per clip second.
var _walk_speed := 1.0
## Each of GAITS -> the clip's ground speed in metres per clip second.
var _gait_speed := {}
## Per-foot ground placement on the model's skeleton (null for the placeholder).
var _feet: FootPlacement
## Per carried kind (TerrierSim.dwarf_carrying) the node the item hangs on, where gestures.gd holds it.
var _holds := {}
## Engine.get_process_frames() of the last `follow_sim`.
var _followed_frame := -2
## `be_seen`.
var _unseen := false
var _unseen_for := 0.0  # game seconds
var _catching_up := false
## Longer than any blend from one clip to the next, in seconds.
const CATCHES_UP := 2.0
var _dig_length := 0.0
var _dig_impact := 0.0
var _dig_rate := 1.0
var _pickaxe_hide_in := -1.0
## The shown sim move (TerrierSim.dwarf_move), refreshed by `follow_sim`.
var _move := {"kind": "", "progress": 0.0, "seconds": 0.0, "hurry": false}
## "climb_up" / "climb_down" -> {length, fps, root: [[along, up], ...] per clip frame, in blocks}.
var _climbs := {}
## The ladder clip's facts from the clips file: {length, loop_rise_m, front_m, ...}.
var _ladder_clip := {}
var _marker: MeshInstance3D
var _soles_dark := Vector2.INF  # as told to it last
## The offset aside drawn now, in blocks (see `follow_sim`).
var _side := Vector3.ZERO
var _side_speed := Vector3.ZERO
var _turning := 0.0  # radians a second (turn_to)
## The offset towards a ladder drawn now, in blocks (see `follow_sim`).
var _ladder := Vector3.ZERO
## How far nearer what he strikes he is drawn now (DIG_NEARER).
var _nearer := Vector3.ZERO
## His meshes, and the see-through `quiet` set on them (xray.gdshader): as far as he is on a
## ladder (`_ladder` of LADDER_REACH), so the shaft's rim, the ladder and the cut's floor, which
## hide bits of him all the way, show him as a faint flat fill, not the hatching.
var _meshes: Array[MeshInstance3D] = []
## His arms alone (dwarf_arms.gd), for his own eyes; made when they first look out of him.
var _arms: Array[MeshInstance3D] = []
var _quiet := 0.0
## The height of his feet as last given to the see-through pass (`_give_feet`).
var _feet_y := NAN
## What he carries (main.gd), seen through terrain by his feet too.
var carried: Array[MeshInstance3D] = []
var _fade_material := fade_overlay()
var _fade := Color.WHITE
## The cut he was last drawn in ([level mode, level]): in another, his fade changes at once.
var _fade_cut := []
## How far down he is: 0 standing, 1 sat on the floor, 2 lying on his side (`_rest`).
var _down := 0.0
## The clips' time while he sits, rolls or gets up: seconds into it and how long it lasts, 0 at no such time.
var _eased := Vector2.ZERO
var _breath := 1.0  # his idle clip's rate
var _watched := -1  # the dwarf he looks at, -1 none, what for (`_doing`), and the seconds till he looks for another
var _watches := ""
var _glances := false  # he looked, or not, as one who walks
var _watch_left := 0.0
var _greets := -1  # the dwarf he greets, for these seconds more
var _greets_left := 0.0
var _bush := Vector3i.ZERO  # the one he picks, from his cell
var _loaf: Node3D  # in his hands while he eats
var _z: Label3D
var _stirred := INF  # seconds since he stirred in his sleep
## His hat on the floor while he sleeps; null when it is on his head.
var _hat: Node3D
## The stones that lie about, by cell: where each is drawn (ground_items.gd `_refresh_items`).
var stones := {}
## The logs round the stockpile, by cell: each one's two ends (ground_items.gd `_refresh_items`).
var rails := {}
## The crates, by cell: where each is drawn.
var crates := {}
## The cells whose middle a pile takes (ground_items.gd `_refresh_items`).
var piles := {}
## All the dwarves' views, this one too.
var crowd := []
## Those of them who sleep.
var sleepers := []
var _in_pile := 0.0  # how long he has stood in one
var _aside := Vector3.INF  # how far off his cell's middle he stands for it; INF: he does not
var _bed := Vector3.ZERO  # the same, where he sits down or lies
var _needed := 0.0  # how long he has had his need
var _stone := Vector3.INF  # the one he has a foot on, or goes to put it on
var _step := Vector3.ZERO  # how far off his cell's middle he is for it, and is to be
var _step_to := Vector3.ZERO
var _against := Vector3i.ZERO  # the way to what his back is on, or goes to; zero for nothing
var _view := Vector3.ZERO  # the way he looks out from a height; zero for none
var _faced := 0.0  # `rotation.y` last frame
var _turn := 0.0  # his body from the way he faces, for it (radians)
var _facing := 0.0  # the way he has faced for `_still` seconds
var _still := 0.0
var _hat_down := Transform3D.IDENTITY  # where it ends there


func _ready() -> void:
	name = "Dwarf"
	scale = Vector3.ONE * SIZE
	_add_marker()
	body = Node3D.new()
	body.name = "Body"
	add_child(body)
	var base := DwarfLooks.base()
	_rig = DwarfRig.new()
	_rig.in_game = true
	body.add_child(_rig)
	if not base.is_empty() and _rig.build(base):
		_add_model()
	else:
		body.remove_child(_rig)
		_rig.queue_free()
		_rig = null
		var placeholder := Props.dwarf()
		body.add_child(placeholder)
		_pickaxe = placeholder.get_node("Pickaxe")
	dress(look)
	_marker.set_instance_shader_parameter("own_tint", tint)
	_z = Label3D.new()
	_z.text = "z"
	_z.font_size = 48
	_z.pixel_size = 0.006
	_z.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_z.modulate = Color("dfe8ff")
	_z.outline_size = 8
	_z.position = SLEEP_Z_AT
	_z.visible = false
	add_child(_z)
	_glow = Sprite3D.new()
	_glow.texture = _glow_texture()
	_glow.pixel_size = GLOW_SIZE / _glow.texture.get_width()
	_glow.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_glow.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_glow.top_level = true
	_glow.visible = false
	add_child(_glow)
	set_activity("idle")


static var _shared_glow: GradientTexture2D


## A lit lamp: near white, a faint warmth round it, nothing at its edge. A stronger one was a fog over his eyes, right under it.
static func _glow_texture() -> GradientTexture2D:
	if _shared_glow == null:
		var g := Gradient.new()
		g.offsets = PackedFloat32Array([0.0, 0.15, 0.25, 0.5, 1.0])
		g.colors = PackedColorArray([Color(1.0, 0.98, 0.88, 1.0), Color(1.0, 0.93, 0.68, 0.95), Color(1.0, 0.82, 0.46, 0.3), Color(1.0, 0.74, 0.34, 0.09), Color(1.0, 0.68, 0.25, 0.0)])
		_shared_glow = GradientTexture2D.new()
		_shared_glow.gradient = g
		_shared_glow.width = 64
		_shared_glow.height = 64
		_shared_glow.fill = GradientTexture2D.FILL_RADIAL
		_shared_glow.fill_from = Vector2(0.5, 0.5)
		_shared_glow.fill_to = Vector2(1.0, 0.5)
	return _shared_glow


## How dark the sky is when he lights it out of doors (TerrierView.night): not all at once.
func dusk() -> float:
	return 0.05 + 0.5 * fposmod(index * 0.618, 1.0)


## His hat's lamp, lit while he wears one and is awake, on or off within LAMP_EASE: where it is and how
## strong (`w`, 0 to 1). `on`: it may shine where he is.
func lamp(on: bool, delta: float) -> Vector4:
	var lit := on and _hat == null and _rig != null and _rig.worn("headwear") == LAMP_HAT
	if lit and _unlit > 0.0:  # only now
		_wait = LAMP_WAIT if _lamp == 0.0 else 0.0
		if _gestures != null and _unlit > LAMP_AGAIN:
			_gestures.light_up()
	_unlit = 0.0 if lit else _unlit + delta
	var waits := minf(_wait, delta) if lit else 0.0
	_wait -= waits
	_lamp = move_toward(_lamp, 1.0 if lit else 0.0, (delta - waits) / LAMP_EASE)
	_glow.visible = _lamp > 0.0
	if _lamp == 0.0:
		return Vector4.ZERO
	var at: Variant = _rig.piece_at("headwear")
	var turn: Variant = _rig.piece_turn("headwear")
	var ahead := body.global_basis.z.normalized()
	var up := Vector3.UP
	if turn != null:  # it turns with his head
		ahead = turn * ahead
		up = turn * up
	lamp_way = ahead
	var middle: Vector3 = at if at != null else position + Vector3.UP
	var from := middle + ahead * LAMP_FRONT.x + up * LAMP_FRONT.y
	_place_glow(middle + ahead * GLOW_AT.x + up * GLOW_AT.y, ahead)
	return Vector4(from.x, from.y, from.z, _lamp)


## The glow, a flat disc that faces the view, on the lamp at `from`, which points `ahead`. Where it was, the hat's round
## front stood through it, in patches: it is drawn as far before the lamp as the hat reaches, unless he looks away,
## when the hat hides it; it is dim as it goes from one to the other.
func _place_glow(from: Vector3, ahead: Vector3) -> void:
	var camera := get_viewport().get_camera_3d()
	var near := Vector3.ZERO
	var seen := 1.0
	if camera != null:
		var to := camera.global_basis.z if camera.projection == Camera3D.PROJECTION_ORTHOGONAL else (camera.global_position - from).normalized()
		var facing := ahead.dot(to) - GLOW_HIDES
		near = to * GLOW_NEARER if facing > 0.0 else Vector3.ZERO
		seen = smoothstep(0.0, 0.25, absf(facing))
	_glow.global_position = from + near
	_glow.modulate.a = _lamp * seen


## Where his waist, head, hands and feet are, in the world, as drawn, then the ends of two bars of what he
## holds, `w` their half thickness (0: none): his shadow by the torches (TerrierView.set_figures).
func figure() -> PackedVector4Array:
	var out := PackedVector4Array()
	if _gestures == null or _gestures.figure.is_empty():
		return out
	var held := PackedVector4Array()
	if _pickaxe.visible:
		for bar in PICKAXE_BARS:
			held += _bar(_pickaxe, bar[0], bar[1], bar[2])
	elif load_node != null and load_node.visible:
		var middle := load_node.get_aabb().get_center()
		held += _bar(load_node, middle, middle, SHADOW_LOAD)
	elif log_node != null and log_node.visible:
		var box := log_node.get_aabb()
		var half := Vector3(0.0, box.size.y / 2.0, 0.0)
		held += _bar(log_node, box.get_center() - half, box.get_center() + half, box.size.x / 2.0)
	held.resize(4)
	for at in _gestures.get_skeleton().global_transform * _gestures.figure:
		out.append(Vector4(at.x, at.y, at.z, 0.0))
	return out + held


## `node`'s points `from` and `to` in the world, `thick` round (figure).
static func _bar(node: Node3D, from: Vector3, to: Vector3, thick: float) -> PackedVector4Array:
	var a := node.global_transform * from
	var b := node.global_transform * to
	return PackedVector4Array([Vector4(a.x, a.y, a.z, thick), Vector4(b.x, b.y, b.z, thick)])


## His lamp shines in full.
func lamp_lit() -> bool:
	return _lamp > 0.9


## Dazzled by another's lamp: a hand before his eyes (gestures.gd `dazzle`).
func dazzle() -> void:
	if _gestures != null:
		_gestures.dazzle()


## Puts `new_look` on him: his clothes and colours, and what the game draws over them (his
## silhouette seen through the terrain, xray.gd, in his colour; the depth fade).
func dress(new_look: Dictionary) -> void:
	look = new_look
	if _hat != null:  # follow_sim lays the new one down
		_hat.free()
		_hat = null
	if _rig != null and not look.is_empty():
		DwarfLooks.dress(_rig, look)
		_gestures.bushy = DwarfLooks.bushy(look)
	_gather_meshes()


## Lays his hat down beside him, or puts it back on his head.
func doff(off: bool) -> void:
	if _rig == null or off == (_hat != null) or off and _rig.worn("headwear") == "":
		return
	if off:
		_hat = _rig.laid_down("headwear")
		if _hat == null:
			return
		_hat_down = Transform3D(Basis.from_scale(_rig.scale), _hat_place()) * _hat.transform
		_hat.transform = _hat_down
		add_child(_hat)
	else:
		_hat.free()
		_hat = null
	DwarfLooks.doff(_rig, look, off)
	_gather_meshes()


## His meshes, his hat's on the floor too, with what the game draws over them.
func _gather_meshes() -> void:
	_meshes.clear()
	for arm in _arms:  # cut out again of what he now wears, when wanted
		arm.free()
	_arms.clear()
	var all := body.find_children("*", "MeshInstance3D", true, false)
	if _hat != null:
		all.append_array(_hat.find_children("*", "MeshInstance3D", true, false))
	for mesh: MeshInstance3D in all:
		if mesh in carried:
			continue
		for i in mesh.mesh.get_surface_count():
			var material := mesh.get_active_material(i)
			if material is BaseMaterial3D:
				XRay.apply(material, XRay.dwarf_pass)
			else:
				material.next_pass = XRay.dwarf_pass
		mesh.set_instance_shader_parameter("own_tint", tint)
		mesh.set_instance_shader_parameter("quiet", _quiet)
		mesh.material_overlay = overlay
		_meshes.append(mesh)
	_layers_body = -1  # and who sees them (show_to)
	_feet_y = NAN  # given again to the new ones (_give_feet)


## The clips and hold points of `_rig`'s base.
func _add_model() -> void:
	var clips := _rig.clips
	var model := _rig.model
	var from: String = _rig.base.clips
	_player = _rig.player
	assert(is_equal_approx(clips.drawn_m, HEIGHT),
		"%s was built for a %.2f m dwarf, the view shows %.2f m: rebuild it" % [from, clips.drawn_m, HEIGHT])
	for anim in ["idle", "walk", "dig", "eat", "sleep"]:
		assert(_player.has_animation(anim), "%s has no %s clip" % [_rig.base.model, anim])
		_player.get_animation(anim).loop_mode = Animation.LOOP_LINEAR
	for anim in ["climb_up", "climb_down"]:
		assert(_player.has_animation(anim), "%s has no %s clip: run tools/blender/build_dwarf.py" % [_rig.base.model, anim])
		var climb: Dictionary = clips[anim]
		var end: Array = climb.root[-1]
		var rise := 1.0 if anim == "climb_up" else -1.0
		assert(climb.root.size() == roundi(climb.length * climb.fps) + 1 \
			and Vector2(end[0], end[1]).distance_to(Vector2(1.0, rise)) < 1e-3,
			"%s: %s root path must end one block along and %+d up" % [from, anim, rise])
		_player.get_animation(anim).loop_mode = Animation.LOOP_NONE
		_climbs[anim] = climb
	for anim in GAITS:
		assert(_player.has_animation(anim) and clips.has(anim),
			"%s has no %s clip: run tools/blender/build_dwarf.py" % [_rig.base.model, anim])
		_player.get_animation(anim).loop_mode = Animation.LOOP_LINEAR
		_gait_speed[anim] = clips[anim].ground_speed_heights_per_second * HEIGHT
	assert(_player.has_animation("ladder") and clips.has("ladder"),
		"%s has no ladder clip: run tools/blender/build_dwarf.py" % _rig.base.model)
	_player.get_animation("ladder").loop_mode = Animation.LOOP_LINEAR
	_ladder_clip = clips.ladder
	assert(is_equal_approx(LADDER_REACH + _ladder_clip.front_m, LADDER_FRONT),
		"%s: the ladder clip is built %.3f from the ladder's front, the view draws him %.3f" % [
			from, _ladder_clip.front_m, LADDER_FRONT - LADDER_REACH])
	# The rig's player is advanced by hand (in _process), so the dig clip can be put on the sim's
	# hit timer first.
	var skeleton := _rig.skeleton
	_pickaxe = model.find_child("Pickaxe", true, false)  # on the R_Tool bone, from the GLB
	assert(_pickaxe != null, "%s has no Pickaxe" % _rig.base.model)
	_pickaxe.visible = false
	for kind in Gestures.ITEM_BONES:
		_holds[kind] = hold_on(_rig, Gestures.ITEM_BONES[kind])
	_loaf = hold_on(_rig, "Eat_Loaf")
	_loaf.scale *= LOAF_SIZE
	_loaf.visible = false
	_holds["loaf"] = _loaf
	_breath = 0.85 + 0.3 * fposmod(index * 0.618, 1.0)
	_gestures = Gestures.new(index)
	_gestures.face = _rig.face
	skeleton.add_child(_gestures)
	skeleton.move_child(_gestures, _rig.feet.get_index())  # before foot placement
	_feet = _rig.feet
	_feet.landed.connect(landed.emit)
	_clear = Clearance.new(sim, _gestures)
	skeleton.add_child(_clear)
	skeleton.move_child(_clear, _feet.get_index() + 1)  # once his feet have put him where he is
	_feet.world = world

	# The walk clip is in place: played at the rate where its planted foot moves back exactly as
	# fast as the sim moves the dwarf forward (`_walk_rate`).
	_walk_speed = clips.walk.ground_speed_heights_per_second * HEIGHT
	_dig_length = clips.dig.length
	_dig_impact = clips.dig.impact
	# One loop per hit. The build script makes them equal; if the sim's interval changes, the clip
	# stretches to match instead of drifting.
	_dig_rate = _dig_length / TerrierSim.dig_hit_interval()
	if not is_equal_approx(_dig_rate, 1.0):
		push_warning("dig clip lasts %.3f s but hits come every %.3f s: playing it at %.2fx" % [
			_dig_length, TerrierSim.dig_hit_interval(), _dig_rate])


## A node on `bone` of `rig`, where he holds an item. The bone has the skeleton's axes then: undo the
## model's turn and scale, so the item hangs on it as on this node (+Z his facing, metres).
static func hold_on(rig: DwarfRig, bone: String) -> Node3D:
	assert(rig.skeleton.find_bone(bone) >= 0, "%s has no %s bone: run tools/blender/build_dwarf.py" % [rig.base.model, bone])
	var attach := BoneAttachment3D.new()
	attach.bone_name = bone
	rig.skeleton.add_child(attach)
	var hold := Node3D.new()
	hold.transform = rig.model.transform.affine_inverse()
	hold.transform.origin = Vector3.ZERO
	attach.add_child(hold)
	return hold


## A soft disc with a ring in his colour (`tint`) under the feet: cheap (one quad, unshaded, no shadow, no depth
## write) and lifted off the ground so it never fights with it.
func _add_marker() -> void:
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE * MARKER_SIZE
	quad.orientation = PlaneMesh.FACE_Y
	var m := ShaderMaterial.new()
	m.shader = MARKER_SHADER
	m.next_pass = XRay.ring_pass  # its ring seen through the terrain (xray.gd)
	quad.material = m
	var marker := MeshInstance3D.new()
	marker.name = "Marker"
	marker.mesh = quad
	marker.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	marker.top_level = true  # placed on the ground in world space by `_place_marker`
	add_child(marker)
	_marker = marker


## A material_overlay darkening what is drawn under it by its colour.
static func fade_overlay() -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.blend_mode = BaseMaterial3D.BLEND_MODE_MUL
	m.disable_receive_shadows = true
	return m


## Has `overlay` (fade_overlay) darken by `factor` (linear). The Mobile renderer halves what a material
## gives before it blends it (its colours are stored halved, to hold up to twice white): given twice,
## or all it darkened came out half as bright as the ground there.
static func set_fade(overlay_material: StandardMaterial3D, factor: Color) -> void:
	var stored := 0.5 if RenderingServer.get_current_rendering_method() == "mobile" else 1.0
	overlay_material.albedo_color = Color(factor / stored, 1.0).linear_to_srgb()


## The layers of what he wears and of what he holds (show_to), and those set last.
var _layers := 1
var _layers_held := 1
var _layers_body := -1
var _layers_were := -1


## Swung over his head under a block drawn low (TerrierView.set_low_walls), the pickaxe would stick out of
## its top: it is not drawn that long. (Its layers, as `visible` says whether he holds it.)
func _keep_under_cut() -> void:
	var drawn := true
	if world.low_walls() and world.is_under_cut(Vector3(position.x, real_y + 0.01, position.z)):
		var top: float = (_pickaxe.global_transform * (_pickaxe as MeshInstance3D).get_aabb()).end.y
		drawn = top < world.cut_height() - CUT_ROOM
	(_pickaxe as MeshInstance3D).layers = (_layers if drawn else 0) | (_layers_held & DwarfEye.SEEN)


## Who sees him: the main view (`by_player`), and the eyes of another (`by_dwarf`), or his own (`himself`: only what he holds, not his nose).
func show_to(by_player: bool, by_dwarf: bool, himself: bool) -> void:
	visible = by_player or by_dwarf
	_layers = 1 if by_player else 0
	_layers_held = _layers | (DwarfEye.SEEN if by_dwarf else 0)
	var layers := _layers if himself else _layers_held
	if himself and by_dwarf and _arms.is_empty() and _rig != null:
		_arms = DwarfArms.of(_meshes)
		for arm in _arms:
			arm.layers = DwarfEye.SEEN
			arm.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			arm.material_overlay = overlay
	for arm in _arms:
		arm.visible = himself and by_dwarf
	if layers == _layers_body and _layers_held == _layers_were:
		return
	_layers_body = layers
	_layers_were = _layers_held
	for mesh in _meshes:
		mesh.layers = layers
	for held: Node3D in carried + [_pickaxe]:
		if held is VisualInstance3D:  # not the placeholder's pickaxe, of several pieces
			held.layers = _layers_held
	for help in [_marker, _z, _glow]:
		help.layers = _layers


## Asleep, and lying down already.
func eyes_shut() -> bool:
	return _activity == "sleeping" and _down > 1.3


## The nearest who sleeps by his way, null for none; who stirs as he comes close.
func _past_a_sleeper(activity: String) -> Node3D:
	if activity not in STRIDES:
		return null
	var best: Node3D = null
	var nearest := SNEAKS_BY
	for other in sleepers:
		if other == self or absf(other.real_y - real_y) > 0.6:
			continue
		var off := Vector2(other.position.x - position.x, other.position.z - position.z).length()
		if off < nearest:
			nearest = off
			best = other
	if best != null and nearest < STIRS_BY:
		best.disturb()
	return best


## One goes by him as he sleeps.
func disturb() -> void:
	if _stirred > STIRS_AGAIN and _down == 2.0 and _gestures != null:
		_stirred = 0.0
		_gestures.stir()


## Something in his arms.
func loaded() -> bool:
	return carried.any(func(held: Node3D) -> bool: return held.is_visible_in_tree())


## Where his head is in the world, as it stands (not as drawn low), and the way he looks.
func eyes() -> Array:
	var low := real_y - position.y
	var head := position + Vector3.UP * (HEIGHT * 0.75 + low)
	if _gestures != null and _gestures.figure.size() > 1:
		head = _gestures.get_skeleton().global_transform * _gestures.figure[1] + Vector3.UP * low
	var ahead := body.global_basis.z.normalized()
	return [head, _rig.bone_turn("Head") * ahead if _rig != null else ahead]


## The see-through pass hides all of him, his pickaxe and his load by where his feet are (xray.gdshader).
func _give_feet() -> void:
	if absf(position.y - _feet_y) < 0.02:
		return
	_feet_y = position.y
	for mesh in _meshes + carried:
		mesh.set_instance_shader_parameter("feet", _feet_y)


## As dark as the ground he is on, eased as he walks from open ground to dug.
func _darken(delta: float) -> void:
	var goal := world.figure_fade_at(Vector3(position.x, real_y, position.z))
	var cut := [world.level_mode(), sim.view_level()]
	var at_once := cut != _fade_cut or goal.is_equal_approx(_fade)
	_fade_cut = cut
	var fade := goal if at_once else _fade.lerp(goal, 1.0 - exp(-FADE_EASE * delta))
	if fade == _fade:
		return
	_fade = fade
	set_fade(_fade_material, fade)
	overlay = null if fade == Color.WHITE else _fade_material
	for mesh in _meshes + _arms:
		mesh.material_overlay = overlay


## How far his arms are up to strike a block over him, 0 to 1 (Gestures).
func strikes_over() -> float:
	return clampf(_gestures.over(), 0.0, 1.0) if _gestures != null else 0.0


## How far aside of where the sim has him he is drawn.
func aside() -> Vector3:
	return _side


## Stops moving his limbs while nobody `sees` him, for a large colony to stay smooth: he goes on with what he does, which is the sim's, and is
## placed all the same. Seen again, he is at once in the pose he would be in (`CATCHES_UP`).
func be_seen(sees: bool) -> void:
	if sees == not _unseen:
		return
	_unseen = not sees
	if _gestures == null:
		return
	for part: SkeletonModifier3D in [_gestures, _feet, _clear, _rig.face]:
		if part != null:
			part.active = sees
	if sees:
		_gestures.settle(_unseen_for)
		_unseen_for = 0.0
		_size_held()
		if _rig.face != null:
			_rig.face.settle()
		_find_rails()
		_feet.forget()
		_catching_up = true


## Places the dwarf where the sim shows it this frame, `side` aside (TerrierSim.dwarf_offsets),
## and picks its clip: call once per frame, `delta` game seconds after the last, before this
## node's own _process.
func follow_sim(side: Vector3, delta: float) -> void:
	_move = sim.dwarf_move(index)
	var kind: String = _move.kind
	var climbing := kind.begins_with("climb")
	_step_aside(side, delta)
	var hold: Vector3 = _move.get("ladder", Vector3.ZERO)
	_ladder = _ladder.lerp(hold * LADDER_REACH, 1.0 - exp(-LADDER_EASE * delta))
	var quiet := clampf(_ladder.length() / LADDER_REACH, 0.0, 1.0)
	quiet = 0.0 if quiet < 0.01 else quiet  # off a ladder: today's silhouette, exactly
	if quiet != _quiet:
		_quiet = quiet
		for mesh in _meshes:
			mesh.set_instance_shader_parameter("quiet", quiet)
	var at: Vector3
	if climbing:
		var r := _climb_root(kind, _move.progress)
		var along: Vector3 = _move.to - _move.from
		along.y = 0.0
		at = _move.from + along * r.x + Vector3.UP * r.y + _side
	elif _move.get("mouth", Vector3.ZERO) != Vector3.ZERO:
		_ladder = hold * LADDER_REACH
		at = _at_mouth(_move.mouth, hold.length()) + _side
	else:
		var strikes := sim.dwarf_activity(index) == "digging" and hold == Vector3.ZERO
		var goal := sim.dwarf_facing(index) * DIG_NEARER if strikes else Vector3.ZERO
		_nearer = _nearer.lerp(goal, 1.0 - exp(-DIG_NEARER_EASE * delta))
		at = sim.dwarf_position(index) + _side + _ladder + _step + _nearer
	# On a low level's slope, as low as it; on a ladder, which stands whole, where he is.
	real_y = at.y
	# Standing, he is not placed again: Godot would work out anew where all he wears and holds is.
	var placed := Vector3(at.x, lerpf(world.drawn_height(at.y), at.y, quiet), at.z)
	if position != placed:
		position = placed
	_darken(delta)
	_give_feet()
	var activity: String = kind if climbing else sim.dwarf_activity(index)
	if activity == "walking" and kind in RAMPS:
		activity = kind
	elif activity == "walking" and kind in LADDERS and (hold.length() >= 0.5 or _move.mouth != Vector3.ZERO):
		activity = "ladder"
	elif activity == "walking" and _move.get("mouth", Vector3.ZERO) != Vector3.ZERO:
		activity = "edging"
	elif activity == "walking" and _move.hurry:
		activity = "hurrying"
	_bush = sim.dwarf_picks(index)
	activity = _rest(activity, delta)
	var asleep := activity == "sleeping"
	_z.visible = asleep and _down == 2.0
	_z.text = GRUMBLE if _stirred < Gestures.STIR_LASTS else "z"
	_stirred += delta
	var sleeper := _past_a_sleeper(activity)
	if _rig != null and _rig.face != null:
		_rig.face.shut = eyes_shut()
	if _gestures != null:
		_gestures.carries = sim.dwarf_carrying(index)
		_size_held()
		var up_stairs: bool = activity == "ramp_up" and not (is_nan(sim.tread_height(_move.from.x, _move.from.z, _move.from.y))
			and is_nan(sim.tread_height(_move.to.x, _move.to.z, _move.to.y)))
		_up_stairs = SHOULDER_KEEPS if up_stairs else maxf(0.0, _up_stairs - delta)
		_gestures.upstairs = _up_stairs > 0.0
		_gestures.on_shoulder = climbing or activity == "ladder" or _up_stairs > 0.0
		_gestures.walking = activity in STRIDES
		_gestures.running = activity == "hurrying"
		_gestures.downhill = activity == "ramp_down"
		_gestures.curled = asleep
		var struck: Array = sim.dwarf_target(index) if activity == "digging" else []
		_gestures.strikes_over = float(struck[0].y - sim.dwarf_cell(index).y) if not struck.is_empty() else 0.0
		_gestures.toils = climbing or activity in ["digging", "ladder"]
		_gestures.load = 0.0 if climbing or activity == "ladder" else LOADS.get(sim.dwarf_carrying(index), 0.0)
		_gestures.set_mood(_mood(activity, delta))
		_gestures.looks_out = _view != Vector3.ZERO
		_gestures.gaze = _watch(activity, delta)
		_gestures.sneaks = sleeper != null
		_gestures.picks = _bush != Vector3i.ZERO
		if _gestures.picks:
			_gestures.gaze = global_position - _step + Vector3(_bush) + Vector3.UP * 0.2
		if sleeper != null:
			_gestures.gaze = sleeper.position + Vector3.UP * 0.2
		# Not followed last frame (the 2D map was shown): he has held it all along, no blend.
		if Engine.get_process_frames() - _followed_frame > 1:
			_gestures.settle()
		_followed_frame = Engine.get_process_frames()
	if _feet != null:
		_feet.body_y = global_position.y
		var on := 0.0 if climbing or kind in LADDERS or _down > 0.0 else 1.0
		_feet.holds = activity in STRIDES
		_feet.stride = RAMP_STRIDE if activity in RAMPS else SNEAK_STRIDE if sleeper != null else 1.0
		if not _unseen:
			_find_rails()
		_feet.steps = _feet.holds or activity in ["idle", "stepping", "edging", "digging"]
		var up := _stone.is_finite() and activity == "idle"
		_feet.perch = _stone if up else Vector3.INF
		var turned := _against != Vector3i.ZERO and absf(angle_difference(body.global_rotation.y, atan2(-_against.x, -_against.z))) < LEAN_TURNED
		_gestures.leans = activity == "idle" and _against != Vector3i.ZERO and (turned or _gestures.leans)
		_gestures.on_leg = 0.0 if not up else 1.0 if _feet.perch_leg == 0 else -1.0
		_feet.influence = move_toward(_feet.influence, on, FEET_FADE * delta)
	if _clear != null:
		_clear.on = _down == 0.0 and activity not in ["digging", "ladder"]
		_clear.feet_y = real_y
		_clear.drawn_low = position.y - real_y
		_clear.load = load_node if load_node != null and load_node.visible and not _gestures.on_shoulder else null
		if not _unseen:
			_clear.advance(delta)
	_place_marker(climbing)


## What he carries, as large as it lay there when he takes it, to his size once in his hands.
func _size_held() -> void:
	var size := Vector3.ONE * lerpf(1.0 / SIZE, 1.0, _gestures.held())
	for item in [load_node, log_node]:
		if item != null and item.scale != size:
			item.scale = size


## Turns to `way` (radians), at a rate that builds up and dies down, `ease` per second: at its full rate from the first, he snapped round a corner.
func turn_to(way: float, ease: float, delta: float) -> void:
	var left := minf(delta, 0.5)
	var turned := rotation
	while left > 0.0:
		var t := minf(left, 1.0 / 60.0)
		_turning += (angle_difference(turned.y, way) * ease * ease - _turning * 2.0 * ease) * t
		turned.y += _turning * t
		left -= t
	if rotation != turned:
		rotation = turned


## Goes to `side` aside of his way, gathering speed and slowing down: at full speed from the first, he was thrown a hand's breadth aside in a frame.
func _step_aside(side: Vector3, delta: float) -> void:
	if Engine.get_process_frames() - _followed_frame > 1 and _followed_frame > 0:  # not seen for a while
		_side = side
		_side_speed = Vector3.ZERO
		return
	var left := minf(delta, 0.5)
	while left > 0.0:
		var t := minf(left, 1.0 / 60.0)
		_side_speed += ((side - _side) * SIDE_EASE * SIDE_EASE - _side_speed * 2.0 * SIDE_EASE) * t
		_side += _side_speed * t
		left -= t


## Where he is between the floor by a ladder's top, `way` from it, and its top level: he walks back to the edge of its
## hole, then goes down and in at once, `held` on the ladder; and back.
func _at_mouth(way: Vector3, held: float) -> Vector3:
	var from: Vector3 = _move.from
	var to: Vector3 = _move.to
	var t: float = _move.progress
	if not _move.kind in LADDERS:
		var hole := to if (from - to).dot(way) > 0.0 else from
		return hole + way * (lerpf(1.0, MOUTH_EDGE, t) if hole == to else lerpf(MOUTH_EDGE, 1.0, t))
	var down := t if to.y < from.y else 1.0 - t
	var top := from if to.y < from.y else to
	var out := lerpf(MOUTH_EDGE, held * LADDER_REACH, smoothstep(0.0, 0.8 * MOUTH_IN, down))
	# Over the edge first, then down: his boots would go through it.
	var sunk := down if down > MOUTH_IN else down * down / MOUTH_IN
	return top + way * out + Vector3.DOWN * sunk * absf(to.y - from.y)


## Sits him down, lays him down or gets him up for his need, and plays what he does: `activity`, or, standing
## idle, "sitting", "eating", "sleeping" or still "idle", getting up. Returns it.
func _rest(activity: String, delta: float) -> String:
	var need: String = sim.dwarf_need(index) if activity == "idle" else ""
	var left := sim.dwarf_rest_left(index)
	var goal := 0.0
	if not need.is_empty():
		goal = 0.0 if left < SIT else 2.0 if need == "sleeping" and left > SIT + ROLL else 1.0
	_needed = 0.0 if need.is_empty() else _needed + delta
	if goal > 0.0 and _down == 0.0 and _step.distance_to(_bed) < 0.02 or _needed <= delta:
		_bed = _place_to_rest(need)
	if Engine.get_process_frames() - _followed_frame > 1 and goal != _down:  # he has been down all along
		_down = goal
		_step = _bed
		delta = 0.0
	# Off what he leans on, and back to his place, before he sits down.
	var back := goal > 0.0 and _down == 0.0 and _step.distance_to(_bed) > 0.02
	# Not before he is turned as he is to sit.
	var waits := goal > 0.0 and _down == 0.0 and (_needed < REST_AFTER or _bed != Vector3.ZERO and absf(_turn) > 0.15)
	if back or waits:
		goal = 0.0
	var rolls := _down > 1.0 or _down == 1.0 and goal == 2.0
	_down = move_toward(_down, goal, delta / (ROLL if rolls else SIT) * (HURRIED if activity != "idle" else 1.0))
	if goal == 2.0 and _down >= 1.0:
		activity = "sleeping"
	elif goal > 0.0 or activity == "idle" and _down > 1.0:
		activity = "eating" if need == "eating" and _down == 1.0 else "sitting"
	if activity == "idle" and _down == 0.0 and need.is_empty():
		activity = _use_stone(delta)
	else:
		_stone = Vector3.INF
		_against = Vector3i.ZERO
		_view = Vector3.ZERO
		_still = 0.0
		_in_pile = 0.0
		_aside = Vector3.INF
		if activity != "idle" and need.is_empty():
			_step_to = Vector3.ZERO
			_step = _step.move_toward(Vector3.ZERO, 2.0 * STONE_PACE * delta)
		elif back:
			_step_to = _bed
			_step = _step.move_toward(_bed, STONE_PACE * delta)
			activity = "stepping"
	var before := _activity
	set_activity(activity)
	if delta == 0.0 and _player != null and activity != before:
		_eased = Vector2.ZERO
		_player.advance(maxf(SIT, ROLL))
	# He rolls about his hips, which stay near the floor: straight from where they are sat to where they lie.
	var lie := smoothstep(1.0, 2.0, _down)
	var turn := lie * PI / 2.0
	if _stirred < Gestures.STIR_LASTS and _down == 2.0:
		var through := _stirred / Gestures.STIR_LASTS
		turn -= deg_to_rad(STIRS_ROLL) * sin(PI * through) * sin(TAU * 1.5 * through)
	var hips := lerpf(HIPS.x, HIPS.y, lie)
	var at := Vector3(0.0, HIPS.x, 0.0).lerp(Vector3(LIE_SHIFT - HIPS.y, LIE_LIFT, 0.0), lie)
	var aside := deg_to_rad(STONE_TURN) * (1.0 if _feet != null and _feet.perch_leg == 1 else -1.0) if _stone.is_finite() else 0.0
	if activity == "stepping" and (_aside.is_finite() or back and _bed != Vector3.ZERO):  # along his steps, or against them
		var go := _step_to - _step
		if go.length() > 0.08:
			aside = angle_difference(rotation.y, atan2(go.x, go.z) + (0.0 if go.dot(global_basis.z) >= 0.0 else PI))
	if _view != Vector3.ZERO:
		aside = angle_difference(rotation.y, atan2(_view.x, _view.z))
	if _against != Vector3i.ZERO:
		aside = angle_difference(rotation.y, atan2(-_against.x, -_against.z))
		_turn -= angle_difference(_faced, rotation.y)  # his back stays on it while he turns to another
		if sim.dwarf_chat_partner(index) >= 0:
			aside -= clampf(aside, -deg_to_rad(LEAN_TOWARDS), deg_to_rad(LEAN_TOWARDS))
	_faced = rotation.y
	_turn = aside if absf(angle_difference(_turn, aside)) < 1e-4 else lerp_angle(_turn, aside, 1.0 - exp(-STONE_TURNS * delta))
	# Only when they change: all he wears moves with each. Its scale is dig_feel.gd's.
	var turned := Vector3(0.0, _turn, turn)
	if body.rotation != turned:
		body.rotation = turned
	var placed := at - Vector3(-sin(turn), cos(turn), 0.0) * hips if lie > 0.0 else Vector3.ZERO
	if body.position != placed:
		body.position = placed
	if _gestures != null:
		var rises := goal < _down and _down < 1.0
		# Up again, his back is straight before his legs are.
		_gestures.stoop = pow(sin(PI * clampf((_down - RISEN) / (1.0 - RISEN) if rises else _down, 0.0, 1.0)), 2.0)
		_gestures.rise = 1.0 - _down if rises else 0.0
	doff(_down > HAT_OFF[0] and (need == "sleeping" or _down > 1.0))
	_carry_hat()
	return activity


## Standing idle: he steps to where a loose stone near him is before one of his feet, and rests that foot on it.
## Returns what he does, "idle" or "stepping".
func _use_stone(delta: float) -> String:
	_still += delta
	if _bush != Vector3i.ZERO:
		_stone = Vector3.INF
		_against = Vector3i.ZERO
		_step_to = Vector3(_bush.x, 0.0, _bush.z) * PICK_STEP
		_step = _step.move_toward(_step_to, STONE_PACE * delta)
		return "stepping" if (_step_to - _step).length() > 0.01 else "idle"
	if _step_out(delta):
		_stone = Vector3.INF
		_against = Vector3i.ZERO
		_step_to = _aside
		_step = _step.move_toward(_step_to, STONE_PACE * delta)
		return "stepping" if (_step_to - _step).length() > 0.01 else "idle"
	if _look_out():
		_stone = Vector3.INF
		_against = Vector3i.ZERO
		_step_to = _view * LOOKOUT_STEP
		_step = _step.move_toward(_step_to, STONE_PACE * delta)
		return "stepping" if (_step_to - _step).length() > 0.01 else "idle"
	if absf(angle_difference(_facing, rotation.y)) > 0.1:
		_facing = rotation.y
		_stone = Vector3.INF
		if _against == Vector3i.ZERO or _off(_against) > _most_off():
			_still = 0.0
			_against = Vector3i.ZERO
	if _stone.is_finite() and _seen_from() * (1.0 if _feet.perch_leg == 0 else -1.0) < -STONE_SEEN:
		_stone = Vector3.INF
		_still = 0.0
	if _stone.is_finite() and not _rests_in(_cell_of(_stone)).has(_stone):  # taken
		_stone = Vector3.INF
	if not _stone.is_finite() and _still > STONE_AFTER and _feet != null and sim.dwarf_carrying(index).is_empty():
		if _against == Vector3i.ZERO:
			_find_stone()
		if not _stone.is_finite():
			_lean_on()
	var left := _step_to - _step
	_step = _step.move_toward(_step_to, STONE_PACE * delta)
	if _activity == "stepping":
		return "stepping" if left.length() > 0.01 else "idle"
	return "stepping" if left.length() > 0.06 else "idle"


## Whether he looks out from a height (`_view`, the way he does), his hands free.
func _look_out() -> bool:
	var way := Vector3.ZERO
	if _still > LOOKOUT_AFTER and sim.dwarf_carrying(index).is_empty() and not _tired:
		way = sim.dwarf_lookout(index)
	if way == Vector3.ZERO and _view != Vector3.ZERO:
		_step_to = Vector3.ZERO
	_view = way
	return way != Vector3.ZERO


## Whether he stands out of what lies or grows in his cell (`_aside`).
func _step_out(delta: float) -> bool:
	var cell: Vector3i = sim.dwarf_cell(index)
	if not (piles.has(cell) or world.bush_at(cell)):
		if _aside.is_finite():
			_step_to = Vector3.ZERO
		_aside = Vector3.INF
		_in_pile = 0.0
		return false
	_in_pile += delta
	if _in_pile > ASIDE_AFTER:
		_in_pile = ASIDE_AFTER - ASIDE_AGAIN
		if not _aside.is_finite() or _alone_at(position - _step + _aside) < ASIDE_NEAR:
			_aside = _place_aside(cell, Vector3.ZERO)
			_step_to = Vector3.ZERO
	return _aside.is_finite()


## Where he stands in `cell` beside what is in its middle, from there: the free place most in line with how he stands, so
## that he walks there, not sidles; none: INF. To sit or lie, only `along` this way (zero: any), and by no stone.
func _place_aside(cell: Vector3i, along: Vector3) -> Vector3:
	var ahead := global_basis.z
	var home := position - _step
	var best := Vector3.INF
	var most := -INF
	for x in [-1, 0, 1]:
		for z in [-1, 0, 1]:
			if x == 0 and z == 0:
				continue
			var way := Vector3(x, 0, z)
			var to := way * (ASIDE_CORNER if x != 0 and z != 0 else ASIDE)
			var next := cell + Vector3i(x, 0, z)
			var side: bool = x == 0 or z == 0
			if along != Vector3.ZERO and (absf(way.normalized().dot(along)) < 0.8 or stones.has(next)):
				continue
			if side and (piles.has(next) or world.bush_at(next)) or not _open_to(cell, x, z) or not _room_at(home + to):
				continue
			var score := absf(way.normalized().dot(ahead)) - (0.0 if side else 0.5)
			if score > most and _alone_at(home + to) >= ASIDE_CLEAR:
				most = score
				best = to
	return best


## How far from `at` the nearest other dwarf stands, or is about to: where he is drawn, not his cell's middle.
func _alone_at(at: Vector3) -> float:
	var least := INF
	for other in crowd:
		if other != self and not other._activity in STRIDES and absf(other.position.y - at.y) < 0.75:
			var to: Vector3 = other.position - other._step + (other._aside if other._aside.is_finite() else other._step_to) - at
			least = minf(least, Vector2(to.x, to.z).length())
	return least


## Where he sits down to eat or lies down to sleep, from his cell's middle: beside what is there, his legs or his length
## past it.
func _place_to_rest(need: String) -> Vector3:
	var cell: Vector3i = sim.dwarf_cell(index)
	if need.is_empty() or not (piles.has(cell) or stones.has(cell) or world.bush_at(cell)):
		return Vector3.ZERO
	var to := _place_aside(cell, global_basis.x if need == "eating" else global_basis.z)
	return to * REST_ASIDE if to.is_finite() else Vector3.ZERO


## Whether no wall or tree stands on the way from `cell` to the one (x, z) from it, nor beside a corner.
func _open_to(cell: Vector3i, x: int, z: int) -> bool:
	var across := Vector3i(x, 0, 0)
	var along := Vector3i(0, 0, z)
	if x != 0 and world.backrest(cell, across) >= 0.0 or z != 0 and world.backrest(cell, along) >= 0.0:
		return false
	return x == 0 or z == 0 or world.backrest(cell + across, along) < 0.0 and world.backrest(cell + along, across) < 0.0


## Leans him on the wall or the tree beside him, if he has stood long enough; off it as soon as it is to be dug or felled.
func _lean_on() -> void:
	var cell: Vector3i = sim.dwarf_cell(index)
	if _against == Vector3i.ZERO and _still > LEAN_AFTER and not world.low_walls():
		var least := _most_off()
		for way: Vector3i in [Vector3i.RIGHT, Vector3i.LEFT, Vector3i.BACK, Vector3i.FORWARD]:
			var off := _off(way)
			if off < least and world.backrest(cell, way) >= 0.0:
				least = off
				_against = way
	var gone := _against == Vector3i.ZERO or world.low_walls()  # low, the walls would not reach his back
	var far: float = -1.0 if gone else world.backrest(cell, _against)
	if far < 0.0:
		_against = Vector3i.ZERO
		_step_to = Vector3.ZERO
		return
	var home := position - _step
	var middle := Vector3(cell.x + 0.5, home.y, cell.z + 0.5)
	_step_to = middle + Vector3(_against) * (far - LEAN_BACK * _rig.scale.x * SIZE) - home


## How far what he faces is from straight ahead of him with his back to `way`, and at most to lean there (radians).
func _off(way: Vector3i) -> float:
	var ahead: Vector3 = sim.dwarf_facing(index)
	return absf(angle_difference(atan2(ahead.x, ahead.z), atan2(-way.x, -way.z)))


func _most_off() -> float:
	return deg_to_rad(LEAN_SIDE) if sim.dwarf_chat_partner(index) >= 0 else TAU


## The `rails` and the cell those near his feet were last found for.
var _rails_told := {}
var _rails_at := Vector3i.MIN


## The logs near his feet, for them to step over.
func _find_rails() -> void:
	var cell := _cell_of(position)
	if is_same(rails, _rails_told) and cell == _rails_at:
		return
	_rails_told = rails
	_rails_at = cell
	var near := PackedVector2Array()
	if not rails.is_empty():
		for x in [-1, 0, 1]:
			for z in [-1, 0, 1]:
				for rail: Array in rails.get(cell + Vector3i(x, 0, z), []):
					near.append_array(rail)
	_feet.rails = near


func _cell_of(at: Vector3) -> Vector3i:
	return Vector3i(floori(at.x), sim.dwarf_cell(index).y, floori(at.z))


## The points he could rest a foot on in `cell`.
func _rests_in(cell: Vector3i) -> Array:
	var all: Array = stones.get(cell, []).map(func(p: Vector3): return p + Vector3.UP * STONE_TOP)
	var wild := world.footrest(cell)
	return all + [wild] if wild.is_finite() else all


## The nearest stone he can put a foot on without leaving the floor he is on: `_stone`, and `_step_to`.
func _find_stone() -> void:
	var home := position - _step
	var least := STONE_FAR
	var leg := 0 if _seen_from() >= 0.0 else 1
	var turned := Basis(Vector3.UP, rotation.y + deg_to_rad(STONE_TURN) * (1.0 if leg == 1 else -1.0))
	var spot := turned * Vector3(STONE_SPOT[leg].x, 0.0, STONE_SPOT[leg].y)
	for x in [-1, 0, 1]:
		for z in [-1, 0, 1]:
			for at: Vector3 in _rests_in(_cell_of(home) + Vector3i(x, 0, z)):
				var to: Vector3 = at - spot - home
				to.y = 0.0
				if to.length() >= least or at.y - home.y < 0.05 or at.y - home.y > STONE_HIGH or not _room_at(home + to) or not _clear_at(home + to, at):
					continue
				least = to.length()
				_stone = at
				_step_to = to
				_feet.perch_leg = leg


## Which side of him the camera is on, of the way he faces: 1 square to his right, -1 to his left.
func _seen_from() -> float:
	var camera := get_viewport().get_camera_3d()
	if camera == null:
		return 0.0
	var way := (camera.global_position - global_position) * Vector3(1, 0, 1)
	return -way.normalized().dot(global_basis.x.normalized())


## Whether no loose stone but the one he goes to, `but`, lies where his other foot would be, standing at `at`.
func _clear_at(at: Vector3, but: Vector3) -> bool:
	for x in [-1, 0, 1]:
		for z in [-1, 0, 1]:
			for p: Vector3 in stones.get(_cell_of(at) + Vector3i(x, 0, z), []):
				if Vector2(p.x - but.x, p.z - but.z).length() > 0.02 and Vector2(p.x - at.x, p.z - at.z).length() < STONE_CLEAR:
					return false
	return true


## Where he lays his hat, in his own axes: the first of HAT_AT that is clear, or the clearest.
func _hat_place() -> Vector3:
	var best: Vector3 = HAT_AT[0]
	var room := -INF
	for place: Vector3 in HAT_AT:
		var clear := _hat_room(global_transform * place)
		if clear >= 0.0:
			return place
		if clear > room:
			best = place
			room = clear
	return best


## How far his hat at `at` would be from what lies there; below zero, in it.
func _hat_room(at: Vector3) -> float:
	var room := 0.0
	for way in [Vector2(1, 0), Vector2(-1, 0), Vector2(0, 1), Vector2(0, -1)]:
		if absf(sim.ground_height(at.x + HAT_WIDE * way.x, at.z + HAT_WIDE * way.y, real_y + 0.5) - real_y) > 0.02:
			room = -HAT_WIDE
	for x in [-1, 0, 1]:
		for z in [-1, 0, 1]:
			var cell := _cell_of(at) + Vector3i(x, 0, z)
			for p: Vector3 in stones.get(cell, []):
				room = minf(room, Vector2(p.x - at.x, p.z - at.z).length() - STONE_WIDE - HAT_WIDE)
			if crates.has(cell):
				var off: Vector3 = (crates[cell] as Transform3D).affine_inverse() * at
				room = minf(room, (Vector2(absf(off.x), absf(off.z)) - CRATE_HALF).max(Vector2.ZERO).length() - HAT_WIDE)
	return room


## Whether the floor he is on goes on all round `at`.
func _room_at(at: Vector3) -> bool:
	for way in [Vector2(1, 0), Vector2(-1, 0), Vector2(0, 1), Vector2(0, -1)]:
		if absf(sim.ground_height(at.x + ROOM * way.x, at.z + ROOM * way.y, real_y + 0.5) - real_y) > 0.02:
			return false
	return true


## His hat on its way between his head and the floor.
func _carry_hat() -> void:
	if _gestures == null:  # the placeholder
		return
	_gestures.fetch = Vector3.INF
	if _hat == null:
		return
	if _down >= HAT_OFF[1]:
		_hat.transform = _hat_down
		return
	var t := smoothstep(HAT_OFF[0], HAT_OFF[1], _down)
	_gestures.fetch = _hat.global_transform * HAT_HOLD
	var worn: Node3D = _rig.skeleton.get_node("Slot_headwear").get_child(0)
	var from := global_transform.affine_inverse() * worn.global_transform
	_hat.transform = from.interpolate_with(_hat_down, t)
	_hat.position += Vector3(-0.12, 0.08, -0.05) * sin(PI * t)


## Greets dwarf `who` in `after` seconds, `how` as gestures.gd `greet` has it, his eyes on him (greetings.gd).
func greet(how: String, after: float, who: int) -> void:
	if _gestures != null:
		_gestures.greet(how, after)
		_greets = who
		_greets_left = after + GREET_LOOKS


## The point he looks at: the head of the one he greets, or chats with; standing with nothing to do, what goes on
## around him (`_notices`), for a while, then not for a while; at a walk, a glance at it now and then, but not when he
## runs, climbs, is on a ramp or has a log on his shoulder, by his cheek. INF: none.
func _watch(activity: String, delta: float) -> Vector3:
	_watch_left -= delta
	_greets_left -= delta
	var with: int = _greets if _greets_left > 0.0 else sim.dwarf_chat_partner(index)
	if with >= 0:
		_watched = with
		_watches = ""
		_watch_left = 0.0
		return sim.dwarf_position(with) + Vector3.UP * WATCH_AT
	var walks: bool = activity == "walking" and _gestures.mood == Gestures.Mood.NONE and sim.dwarf_carrying(index) != "log"
	if _gestures.mood != Gestures.Mood.REST and not walks:
		if _watched >= 0:
			_watch_left = randf_range(GLANCE_PAUSE[0], GLANCE_PAUSE[1])
		_watched = -1
		_watches = ""
		return Vector3.INF
	if not _watches.is_empty() and _doing(_watched) != _watches:  # it is over: he looks a moment longer
		_watch_left = minf(_watch_left, WATCH_AFTER)
	if _glances and not walks:  # he stops: he looks about him at once
		_watch_left = minf(_watch_left, WATCH_AFTER)
	_glances = walks
	if walks and _watched >= 0:
		_watch_left = minf(_watch_left, GLANCE[1])
		if _ahead(_watched) < GLANCE_LOSES:
			_watch_left = 0.0
	if _watch_left <= 0.0:
		var before := _watched
		_watched = -1
		_watches = ""
		if before >= 0:
			var pause: Array = GLANCE_PAUSE if walks else WATCH_PAUSE
			_watch_left = randf_range(pause[0], pause[1])
		else:
			_watch_left = randf_range(0.3, 0.9)
			_notices(walks)
	if _watched < 0:
		return Vector3.INF
	var who := _watched
	if _doing(who) == "chat":  # the one of the two who speaks
		var other: int = sim.dwarf_chat_partner(who)
		who = who if _speaks(who, other) else other
	var at: Vector3 = sim.dwarf_position(who) + Vector3.UP * WATCH_AT
	# At work, what his pickaxe hits rather than his face.
	return at + sim.dwarf_facing(who) * 0.4 + Vector3.DOWN * 0.3 if _watches == "work" else at


## Picks what he looks at next, if anything: two who chat, one who digs or fells a tree, one who walks by; before him,
## in his sight and within its WATCH reach, the livelier and the nearer the likelier.
func _notices(walks: bool) -> void:
	var sum := 0.0
	for other in sim.dwarf_count():
		var doing := _doing(other)
		if other == index or doing.is_empty():
			continue
		var far := sim.dwarf_position(index).distance_to(sim.dwarf_position(other))
		if far > WATCH[doing][0] or _ahead(other) < (GLANCE_AHEAD if walks else WATCH_AHEAD) or not sim.dwarf_sees(index, other):
			continue
		var draws: float = WATCH[doing][1] / (1.0 + far)
		sum += draws
		if randf() * sum < draws:
			_watched = other
			_watches = doing
	if _watched >= 0:
		_watch_left = randf_range(GLANCE[0], GLANCE[1]) if walks else randf_range(WATCH[_watches][2], WATCH[_watches][3])


## How much dwarf `who` is before him: the cosine of the angle from where his body faces.
func _ahead(who: int) -> float:
	return (sim.dwarf_position(who) - sim.dwarf_position(index)).normalized().dot(body.global_basis.z.normalized())


## What dwarf `who` does that another looks at: "chat", "work", "walk" or "".
func _doing(who: int) -> String:
	if sim.dwarf_chat_partner(who) >= 0:
		return "chat"
	return {"digging": "work", "walking": "walk"}.get(sim.dwarf_activity(who), "")


## Whether `who` speaks now, of him and `with`, who chat: in turn, told from the time and their numbers, so all agree.
func _speaks(who: int, with: int) -> bool:
	return (floori(sim.tick_count() / TURN_TICKS + 0.37 * mini(who, with)) % 2 == 0) == (who < with)


## What his body says (gestures.gd).
func _mood(activity: String, delta: float) -> Gestures.Mood:
	_needs_in -= delta
	if _needs_in <= 0.0:
		_needs_in = 0.5
		_tired = sim.dwarf_needs(index).get("sleep", 1.0) < TIRED
	var need: String = sim.dwarf_need(index)
	if activity == "eating":
		return Gestures.Mood.EAT
	if need == "sleeping" or activity not in ["idle", "walking"] and activity not in RAMPS:
		return Gestures.Mood.NONE
	var with: int = sim.dwarf_chat_partner(index)
	if activity == "idle" and with >= 0:
		return Gestures.Mood.SPEAK if _speaks(index, with) else Gestures.Mood.LISTEN
	if _tired:
		return Gestures.Mood.TIRED
	return Gestures.Mood.REST if activity == "idle" else Gestures.Mood.NONE


## The dwarf's offset from the start of a climb at `progress` (0 to 1): x along the move, y up,
## in blocks. The model's clip path; for the placeholder, up then over (or over then down) so
## it does not cut through the edge.
func _climb_root(kind: String, progress: float) -> Vector2:
	var up := kind == "climb_up"
	if not _climbs.has(kind):
		var rise := smoothstep(0.0, 0.6, progress) if up else smoothstep(0.4, 1.0, progress)
		var over := smoothstep(0.4, 1.0, progress) if up else smoothstep(0.0, 0.6, progress)
		return Vector2(over, rise if up else -rise)
	var root: Array = _climbs[kind].root
	var f := clampf(progress, 0.0, 1.0) * (root.size() - 1)
	var i := mini(floori(f), root.size() - 2)
	var a: Array = root[i]
	var b: Array = root[i + 1]
	return Vector2(a[0], a[1]).lerp(Vector2(b[0], b[1]), f - i)


## The fastest this view moves the dwarf during a climb of `kind` lasting `seconds`, in metres
## per second: the steepest step of the path `_climb_root` follows (the clip's root path, linear
## between its frames; the placeholder's curves, sampled finely).
func climb_peak_speed(kind: String, seconds: float) -> float:
	var steps: int = _climbs[kind].root.size() - 1 if _climbs.has(kind) else 200
	var peak := 0.0
	for i in steps:
		peak = maxf(peak, _climb_root(kind, float(i) / steps).distance_to(_climb_root(kind, float(i + 1) / steps)))
	return peak * steps / seconds


## Where the marker was last put.
var _marker_lies := Transform3D()


## The ring lies on the ground under the dwarf: on the slope of a ramp, and during a climb on
## the floor below until the body is past the edge, then on the one above. On a ladder there is no
## ground under him: it shrinks away as he steps onto the ladder (gone RING_OFF of the way on), and
## comes back as he steps off.
func _place_marker(climbing: bool) -> void:
	var normal: Vector3 = _move.get("normal", Vector3.UP)
	var ground := position
	if climbing:
		var past_edge := _climb_root(_move.kind, _move.progress).x >= 0.5
		ground.y = world.drawn_height((_move.to as Vector3).y if past_edge else (_move.from as Vector3).y)
	elif _move.kind in LADDERS:
		ground.y = roundf(ground.y)  # the foot's floor, or the top's way out: where he steps off
	if normal != Vector3.UP:  # a slope: as much gentler as it is drawn low
		normal = Vector3(normal.x, normal.y / maxf((world.drawn_height(real_y + 0.01) - world.drawn_height(real_y)) * 100.0, 0.1), normal.z).normalized()
	var size := 1.0 - clampf(_ladder.length() / (LADDER_REACH * RING_OFF), 0.0, 1.0)
	_marker.visible = size > 0.05
	var lies := Transform3D(Basis(Quaternion(Vector3.UP, normal)).scaled(Vector3.ONE * maxf(size, 0.05)), ground + normal * 0.03)
	if lies != _marker_lies:
		_marker_lies = lies
		_marker.global_transform = lies
	_shade_soles()


## The dark under each boot, fading as it leaves the ground (dwarf_marker.gdshader); none off his feet.
func _shade_soles() -> void:
	var dark := Vector2.ZERO
	if _feet != null and _feet.active and _activity not in ["sleeping", "eating", "sitting"]:
		var to_quad := _marker.global_transform.affine_inverse()
		var soles: PackedVector3Array = _feet.soles
		for i in 2:
			if soles.is_empty():
				continue
			var ankle := to_quad * soles[2 * i] / (MARKER_SIZE / 2.0)
			var toes := to_quad * soles[2 * i + 1] / (MARKER_SIZE / 2.0)
			_marker.set_instance_shader_parameter(["sole_l", "sole_r"][i], Vector4(ankle.x, ankle.z, toes.x, toes.z))
			dark[i] = SOLE_DARK * _feet.influence * (1.0 - smoothstep(SOLE_DOWN, SOLE_UP, toes.y * MARKER_SIZE / 2.0))
	if dark != _soles_dark:
		_soles_dark = dark
		_marker.set_instance_shader_parameter("sole_dark", dark)


## "idle", "walking" or "digging", as reported by TerrierSim.dwarf_activity, "hurrying" for a
## hurried flat step, the shown move's kind ("ramp_up", "ramp_down", "climb_up", "climb_down")
## while walking a ramp or climbing, "ladder" while at least half on a ladder or going over its mouth, "edging" on
## the floor by that mouth, or, standing idle, "stepping" to a place beside his own and "sitting", "eating" or "sleeping" for a need (`_rest`).
func set_activity(activity: String) -> void:
	if activity == _activity:
		return
	var was_digging := _activity == "digging"
	var was_resting := _down > 0.0
	var was_walking := _activity in STRIDES
	var was_stepping := _activity == "stepping"
	_eased = Vector2.ZERO
	_activity = activity
	if _player == null:
		return
	var step := _player.current_animation_position / _player.current_animation_length if was_walking else SET_OFF
	match activity:
		"walking":
			_player.play("walk", DIG_BLEND_OUT if was_digging else BLEND, _walk_rate())
		"digging":
			_player.play("dig", DIG_BLEND_IN, _dig_rate)
			_place_dig(0.0)
			_pickaxe.visible = true
			_pickaxe_hide_in = -1.0
		"climb_up", "climb_down":
			_player.play(activity, BLEND, _climb_rate())
			_place_climb(0.0)
		"ladder":
			_player.play("ladder", BLEND, _ladder_rate())
			_place_ladder(0.0)
		"hurrying", "ramp_up", "ramp_down":
			# In place like walk: the planted foot moves back one block per move.
			var gait := "run" if activity == "hurrying" else activity
			_player.play(gait, DIG_BLEND_OUT if was_digging else BLEND, 1.0 / (_move.seconds * _gait_speed[gait] * (RAMP_STRIDE if activity in RAMPS else 1.0)))
		"edging":  # back to a ladder's hole, or away from its edge
			var back: bool = (_move.to - _move.from).dot(_move.mouth) < 0.0
			_player.play("walk", BLEND, (-1.0 if back else 1.0) * (1.0 - MOUTH_EDGE) / _move.seconds / _walk_speed)
		"stepping":  # to a stone (`_use_stone`), backwards if it is too near
			var way := 1.0 if (_step_to - _step).dot(global_basis.z) >= 0.0 else -1.0
			_player.play("walk", BLEND, way * STONE_PACE / _walk_speed)
		"sitting":  # the loaf not in his hands yet, or no more
			_player.play("eat", ROLL if _down > 1.0 else SIT, 0.0)
			_eased = Vector2(0.0, ROLL if _down > 1.0 else SIT)
		"eating":
			_player.play("eat", BLEND)
		"sleeping":
			_player.play("sleep", ROLL)
			_eased = Vector2(0.0, ROLL)
		_:
			# Each at his own pace, or a crowd standing about breathes as one.
			_player.play("idle", DIG_BLEND_OUT if was_digging else SIT if was_resting else STOP_BLEND if was_walking or was_stepping else BLEND, _breath)
			if was_resting:
				_eased = Vector2(0.0, SIT)
	if activity in STRIDES:
		_player.seek(step * _player.current_animation_length, false)
	if _loaf != null:
		_loaf.visible = activity == "eating"
	if was_digging:
		_pickaxe_hide_in = DIG_BLEND_OUT  # put away once the last strike has settled


## The node a carried item of `kind` ("stone", "log", or "loaf": the one he eats, shown only then) hangs on, centred where the carry pose holds
## it, axes and scale as this node's; null for the placeholder (main.gd places it on this node).
func hold_point(kind: String) -> Node3D:
	return _holds.get(kind)


## False when the model file is missing and the placeholder stands in.
func has_model() -> bool:
	return _player != null


## One sim DigHit. The model's clip is already on time (see `_place_dig`); this is the event hook.
func on_dig_hit(event: Dictionary) -> void:
	if _player == null:
		Props.swing(_pickaxe)
	impact.emit(event)


## Puts the dig clip where the sim's hit timer is, `ahead` seconds from now, less `clip_lag`: the
## impact frame at each hit, the rest of the loop spread over the interval.
func _place_dig(ahead: float) -> void:
	var left: float = sim.dwarf_next_hit_in(index)
	if left < 0.0:
		return
	var interval := TerrierSim.dig_hit_interval()
	var since_hit := interval - left + ahead - clip_lag
	var at := fposmod(_dig_impact + since_hit * _dig_rate, _dig_length)
	_player.seek(at, false)


## Clip seconds per sim second for the shown walk: its stride at the move's speed (the amble's when
## standing, `TerrierSim.walk_speed`).
func _walk_rate() -> float:
	var speed: float = 1.0 / _move.seconds if _move.seconds > 0.0 else TerrierSim.walk_speed()
	return speed / _walk_speed


## Clip seconds per sim second for the shown climb: the clip spans the whole move.
func _climb_rate() -> float:
	return _climbs[_activity].length / _move.seconds


## Clip seconds per sim second on a ladder: a loop per `loop_rise_m` climbed, backwards going down.
func _ladder_rate() -> float:
	var rise: float = (_move.to as Vector3).y - (_move.from as Vector3).y
	return _ladder_clip.length / _ladder_clip.loop_rise_m * rise / _move.seconds


## Puts the ladder clip where his height says, `ahead` seconds from now: a loop per
## `loop_rise_m`, frame 0 with his feet's height on a level's floor, so his planted feet are on
## the rungs (mesher/props.rs LADDER_RUNGS) wherever he is and whichever way he goes. The loop never
## ends, so no stall stops it (unlike the climb clips, see `_process`).
func _place_ladder(ahead: float) -> void:
	var loop: float = _ladder_clip.length
	var at := fposmod(position.y / _ladder_clip.loop_rise_m, 1.0) * loop + ahead * _ladder_rate()
	_player.seek(fposmod(at, loop), false)


## Puts the climb clip where the sim's move is, `ahead` seconds from now.
func _place_climb(ahead: float) -> void:
	var climb: Dictionary = _climbs[_activity]
	_player.seek(clampf(_move.progress * climb.length + ahead * _climb_rate(), 0.0, climb.length), false)


## The clips' seconds in `delta`: sitting down or up, few at first and at the end.
func _ease_clips(delta: float) -> float:
	if _eased.y <= 0.0:
		return delta
	var from := smoothstep(0.0, _eased.y, _eased.x)
	_eased.x += delta
	var to := smoothstep(0.0, _eased.y, _eased.x)
	var past := maxf(_eased.x - _eased.y, 0.0)
	var step := (to - from) * _eased.y + past
	if past > 0.0:
		_eased = Vector2.ZERO
	return step


func _process(delta: float) -> void:
	if _unseen:
		_unseen_for += delta
	if _player == null or _unseen:
		return
	if _catching_up:
		_catching_up = false
		_player.advance(CATCHES_UP)
		if not _player.is_playing():  # a climb, which does not loop
			_player.play(_activity, 0.0, _climb_rate())
	if _activity == "digging":
		_place_dig(-delta)  # advance() below moves it the last `delta`, blends included
	elif _activity.begins_with("climb"):
		_place_climb(-delta)
	elif _activity == "ladder":
		_place_ladder(-delta)
	_gestures.advance(delta)
	_player.advance(_ease_clips(delta))
	if _activity.begins_with("climb") and not _player.is_playing():
		# A frame at least as long as the climb (a stall: the sim runs at most 8 ticks of it) ran
		# the clip, which does not loop, to its end, and that stops it: on again where the move is.
		_player.play(_activity, 0.0, _climb_rate())
		_place_climb(0.0)
		_player.advance(0.0)
	if _pickaxe_hide_in >= 0.0:
		_pickaxe_hide_in -= delta
		if _pickaxe_hide_in < 0.0 and _activity != "digging":
			_pickaxe.visible = false
	if _pickaxe.visible:
		_keep_under_cut()
