extends SkeletonModifier3D
## Probe only (dwarf variants study, assets/concept/dwarf-variants/ETUDE.md): changes the
## dwarf's build on top of any clip, without touching the clips. Put it on the skeleton before
## foot placement, so that the feet are planted on the changed legs.
##
## Every clip keys every bone's position, rotation and scale (or the import dropped the constant
## tracks and the rest stays), so a changed rest would be overwritten: the change is made here,
## after the clip, each frame.
##
## - `scales`: bone -> uniform factor. The bone and the mesh it carries grow; its children are
##   counter-scaled and put back where they were, so only that part grows (a belly, a head).
## - `lengths`: bone -> factor on the bone's offset from its parent (a longer upper arm moves the
##   elbow, a wider shoulder moves the upper arm out along the clavicle).
## - `legs`: factor on every offset down both legs (thigh to ankle, twist bones included, not
##   the foot). The clips key the hips at an absolute height, so shorter legs would leave the
##   feet in the air: the hips come down by the rest leg's change in height.

var scales := {}
var lengths := {}
var legs := 1.0

var _scale_ids := {}  # bone index -> factor
var _child_ids := {}  # bone index -> [children indices]
var _length_ids := {}
var _hip := -1
var _hip_drop := 0.0  # skeleton units, along the skeleton's up


func _ready() -> void:
	var skel := get_skeleton()
	for b in scales:
		var i := skel.find_bone(b)
		assert(i >= 0, "body shape: no bone %s" % b)
		_scale_ids[i] = scales[b]
		_child_ids[i] = Array(skel.get_bone_children(i))
	for b in lengths:
		var i := skel.find_bone(b)
		assert(i >= 0, "body shape: no bone %s" % b)
		_length_ids[i] = lengths[b]
	if not is_equal_approx(legs, 1.0):
		for side in ["L_", "R_"]:
			var thigh := skel.find_bone(side + "Thigh")
			var foot := skel.find_bone(side + "Foot")
			assert(thigh >= 0 and foot >= 0, "body shape: no %s leg" % side)
			for i in _descendants(skel, thigh):
				if i != thigh and skel.get_bone_parent(i) != foot and i != skel.find_bone(side + "ToeBase"):
					_length_ids[i] = _length_ids.get(i, 1.0) * legs
		var up := Vector3.UP  # skeleton space: the GLB is Y up and the skeleton unrotated in the model
		var thigh := skel.get_bone_global_rest(skel.find_bone("L_Thigh")).origin
		var ankle := skel.get_bone_global_rest(skel.find_bone("L_Foot")).origin
		_hip_drop = (1.0 - legs) * (thigh - ankle).dot(up)
		_hip = skel.find_bone("Hip")


func _descendants(skel: Skeleton3D, i: int) -> Array:
	var out := [i]
	for c in skel.get_bone_children(i):
		out.append_array(_descendants(skel, c))
	return out


## The skeleton-space pose of every bone with this build applied, computed from the clip's
## current local poses (the same change as `_process_modification_with_delta`). For measuring:
## outside the modifier pass, the skeleton gives the poses without the modifiers.
func shaped_global_poses(skel: Skeleton3D) -> Array:
	var n := skel.get_bone_count()
	var pos := []
	var rot := []
	var scl := []
	for i in n:
		pos.append(skel.get_bone_pose_position(i))
		rot.append(skel.get_bone_pose_rotation(i))
		scl.append(skel.get_bone_pose_scale(i))
	for i in _scale_ids:
		var k: float = _scale_ids[i]
		scl[i] *= k
		for c in _child_ids[i]:
			scl[c] /= k
			pos[c] /= k
	for i in _length_ids:
		pos[i] *= _length_ids[i]
	var out := []
	out.resize(n)
	for i in n:
		_global(skel, i, pos, rot, scl, out)
	return out


func _global(skel: Skeleton3D, i: int, pos: Array, rot: Array, scl: Array, out: Array) -> Transform3D:
	if out[i] != null:
		return out[i]
	var local := Transform3D(Basis(rot[i] as Quaternion) * Basis.from_scale(scl[i]), pos[i])
	var p := skel.get_bone_parent(i)
	var g := local if p < 0 else _global(skel, p, pos, rot, scl, out) * local
	if i == _hip and _hip_drop != 0.0:
		g.origin -= Vector3.UP * _hip_drop
	out[i] = g
	return g


func _process_modification_with_delta(_delta: float) -> void:
	var skel := get_skeleton()
	if skel == null:
		return
	for i in _scale_ids:
		var k: float = _scale_ids[i]
		skel.set_bone_pose_scale(i, skel.get_bone_pose_scale(i) * k)
		for c in _child_ids[i]:
			skel.set_bone_pose_scale(c, skel.get_bone_pose_scale(c) / k)
			skel.set_bone_pose_position(c, skel.get_bone_pose_position(c) / k)
	for i in _length_ids:
		skel.set_bone_pose_position(i, skel.get_bone_pose_position(i) * _length_ids[i])
	if _hip >= 0 and _hip_drop != 0.0:
		var hip := skel.get_bone_global_pose(_hip)
		hip.origin -= Vector3.UP * _hip_drop
		skel.set_bone_global_pose(_hip, hip)
