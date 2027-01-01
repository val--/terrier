extends Node3D
## A dwarf as tall as they are, standing still on the floor of the room laid out in the planning view, for scale: nobody of the colony, so pale all
## over (room_ghost.gdshader). Built the first time one is wanted.

const DwarfRig := preload("res://creator/dwarf_rig.gd")
const DwarfLooks := preload("res://dwarf_looks.gd")
const DwarfView := preload("res://dwarf_view.gd")

var _rig: DwarfRig
## His cell; none: Vector3i.MIN.
var cell := Vector3i.MIN


## Each frame: in the room `room` (room_layout.gd _check_room; empty: none), turned to the camera, which looks towards `ahead`.
func follow(room: Dictionary, ahead: Vector3) -> void:
	cell = place_in(room)
	visible = cell != Vector3i.MIN
	if not visible:
		return
	if _rig == null and not _build():
		return
	position = Vector3(cell) + Vector3(0.5, 0.0, 0.5)
	rotation.y = atan2(-ahead.x, -ahead.z) + 0.35


## The cell of its floor nearest its middle with no ladder, stairs or landing on it; Vector3i.MIN when there is none, or it is too low for him.
static func place_in(room: Dictionary) -> Vector3i:
	if room.is_empty() or room.has("stairs") or room.well or room.high.y <= room.low.y:
		return Vector3i.MIN
	var taken := {}
	var ways: Array = room.way + room.entry + room.landings
	for more: Dictionary in room.more:
		ways += more.way
	if room.access == "spiral" and not room.way.is_empty():  # all four of its cells
		for i in 4:
			taken[Vector2i(room.foot.x + i % 2, room.foot.z + i / 2)] = true
	for block: Vector3i in ways:
		if block.y <= room.low.y + 1:  # over his head he stands under it
			taken[Vector2i(block.x, block.z)] = true
	var middle := Vector2(room.low.x + room.high.x, room.low.z + room.high.z) / 2.0
	var best := Vector3i.MIN
	var least := INF
	for x in range(room.low.x, room.high.x + 1):
		for z in range(room.low.z, room.high.z + 1):
			var far := Vector2(x, z).distance_squared_to(middle)
			if far < least and not taken.has(Vector2i(x, z)):
				least = far
				best = Vector3i(x, room.low.y, z)
	return best


func _build() -> bool:
	var base := DwarfLooks.base()
	_rig = DwarfRig.new()
	_rig.in_game = true
	add_child(_rig)
	if base.is_empty() or not _rig.build(base):
		return false
	DwarfLooks.dress(_rig, DwarfLooks.roll(0, 0))
	_rig.feet.active = false
	_rig.pose("idle", 0.0)
	_rig.scale = Vector3.ONE * DwarfView.SIZE
	var pale := ShaderMaterial.new()
	pale.shader = preload("res://room_ghost.gdshader")
	for mesh: GeometryInstance3D in find_children("*", "GeometryInstance3D", true, false):
		mesh.material_override = pale
		mesh.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		mesh.extra_cull_margin = 4.0
	return true
