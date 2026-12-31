extends RefCounted
## Shots 66, a room drawn before its entrance; `--sealed-room-only` runs it alone (in no other
## run), on a new game of the seed-42 world with 3 dwarves, free time off, the map's legend off. Game time stands still
## once the tool is picked: the game runs only by hand (kit.gd `step_until`). On the map, on the
## dwarves' level, a 4 by 4 room drawn in one drag of the dig tool one block behind the
## mountain's west face (ROOM), where no dwarf can reach a block of it nor will once the rest is
## dug: the level line over it before (fails unless it says the order would wait), its preview
## (66a: fails unless the HUD counts its 16 blocks), then queued (66b: fails
## unless the journal says all 16 were ordered, and unless the level line over one of them says it
## waits: "ordered, waiting: no way in yet"). A minute of game time: fails if a block of it was dug
## or its orders went. Then a click on the face block in front of it (ENTRANCE), the way in
## (66c: fails unless the journal says "Dig ordered", and unless the level line over it says nothing of
## waiting; the cursor parked, so the one ordered cell shows as the map draws it). A pocket ordered
## two levels under the room's block behind the entrance (TRAP's), out of reach; on level 6 a click
## on the block between them (TRAP), out of reach too, refused at once: dug with the rest, it would
## leave a two-deep hole behind the entrance, cutting the room off (66f: fails unless the HUD says
## "Can't dig: a dwarf would be cut off from ground he can reach now", the drag's reason, and
## nothing was ordered). The cancel tool: the level line over the waiting room (66g: fails
## unless it says the order waits), the drag over it (66h: fails unless the HUD counts 16 orders to
## cancel), released (66i: fails unless the journal says "Cancelled 16 orders" and only the entrance is
## left, the cursor parked); a click on the pocket on level 5 cancels it ("Cancelled 1 order"). The
## room drawn again with the dig tool. The game run until every order is done: the room dug whole,
## on the map (66d) and in 3D with the level cut on (66e); fails unless every block of it is.

const ShotKit := preload("res://shots/kit.gd")
## The dwarves' level: they stand at y = 7 on the meadow, the face's foot blocks are walls there.
const LEVEL := 7
## The room's corner blocks: x 23 to 26, z 21 to 24, behind the face (x = 22 there).
const ROOM := [Vector3i(23, LEVEL, 21), Vector3i(26, LEVEL, 24)]
## The face block in front of the room's second row: its entrance.
const ENTRANCE := Vector3i(22, LEVEL, 22)
## The floor of the room's block behind the entrance: with the room, the entrance and the pocket
## under it (TRAP's down) queued, its order would trap.
const TRAP := Vector3i(23, LEVEL - 1, 22)
const TRAPS := "Can't dig: a dwarf would be cut off from ground he can reach now"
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
	if not await kit.pick_tool("dig"):
		return false
	await kit.stop_time()
	var ok: bool = (await _draw() and await _wait() and await _entrance() and await _trap()
		and await _cancel() and await _dig())
	Engine.time_scale = 1.0
	_level(LEVEL)
	main.set_level_cut(false)
	main.legend_on = true
	return ok


## The room drawn in one drag on the map: its preview, then queued, the level line over it.
func _draw() -> bool:
	main.map_camera.position = Vector2(24.0, 22.5) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	await _frames(5)
	if not await _line_over(ROOM[0], WOULD_WAIT):
		return false
	if not await _drag_room("Dig: 4 × 4, 16 blocks to dig", "66a_sealed_room_drag_map"):
		return false
	var said: String = main.journal.last()  # an order given: the journal tells it
	var ordered: int = main.sim.designated_blocks().size()
	print("sealed_room_ordered journal='%s' orders=%d" % [said, ordered])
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
	var said: String = main.journal.last()  # an order given: the journal tells it
	print("sealed_room_entrance journal='%s'" % said)
	if said != "Dig ordered" or main.sim.designated_blocks().size() != 17:
		return kit.fail("sealed room shots: the entrance's click says '%s'" % said)
	if not await _line_over(ENTRANCE, ""):
		return false
	_park()
	await _frames(5)
	await kit.shot("66c_sealed_room_entrance_map")
	return true


## The pocket under TRAP ordered (out of reach, it waits), then a click on TRAP on its level:
## refused at once with the drag's reason.
func _trap() -> bool:
	var pocket: String = main.sim.order(TRAP + Vector3i.DOWN, Vector3i.ZERO)
	if not pocket.is_empty():
		return kit.fail("sealed room shots: the pocket under the room refused: %s" % pocket)
	main._refresh_markers()
	_level(TRAP.y)
	await _frames(5)
	var at := kit.cell_on_screen(TRAP)
	kit.hover(at)
	await _frames(3)
	kit.click(at)
	await _frames(3)
	var said: String = main.message.text
	var orders: int = main.sim.designated_blocks().size()
	print("sealed_room_trap say='%s' orders=%d" % [said, orders])
	if said != TRAPS or orders != 18:
		return kit.fail("sealed room shots: the click on %s says '%s' (%d orders)" % [TRAP, said, orders])
	await _frames(2)
	await kit.shot("66f_sealed_room_trap_refused_map")
	# The refused click's red flash fades in game time, stopped here.
	main._refused_flash = 0.0
	return true


## The cancel tool over the waiting room: the level line over it, the drag, released; then a click
## on the pocket. The room drawn again with the dig tool, as at first.
func _cancel() -> bool:
	_level(LEVEL)
	if not await kit.pick_tool("cancel"):
		return false
	await kit.stop_time()
	if not await _line_over(ROOM[0], WAITS):
		return false
	await _frames(5)
	await kit.shot("66g_sealed_room_cancel_before_map")
	if not await _drag_room("Cancel: 4 × 4, 16 orders to cancel", "66h_sealed_room_cancel_drag_map"):
		return false
	var said: String = main.journal.last()
	var left: Array = main.sim.designated_blocks()
	print("sealed_room_cancelled journal='%s' left=%s" % [said, left])
	if said != "Cancelled 16 orders" or left.size() != 2 or not ENTRANCE in left:
		return kit.fail("sealed room shots: the cancel says '%s', %s left" % [said, left])
	_park()
	await _frames(5)
	await kit.shot("66i_sealed_room_cancelled_map")
	_level(TRAP.y - 1)
	await _frames(3)
	kit.click(kit.cell_on_screen(TRAP + Vector3i.DOWN))
	await _frames(3)
	said = main.journal.last()
	left = main.sim.designated_blocks()
	print("sealed_room_pocket_cancelled journal='%s' left=%s" % [said, left])
	if said != "Cancelled 1 order" or left != [ENTRANCE]:
		return kit.fail("sealed room shots: the pocket's cancel says '%s', %s left" % [said, left])
	_level(LEVEL)
	if not await kit.pick_tool("dig"):
		return false
	await kit.stop_time()
	if not await _drag_room("Dig: 4 × 4, 16 blocks to dig", ""):
		return false
	var ordered: int = main.sim.designated_blocks().size()
	print("sealed_room_redrawn say='%s' orders=%d" % [main.message.text, ordered])
	if ordered != 17:
		return kit.fail("sealed room shots: %d orders once the room is drawn again" % ordered)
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


## A drag of the current tool from the room's first corner to the other: fails unless the HUD's
## preview says `preview` before the release; `name`, when not empty, the preview's shot.
func _drag_room(preview: String, name: String) -> bool:
	main.map_camera.position = Vector2(24.0, 22.5) * main.slice.cell_size()
	await _frames(3)
	var a := kit.cell_on_screen(ROOM[0])
	var b := kit.cell_on_screen(ROOM[1])
	_press(a, true)
	await _frames(3)
	kit.hover(b)
	await _frames(3)
	var said: String = main.message.text.trim_suffix("   Esc: drop it")
	print("sealed_room_preview say='%s'" % said)
	if said != preview:
		return kit.fail("sealed room shots: the drag's preview says '%s', not '%s'" % [said, preview])
	if not name.is_empty():
		await _frames(5)
		await kit.shot(name)
	_press(b, false)
	await _frames(3)
	return true


## Shows `level` on the map, as PgUp / PgDn do.
func _level(level: int) -> void:
	main.sim.set_view_level(level)
	main._on_level_changed()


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
