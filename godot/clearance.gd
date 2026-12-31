extends SkeletonModifier3D
## Keeps what a dwarf holds in his arms, and his hands, out of the ground, once the clips, his gestures and his feet have posed him: going up a
## flight of stairs his arms were in the next treads, and climbing or turning by a wall his hands were in the rock. The load is lifted over the
## slope before him, both hands with it (up a stair it is on his shoulder); then a hand that is still in a block is brought out of it by the shortest way. All of it eased, by
## game time (`advance`).

const Gestures := preload("res://gestures.gd")
const FootPlacement := preload("res://foot_placement.gd")
## How far over the treads the load is carried, how high the front of a tread is over the slope his feet go by, and the most it is lifted (metres).
const OVER := 0.03
const TREAD := 0.125
const MOST := 0.1
## How far out of the rock a hand is brought.
const ROOM := 0.03
## Rates, per second.
const LIFT_EASE := 12.0
const HAND_EASE := 18.0
const FINGERS := ["R_Mid3", "L_Mid3"]

## Off while he lies down, digs or is on a ladder.
var on := true
## The height of his feet in the world, and how much lower than that he is drawn (TerrierView.drawn_height).
var feet_y := 0.0
var drawn_low := 0.0
## What he holds against his belly, null for nothing.
var load: MeshInstance3D
var _sim: TerrierSim
var _gestures: Gestures
var _delta := 0.0
var _stone_bone := -1  # what he holds against his belly hangs on it
var _finger_bones: Array[int] = [-1, -1]  # FINGERS'
## Metres.
var _lift := 0.0
var _out := [Vector3.ZERO, Vector3.ZERO]


func _init(sim: TerrierSim, gestures: Gestures) -> void:
	_sim = sim
	_gestures = gestures


func _ready() -> void:
	var skel := get_skeleton()
	_stone_bone = skel.find_bone(Gestures.ITEM_BONES["stone"])
	for i in 2:
		_finger_bones[i] = skel.find_bone(FINGERS[i])


func advance(delta: float) -> void:
	_delta += delta


func _process_modification() -> void:
	var skel := get_skeleton()
	if skel == null or _gestures._arms.is_empty():
		return
	var delta := _delta
	_delta = 0.0
	var to_world := skel.global_transform
	var size := to_world.basis.get_scale().x
	var by_world := to_world.basis.orthonormalized()
	var need := 0.0
	if on and load != null:
		var box := load.get_aabb()
		var wide := minf(box.size.x, box.size.z) * 0.5 * load.global_basis.get_scale().x
		var at := to_world * skel.get_bone_global_pose(_stone_bone).origin
		at.y -= drawn_low + 0.5 * box.size.y * load.global_basis.get_scale().y - load.position.y
		var ahead := (by_world * Vector3.RIGHT * Vector3(1, 0, 1)).normalized()
		for far: float in [0.0, 1.0]:
			var under := at + ahead * wide * far
			var cell := Vector3i(Vector3(under.x, _sim.ground_height(under.x, under.z, feet_y) - 0.001, under.z).floor())
			if _sim.ramp_at(cell) != Vector3i.ZERO:
				need = maxf(need, _sim.ground_height(under.x, under.z, feet_y) + TREAD + OVER - under.y)
			else:  # a winding stair's treads
				var way: Vector3 = _sim.way_out(under, OVER)
				if way.x == 0.0 and way.z == 0.0:
					need = maxf(need, way.y)
	_lift = lerpf(_lift, minf(need, MOST), 1.0 - exp(-LIFT_EASE * delta))
	if _lift > 0.001:
		var up := Vector3.UP * _lift / size
		var held := skel.get_bone_global_pose(_stone_bone)
		held.origin += up
		skel.set_bone_global_pose(_stone_bone, held)
		for i in 2:
			_move(skel, i, up * _gestures._hold[i])
	for i in 2:
		var out := Vector3.ZERO
		if on:
			for b: int in [_gestures._arms[i][2], _finger_bones[i]]:
				var way: Vector3 = _sim.way_out(to_world * skel.get_bone_global_pose(b).origin - Vector3.UP * drawn_low, ROOM)
				if way.length_squared() > out.length_squared():
					out = way
		_out[i] = (_out[i] as Vector3).lerp(out, 1.0 - exp(-HAND_EASE * delta))
		if (_out[i] as Vector3).length() > 0.002:
			_move(skel, i, by_world.inverse() * _out[i] / size)


## Hand `i` moved `by` (the skeleton's units), turned as it was, its elbow on the side it is on.
func _move(skel: Skeleton3D, i: int, by: Vector3) -> void:
	var ids: Array = _gestures._arms[i]
	var at := ids.map(func(b: int) -> Vector3: return skel.get_bone_global_pose(b).origin)
	var hand: Transform3D = skel.get_bone_global_pose(ids[2])
	var upper: float = at[0].distance_to(at[1])
	var fore: float = at[1].distance_to(at[2])
	var way: Vector3 = at[2] + by - at[0]
	var far := clampf(way.length(), absf(upper - fore) + 0.01, upper + fore - 0.002)
	var along := way.normalized()
	var pole: Vector3 = at[1] - at[0]
	pole = (pole - along * pole.dot(along)).normalized()
	var ahead := (upper * upper - fore * fore + far * far) / (2.0 * far)
	var joint: Vector3 = at[0] + along * ahead + pole * sqrt(maxf(upper * upper - ahead * ahead, 0.0))
	FootPlacement._aim(skel, ids[0], at[1] - at[0], joint - at[0])
	var elbow := skel.get_bone_global_pose(ids[1]).origin
	FootPlacement._aim(skel, ids[1], skel.get_bone_global_pose(ids[2]).origin - elbow, at[0] + along * far - elbow)
	hand.origin = skel.get_bone_global_pose(ids[2]).origin
	skel.set_bone_global_pose(ids[2], hand)
