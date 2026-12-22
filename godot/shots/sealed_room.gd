extends RefCounted
## Shots 66, a room drawn before its entrance; `--sealed-room-only` runs it alone (in no other
## run), on a new game of the seed-42 world with 3 dwarves, free time off, the map's legend off. Game time stands still
## once the tool is picked: the game runs only by hand (kit.gd `step_until`). On the map, on the
## dwarves' level, a 4 by 4 room drawn in one drag of the dig tool (key 1) one block behind the
## mountain's west face (ROOM), where no dwarf can reach a block of it nor will once the rest is
## dug: the level line over it before (fails unless it says the order would wait), its preview
## (66a: fails unless the HUD counts its 16 blocks), then queued (66b: fails
## unless the HUD says all 16 were ordered, and unless the level line over one of them says it
## waits: "ordered, waiting: no way in yet"). A minute of game time: fails if a block of it was dug
## or its orders went. Then a click on the face block in front of it (ENTRANCE), the way in
## (66c: fails unless the HUD says "Dig ordered", and unless the level line over it says nothing of
## waiting). The game run until every order is done: the room dug whole, on the map (66d) and in
## 3D with the level cut on (66e); fails unless every block of it is.

const ShotKit := preload("res://shots/kit.gd")
## The dwarves' level: they stand at y = 7 on the meadow, the face's foot blocks are walls there.
const LEVEL := 7
## The room's corner blocks: x 23 to 26, z 21 to 24, behind the face (x = 22 there).
const ROOM := [Vector3i(23, LEVEL, 21), Vector3i(26, LEVEL, 24)]
## The face block in front of the room's second row: its entrance.
const ENTRANCE := Vector3i(22, LEVEL, 22)
const WAITS := "ordered, waiting: no way in yet"
const WOULD_WAIT := "no way in yet: the order would wait"

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("sealed room shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.legend_on = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	main.set_view_2d(true)
	await kit.park_mouse()
	if not await kit.pick_tool(KEY_1):
		return false
	await kit.stop_time()
	var ok: bool = await _draw() and await _wait() and await _entrance() and await _dig()
	Engine.time_scale = 1.0
	main.set_level_cut(false)
	main.legend_on = true
	return ok


## The room drawn in one drag on the map: its preview, then queued, the level line over it.
func _draw() -> bool:
	main.map_camera.position = Vector2(24.0, 22.5) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	await _frames(5)
	var a := kit.cell_on_screen(ROOM[0])
	var b := kit.cell_on_screen(ROOM[1])
	if not await _line_over(ROOM[0], WOULD_WAIT):
		return false
	_press(a, true)
	await _frames(3)
	kit.hover(b)
	await _frames(3)
	var preview: String = main.message.text
	print("sealed_room_preview say='%s'" % preview)
	if preview != "Dig: 4 × 4, 16 blocks to dig":
		return kit.fail("sealed room shots: the drag's preview says '%s'" % preview)
	await _frames(5)
	await kit.shot("66a_sealed_room_drag_map")
	_press(b, false)
	await _frames(3)
	var said: String = main.message.text
	var ordered: int = main.sim.designated_blocks().size()
	print("sealed_room_ordered say='%s' orders=%d" % [said, ordered])
	if said != "Dig ordered on 16 blocks" or ordered != 16:
		return kit.fail("sealed room shots: %d blocks ordered ('%s')" % [ordered, said])
	if not await _line_over(Vector3i(24, LEVEL, 22), WAITS):
		return false
	await _frames(5)
	await kit.shot("66b_sealed_room_waiting_map")
	return true


## A minute of game time: nothing of the room dug, its orders all there.
func _wait() -> bool:
	var tick: int = main.sim.tick_count()
	await kit.step_for(60.0)
	var left: int = main.sim.designated_blocks().size()
	print("sealed_room_waited ticks=%d orders=%d" % [main.sim.tick_count() - tick, left])
	if left != 16:
		return kit.fail("sealed room shots: %d orders left of 16 after a minute sealed" % left)
	for block in _room():
		if main.sim.order(block, Vector3i.ZERO) != "already ordered":
			return kit.fail("sealed room shots: %s is no longer ordered after a minute" % block)
	return true


## The entrance clicked: ordered, in reach (the level line says nothing of waiting there).
func _entrance() -> bool:
	var at := kit.cell_on_screen(ENTRANCE)
	kit.hover(at)
	await _frames(3)
	kit.click(at)
	await _frames(3)
	var said: String = main.message.text
	print("sealed_room_entrance say='%s'" % said)
	if said != "Dig ordered" or main.sim.designated_blocks().size() != 17:
		return kit.fail("sealed room shots: the entrance's click says '%s'" % said)
	if not await _line_over(ENTRANCE, ""):
		return false
	await _frames(5)
	await kit.shot("66c_sealed_room_entrance_map")
	return true


## The game run by hand until every order is done: the room dug whole, on the map and in 3D.
func _dig() -> bool:
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 900.0):
		return kit.fail("sealed room shots: orders left after 900 game seconds: %s" % [
			main.sim.designated_blocks()])
	print("sealed_room_done tick=%d" % main.sim.tick_count())
	for block in _room() + [ENTRANCE]:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if error != "nothing to dig there":
			return kit.fail("sealed room shots: %s not dug (%s)" % [block, error])
	kit.settle_effects()
	_park()
	await _frames(25)
	await kit.shot("66d_sealed_room_dug_map")
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = Vector3(21.5, LEVEL, 22.5)
	main.rig.set_zoom(11.0)
	await _frames(25)
	await kit.shot("66e_sealed_room_dug_3d")
	return true


## The cursor over `block`'s cell: fails unless the level line says `want` (WAITS, WOULD_WAIT), or
## nothing of a way in when `want` is empty.
func _line_over(block: Vector3i, want: String) -> bool:
	kit.hover(kit.cell_on_screen(block))
	await _frames(3)
	var line: String = main._level_text()
	print("sealed_room_line %s '%s'" % [block, line])
	if not (line.contains(want) if not want.is_empty() else not line.contains("no way in")):
		return kit.fail("sealed room shots: over %s the level line says '%s'" % [block, line])
	return true


## Every block of the room.
func _room() -> Array[Vector3i]:
	var blocks: Array[Vector3i] = []
	for z in range(ROOM[0].z, ROOM[1].z + 1):
		for x in range(ROOM[0].x, ROOM[1].x + 1):
			blocks.append(Vector3i(x, LEVEL, z))
	return blocks


## The pointer over the help text (kit.park_mouse without its wait, game time standing still).
func _park() -> void:
	kit.hover(Vector2(24, 20))


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## Presses (`down`) or releases the left button at `pos`, as the mouse does.
func _press(pos: Vector2, down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)
