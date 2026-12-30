extends RefCounted
## No shot: a joint check, on a new game of the seed-42 world, free time on: DWARVES dwarves stroll, talk, dig,
## take ramps and rest for LASTS game seconds, run by hand in fixed steps (`kit.step`). After gestures.gd and
## foot_placement.gd, no knee may bend backwards or fold flat, no ankle turn round, no elbow a gesture holds
## bend off its hinge, no wrist past what one can do, no head
## turn far from a hand at his face (it wrings the sleeve). Fails on the first of each, or if the dwarves did too little.

const ShotKit := preload("res://shots/kit.gd")
const FootPlacement := preload("res://foot_placement.gd")
const Gestures := preload("res://gestures.gd")
const DWARVES := 12
const DIGS := 40
const STEP := 0.05
const LASTS := 90.0
## Degrees. The clips' own knees bend 10 to 166, their ankles turn up to 88; a short dwarf's foot on a stone, 169; an elbow counts bent this much.
const KNEE := Vector2(0.0, 170.0)
const ANKLE := 95.0
const SLACK := 3.0
const BENT := 35.0
const WRIST := 112.0
## His head may still be on its way back as such a hand comes up.
const AWAY_SLACK := 12.0
## How deep in the ground as it is drawn (metres) his head and his hands may be, and what share of the time more than that. Not digging: the
## pickaxe and the hands on it go where it strikes.
const DEEP := 0.06
const DEEP_SHARE := 0.01
## What they must have been seen doing.
const DONE := ["idle", "walking", "hurrying", "digging", "ramp_up", "ramp_down"]

var kit: ShotKit
var main: Node3D
var _wrong := {}  # what -> the first case
var _seen := {}  # activity -> how many looks
var _in_rock := {}  # part -> [times in the ground over DEEP, looks]


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_free_time(true)
	main.sim.set_dwarf_count(DWARVES)
	main.add_dwarf_views()
	main.set_view_2d(false)
	if not main.dwarf.has_model():
		print("shots: no dwarf model, no joint check")
		return true
	var home: Vector3i = main.sim.dwarf_cell(0)
	var digs := 0
	for x in range(-12, 13):
		for z in range(-12, 13):
			for y in [2, 1, 0]:
				if digs < DIGS and main.sim.order_dig(home + Vector3i(x, y, z)).is_empty():
					digs += 1
	await kit.stop_time()
	for v in main.dwarves:
		# By hand too: with game time stopped, his feet would never come up a slope.
		v._rig.skeleton.modifier_callback_mode_process = Skeleton3D.MODIFIER_CALLBACK_MODE_PROCESS_MANUAL
		v._feet.modification_processed.connect(_look.bind(v))
		v._clear.modification_processed.connect(_look_in_rock.bind(v))
	for f in roundi(LASTS / STEP):
		kit.step(STEP)
		for v in main.dwarves:
			v._rig.skeleton.advance(STEP)
		await main.get_tree().process_frame
	Engine.time_scale = 1.0
	for v in main.dwarves:
		v._feet.modification_processed.disconnect(_look)
		v._clear.modification_processed.disconnect(_look_in_rock)
		v._rig.skeleton.modifier_callback_mode_process = Skeleton3D.MODIFIER_CALLBACK_MODE_PROCESS_IDLE
	print("joints: looks by activity %s" % _seen)
	print("joints: in the ground %s" % _in_rock)
	for part in _in_rock:
		if _in_rock[part][0] > DEEP_SHARE * _in_rock[part][1]:
			return kit.fail("joints: his %s in the ground %d times of %d" % [part, _in_rock[part][0], _in_rock[part][1]])
	for what in _wrong:
		return kit.fail("joints: %s" % _wrong[what])
	for activity in DONE:
		if _seen.get(activity, 0) < 20:
			return kit.fail("joints: hardly any %s seen" % activity)
	return true


## After clearance.gd: is his head, or a hand, in a block or a stair?
func _look_in_rock(v: Node3D) -> void:
	if v._activity == "digging" or v._down > 0.0:
		return
	var skel: Skeleton3D = v._rig.skeleton
	for bone in ["Head", "L_Hand", "R_Hand"]:
		var at: Vector3 = skel.global_transform * skel.get_bone_global_pose(skel.find_bone(bone)).origin
		var seen: Array = _in_rock.get_or_add(bone, [0, 0])
		seen[0] += int(main.sim.depth_in(at + Vector3.UP * (v.real_y - v.position.y)) > DEEP)
		seen[1] += 1


func _look(v: Node3D) -> void:
	var skel: Skeleton3D = v._rig.skeleton
	var activity: String = v._activity
	_seen[activity] = _seen.get(activity, 0) + 1
	for i in 2:
		var side: String = ["L_", "R_"][i]
		var leg := ["Thigh", "Calf", "Foot"].map(func(b): return skel.find_bone(side + b))
		var at := leg.map(func(b): return skel.get_bone_global_pose(b).origin)
		var shin: Vector3 = FootPlacement.turned_from_rest(skel, leg[0]).inverse() * (at[2] - at[1])
		var knee := rad_to_deg(atan2(-shin.x, -shin.y))
		if knee < KNEE.x or knee > KNEE.y:
			_note("%sknee" % side, v, knee)
		var ankle := _angle(skel, leg[1], leg[2])
		if ankle > ANKLE:
			_note("%sankle" % side, v, ankle)
	for i in 2:
		var arm: Array = v._gestures._arms[i]
		var at := arm.map(func(b): return skel.get_bone_global_pose(b).origin)
		var wrist := _angle(skel, arm[1], arm[2])
		if wrist > WRIST:
			_note("wrist %d" % i, v, wrist)
		var away: float = v._gestures._look.x * (-1.0 if i == 0 else 1.0)
		if v._gestures._hold[i] * v._gestures._with_head[i] > 0.95 and away > Gestures.HEAD_AWAY + AWAY_SLACK:
			_note("head, off the hand %d at his face," % i, v, away)
		if v._gestures._hold[i] < 0.99 or rad_to_deg((at[1] - at[0]).angle_to(at[2] - at[1])) < BENT:
			continue
		var off := Gestures.hinge_off(skel, arm, at[2] - at[1], 1.0 if i == 0 else -1.0)
		if off < Gestures.HINGE.x - SLACK or off > Gestures.HINGE.y + SLACK:
			_note("elbow %d" % i, v, off)


func _angle(skel: Skeleton3D, from: int, to: int) -> float:
	return rad_to_deg(Quaternion.IDENTITY.angle_to(
		FootPlacement.turned_from_rest(skel, from).inverse() * FootPlacement.turned_from_rest(skel, to)))


func _note(what: String, v: Node3D, degrees: float) -> void:
	if not _wrong.has(what):
		_wrong[what] = "dwarf %d's %s at %.0f degrees, %s" % [v.index, what, degrees, v._activity]
