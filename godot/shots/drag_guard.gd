extends RefCounted
## The drag guard (`--drag-guard-only` runs it alone, in no other run): a drag under way is dropped,
## with no order and no script error, by whatever changes the frame its rectangle is laid in, or
## by a release where there is no block. Set up as layout.gd (seed 42, the 3D view
## and its mini-map, on the dwarves' level), whose helpers it borrows. For each case a dig drag
## on the meadow, left held, then: L (the whole world shown)
## and a release; the map full screen and a release; a level down (PgDn); another tool's key (Dig
## down); Esc; a release over the tool bar; a release over the help text or the
## mini-map. Each fails unless the drag is gone, no block was
## ordered, no SCRIPT ERROR was printed, and the HUD's readout says the drag was dropped. Shot 64: the readout after the release over the tool bar. Then the
## ladder tool, which is no drag: placed by a click, a level down sets its depth; fails
## unless it is still placed after a level down, its readout the ladder's, with nothing ordered
## and no script error, and unless Esc drops it.

const ShotKit := preload("res://shots/kit.gd")
const Layout := preload("res://shots/layout.gd")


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
var layout: Layout
var errors := ScriptErrors.new()


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	layout = Layout.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("drag guard: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(Layout.LEVEL)
	layout.open()
	await kit.park_mouse()
	if not await kit.pick_tool("dig"):
		return false
	OS.add_logger(errors)
	var ok: bool = await _case("the whole world", _whole_world, "Whole world (0: what is dug under it) (drag cancelled)") \
		and await _case("the map", _map, "Drag cancelled") \
		and await _case("level down", _level_down, "Drag cancelled") \
		and await _case("another tool", _other_tool, "Drag cancelled") \
		and await _case("Esc", _escape, "Drag cancelled") \
		and await _case("release over the tool bar", _release_over.bind(main.tools),
			"Nothing ordered: released over a panel", "64_drag_dropped_over_hud") \
		and await _case("release over the help text", _release_over.bind(main.help),
			"Nothing ordered: released over a panel") \
		and await _case("release over the mini-map", _release_over.bind(main.minimap),
			"Nothing ordered: released over a panel") \
		and await _ladder_keeps()
	OS.remove_logger(errors)
	layout.close()
	return ok


## The ladder tool placed by a click on the first cell of the pit's area where a ladder a
## level down can start, then a level down (PgDn): it stays placed, one level deep, nothing
## ordered. Then dropped by Esc and the start put back.
func _ladder_keeps() -> bool:
	if not await kit.pick_tool("ladder"):
		return false
	var start := Vector2i(-1, -1)
	for z in range(Layout.PIT[0].y, Layout.PIT[1].y + 1):
		for x in range(Layout.PIT[0].x, Layout.PIT[1].x + 1):
			var check: Dictionary = main.sim.check_ladder(Vector3i(x, Layout.LEVEL, z), Layout.LEVEL - 1)
			if start.x < 0 and check.given > 0 and not check.has("stop"):
				start = Vector2i(x, z)
	if start.x < 0:
		return kit.fail("drag guard: no ladder a level down starts in the pit's area")
	var a: Vector2 = kit.cell_on_screen(Vector3i(start.x, Layout.LEVEL, start.y))
	kit.hover(a)
	await kit.seconds(0.2)
	kit.click(a)
	await kit.seconds(0.2)
	if main.ladder_plan._ladder.is_empty():
		return kit.fail("drag guard: the ladder tool's click placed nothing (readout '%s')" % main.message.text)
	var before: Array = main.sim.designated_blocks()
	var errors_before := errors.count
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(0.4)
	var said: String = main.message.text
	var ordered: int = main.sim.designated_blocks().size() - before.size()
	print("drag_guard ladder, level down: ladder=%s level=%d ordered=%d script_errors=%d readout='%s'" % [
		main.ladder_plan._ladder.get("cell"), main.sim.view_level(), ordered, errors.count - errors_before, said])
	if main.ladder_plan._ladder.is_empty() or main.sim.view_level() != Layout.LEVEL - 1:
		return kit.fail("drag guard: a level down dropped the placed ladder (level %d)" % main.sim.view_level())
	if ordered != 0 or errors.count != errors_before or not said.begins_with("Ladder · level"):
		return kit.fail("drag guard: ladder, level down: %d ordered, %d script errors, readout '%s'" % [
			ordered, errors.count - errors_before, said])
	kit.key(KEY_ESCAPE)
	await kit.seconds(0.2)
	if not main.ladder_plan._ladder.is_empty() or main.message.text != "Ladder dropped" \
			or main.sim.designated_blocks().size() != before.size():
		return kit.fail("drag guard: Esc did not drop the placed ladder ('%s')" % main.message.text)
	return await _back_to_start("the ladder")


## A dig drag pressed on the meadow, held over its far corner, then `act`; fails unless the drag
## is gone, no block was ordered, no script error was printed and the readout `says` it. Puts back
## the start (the 3D view on its level, Dig) and shoots `shot` if given.
func _case(what: String, act: Callable, says: String, shot := "") -> bool:
	var a: Vector2 = kit.cell_on_screen(Vector3i(Layout.PIT[0].x, Layout.LEVEL, Layout.PIT[0].y))
	var b: Vector2 = kit.cell_on_screen(Vector3i(Layout.PIT[1].x, Layout.LEVEL, Layout.PIT[1].y))
	kit.hover(a)
	await kit.seconds(0.2)
	layout.button(a, MOUSE_BUTTON_LEFT, true)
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


func _whole_world() -> void:
	kit.key(KEY_L)
	await kit.seconds(0.2)
	layout.button(main.get_viewport().get_visible_rect().get_center(), MOUSE_BUTTON_LEFT, false)


func _map() -> void:
	main.set_view_2d(true)
	await kit.seconds(0.2)
	layout.button(main.get_viewport().get_visible_rect().get_center(), MOUSE_BUTTON_LEFT, false)


func _level_down() -> void:
	kit.key(KEY_PAGEDOWN)


## Dig down's key (its place on the bar).
func _escape() -> void:
	kit.key(KEY_ESCAPE)


func _other_tool() -> void:
	kit.key(main.tool_key(main._tools[main.tool_index("dig_down")]))


## The pointer over `control`'s middle, and the left button released there.
func _release_over(control: Control) -> void:
	var over: Vector2 = control.get_global_rect().get_center()
	kit.hover(over)
	await kit.seconds(0.3)
	layout.button(over, MOUSE_BUTTON_LEFT, false)


## Back to the 3D view cut at the level and Dig, the pointer parked.
func _back_to_start(what: String) -> bool:
	layout.open()
	await kit.park_mouse()
	if main.sim.tool() != main.tool_index("dig") and not await kit.pick_tool("dig"):
		return false
	if main._level_cut() == false:
		return kit.fail("drag guard: after %s, no level cut" % what)
	return true
