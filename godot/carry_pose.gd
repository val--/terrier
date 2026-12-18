extends SkeletonModifier3D
## Holds the dwarf's upper body in a carry clip's pose over whatever clip plays (walk, idle, the
## ramps), so a hauler holds what he carries while his legs keep walking: a stone or a log on his
## right shoulder, his right fist holding it. The clips are held poses built by
## tools/blender/build_dwarf.py; only the bones under `roots` (the roots included) take them, the
## rest (hips, legs, head, the left arm's swing) stays the playing clip's. Fades in and out over `blend`
## seconds (SkeletonModifier3D.influence), so the arms come up to the item at pickup and fall
## back into the walk's swing at drop. Added before foot placement, which then moves the legs.

## Seconds to blend the pose in or out.
var blend := 0.2

var _player: AnimationPlayer
## The held pose: [[bone, rotation track], ...] of `_anim`; empty for none.
var _anim: Animation
var _bones := []
var _want := false


## `player` holds the carry clips (the model's AnimationPlayer).
func _init(player: AnimationPlayer) -> void:
	_player = player
	influence = 0.0


## Starts holding the pose of `clip` on the bones under `roots`, or with an empty `clip` lets go
## (the last pose fades out); with `snap`, at once, no blend (the dwarf was not shown before).
func hold(clip: String, roots: Array, snap := false) -> void:
	_want = not clip.is_empty()
	if snap:
		influence = 1.0 if _want else 0.0
	if not _want or _anim == _player.get_animation(clip):
		return
	_anim = _player.get_animation(clip)
	var tracks := {}
	for t in _anim.get_track_count():
		if _anim.track_get_type(t) == Animation.TYPE_ROTATION_3D:
			tracks[_anim.track_get_path(t).get_concatenated_subnames()] = t
	var skel := get_skeleton()
	_bones.clear()
	for b in skel.get_bone_count():
		var up := b
		while up >= 0 and skel.get_bone_name(up) not in roots:
			up = skel.get_bone_parent(up)
		if up >= 0 and tracks.has(skel.get_bone_name(b)):
			_bones.append([b, tracks[skel.get_bone_name(b)]])
	assert(_bones.size() >= roots.size(), "carry pose: %s keys too few bones under %s" % [clip, roots])


func _process(delta: float) -> void:
	influence = move_toward(influence, 1.0 if _want else 0.0, delta / blend)


func _process_modification() -> void:
	if _anim == null or influence <= 0.0:
		return
	var skel := get_skeleton()
	for bt in _bones:
		skel.set_bone_pose_rotation(bt[0], _anim.rotation_track_interpolate(bt[1], 0.0))
