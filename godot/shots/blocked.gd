extends RefCounted
## Shots 80 (`--blocked-only` runs them alone): what an area order says of the blocks it leaves out
## because something stands on them. On a new game of the seed-42 world, at the level over the blocks
## a tree and a boulder of the meadow stand on (their floor), Dig down's drag round
## the tree: its block marked under way (80a) and after the order (80b), the texts saying why; then the
## same round the boulder on the map (80c). Fails unless exactly the blocks with a tree or a boulder on
## them are marked, the mark outlasts the release and goes by itself, and the texts name them; or if a
## click there gives no mark, or an area with nothing on it gives one.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_free_time(false)
	main.rig.follow = null
	main.set_level_cut(true)
	if not await kit.pick_tool("dig_down"):
		return false
	return await _around("tree") and await _around("boulder") and await _click()


## A drag over the 3 x 3 blocks round the first `kind` that can be all dug but where things stand:
## on the 3D view for a tree, on the map for a boulder.
func _around(kind: String) -> bool:
	var block := _under(kind)
	if block == Vector3i.ZERO:
		return kit.fail("blocked shots: no %s on open ground" % kind)
	var in_3d := kind == "tree"
	main.sim.set_view_level(block.y + 1)
	main._on_level_changed()
	main.set_view_2d(not in_3d)
	main.rig._glide_y = NAN
	main.rig.position = Vector3(block) + Vector3(0.5, 0, 0.5)
	main.rig.set_zoom(12.0)
	main.map_camera.position = (Vector2(block.x, block.z) + Vector2.ONE * 0.5) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	await kit.seconds(0.6)
	var a := _at(block + Vector3i(-1, 0, -1), in_3d)
	var b := _at(block + Vector3i(1, 0, 1), in_3d)
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	print("blocked %s drag '%s'" % [kind, main.message.text])
	if not _marked([block], kind) or not main.message.text.ends_with("8 blocks to dig down, 1 under a %s   Esc: drop it" % kind):
		return kit.fail("blocked shots: the drag round a %s marks %s and says '%s'" % [
			kind, main._blocked_key[0], main.message.text])
	await kit.shot("80a_blocked_drag" if in_3d else "80c_blocked_map")
	_press(b, false)
	await kit.seconds(0.3)
	var why := "a tree stands on 1" if in_3d else "a boulder rests on 1"
	print("blocked %s order '%s'" % [kind, main.journal.last()])
	if not _marked([block], kind) or main.journal.last() != "Dig down ordered on 8 of 9 blocks: %s" % why:
		return kit.fail("blocked shots: the order round a %s marks %s and says '%s'" % [
			kind, main._blocked_key[0], main.journal.last()])
	if in_3d:
		await kit.shot("80b_blocked_ordered")
	await kit.seconds(main.BLOCKED_TIME + 0.3)
	if not main._blocked_key[0].is_empty():
		return kit.fail("blocked shots: the mark does not go by itself")
	return true


## A click on a block with a tree on it marks it; a change of level drops the mark.
func _click() -> bool:
	var block := _under("tree")
	main.set_view_2d(false)
	main.sim.set_view_level(block.y + 1)
	main._on_level_changed()
	main.rig._glide_y = NAN
	main.rig.position = Vector3(block) + Vector3(0.5, 0, 0.5)
	await kit.seconds(0.6)
	var at := _at(block, true)
	_press(at, true)
	await kit.frames(2)
	_press(at, false)
	await kit.frames(3)
	if not _marked([block], "tree"):
		return kit.fail("blocked shots: a click under a tree marks %s ('%s')" % [
			main._blocked_key[0], main.message.text])
	main.step_level(1)
	await kit.frames(3)
	if not main._blocked_key[0].is_empty():
		return kit.fail("blocked shots: the mark stays at another level")
	return true


func _marked(blocks: Array, what: String) -> bool:
	var marks: Array = main._blocked_key[0]
	return marks.map(func(m): return m.block) == blocks and marks.all(func(m): return m.what == what)


## The block under a `kind` whose 3 x 3 area orders the 8 others; ZERO for none.
func _under(kind: String) -> Vector3i:
	for o in main.sim.objects():
		var block := Vector3i(o.position.floor()) + Vector3i.DOWN
		if o.kind != kind or block.y < 2:
			continue
		main.sim.set_view_level(block.y + 1)
		var area: Dictionary = main.sim.check_area(block + Vector3i(-1, 0, -1), block + Vector3i(1, 0, 1))
		if area.given == 8 and area.blocked.size() == 1 and area.blocked[0].what == kind:
			return block
	return Vector3i.ZERO


## The screen position of a block of the shown level.
func _at(block: Vector3i, in_3d: bool) -> Vector2:
	if in_3d:
		return main.camera.unproject_position(Vector3(block.x + 0.5, block.y + 1.0, block.z + 0.5))
	return main.slice.get_global_transform_with_canvas() * (
		(Vector2(block.x, block.z) + Vector2.ONE * 0.5) * main.slice.cell_size())


func _press(at: Vector2, down: bool) -> void:
	kit.hover(at)
	var click := InputEventMouseButton.new()
	click.button_index = MOUSE_BUTTON_LEFT
	click.pressed = down
	click.position = at
	click.global_position = at
	Input.parse_input_event(click)
