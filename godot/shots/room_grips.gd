extends "res://shots/planning.gd"
## Shots 120 (`--room-grips-only`, in no other run): a room laid out in the planning view, by the fort of fort.gd: shaped by its grips, no tree
## flashing over the pit meanwhile (120a), its way in taken off and another put (120b), its spiral joins the room over it, or a ladder stops
## short of it, and it is told (120c).


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room grips shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room grips shots: the fort is not dug")
	Engine.time_scale = 1.0
	main.plan_rooms = true
	main.set_level_cut(true)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	return await _opens() and await _shapes_it() and await _without_way_in() and await _tells_joined()


## A room is shaped by its grips alone: each side, its ceiling, its level, one more way out put in a wall, made higher and taken off.
func _shapes_it() -> bool:
	var from: Vector3i = main.planning.rooms[0].low
	from.y = DEEP
	main.sim.set_view_level(DEEP)
	main._on_level_changed()
	main.room_layout._pull_room(from, from + Vector3i(4, 2, 3))
	main.section.access_chosen.emit("")
	await _arrive()
	await kit.frames(3)
	await kit.shot("120a_grips")
	for pull: Array in [["x0", 2], ["x1", 2], ["z0", 2], ["z1", 2], ["x1", -1], ["high", 1], ["high", -1], ["deep", 2]]:
		var part: String = pull[0]
		var was: Dictionary = main.room_layout._check_room()
		var way: Vector3 = main.grips.SIDES.get(part, Vector3.UP)
		if not await _pull_grip(part, way * pull[1]):
			return false
		var room: Dictionary = main.room_layout._check_room()
		var low: Vector3i = was.low
		var high: Vector3i = was.high
		var by := Vector3i(way) * int(pull[1])
		if part in ["x0", "z0", "deep"]:
			low += by
		if part in ["x1", "z1", "high", "deep"]:
			high += by
		if room.low != low or room.high != high:
			return kit.fail("room grips shots: %s pulled %d makes %s to %s, not %s to %s" % [part, pull[1], room.low, room.high, low, high])
	await kit.shot("120a_shaped")
	# Drawn up and down by its level, no tree flashes over the pit.
	var flashed := {}
	var look := func() -> void:
		for prop: Node3D in main.get_node("Props").get_children():
			if prop.visible and prop.position.x > main.planning.low.x and prop.position.x < main.planning.high.x \
					and prop.position.z > main.planning.low.z and prop.position.z < main.planning.high.z:
				flashed[prop.position] = true
	RenderingServer.frame_post_draw.connect(look)
	var pulled: bool = await _pull_grip("deep", Vector3.UP * 2.0) and await _pull_grip("deep", Vector3.DOWN * 2.0)
	RenderingServer.frame_post_draw.disconnect(look)
	if not pulled:
		return false
	if not flashed.is_empty():
		return kit.fail("room grips shots: what stands at %s shows over the pit while the room is pulled up" % [flashed.keys()])
	for kind: String in ["add_ladder", "add_stairs"]:
		var room: Dictionary = main.room_layout._check_room()
		var count: int = main.room_layout._room_more.size()
		var foot := Vector3(room.low.x + (0.5 if count == 0 else 2.5), room.low.y, room.high.z + 1.5)
		var to: Vector2 = main.camera.unproject_position(foot)
		await _drag(main.grips.middle_of(kind), to)
		await kit.frames(3)
		if main.room_layout._room_more.size() != count + 1 or main.room_layout._room_more[-1].z != int(kind == "add_stairs") \
				or Vector2(main.room_layout._room_more[-1].x, main.room_layout._room_more[-1].y) != Vector2(foot.x, foot.z).floor():
			return kit.fail("room grips shots: %s dragged to %s makes %s" % [kind, foot, main.room_layout._room_more])
	await kit.shot("120a_ways_added")
	if main.grips.top_of(1) == null:
		return kit.fail("room grips shots: no grip on the stairs added")
	var top: int = main.room_layout._room_more[1].w
	if not await _pull_grip("top:1", Vector3.DOWN):
		return false
	if main.room_layout._room_more[1].w >= top:
		return kit.fail("room grips shots: the stairs added, %d levels, are %d once pulled down" % [top, main.room_layout._room_more[1].w])
	for left in [1, 0]:
		var cross: Vector2 = main.grips.middle_of("del:%d" % left)
		await _drag(cross, cross)
		await kit.frames(3)
		if main.room_layout._room_more.size() != left:
			return kit.fail("room grips shots: a click on the cross leaves %s" % [main.room_layout._room_more])
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	return true if main.room_layout._room.is_empty() and main.grips.part_at(_screen() / 2.0).is_empty() else kit.fail("room grips shots: the grips stay without a room")


## The way in a room is given is taken off by its cross: it is refused until a ladder or stairs are added, then ordered with those alone.
func _without_way_in() -> bool:
	for each: Array in [["", "add_ladder"], ["stairs", "add_stairs"]]:
		var kind: String = each[0]
		var add: String = each[1]
		var low: Vector3i = main.planning.rooms[0].low + Vector3i(-9, -2, 0)
		low.x = maxi(low.x, 2)
		main.sim.set_view_level(low.y)
		main._on_level_changed()
		main.room_layout._pull_room(low, low + Vector3i(3, 1, 3))
		main.section.access_chosen.emit(kind)
		await _arrive()
		var room: Dictionary = main.room_layout._check_room()
		if not room.ok or room.entry.is_empty():
			return kit.fail("room grips shots: a room with no way in given: %s" % room.verdict)
		var cross: Vector2 = main.grips.middle_of("drop")
		await _drag(cross, cross)
		await kit.frames(3)
		room = main.room_layout._check_room()
		main.room_layout.room_click()
		if room.ok or not room.entry.is_empty() or main.room_layout._room.is_empty():
			return kit.fail("room grips shots: with its way in taken off the room is %s" % room.verdict)
		await _arrive()
		await kit.shot("120b_no_way_in")
		var pill: Vector2 = main.grips.middle_of(add)
		await _drag(pill, pill)
		await kit.frames(3)
		room = main.room_layout._check_room()
		await kit.shot("120b_%s" % add)
		if not room.ok or not room.entry.is_empty() or room.more.size() != 1:
			return kit.fail("room grips shots: %s gives no way in: %s, %s" % [add, room.verdict, room.more])
		main.grips.follow(room, "")
		cross = main.grips.middle_of("del:0")
		await _drag(cross, cross)
		await kit.frames(3)
		if main.room_layout._check_room().ok:
			return kit.fail("room grips shots: ready with its only way in taken off")
		main.section.access_chosen.emit("")  # the choice of an access gives one again
		await kit.frames(3)
		if not main.room_layout._check_room().ok:
			return kit.fail("room grips shots: no way in given back")
		kit.key(KEY_ESCAPE)
		await kit.frames(4)
	return true


## Under a room dug, a spiral that comes up in it says so, by its mark, its words and the room's outline; stopped short of it, that too.
func _tells_joined() -> bool:
	var over: Dictionary = main.planning.rooms[0]
	for room: Dictionary in main.planning.rooms:
		if (room.high.x - room.low.x) * (room.high.z - room.low.z) > (over.high.x - over.low.x) * (over.high.z - over.low.z):
			over = room
	var low := Vector3i(over.low.x, maxi(over.low.y - 6, 1), over.low.z)
	main.sim.set_view_level(low.y)
	main._on_level_changed()
	main.room_layout._pull_room(low, low + Vector3i(5, 1, 4))
	main.section.access_chosen.emit("spiral")
	main.room_layout._put_access(low + Vector3i(2, 0, 2))
	await _arrive()
	main.room_layout._raise_way(-1, over.low.y)
	await kit.frames(4)
	await _arrive()
	await kit.shot("120c_joined")
	var told: Array = main.grips.told()
	if not told.any(func(t): return t.begins_with("Joins the room")) or main.planning.joined.is_empty():
		return kit.fail("room grips shots: a spiral up to %s, level %d, tells %s: %s" % [over, over.low.y, told, main.room_layout._check_room().outlets])
	main.section.access_chosen.emit("")  # and a ladder beside it, two levels high
	main.room_layout._add_way(false, low + Vector3i(-1, 0, 2))
	main.room_layout._raise_way(0, low.y + 1)
	await kit.frames(4)
	await _arrive()
	await kit.shot("120c_stops_short")
	told = main.grips.told()
	if not told.any(func(t): return t.begins_with("Stops in the ground")):
		return kit.fail("room grips shots: a ladder short of the room tells %s: %s" % [told, main.room_layout._check_room().outlets])
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	return true if main.grips.told().is_empty() else kit.fail("room grips shots: the words stay without a room")


## The grip `part` dragged as far as `by` in the world is on the screen.
func _pull_grip(part: String, by: Vector3) -> bool:
	await _arrive()
	await kit.frames(2)
	var at: Vector2 = main.grips.middle_of(part)
	if not at.is_finite() or not Rect2(Vector2.ZERO, _screen()).has_point(at):
		return kit.fail("room grips shots: the grip %s is at %s, of %s for %s, held %s, seen %d" % [part, at, main.grips._grips, main.room_layout._room, main.room_layout._grab, main.room_layout._seen])
	var stand: Vector3 = main.grips.anchor(part)
	await _drag(at, at + main.camera.unproject_position(stand + by) - main.camera.unproject_position(stand))
	await kit.frames(3)
	return true
