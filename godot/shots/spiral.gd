extends RefCounted
## Shots 62 and 63, a spiral stair given with the spiral tool (key 8); `--spiral-only` runs it
## alone (in no other run), set up as stair.gd (seed 42, one dwarf, on his level LEVEL), whose
## helpers it borrows, in the map-first layout's split (the map, and the 3D half beside it). Game
## time stands still from the start: the game runs only by hand (kit.gd `step_until`). First the
## split's help: two lines (fails unless, and unless H shows more and H again the two). On the
## meadow cell nearest the dwarf whose spiral of DEPTH levels down the sim takes whole: a click
## places it (fails unless the readout says to set the depth), Esc drops it, placed again a right
## click drops it (fails unless each says "Spiral stair dropped"); placed again, DEPTH levels down
## (PgDn): its preview on the map and in 3D (62a: on the map the foot's sign, a box over each of
## its blocks in 3D; fails unless the readout says "Spiral stair · level LEVEL → ... · DEPTH
## levels" and the 3D half shows DEPTH boxes). The click there orders it: queued (62b, the map on
## its middle level; fails unless the HUD says so and DEPTH blocks are ordered). All dug (fails
## when the bottom message tells the cavern found: the journal does): the middle, the foot and
## the top on LEVEL (63a, 63b, 63g: fails unless the map shows `↓` there); the hover on the
## middle level with tool 1 (63c: the stair's cells outlined; fails unless the readout names
## levels LEVEL - DEPTH ↔ LEVEL and DEPTH levels, and the stair has DEPTH cells, all dug). A dig
## ordered on the meadow makes the dwarf climb out: caught halfway up a level, on the map and in
## 3D (63d: fails unless the stair's sign shows under him), then in the full-screen 3D view at his level (63e) and at
## the spiral's mouth on the meadow (63f); fails unless his move is a stair climb and his feet on
## the column. The dig effects (dig_feel.gd: the map's cell flash) run only with the
## frames' time: before the shots after a run by hand, they are run on to their end
## (kit.gd `settle_effects`).

const ShotKit := preload("res://shots/kit.gd")
const Stair := preload("res://shots/stair.gd")
const LEVEL := 7
const DEPTH := 4
## How far from the dwarf (in cells, along x and z) a column for the spiral is looked for.
const NEAR := 8

var kit: ShotKit
var main: Node3D
var stair: Stair


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	stair = Stair.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("spiral shots: made for seed 42, not %d" % main.sim.seed)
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
	if not await kit.pick_tool(KEY_8):
		return false
	var label: String = main.tools.get_child(7).get_child(0).text
	if label != "8 Spiral":
		return kit.fail("spiral shots: the tool bar says '%s'" % label)
	await kit.stop_time()
	var cell := _start()
	if cell.x < 0:
		return kit.fail("spiral shots: no meadow cell near the dwarf takes a spiral of %d levels" % DEPTH)
	print("spiral cell=%s dwarf=%s" % [cell, main.sim.dwarf_cell(0)])
	var ok: bool = await _place(cell) and await _order(cell) and await _dig(cell) \
		and await _hover(cell) and await _climb(cell)
	Engine.time_scale = 1.0
	main.set_inset(main.INSET_SMALL)
	main.map_first = false
	main.set_view_2d(false)
	return ok


## The meadow cell on LEVEL nearest the dwarf (not under him) whose spiral down DEPTH levels the
## sim takes whole, with no dig at its top (the air over a floor); x -1 when none.
func _start() -> Vector3i:
	var dwarf: Vector3i = main.sim.dwarf_cell(0)
	var best := Vector3i(-1, -1, -1)
	var best_cost := INF
	for dz in range(-NEAR, NEAR + 1):
		for dx in range(-NEAR, NEAR + 1):
			var cost := absi(dx) + absi(dz)
			if cost < 2 or cost >= best_cost:
				continue
			var cell := Vector3i(dwarf.x + dx, LEVEL, dwarf.z + dz)
			var check: Dictionary = main.sim.check_spiral(cell, LEVEL - DEPTH)
			if check.given == DEPTH and not check.has("stop"):
				best = cell
				best_cost = cost
	return best


## Placed and dropped (Esc, then a right click), placed again and taken DEPTH levels down: the
## preview, shot on the map and in 3D.
func _place(cell: Vector3i) -> bool:
	_frame(LEVEL, cell)
	await stair._frames(5)
	for drop in ["Esc", "a right click"]:
		if not await _put(cell):
			return false
		if drop == "Esc":
			kit.key(KEY_ESCAPE)
		else:
			_right_click(stair._cell_on_screen(cell))
		await stair._frames(3)
		print("spiral_dropped by=%s say='%s'" % [drop, main.message.text])
		if not main._spiral.is_empty() or main.message.text != "Spiral stair dropped":
			return kit.fail("spiral shots: %s left the spiral placed ('%s')" % [drop, main.message.text])
	if not await _put(cell):
		return false
	for i in DEPTH:
		kit.key(KEY_PAGEDOWN)
		await stair._frames(2)
	kit.hover(stair._cell_on_screen(cell))
	await stair._frames(3)
	var say: String = main.message.text
	var boxes: int = main._stair_preview.get_child_count()
	print("spiral_preview level=%d say='%s' boxes=%d" % [main.sim.view_level(), say, boxes])
	var want := "Spiral stair · level %d → %d · %d levels" % [LEVEL, LEVEL - DEPTH, DEPTH]
	if main._spiral.get("cell") != cell or say != want or boxes != DEPTH:
		return kit.fail("spiral shots: the preview says '%s' with %d boxes, not '%s' with %d" % [
			say, boxes, want, DEPTH])
	_frame(LEVEL - DEPTH, cell)
	await stair._frames(25)
	await kit.shot("62a_spiral_preview_split")
	return true


## Back on LEVEL, the spiral placed on `cell` by a click; fails unless the readout asks for the
## depth.
func _put(cell: Vector3i) -> bool:
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	var at := stair._cell_on_screen(cell)
	kit.hover(at)
	await stair._frames(3)
	kit.click(at)
	await stair._frames(3)
	var say: String = main.message.text
	if main._spiral.get("cell") != cell or not say.ends_with("PgDn / PgUp to set the depth"):
		return kit.fail("spiral shots: a click on %s placed %s ('%s')" % [cell, main._spiral, say])
	return true


## The click on the bottom level orders it: queued, shot on its middle level.
func _order(cell: Vector3i) -> bool:
	kit.click(stair._cell_on_screen(cell))
	await stair._frames(3)
	var said: String = main.message.text
	var ordered: int = main.sim.designated_blocks().size()
	print("spiral_ordered say='%s' orders=%d" % [said, ordered])
	if ordered != DEPTH or not main._spiral.is_empty() \
			or not said.begins_with("Ordered: Spiral stair · level %d → %d" % [LEVEL, LEVEL - DEPTH]):
		return kit.fail("spiral shots: %d blocks ordered of %d ('%s')" % [ordered, DEPTH, said])
	_park()
	_frame(LEVEL - DEPTH / 2, cell)
	await stair._frames(25)
	await kit.shot("62b_spiral_queued_split")
	return true


## The game run by hand until every order is done; shot on its middle level and at its foot.
func _dig(cell: Vector3i) -> bool:
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 900.0):
		return kit.fail("spiral shots: orders left after 900 game seconds: %s, the dwarf at %s" % [
			main.sim.designated_blocks(), main.sim.dwarf_cell(0)])
	print("spiral_done tick=%d dwarf=%s say='%s' journal='%s'" % [main.sim.tick_count(),
		main.sim.dwarf_cell(0), main.message.text, main.journal.label.text.replace("\n", " | ")])
	if main.message.text.begins_with("Discovery"):
		return kit.fail("spiral shots: a discovery in the bottom message ('%s'): the journal tells it" % [
			main.message.text])
	kit.settle_effects()
	# The middle and the foot; at the top, on LEVEL, its mouth's `↓` (fails unless the map shows it).
	for shot in [["63a_spiral_dug_middle_split", LEVEL - DEPTH / 2],
			["63b_spiral_dug_foot_split", LEVEL - DEPTH], ["63g_spiral_top_split", LEVEL]]:
		_frame(shot[1], cell)
		await stair._frames(25)
		await kit.shot(shot[0])
	var top: String = main.slice.stair_signs().get(Vector2i(cell.x, cell.z), "")
	print("spiral_top sign='%s'" % top)
	if top != "↓":
		return kit.fail("spiral shots: 63g, its top on level %d shows '%s', not '↓'" % [LEVEL, top])
	return true


## Tool 1 over the spiral on its middle level: the whole stair outlined, the readout naming the
## levels it links.
func _hover(cell: Vector3i) -> bool:
	if not await kit.pick_tool(KEY_1):
		return false
	_frame(LEVEL - DEPTH / 2, cell)
	kit.hover(stair._cell_on_screen(cell))
	await stair._frames(3)
	var text: String = main.hover.get("stair_text", "")
	var cells: Array = main.hover.get("stair_cells", [])
	print("spiral_hover text='%s' cells=%s" % [text, cells])
	var want := "Spiral stair · levels %d ↔ %d · %d levels" % [LEVEL - DEPTH, LEVEL, DEPTH]
	var dug := range(1, DEPTH + 1).map(func(k): return Vector3i(cell.x, LEVEL - k, cell.z))
	if text != want or cells.size() != DEPTH or not dug.all(func(c): return c in cells):
		return kit.fail("spiral shots: the hover says '%s' with cells %s, not '%s' with %s (%s)" % [
			text, cells, want, dug, main.hover])
	await stair._frames(5)
	await kit.shot("63c_spiral_hover_split")
	_park()
	return true


## A dig ordered on the meadow past the spiral's top: the dwarf climbs out, caught halfway up a
## level of the stair.
func _climb(cell: Vector3i) -> bool:
	main.sim.set_tool(3)
	var given := Vector3i(-1, -1, -1)
	for k in range(3, 8):
		for way in [Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)]:
			var block: Vector3i = Vector3i(cell.x, LEVEL - 1, cell.z) + way * k
			if given.x < 0 and main.sim.order(block, Vector3i.ZERO).is_empty():
				given = block
	if given.x < 0:
		return kit.fail("spiral shots: no dig down on the meadow past the spiral's top")
	var halfway := func() -> bool:
		var move: Dictionary = main.sim.dwarf_move(0)
		return move.kind == "stair_up" and move.progress >= 0.45 \
			and main.sim.dwarf_cell(0).y > LEVEL - DEPTH
	if not await kit.step_until(halfway, 120.0, kit.TICK / 4.0):
		return kit.fail("spiral shots: the dwarf did not climb the spiral (at %s, move %s)" % [
			main.sim.dwarf_cell(0), main.sim.dwarf_move(0)])
	var at: Vector3i = main.sim.dwarf_cell(0)
	var feet: Vector3 = main.sim.dwarf_position(0)
	var move: Dictionary = main.sim.dwarf_move(0)
	print("spiral_climbing dig=%s at=%s feet=%s move=%s progress=%.2f" % [given, at, feet, move.kind,
		move.progress])
	var off := Vector2(feet.x - cell.x - 0.5, feet.z - cell.z - 0.5)
	if off.length() > 0.05:
		return kit.fail("spiral shots: his feet are %.2f off the stair's column" % off.length())
	kit.settle_effects()
	_frame(at.y, cell)
	await stair._frames(25)
	if not stair._under_dwarf("63d"):
		return false
	await kit.shot("63d_spiral_climb_split")
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = Vector3(cell.x + 0.5, at.y + 1, cell.z + 0.5)
	main.rig.set_zoom(8.0)
	await stair._frames(25)
	await kit.shot("63e_spiral_climb_3d")
	main.sim.set_view_level(LEVEL)
	main.set_level_cut(false)
	main.rig.position = Vector3(cell.x + 0.5, LEVEL, cell.z + 0.5)
	main.rig.set_zoom(6.0)
	await stair._frames(25)
	await kit.shot("63f_spiral_mouth_3d")
	main.set_view_2d(true)
	return true


## The help in the split: two lines at most (main.gd HELP_SPLIT), H for all of it and back; fails
## unless.
func _help_lines() -> bool:
	main._layout_hud()
	var short: int = main.help.get_line_count()
	kit.key(KEY_H)
	await stair._frames(2)
	var full: int = main.help.get_line_count()
	kit.key(KEY_H)
	await stair._frames(2)
	var back: int = main.help.get_line_count()
	print("spiral_help lines short=%d full=%d back=%d" % [short, full, back])
	if short > 2 or full <= 2 or back != short:
		return kit.fail("spiral shots: the split's help takes %d lines (H: %d, H again: %d)" % [short,
			full, back])
	return true


## The map on `level`, centred on `cell`'s column, and the 3D half looking at it there.
func _frame(level: int, cell: Vector3i) -> void:
	main.sim.set_view_level(level)
	main._on_level_changed()
	stair._look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 4.0)
	main.rig.position = Vector3(cell.x + 0.5, level + 1, cell.z + 0.5)
	main.rig.set_zoom(8.0)


## The pointer over the help text (kit.park_mouse without its wait, game time standing still).
func _park() -> void:
	kit.hover(Vector2(24, 20))


func _right_click(pos: Vector2) -> void:
	for pressed in [true, false]:
		var ev := InputEventMouseButton.new()
		ev.button_index = MOUSE_BUTTON_RIGHT
		ev.pressed = pressed
		ev.position = pos
		ev.global_position = pos
		Input.parse_input_event(ev)
