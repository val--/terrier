extends RefCounted
## The drag guard (`--drag-guard-only` runs it alone, in no other run): a drag under way is dropped,
## with no order and no script error, by whatever changes the frame its rectangle is laid in, or
## by a release where there is no block. Set up as map_first.gd (seed 42, the map-first layout, the
## small inset, the map on the dwarves' level), whose helpers it borrows. For each case a dig drag
## on the meadow, left held, then: Tab to the 3D view (it cancels the map's drag), the pointer moved
## there and released; Tab, then a press, a drag and a release in the 3D view (which takes no
## order: no drag starts there, a hint says so); V; a level down (PgDn); another tool's key (Dig
## down); a release over the tool bar; a release over the help text. Each fails unless the drag is gone, no block was
## ordered, no SCRIPT ERROR was printed, and the HUD's readout says the drag was dropped (or, in
## 3D, where orders are given). Shot 64: the readout after the release over the tool bar. Then the
## ladder tool, which is no drag: placed by a click, a level down sets its depth; fails
## unless it is still placed after a level down, its readout the ladder's, with nothing ordered
## and no script error, and unless Esc drops it.

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")


## Counts the script errors Godot prints ("SCRIPT ERROR: ..."), from any thread.
class ScriptErrors extends Logger:
	var count := 0
	var last := ""
	var _lock := Mutex.new()

	func _log_error(function: String, file: String, line: int, code: String, rationale: String,
			_editor_notify: bool, error_type: int, _script_backtraces: Array[ScriptBacktrace]) -> void:
		if error_type != ERROR_TYPE_SCRIPT:
			return
		_lock.lock()
		count += 1
		last = "%s (%s, %s:%d)" % [rationale if not rationale.is_empty() else code, function, file, line]
		_lock.unlock()

	func _log_message(_message: String, _error: bool) -> void:
		pass


var kit: ShotKit
var main: Node3D
var map_first: MapFirst
var errors := ScriptErrors.new()


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("drag guard: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(MapFirst.LEVEL)
	main.map_first = true
	main.legend_on = false
	main.set_view_2d(true)
	map_first._look_at(MapFirst.CENTRE)
	main.set_inset(main.INSET_SMALL)
	await kit.park_mouse()
	if not await kit.pick_tool("dig"):
		return false
	OS.add_logger(errors)
	var ok: bool = await _case("Tab", _tab, "Drag cancelled") \
		and await _case("a drag in the 3D view", _drag_in_3d, "Orders are given on the map (Tab)") \
		and await _case("V", _v, "3D view: split, half and half (drag cancelled)") \
		and await _case("level down", _level_down, "Drag cancelled") \
		and await _case("another tool", _other_tool, "Tool: %s (drag cancelled)" % main._tool_name(main.tool_index("dig_down"))) \
		and await _case("release over the tool bar", _release_over.bind(main.tools),
			"Drag dropped over the HUD", "64_drag_dropped_over_hud") \
		and await _case("release over the help text", _release_over.bind(main.help),
			"Drag dropped over the HUD") \
		and await _ladder_keeps()
	OS.remove_logger(errors)
	main.map_first = false
	main.set_view_2d(false)
	main.set_level_cut(false)
	return ok


## The ladder tool placed by a click on the first cell of the pit's area where a ladder a
## level down can start, then a level down (PgDn): it stays placed, one level deep, nothing
## ordered. Then dropped by Esc and the start put back.
func _ladder_keeps() -> bool:
	if not await kit.pick_tool("ladder"):
		return false
	var start := Vector2i(-1, -1)
	for z in range(MapFirst.PIT[0].y, MapFirst.PIT[1].y + 1):
		for x in range(MapFirst.PIT[0].x, MapFirst.PIT[1].x + 1):
			var check: Dictionary = main.sim.check_ladder(Vector3i(x, MapFirst.LEVEL, z), MapFirst.LEVEL - 1)
			if start.x < 0 and check.given > 0 and not check.has("stop"):
				start = Vector2i(x, z)
	if start.x < 0:
		return kit.fail("drag guard: no ladder a level down starts in the pit's area")
	var a: Vector2 = map_first._cell_on_screen(start)
	kit.hover(a)
	await kit.seconds(0.2)
	kit.click(a)
	await kit.seconds(0.2)
	if main._ladder.is_empty():
		return kit.fail("drag guard: the ladder tool's click placed nothing (readout '%s')" % main.message.text)
	var before: Array = main.sim.designated_blocks()
	var errors_before := errors.count
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(0.4)
	var said: String = main.message.text
	var ordered: int = main.sim.designated_blocks().size() - before.size()
	print("drag_guard ladder, level down: ladder=%s level=%d ordered=%d script_errors=%d readout='%s'" % [
		main._ladder.get("cell"), main.sim.view_level(), ordered, errors.count - errors_before, said])
	if main._ladder.is_empty() or main.sim.view_level() != MapFirst.LEVEL - 1:
		return kit.fail("drag guard: a level down dropped the placed ladder (level %d)" % main.sim.view_level())
	if ordered != 0 or errors.count != errors_before or not said.begins_with("Ladder · level"):
		return kit.fail("drag guard: ladder, level down: %d ordered, %d script errors, readout '%s'" % [
			ordered, errors.count - errors_before, said])
	kit.key(KEY_ESCAPE)
	await kit.seconds(0.2)
	if not main._ladder.is_empty() or main.message.text != "Ladder dropped" \
			or main.sim.designated_blocks().size() != before.size():
		return kit.fail("drag guard: Esc did not drop the placed ladder ('%s')" % main.message.text)
	return await _back_to_start("the ladder")


## A dig drag pressed on the meadow, held over its far corner, then `act`; fails unless the drag
## is gone, no block was ordered, no script error was printed and the readout `says` it. Puts back
## the map-first start (the map on its level, the small inset, Dig) and shoots `shot` if given.
func _case(what: String, act: Callable, says: String, shot := "") -> bool:
	var a: Vector2 = map_first._cell_on_screen(MapFirst.PIT[0])
	var b: Vector2 = map_first._cell_on_screen(MapFirst.PIT[1])
	kit.hover(a)
	await kit.seconds(0.2)
	map_first._button(a, MOUSE_BUTTON_LEFT, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.4)
	if main._drag.is_empty() or not main.message.text.begins_with("Dig:"):
		return kit.fail("drag guard: %s, no drag under way before it (readout '%s')" % [what, main.message.text])
	var before: Array = main.sim.designated_blocks()
	var errors_before := errors.count
	await act.call()
	await kit.seconds(0.4)
	var ordered: int = main.sim.designated_blocks().size() - before.size()
	var said: String = main.message.text
	print("drag_guard %s drag=%s ordered=%d script_errors=%d readout='%s'" % [what, main._drag,
		ordered, errors.count - errors_before, said])
	if not main._drag.is_empty():
		return kit.fail("drag guard: %s, the drag is still under way" % what)
	if ordered != 0:
		return kit.fail("drag guard: %s, %d blocks ordered" % [what, ordered])
	if errors.count != errors_before:
		return kit.fail("drag guard: %s, %d script errors, the last: %s" % [what,
			errors.count - errors_before, errors.last])
	if said != says:
		return kit.fail("drag guard: %s, the readout says '%s', not '%s'" % [what, said, says])
	if not shot.is_empty():
		await kit.shot(shot)
	return await _back_to_start(what)


## Tab to the full-screen 3D view, the pointer moved over it and the left button released there
## (a map drag carried into 3D gave a giant order: audit 20 Dec 2026, C1).
func _tab() -> void:
	kit.key(KEY_TAB)
	await kit.seconds(0.6)
	var middle: Vector2 = main.get_viewport().get_visible_rect().get_center()
	for x in [-80.0, 0.0, 80.0]:
		kit.hover(middle + Vector2(x, 40.0))
		await kit.seconds(0.15)
	map_first._button(middle, MOUSE_BUTTON_LEFT, false)


## Tab to the full-screen 3D view, then a press there, the pointer moved and released: no drag
## starts, no order.
func _drag_in_3d() -> void:
	kit.key(KEY_TAB)
	await kit.seconds(0.6)
	var middle: Vector2 = main.get_viewport().get_visible_rect().get_center()
	map_first._button(middle, MOUSE_BUTTON_LEFT, false)  # the map drag's button let go
	map_first._button(middle, MOUSE_BUTTON_LEFT, true)
	await kit.seconds(0.15)
	for x in [-80.0, 0.0, 80.0]:
		kit.hover(middle + Vector2(x, 40.0))
		await kit.seconds(0.15)
	map_first._button(middle + Vector2(80.0, 40.0), MOUSE_BUTTON_LEFT, false)


func _v() -> void:
	kit.key(KEY_V)


func _level_down() -> void:
	kit.key(KEY_PAGEDOWN)


## Dig down's key (its place on the bar).
func _other_tool() -> void:
	kit.key(KEY_1 + main.tool_index("dig_down"))


## The pointer over `control`'s middle, and the left button released there.
func _release_over(control: Control) -> void:
	var over: Vector2 = control.get_global_rect().get_center()
	kit.hover(over)
	await kit.seconds(0.3)
	map_first._button(over, MOUSE_BUTTON_LEFT, false)


## Back to the map on its level, the small inset and Dig, the pointer parked.
func _back_to_start(what: String) -> bool:
	if not main.view_2d:
		kit.key(KEY_TAB)
		await kit.seconds(0.6)
	if main.inset_size != main.INSET_SMALL:
		main.set_inset(main.INSET_SMALL)
	if main.sim.view_level() != MapFirst.LEVEL:
		main.sim.set_view_level(MapFirst.LEVEL)
		main._on_level_changed()
	map_first._look_at(MapFirst.CENTRE)
	await kit.park_mouse()
	if main.sim.tool() != main.tool_index("dig") and not await kit.pick_tool("dig"):
		return false
	if not main.view_2d:
		return kit.fail("drag guard: after %s, Tab does not come back to the map" % what)
	return true
