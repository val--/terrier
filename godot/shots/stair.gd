extends RefCounted
## Shots 58 to 61, a stair ordered by a drag of the stair tool (key 7; R turns it from down to
## up and back, the tool bar saying which); `--stair-only` runs it alone (in no other run), on a
## new game of the seed-42 world with one dwarf, free time off, the map's legend off, on his
## level (LEVEL). A stair down over the meadow (the first start and way from the floor blocks of
## the area shots' pit whose stair of STEPS steps the sim takes whole): its preview mid-drag in
## 3D (58a: translucent wedges seen through the ground), dropped (the tool picked again). R: a
## stair up into the mountain's west face (the first wall in FACE whose stair east, UP_LEN
## columns, takes 3 steps or more): its preview on the map (58b: `▲`, `+1`, `+2`... and the step
## where it stops veiled with a `×`) and in 3D, the level cut off, from the side the face shows
## (58c), dropped; R again. Then the stair down dragged on the map: its preview (58d: `▼`, `-1`,
## `-2`...), released: the queued stair on the map (59a) and in 3D (59b); fails unless all STEPS
## steps are ordered and the HUD said so. The dwarf digs it: caught on its third step or lower,
## time stopped, in 3D and on the map at his level (60a, 60b), and in 3D from the top (60c). All dug (fails unless every step
## is a ramp facing the start): in 3D, the level cut at the stair's bottom (61a) and its top
## (61b); then a dig down ordered on the meadow past the top makes the dwarf walk up from the
## bottom: caught mid-stair, time stopped, at his level in 3D and on the map (61c, 61d); fails
## unless he walks up it with his feet on the ramp's slope. The map (59a) shows the queued steps
## below the level dimmed with their offset; underground (60a, 61a, 61c, the maps) the step above
## shows through as an outline on the caps, a lighter wall on the map.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The dwarves' level on the meadow (floor blocks at LEVEL - 1).
const LEVEL := 7
const STEPS := 5
## The pit's floor cells of the area shots (x 14 to 17, z 18 to 20), where a stair start is looked
## for, and the mountain's west face: a foot wall at the dwarves' level, east into the rock.
const PIT := [Vector2i(14, 18), Vector2i(17, 20)]
## The mountain's west face is looked for there: the first wall at the dwarves' level (x, z in
## FACE) whose stair up east, UP_LEN columns, the sim takes for 3 steps or more.
const FACE := [Vector2i(18, 18), Vector2i(26, 26)]
const UP_LEN := 12

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("stair shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.legend_on = false
	main._layout_hud()
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	await kit.park_mouse()
	if not await kit.pick_tool(KEY_7):
		return false
	var down := _down_start()
	if down.is_empty():
		return kit.fail("stair shots: no %d-step stair down from the pit's floor" % STEPS)
	print("stair_down from=%s to=%s steps=%s" % [down.from, down.to, down.check.steps])
	return await _preview_3d(down) and await _preview_up() and await _order_down(down) \
		and await _dig(down) and await _walk_up(down)


## The first start in PIT and way (east, south, west, north) whose stair of STEPS steps down the
## sim takes whole: {from, to, check}; empty when none.
func _down_start() -> Dictionary:
	for z in range(PIT[0].y, PIT[1].y + 1):
		for x in range(PIT[0].x, PIT[1].x + 1):
			for way in [Vector3i(1, 0, 0), Vector3i(0, 0, 1), Vector3i(-1, 0, 0), Vector3i(0, 0, -1)]:
				var from := Vector3i(x, LEVEL - 1, z)
				var to: Vector3i = from + way * (STEPS - 1)
				var check: Dictionary = main.sim.check_stair(from, to)
				if check.get("given", 0) == STEPS and not check.has("stop"):
					return {"from": from, "to": to, "check": check}
	return {}


## The ramp down drag in 3D, the level cut on: shot mid-drag, dropped.
func _preview_3d(down: Dictionary) -> bool:
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = _middle(down.check.steps) + Vector3(0, 2, 0)
	main.rig.set_zoom(12.0)
	await kit.seconds(1.0)
	var a := _block_on_screen(down.from)
	# The end: any block of its column (the drag ends on the column, main._drag_end).
	var to: Vector3i = down.to
	var aim: Vector2 = main.camera.unproject_position(Vector3(to) + Vector3(0.5, 1.0, 0.5))
	var b := kit.find_block(func(h): return h.block.x == to.x and h.block.z == to.z,
		func(h): return h.screen.distance_to(aim))
	if a.is_empty() or b.is_empty():
		return kit.fail("stair shots: the down stair's start (%s) or end (%s) is not in sight in 3D" % [
			not a.is_empty(), not b.is_empty()])
	_press(a.screen, true)
	await kit.seconds(0.2)
	kit.hover(b.screen)
	await kit.seconds(0.4)
	print("stair_down_preview_3d say='%s' wedges=%d" % [main.message.text,
		main._stair_preview.get_child_count()])
	await kit.shot("58a_stair_down_drag_3d")
	return await _drop(KEY_7, b.screen, "58a")


## The ramp up drag into the face, on the map then in 3D with the level cut off: shot mid-drag,
## dropped.
func _preview_up() -> bool:
	if not await _stair_way("Stair up"):
		return false
	var up_from := Vector3i(-1, -1, -1)
	for z in range(FACE[0].y, FACE[1].y + 1):
		for x in range(FACE[0].x, FACE[1].x + 1):
			var from := Vector3i(x, LEVEL, z)
			var check: Dictionary = main.sim.check_stair(from, from + Vector3i(UP_LEN - 1, 0, 0))
			if up_from.x < 0 and check.get("given", 0) >= 3:
				up_from = from
	if up_from.x < 0:
		return kit.fail("stair shots: no stair up into the face")
	var to := up_from + Vector3i(UP_LEN - 1, 0, 0)
	print("stair_up from=%s check=%s" % [up_from, main.sim.check_stair(up_from, to)])
	main.set_view_2d(true)
	_look_at(Vector2(up_from.x + UP_LEN / 2.0, up_from.z + 0.5), 4.0)
	await kit.seconds(0.3)
	_press(_cell_on_screen(up_from), true)
	await kit.seconds(0.2)
	kit.hover(_cell_on_screen(to))
	await kit.seconds(0.3)
	var say: String = main.message.text
	print("stair_up_preview_map from=%s say='%s'" % [main._drag.get("block"), say])
	if not say.begins_with("Stair up: "):
		return kit.fail("stair shots: the up drag's HUD says '%s'" % say)
	await kit.shot("58b_stair_up_drag_map")
	if not await _drop(KEY_7, _cell_on_screen(to), "58b"):
		return false
	main.set_view_2d(false)
	main.set_level_cut(false)
	main.rig.position = Vector3(up_from.x + 4.0, LEVEL + 4.0, up_from.z)
	main.rig.set_zoom(20.0)
	var a := {}
	for turn in 4:  # turned until the face shows
		await kit.seconds(1.0)
		var aim: Vector2 = main.camera.unproject_position(Vector3(up_from) + Vector3(0.5, 0.5, 0.5))
		a = kit.find_block(func(h): return h.block == up_from,
			func(h): return h.screen.distance_to(aim))
		if not a.is_empty():
			break
		main.rig.rotate_step(1)
	if a.is_empty():
		return kit.fail("stair shots: the up stair's start is not in sight in 3D")
	_press(a.screen, true)
	await kit.seconds(0.2)
	# Up the face onto the mountain: the column of the block under the cursor (main._drag_end);
	# the furthest column in sight.
	var b := {}
	for k in range(UP_LEN - 1, 1, -1):
		var end := up_from + Vector3i(k, 0, 0)
		var aim: Vector2 = main.camera.unproject_position(Vector3(end.x + 0.5, 14.0, end.z + 0.5))
		b = kit.find_block(func(h): return h.block.x == end.x and h.block.z == end.z \
			and h.block.y >= LEVEL, func(h): return h.screen.distance_to(aim) if _clear(h.screen) else INF)
		if not b.is_empty():
			break
	if b.is_empty():
		return kit.fail("stair shots: the up stair's end column is not in sight in 3D")
	kit.hover(b.screen)
	await kit.seconds(0.4)
	# Not 58b's drag: this one ends on the furthest column in sight, so it has fewer steps.
	print("stair_up_preview_3d to=%s say='%s' wedges=%d" % [b.block, main.message.text,
		main._stair_preview.get_child_count()])
	await kit.shot("58c_stair_up_drag_3d")
	return await _drop(KEY_7, b.screen, "58c") and await _stair_way("Stair down")


## The ramp down drag on the map: its preview, released: every step queued.
func _order_down(down: Dictionary) -> bool:
	main.set_view_2d(true)
	var mid := _middle(down.check.steps)
	_look_at(Vector2(mid.x, mid.z), 4.0)
	await kit.seconds(0.3)
	var a := _cell_on_screen(Vector3i(down.from))
	var b := _cell_on_screen(Vector3i(down.to))
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	var readout: String = main.message.text
	await kit.shot("58d_stair_down_drag_map")
	_press(b, false)
	await kit.seconds(0.3)
	var said: String = main.message.text
	var ordered: Array = main.sim.order_marks().filter(func(m): return m.carve)
	print("stair_down_ordered readout='%s' say='%s' ramps=%d" % [readout, said, ordered.size()])
	if ordered.size() != STEPS or not said.begins_with("Stair down ordered: %d steps" % STEPS) \
			or not readout.begins_with("Stair down: %d steps" % STEPS):
		return kit.fail("stair shots: %d ramps ordered of %d ('%s', '%s')" % [ordered.size(), STEPS,
			readout, said])
	await kit.park_mouse()
	await kit.shot("59a_stair_queued_map")
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = mid + Vector3(0, 2, 0)
	main.rig.set_zoom(12.0)
	await kit.seconds(1.0)
	await kit.shot("59b_stair_queued_3d")
	return true


## The dwarf digs: caught on the third step or lower, then everything dug.
func _dig(down: Dictionary) -> bool:
	var steps: Array = down.check.steps
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while main.sim.dwarf_cell(0).y > steps[2].y:
		if Time.get_ticks_msec() - start > 60000:
			Engine.time_scale = 1.0
			return kit.fail("stair shots: the dwarf never reached the third step in 60 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	var at: Vector3i = main.sim.dwarf_cell(0)
	print("stair_digging dwarf=%s orders_left=%d" % [at, main.sim.designated_blocks().size()])
	await _at_level(at, "60a_stair_digging_3d", "60b_stair_digging_map")
	main.sim.set_view_level(LEVEL)  # from the top: the stair's mouth, the queued steps under it
	main._on_level_changed()
	main.set_view_2d(false)
	await _frames(25)
	await kit.shot("60c_stair_digging_top_3d")
	Engine.time_scale = FAST
	start = Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 120000:
			Engine.time_scale = 1.0
			return kit.fail("stair shots: orders left after 120 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	for block in steps:
		if main.sim.ramp_at(block) != down.check.rises[0]:
			return kit.fail("stair shots: %s is not a ramp rising %s" % [block, down.check.rises[0]])
	print("stair_done steps=%d dwarf=%s" % [steps.size(), main.sim.dwarf_cell(0)])
	main.set_view_2d(false)
	main.set_level_cut(true)
	var mid := _middle(steps)
	main.rig.position = mid + Vector3(0, 2, 0)
	main.rig.set_zoom(12.0)
	for shot in [["61a_stair_done_bottom_3d", steps[-1].y], ["61b_stair_done_top_3d", LEVEL]]:
		main.sim.set_view_level(shot[1])
		main._on_level_changed()
		await kit.seconds(1.2)
		await kit.shot(shot[0])
		if not kit.crowns_agree("stair shots, " + shot[0]):
			return false
	return true


## A dig down on the meadow past the stair's top: the dwarf walks up it, caught mid-stair.
func _walk_up(down: Dictionary) -> bool:
	var steps: Array = down.check.steps
	var away: Vector3i = down.check.rises[0]  # past the stair's top: the way its ramps rise
	var given := false
	main.sim.set_tool(3)
	for k in range(3, 8):
		if main.sim.order(steps[0] + away * k, Vector3i.ZERO).is_empty():
			given = true
			print("stair_walk_up dig_down=%s" % [steps[0] + away * k])
			break
	if not given:
		return kit.fail("stair shots: no dig down past the stair's top")
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	var from: Vector3i = main.sim.dwarf_cell(0)
	while not (main.sim.dwarf_cell(0) in [steps[1], steps[2]] and main.sim.dwarf_cell(0) != from):
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("stair shots: the dwarf did not walk up the stair (at %s)" % [
				main.sim.dwarf_cell(0)])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	var at: Vector3i = main.sim.dwarf_cell(0)
	# His feet on the stair's slope where he is shown (not over or under it).
	var feet: Vector3 = main.sim.dwarf_position(0)
	var ground: float = main.sim.ground_height(feet.x, feet.z, feet.y)
	var move: Dictionary = main.sim.dwarf_move(0)
	print("stair_walking from=%s at=%s feet=%s ground=%.3f move=%s progress=%.2f" % [from, at,
		feet, ground, move.kind, move.progress])
	if absf(feet.y - ground) > 0.02:
		return kit.fail("stair shots: his feet are %.2f off the stair's slope" % (feet.y - ground))
	await _at_level(at, "61c_stair_walk_up_3d", "61d_stair_walk_up_map")
	Engine.time_scale = 1.0
	await kit.seconds(0.2)
	return true


## Shots of the 3D view and the map at the level of `cell`, time stopped.
func _at_level(cell: Vector3i, name_3d: String, name_map: String) -> void:
	main.sim.set_view_level(cell.y)
	main._on_level_changed()
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = Vector3(cell.x + 0.5, cell.y + 2, cell.z + 0.5)
	main.rig.set_zoom(10.0)
	await _frames(25)
	await kit.shot(name_3d)
	main.set_view_2d(true)
	_look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 4.0)
	await _frames(5)
	await kit.shot(name_map)


## A screen point clear of the help panel (top) and the tool bar (bottom), where a hover picks.
func _clear(at: Vector2) -> bool:
	return at.y > 130.0 and at.y < main.get_viewport().get_visible_rect().size.y - 100.0


## R with the stair tool: its stairs go the other way; fails unless the tool bar then says `name`.
func _stair_way(name: String) -> bool:
	kit.key(KEY_R)
	await kit.seconds(0.2)
	var label: Label = main.tools.get_child(6).get_child(0)
	print("stair_way say='%s' tool_bar='%s'" % [main.message.text, label.text])
	if label.text != "7 %s" % name or main.sim.stair_name() != name:
		return kit.fail("stair shots: R left the tool bar at '%s', not '%s'" % [label.text, name])
	return true


## Drops a drag under way: the tool picked again, then the release (no order). Fails when one
## was given.
func _drop(tool: Key, at: Vector2, name: String) -> bool:
	var before: int = main.sim.designated_blocks().size()
	await kit.pick_tool(tool)
	_press(at, false)
	await kit.park_mouse()
	if main.sim.designated_blocks().size() != before:
		return kit.fail("stair shots: %s: the dropped drag gave orders" % name)
	return true


## The middle of `blocks` (the centre of their tops).
func _middle(blocks: Array) -> Vector3:
	var sum := Vector3.ZERO
	for b in blocks:
		sum += Vector3(b) + Vector3(0.5, 1.0, 0.5)
	return sum / blocks.size()


## The pick of `block` in 3D nearest the centre of its top as drawn (cut at the level), with its
## "screen" point; empty when it is not in sight.
func _block_on_screen(block: Vector3i) -> Dictionary:
	var at: Vector3 = Vector3(block) + Vector3(0.5, minf(1.0, main.world.cut_height() - block.y), 0.5)
	var centre: Vector2 = main.camera.unproject_position(at)
	return kit.find_block(func(h): return h.block == block,
		func(h): return h.screen.distance_to(centre))


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## Where the cell of `c` (x, z) is on the map: its centre.
func _cell_on_screen(c: Vector3i) -> Vector2:
	var local: Vector2 = (Vector2(c.x, c.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


func _press(pos: Vector2, down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)


func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)
