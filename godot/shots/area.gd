extends RefCounted
## Shots 37 to 39, an area ordered by a drag of the dig tool (key 1), last of the run
## (`--area-only` runs it alone), on a new game of the seed-42 world with 4 dwarves, free time off.
## On the map, on the dwarves' level, a drag over the meadow west of the mountain (PIT, floor
## cells: their floor blocks are ordered dug), as a player does: its preview mid-drag (37a), then
## the queued area (37b); fails unless every block of it is ordered. In 3D, the level cut on the
## same level, a room drawn in one drag into the mountain's west face (FACE, 4 by 4 blocks: only
## its face is in a dwarf's reach now): its preview, translucent with a strong edge, over the
## blocks it selects (37c), then the orders it gave (37d): the whole room, as digging its face
## brings the rest in reach (Sim::order_area); fails unless every block of it is ordered. Then a
## drag preview over the dwarves' raised strip of meadow (GROUND: grass tiles, a tree, ramps, the
## dwarves), the grass and what stands on it showing through the fill (37e); the drag is dropped
## without ordering (the tool picked again), and fails when a corner is not in sight. Then
## the dwarves dig it from its face inward: caught when at least 3 dig at once, time stopped (38a
## in 3D, 38b on the map); fails unless that happens. Last everything dug (39a on the map, 39b in
## 3D); fails unless every ordered block is. Last, the level cut off, drags along one row each
## by mouse moves on a straight screen line (ROWS): along the mountain's tall west face, at its
## foot (39c), on its bottom row drifting up the face (39d), on it past the face's end over open
## meadow (39e), from it over open meadow only (39f, nothing to dig), then over the meadow where it
## dips (39g); each fails unless its area is the row, one block wide, and the HUD's count and the
## orders given match (main._drag_end, TerrierSim.check_area).

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarves' level: they stand at y = 7 on the meadow, the face's foot blocks are walls there.
const LEVEL := 7
## The map's drag: corner cells (x, z) on the meadow, clear of trees and boulders.
const PIT := [Vector2i(14, 18), Vector2i(17, 20)]
## The 3D drag: corner blocks on the level of a room four blocks along the mountain's west face
## (x = 22) and four deep into it.
const FACE := [Vector3i(22, LEVEL, 21), Vector3i(25, LEVEL, 24)]
## The preview shot over the meadow: corner blocks on the floor level of the dwarves' raised
## strip (y = 6), a tree at (20, 7, 20), ramps along z = 23 and x = 14, lower ground east of x = 14.
const GROUND := [Vector3i(21, LEVEL - 1, 20), Vector3i(12, LEVEL - 1, 25)]
## The row drags (shots 39c to 39g), each pressed on `first`, the mouse moved on a straight screen
## line between the points of `path` as drawn (the press, then the release) and drifting
## `up` pixels up the screen past the start, in the view centred on `at` at `zoom` (`START`: the
## game's start view). Each on a new game unless `keep`. Each fails unless every order it gives
## is in `first`'s row along z, the HUD says `readout` before the release when given, the
## release orders `given` blocks when given, and its line ends in "`blocks` blocks" (the
## rectangle's) or is `says`. Along the mountain's tall west face (x = 22 from z = 21 to 24, rock
## up to y = 13; the face steps back to x = 23 at z = 25): on the meadow at its foot with Dig
## down, where the ground dips under the face at z = 24 and the cursor ray meets the rock below
## the meadow (39c); on the face's bottom row of rock (y = 7) with Dig, half a block up the face
## (39d), then straight past the face's end at z = 24, where the row runs on over open meadow, so
## the box shrinks to the 4 rock blocks (39e); from that ordered face over the open meadow: nothing
## to dig, nothing ordered (39f). Last on the meadow (y = 6) with Dig down, whose ground dips a
## level past z = 23 (39g).
const START := Vector3(24, 8, 24)
const ROWS := [
	{"name": "39c_area_row_cliff_foot_3d", "tool": KEY_4, "first": Vector3i(21, 6, 21), "blocks": 4,
		"path": [Vector3(21.5, 7, 21.5), Vector3(21.5, 7, 24.5)], "at": START, "zoom": 24.0},
	{"name": "39d_area_row_cliff_face_3d", "tool": KEY_1, "first": Vector3i(22, 7, 21), "blocks": 4,
		"path": [Vector3(22, 7.5, 21.5), Vector3(22, 7.5, 24.5)], "up": 12.0, "at": START, "zoom": 24.0},
	{"name": "39e_area_row_cliff_past_face_3d", "tool": KEY_1, "first": Vector3i(22, 7, 21), "blocks": 7,
		"path": [Vector3(22, 7.5, 21.5), Vector3(22, 7.5, 27.5)], "at": START, "zoom": 24.0,
		"readout": "Dig: 1 × 7, 4 blocks to dig", "given": 4},
	{"name": "39f_area_nothing_3d", "tool": KEY_1, "first": Vector3i(22, 7, 21), "keep": true,
		"path": [Vector3(22, 7.5, 21.5), Vector3(18.5, 7.5, 21.5)], "at": START, "zoom": 24.0,
		"readout": "Dig: 5 × 1, nothing to dig here", "given": 0, "says": "Can't dig: already ordered"},
	{"name": "39g_area_row_meadow_3d", "tool": KEY_4, "first": Vector3i(17, 6, 22), "blocks": 4,
		"path": [Vector3(17.5, 7, 22.5), Vector3(17.5, 7, 25.5)], "at": Vector3(17, LEVEL, 22.5),
		"zoom": 11.0},
]
## Dwarves digging at once for the 38 shots.
const AT_ONCE := 3

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("area shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(4)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	await kit.park_mouse()
	if not await kit.pick_tool(KEY_1):
		return false
	return await _map_drag() and await _drag_3d() and await _preview_on_ground() and await _dig() \
		and await _row_drags()


## The drag over PIT on the map: its preview, then every block of it queued.
func _map_drag() -> bool:
	main.set_view_2d(true)
	_look_at(Vector2(18.0, 20.5), 4.0)
	await kit.seconds(0.3)
	var a := _cell_on_screen(PIT[0])
	var b := _cell_on_screen(PIT[1])
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	await kit.shot("37a_area_drag_map")
	_press(b, false)
	await kit.seconds(0.3)
	var cells: int = (PIT[1].x - PIT[0].x + 1) * (PIT[1].y - PIT[0].y + 1)
	var ordered: int = main.sim.designated_blocks().size()
	print("area_map_drag ordered=%d cells=%d message='%s'" % [ordered, cells, main.message.text])
	if ordered != cells:
		return kit.fail("area shots: the map drag ordered %d blocks of %d (%s)" % [
			ordered, cells, main.message.text])
	await kit.park_mouse()
	await kit.shot("37b_area_queued_map")
	return true


## The drag over FACE in 3D, the level cut on: its preview, then the orders it gave (the whole
## room).
func _drag_3d() -> bool:
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = Vector3(20.5, LEVEL, 21.5)
	main.rig.set_zoom(11.0)
	await kit.seconds(1.0)
	var a := _block_on_screen(FACE[0])
	var b := _block_on_screen(FACE[1])
	if a.is_empty() or b.is_empty():
		return kit.fail("area shots: a corner of FACE is not in sight in 3D")
	var before: int = main.sim.designated_blocks().size()
	_press(a.screen, true)
	await kit.seconds(0.2)
	kit.hover(b.screen)
	await kit.seconds(0.3)
	await kit.shot("37c_area_drag_3d")
	_press(b.screen, false)
	await kit.seconds(0.3)
	var given: int = main.sim.designated_blocks().size() - before
	var blocks: int = (FACE[1].x - FACE[0].x + 1) * (FACE[1].z - FACE[0].z + 1)
	print("area_3d_drag ordered=%d blocks=%d message='%s'" % [given, blocks, main.message.text])
	if given != blocks:
		return kit.fail("area shots: the 3D drag ordered %d blocks of %d, expected the whole room (%s)" % [
			given, blocks, main.message.text])
	await kit.park_mouse()
	await kit.shot("37d_area_queued_3d")
	return true


## A drag preview over GROUND in 3D, shot mid-drag, then dropped: picking the tool again ends a
## drag without an order.
func _preview_on_ground() -> bool:
	var was: Vector3 = main.rig.position
	main.rig.position = Vector3(17.0, LEVEL, 22.5)
	await kit.seconds(1.0)
	var a := _block_on_screen(GROUND[0])
	var b := _block_on_screen(GROUND[1])
	if a.is_empty() or b.is_empty():
		return kit.fail("area shots: a corner of GROUND is not in sight in 3D")
	var before: int = main.sim.designated_blocks().size()
	_press(a.screen, true)
	await kit.seconds(0.2)
	kit.hover(b.screen)
	await kit.seconds(0.3)
	await kit.shot("37e_area_drag_ground_3d")
	main.set_tool(0)
	_press(b.screen, false)
	await kit.park_mouse()
	main.rig.position = was
	await kit.seconds(1.0)
	if main.sim.designated_blocks().size() > before:
		return kit.fail("area shots: the dropped preview gave orders")
	return true


## The dwarves at work: caught with AT_ONCE or more digging at once, then everything dug.
func _dig() -> bool:
	var ordered: Array = main.sim.designated_blocks()
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	var most := 0
	while _digging() < AT_ONCE:
		most = maxi(most, _digging())
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("area shots: never %d dwarves digging at once in 30 s (at most %d)" % [
				AT_ONCE, most])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	print("area_digging dwarves=%d of %d tasks_left=%d" % [_digging(), main.sim.dwarf_count(),
		main.sim.designated_blocks().size()])
	await _frames(20)
	await kit.shot("38a_area_digging_3d")
	main.set_view_2d(true)
	_look_at(Vector2(22.5, 21.0), 4.0)
	await _frames(5)
	await kit.shot("38b_area_digging_map")
	Engine.time_scale = FAST
	start = Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("area shots: orders left after 90 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	for block in ordered:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if error != "nothing to dig there":
			return kit.fail("area shots: %s not dug (%s)" % [block, error])
	print("area_done blocks=%d" % ordered.size())
	await kit.seconds(0.3)
	await kit.shot("39a_area_dug_map")
	main.set_view_2d(false)
	await kit.seconds(0.8)
	await kit.shot("39b_area_dug_3d")
	main.set_level_cut(false)
	return true


## The ROWS drags, the level cut off.
func _row_drags() -> bool:
	main.set_level_cut(false)
	for row in ROWS:
		if not row.get("keep", false):
			main.sim.set_dwarf_count(4)
			main.add_dwarf_views()
			main._refresh_markers()
		if not await _row_drag(row):
			return false
	return true


## One of ROWS, shot mid-drag.
func _row_drag(row: Dictionary) -> bool:
	if not await kit.pick_tool(row.tool):
		return false
	main.rig.position = row.at
	main.rig.set_zoom(row.zoom)
	await kit.seconds(1.0)
	var path: Array[Vector2] = []
	for p in row.path:
		path.append(main.camera.unproject_position(p))
	var a: Vector2 = path[0]
	var b: Vector2 = path[-1]
	var up: Vector2 = (b - a).orthogonal().normalized()
	up *= -row.get("up", 0.0) if up.y > 0.0 else row.get("up", 0.0)  # up the screen
	var before: Array = main.sim.designated_blocks()
	kit.hover(a)
	await kit.seconds(0.2)
	_press(a, true)
	await kit.seconds(0.2)
	var first: Vector3i = main._drag.get("block", Vector3i(-1, -1, -1))
	var steps := int(a.distance_to(b) / 3.0)
	for i in range(1, steps + 1):
		var t := float(i) / steps
		kit.hover(a.lerp(b, t) + up * minf(1.0, 4.0 * t))
		await kit.node.get_tree().process_frame
	await kit.seconds(0.3)
	var readout: String = main.message.text
	await kit.shot(row.name)
	_press(b + up, false)
	await kit.seconds(0.3)
	var given := 0
	var off: Array = []
	for block in main.sim.designated_blocks():
		if block not in before:
			given += 1
			if block.x != first.x:
				off.append(block)
	var says: String = main.message.text
	print("area_row_drag %s from=%s readout='%s' says='%s' given=%d off_row=%s" % [row.name, first,
		readout, says, given, off])
	var wrong: Array[String] = []
	if first != row.first:
		wrong.append("started on %s, not %s" % [first, row.first])
	if not off.is_empty():
		wrong.append("orders off its row %s" % [off])
	if row.has("readout") and readout != row.readout:
		wrong.append("the HUD said '%s' while dragging, not '%s'" % [readout, row.readout])
	if row.has("given") and given != row.given:
		wrong.append("%d orders, not %d" % [given, row.given])
	if row.has("blocks") and not says.ends_with(" %d blocks" % row.blocks):
		wrong.append("'%s', not a rectangle of %d blocks" % [says, row.blocks])
	if row.has("says") and says != row.says:
		wrong.append("'%s', not '%s'" % [says, row.says])
	if not wrong.is_empty():
		return kit.fail("area shots: %s: %s" % [row.name, "; ".join(wrong)])
	await kit.park_mouse()
	return true


## How many dwarves are digging now.
func _digging() -> int:
	var n := 0
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_activity(i) == "digging":
			n += 1
	return n


## The pick of `block` in 3D nearest the centre of its top as drawn (cut at the level), with its
## "screen" point; empty when it is not in sight.
func _block_on_screen(block: Vector3i) -> Dictionary:
	var top: Vector3 = Vector3(block) + Vector3(0.5, minf(1.0, main.world.cut_height() - block.y), 0.5)
	var centre: Vector2 = main.camera.unproject_position(top)
	return kit.find_block(func(h): return h.block == block,
		func(h): return h.screen.distance_to(centre))


## `n` frames drawn (time may be stopped).
func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## Where cell `c` (x, z) of the map is on screen: its centre.
func _cell_on_screen(c: Vector2i) -> Vector2:
	var local: Vector2 = (Vector2(c) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


## Presses (`down`) or releases the left button at `pos`, as the mouse does.
func _press(pos: Vector2, down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)
