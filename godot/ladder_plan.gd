extends RefCounted
## The ladder tool's ladder: placed, then ordered as far as the level shown, and its preview in 3D (`main.ladder_plan`).

const Main := preload("res://main.gd")


var main: Main
## The ladder tool's preview in 3D: its boxes (_show_ladder_3d), their materials (LADDER_TINT,
## LADDER_STOP) and what they were built for.
var _ladder_preview: Node3D
var _ladder_materials: Array[ShaderMaterial] = []
var _ladder_key := []
## The ladder tool placed (ladder_click): `cell`, the map cell it was placed on (on the level then
## shown), and `check`, what a click would order (TerrierSim.check_ladder) with `key`, what it was
## asked for; empty when it is not placed.
var _ladder := {}


func _init(of: Main) -> void:
	main = of


## The ladder tool's click (also used by the shots): unplaced, it is placed on the cell under the
## pointer, on the shown level (a wall's block, or the air over a floor), where the hover says it
## can start; placed, it orders the ladder from that level to the one shown now
## (TerrierSim.order_ladder), or, still on its own level, says to set the depth.
func ladder_click(screen_pos: Vector2) -> void:
	main._update_hover(screen_pos)
	var tool: Dictionary = main._tools[main.sim.tool()]
	if _ladder.is_empty():
		if not main.hover.hit:
			return
		if not main.hover.get("dig_error", "").is_empty():
			main._refuse("Can't %s: %s" % [tool.verb, main.hover.dig_error])
			return
		_ladder = {"cell": Vector3i(main.hover.block.x, main.sim.view_level(), main.hover.block.z)}
		main._update_hover(screen_pos)
		return
	if _ladder.cell.y == main.sim.view_level():
		main._say(_check_ladder().text, false)
		return
	var done: Dictionary = main.sim.order_ladder(_ladder.cell, main.sim.view_level())
	_ladder = {}
	if done.ok:
		main._tell(done.text)
		main._orders_changed()
	else:
		main._refuse(done.text)
	main._update_hover(screen_pos)


## What the ladder tool placed would order from its level to the shown one
## (TerrierSim.check_ladder), asked again when the level, the sim's tick or the orders change
## (_orders_stamp: paused, orders change with no tick).
func _check_ladder() -> Dictionary:
	var key := [main.sim.view_level(), main.sim.tick_count(), main._orders_stamp]
	if _ladder.get("key", []) != key:
		_ladder.key = key
		_ladder.check = main.sim.check_ladder(_ladder.cell, main.sim.view_level())
	return _ladder.check


## The ladder tool's preview in 3D: a box over each block of `ladder` (TerrierSim.check_ladder;
## empty: none) in LADDER_TINT, and over the block it stops on in LADDER_STOP, cut by the level
## cut like the hover's but drawn over the terrain, so the blocks under the level's floor show.
## Rebuilt when the ladder, the cut or the level change.
func _show_ladder_3d(ladder: Dictionary) -> void:
	var key := [ladder.get("steps", []), ladder.get("stop"), main._level_cut(), main.sim.view_level(), main.world.low_walls()]
	if key == _ladder_key:
		return
	_ladder_key = key
	for child in _ladder_preview.get_children():
		child.queue_free()
	var blocks: Array = ladder.get("steps", []).duplicate()
	if ladder.has("stop"):
		blocks.append(ladder.stop)
	for i in blocks.size():
		var box := MeshInstance3D.new()
		box.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var stop: bool = ladder.has("stop") and i == blocks.size() - 1
		box.mesh = main._highlight_box
		box.material_override = _ladder_materials[1 if stop else 0]
		box.position = Vector3(blocks[i]) + Vector3.ONE * 0.5
		_ladder_preview.add_child(box)
		main.markers._fit_under_cut(box, blocks[i])
