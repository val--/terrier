class_name WorkMarks
extends Node3D
## In 3D, the block each dwarf works on: a box in his colour (work_box.gdshader), beating; or the one he has taken and goes to: the
## corners of its top only, still (all of them boxes, none stood out), and nothing for one over the level: they hung in the air. Over the shown level, where a room's upper
## blocks are cut away, a thread runs from one worked on down to its cell on the floor, which tells where it is.

## Beats a second, on the player's time: they go on while the game is paused, when he looks for them.
const BEAT := 1.1
## How far out of the block its box stands, and how thick the thread and the frame on the floor are.
const OUT := 0.03
const THREAD := 0.05

var _box := BoxMesh.new()
## By dwarf: [the box, the thread, the frame on the floor].
var _marks: Array[Array] = []


func _init() -> void:
	_box.material = ShaderMaterial.new()
	_box.material.shader = preload("res://work_box.gdshader")


## Follows the dwarves of `sim`, drawn by `world` with `level` shown (-1: the whole world).
func follow(sim: TerrierSim, world: TerrierView, level: int) -> void:
	while _marks.size() < sim.dwarf_count():
		_marks.append(range(3).map(func(_i): return _part(TerrierSlice.dwarf_color(_marks.size()))))
	var beat := 0.5 - 0.5 * cos(Time.get_ticks_msec() / 1000.0 * BEAT * TAU)
	for i in _marks.size():
		var target: Array = sim.dwarf_target(i) if i < sim.dwarf_count() else []
		# A block under the floor shown is not to be seen; one of the floor itself, dug from above, is.
		var shown: bool = not target.is_empty() and (level < 0 or target[0].y >= level - 1)
		var over: bool = shown and level >= 0 and target[0].y > level
		var worked: bool = shown and sim.dwarf_activity(i) == "digging"
		shown = worked or shown and not over
		_marks[i][0].visible = shown
		_marks[i][1].visible = over and worked
		_marks[i][2].visible = over and worked
		if not shown:
			continue
		for part: MeshInstance3D in _marks[i]:
			part.set_instance_shader_parameter("strong", lerpf(0.25, 1.0, beat) if worked else 0.0)
		var block := Vector3(target[0])
		var low: float = world.drawn_height(block.y)
		var high: float = world.drawn_height(block.y + 1.0)
		_lay(_marks[i][0], Vector3(block.x, low, block.z) - Vector3.ONE * OUT, Vector3(block.x + 1.0, high, block.z + 1.0) + Vector3.ONE * OUT)
		if over:
			var foot := Vector3(block.x, world.drawn_height(level), block.z)
			var middle := Vector3(0.5, 0.0, 0.5)
			var thick := Vector3(THREAD, 0.0, THREAD) / 2.0
			_lay(_marks[i][1], foot + middle - thick, Vector3(block.x, low, block.z) + middle + thick)
			_lay(_marks[i][2], foot, foot + Vector3(1.0, THREAD, 1.0))


func _part(tint: Color) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = _box
	part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	part.set_instance_shader_parameter("tint", tint)
	add_child(part)
	return part


func _lay(part: MeshInstance3D, low: Vector3, high: Vector3) -> void:
	part.position = (low + high) / 2.0
	part.scale = high - low
