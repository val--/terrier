class_name WorkMarks
extends Node3D
## In 3D, the block each dwarf is digging, and the one he has taken and is on his way to: a box over all that hides it (work_box.gdshader), beating, in one light tone, the orders' orange
## lit up; the one only taken comes and goes altogether: the work is under way before the first stroke. One over the shown level, a room's upper block, cut away there, is a frame on the floor under it: its box hung in the air.
## (In each dwarf's colour, nobody knew what they were.)

const GameSpeed := preload("res://game_speed.gd")
const OrderBoxes := preload("res://order_boxes.gd")

## Beats a second, on the player's time: they go on while the game is paused, when he looks for them.
const BEAT := 1.1
## How far out of the block its box stands, and how thick the frame on the floor is.
const OUT := 0.03
const FLAT := 0.05
const TINT := Color("ffd27a")

var _box := BoxMesh.new()
## By dwarf.
var _marks: Array[MeshInstance3D] = []


func _init() -> void:
	_box.material = ShaderMaterial.new()
	_box.material.shader = preload("res://work_box.gdshader")
	_box.material.set_shader_parameter("tint", TINT)


## Follows the dwarves of `sim`, drawn by `world` with `level` shown (-1: the whole world).
func follow(sim: TerrierSim, world: TerrierView, level: int) -> void:
	while _marks.size() < sim.dwarf_count():
		var mark := MeshInstance3D.new()
		mark.mesh = _box
		mark.sorting_offset = OrderBoxes.UNDER
		mark.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(mark)
		_marks.append(mark)
	_box.material.set_shader_parameter("beat", 0.5 - 0.5 * cos(GameSpeed.usec() / 1e6 * BEAT * TAU))
	for i in _marks.size():
		var target: Array = sim.dwarf_target(i) if i < sim.dwarf_count() else []
		# A block under the floor shown is not to be seen; one of the floor itself, dug from above, is.
		_marks[i].visible = not target.is_empty() and (level < 0 or target[0].y >= level - 1)
		# Nor one deep under the land seen from outdoors: a box on the grass, over nothing one sees. The way down to it is marked (room_view.gd _mark_sites).
		if _marks[i].visible and level < 0 and not world.is_model():
			_marks[i].visible = target[0].y + 1 >= sim.column_tops(target[0].x, target[0].z).x
		if not _marks[i].visible:
			continue
		_marks[i].set_instance_shader_parameter("taken", 0.0 if sim.dwarf_activity(i) == "digging" else 1.0)
		var block := Vector3(target[0])
		if level >= 0 and target[0].y > level:
			var foot := Vector3(block.x, world.drawn_height(level), block.z)
			_lay(_marks[i], foot, foot + Vector3(1.0, FLAT, 1.0))
			continue
		_lay(_marks[i], Vector3(block.x, world.drawn_height(block.y), block.z) - Vector3.ONE * OUT,
			Vector3(block.x + 1.0, world.drawn_height(block.y + 1.0), block.z + 1.0) + Vector3.ONE * OUT)


func _lay(part: MeshInstance3D, low: Vector3, high: Vector3) -> void:
	part.position = (low + high) / 2.0
	part.scale = high - low
