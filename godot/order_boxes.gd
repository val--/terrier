extends MultiMeshInstance3D
## The plain boxes of the orders' markers, all drawn at once (order_markers.gd): one draw and its see-through pass however many blocks are ordered,
## where each marker was two. A marker keeps its place, its size and whether it shows, and draws nothing itself. They are all of one orange, so
## in what order they are drawn is not seen.

## Before the other translucent things: what is not of their orange, a ladder to come, lies over them.
const FIRST := -1000.0
## But after the mark of the block a dwarf digs and the rooms' outlines: the orange edges show over them.
const UNDER := FIRST * 2.0
## And after the cracks and the flash of the block he strikes (dig_feel.gd), which lie over its mark: under it they were lost.
const STRUCK := FIRST * 1.5

## The markers drawn, each at its instance's place, and that place by marker.
var _held: Array[MeshInstance3D] = []
var _places := {}


func _init(box: Mesh, across: Vector3) -> void:
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	custom_aabb = AABB(Vector3.ZERO, across)
	sorting_offset = FIRST
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_custom_data = true
	multimesh.mesh = box


## Draws `marker` as it is now, one with the boxes round it that its "joined" says (order_box.gdshader).
func put(marker: MeshInstance3D) -> void:
	if marker.is_queued_for_deletion():
		return
	if not _places.has(marker):
		_places[marker] = _held.size()
		_held.append(marker)
		marker.layers = 0
		if _held.size() > multimesh.instance_count:
			multimesh.instance_count = maxi(64, _held.size() * 2)  # empties it
			for held in _held:
				_write(held)
		multimesh.visible_instance_count = _held.size()
	_write(marker)


func drop(marker: MeshInstance3D) -> void:
	if not _places.has(marker):
		return
	var place: int = _places[marker]
	_places.erase(marker)
	var last: MeshInstance3D = _held.pop_back()
	if last != marker:
		_held[place] = last
		_places[last] = place
		_write(last)
	multimesh.visible_instance_count = _held.size()


func clear() -> void:
	_held.clear()
	_places.clear()
	multimesh.visible_instance_count = 0


## What is drawn of `marker`, for the checks: where, and how it is joined.
func drawn(marker: MeshInstance3D) -> Array:
	var place: int = _places.get(marker, -1)
	return [] if place < 0 else [multimesh.get_instance_transform(place), multimesh.get_instance_custom_data(place)]


func _write(marker: MeshInstance3D) -> void:
	var place: int = _places[marker]
	multimesh.set_instance_transform(place, marker.transform if marker.visible else Transform3D(Basis.from_scale(Vector3.ZERO), marker.position))
	multimesh.set_instance_custom_data(place, marker.get_meta("joined", Color(0, 0, 0, 0)))
