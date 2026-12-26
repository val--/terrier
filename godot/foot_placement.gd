extends SkeletonModifier3D
## Puts the dwarf's feet on the ground under them, after the clip has posed the skeleton. The
## clips are made on flat ground; on a ramp's slope, or one foot on a slope and one on a floor
## (every ramp move crosses from one to the other), each ankle moves up or down by the height of
## the ground under its foot relative to the ground under the body, the legs bend to reach
## (a two-bone solve, knees keeping their bend plane) and the feet tilt with the slope. When a
## foot is lower than the body's ground the hips come down a little first, so the back leg
## reaches without locking straight. Off during climbs, whose clips place the feet on the step
## themselves (`influence` is faded by dwarf_view.gd).

## Ground height at a world point: `func(x: float, z: float, near: float) -> float`, the
## highest walking surface at (x, z) not far above `near` (TerrierSim.ground_height).
var ground: Callable
## World height of the ground the clip's feet stand on: the dwarf node's y.
var body_y := 0.0

## Most a foot is moved up or down, and most the hips come down, in metres.
const MAX_LIFT := 0.5
const MAX_HIP_DROP := 0.14
## Approach rate of the offsets, per second, so a step onto a slope does not pop.
const RATE := 18.0

const LEGS := [["L_Thigh", "L_Calf", "L_Foot", "L_ToeBase"], ["R_Thigh", "R_Calf", "R_Foot", "R_ToeBase"]]

var _bones := []  # per leg: [thigh, calf, foot, toe] indices
var _hip := -1
var _lift := [0.0, 0.0]
var _drop := 0.0
var _tilt := [Quaternion.IDENTITY, Quaternion.IDENTITY]


func _ready() -> void:
	var skel := get_skeleton()
	for leg in LEGS:
		var ids := []
		for b in leg:
			var i := skel.find_bone(b)
			assert(i >= 0, "foot placement: no bone %s" % b)
			ids.append(i)
		_bones.append(ids)
	_hip = skel.find_bone("Hip")
	assert(_hip >= 0, "foot placement: no Hip bone")


func _process_modification_with_delta(delta: float) -> void:
	var skel := get_skeleton()
	if skel == null or not ground.is_valid():
		return
	var to_world := skel.global_transform
	var to_skel := to_world.affine_inverse()
	var k := minf(1.0, RATE * delta)
	# Ground under each foot (the middle of the sole), against the ground under the body.
	var want := [0.0, 0.0]
	var tilt := [Quaternion.IDENTITY, Quaternion.IDENTITY]
	for i in 2:
		var ids: Array = _bones[i]
		var sole: Vector3 = to_world * ((skel.get_bone_global_pose(ids[2]).origin
			+ skel.get_bone_global_pose(ids[3]).origin) / 2.0)
		# No walking surface found (over a wall or a drop) gives back `near`: no change there.
		var h: float = ground.call(sole.x, sole.z, body_y)
		want[i] = clampf(h - body_y, -MAX_LIFT, MAX_LIFT)
		var e := 0.12
		var gx: float = (ground.call(sole.x + e, sole.z, h) - ground.call(sole.x - e, sole.z, h)) / (2.0 * e)
		var gz: float = (ground.call(sole.x, sole.z + e, h) - ground.call(sole.x, sole.z - e, h)) / (2.0 * e)
		var n := Vector3(-clampf(gx, -1.0, 1.0), 1.0, -clampf(gz, -1.0, 1.0)).normalized()
		tilt[i] = Quaternion(Vector3.UP, n)
	for i in 2:
		_lift[i] = lerpf(_lift[i], want[i], k)
		_tilt[i] = _tilt[i].slerp(tilt[i], k)
	_drop = lerpf(_drop, clampf(minf(minf(want[0], want[1]), 0.0), -MAX_HIP_DROP, 0.0), k)

	# World vectors in skeleton space (the model is scaled and turned).
	var up := to_skel.basis * Vector3.UP
	var hip := skel.get_bone_global_pose(_hip)
	var feet := []
	for i in 2:
		feet.append(skel.get_bone_global_pose(_bones[i][2]))
	hip.origin += up * _drop
	skel.set_bone_global_pose(_hip, hip)
	for i in 2:
		var ids: Array = _bones[i]
		var foot: Transform3D = feet[i]
		var target: Vector3 = foot.origin + up * _lift[i]
		solve(skel, ids[0], ids[1], ids[2], target)
		# The foot keeps the clip's orientation in the world, tilted with the ground.
		var world_rot := Basis(_tilt[i]) * (to_world.basis.orthonormalized() * foot.basis.orthonormalized())
		var placed := skel.get_bone_global_pose(ids[2])
		var scale := foot.basis.get_scale()
		placed.basis = (to_skel.basis.orthonormalized() * world_rot).scaled_local(scale)
		skel.set_bone_global_pose(ids[2], placed)


## Turns thigh and calf so the ankle reaches `target` (as near as the leg allows), the knee
## staying in the plane it bends in now.
static func solve(skel: Skeleton3D, thigh: int, calf: int, foot: int, target: Vector3) -> void:
	var a := skel.get_bone_global_pose(thigh).origin
	var b := skel.get_bone_global_pose(calf).origin
	var c := skel.get_bone_global_pose(foot).origin
	var l1 := a.distance_to(b)
	var l2 := b.distance_to(c)
	var to := target - a
	var d := clampf(to.length(), absf(l1 - l2) + 1e-4, l1 + l2 - 1e-4)
	var dir := to.normalized()
	var bend := (b - a) - dir * (b - a).dot(dir)
	if bend.length() < 1e-5:
		bend = (b - a).cross(Vector3.RIGHT)
	bend = bend.normalized()
	var along := (l1 * l1 - l2 * l2 + d * d) / (2.0 * d)
	var knee := a + dir * along + bend * sqrt(maxf(0.0, l1 * l1 - along * along))
	_aim(skel, thigh, b - a, knee - a)
	var b2 := skel.get_bone_global_pose(calf).origin
	var c2 := skel.get_bone_global_pose(foot).origin
	_aim(skel, calf, c2 - b2, a + dir * d - b2)


static func _aim(skel: Skeleton3D, bone: int, from: Vector3, to: Vector3) -> void:
	if from.length() < 1e-6 or to.length() < 1e-6:
		return
	var pose := skel.get_bone_global_pose(bone)
	var q := Quaternion(from.normalized(), to.normalized())
	pose.basis = Basis(q) * pose.basis
	skel.set_bone_global_pose(bone, pose)
