extends "res://shots/room_move.gd"
## Shots 119 (`--planning-only`, in no other run): the planning view. The fort of fort.gd dug on the seed-42 world, then the room tool with it on: all the
## fort at once, its land open (119a), gone round with the right button (119b), zoomed; the level stepped down and a room drawn on it with the mouse (119c),
## then what is over it left out (119d); a click on a room dug opens it, whatever its level (119e). Opened away from the fort, it stays there (119i). Fails unless it comes with the room tool, stays
## through all that, goes with another tool, with P and with L, and leaves the level cut and the camera as they were.

const DEEP := 1


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("planning shots: made for seed 42, not %d" % main.sim.seed)
	if not await _with_nothing_dug():
		return false
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("planning shots: the fort is not dug")
	Engine.time_scale = 1.0
	kit.settle_effects()
	main.markers._refresh_markers()
	main.plan_rooms = true
	main.set_level_cut(true)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	_look(["", Vector2(26.0, 27.0), 16.0])
	await kit.real_seconds(1.0)
	var before: Array = [main.rig.position, main.rig.global_basis, main.camera.size]
	if not await _opens() or not await _goes_round() or not await _lays_out() or not await _opens_a_room():
		return false
	return await _goes_away(before) and await _is_left() and await _stays_there()


## On the meadow of a new game, its level the ground's: it opens under it, on a pit deeper than all of the ground there, and gives the level back.
func _with_nothing_dug() -> bool:
	var cell: Vector3i = main.sim.dwarf_cell(0)
	main.plan_rooms = true
	main.rig.follow = null
	main.set_level_cut(true)
	main.sim.set_view_level(cell.y)
	main._on_level_changed()
	main.rig.position = Vector3(cell) + Vector3(0.5, 0.6, 0.5)
	main.set_tool(main.tool_index("room"))
	await _arrive()
	await kit.shot("119_nothing_dug")
	var ground: int = main.sim.column_tops(cell.x, cell.z).x
	if main.sim.view_level() != ground - 3:
		return kit.fail("planning shots: opened on level %d, the ground at %d" % [main.sim.view_level(), ground])
	for z in range(main.planning.low.z, main.planning.high.z):
		for x in range(main.planning.low.x, main.planning.high.x):
			if main.sim.column_tops(x, z).x <= main.planning.low.y and main.planning.low.y > 0:
				return kit.fail("planning shots: the ground of (%d, %d) is at the pit's bottom, %d" % [x, z, main.planning.low.y])
	main.set_tool(main.tool_index("dig"))
	main.plan_rooms = false
	await kit.frames(3)
	return true if main.sim.view_level() == cell.y else kit.fail("planning shots: level %d left for %d" % [cell.y, main.sim.view_level()])


func _opens() -> bool:
	if not await kit.pick_tool("room"):
		return false
	await _arrive()
	await kit.shot("119a_opened")
	if not _shown("with the room tool"):
		return false
	var rooms: Array = main.planning.rooms
	if rooms.is_empty():
		return kit.fail("planning shots: no room dug is told")
	for room: Dictionary in rooms:
		for corner in [Vector3(room.low), Vector3(room.high) + Vector3.ONE]:
			if not Rect2(Vector2.ZERO, _screen()).has_point(main.camera.unproject_position(corner)):
				return kit.fail("planning shots: %s is out of the view" % corner)
	for prop in main.get_node("Props").get_children():
		if prop.visible:
			return kit.fail("planning shots: the tree or boulder at %s still shows" % prop.position)
	return true


func _goes_round() -> bool:
	if not main.crowns._still_points().is_empty():
		return kit.fail("planning shots: the trees are looked at for each stone and order as the view turns")
	var yaw: float = main.rig._yaw
	var pitch: float = main.rig._pitch
	var middle: Vector3 = main.rig.position
	await _drag_right(_screen() / 2.0, _screen() / 2.0 + Vector2(-300, 60))
	if absf(main.rig._yaw - yaw) < 45.0 or main.rig._aim.x >= pitch or main.rig.position != middle:
		return kit.fail("planning shots: the right button does not go round: yaw %s to %s, pitch %s to %s, at %s to %s" % [yaw, main.rig._yaw, pitch, main.rig._pitch, middle, main.rig.position])
	await kit.shot("119b_gone_round")
	await _drag_right(_screen() / 2.0, _screen() / 2.0 + Vector2(0, -900))
	await kit.real_seconds(1.0)
	await kit.shot("119b_flat")
	if main.rig._aim.x != main.rig.FLATTEST:
		return kit.fail("planning shots: it gets as flat as %s" % main.rig._aim.x)
	for k in 12:  # all the way round, never in a hill
		await _drag_right(_screen() / 2.0, _screen() / 2.0 + Vector2(100, 0))
		await kit.real_seconds(0.6)
		var eye: Vector3 = main.camera.global_position
		if eye.y < main.sim.surface_level(eye.x, eye.z):
			return kit.fail("planning shots: the camera is in the ground at %s" % eye)
	kit.key(KEY_C)
	await kit.real_seconds(0.6)
	return _shown("gone round") if is_equal_approx(main.rig._aim.x, main.rig.PITCH) else kit.fail("planning shots: C gives %s" % main.rig._pitch)


func _lays_out() -> bool:
	while main.sim.view_level() > DEEP:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	var from: Vector3i = main.planning.rooms[0].low
	from.y = DEEP
	var to := from + Vector3i(4, 0, 3)
	var at := func(cell: Vector3i) -> Vector2: return main.camera.unproject_position(Vector3(cell) + Vector3(0.5, 0.0, 0.5))
	kit.hover(at.call(from))
	await kit.frames(3)
	if not main.hover.hit or Vector2i(main.hover.block.x, main.hover.block.z) != Vector2i(from.x, from.z):
		return kit.fail("planning shots: the pointer on %s is told on %s" % [from, main.hover])
	await _drag(at.call(from), at.call(to))
	await kit.frames(3)
	await kit.shot("119c_laid_out")
	# The room over it is told of, the two sides drawn from its corner in line.
	var guides: Array = main.planning.guides
	if guides.is_empty() or not guides[0].over or not guides[0].sides.has("x0") or not guides[0].sides.has("z0"):
		return kit.fail("planning shots: drawn under a room, from its corner, told: %s" % [guides])
	var room: Dictionary = main.room_layout._check_room()
	if room.is_empty() or room.low != from or Vector2i(room.high.x, room.high.z) != Vector2i(to.x, to.z):
		return kit.fail("planning shots: drawn from %s to %s, laid out %s" % [from, to, room])
	if main.planning.storey != Vector2i(room.low.y, room.high.y + 1) or main.planning.low.y >= room.low.y and room.low.y > 0:
		return kit.fail("planning shots: the storey is %s, the pit from %s" % [main.planning.storey, main.planning.low])
	await _drag_right(_screen() / 2.0, _screen() / 2.0 + Vector2(40, 0))
	if main.room_layout._room.is_empty():
		return kit.fail("planning shots: turning the view drops the room")
	for k in 9:  # all the way round, and pushed under the section: it comes out
		if k == 8:
			main.room_layout._put_room(room.low + Vector3i(9, 0, -6))
		else:
			await _drag_right(_screen() / 2.0, _screen() / 2.0 + Vector2(150, 0))
		await kit.real_seconds(1.0)
		var there: Dictionary = main.room_layout._check_room()
		var frame := Rect2(main.camera.unproject_position(there.low), Vector2.ZERO)
		for corner: Vector3 in main.planning._corners(Vector3(there.low), Vector3(there.high + Vector3i.ONE)):
			frame = frame.expand(main.camera.unproject_position(corner))
		if frame.intersects(main.section.get_global_rect()) or not Rect2(Vector2.ZERO, _screen()).encloses(frame):
			return kit.fail("planning shots: the room, at %s, is under the section, %s, or out of view (%d)" % [frame, main.section.get_global_rect(), k])
	await kit.shot("119c_clear_of_the_section")
	main.room_layout._put_room(room.low + Vector3i(1, 0, 0))
	await kit.real_seconds(1.0)
	await kit.shot("119h_out_of_line")
	if main.planning.guides.is_empty() or main.planning.guides[0].sides.has("x0") or not main.planning.guides[0].sides.has("z0"):
		return kit.fail("planning shots: moved a cell aside, told: %s" % [main.planning.guides])
	main.room_layout._put_room(room.low)
	main.section.access_chosen.emit("stairs")
	await kit.real_seconds(1.0)
	var stairs: Dictionary = main.room_layout._check_room()
	for cell: Vector3i in stairs.way + stairs.entry:
		for corner: Vector3 in main.planning._corners(Vector3(cell), Vector3(cell + Vector3i.ONE)):
			var on: Vector2 = main.camera.unproject_position(corner)
			if main.level_panel.get_global_rect().has_point(on) or main.section.get_global_rect().has_point(on) or not Rect2(Vector2.ZERO, _screen()).has_point(on):
				return kit.fail("planning shots: the stairs, at %s, are under what is written" % on)
	await kit.shot("119c_stairs_clear")
	main.section.access_chosen.emit("")
	await kit.frames(3)
	kit.key(KEY_X)
	await kit.frames(4)
	await kit.shot("119d_over_it_left_out")
	if not main.planning.lidded or main.world.low_walls():
		return kit.fail("planning shots: X does not leave out what is over the level")
	kit.key(KEY_X)
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	return _shown("with the room dropped") if main.room_layout._room.is_empty() else kit.fail("planning shots: Esc does not drop the room")


## Opened away from what is dug, it stays over the place looked at: it went to the middle of all that is dug. Moved back there, that shows.
func _stays_there() -> bool:
	main.set_tool(main.tool_index("dig"))
	main.set_level_cut(true)
	await _arrive()
	var dug: AABB = main.world.dug_box()
	var fort := Vector2(main.rig.position.x, main.rig.position.z)
	var away := Vector2(4.5, 4.5)  # a corner of the world, the fort is in its middle
	main.rig.position = Vector3(away.x, main.rig.position.y, away.y)
	main.set_tool(main.tool_index("room"))
	await _arrive()
	await kit.shot("119i_stays_there")
	var at := Vector2(main.rig.position.x, main.rig.position.z)
	if at.distance_to(away) > 0.02:
		return kit.fail("planning shots: looking at %s, the room tool goes to %s" % [away, at])
	var pit := AABB(Vector3(main.planning.low), Vector3(main.planning.high - main.planning.low))
	if not pit.has_point(Vector3(away.x, pit.position.y, away.y)) or pit.intersects(dug):
		return kit.fail("planning shots: looking at %s, the pit is open on %s" % [away, pit])
	main.rig.glide_over(fort)
	await _arrive()
	await kit.frames(3)
	if not AABB(Vector3(main.planning.low), Vector3(main.planning.high - main.planning.low)).encloses(dug):
		return kit.fail("planning shots: back over what is dug, the pit is not open on it")
	main.set_tool(main.tool_index("dig"))
	return true


func _opens_a_room() -> bool:
	var of := func(room: Dictionary) -> Vector2:
		return main.camera.unproject_position((Vector3(room.low) + Vector3(room.high.x, room.low.y, room.high.z) + Vector3(1, 0, 1)) / 2.0)
	# The nearest to the middle: one at the foot of the screen is under the tools.
	var room: Dictionary = main.planning.rooms[0]
	for other: Dictionary in main.planning.rooms:
		if of.call(other).distance_to(_screen() / 2.0) < of.call(room).distance_to(_screen() / 2.0):
			room = other
	var at: Vector2 = of.call(room)
	kit.hover(at)
	await kit.frames(3)
	if main.planning.pointed != room:
		return kit.fail("planning shots: pointed at %s, told %s" % [room, main.planning.pointed])
	await _drag(at, at)
	await kit.frames(4)
	await kit.shot("119e_a_room_opened")
	var there: Dictionary = main.room_layout._check_room()
	if there.is_empty() or not there.dug or there.low != room.low or main.sim.view_level() != room.low.y:
		return kit.fail("planning shots: a click on %s opens %s on level %d" % [room, there, main.sim.view_level()])
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	return true


func _goes_away(before: Array) -> bool:
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	kit.key(main.tool_key(main._tools[main.tool_index("dig")]))
	await _arrive()
	await kit.shot("119f_level_cut")
	if main.planning.on or main.world.is_model() or not main.world.level_mode() or not main.get_node("Props").visible:
		return kit.fail("planning shots: another tool does not go back to the level cut")
	before[0].y = LEVEL + main.rig.FOLLOW_OFFSET.y
	if main.rig.position.distance_to(before[0]) > 0.02 or not main.rig.global_basis.is_equal_approx(before[1]) or absf(main.camera.size - before[2]) > 0.1:
		return kit.fail("planning shots: the view goes back to %s, not %s" % [[main.rig.position, main.rig.global_basis, main.camera.size], before])
	for code: Key in [KEY_P, KEY_L, KEY_0]:
		main.plan_rooms = true
		if not main._tools_on():
			main.set_level_cut(true)
		main.set_tool(main.tool_index("room"))
		await kit.frames(3)
		if not _shown("again"):
			return false
		var level: int = main.sim.view_level()
		kit.key(code)
		await kit.frames(3)
		if main.planning.on or main.world.is_model() or not main.world.level_mode() or main.looking != (code == KEY_0) \
				or code == KEY_0 and main.sim.view_level() != level:
			return kit.fail("planning shots: %s does not leave it" % OS.get_keycode_string(code))
	return true


## Esc or its button, with nothing laid out, goes back to the tool and the view there were; during a drag, Esc only drops it.
func _is_left() -> bool:
	for cut in [true, false]:
		for button in [true, false]:
			main.set_level_cut(true)
			main.set_tool(main.tool_index("ladder"))
			main.set_level_cut(cut)
			main.pick_tool(main.tool_index("room"))
			await _arrive()
			await kit.frames(3)
			if not _shown("picked") or not main.leave_room.visible or main.leave_room.get_global_rect().intersects(main.level_panel.get_global_rect()):
				return kit.fail("planning shots: no button to leave the view")
			if button:
				await kit.shot("119g_a_way_out")
				await _drag(main.leave_room.get_global_rect().get_center(), main.leave_room.get_global_rect().get_center())
			else:
				main.start_drag(_screen() / 2.0)
				kit.key(KEY_ESCAPE)
				await kit.frames(3)
				if not main._drag.is_empty() or not _shown("with the drag dropped"):
					return kit.fail("planning shots: Esc during a drag does more than drop it")
				kit.key(KEY_ESCAPE)
			await kit.frames(3)
			if main.planning.on or main.leave_room.visible or not main._tool_is("ladder") or main.world.level_mode() != cut or main.world.is_model():
				return kit.fail("planning shots: left by the %s, not back to what was there (cut %s): %s" % ["button" if button else "key", cut,
					[main.planning.on, main.leave_room.visible, main.sim.tool(), main.world.level_mode(), main.world.is_model()]])
	return true


## The view is where it goes, at most 10 s from now.
func _arrive() -> void:
	await kit.real_seconds(0.7)
	for i in 600:
		if main.rig.position == main.rig.heading() and main.camera.size == main.rig._zoom:
			return
		await kit.frames(1)


func _shown(when: String) -> bool:
	if main.planning.on and main.world.is_model() and not main.world.level_mode() and main._tools_on():
		return true
	return kit.fail("planning shots: the planning view is not there %s" % when)


func _screen() -> Vector2:
	return main.get_viewport().get_visible_rect().size


func _drag_right(from: Vector2, to: Vector2) -> void:
	for step in 12:
		if step == 0 or step == 11:
			var press := InputEventMouseButton.new()
			press.button_index = MOUSE_BUTTON_RIGHT
			press.pressed = step == 0
			press.position = from if step == 0 else to
			Input.parse_input_event(press)
		else:
			var move := InputEventMouseMotion.new()
			move.position = from.lerp(to, step / 10.0)
			move.relative = (to - from) / 10.0
			move.button_mask = MOUSE_BUTTON_MASK_RIGHT
			Input.parse_input_event(move)
		await kit.frames(1)


## A click on `button`, which nothing covers.
func _push(button: Button) -> bool:
	var at := button.get_global_rect().get_center()
	kit.hover(at)
	await kit.frames(2)
	if main.get_viewport().gui_get_hovered_control() != button:
		return kit.fail("shots: over %s is %s" % [button.text, main.get_viewport().gui_get_hovered_control()])
	kit.click(at)
	await kit.frames(4)
	return true
