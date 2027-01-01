extends SkeletonModifier3D
## Puts the dwarf's feet on the ground under them, after the clip has posed the skeleton. The
## clips are made on flat ground; on a ramp's slope, or one foot on a slope and one on a floor
## (every ramp move crosses from one to the other), each ankle moves up or down by the height of
## the ground under its foot relative to the ground under the body, the legs bend to reach
## (a two-bone solve, knees keeping their bend plane) and the feet tilt with the slope. When a
## foot is lower than the body's ground the hips come down a little first, so the back leg
## reaches without locking straight. Off during climbs, whose clips place the feet on the step
## themselves (`influence` is faded by dwarf_view.gd).
##
## On his way (`holds`), a foot that is down stays where it came down, whatever the body does over it: the
## clips keep it still only straight ahead at an even speed, and he skated as he set off, turned a
## corner or changed gait. His toes are held, the heel is free to roll off; as soon as the clip brings them
## forward he lets go, or the leg would trail behind him. Held too far from the clip's place (he runs round a
## corner), it takes a quick step there instead of being dragged; and whatever foot goes over the ground is lifted
## clear of it (`steps`): the clips skim it, and their blends, as he sets off or stops, slid along it.

## Ground height at a world point: `func(x: float, z: float, near: float) -> float`, the
## highest walking surface at (x, z) not far above `near` (TerrierSim.ground_height).
var ground: Callable
## The tread at a world point, the same way: its height, NAN off a stair (TerrierSim.tread_height). A foot is flat on it, its heel out over the
## step under it where the boot is longer than the tread; without it, he went up the slope through the treads' middles.
var tread: Callable
## What lies low across his way, a log: `func(at: Vector3, wide: float) -> float`, how high over the floor it is at `at`,
## as if it were `wide` metres wider on each side. He steps over it, or on it.
var low: Callable
## How much wider it is for a foot on its way: it goes up before it is there; and for one that is down: half his boot.
const LOW_AHEAD := 0.17
const LOW_UNDER := 0.03
## World height of the ground the clip's feet stand on: the dwarf node's y.
var body_y := 0.0

## A foot he rests on something: which leg (LEGS), and the point under the middle of its sole, in the world; INF: none.
var perch := Vector3.INF
var perch_leg := 0
## How fast that foot goes up there, or down again, per second, and how high it passes over the way (metres).
const PERCH_RATE := 1.8
const PERCH_OVER := 0.05
## That knee and foot are turned out this much (degrees): the leg opens to his side, clear of his
## belly, the boot under the knee and the way it points, or the leg looks twisted.
const PERCH_OUT := 52.0

## Most a foot is moved up or down, and most the hips come down, in metres.
const MAX_LIFT := 0.5
## The slope lifts an ankle to this far under its hip at most (model units): over it, the knee had nowhere to go.
const UNDER_HIP := 0.09
const MAX_HIP_DROP := 0.14
## Where the slope lifts it over that, the foot comes in towards the middle of him, where the slope is lower, in steps of
## this share of the way: his legs are short, and going down the back one trailed inside the slope.
const COMES_IN := 0.125
## A foot is down when the clip has its toes this near their height standing (model units); it is held at
## most HOLD_REACH from where the clip has it (metres), then steps there, down again STEPPED from it; off the ground, that is forgotten at
## HOLD_EASE per second.
const DOWN := 0.007
const HOLD_REACH := 0.2
const HOLD_EASE := 20.0
## How high the toes are when nothing is left of that (model units).
const LET_GO := 0.08
## The toes come forward in the clip when they go this far ahead from a frame to the next (model units).
const FORWARD := 0.0005
const STEPPED := 0.03
## A foot going over the ground at these speeds (metres a second: from none of it to all) is at least CLEAR over its height
## standing (metres), up at CLEAR_UP and down at CLEAR_DOWN (metres a second).
const GOES := Vector2(0.25, 0.9)
const CLEAR := 0.04
const CLEAR_UP := 1.8
const CLEAR_DOWN := 0.6
## The higher it was, over a log, the faster it comes down: this share of it per second.
const LOW_DOWN := 12.0
## Approach rate, per second, of the ground's height under a foot, so a step onto a slope does not pop. Its height in the
## world, not over the body's: that goes down with him, and a foot down on a slope sank into it, late by 0.2 m.
const RATE := 18.0

const LEGS := [["L_Thigh", "L_Calf", "L_Foot", "L_ToeBase"], ["R_Thigh", "R_Calf", "R_Foot", "R_ToeBase"]]

var _bones := []  # per leg: [thigh, calf, foot, toe] indices
var _hip := -1
## Whether he is on his way through the world (dwarf_view.gd; not in the wardrobe, where he walks on the spot).
var holds := false
## Whether he is on his feet: they are lifted to go from place to place.
var steps := false
## Where his feet are in the world, left and right: ankle and toes, as last placed.
var soles := [[], []]
var _stand := [0.0, 0.0]  # his toes' height standing
var _held := [false, false]
var _ahead := [Vector3.ZERO, Vector3.ZERO]  # the way his feet point, standing
var _toes := [Vector3.ZERO, Vector3.ZERO]  # his toes in the clip, last frame
var _spot := [Vector3.ZERO, Vector3.ZERO]  # where a held foot's toes are, in the world
var _slip := [Vector3.ZERO, Vector3.ZERO]  # how far from the clip's place that is
var _stepping := [false, false]  # on its way back to the clip's place
var _was := [Vector3.INF, Vector3.INF]  # where his toes were last frame, in the world
var _clear := [0.0, 0.0]  # how far that lifts each foot
var _floor := [INF, INF]  # the ground's height under each foot, eased
var _lift := [0.0, 0.0]  # that over the body's ground
## How long his steps are, of the clip's (dwarf_view.gd plays it that much faster): short on a slope, where his legs do
## not reach far. Eased to, at STRIDE_RATE per second.
var stride := 1.0
const STRIDE_RATE := 12.0
var _stride := 1.0
var _in := [Vector3.ZERO, Vector3.ZERO]  # how far it comes in on a slope (COMES_IN)
var _drop := 0.0
var _up := 0.0  # how far his foot is on its way to `_perched`, 0 to 1
var _perched := Vector3.ZERO
var _perched_leg := 0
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
	for i in 2:
		var toes := skel.get_bone_global_rest(_bones[i][3]).origin
		_stand[i] = toes.y
		_ahead[i] = ((toes - skel.get_bone_global_rest(_bones[i][2]).origin) * Vector3(1, 0, 1)).normalized()
	_hip = skel.find_bone("Hip")
	assert(_hip >= 0, "foot placement: no Hip bone")


## Not seen for a while, his feet are where the clip and the ground there have them, not on their way from where they were.
func forget() -> void:
	for i in 2:
		_held[i] = false
		_stepping[i] = false
		_slip[i] = Vector3.ZERO
		_was[i] = Vector3.INF
		_clear[i] = 0.0
		_floor[i] = INF
	_stride = stride


func _process_modification_with_delta(delta: float) -> void:
	var skel := get_skeleton()
	if skel == null or not ground.is_valid():
		return
	var to_world := skel.global_transform
	var to_skel := to_world.affine_inverse()
	var k := minf(1.0, RATE * delta)
	_stride = lerpf(_stride, stride, 1.0 - exp(-STRIDE_RATE * delta))
	var short := [Vector3.ZERO, Vector3.ZERO]  # in the skeleton's axes
	for i in 2:
		var toes := skel.get_bone_global_pose(_bones[i][3]).origin
		short[i] = Vector3.RIGHT * (_stride - 1.0) * (toes.x - skel.get_bone_global_rest(_bones[i][3]).origin.x)  # X: ahead of him
		_hold(i, toes + short[i], to_world, delta)
	# Ground under each foot (the middle of the sole), against the ground under the body.
	var want := [0.0, 0.0]
	var tilt := [Quaternion.IDENTITY, Quaternion.IDENTITY]
	for i in 2:
		var ids: Array = _bones[i]
		var ankle: Vector3 = to_world * (skel.get_bone_global_pose(ids[2]).origin + short[i]) + _slip[i]
		var toes: Vector3 = to_world * (skel.get_bone_global_pose(ids[3]).origin + short[i]) + _slip[i]
		var on := _under(ankle, toes)
		var come := Vector3.ZERO
		if on.w > body_y + 0.01:
			var thigh := to_world * skel.get_bone_global_pose(ids[0]).origin
			var most: float = thigh.y + _drop - UNDER_HIP * to_world.basis.get_scale().y - (ankle.y - body_y) - _clear[i]
			var down := Vector3(on.x, 0.0, on.z).normalized()
			var way := down * maxf(0.0, down.dot(to_world.origin - ankle))
			var t := 0.0
			while on.w > most and t < 1.0:
				t += COMES_IN
				come = way * t
				on = _under(ankle + come, toes + come)
		_in[i] = (_in[i] as Vector3).lerp(come, k)
		on = _under(ankle + _in[i], toes + _in[i])
		want[i] = clampf(on.w - body_y, -MAX_LIFT, MAX_LIFT)
		tilt[i] = Quaternion(Vector3.UP, Vector3(on.x, on.y, on.z))
	for i in 2:
		var under: float = body_y + want[i]
		_floor[i] = lerpf(_floor[i], under, k) if absf(_floor[i] - under) < MAX_LIFT else under
		_lift[i] = clampf(_floor[i] - body_y, -MAX_LIFT, MAX_LIFT)
		_tilt[i] = _tilt[i].slerp(tilt[i], k)
		_clear_ground(i, _lift[i] - want[i], to_world, delta)
	_drop = lerpf(_drop, clampf(minf(minf(want[0], want[1]), 0.0), -MAX_HIP_DROP, 0.0), k)

	if perch.is_finite() and (_up == 0.0 or perch_leg == _perched_leg):
		_perched = perch
		_perched_leg = perch_leg
		_up = move_toward(_up, 1.0, PERCH_RATE * delta)
	else:
		_up = move_toward(_up, 0.0, (3.0 if holds else 1.0) * PERCH_RATE * delta)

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
		var knee := 0.0
		var own := (turned_from_rest(skel, ids[1]).inverse() * turned_from_rest(skel, ids[2])).get_angle()
		var toe := skel.get_bone_global_pose(ids[3]).origin - foot.origin
		var target: Vector3 = foot.origin + short[i] + up * (_lift[i] + _clear[i]) + to_skel.basis * (_slip[i] + _in[i])
		# The clip may have it higher than that behind him, not where it was brought in under his hip.
		var top: float = skel.get_bone_global_pose(ids[0]).origin.y - UNDER_HIP
		target.y = minf(target.y, lerpf(maxf(foot.origin.y, top), top, smoothstep(0.0, 0.04, (_in[i] as Vector3).length())))
		if i == _perched_leg and _up > 0.0:
			var t := smoothstep(0.0, 1.0, _up)
			var out := (1.0 if i == 0 else -1.0) * t * PERCH_OUT
			knee = out
			var turned := Basis(Vector3.UP, deg_to_rad(out))
			foot.basis = turned * foot.basis
			var ankle := to_world * target
			var ahead := (to_world.basis * (turned * toe)) * Vector3(0.5, 0.0, 0.5)
			var there: Vector3 = _perched - ahead + Vector3.UP * (ankle.y - body_y - _clear[i])
			target = to_skel * (ankle.lerp(there, t) + Vector3.UP * PERCH_OVER * sin(PI * t))
			target.y = minf(target.y, top + UNDER_HIP / 2.0)  # his knee has nowhere to go over that
		solve(skel, ids[0], ids[1], ids[2], target, knee)
		# The foot keeps the clip's orientation in the world, tilted with the ground.
		var world_rot := Basis(_tilt[i]) * (to_world.basis.orthonormalized() * foot.basis.orthonormalized())
		var placed := skel.get_bone_global_pose(ids[2])
		var scale := foot.basis.get_scale()
		placed.basis = (to_skel.basis.orthonormalized() * world_rot).scaled_local(scale)
		skel.set_bone_global_pose(ids[2], placed)
		if (_tilt[i] as Quaternion).get_angle() > 0.02:
			placed.basis = _toes_out(i, placed, skel.get_bone_global_pose(ids[3]).origin, to_world) * placed.basis
			skel.set_bone_global_pose(ids[2], placed)
		var shin := turned_from_rest(skel, ids[1])
		var ankle := shin.inverse() * turned_from_rest(skel, ids[2])
		var most := maxf(deg_to_rad(ANKLE_TURNS), minf(own, TAU - own))
		var angle := Quaternion.IDENTITY.angle_to(ankle)
		if angle > most:
			var back := shin * Quaternion.IDENTITY.slerp(ankle, most / angle) * (shin * ankle).inverse()
			placed.basis = Basis(back) * placed.basis
			skel.set_bone_global_pose(ids[2], placed)
		soles[i] = [to_world * placed.origin, to_world * skel.get_bone_global_pose(ids[3]).origin]


## The ground under a foot, its ankle and toes there in the clip: the way it faces (x, y, z), and the height (w)
## the ankle has to go by for all of the foot, tilted with the ground about its ankle, to be over it.
func _under(ankle: Vector3, toes: Vector3) -> Vector4:
	# No walking surface found (over a wall or a drop) gives back the height near which it is looked for: no change there.
	var mid := (ankle + toes) / 2.0
	if tread.is_valid():
		var back: float = tread.call(ankle.x, ankle.z, body_y)
		var fore: float = tread.call(toes.x, toes.z, body_y)
		if not (is_nan(back) and is_nan(fore)):
			back = ground.call(ankle.x, ankle.z, body_y) if is_nan(back) else back
			fore = ground.call(toes.x, toes.z, body_y) if is_nan(fore) else fore
			return Vector4(0.0, 1.0, 0.0, maxf(back, fore))
	var h: float = ground.call(mid.x, mid.z, body_y)
	var e := 0.12
	var gx: float = clampf((ground.call(mid.x + e, mid.z, h) - ground.call(mid.x - e, mid.z, h)) / (2.0 * e), -1.0, 1.0)
	var gz: float = clampf((ground.call(mid.x, mid.z + e, h) - ground.call(mid.x, mid.z - e, h)) / (2.0 * e), -1.0, 1.0)
	var n := Vector3(-gx, 1.0, -gz).normalized()
	var heel: float = ground.call(ankle.x, ankle.z, body_y)
	var tip: float = ground.call(toes.x, toes.z, body_y) - gx * (toes.x - ankle.x) - gz * (toes.z - ankle.z)
	# As far from a slope as from the flat, across it: higher over it.
	return Vector4(n.x, n.y, n.z, maxf(heel, tip) + (ankle.y - body_y) * (1.0 / n.y - 1.0)
		+ maxf(_low(ankle, LOW_UNDER), maxf(_low(mid, LOW_UNDER), _low(toes, LOW_UNDER))))


func _low(at: Vector3, wide: float) -> float:
	return low.call(at, wide) if low.is_valid() else 0.0


## What turns foot `i`, as it is `placed`, up about its ankle until its toes at `toes` are out of the slope, flat on it
## at most: the clip points them down as it lifts the heel, and the slope tilts that further.
func _toes_out(i: int, placed: Transform3D, toes: Vector3, to_world: Transform3D) -> Basis:
	var skel := get_skeleton()
	var foot := toes - placed.origin
	var n := (to_world.basis.inverse() * (Basis(_tilt[i]) * Vector3.UP)).normalized()
	var rest: Vector3 = skel.get_bone_global_rest(_bones[i][3]).origin - skel.get_bone_global_rest(_bones[i][2]).origin
	var ahead: Vector3 = (_ahead[i] as Vector3).slide(n).normalized()
	var flat := ahead * Vector2(rest.x, rest.z).length() + n * rest.y
	var up := Quaternion(foot.normalized(), flat.normalized())
	var share := 0.0
	while share < 1.0:
		var at := to_world * (placed.origin + Quaternion.IDENTITY.slerp(up, share) * foot)
		var on: float = tread.call(at.x, at.z, body_y) if tread.is_valid() else NAN
		if at.y >= (ground.call(at.x, at.z, body_y) if is_nan(on) else on) + _stand[i] * to_world.basis.get_scale().y:
			break
		share += 0.2
	return Basis(Quaternion.IDENTITY.slerp(up, minf(share, 1.0)))


## Foot `i`'s toes at `toes` in the clip: held where they came down, or let go.
func _hold(i: int, toes: Vector3, to_world: Transform3D, delta: float) -> void:
	var forward: float = (toes - _toes[i]).dot(_ahead[i])
	_toes[i] = toes
	_stepping[i] = _stepping[i] and _slip[i].length() > STEPPED
	if _stepping[i] or not holds or toes.y > _stand[i] + DOWN or forward > FORWARD:
		_held[i] = false
		# None left once the foot is up: under his hip, it would throw the leg out sideways.
		_slip[i] = (_slip[i] * exp(-HOLD_EASE * delta)).limit_length(HOLD_REACH * maxf(0.0, 1.0 - (toes.y - _stand[i]) / LET_GO))
		return
	var at := to_world * toes
	if not _held[i]:
		_held[i] = true
		_spot[i] = at + _slip[i]
	var off: Vector3 = _spot[i] - at
	_slip[i] = Vector3(off.x, 0.0, off.z).limit_length(HOLD_REACH)
	_spot[i] = at + _slip[i]
	if Vector2(off.x, off.z).length() >= HOLD_REACH:
		_stepping[i] = true
		_held[i] = false


## Lifts foot `i` while it goes over the ground, which it is `over` already (its offset lags on a slope; metres).
func _clear_ground(i: int, over: float, to_world: Transform3D, delta: float) -> void:
	var at: Vector3 = to_world * (_toes[i] as Vector3) + _slip[i] + _in[i]
	var went := Vector2(at.x - _was[i].x, at.z - _was[i].z).length() if _was[i].is_finite() else 0.0
	_was[i] = at
	if delta <= 0.0:
		return
	var want := 0.0
	if steps:
		var up: float = (_toes[i].y - _stand[i]) * to_world.basis.get_scale().y
		var clear := CLEAR + maxf(0.0, _low(at, LOW_AHEAD) - _low(at, LOW_UNDER))
		want = maxf(0.0, clear * smoothstep(GOES.x, GOES.y, went / delta) - maxf(up, 0.0) - over)
	_clear[i] = move_toward(_clear[i], want, (CLEAR_UP if want > _clear[i] else maxf(CLEAR_DOWN, LOW_DOWN * _clear[i])) * delta)


## The most a knee folds, and an ankle turns from the shin unless the clip has it turned more (degrees).
const KNEE_FOLDS := 142.0
const ANKLE_TURNS := 80.0


## How far bone `b` is turned from its rest, in the skeleton's axes.
static func turned_from_rest(skel: Skeleton3D, b: int) -> Quaternion:
	return (skel.get_bone_global_pose(b).basis.orthonormalized()
		* skel.get_bone_global_rest(b).basis.orthonormalized().inverse()).get_rotation_quaternion()


## Turns thigh and calf so the ankle reaches `target` (as near as the leg allows), the knee
## a hinge: it bends about the thigh's own axis only, turned out by `out` (degrees), and forwards. Not in the
## plane the leg is in: standing, it is so straight that its knee is a little behind.
static func solve(skel: Skeleton3D, thigh: int, calf: int, foot: int, target: Vector3,
		out := 0.0) -> void:
	if out != 0.0:  # turned in the hip, with all the leg
		var pose := skel.get_bone_global_pose(thigh)
		pose.basis = Basis(Vector3.UP, deg_to_rad(out)) * pose.basis
		skel.set_bone_global_pose(thigh, pose)
	var a := skel.get_bone_global_pose(thigh).origin
	var b := skel.get_bone_global_pose(calf).origin
	var c := skel.get_bone_global_pose(foot).origin
	var l1 := a.distance_to(b)
	var l2 := b.distance_to(c)
	var to := target - a
	var folded := sqrt(l1 * l1 + l2 * l2 + 2.0 * l1 * l2 * cos(deg_to_rad(KNEE_FOLDS)))
	var d := clampf(to.length(), folded, l1 + l2 - 1e-4)
	var dir := to.normalized()
	var hinge := turned_from_rest(skel, thigh) * Vector3.BACK  # Z: to his right
	var bend := hinge.cross(dir)
	if bend.length() < 1e-5:
		bend = (b - a).cross(Vector3.RIGHT)
	bend = bend.normalized()
	var along := (l1 * l1 - l2 * l2 + d * d) / (2.0 * d)
	var knee := a + dir * along + bend * sqrt(maxf(0.0, l1 * l1 - along * along))
	_aim(skel, thigh, b - a, knee - a)
	var b2 := skel.get_bone_global_pose(calf).origin
	var c2 := skel.get_bone_global_pose(foot).origin
	_aim(skel, calf, c2 - b2, a + dir * d - b2)


## Arm `ids` (shoulder, elbow, hand) reaches `to`, its elbow on the side it is on, folded no closer than `folds` and straight but for `slack`.
static func bend_arm(skel: Skeleton3D, ids: Array, to: Vector3, folds := 0.001, slack := 0.001) -> void:
	var at := ids.map(func(b: int) -> Vector3: return skel.get_bone_global_pose(b).origin)
	var upper: float = at[0].distance_to(at[1])
	var fore: float = at[1].distance_to(at[2])
	var way: Vector3 = to - at[0]
	var far := clampf(way.length(), absf(upper - fore) + folds, upper + fore - slack)
	way = way.normalized()
	var pole: Vector3 = (at[1] - at[0]).slide(way).normalized()
	var along := (upper * upper - fore * fore + far * far) / (2.0 * far)
	var elbow: Vector3 = at[0] + way * along + pole * sqrt(maxf(upper * upper - along * along, 0.0))
	_aim(skel, ids[0], at[1] - at[0], elbow - at[0])
	var bent := skel.get_bone_global_pose(ids[1]).origin
	_aim(skel, ids[1], skel.get_bone_global_pose(ids[2]).origin - bent, at[0] + way * far - bent)


static func _aim(skel: Skeleton3D, bone: int, from: Vector3, to: Vector3) -> void:
	if from.length() < 1e-6 or to.length() < 1e-6:
		return
	var pose := skel.get_bone_global_pose(bone)
	var q := Quaternion(from.normalized(), to.normalized())
	pose.basis = Basis(q) * pose.basis
	skel.set_bone_global_pose(bone, pose)
