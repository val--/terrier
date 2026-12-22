extends RefCounted
## Shots 58 and 59, ladders given with the ladder tool (key 7); `--ladder-only` runs it alone (in
## no other run), on a new game of the seed-42 world with one dwarf, free time off, the map's
## legend off, on his level LEVEL, in the map-first layout's split (the map, and the 3D half beside
## it). Game time stands still from the start: the game runs only by hand (kit.gd `step_until`).
## First the split's help: two lines (fails unless, and unless H shows more and H again the two),
## and the tool bar's `7 Ladder`. On the meadow cell nearest the dwarf whose ladder of DEPTH levels
## down the sim takes whole: a click places it (fails unless the readout says to set the depth),
## Esc drops it, placed again a right click drops it (fails unless each says "Ladder dropped");
## placed again, DEPTH levels down (PgDn): its preview on the map and in the 3D half (58a: on the
## map the foot's sign, a box over each of its blocks in 3D; fails unless the readout says
## "Ladder · level LEVEL → ... · DEPTH levels" and the 3D half shows DEPTH boxes). The click there
## orders it: queued (58b, the map on its middle level; fails unless the HUD says so, DEPTH blocks
## are ordered, and the map shows the signs it will have, `↓` at its top, `↕` in the middle, `↑`
## at its foot, in order styling). All dug (fails when the bottom message tells the cavern found:
## the journal does): the middle, the foot and the top on LEVEL (59a, 59b, 59c: fails unless the
## map shows `↕`, `↑`, `↓` there, and unless the level cut's message names the level shown); the
## hover on the middle level with tool 1 (59d: the ladder's cells outlined; fails unless the
## readout names levels LEVEL - DEPTH ↔ LEVEL and DEPTH levels, and the ladder has DEPTH cells,
## all dug). A dig ordered on the meadow makes the dwarf climb out: caught halfway up a level, on
## the map and in the 3D half (59e: fails unless the ladder's sign shows under him), then in the
## full-screen 3D view at his level (59f) and at the ladder's mouth on the meadow (59g); fails
## unless his move is a ladder climb and his feet on the column. Last a ladder up UP levels, into
## the mountain's west face (the wall nearest the dwarf that takes it whole): ordered the same way
## (PgUp), dug, its top shown on the level above (59h: fails unless the map shows `↓` there and
## `↑` at its foot on LEVEL). The dig effects (dig_feel.gd: the map's cell flash) run only with
## the frames' time: before the shots after a run by hand, they are run on to their end (kit.gd
## `settle_effects`).

const ShotKit := preload("res://shots/kit.gd")
const LEVEL := 7
const DEPTH := 4
const UP := 2
## How far from the dwarf (in cells, along x and z) a column for a ladder is looked for: down
## into the meadow, and up into the mountain's face.
const NEAR := 8
const FAR := 20

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("ladder shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.legend_on = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main.map_first = true
	main.set_view_2d(true)
	main.set_inset(main.INSET_SPLIT)
	main._layout_hud()
	await kit.park_mouse()
	if not await _help_lines():
		return false
	if not await kit.pick_tool(KEY_7):
		return false
	var label: String = main.tools.get_child(6).get_child(0).text
	if label != "7 Ladder" or main.tools.get_child_count() != 7:
		return kit.fail("ladder shots: the tool bar says '%s' with %d tools" % [label,
			main.tools.get_child_count()])
	await kit.stop_time()
	var cell := _start(LEVEL - DEPTH, DEPTH, false, NEAR)
	if cell.x < 0:
		return kit.fail("ladder shots: no meadow cell near the dwarf takes a ladder of %d levels" % DEPTH)
	print("ladder cell=%s dwarf=%s" % [cell, main.sim.dwarf_cell(0)])
	var ok: bool = await _place(cell) and await _order(cell) and await _dig(cell) \
		and await _hover(cell) and await _climb(cell) and await _up()
	Engine.time_scale = 1.0
	main.set_inset(main.INSET_SMALL)
	main.map_first = false
	main.set_view_2d(false)
	return ok


## The cell on LEVEL nearest the dwarf (not under him, at most `near` cells along x and z) whose
## ladder to `level` the sim takes whole, `given` blocks or `given` + 1 when `dig_top` (the way out
## dug at its far end); x -1 when none.
func _start(level: int, given: int, dig_top: bool, near: int) -> Vector3i:
	var dwarf: Vector3i = main.sim.dwarf_cell(0)
	var best := Vector3i(-1, -1, -1)
	var best_cost := INF
	for dz in range(-near, near + 1):
		for dx in range(-near, near + 1):
			var cost := absi(dx) + absi(dz)
			if cost < 2 or cost >= best_cost:
				continue
			var cell := Vector3i(dwarf.x + dx, LEVEL, dwarf.z + dz)
			var check: Dictionary = main.sim.check_ladder(cell, level)
			var ok: bool = check.given == given or (dig_top and check.given == given + 1)
			if ok and not check.has("stop"):
				best = cell
				best_cost = cost
	return best


## Placed and dropped (Esc, then a right click), placed again and taken DEPTH levels down: the
## preview, shot on the map and in 3D.
func _place(cell: Vector3i) -> bool:
	_frame(LEVEL, cell)
	await _frames(5)
	for drop in ["Esc", "a right click"]:
		if not await _put(cell):
			return false
		if drop == "Esc":
			kit.key(KEY_ESCAPE)
		else:
			_right_click(kit.cell_on_screen(cell))
		await _frames(3)
		print("ladder_dropped by=%s say='%s'" % [drop, main.message.text])
		if not main._ladder.is_empty() or main.message.text != "Ladder dropped":
			return kit.fail("ladder shots: %s left the ladder placed ('%s')" % [drop, main.message.text])
	if not await _put(cell):
		return false
	for i in DEPTH:
		kit.key(KEY_PAGEDOWN)
		await _frames(2)
	kit.hover(kit.cell_on_screen(cell))
	await _frames(3)
	var say: String = main.message.text
	var boxes: int = main._ladder_preview.get_child_count()
	print("ladder_preview level=%d say='%s' boxes=%d" % [main.sim.view_level(), say, boxes])
	var want := "Ladder · level %d → %d · %d levels" % [LEVEL, LEVEL - DEPTH, DEPTH]
	if main._ladder.get("cell") != cell or say != want or boxes != DEPTH:
		return kit.fail("ladder shots: the preview says '%s' with %d boxes, not '%s' with %d" % [
			say, boxes, want, DEPTH])
	_frame(LEVEL - DEPTH, cell)
	await _frames(25)
	await kit.shot("58a_ladder_preview_split")
	return true


## Back on LEVEL, the ladder placed on `cell` by a click; fails unless the readout asks for the
## depth.
func _put(cell: Vector3i) -> bool:
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	var at := kit.cell_on_screen(cell)
	kit.hover(at)
	await _frames(3)
	kit.click(at)
	await _frames(3)
	var say: String = main.message.text
	if main._ladder.get("cell") != cell or not say.ends_with("PgDn / PgUp to set the depth"):
		return kit.fail("ladder shots: a click on %s placed %s ('%s')" % [cell, main._ladder, say])
	return true


## The click on the bottom level orders it: queued, its signs to be on each level, shot on its
## middle level.
func _order(cell: Vector3i) -> bool:
	kit.click(kit.cell_on_screen(cell))
	await _frames(3)
	var said: String = main.message.text
	var ordered: int = main.sim.designated_blocks().size()
	print("ladder_ordered say='%s' orders=%d" % [said, ordered])
	if ordered != DEPTH or not main._ladder.is_empty() \
			or not said.begins_with("Ordered: Ladder · level %d → %d" % [LEVEL, LEVEL - DEPTH]):
		return kit.fail("ladder shots: %d blocks ordered of %d ('%s')" % [ordered, DEPTH, said])
	if not _signs(cell, LEVEL - DEPTH, LEVEL, "58b, queued"):
		return false
	_park()
	_frame(LEVEL - DEPTH / 2, cell)
	await _frames(25)
	await kit.shot("58b_ladder_queued_split")
	return true


## The game run by hand until every order is done; shot on its middle level, at its foot and at
## its top.
func _dig(cell: Vector3i) -> bool:
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 900.0):
		return kit.fail("ladder shots: orders left after 900 game seconds: %s, the dwarf at %s" % [
			main.sim.designated_blocks(), main.sim.dwarf_cell(0)])
	print("ladder_done tick=%d dwarf=%s say='%s' journal='%s'" % [main.sim.tick_count(),
		main.sim.dwarf_cell(0), main.message.text, main.journal.label.text.replace("\n", " | ")])
	if main.message.text.begins_with("Discovery"):
		return kit.fail("ladder shots: a discovery in the bottom message ('%s'): the journal tells it" % [
			main.message.text])
	if not _signs(cell, LEVEL - DEPTH, LEVEL, "59, dug"):
		return false
	kit.settle_effects()
	for shot in [["59a_ladder_dug_middle_split", LEVEL - DEPTH / 2],
			["59b_ladder_dug_foot_split", LEVEL - DEPTH], ["59c_ladder_dug_top_split", LEVEL]]:
		_frame(shot[1], cell)
		await _frames(25)
		if not _toast_at_level(shot[0]):
			return false
		await kit.shot(shot[0])
	return true


## Tool 1 over the ladder on its middle level: the whole ladder outlined, the readout naming the
## levels it links.
func _hover(cell: Vector3i) -> bool:
	if not await kit.pick_tool(KEY_1):
		return false
	_frame(LEVEL - DEPTH / 2, cell)
	kit.hover(kit.cell_on_screen(cell))
	await _frames(3)
	var text: String = main.hover.get("ladder_text", "")
	var cells: Array = main.hover.get("ladder_cells", [])
	print("ladder_hover text='%s' cells=%s" % [text, cells])
	var want := "Ladder · levels %d ↔ %d · %d levels" % [LEVEL - DEPTH, LEVEL, DEPTH]
	var dug := range(1, DEPTH + 1).map(func(k): return Vector3i(cell.x, LEVEL - k, cell.z))
	if text != want or cells.size() != DEPTH or not dug.all(func(c): return c in cells):
		return kit.fail("ladder shots: the hover says '%s' with cells %s, not '%s' with %s (%s)" % [
			text, cells, want, dug, main.hover])
	await _frames(5)
	await kit.shot("59d_ladder_hover_split")
	_park()
	return true


## A dig ordered on the meadow past the ladder's top: the dwarf climbs out, caught halfway up a
## level of the ladder.
func _climb(cell: Vector3i) -> bool:
	main.sim.set_tool(3)
	var given := Vector3i(-1, -1, -1)
	for k in range(3, 8):
		for way in [Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)]:
			var block: Vector3i = Vector3i(cell.x, LEVEL - 1, cell.z) + way * k
			if given.x < 0 and main.sim.order(block, Vector3i.ZERO).is_empty():
				given = block
	if given.x < 0:
		return kit.fail("ladder shots: no dig down on the meadow past the ladder's top")
	var halfway := func() -> bool:
		var move: Dictionary = main.sim.dwarf_move(0)
		return move.kind == "ladder_up" and move.progress >= 0.45 \
			and main.sim.dwarf_cell(0).y > LEVEL - DEPTH
	if not await kit.step_until(halfway, 120.0, kit.TICK / 4.0):
		return kit.fail("ladder shots: the dwarf did not climb the ladder (at %s, move %s)" % [
			main.sim.dwarf_cell(0), main.sim.dwarf_move(0)])
	var at: Vector3i = main.sim.dwarf_cell(0)
	var feet: Vector3 = main.sim.dwarf_position(0)
	var move: Dictionary = main.sim.dwarf_move(0)
	print("ladder_climbing dig=%s at=%s feet=%s move=%s progress=%.2f" % [given, at, feet, move.kind,
		move.progress])
	var off := Vector2(feet.x - cell.x - 0.5, feet.z - cell.z - 0.5)
	if off.length() > 0.05:
		return kit.fail("ladder shots: his feet are %.2f off the ladder's column" % off.length())
	kit.settle_effects()
	_frame(at.y, cell)
	await _frames(25)
	if not _under_dwarf("59e"):
		return false
	await kit.shot("59e_ladder_climb_split")
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = Vector3(cell.x + 0.5, at.y + 1, cell.z + 0.5)
	main.rig.set_zoom(8.0)
	await _frames(25)
	await kit.shot("59f_ladder_climb_3d")
	main.sim.set_view_level(LEVEL)
	main.set_level_cut(false)
	main.rig.position = Vector3(cell.x + 0.5, LEVEL, cell.z + 0.5)
	main.rig.set_zoom(6.0)
	await _frames(25)
	await kit.shot("59g_ladder_mouth_3d")
	main.set_view_2d(true)
	return true


## A ladder up UP levels into a wall near the dwarf: placed on LEVEL, PgUp, ordered, dug; its top
## shot on the level above.
func _up() -> bool:
	if not await kit.pick_tool(KEY_7):
		return false
	var cell := _start(LEVEL + UP, UP, true, FAR)
	if cell.x < 0:
		return kit.fail("ladder shots: no wall near the dwarf takes a ladder up %d levels" % UP)
	print("ladder_up cell=%s dwarf=%s" % [cell, main.sim.dwarf_cell(0)])
	_frame(LEVEL, cell)
	await _frames(5)
	if not await _put(cell):
		return false
	for i in UP:
		kit.key(KEY_PAGEUP)
		await _frames(2)
	kit.click(kit.cell_on_screen(cell))
	await _frames(3)
	var said: String = main.message.text
	print("ladder_up_ordered say='%s'" % said)
	if not said.begins_with("Ordered: Ladder · level %d → %d" % [LEVEL, LEVEL + UP]):
		return kit.fail("ladder shots: the ladder up says '%s'" % said)
	_park()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 900.0):
		return kit.fail("ladder shots: the ladder up left orders after 900 game seconds: %s" % [
			main.sim.designated_blocks()])
	if not _signs(cell, LEVEL, LEVEL + UP, "59h, up"):
		return false
	kit.settle_effects()
	_frame(LEVEL + UP, cell)
	await _frames(25)
	if not _toast_at_level("59h"):
		return false
	await kit.shot("59h_ladder_up_top_split")
	return true


## On every level from `low` to `high`, the map shows on `cell`'s column the sign the ladder has
## there: `↓` at its top, `↕` between, `↑` at its foot (TerrierSlice.ladder_sign); fails (as
## `name`) unless. Leaves the level shown as it found it.
func _signs(cell: Vector3i, low: int, high: int, name: String) -> bool:
	var shown: int = main.sim.view_level()
	var got := []
	var want := []
	for level in range(low, high + 1):
		main.sim.set_view_level(level)
		got.append(main.slice.ladder_sign(Vector2i(cell.x, cell.z)))
		want.append("↓" if level == high else "↑" if level == low else "↕")
	main.sim.set_view_level(shown)
	print("ladder_signs %s levels %d..%d: %s" % [name, low, high, got])
	if got != want:
		return kit.fail("ladder shots: %s, levels %d to %d show %s, not %s" % [name, low, high, got, want])
	return true


## The dwarf's cell on the map shown keeps the ladder's sign (drawn small over him); fails unless.
func _under_dwarf(name: String) -> bool:
	var at: Vector3i = main.sim.dwarf_cell(0)
	var sign: String = main.slice.ladder_sign(Vector2i(at.x, at.z))
	print("ladder_under_dwarf %s at=%s level=%d sign='%s'" % [name, at, main.sim.view_level(), sign])
	if sign.is_empty():
		return kit.fail("ladder shots: %s, no ladder sign under the dwarf at %s" % [name, at])
	return true


## The bottom message, if it is the level cut's, names the level shown; fails unless.
func _toast_at_level(name: String) -> bool:
	var said: String = main.message.text
	if said.begins_with("Level ") and not said.begins_with("Level %d " % main.sim.view_level()):
		return kit.fail("ladder shots: %s, the message says '%s' on level %d" % [name, said,
			main.sim.view_level()])
	return true


## The help in the split: two lines at most (main.gd HELP_SPLIT), H for all of it and back; fails
## unless.
func _help_lines() -> bool:
	main._layout_hud()
	var short: int = main.help.get_line_count()
	kit.key(KEY_H)
	await _frames(2)
	var full: int = main.help.get_line_count()
	kit.key(KEY_H)
	await _frames(2)
	var back: int = main.help.get_line_count()
	print("ladder_help lines short=%d full=%d back=%d" % [short, full, back])
	if short > 2 or full <= 2 or back != short:
		return kit.fail("ladder shots: the split's help takes %d lines (H: %d, H again: %d)" % [short,
			full, back])
	return true


## The map on `level`, centred on `cell`'s column, and the 3D half looking at it there.
func _frame(level: int, cell: Vector3i) -> void:
	main.sim.set_view_level(level)
	main._on_level_changed()
	main.map_camera.position = (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	main.rig.position = Vector3(cell.x + 0.5, level + 1, cell.z + 0.5)
	main.rig.set_zoom(8.0)


## The pointer over the help text (kit.park_mouse without its wait, game time standing still).
func _park() -> void:
	kit.hover(Vector2(24, 20))


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


func _right_click(pos: Vector2) -> void:
	for pressed in [true, false]:
		var ev := InputEventMouseButton.new()
		ev.button_index = MOUSE_BUTTON_RIGHT
		ev.pressed = pressed
		ev.position = pos
		ev.global_position = pos
		Input.parse_input_event(ev)
