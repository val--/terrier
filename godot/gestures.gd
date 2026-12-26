extends SkeletonModifier3D
## What a dwarf's body says over whatever clip plays (README "Gestures"): arms that go with his
## words when he chats and a head that nods when he listens, the bent back and the yawn of a tired
## one, an open hand waved at the one he meets, and, with nothing to do, his weight on one leg or the
## other, a hand in his beard, a stretch, his eyes on who goes by. Made of a few poses, not clips: each hand has a point to reach
## (a two-bone solve from the shoulder) and the back and head a bend, all eased, so any of them
## goes over standing or walking and one passes into the next. Runs after the carry pose and before
## the feet (dwarf_view.gd), which tells it what he does; the face follows (creator/face_layer.gd).
## It moves with game time (`advance`): a pause holds it.

## What he does, as `mood` takes it.
const FootPlacement := preload("res://foot_placement.gd")

enum Mood { NONE, SPEAK, LISTEN, TIRED, EAT, REST }

## Hand points, for the right hand (the left's are mirrored), in the skeleton's axes: X ahead, Y up,
## Z to his right, model units (he is 0.95 tall), from the middle of the chest (CHEST).
const REST_HAND := Vector3(0.20, -0.13, 0.11)
const POSES := {
	"open": Vector3(0.24, 0.02, 0.23), "wide": Vector3(0.14, 0.06, 0.33), "point": Vector3(0.32, 0.08, 0.10),
	"raise": Vector3(0.17, 0.20, 0.27), "belly": Vector3(0.25, -0.11, 0.05), "hip": Vector3(0.03, -0.14, 0.23),
	"brow": Vector3(0.17, 0.33, 0.07), "yawn": Vector3(0.235, 0.17, 0.02),
	"wave": Vector3(0.15, 0.20, 0.31), "beard": Vector3(0.235, 0.09, 0.03), "stretch": Vector3(0.0, 0.24, 0.36),
}
## Which way his (right) elbow goes: out, down and back; wider where his arm would sink into his chest.
const ELBOW := Vector3(-0.3, -0.8, 0.75)
const ELBOWS := {"belly": Vector3(-0.1, -0.35, 1.0), "beard": Vector3(0.0, -0.6, 1.0)}
## What a speaker does with his hands: [right, left] ("" hangs).
const WORDS := [["open", "open"], ["point", "hip"], ["wide", "wide"], ["raise", ""], ["open", ""], ["", "raise"],
	["hip", "point"], ["raise", "open"]]
## How a listener stands.
const HEARD := [["belly", "belly"], ["hip", "hip"], ["", "hip"], ["", ""]]
## What he does with nothing to do: [right, left], and the seconds it lasts, at least and at most.
const IDLES := [[["", ""], 4.0, 9.0], [["", ""], 4.0, 9.0], [["hip", "hip"], 4.0, 9.0], [["", "hip"], 4.0, 8.0],
	[["hip", ""], 4.0, 8.0], [["belly", "belly"], 4.0, 9.0], [["beard", ""], 3.0, 5.0], [["stretch", "stretch"], 1.6, 2.2]]
## His weight on one leg: how far his hips go over it (model units) and down, how much they tilt, the free
## side lower, and how much the chest leans back over them (degrees). Kept STANCE_LASTS seconds.
const STANCE_SHIFT := 0.034
const STANCE_DROP := 0.010
const STANCE_TILT := 6.0
const STANCE_CHEST := 9.0
const STANCE_LASTS := [5.0, 12.0]
const LEGS := [["R_Thigh", "R_Calf", "R_Foot"], ["L_Thigh", "L_Calf", "L_Foot"]]
## Where he looks, in degrees to his right and up: as far as his head turns, then his eyes; each eased at
## its rate, the eyes first. Looking about, he holds a direction GLANCE_LASTS seconds.
const HEAD_MOST := Vector2(52.0, 20.0)
const EYES_MOST := Vector2(20.0, 10.0)
const HEAD_EASE := 4.5
const EYES_EASE := 14.0
const GLANCE_LASTS := [1.5, 4.5]
## Walking tired, he drags his feet: a foot off the ground rises DRAG_LOW less (of 1), flatter as much, his
## knees stay bent (DRAG_SINK, model units) and he sways over the planted foot (model units, degrees).
const DRAG_LOW := 0.6
const DRAG_SINK := 0.014
const DRAG_SWAY := 0.016
const DRAG_ROLL := 5.0
## Under a load of 1 on his right shoulder: bent ahead, his head up again, leaning away from it (degrees),
## his hips under it and low on bent knees (model units).
const LOAD_BEND := 17.0
const LOAD_TILT := 10.0
const LOAD_SHIFT := 0.022
const LOAD_SINK := 0.026
## How high the walk lifts an ankle, about (model units): then all his weight is on the other foot.
const STEP_HEIGHT := 0.06
const CHEST := "Spine02"
const ARMS := [["R_Upperarm", "R_Forearm", "R_Hand"], ["L_Upperarm", "L_Forearm", "L_Hand"]]
## Approach rates, per second.
const HAND_EASE := 7.0
const BODY_EASE := 3.0
## Seconds between a tired dwarf's yawns or wipes of the brow, and how long one lasts.
const WEARY_EVERY := [5.0, 10.0]
const WEARY_LASTS := 1.9
## A wave: how long, how far the hand rocks to each side (degrees) and how fast (radians per second).
const WAVE_LASTS := 2.0
const WAVE_ROCK := 20.0
const WAVE_RATE := 13.0
const FINGERS := ["Thumb", "Index", "Mid", "Ring", "Pinky"]

var mood := Mood.NONE
## His hands are full: only his back and head move.
var hands_full := false
## What weighs on his right shoulder: 0 nothing, 1 a stone. And whether he walks (dwarf_view.gd).
var load := 0.0
var walking := false
## Set by dwarf_view.gd: his face, or null.
var face: Node
## The point he looks at, in the world (dwarf_view.gd: the one he talks with, or who goes by); INF: none.
var gaze := Vector3.INF

var _rng := RandomNumberGenerator.new()
var _t := 0.0
var _left := 0.0  # seconds of the present gesture
var _pose := ["", ""]
var _weary := ""  # the tired gesture under way
var _wave := 0.0  # seconds of wave left
var _open := 0.0  # how open and upright his right hand is, for a wave
var _hand := [REST_HAND, REST_HAND]  # eased points, each arm
var _elbow := [ELBOW, ELBOW]
var _hold := [0.0, 0.0]  # how much each arm leaves the clip
var _bend := Vector2.ZERO  # degrees ahead: back, head
var _turn := 0.0  # degrees: the head's tilt
var _stance := 0.0  # his weight, eased: -1 on the left leg, 1 on the right
var _lean_to := 0.0
var _stance_left := 0.0
var _glance := Vector2.ZERO  # where he looks when nothing holds his eye
var _glance_left := 0.0
var _look := Vector2.ZERO  # the head's turn now, and the eyes' on top
var _eyes := Vector2.ZERO
var _laden := 0.0  # `load`, eased
var _drag := 0.0  # how much he drags his feet
var _legs := []
var _hip := -1
var _neck := -1
var _eyeballs := []
var _arms := []
var _chest := -1
var _back := []
var _head := -1
var _fingers := []  # the right hand's
var _twists := []  # its forearm's twist bones
var _knuckles := []  # its middle finger's root, index's, little finger's


func _init(who: int) -> void:
	_rng.seed = hash(["gestures", who])
	_t = _rng.randf_range(0.0, 10.0)


func _ready() -> void:
	var skel := get_skeleton()
	for arm in ARMS:
		_arms.append(arm.map(func(b): return skel.find_bone(b)))
	_chest = skel.find_bone(CHEST)
	_back = [skel.find_bone("Waist"), skel.find_bone("Spine01")]
	_head = skel.find_bone("Head")
	_legs = LEGS.map(func(leg): return leg.map(func(b): return skel.find_bone(b)))
	_hip = skel.find_bone("Hip")
	_neck = skel.find_bone("NeckTwist01")
	_eyeballs = [skel.find_bone("R_Eyeball"), skel.find_bone("L_Eyeball")].filter(func(b): return b >= 0)
	for finger in FINGERS:
		for k in ["1", "2", "3"]:
			_fingers.append(skel.find_bone("R_" + finger + k))
	_twists = [skel.find_bone("R_ForearmTwist01"), skel.find_bone("R_ForearmTwist02")]
	_knuckles = [skel.find_bone("R_Mid1"), skel.find_bone("R_Index1"), skel.find_bone("R_Pinky1")]


## `what`: a Mood, from now on.
func set_mood(what: Mood) -> void:
	if what == mood:
		return
	var chats := [Mood.SPEAK, Mood.LISTEN]
	if what in chats and mood not in chats:
		wave()  # hello
	mood = what
	_left = 0.0
	_stance_left = 0.0
	_weary = ""
	if face != null:
		face.talk = what == Mood.SPEAK or what == Mood.EAT
		face.expression = "happy" if what in [Mood.SPEAK, Mood.LISTEN] else "sad" if what == Mood.TIRED else "neutral"


## Waves his right hand, open, over what he does; not with his hands full.
func wave() -> void:
	_wave = WAVE_LASTS


## `delta` game seconds on.
func advance(delta: float) -> void:
	_t += delta
	_left -= delta
	if _left <= 0.0:
		_next()
	var bend := Vector2.ZERO
	var tilt := 0.0
	var points := _pose
	match mood:
		Mood.SPEAK:
			bend = Vector2(2.0 + 2.0 * sin(_t * 2.1), 4.0 * sin(_t * 5.3))
			tilt = 6.0 * sin(_t * 1.3)
		Mood.LISTEN:  # nods now and then
			bend.y = 9.0 * maxf(sin(_t * 6.0), 0.0) * float(fmod(_t, 4.0) < 1.05)
			tilt = 5.0
		Mood.TIRED:
			bend = Vector2(13.0 + 2.5 * sin(_t * 1.5), 14.0 + 3.0 * sin(_t * 0.9))
			if _weary == "yawn":
				bend = Vector2(-3.0, -12.0)
		Mood.EAT:
			points = ["", ""]  # his arms are the clip's (`eat`); his mouth chews
		Mood.REST:
			if _pose[0] == "stretch":
				bend = Vector2(-9.0, -10.0)
	bend += Vector2(LOAD_BEND, -0.6 * LOAD_BEND) * load
	_laden = lerpf(_laden, load, 1.0 - exp(-BODY_EASE * delta))
	_drag = lerpf(_drag, float(walking and mood == Mood.TIRED), 1.0 - exp(-BODY_EASE * delta))
	_stand(delta)
	_look_about(delta)
	_wave = maxf(_wave - delta, 0.0)
	var waves := _wave > 0.0 and not hands_full
	if waves:
		points = ["wave", points[1]]
	_open = move_toward(_open, float(waves), delta * 4.0)
	var ease := 1.0 - exp(-BODY_EASE * delta)
	_bend = _bend.lerp(bend, ease)
	_turn = lerpf(_turn, tilt, ease)
	for i in 2:
		var name: String = points[i] if not hands_full else ""
		var on := 0.0 if name.is_empty() else 1.0
		_hold[i] = move_toward(_hold[i], on, delta * 3.2)
		if name.is_empty():
			continue
		var to: Vector3 = POSES[name]
		if mood == Mood.SPEAK and name not in ["hip", "wave"]:  # the hands beat with the words
			to += Vector3(0.012 * sin(_t * 7.0 + i), 0.028 * sin(_t * 5.3 + 1.7 * i), 0.012 * sin(_t * 3.1 + i))
		elif name == "beard":  # strokes it
			to.y += 0.022 * sin(_t * 3.6)
		_elbow[i] = _elbow[i].lerp(ELBOWS.get(name, ELBOW), 1.0 - exp(-HAND_EASE * delta))
		_hand[i] = _hand[i].lerp(to, 1.0 - exp(-HAND_EASE * delta))


## Shifts his weight from leg to leg while he stands.
func _stand(delta: float) -> void:
	_stance_left -= delta
	if mood not in [Mood.REST, Mood.LISTEN, Mood.SPEAK]:
		_lean_to = 0.0
	elif _stance_left <= 0.0:
		_lean_to = [-1.0, 1.0, 0.0][_rng.randi() % 3]
		_stance_left = _rng.randf_range(STANCE_LASTS[0], STANCE_LASTS[1])
	_stance = lerpf(_stance, _lean_to, 1.0 - exp(-(2.5 if mood != Mood.NONE else 9.0) * delta))


## Turns his eyes, then his head, to `gaze`, or about him.
func _look_about(delta: float) -> void:
	_glance_left -= delta
	if _glance_left <= 0.0:
		_glance = Vector2(_rng.randf_range(-50.0, 50.0), _rng.randf_range(-14.0, 10.0)) if _rng.randf() < 0.65 else Vector2.ZERO
		_glance_left = _rng.randf_range(GLANCE_LASTS[0], GLANCE_LASTS[1])
	var to := Vector2.ZERO
	if mood in [Mood.REST, Mood.SPEAK, Mood.LISTEN]:
		var skel := get_skeleton()
		if gaze.is_finite() and skel != null:
			var way := skel.global_transform.affine_inverse() * gaze - skel.get_bone_global_rest(_head).origin
			to = Vector2(rad_to_deg(atan2(way.z, way.x)), rad_to_deg(atan2(way.y, Vector2(way.x, way.z).length())))
		elif mood == Mood.REST:
			to = _glance
	var most := HEAD_MOST + EYES_MOST
	to = to.clamp(-most, most)
	_look = _look.lerp(to.clamp(-HEAD_MOST, HEAD_MOST), 1.0 - exp(-HEAD_EASE * delta))
	_eyes = _eyes.lerp((to - _look).clamp(-EYES_MOST, EYES_MOST), 1.0 - exp(-EYES_EASE * delta))


## Draws the next gesture of the mood.
func _next() -> void:
	match mood:
		Mood.SPEAK:
			_pose = WORDS[_rng.randi() % WORDS.size()]
			_left = _rng.randf_range(0.8, 1.7)
		Mood.LISTEN:
			_pose = HEARD[_rng.randi() % HEARD.size()]
			_left = _rng.randf_range(3.0, 6.0)
		Mood.TIRED:
			_weary = ["yawn", "brow"][_rng.randi() % 2] if _weary.is_empty() else ""
			_pose = [_weary, ""]
			_left = WEARY_LASTS if not _weary.is_empty() else _rng.randf_range(WEARY_EVERY[0], WEARY_EVERY[1])
			if face != null:
				face.expression = "surprised" if _weary == "yawn" else "sad"
		Mood.REST:
			var idle: Array = IDLES[_rng.randi() % IDLES.size()]
			_pose = idle[0]
			_left = _rng.randf_range(idle[1], idle[2])
		_:
			_pose = ["", ""]
			_left = 1.0


func _process_modification() -> void:
	var skel := get_skeleton()
	if skel == null or _head < 0:
		return
	if absf(_stance) > 0.01:
		_shift_weight(skel)
	if maxf(_laden, _drag) > 0.01:
		_tread(skel)
	if _bend.length() > 0.05:
		for b in _back:
			_lean(skel, b, Vector3(0, 0, -1), _bend.x / _back.size())
		_lean(skel, _head, Vector3(0, 0, -1), _bend.y)
	if absf(_turn) > 0.05:
		_lean(skel, _head, Vector3(1, 0, 0), _turn)
	if _look.length() > 0.05 or _eyes.length() > 0.05:
		_lean(skel, _chest, Vector3.UP, -_look.x * 0.2)  # the shoulders go a little too
		for part in [[_neck, 0.25], [_head, 0.55]]:
			_lean(skel, part[0], Vector3.UP, -_look.x * part[1])
			_lean(skel, part[0], Vector3(0, 0, 1).rotated(Vector3.UP, deg_to_rad(-_look.x * part[1])), _look.y * part[1])
		for eye in _eyeballs:
			_lean(skel, eye, Vector3.UP, -_eyes.x)
			_lean(skel, eye, Vector3(0, 0, 1).rotated(Vector3.UP, deg_to_rad(-_look.x)), _eyes.y)
	var chest := skel.get_bone_global_pose(_chest) * skel.get_bone_global_rest(_chest).affine_inverse()
	for i in 2:
		if _hold[i] > 0.0:
			_reach(skel, i, chest)
	if _open > 0.0:
		_show_palm(skel)


## His hips over one leg, the free side lower, the chest back over them; his feet stay where they are.
func _shift_weight(skel: Skeleton3D) -> void:
	var feet := _legs.map(func(leg): return skel.get_bone_global_pose(leg[2]))
	var hip := skel.get_bone_global_pose(_hip)
	hip.origin += Vector3(0.0, -STANCE_DROP * absf(_stance), STANCE_SHIFT * _stance)
	skel.set_bone_global_pose(_hip, hip)
	_lean(skel, _hip, Vector3(1, 0, 0), -STANCE_TILT * _stance)
	_lean(skel, _chest, Vector3(1, 0, 0), STANCE_CHEST * _stance)
	_lean(skel, _head, Vector3(1, 0, 0), -(STANCE_CHEST - STANCE_TILT) * _stance)
	for i in 2:
		FootPlacement.solve(skel, _legs[i][0], _legs[i][1], _legs[i][2], feet[i].origin)
		var foot := skel.get_bone_global_pose(_legs[i][2])
		foot.basis = feet[i].basis
		skel.set_bone_global_pose(_legs[i][2], foot)


## The heavy step, tired or laden, over the clip's: hips low, swaying to the planted foot or set under the
## load, the lifted foot low and flat. A planted foot stays where the clip has it, so it does not slide.
func _tread(skel: Skeleton3D) -> void:
	var feet := _legs.map(func(leg): return skel.get_bone_global_pose(leg[2]))
	var up := [0.0, 0.0]
	for i in 2:
		up[i] = maxf(feet[i].origin.y - skel.get_bone_global_rest(_legs[i][2]).origin.y, 0.0)
	var over := clampf((up[1] - up[0]) / STEP_HEIGHT, -1.0, 1.0) * _drag  # 1: all on the right foot
	var hip := skel.get_bone_global_pose(_hip)
	hip.origin += Vector3(0.0, -DRAG_SINK * _drag - LOAD_SINK * _laden, DRAG_SWAY * over + LOAD_SHIFT * _laden)
	skel.set_bone_global_pose(_hip, hip)
	var roll := DRAG_ROLL * over - LOAD_TILT * _laden
	_lean(skel, _chest, Vector3(1, 0, 0), roll)
	_lean(skel, _head, Vector3(1, 0, 0), -0.7 * roll)
	for i in 2:
		var foot: Transform3D = feet[i]
		var low := DRAG_LOW * _drag * smoothstep(0.0, 0.2 * STEP_HEIGHT, up[i])
		foot.origin.y -= low * up[i]
		var flat := skel.get_bone_global_rest(_legs[i][2]).basis.get_rotation_quaternion()
		foot.basis = Basis(foot.basis.get_rotation_quaternion().slerp(flat, low))
		FootPlacement.solve(skel, _legs[i][0], _legs[i][1], _legs[i][2], foot.origin)
		foot.origin = skel.get_bone_global_pose(_legs[i][2]).origin
		skel.set_bone_global_pose(_legs[i][2], foot)


## Turns the right hand upright, palm ahead, thumb towards his head, rocking, its fingers open: `_open`
## of the way. The forearm's twist bones take their share, as in the clips (build_dwarf.spread_twist).
func _show_palm(skel: Skeleton3D) -> void:
	var on := smoothstep(0.0, 1.0, _open)
	var hand: int = _arms[0][2]
	var rest := skel.get_bone_global_rest(hand)
	var at := func(bone: int) -> Vector3: return skel.get_bone_global_rest(bone).origin
	var from := _frame(at.call(_knuckles[0]) - rest.origin, at.call(_knuckles[1]) - at.call(_knuckles[2]))
	var up := Vector3.UP.rotated(Vector3(1, 0, 0), deg_to_rad(8.0 + WAVE_ROCK * sin(_t * WAVE_RATE)))
	var to := _frame(up, Vector3(0, 0, -1)) * from.transposed() * rest.basis
	var pose := skel.get_bone_global_pose(hand)
	pose.basis = Basis(pose.basis.get_rotation_quaternion().slerp(to.get_rotation_quaternion(), on))
	skel.set_bone_global_pose(hand, pose)
	for bone in _fingers:
		var flat := skel.get_bone_rest(bone).basis.get_rotation_quaternion()
		skel.set_bone_pose_rotation(bone, skel.get_bone_pose_rotation(bone).slerp(flat, on))
	var along: Vector3 = (rest.origin - at.call(_arms[0][1])).normalized()
	var q := skel.get_bone_rest(hand).basis.get_rotation_quaternion().inverse() * skel.get_bone_pose_rotation(hand)
	var turn := wrapf(2.0 * atan2(Vector3(q.x, q.y, q.z).dot(rest.basis.inverse() * along), q.w), -PI, PI)
	for bone in _twists:
		var own := (skel.get_bone_global_rest(bone).basis.inverse() * along).normalized()
		skel.set_bone_pose_rotation(bone, skel.get_bone_rest(bone).basis.get_rotation_quaternion() * Quaternion(own, turn / 3.0))


## Axes along `ahead`, `side` squared to it, and across both.
static func _frame(ahead: Vector3, side: Vector3) -> Basis:
	var y := ahead.normalized()
	var x := (side - y * side.dot(y)).normalized()
	return Basis(x, y, x.cross(y))


## Turns `bone`, with all it carries, by `degrees` about `axis` (the skeleton's).
func _lean(skel: Skeleton3D, bone: int, axis: Vector3, degrees: float) -> void:
	var pose := skel.get_bone_global_pose(bone)
	pose.basis = Basis(axis, deg_to_rad(degrees)) * pose.basis
	skel.set_bone_global_pose(bone, pose)


## Brings hand `i` to its point, `_hold` of the way: the elbow out and down.
func _reach(skel: Skeleton3D, i: int, chest: Transform3D) -> void:
	var side := 1.0 if i == 0 else -1.0
	var ids: Array = _arms[i]
	var shoulder := skel.get_bone_global_pose(ids[0]).origin
	var elbow := skel.get_bone_global_pose(ids[1]).origin
	var hand := skel.get_bone_global_pose(ids[2]).origin
	var point: Vector3 = _hand[i]
	var goal := chest * (skel.get_bone_global_rest(_chest).origin + Vector3(point.x, point.y, point.z * side))
	goal = hand.lerp(goal, smoothstep(0.0, 1.0, _hold[i]))
	var upper := shoulder.distance_to(elbow)
	var fore := elbow.distance_to(hand)
	var way := goal - shoulder
	var far := clampf(way.length(), absf(upper - fore) + 0.001, (upper + fore) * 0.995)
	var along := way.normalized()
	# Where the elbow is now, passing to where the gesture has it.
	var bent: Vector3 = _elbow[i]
	var pole := (elbow - shoulder).lerp(Vector3(bent.x, bent.y, bent.z * side) * upper, _hold[i])
	pole = (pole - along * pole.dot(along)).normalized()
	var ahead := (upper * upper - fore * fore + far * far) / (2.0 * far)
	var joint := shoulder + along * ahead + pole * sqrt(maxf(upper * upper - ahead * ahead, 0.0))
	_aim(skel, ids[0], elbow - shoulder, joint - shoulder)
	elbow = skel.get_bone_global_pose(ids[1]).origin
	_aim(skel, ids[1], skel.get_bone_global_pose(ids[2]).origin - elbow, shoulder + along * far - elbow)


func _aim(skel: Skeleton3D, bone: int, from: Vector3, to: Vector3) -> void:
	var pose := skel.get_bone_global_pose(bone)
	pose.basis = Basis(Quaternion(from.normalized(), to.normalized())) * pose.basis
	skel.set_bone_global_pose(bone, pose)
