extends RefCounted
## Shots 58 to 61, ladders given with the ladder tool; `--ladder-only` runs it alone (in
## no other run), on a new game of the seed-42 world with one dwarf, free time off, the map's
## legend off, on his level LEVEL, on the map alone (the map, and the 3D view beside
## it, at the map's zoom). Game time stands still from the start: the game runs only by hand (kit.gd `step_until`).
## First the help: two lines (fails unless, and unless H shows more and H again the two),
## and the tool bar naming Ladder once its key is pressed, one cell per tool, within the map half. On the meadow cell nearest the dwarf whose ladder of DEPTH levels
## down the sim takes whole: a click places it (fails unless the readout says to set the depth),
## Esc drops it, placed again a right click drops it (fails unless each says "Ladder dropped");
## placed again, DEPTH levels down (PgDn): its preview on the map and in the 3D half (58a: on the
## map the foot's sign, a box over each of its blocks in 3D; fails unless the readout says
## "Ladder · level LEVEL → ... · DEPTH levels" and the 3D half shows DEPTH boxes). The click there
## orders it: queued (58b, the map on its middle level; fails unless the journal says so, DEPTH blocks
## are ordered, and the map shows the signs it will have, `↓` at its top, `↕` in the middle, `↑`
## at its foot, in order styling). All dug (fails when the bottom message tells the cavern found:
## the journal does): the middle, the foot and the top on LEVEL (59a, 59b, 59c: fails unless the
## map shows `↕`, `↑`, `↓` there, and unless the level cut's message names the level shown); the
## hover on the middle level with Dig (59d: the ladder's cells outlined; fails unless the
## readout names levels LEVEL - DEPTH ↔ LEVEL and DEPTH levels, and the ladder has DEPTH cells,
## all dug; and unless the level line says the dig is refused, "a ladder passes there", there and
## over its top). A dig ordered on the meadow makes the dwarf climb out: caught halfway up a level,
## on the map and in the 3D half (59e: fails unless the ladder's sign shows under him), close in
## the full-screen 3D view cut at his level (59f), the same at the game's normal distance (59i)
## and close with the camera turned half round, the ladder on the shaft's near wall (59j), at the
## ladder's mouth on the meadow (59g), a contact sheet of a level up (59k, `_climb_sheet`), and
## coming off its top (61a); fails unless his move is a ladder climb, his feet on the column and
## he is held against the ladder. The ladder alone, cut at its middle level, at its foot and from
## the surface (60a to 60c: each fails unless its rungs show, `_rung_pixels`). A dig beside its
## foot: he climbs down (61b), a contact sheet of a level down (61f), digs it standing
## at the ladder's foot (61c), then the block past it from the foot's floor, then a room in the rock behind the
## ladder's foot (61e); a dig on the meadow again: he walks onto the ladder at its foot and climbs
## (61d: fails unless the ladder kept the wall it was ordered with).
## Then, in a new game of the same world, ladders over a hidden cavern of seed 42 (`_cavern`, 62a
## to 62h): a trench dug into the meadow over it, a ladder ordered from a trench cell down to
## level 1 (62a, queued: fails unless the journal says "Ordered: Ladder · level 5 → 1 · 4
## levels"); its first swing finds the cavern under its top level: the ladder is dropped whole, in
## one journal line (62b on its level, 62c on the cavern's: fails unless the journal tells of it
## only "Ladder 5 → 1 dropped: a cavern opens under level 4" after the order, no order is left, and
## no level of its column shows a ladder sign; and unless, from level 6, the level line names the
## trench's floor "dirt floor at level 5"). The cavern known: a click on the other trench cell
## does not place the ladder (62d: fails unless it says "Can't carve a ladder: open air under level
## 4"); placed on the wall beside the trench, the preview refuses it one level down (62e, on the
## level of the block where it stops: fails unless it would order nothing and stops on that block,
## the grey-blue box over it in 3D) and down to level 1 (62f), and the click refuses it with the
## same words (62g: fails unless nothing was ordered, the wall's dig included). From the meadow cell
## over that wall, down to level 1: ordered part way (fails unless the preview and the journal say
## "... level 6 → 5 · 1 of 5 levels; stops at level 5: open air under level 4"), dug: one level
## (62h, fails unless the map shows its signs on levels 5 and 6).
## Those climbs run by hand in steps of RIDE (`_ride`): each fails when the drawn dwarf jumps, or,
## held wholly on the ladder, is not against it, facing it (`_against_ladder`). Last a ladder up UP
## levels, into the mountain's west face (the wall nearest the dwarf that takes it whole): ordered
## the same way (PgUp), dug, its top shown on the level above (59h: fails unless the map shows `↓`
## there and `↑` at its foot on LEVEL). The dig effects (dig_feel.gd: the map's cell flash) run
## only with the frames' time: before the shots after a run by hand, they are run on to their end
## (kit.gd `settle_effects`).

const ShotKit := preload("res://shots/kit.gd")
const LEVEL := 7
const DEPTH := 4
const UP := 2
## How far from the dwarf (in cells, along x and z) a column for a ladder is looked for: down
## into the meadow, and up into the mountain's face.
const NEAR := 8
const FAR := 20
## The close-ups in the full-screen 3D view: the camera's size (metres tall), closer than the
## player's nearest zoom (camera_rig.gd ZOOM_MIN, 8).
const CLOSE := 4.0
## The wide views of the ladder in its shaft (60a to 60c).
const WIDE := 6.0
## The rides (`_ride`): game seconds a step, and the most the dwarf's drawn feet may move in one
## (a walk or a climb moves them about 0.02 m a step; more is a jump).
const RIDE := 1.0 / 60.0
const JUMP := 0.05
## The rungs' wood on screen (`_rung_pixels`): its green and blue against its red, lit or shaded
## (palette.rs RUNG_WOOD, sRGB e6c892: 0.87 and 0.63), apart from the dirt's and the bark's (about
## 0.69 and 0.47), the dwarf's beard and skin; at least this many in a view of the ladder.
const RUNG_GREEN := Vector2(0.77, 0.92)
const RUNG_BLUE := Vector2(0.5, 0.7)
const RUNG_MIN := 60
## Where across a level the climb sheets (`_climb_sheet`) catch the dwarf: the move's progress.
const SHEET_AT := [0.0, 0.2, 0.4, 0.6, 0.8]
## Seed 42: a sealed cavern under the meadow, its top at y = 3 under x 13..15, z 27..29
## (unknown.gd). A trench one block deep dug into the meadow (level 6) over it, its two cells then
## on level TRENCH_LEVEL, right over the cavern's roof (y = 4).
const TRENCH: Array[Vector3i] = [Vector3i(14, 5, 28), Vector3i(15, 5, 28)]
const TRENCH_LEVEL := 5
## A meadow cell over the cavern, beside the trench: a ladder from it takes one level (y = 5)
## before the cavern's roof (y = 4), with open air under it.
const MEADOW_OVER := Vector3i(13, 6, 28)

var kit: ShotKit
var main: Node3D
## The way from the ladder's column to the wall it stands against, as the dwarf's moves on it give
## it (dwarf_move's `ladder`), once he has climbed it.
var _wall := Vector3.ZERO


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("ladder shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.slice.lively = false
	main.legend_on = false
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main.set_view_2d(true)
	main._layout_hud()
	await kit.park_mouse()
	if not await _help_lines():
		return false
	if not await kit.pick_tool("ladder"):
		return false
	var label: String = main.tools.shown_name()
	if label != "Ladder" or main.tools.cell_count() != main._tools.size():
		return kit.fail("ladder shots: the tool bar says '%s' with %d tools" % [label,
			main.tools.cell_count()])
	# The whole bar, its name included, within the window with a margin.
	var bar_end: float = main.tools.get_global_rect().end.x
	print("ladder_tool_bar end=%.0f map=%.0f" % [bar_end, main.get_viewport().get_visible_rect().end.x])
	if bar_end > main.get_viewport().get_visible_rect().end.x - 12.0:
		return kit.fail("ladder shots: the tool bar ends at x %.0f, past the window's margin" % bar_end)
	await kit.stop_time()
	var cell := _start(LEVEL - DEPTH, DEPTH, false, NEAR)
	if cell.x < 0:
		return kit.fail("ladder shots: no meadow cell near the dwarf takes a ladder of %d levels" % DEPTH)
	print("ladder cell=%s dwarf=%s" % [cell, main.sim.dwarf_cell(0)])
	var ok: bool = await _place(cell) and await _order(cell) and await _dig(cell) \
		and await _hover(cell) and await _climb(cell) and await _cut_views(cell) \
		and await _down(cell) and await _from_foot(cell) and await _up() and await _cavern()
	Engine.time_scale = 1.0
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
	await kit.passes(5)
	for drop in ["Esc", "a right click"]:
		if not await _put(cell):
			return false
		if drop == "Esc":
			kit.key(KEY_ESCAPE)
		else:
			_right_click(kit.cell_on_screen(cell))
		await kit.passes(3)
		print("ladder_dropped by=%s say='%s'" % [drop, main.message.text])
		if not main.ladder_plan._ladder.is_empty() or main.message.text != "Ladder dropped":
			return kit.fail("ladder shots: %s left the ladder placed ('%s')" % [drop, main.message.text])
	if not await _put(cell):
		return false
	for i in DEPTH:
		kit.key(KEY_PAGEDOWN)
		await kit.passes(2)
	kit.hover(kit.cell_on_screen(cell))
	await kit.passes(3)
	var say: String = main.message.text
	var boxes: int = main.ladder_plan._ladder_preview.get_child_count()
	print("ladder_preview level=%d say='%s' boxes=%d" % [main.sim.view_level(), say, boxes])
	var want := "Ladder · level %s → %s · %d levels" % [_named(LEVEL), _named(LEVEL - DEPTH), DEPTH]
	if main.ladder_plan._ladder.get("cell") != cell or say != want or boxes != DEPTH:
		return kit.fail("ladder shots: the preview says '%s' with %d boxes, not '%s' with %d" % [
			say, boxes, want, DEPTH])
	_frame(LEVEL - DEPTH, cell)
	await kit.passes(25)
	await kit.shot("58a_ladder_preview_map")
	return true


## Back on `cell`'s level, the ladder placed on `cell` by a click; fails unless the readout asks
## for the depth.
func _put(cell: Vector3i) -> bool:
	main.sim.set_view_level(cell.y)
	main._on_level_changed()
	var at := kit.cell_on_screen(cell)
	kit.hover(at)
	await kit.passes(3)
	kit.click(at)
	await kit.passes(3)
	var say: String = main.message.text
	if main.ladder_plan._ladder.get("cell") != cell or not say.ends_with("PgDn / PgUp to set the depth"):
		return kit.fail("ladder shots: a click on %s placed %s ('%s')" % [cell, main.ladder_plan._ladder, say])
	return true


## The click on the bottom level orders it: queued, its signs to be on each level, shot on its
## middle level.
func _order(cell: Vector3i) -> bool:
	kit.click(kit.cell_on_screen(cell))
	await kit.passes(3)
	var said: String = main.journal.last()  # an order given: the journal tells it
	var ordered: int = main.sim.designated_blocks().size()
	print("ladder_ordered journal='%s' orders=%d" % [said, ordered])
	if ordered != DEPTH or not main.ladder_plan._ladder.is_empty() \
			or not said.begins_with("Ordered: Ladder · level %s → %s" % [_named(LEVEL), _named(LEVEL - DEPTH)]):
		return kit.fail("ladder shots: %d blocks ordered of %d ('%s')" % [ordered, DEPTH, said])
	if not _signs(cell, LEVEL - DEPTH, LEVEL, "58b, queued"):
		return false
	kit.put_aside()
	_frame(LEVEL - DEPTH / 2, cell)
	await kit.passes(25)
	await kit.shot("58b_ladder_queued_map")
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
	for shot in [["59a_ladder_dug_middle_map", LEVEL - DEPTH / 2],
			["59b_ladder_dug_foot_map", LEVEL - DEPTH], ["59c_ladder_dug_top_map", LEVEL]]:
		_frame(shot[1], cell)
		await kit.passes(25)
		if not _toast_at_level(shot[0]):
			return false
		await kit.shot(shot[0])
	return true


## Tool 1 over the ladder on its middle level: the whole ladder outlined, the readout naming the
## levels it links.
func _hover(cell: Vector3i) -> bool:
	if not await kit.pick_tool("dig"):
		return false
	_frame(LEVEL - DEPTH / 2, cell)
	kit.hover(kit.cell_on_screen(cell))
	await kit.passes(3)
	var text: String = main.hover.get("ladder_text", "")
	var cells: Array = main.hover.get("ladder_cells", [])
	print("ladder_hover text='%s' cells=%s" % [text, cells])
	var want := "Ladder · levels %s ↔ %s · %d levels" % [_named(LEVEL - DEPTH), _named(LEVEL), DEPTH]
	var dug := range(1, DEPTH + 1).map(func(k): return Vector3i(cell.x, LEVEL - k, cell.z))
	if text != want or cells.size() != DEPTH or not dug.all(func(c): return c in cells):
		return kit.fail("ladder shots: the hover says '%s' with cells %s, not '%s' with %s (%s)" % [
			text, cells, want, dug, main.hover])
	await kit.passes(5)
	await kit.shot("59d_ladder_hover_map")
	# The level line says the dig is refused there, on its middle and on its top (its way out).
	for level in [LEVEL - DEPTH / 2, LEVEL]:
		_frame(level, cell)
		kit.hover(kit.cell_on_screen(cell))
		await kit.passes(3)
		var line: String = main._level_text()
		print("ladder_hover_line level=%d '%s'" % [level, line])
		var refused := "Can't dig: a ladder passes there (ladder in "
		if not line.contains(refused) or line.contains("Dig:") \
				or (level == LEVEL) != line.contains(", its top"):
			return kit.fail("ladder shots: hovered with Dig on level %d, the level line says '%s'" % [
				level, line])
	kit.put_aside()
	return true


## A dig ordered on the meadow past the ladder's top: the dwarf climbs out, caught halfway up a
## level of the ladder; then on, off its top; then his dig done.
func _climb(cell: Vector3i) -> bool:
	var given := _meadow_dig(cell)
	if given.x < 0:
		return kit.fail("ladder shots: no dig down on the meadow past the ladder's top")
	var halfway := func() -> bool:
		var move: Dictionary = main.sim.dwarf_move(0)
		return move.kind == "ladder_up" and move.progress >= 0.45 \
			and main.sim.dwarf_cell(0).y > LEVEL - DEPTH
	main.set_view_2d(false)  # his 3D view goes with him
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
	var hold: Vector3 = move.ladder
	if absf(hold.length() - 1.0) > 0.01:
		return kit.fail("ladder shots: halfway up the ladder, he is not held against it (%s)" % hold)
	_wall = hold
	kit.settle_effects()
	main.set_view_2d(true)
	_frame(at.y, cell)
	await kit.passes(25)
	if not _under_dwarf("59e"):
		return false
	await kit.shot("59e_ladder_climb_map")
	# Full screen: the shaft's contour, the ladder on its far wall, he against it.
	await _close_3d(at.y, feet + Vector3.UP * 0.6)
	if not _against_ladder("59f"):
		return false
	await kit.shot("59f_ladder_climb_3d")
	# The same moment at the game's normal distance (camera_rig.gd ZOOM_DEFAULT), then close with
	# the camera turned half round: the ladder on the shaft's near wall.
	main.rig.camera.size = main.rig.ZOOM_DEFAULT
	await kit.passes(25)
	await kit.shot("59i_ladder_climb_normal_3d")
	main.rig._set_yaw(main.rig._yaw + 180.0)
	main.rig.camera.size = CLOSE
	await kit.passes(25)
	await kit.shot("59j_ladder_climb_near_wall_3d")
	main.rig._set_yaw(main.rig._yaw - 180.0)
	main.sim.set_view_level(LEVEL)
	main.set_level_cut(false)
	main.rig.position = Vector3(cell.x + 0.5, LEVEL, cell.z + 0.5)
	main.rig.set_zoom(6.0)
	await kit.passes(25)
	await kit.shot("59g_ladder_mouth_3d")
	if not await _climb_sheet("59k_ladder_up", "ladder_up", int((move.from as Vector3).y) + 1, cell):
		return false
	# Over the top: three quarters up the move from its top block to the way out.
	var over_top := func() -> bool:
		var m: Dictionary = main.sim.dwarf_move(0)
		return m.kind == "ladder_up" and m.progress >= 0.75 and main.sim.dwarf_cell(0).y == LEVEL - 1
	if not await _ride(over_top, 30.0, "climbing out"):
		return false
	await _close_3d(LEVEL, main.sim.dwarf_position(0) + Vector3.UP * 0.6)
	await kit.shot("61a_ladder_off_top_3d")
	if not await _ride(func(): return main.sim.designated_blocks().is_empty(), 120.0, "the dig out"):
		return false
	main.set_view_2d(true)
	return true


## The first block on the meadow a dig down takes, 3 to 7 cells from the ladder's column along x or
## z (with the dig down tool); x -1 when none.
func _meadow_dig(cell: Vector3i) -> Vector3i:
	main.sim.set_tool(main.tool_index("dig_down"))
	for k in range(3, 8):
		for way in [Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)]:
			var block: Vector3i = Vector3i(cell.x, LEVEL - 1, cell.z) + way * k
			if main.sim.order(block, Vector3i.ZERO).is_empty():
				return block
	return Vector3i(-1, -1, -1)


## The ladder alone in the full-screen 3D view, the dwarf on the meadow: cut at its middle level
## (60a) and at its foot (60b), and from the surface, cut at LEVEL, its rails over the way out
## (60c). Each fails unless the ladder's rungs show (`_rung_pixels`).
func _cut_views(cell: Vector3i) -> bool:
	for view in [["60a_ladder_cut_middle_3d", LEVEL - DEPTH / 2], ["60b_ladder_cut_foot_3d", LEVEL - DEPTH],
			["60c_ladder_mouth_cut_3d", LEVEL]]:
		var level: int = view[1]
		await _close_3d(level, Vector3(cell.x + 0.5, level + 0.5, cell.z + 0.5), WIDE)
		await kit.shot(view[0])
		var at: Vector2 = main.camera.unproject_position(Vector3(cell.x + 0.5, level + 0.3, cell.z + 0.5))
		var half := int(kit.node.get_viewport().get_visible_rect().size.y / WIDE * 1.2)
		var rungs := _rung_pixels(Rect2i(Vector2i(at) - Vector2i(half, half), Vector2i(half, half) * 2))
		print("ladder_cut_view %s level=%d rung_pixels=%d" % [view[0], level, rungs])
		if rungs < RUNG_MIN:
			return kit.fail("ladder shots: %s, %d pixels of rung wood round the shaft (at least %d)" % [
				view[0], rungs, RUNG_MIN])
	main.set_view_2d(true)
	return true


## A dig ordered on a wall beside the ladder's foot, away from its wall: the dwarf climbs down,
## caught halfway down a middle level (61b), and digs it standing at the ladder's foot, not from
## the level over it (61c); then the block past it, from the foot's floor: he steps off the
## ladder into the alcove dug.
func _down(cell: Vector3i) -> bool:
	main.sim.set_tool(main.tool_index("dig"))
	var foot := Vector3i(cell.x, LEVEL - DEPTH, cell.z)
	var given := Vector3i(-1, -1, -1)
	for way in [-_wall, Vector3(_wall.z, 0, -_wall.x), Vector3(-_wall.z, 0, _wall.x)]:
		var block := foot + Vector3i(way.round())
		if given.x < 0 and main.sim.order(block, Vector3i.ZERO).is_empty():
			given = block
	if given.x < 0:
		return kit.fail("ladder shots: no dig beside the ladder's foot")
	print("ladder_down dig=%s" % given)
	main.set_view_2d(false)
	var halfway := func() -> bool:
		var m: Dictionary = main.sim.dwarf_move(0)
		return m.kind == "ladder_down" and m.progress >= 0.5 \
			and main.sim.dwarf_cell(0).y == LEVEL - DEPTH / 2 + 1
	if not await _ride(halfway, 60.0, "climbing down"):
		return false
	await _close_3d(floori(main.sim.dwarf_position(0).y), main.sim.dwarf_position(0) + Vector3.UP * 0.6)
	if not _against_ladder("61b"):
		return false
	await kit.shot("61b_ladder_climb_down_3d")
	var below := int((main.sim.dwarf_move(0).from as Vector3).y) - 1
	if not await _climb_sheet("61f_ladder_down", "ladder_down", below, cell):
		return false
	var digging := func() -> bool:
		return main.sim.dwarf_activity(0) == "digging" and main.sim.dwarf_move(0).kind == ""
	if not await _ride(digging, 30.0, "down to the dig"):
		return false
	await kit.step_for(0.4, RIDE)  # into the swing
	await _close_3d(main.sim.dwarf_cell(0).y, main.sim.dwarf_position(0) + Vector3.UP * 0.6)
	if main.sim.dwarf_cell(0) != foot:
		return kit.fail("ladder shots: 61c, he digs from %s, not from the ladder's foot %s" % [main.sim.dwarf_cell(0), foot])
	await kit.shot("61c_ladder_dig_at_foot_3d")
	if not await _ride(func(): return main.sim.designated_blocks().is_empty(), 120.0, "the dig at the foot"):
		return false
	var past := given + (given - foot)
	if not main.sim.order(past, Vector3i.ZERO).is_empty():
		return kit.fail("ladder shots: no dig past the alcove at %s" % past)
	if not await _ride(func(): return main.sim.designated_blocks().is_empty(), 120.0, "the alcove"):
		return false
	print("ladder_alcove dwarf=%s" % main.sim.dwarf_cell(0))
	# A room dug on the ladder's own side: the rock it stands against at its foot and the block
	# beside that. The ladder keeps its wall (checked on the next climb, `_from_foot`), standing
	# over the new room's mouth (61e).
	var behind := foot + Vector3i(_wall.round())
	for block in [behind, behind + Vector3i(Vector3(_wall.z, 0, -_wall.x).round())]:
		var refused: String = main.sim.order(block, Vector3i.ZERO)
		if not refused.is_empty():
			return kit.fail("ladder shots: no dig of the room at %s behind the ladder ('%s')" % [block, refused])
		if not await _ride(func(): return main.sim.designated_blocks().is_empty(), 120.0, "the room"):
			return false
	await _close_3d(LEVEL - DEPTH, Vector3(cell.x + 0.5, LEVEL - DEPTH + 0.5, cell.z + 0.5))
	await kit.shot("61e_ladder_room_3d")
	main.set_view_2d(true)
	return true


## A dig ordered on the meadow again: the dwarf walks to the ladder's foot and climbs, caught a
## third up its first level, stepping onto it (61d), then out and digging.
func _from_foot(cell: Vector3i) -> bool:
	var given := _meadow_dig(cell)
	if given.x < 0:
		return kit.fail("ladder shots: no second dig down on the meadow")
	print("ladder_from_foot dig=%s" % given)
	main.set_view_2d(false)
	var on_foot := func() -> bool:
		var m: Dictionary = main.sim.dwarf_move(0)
		return m.kind == "ladder_up" and m.progress >= 0.3 and main.sim.dwarf_cell(0).y == LEVEL - DEPTH
	if not await _ride(on_foot, 60.0, "to the foot"):
		return false
	var hold: Vector3 = main.sim.dwarf_move(0).ladder
	print("ladder_wall after the room: %s, ordered with %s" % [hold.normalized(), _wall])
	if hold.normalized().distance_to(_wall) > 0.01:
		return kit.fail("ladder shots: the room dug behind it moved the ladder to %s from %s" % [
			hold.normalized(), _wall])
	await _close_3d(LEVEL - DEPTH, main.sim.dwarf_position(0) + Vector3.UP * 0.6)
	await kit.shot("61d_ladder_on_foot_3d")
	if not await _ride(func(): return main.sim.designated_blocks().is_empty(), 120.0, "climbing out again"):
		return false
	main.set_view_2d(true)
	return true


## A contact sheet of the dwarf's ladder loop across one level, as `<name>_sheet.png`: the game
## run by hand (RIDE steps) to the `kind` move ("ladder_up" or "ladder_down") from level `from`,
## then to each of SHEET_AT of it, the full-screen 3D view still, close, cut at the lower of the
## move's two levels (the ladder of the level over the cut stands whole, and he is drawn whole
## while his feet are under it), a crop round the ladder each. Fails after 30 game seconds without that move.
func _climb_sheet(name: String, kind: String, from: int, cell: Vector3i) -> bool:
	var on_it := func() -> bool:
		var m: Dictionary = main.sim.dwarf_move(0)
		return m.kind == kind and int((m.from as Vector3).y) == from
	if not await kit.step_until(on_it, 30.0, RIDE):
		return kit.fail("ladder shots: %s, no %s move from level %d (move %s)" % [name, kind, from,
			main.sim.dwarf_move(0)])
	var low := from if kind == "ladder_up" else from - 1
	var mid := Vector3(cell.x + 0.5, low + 1.0, cell.z + 0.5)
	await _close_3d(low, mid)
	var frames: Array[Image] = []
	for at in SHEET_AT:
		if not await kit.step_until(func(): return main.sim.dwarf_move(0).progress >= at, 2.0, RIDE):
			return kit.fail("ladder shots: %s, the move did not reach %.1f" % [name, at])
		print("ladder_sheet %s at=%.1f progress=%.3f feet=%s clip=%s %.3f" % [name, at,
			main.sim.dwarf_move(0).progress, main.sim.dwarf_position(0), main.dwarves[0]._activity,
			main.dwarves[0]._player.current_animation_position])
		await kit.passes(2)
		await RenderingServer.frame_post_draw
		frames.append(_crop(mid, Vector2(1.5, 2.2)))
	kit.save_sheet(name, frames, -1, "", SHEET_AT.size())
	return true


## A crop of the screen as last drawn, `metres` (across, up) round the world point `at`.
func _crop(at: Vector3, metres: Vector2) -> Image:
	var view := Vector2i(kit.node.get_viewport().get_visible_rect().size)
	var size := Vector2i(metres * view.y / main.camera.size)
	var c := Vector2i(main.camera.unproject_position(at))
	var rect := Rect2i(c - size / 2, size).intersection(Rect2i(Vector2i.ZERO, view))
	return kit.node.get_viewport().get_texture().get_image().get_region(rect)


## The full-screen 3D view, its level cut on at `level`, close on `focus` (camera size `size`) at
## the starting yaw, the dig effects run to their end; the frames it takes to draw.
func _close_3d(level: int, focus: Vector3, size := CLOSE) -> void:
	kit.settle_effects()
	main.set_view_2d(false)
	main.sim.set_view_level(level)
	main.set_level_cut(true)
	main.rig.position = focus
	main._rim = INF  # time is stopped: it would never get there
	main.rig.camera.size = size
	await kit.passes(25)


## Runs the game by hand in steps of RIDE until `done`, the 3D view following the dwarf: fails (as
## `name`) after `limit` game seconds, when his drawn feet jump (more than JUMP in a step), or when,
## held wholly on the ladder (dwarf_move's `ladder`), he is not against it (`_against_ladder`).
func _ride(done: Callable, limit: float, name: String) -> bool:
	await kit.stop_time()
	var view: Node3D = main.dwarves[0]
	var last: Vector3 = view.global_position
	var t := 0.0
	var worst := 0.0
	var held := 0
	var run := 0
	while not done.call():
		if t > limit:
			return kit.fail("ladder shots: %s, not done after %.0f game seconds (at %s, move %s)" % [
				name, limit, main.sim.dwarf_cell(0), main.sim.dwarf_move(0)])
		kit.step(RIDE)
		t += RIDE
		var at: Vector3 = view.global_position
		var jump := at.distance_to(last)
		worst = maxf(worst, jump)
		if jump > JUMP:
			return kit.fail("ladder shots: %s, the dwarf jumps %.3f m in a step at %s (move %s)" % [
				name, jump, at, main.sim.dwarf_move(0)])
		last = at
		var hold: Vector3 = main.sim.dwarf_move(0).ladder
		run = run + 1 if hold.length() > 0.999 else 0
		if run > 0:
			held += 1
			# Turned to the ladder after a third of a second on it (main.gd eases the turn).
			if not _against_ladder(name, run > 20):
				return false
	print("ladder_ride %s seconds=%.2f worst_step=%.4f held_steps=%d" % [name, t, worst, held])
	return true


## The dwarf drawn against the ladder he is on: LADDER_REACH from his column's middle towards its
## wall (within 0.03), and with `facing_too` on a ladder move, facing it (within about 18°); fails
## (as `name`) unless. Held wholly on it.
func _against_ladder(name: String, facing_too := true) -> bool:
	var view: Node3D = main.dwarves[0]
	var move: Dictionary = main.sim.dwarf_move(0)
	var hold: Vector3 = move.ladder
	var from: Vector3 = move.from
	var off := Vector2(view.global_position.x - from.x, view.global_position.z - from.z)
	var want: Vector2 = Vector2(hold.x, hold.z) * view.LADDER_REACH
	var facing := Vector2(sin(view.rotation.y), cos(view.rotation.y))
	var looks := facing.dot(Vector2(hold.x, hold.z).normalized()) if hold.length() > 0.0 else 0.0
	facing_too = facing_too and move.kind in ["ladder_up", "ladder_down"]  # digging, he faces the block
	if hold.length() < 0.999 or off.distance_to(want) > 0.03 or (facing_too and looks < 0.95):
		return kit.fail("ladder shots: %s, the dwarf is %s off his column, not %s, facing %s against %s (move %s)" % [
			name, off, want, facing, hold, move])
	return true


## Pixels of the rungs' wood (RUNG_GREEN, RUNG_BLUE) in `rect` of the screen as last drawn.
func _rung_pixels(rect: Rect2i) -> int:
	var image := kit.node.get_viewport().get_texture().get_image()
	rect = rect.intersection(Rect2i(Vector2i.ZERO, image.get_size()))
	var n := 0
	for y in range(rect.position.y, rect.end.y):
		for x in range(rect.position.x, rect.end.x):
			var c := image.get_pixel(x, y)
			if c.r > 0.45 and c.g / c.r >= RUNG_GREEN.x and c.g / c.r <= RUNG_GREEN.y \
					and c.b / c.r >= RUNG_BLUE.x and c.b / c.r <= RUNG_BLUE.y:
				n += 1
	return n


## A ladder up UP levels into a wall near the dwarf: placed on LEVEL, PgUp, ordered, dug; its top
## shot on the level above.
func _up() -> bool:
	if not await kit.pick_tool("ladder"):
		return false
	var cell := _start(LEVEL + UP, UP, true, FAR)
	if cell.x < 0:
		return kit.fail("ladder shots: no wall near the dwarf takes a ladder up %d levels" % UP)
	print("ladder_up cell=%s dwarf=%s" % [cell, main.sim.dwarf_cell(0)])
	_frame(LEVEL, cell)
	await kit.passes(5)
	if not await _put(cell):
		return false
	for i in UP:
		kit.key(KEY_PAGEUP)
		await kit.passes(2)
	kit.click(kit.cell_on_screen(cell))
	await kit.passes(3)
	var said: String = main.journal.last()  # an order given: the journal tells it
	print("ladder_up_ordered journal='%s'" % said)
	if not said.begins_with("Ordered: Ladder · level %s → %s" % [_named(LEVEL), _named(LEVEL + UP)]):
		return kit.fail("ladder shots: the ladder up says '%s'" % said)
	kit.put_aside()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 900.0):
		return kit.fail("ladder shots: the ladder up left orders after 900 game seconds: %s" % [
			main.sim.designated_blocks()])
	if not _signs(cell, LEVEL, LEVEL + UP, "59h, up"):
		return false
	kit.settle_effects()
	_frame(LEVEL + UP, cell)
	await kit.passes(25)
	if not _toast_at_level("59h"):
		return false
	await kit.shot("59h_ladder_up_top_map")
	return true


## The ladders over the hidden cavern (62a to 62h, see the header): dropped whole when found, then
## refused, then ordered part way.
func _cavern() -> bool:
	# A new game of the same world: the first ladder's foot found a cavern nearby; this one is
	# still unknown at the start.
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	await kit.stop_time()
	main.sim.set_tool(main.tool_index("dig"))
	for block in TRENCH:
		var refused: String = main.sim.order(block, Vector3i.ZERO)
		if not refused.is_empty():
			return kit.fail("ladder shots: the trench at %s refused: %s" % [block, refused])
	main.markers._refresh_markers()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 300.0):
		return kit.fail("ladder shots: the trench is not dug after 300 game seconds")
	if not await kit.pick_tool("ladder"):
		return false
	# Over the unknown cavern: ordered whole, 4 levels down to level 1.
	var cell := Vector3i(TRENCH[0].x, TRENCH_LEVEL, TRENCH[0].z)
	var told: int = main.journal.lines().size()
	if not await _ladder_to(cell, 1, "Ladder · level %s → %s · 4 levels" % [_named(5), _named(1)], true):
		return false
	if main.sim.designated_blocks().size() != 4:
		return kit.fail("ladder shots: %d blocks ordered over the cavern, not 4" % main.sim.designated_blocks().size())
	kit.put_aside()
	_frame(TRENCH_LEVEL, cell)
	await kit.passes(25)
	await kit.shot("62a_ladder_over_cavern_queued_map")
	var dropped := "Ladder %s → %s dropped: a cavern opens under level %s" % [_named(5), _named(1), _named(4)]
	if not await kit.step_until(func(): return main.journal.last() == dropped, 300.0):
		return kit.fail("ladder shots: the ladder over the cavern was not dropped ('%s')" % main.journal.last())
	await kit.step_for(5.0)  # nothing more to tell of it
	var lines: Array = main.journal.lines().slice(told)
	print("ladder_over_cavern journal=%s orders=%s" % [lines, main.sim.designated_blocks()])
	var of_it := lines.filter(func(l): return l.contains("Ladder") or l.begins_with("Order dropped"))
	var want := ["Ordered: Ladder · level %s → %s · 4 levels" % [_named(5), _named(1)], dropped]
	# Compared line by line: a typed array never equals an untyped one.
	if of_it.size() != 2 or of_it[0] != want[0] or of_it[1] != want[1] \
			or not main.sim.designated_blocks().is_empty():
		return kit.fail("ladder shots: over the cavern, the journal tells %s of it, %d orders left" % [
			of_it, main.sim.designated_blocks().size()])
	var shown: int = main.sim.view_level()
	for level in range(1, TRENCH_LEVEL + 1):
		main.sim.set_view_level(level)
		var sign: String = main.slice.ladder_sign(Vector2i(cell.x, cell.z))
		if not sign.is_empty():
			main.sim.set_view_level(shown)
			return kit.fail("ladder shots: level %d still shows '%s' on the dropped ladder's column" % [level, sign])
	main.sim.set_view_level(shown)
	kit.settle_effects()
	for view in [["62b_ladder_over_cavern_dropped_map", TRENCH_LEVEL], ["62c_ladder_over_cavern_cavern_level_map", 3]]:
		_frame(view[1], cell)
		await kit.passes(25)
		await kit.shot(view[0])
	# The level line names ground seen through open air by its level: from the meadow (level 6),
	# the trench's floor is level 5's.
	_frame(TRENCH_LEVEL + 1, cell)
	kit.hover(kit.cell_on_screen(cell))
	await kit.passes(3)
	var line: String = main._level_text()
	print("ladder_hover_through_air '%s'" % line)
	if not line.contains("dirt floor at level %s" % _named(5)):
		return kit.fail("ladder shots: over the trench from level 6, the level line says '%s'" % line)
	# The cavern known. On the other trench cell, the ladder cannot even be placed: no level down
	# or up from there can be carved.
	var refusal := "Can't carve a ladder: open air under level %s" % _named(4)
	var other := Vector3i(TRENCH[1].x, TRENCH_LEVEL, TRENCH[1].z)
	_frame(TRENCH_LEVEL, other)
	await kit.passes(5)
	kit.hover(kit.cell_on_screen(other))
	await kit.passes(3)
	kit.click(kit.cell_on_screen(other))
	await kit.passes(3)
	print("ladder_place_refused say='%s' hover_error='%s'" % [main.message.text, main.hover.get("dig_error", "")])
	if main.message.text != refusal or not main.ladder_plan._ladder.is_empty():
		return kit.fail("ladder shots: placed on the trench over the known cavern, it says '%s'" % main.message.text)
	await kit.passes(20)
	await kit.shot("62d_ladder_place_refused_map")
	# On the wall beside the trench (the meadow's floor block, a wall on level 5): placed (a level
	# up could be carved there), then down to level 1: refused, the preview saying what the click
	# says, its first step the dig of that wall not ordered either.
	var wall := Vector3i(MEADOW_OVER.x, TRENCH_LEVEL, MEADOW_OVER.z)
	# One level down, on the level of the block where it stops: in 3D the preview's grey-blue box
	# over that block, squashed under the level cut (62e). Then dropped, and again to level 1.
	if not await _ladder_to(wall, TRENCH_LEVEL - 1, refusal, false):
		return false
	var stop: Dictionary = main.ladder_plan._check_ladder()
	print("ladder_refused_preview level=%d steps=%s stop=%s boxes=%d" % [main.sim.view_level(),
		stop.steps, stop.get("stop"), main.ladder_plan._ladder_preview.get_child_count()])
	if not stop.steps.is_empty() or stop.get("stop") != wall + Vector3i.DOWN:
		return kit.fail("ladder shots: the refused preview boxes %s, stops at %s" % [stop.steps, stop.get("stop")])
	main.rig.position = Vector3(wall.x + 0.5, TRENCH_LEVEL, wall.z + 0.5)
	await kit.passes(20)
	await kit.shot("62e_ladder_refused_preview_stop_level_map")
	kit.key(KEY_ESCAPE)
	await kit.passes(3)
	if not await _ladder_to(wall, 1, refusal, false):
		return false
	await kit.passes(20)
	await kit.shot("62f_ladder_refused_preview_map")
	told = main.journal.told()  # lines told, a repeat of the newest included
	kit.click(kit.cell_on_screen(wall))
	await kit.passes(3)
	print("ladder_refused say='%s' journal told %d more, last '%s'" % [main.message.text,
		main.journal.told() - told, main.journal.last()])
	if main.message.text != refusal or main.journal.told() != told \
			or not main.sim.designated_blocks().is_empty():
		return kit.fail("ladder shots: over the known cavern, the click says '%s', %d orders" % [
			main.message.text, main.sim.designated_blocks().size()])
	await kit.passes(20)
	await kit.shot("62g_ladder_refused_map")
	# From the meadow beside: part way, one level of five.
	var part := "Ladder · level %s → %s · 1 of 5 levels; stops at level %s: open air under level %s" % [_named(6), _named(5), _named(5), _named(4)]
	if not await _ladder_to(MEADOW_OVER, 1, part, true):
		return false
	kit.put_aside()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 300.0):
		return kit.fail("ladder shots: the ladder part way is not dug after 300 game seconds")
	if not _signs(MEADOW_OVER, MEADOW_OVER.y - 1, MEADOW_OVER.y, "62h, part way"):
		return false
	kit.settle_effects()
	_frame(MEADOW_OVER.y - 1, MEADOW_OVER)
	await kit.passes(25)
	await kit.shot("62h_ladder_part_way_dug_map")
	return true


## The ladder tool placed on `cell`, taken down to level `to` (PgDn): fails unless the preview says
## `want`; with `order`, then clicked: fails unless the journal says "Ordered: " and `want`.
func _ladder_to(cell: Vector3i, to: int, want: String, order: bool) -> bool:
	_frame(cell.y, cell)
	await kit.passes(5)
	if not await _put(cell):
		return false
	for i in cell.y - to:
		kit.key(KEY_PAGEDOWN)
		await kit.passes(2)
	kit.hover(kit.cell_on_screen(cell))
	await kit.passes(3)
	print("ladder_to cell=%s level=%d say='%s'" % [cell, main.sim.view_level(), main.message.text])
	if main.message.text != want:
		return kit.fail("ladder shots: the ladder on %s says '%s', not '%s'" % [cell, main.message.text, want])
	if not order:
		return true
	kit.click(kit.cell_on_screen(cell))
	await kit.passes(3)
	var said: String = main.journal.last()
	print("ladder_to ordered journal='%s'" % said)
	if said != "Ordered: " + want:
		return kit.fail("ladder shots: the ladder on %s ordered says '%s'" % [cell, said])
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


## The dwarf's cell on the map shown is a ladder's (its sign hidden under him, as a ramp's, its fill
## his cell's); fails unless.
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
	if said.begins_with("Level ") and not said.begins_with("Level %s " % _named(main.sim.view_level())):
		return kit.fail("ladder shots: %s, the message says '%s' on level %d" % [name, said,
			main.sim.view_level()])
	return true


## The help: one line (main.gd HELP), H for all of it and back; fails
## unless.
func _help_lines() -> bool:
	main._layout_hud()
	var short: int = main.help.get_line_count()
	kit.key(KEY_H)
	await kit.passes(2)
	var full: int = main.help.get_line_count()
	kit.key(KEY_H)
	await kit.passes(2)
	var back: int = main.help.get_line_count()
	print("ladder_help lines short=%d full=%d back=%d" % [short, full, back])
	if short > 1 or full <= 2 or back != short:
		return kit.fail("ladder shots: the help takes %d lines (H: %d, H again: %d)" % [short,
			full, back])
	return true


## The map on `level`, centred on `cell`'s column, and the 3D half looking at it there.
func _frame(level: int, cell: Vector3i) -> void:
	main.sim.set_view_level(level)
	main._on_level_changed()
	main.map_camera.position = (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	main.rig.position = Vector3(cell.x + 0.5, level + 1, cell.z + 0.5)


func _right_click(pos: Vector2) -> void:
	for pressed in [true, false]:
		var ev := InputEventMouseButton.new()
		ev.button_index = MOUSE_BUTTON_RIGHT
		ev.pressed = pressed
		ev.position = pos
		ev.global_position = pos
		Input.parse_input_event(ev)


## A level of the world as the player reads it.
func _named(level: int) -> String:
	return main.sim.level_name(level)
