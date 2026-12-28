extends SkeletonModifier3D
## The face on top of any clip (README "Face rig"): an expression, blinks and talk, posed on the
## face bones after the AnimationPlayer has posed the skeleton. The clips key every bone (the glTF
## export writes all of them), the face bones at rest; this modifier then sets the face bones'
## poses itself, all but the eyeballs, which stay the clip's (gaze). Nothing is mixed per bone:
## the clip owns the body and the eyes, this layer owns the rest of the face.
##
## Poses come from the base's face JSON (tools/blender/face_rig.py writes it): per pose, per bone,
## a turn (rotation vector, degrees) about the bone's head and a move, in model axes, as deltas in
## the head's rest frame. Poses blend linearly; the jaw's turn is kept within `jaw_max_deg`.
## Lids follow the eyeballs' turn at `lid_follow` (here, since the clips turn the eyeballs).

## The face JSON's dict (face_rig.face_json).
var face: Dictionary
## The expression shown (a name in face.expressions); changes blend over timing.expression_blend.
var expression := "neutral"
## His eyes held shut this much, 0 to 1, whatever the blinks (dazzled).
var squint := 0.0
## Blinks at random, timing.blink_interval seconds apart.
var blink := true
## Asleep: the eyes close, and stay so.
var shut := false
## Talks: the jaw and mouth corners in syllables, wide on accents, with pauses.
var talk := false
## Yawns: the jaw wide, slowly.
var yawns := false
## Pose name -> amount to show instead of the above, still (checks and shots); {} for the live face.
var fixed := {}
## Errors met in `setup` (pushed as warnings too).
var errors := PackedStringArray()

## Model axes (Blender: +X forward, +Y left, +Z up) to skeleton space (the glTF's: x, z, -y).
const MODEL_TO_SKELETON := Basis(Vector3(1, 0, 0), Vector3(0, 0, -1), Vector3(0, 1, 0))
## A face bone's rest head must be this near where the JSON says (model units).
const REST_TOLERANCE := 1e-3

var _parent := -1
var _bones := {}  # face bone name -> index
var _parent_rest := Transform3D.IDENTITY  # Head's global rest
var _rest := {}  # face bone name -> global rest
var _poses := {}  # pose name -> {bone: [rot vector (skeleton space, degrees), move (skeleton space)]}
var _weights := {}  # expression -> blend weight now
var _rng := RandomNumberGenerator.new()
var _blink_in := 0.0  # seconds to the next blink
var _blink_t := -1.0  # seconds into the blink running, -1 none
var _blink_amount := 0.0
var _talk_jaw := 0.0
var _yawn := 0.0
var _syllable_t := 0.0
var _syllable_len := 0.0
var _syllable_open := 0.0
var _syllables_left_accent := 0
var _syllables_left_pause := 0
var _paused := 0.0


## Reads the face JSON onto `skel`. False (with `errors`) if a bone is missing or not where the
## JSON puts it.
func setup(skel: Skeleton3D, data: Dictionary) -> bool:
	face = data
	_parent = skel.find_bone(str(face.get("parent", "")))
	if _parent < 0:
		return _fail("face: parent bone %s not in the skeleton" % face.get("parent", ""))
	_parent_rest = skel.get_bone_global_rest(_parent)
	for name in face.bones:
		var i := skel.find_bone(name)
		if i < 0:
			return _fail("face: bone %s not in the skeleton" % name)
		if skel.get_bone_parent(i) != _parent:
			return _fail("face: bone %s is not a child of %s" % [name, face.parent])
		_bones[name] = i
		_rest[name] = skel.get_bone_global_rest(i)
		var want: Vector3 = MODEL_TO_SKELETON * _vec(face.bones[name].head)
		var off := want.distance_to(_rest[name].origin)
		if off > REST_TOLERANCE:
			return _fail("face: %s's rest head is %.4f units from the face JSON's: built for another skeleton" % [name, off])
	for pose in face.poses:
		var p := {}
		for bone in face.poses[pose]:
			var e: Dictionary = face.poses[pose][bone]
			p[bone] = [MODEL_TO_SKELETON * _vec(e.rot), MODEL_TO_SKELETON * _vec(e.move)]
		_poses[pose] = p
	for e in face.expressions:
		_weights[e] = 1.0 if e == expression else 0.0
	_rng.randomize()
	_blink_in = _rng.randf_range(face.timing.blink_interval[0], face.timing.blink_interval[1])
	return true


## Jumps to the current settings at once: the expression fully on, no blink or talk running.
func snap() -> void:
	for e in _weights:
		_weights[e] = 1.0 if e == expression else 0.0
	_blink_t = -1.0
	_blink_amount = 0.0
	_talk_jaw = 0.0


## Seeds the blink and talk timing (for repeatable shots).
func set_seed(s: int) -> void:
	_rng.seed = s


## Pose names -> amounts shown now: `fixed`, or the expressions' weights, blink, talk_jaw and
## talk_corners.
func amounts() -> Dictionary:
	if not fixed.is_empty():
		return fixed
	var out := {}
	for e in _weights:
		if _weights[e] > 0.0:
			out[e] = _weights[e]
	if maxf(_blink_amount, squint) > 0.0:
		out["blink"] = maxf(_blink_amount, squint)
	if _yawn > 0.0:
		out["talk_jaw"] = smoothstep(0.0, 1.0, _yawn)
	if _talk_jaw > 0.0:
		out["talk_jaw"] = _talk_jaw
		out["talk_corners"] = _talk_jaw
	return out


func _process_modification_with_delta(delta: float) -> void:
	var skel := get_skeleton()
	if skel == null or face.is_empty():
		return
	_step(delta)
	var turn := {}  # bone -> [rot vector, move], skeleton space
	var amounts := amounts()
	for pose in amounts:
		var k: float = amounts[pose]
		for bone in _poses.get(pose, {}):
			var e: Array = _poses[pose][bone]
			var now: Array = turn.get(bone, [Vector3.ZERO, Vector3.ZERO])
			turn[bone] = [now[0] + e[0] * k, now[1] + e[1] * k]
	if turn.has("Jaw") and turn.Jaw[0].length() > float(face.jaw_max_deg):
		turn.Jaw[0] = turn.Jaw[0].normalized() * float(face.jaw_max_deg)
	# Lids follow their eyeball's turn (the clip's, about the same centre).
	for side in ["L", "R"]:
		var eye: String = side + "_Eyeball"
		if not _bones.has(eye):
			continue
		var i: int = _bones[eye]
		# The eyeball's pose on the head at rest: its turn as a delta in the head's rest frame.
		var now := _parent_rest * Transform3D(Basis(skel.get_bone_pose_rotation(i)), skel.get_bone_pose_position(i))
		var q: Quaternion = (now.basis * _rest[eye].basis.inverse()).get_rotation_quaternion()
		var follow: Vector3 = q.get_axis() * rad_to_deg(q.get_angle()) * float(face.lid_follow) if q.get_angle() > 1e-5 else Vector3.ZERO
		for lid in ["LidUpper", "LidLower"]:
			var b: String = side + "_" + lid
			var e: Array = turn.get(b, [Vector3.ZERO, Vector3.ZERO])
			turn[b] = [e[0] + follow, e[1]]
	for bone in _bones:
		if bone.ends_with("_Eyeball"):
			continue
		var e: Array = turn.get(bone, [Vector3.ZERO, Vector3.ZERO])
		var g: Transform3D = _rest[bone]
		var r: Vector3 = e[0]
		var rot := Basis(r.normalized(), deg_to_rad(r.length())) if r.length() > 1e-6 else Basis()
		var d := Transform3D(Basis(), e[1] + g.origin) * Transform3D(rot, Vector3.ZERO) * Transform3D(Basis(), -g.origin)
		var local := _parent_rest.affine_inverse() * d * g
		var i: int = _bones[bone]
		skel.set_bone_pose_position(i, local.origin)
		skel.set_bone_pose_rotation(i, local.basis.get_rotation_quaternion())


func _step(delta: float) -> void:
	var tm: Dictionary = face.timing
	# Expressions: each weight moves towards 1 (the one shown) or 0 over expression_blend.
	var rate := delta / maxf(float(tm.expression_blend), 1e-3)
	for e in _weights:
		_weights[e] = move_toward(_weights[e], 1.0 if e == expression else 0.0, rate)
	# Blinks: close, hold, open.
	if shut:
		_blink_t = -1.0
		_blink_amount = move_toward(_blink_amount, 1.0, delta * 2.5)
	elif _blink_t < 0.0 and _blink_amount > 0.0:  # waking
		_blink_amount = move_toward(_blink_amount, 0.0, delta * 2.5)
	elif _blink_t >= 0.0:
		_blink_t += delta
		var c: float = tm.blink_close
		var h: float = tm.blink_hold
		var o: float = tm.blink_open
		if _blink_t < c:
			_blink_amount = _blink_t / c
		elif _blink_t < c + h:
			_blink_amount = 1.0
		elif _blink_t < c + h + o:
			_blink_amount = 1.0 - (_blink_t - c - h) / o
		else:
			_blink_t = -1.0
			_blink_amount = 0.0
	elif blink:
		_blink_in -= delta
		if _blink_in <= 0.0:
			_blink_t = 0.0
			_blink_in = _rng.randf_range(tm.blink_interval[0], tm.blink_interval[1])
	if yawns or _yawn > 0.0:
		_yawn = move_toward(_yawn, 1.0 if yawns else 0.0, delta * 1.8)
	# Talk: syllables open and close the jaw (a half sine each); every few an accent opens wide;
	# now and then a pause.
	if not talk:
		_talk_jaw = move_toward(_talk_jaw, 0.0, delta * 4.0)
		_syllable_len = 0.0
		return
	if _paused > 0.0:
		_paused -= delta
		_talk_jaw = move_toward(_talk_jaw, 0.0, delta * 6.0)
		return
	_syllable_t += delta
	if _syllable_t >= _syllable_len:
		_syllable_t = 0.0
		_syllable_len = _rng.randf_range(tm.syllable[0], tm.syllable[1])
		_syllables_left_accent -= 1
		_syllables_left_pause -= 1
		if _syllables_left_pause <= 0:
			_syllables_left_pause = _rng.randi_range(tm.pause_every[0], tm.pause_every[1])
			_paused = _rng.randf_range(tm.pause[0], tm.pause[1])
			return
		if _syllables_left_accent <= 0:
			_syllables_left_accent = _rng.randi_range(tm.accent_every[0], tm.accent_every[1])
			_syllable_open = _rng.randf_range(tm.accent_open[0], tm.accent_open[1])
		else:
			_syllable_open = _rng.randf_range(tm.syllable_open[0], tm.syllable_open[1])
	_talk_jaw = _syllable_open * sin(PI * _syllable_t / _syllable_len)


func _vec(a: Array) -> Vector3:
	return Vector3(a[0], a[1], a[2])


func _fail(message: String) -> bool:
	errors.append(message)
	push_warning("creator: " + message)
	return false
