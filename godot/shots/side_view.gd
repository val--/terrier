extends "res://shots/planning.gd"
## Shots 121 (`--side-view-only`, in no other run): the side view under the mini-map, with the fort of fort.gd: over the whole world (121a), a click
## on a room there goes to its level and to it (121b), the wheel goes a level down (121c); it turns with the 3D view (121g); it stays in the planning view, and gives its place to the section of a room laid out there (121e). A level high over the meadow has its clouds (121f).


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("side view shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("side view shots: the fort is not dug")
	Engine.time_scale = 1.0
	main.set_minimap(true)
	main.set_level_cut(false)
	var room := _room_dug()
	if room == -Vector3i.ONE:
		return kit.fail("side view shots: no room dug")
	main.look_at_cell(Vector2(room.x + 8.0, room.z))
	await kit.real_seconds(1.0)
	var side: Control = main.side
	if not side.visible or main._level_cut():
		return kit.fail("side view shots: not there over the whole world")
	await kit.shot("121a_side_whole_world")
	if absf(side.global_position.x - main.minimap.global_position.x) > 1.0 or absf(side.size.x - main.minimap.size.x) > 1.0:
		return kit.fail("side view shots: not in line with the mini-map")
	var at: Vector2 = side.global_position + side.place_of(Vector3(room) + Vector3.ONE * 0.5)
	if side.cell_at(at - side.global_position) != Vector2i(room.x, room.y):
		return kit.fail("side view shots: %s is not where it is drawn" % room)
	kit.hover(at)
	await kit.frames(2)
	kit.click(at)
	await kit.real_seconds(1.5)
	await kit.shot("121b_side_clicked")
	if main.sim.view_level() != room.y or not main.looking or absf(main.rig.position.x - room.x) > 1.0:
		return kit.fail("side view shots: a click on %s led to level %d, column %.1f" % [room, main.sim.view_level(), main.rig.position.x])
	for down: bool in [true, false]:
		var notch := InputEventMouseButton.new()
		notch.button_index = MOUSE_BUTTON_WHEEL_DOWN
		notch.pressed = down
		notch.position = at
		notch.global_position = at
		Input.parse_input_event(notch)
	await kit.real_seconds(1.0)
	if main.sim.view_level() != room.y - 1:
		return kit.fail("side view shots: the wheel led from level %d to %d" % [room.y, main.sim.view_level()])
	await kit.shot("121c_side_wheel")
	# It turns with the 3D view, which starts at a corner, and stays past the next one; a room is told where it is drawn.
	for quarter: int in [1, 2, 3, 0]:
		main.rig.turn_view(-1)
		await kit.real_seconds(0.6)
		await kit.shot("121g_side_turned_%d" % quarter)
		if side.turn != quarter:
			return kit.fail("side view shots: looks to %d, the 3D view to %d" % [side.turn, quarter])
		main.rig.turn_view(-1)
		await kit.real_seconds(0.6)
		if side.turn != quarter:
			return kit.fail("side view shots: at the corner after %d it looks to %d" % [quarter, side.turn])
		var spot: Vector2 = side.place_of(Vector3(room) + Vector3.ONE * 0.5)
		var there: Vector2i = main.sim.side_place(side.turn, side.cell_at(spot), Vector2i(room.x, room.z))
		if there != Vector2i(room.x, room.z):
			return kit.fail("side view shots: looking to %d, %s is told at %s" % [quarter, room, there])
	await kit.park_mouse()
	if main.altitude.visible:
		return kit.fail("side view shots: clouds under the ground")
	main.sim.set_view_level(mini(main.sim.level_zero() + 13, main.sim.world_size().y - 1))
	main._on_level_changed()
	await kit.real_seconds(1.5)
	await kit.shot("121f_high_level")
	if not main.altitude.visible:
		return kit.fail("side view shots: no clouds on a level high over the meadow")
	main.plan_rooms = true
	main.set_level_cut(true)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	if not await _opens():
		return false
	await kit.real_seconds(0.5)
	await kit.shot("121d_side_planning")
	if not side.visible:
		return kit.fail("side view shots: not there in the planning view")
	var place: Vector2 = side.global_position
	var opened: Dictionary = main.planning.rooms[-1]
	var middle := (Vector3(opened.low) + Vector3(opened.high.x, opened.low.y, opened.high.z) + Vector3(1, 0, 1)) / 2.0
	kit.hover(main.camera.unproject_position(middle))
	await kit.frames(3)
	await _drag(main.camera.unproject_position(middle), main.camera.unproject_position(middle))
	await kit.real_seconds(0.5)
	await kit.shot("121e_side_room_laid")
	if side.visible or not main.section.visible or absf(main.section.global_position.y - place.y) > 1.0:
		return kit.fail("side view shots: a room laid out, its section does not take the side view's place")
	kit.key(KEY_ESCAPE)
	await kit.real_seconds(0.5)
	return side.visible or kit.fail("side view shots: not back once the room is dropped")


## A cell of the floor of the first room dug.
func _room_dug() -> Vector3i:
	var rooms: Array = main.sim.dug_rooms()
	return Vector3i(rooms[0].low) + Vector3i(1, 0, 1) if not rooms.is_empty() else -Vector3i.ONE
