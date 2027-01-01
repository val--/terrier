extends RefCounted
## No shot (`--stale-only`, in no other run): what is kept from one frame to the next is brought up to date when what it came from changes.
## Every check runs, then the run fails with those that found something out of date.

const ShotKit := preload("res://shots/kit.gd")
## A room in the rock, dug with a ladder: the stairs asked for in it then take stones.
const LOW := Vector3i(20, 2, 28)
const SIDE := Vector3i(5, 0, 3)
const HEIGHT := 3
const DIG_LIMIT := 3000.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.set_caverns(false)
	main.sim.set_dwarf_count(6)  # a new game
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.rig.follow = null
	main.set_level_cut(false)
	await kit.park_mouse()
	var failed: Array[String] = []
	for check: Callable in [_stones_put_down, _count_of_a_drag, _items_without_lamps, _face_changed_twice, _dwarves_of_a_new_seed, _eye_resized, _eye_asleep]:
		var wrong: String = await check.call()
		print("stale: %s: %s" % [check.get_method(), "up to date" if wrong.is_empty() else wrong])
		if not wrong.is_empty():
			failed.append(wrong)
	return failed.is_empty() or kit.fail("stale: " + "; ".join(failed))


## The stone a dwarf was bringing is drawn where he puts it down, when the player cancels the room or changes it.
func _stones_put_down() -> String:
	var refused := _order("ladder", SIDE, -1)
	if not refused.is_empty():
		return "no room with a ladder: %s" % refused
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), DIG_LIMIT):
		return "the room is not dug"
	for change: Callable in [func(id: int): main.sim.cancel_room(id), func(id: int): _order("stairs", SIDE + Vector3i(1, 0, 0), id)]:
		refused = _order("stairs", SIDE, -1)
		if not refused.is_empty():
			return "no stairs in the room: %s" % refused
		var lying: int = main.sim.item_counts().loose
		if not await kit.step_until(func(): return main.sim.item_counts().loose < lying, 600.0):
			return "nobody takes a stone"
		await kit.frames(2)
		var before: int = main.sim.item_counts().loose
		change.call(main.sim.rooms_ordered()[0].id)
		await kit.frames(3)
		if main.sim.item_counts().loose <= before:
			return "no stone put down"
		var drawn := kit.drawn_items(main.items._pebbles)
		main.items._items_key = []
		main.items._refresh_items()
		if drawn != kit.drawn_items(main.items._pebbles):
			return "%d stones drawn, %d with the one put down" % [drawn, kit.drawn_items(main.items._pebbles)]
		main.sim.cancel_room(main.sim.rooms_ordered()[0].id if not main.sim.rooms_ordered().is_empty() else -1)
	return ""


func _order(access: String, side: Vector3i, ordered: int) -> String:
	var given: Dictionary = main.sim.order_room(LOW, LOW + side, HEIGHT, access, main.room_layout.ANYWHERE, ordered, 0, [] as Array[Vector4i], main.room_layout.ANYWHERE)
	main._orders_changed()
	return "" if given.ok else given.text


## With the lamps off, the items lying about are lit by the hour, and no longer by the lamps once these go out, paused or not.
func _items_without_lamps() -> String:
	main.sim.set_view_level(LOW.y)
	main.set_level_cut(true)
	var hour: float = main.daylight.held
	main.set_lamplight(false)
	await kit.step_for(0.5)
	main.daylight.held = 23.0
	await kit.step_for(0.5)
	var wrong := _lit_wrong()
	main.set_lamplight(true)
	await kit.step_for(2.0)
	main.set_lamplight(false)
	await kit.frames(3)
	var paused := _lit_wrong()
	main.set_lamplight(true)
	main.daylight.held = hour
	main.set_level_cut(false)
	await kit.step_for(0.5)
	return "" if wrong + paused == 0 else "with the lamps off, %d items keep the light of the hour before, and %d that of the lamps, paused" % [wrong, paused]


## How many of the items drawn are not lit as what stands there is.
func _lit_wrong() -> int:
	var wrong := 0
	for shown: MultiMesh in main.items._item_feet:
		for i in shown.instance_count:
			var due: Color = main.world.figure_fade_at(main.items._item_feet[shown][i]).linear_to_srgb()
			var is_now := shown.get_instance_color(i)
			wrong += int(absf(due.r - is_now.r) + absf(due.g - is_now.g) + absf(due.b - is_now.b) > 0.02)
	return wrong


## A dwarf's looks changed again while his face is drawn: the face kept is that of the last ones, in the list for the first time too.
func _face_changed_twice() -> String:
	var faces: Node = main.portraits
	var look_of: Callable = faces._look_of
	var idle := func(): return faces._drawing < 0 and faces._asked.is_empty()
	var worn := [0]
	var drawn := [-1]
	faces._look_of = func(i: int) -> Dictionary:
		drawn[0] = worn[0]
		return look_of.call(i)
	var wrong: Array[String] = []
	for first in [false, true]:
		await _until(idle)
		if first:
			faces._faces.erase(0)
		else:
			faces.of(0)
			await _until(idle)
			faces.redo(0)
		faces.of(0)
		drawn[0] = -1
		await _until(func(): return drawn[0] >= 0)
		worn[0] += 1
		faces.of(0)
		faces.redo(0)
		await kit.frames(12)
		if drawn[0] != worn[0]:
			wrong.append("%s face is that of the looks before" % ("a first" if first else "a changed"))
	faces._look_of = look_of
	return ", ".join(wrong)


## Waits for `done`, 100 frames at most.
func _until(done: Callable) -> void:
	for i in 100:
		if done.call():
			return
		await kit.node.get_tree().process_frame


## The count of a drag held still follows what the dwarves do under it: here, orders to cancel that are dug.
func _count_of_a_drag() -> String:
	var tool: int = main.sim.tool()
	var at: Vector3i = main.sim.dwarf_cell(0) + Vector3i.DOWN
	var from := at - Vector3i(2, 0, 2)
	var to := at + Vector3i(2, 0, 2)
	main.sim.set_view_level(at.y + 1)
	var by_level: bool = main.world.level_mode()
	main.world.set_level_mode(true)  # for the pointer to be looked at
	main.sim.set_tool(main.tool_index("dig_down"))
	var given: Dictionary = main.sim.order_area(from, to)
	main._orders_changed()
	main.sim.set_tool(main.tool_index("cancel"))
	main._drag = {"block": from}
	var before: String = main._check_area(to).text
	# A still pointer on the block the drag ends on, looked at just now.
	var pointer: Vector2 = main.camera.unproject_position(Vector3(to) + Vector3(0.5, 1.0, 0.5))
	main._update_hover(pointer)
	main._update_hover(pointer)
	if main._hover_waits or not main.hover.hit or main._drag_end() != to:
		main._drag = {}
		return "the pointer is not on the end of the drag, or waits with nothing dug"
	main._check_area(to)
	var orders: int = main.sim.designated_blocks().size()
	for i in 600:  # not main.gd's frames, which would drop this drag
		main.sim.advance(kit.TICK)
		if main.sim.designated_blocks().size() < orders:
			break
	main._update_hover(pointer)  # the frame of the dig: the count waits with the hover, for one frame
	var waits: bool = main._hover_waits
	var held: String = main._check_area(to).text if waits else ""
	main._hover_terrain = -1  # as if another block was dug on the next frame
	main._update_hover(pointer)
	var over: bool = not main._hover_waits
	var told: String = main._check_area(to).text
	var due: String = main.sim.check_area(from, to).text
	main._drag = {}
	main.sim.order_area(from, to)
	main._orders_changed()
	main.sim.set_tool(tool)
	main.world.set_level_mode(by_level)
	if before == due:
		return "nothing dug under the drag: %s" % given.text
	if not waits or held != before:
		return "the count does not wait out the frame of a dig"
	if not over:
		return "the count waits longer than the frame of a dig"
	return "" if told == due else "the drag says '%s', not '%s'" % [told, due]


## A new game on another seed has as many dwarves as the one before.
func _dwarves_of_a_new_seed() -> String:
	var sim := TerrierSim.new()
	sim.set_dwarf_count(5)
	sim.seed = 43
	var count: int = sim.dwarf_count()
	sim.free()
	return "" if count == 5 else "%d dwarves on a new seed, not 5" % count


## What a dwarf sees is drawn again as soon as its picture has another size, with the window's: a new one holds anything.
func _eye_resized() -> String:
	Engine.time_scale = 1.0
	main.eye.open(0)
	await kit.frames(6)
	var window: Window = main.get_window()
	var size := window.size
	var was: Vector2i = main.eye.view_size()
	var resized := 0
	var most := 0.0
	for i in 12:
		main.eye._wait = 10.0  # the next drawing is not due
		window.size = size - Vector2i(40 * (1 + i / 3), 0)
		await kit.frames(1)
		if main.eye.view_size() != was:
			was = main.eye.view_size()
			resized += 1
			var shown: Image = main.eye._view.get_texture().get_image()
			main.eye._wait = 0.0
			await kit.frames(1)
			most = maxf(most, _differ(shown, main.eye._view.get_texture().get_image()))
	window.size = size
	main.eye._wait = 0.0
	await kit.frames(6)
	print("stale: his picture resized %d times, at most %.0f %% off its next drawing" % [resized, 100.0 * most])
	if resized == 0:
		return "his picture is not resized"
	return "" if most < 0.2 else "resized, what a dwarf sees is garbage until its next drawing"


## The share of the points of two pictures of a size that are not alike.
func _differ(a: Image, b: Image) -> float:
	var off := 0
	var all := 0
	for y in range(0, a.get_height(), 4):
		for x in range(0, a.get_width(), 4):
			var c := a.get_pixel(x, y)
			var d := b.get_pixel(x, y)
			all += 1
			off += int(absf(c.r - d.r) + absf(c.g - d.g) + absf(c.b - d.b) > 0.3)
	return float(off) / all


## F3 gives no cost for what a sleeping dwarf sees: nothing is drawn.
func _eye_asleep() -> String:
	main.sim.set_needs(true)
	main.sim.set_dwarf_needs(0, 1.0, 0.0)
	if not await kit.step_until(func(): return main.dwarves[0].eyes_shut(), 120.0):
		return "very tired, he does not sleep"
	Engine.time_scale = 1.0
	kit.key(KEY_F3)
	await kit.real_seconds(2.0)
	var told := ""
	for line: String in main.perf._label.text.split("\n"):
		if line.begins_with("dwarf's eyes"):
			told = line
	var drawing: bool = main.eye.drawing()
	kit.key(KEY_F3)
	main.eye.close()
	main.sim.set_needs(false)
	print("stale: asleep, F3 says '%s'" % told)
	return "" if not drawing and not told.contains("GPU") else "asleep, F3 gives a cost for his eyes"
