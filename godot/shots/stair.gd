extends RefCounted
## Shots 58 to 61, a stair ordered by a drag of the stair tool (key 7; R turns it from down to
## up and back, the tool bar saying which); `--stair-only` runs it alone (in no other run), on a
## new game of the seed-42 world with one dwarf, free time off, the map's legend off, on his
## level (LEVEL). A stair down over the meadow (the first start and way from the floor blocks of
## the area shots' pit whose stair of STEPS steps the sim takes whole): its preview mid-drag on
## the map in the map-first layout's split, its 3D half showing it (58a: translucent wedges seen
## through the ground), dropped (the tool picked again). R: a stair up into the mountain's west
## face (the first wall in FACE whose stair east, UP_LEN columns, takes 3 steps or more): its
## preview on the map (58b: `⇒` on orange, `+1`, `+2`... and the step where it stops veiled with
## a `×`), dropped; R again. Then the stair down dragged on the map: its preview (58d: `⇒`, `-1`,
## `-2`...), released: the queued stair on the map (59a) and in 3D (59b); fails unless all STEPS
## steps are ordered and the HUD said so, and unless every step shows on the map, previewed and
## queued, the arrow it will have built (ARROWS, TerrierSlice.stair_signs). From the order on
## game time stands still and the game runs by hand (kit.gd `step_until`). The dwarf digs it:
## caught on its third step or lower, in 3D and on the map at his level (60a, 60b: fails unless
## the stair's sign shows under him), and in 3D from the top (60c). All dug (fails unless every
## step is a ramp facing the start): in 3D, the level cut at the stair's bottom (61a) and its top
## (61b), each failing when L's message names another level; the hover on a step, on the map at
## the stair's middle level (61e: every step outlined, the arrows up the stair with each step's
## level offset; fails unless the readout names the levels it links and its steps); zoomed in on
## its top step beside a ramp of the slope (61f: `⇒` beside `▲`). Then a dig down ordered on the
## meadow past the top makes the dwarf walk up from the bottom: caught mid-stair, at his level in
## 3D and on the map (61c, 61d: the dig down outlined with its `+3`, no stair sign; the stair's
## sign under him); fails unless he walks up it with his feet on the ramp's slope. Underground
## (60a, 61a, 61c, the maps) the step above shows through as an outline on the caps, a lighter
## wall on the map; built, each step shows an arrow the way up (`⇒`...) on a grey-blue fill, with
## its level offset.

const ShotKit := preload("res://shots/kit.gd")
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
## A straight stair's sign on the map, by the way its ramps rise (slice.rs `climb_arrow`).
const ARROWS := {Vector3i(1, 0, 0): "⇒", Vector3i(-1, 0, 0): "⇐", Vector3i(0, 0, 1): "⇓",
	Vector3i(0, 0, -1): "⇑"}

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
	return await _down_in_split(down) and await _preview_up() and await _order_down(down) \
		and await _dig(down) and await _hover(down) and await _beside_ramp(down) \
		and await _walk_up(down)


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


## The ramp down drag on the map, shown in the split's 3D half: shot mid-drag, dropped.
func _down_in_split(down: Dictionary) -> bool:
	return await _drag_in_split(down.from, down.to, "58a_stair_down_drag_split", STEPS, KEY_7)


## A drag from `from` to `to` on the map in the map-first layout's split, whose 3D half (the level
## cut on) shows its stair: `want` wedges and boxes there, shot mid-drag as `name`, dropped (`tool`
## picked again). Then back to the old layout's 3D view.
func _drag_in_split(from: Vector3i, to: Vector3i, name: String, want: int, tool: Key) -> bool:
	main.map_first = true
	main.set_view_2d(true)
	main.set_inset(main.INSET_SPLIT)
	_look_at((Vector2(from.x, from.z) + Vector2(to.x, to.z)) / 2.0 + Vector2(0.5, 0.5), 4.0)
	await kit.seconds(1.0)
	_press(_cell_on_screen(from), true)
	await kit.seconds(0.2)
	kit.hover(_cell_on_screen(to))
	await kit.seconds(0.4)
	var shown: int = main._stair_preview.get_child_count()
	print("%s say='%s' shown=%d inset=%s" % [name, main.message.text, shown, main.inset.visible])
	if shown != want or not main.inset.visible:
		return kit.fail("stair shots: %s: %d wedges and boxes in the 3D half, not %d" % [name, shown, want])
	await kit.shot(name)
	var dropped := await _drop(tool, _cell_on_screen(to), name)
	main.set_inset(main.INSET_SMALL)
	main.map_first = false
	main.set_view_2d(false)
	return dropped


## The ramp up drag into the face, on the map: shot mid-drag, dropped.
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
	return await _stair_way("Stair down")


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
	if not _arrows_shown(down.check, "58d, the drag's preview"):
		return false
	await kit.shot("58d_stair_down_drag_map")
	_press(b, false)
	await kit.stop_time()  # the release is taken in that frame: no game time runs after the order
	await _frames(2)
	var said: String = main.message.text
	var ordered: Array = main.sim.order_marks().filter(func(m): return m.carve)
	print("stair_down_ordered readout='%s' say='%s' ramps=%d" % [readout, said, ordered.size()])
	if ordered.size() != STEPS or not said.begins_with("Stair down ordered: %d steps" % STEPS) \
			or not readout.begins_with("Stair down: %d steps" % STEPS):
		return kit.fail("stair shots: %d ramps ordered of %d ('%s', '%s')" % [ordered.size(), STEPS,
			readout, said])
	kit.hover(Vector2(24, 20))  # kit.park_mouse without its wait: game time stands still
	await _frames(3)
	if not _arrows_shown(down.check, "59a, the queued stair"):
		return false
	await kit.shot("59a_stair_queued_map")
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = mid + Vector3(0, 2, 0)
	main.rig.set_zoom(12.0)
	await _frames(25)
	await kit.shot("59b_stair_queued_3d")
	return true


## The dwarf digs: caught on the third step or lower, then everything dug.
func _dig(down: Dictionary) -> bool:
	var steps: Array = down.check.steps
	if not await kit.step_until(func(): return main.sim.dwarf_cell(0).y <= steps[2].y, 240.0):
		return kit.fail("stair shots: the dwarf never reached the third step in 240 game seconds")
	kit.settle_effects()
	var at: Vector3i = main.sim.dwarf_cell(0)
	print("stair_digging dwarf=%s orders_left=%d" % [at, main.sim.designated_blocks().size()])
	await _at_level(at, "60a_stair_digging_3d", "60b_stair_digging_map")
	if not _under_dwarf("60b"):
		return false
	main.sim.set_view_level(LEVEL)  # from the top: the stair's mouth, the queued steps under it
	main._on_level_changed()
	main.set_view_2d(false)
	await _frames(25)
	if not _toast_at_level("60c"):
		return false
	await kit.shot("60c_stair_digging_top_3d")
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 480.0):
		return kit.fail("stair shots: orders left after 480 game seconds")
	kit.settle_effects()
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
		await _frames(25)
		if not _toast_at_level(shot[0]):
			return false
		await kit.shot(shot[0])
		if not kit.crowns_agree("stair shots, " + shot[0]):
			return false
	return true


## Tool 1 over a step of the stair on its middle level: the whole stair outlined, the readout
## naming the levels it links.
func _hover(down: Dictionary) -> bool:
	if not await kit.pick_tool(KEY_1):
		return false
	var steps: Array = down.check.steps
	var mid: Vector3i = steps[steps.size() / 2]
	main.sim.set_view_level(mid.y)
	main._on_level_changed()
	main.set_view_2d(true)
	_look_at(Vector2(mid.x + 0.5, mid.z + 0.5), 4.0)
	await _frames(3)
	kit.hover(_cell_on_screen(mid))
	await _frames(3)
	var text: String = main.hover.get("stair_text", "")
	var cells: Array = main.hover.get("stair_cells", [])
	var want := "Straight stair · levels %d ↔ %d · %d steps" % [steps[-1].y, steps[0].y + 1, STEPS]
	print("stair_hover at=%s text='%s' cells=%d" % [mid, text, cells.size()])
	if text != want or cells.size() != steps.size():
		return kit.fail("stair shots: the hover says '%s' with %d cells, not '%s' with %d" % [text,
			cells.size(), want, steps.size()])
	await kit.shot("61e_stair_hover_map")
	kit.hover(Vector2(24, 20))
	await _frames(3)
	return true


## A dig down on the meadow past the stair's top: the dwarf walks up it, caught mid-stair.
func _walk_up(down: Dictionary) -> bool:
	var steps: Array = down.check.steps
	var away: Vector3i = down.check.rises[0]  # past the stair's top: the way its ramps rise
	var given := false
	var given_at := Vector3i.ZERO
	main.sim.set_tool(3)
	for k in range(3, 8):
		if main.sim.order(steps[0] + away * k, Vector3i.ZERO).is_empty():
			given = true
			given_at = steps[0] + away * k
			print("stair_walk_up dig_down=%s" % [given_at])
			break
	if not given:
		return kit.fail("stair shots: no dig down past the stair's top")
	var from: Vector3i = main.sim.dwarf_cell(0)
	var walking := func() -> bool:
		var cell: Vector3i = main.sim.dwarf_cell(0)
		return cell in [steps[1], steps[2]] and cell != from
	if not await kit.step_until(walking, 120.0):
		return kit.fail("stair shots: the dwarf did not walk up the stair (at %s)" % [
			main.sim.dwarf_cell(0)])
	kit.settle_effects()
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
	if not _under_dwarf("61d"):
		return false
	# The dig down given past the top shows, from the dwarf's level, as an order off the level:
	# outlined, no stair sign (not a step of the flight).
	if main.slice.stair_signs().has(Vector2i(given_at.x, given_at.z)):
		return kit.fail("stair shots: 61d, the dig down at %s shows a stair sign" % [given_at])
	return true


## Level LEVEL - 1, zoomed in on the stair's top step, on that level (its arrow full size), and
## the nearest ramp of the meadow's slope there (`▲`), for comparing the two (61f); fails unless
## the step shows its arrow and the ramp none.
func _beside_ramp(down: Dictionary) -> bool:
	var top: Vector3i = down.check.steps[0]
	var ramp := Vector3i(-1, -1, -1)
	for r in range(1, 4):
		for dz in range(-r, r + 1):
			for dx in range(-r, r + 1):
				var b := top + Vector3i(dx, 0, dz)
				if ramp.x < 0 and main.sim.ramp_at(b) != Vector3i.ZERO and not b in down.check.steps:
					ramp = b
	if ramp.x < 0:
		return kit.fail("stair shots: no ramp of the slope within 3 cells of the stair's top %s" % [top])
	main.sim.set_view_level(top.y)
	main._on_level_changed()
	main.set_view_2d(true)
	_look_at((Vector2(top.x, top.z) + Vector2(ramp.x, ramp.z)) / 2.0 + Vector2(0.5, 0.5), 8.0)
	await _frames(5)
	var signs: Dictionary = main.slice.stair_signs()
	var want: String = ARROWS[down.check.rises[0]]
	print("stair_beside_ramp top=%s ramp=%s signs=%s" % [top, ramp, signs])
	if signs.get(Vector2i(top.x, top.z)) != want or signs.has(Vector2i(ramp.x, ramp.z)):
		return kit.fail("stair shots: 61f, the top step shows '%s', not '%s', or the ramp a stair sign" % [
			signs.get(Vector2i(top.x, top.z)), want])
	await kit.shot("61f_stair_beside_ramp_map")
	return true


## Every step of `check` (TerrierSim.check_stair) shows on the map, as last drawn, as a built
## step will: the arrow up the stair (ARROWS); fails (as `name`) unless it does.
func _arrows_shown(check: Dictionary, name: String) -> bool:
	var signs: Dictionary = main.slice.stair_signs()
	for i in check.steps.size():
		var c := Vector2i(check.steps[i].x, check.steps[i].z)
		if signs.get(c) != ARROWS[check.rises[i]]:
			return kit.fail("stair shots: %s, step %s shows '%s', not '%s'" % [name, check.steps[i],
				signs.get(c), ARROWS[check.rises[i]]])
	return true


## The dwarf's cell on the map shown keeps a stair sign (drawn small over him); fails unless.
func _under_dwarf(name: String) -> bool:
	var at: Vector3i = main.sim.dwarf_cell(0)
	var sign: String = main.slice.stair_signs().get(Vector2i(at.x, at.z), "")
	print("stair_under_dwarf %s at=%s level=%d sign='%s'" % [name, at, main.sim.view_level(), sign])
	if sign.is_empty():
		return kit.fail("stair shots: %s, no stair sign under the dwarf at %s" % [name, at])
	return true


## The bottom message, if it is the level cut's, names the level shown; fails unless.
func _toast_at_level(name: String) -> bool:
	var said: String = main.message.text
	if said.begins_with("Level ") and not said.begins_with("Level %d " % main.sim.view_level()):
		return kit.fail("stair shots: %s, the message says '%s' on level %d" % [name, said,
			main.sim.view_level()])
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
