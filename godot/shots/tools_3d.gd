extends RefCounted
## Shots 74a to 74i, the tools in the full-screen 3D view cut at the level (`--tools-3d-only` runs
## it alone, in no other run), on the seed-42 world with 3 dwarves, game time stopped while orders
## are given. At each angle of the camera (C, camera_rig.gd ANGLES) and from its four turns, every cell of the shown level the 3D view
## has on screen is pointed at by its floor or its wall's top, and must be hovered with the same
## block, tool check and depth as on the map (`_agrees`; 75*, the angles). Then, at 45°, the game's, with real clicks and drags: Dig down
## by a click and over a rectangle (74a mid-drag, 74b), an order cancelled by a click and the rest by
## a drag, a ramp turned by R (74c), a stockpile (74d), a tree felled by a click on its crown (74e), a
## drag in the mountain's rock (74f), and a ladder placed, taken down four levels and ordered (74g).
## The walls are full height but for a part of it: X lowers them (camera and level kept), the cells
## pointed at are then checked again at each angle (77*_low_walls), and the corridor (77*_low_corridor: 60 %
## of its floor in sight at least at 35°).
## Game time then runs: the dwarves dig the ladder; a corridor is dug at
## its foot, watched from the level above (nothing of the dwarves shows, no shake: `_from_the_level_above`), whose cells the pointer finds through their openings at each angle (75*_corridor; its floor in
## sight: none at 35°, some at 45°, half at 60°, all from above), the ladder's sign in sight
## at each angle on its foot's level, a middle one and its mouth's (76a to 76l), and a room drawn off it (74h), and L refuses orders on the whole world (74i). Fails unless each gives
## the orders it should, and only those. Last, ramps next to a carved one, with the dwarves wherever
## they are: beside it the same way up (74l), at its foot the next step, one level down (74m), ordered
## by the click and dug (74n), and one turned to join nothing told before the click (74o).

const ShotKit := preload("res://shots/kit.gd")
const Layout := preload("res://shots/layout.gd")
const DigFeel := preload("res://dig_feel.gd")
const LEVEL := 7
const ZOOM := 16.0
## The ladder's levels: deep enough for a corridor and a room clear of the surface's ramps.
const DEPTH := 4

## How high over his feet a pickaxe is held near the top of its swing, in metres: the two-handed dig
## (dwarf_bases.py `dig`) takes its grip from 0.36 up to 0.64, on a dwarf drawn three quarters as tall.
const RAISED := 0.41

var kit: ShotKit
var main: Node3D
var buttons: Layout


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	buttons = Layout.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("3D tools: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	main.rig.follow = null
	buttons.open()
	await kit.seconds(0.3)
	if main.view_2d or not main._tools_on():
		return kit.fail("3D tools: not the 3D view with its tools")
	await kit.stop_time()
	var shots := {-60: "75b_angle_60", -90: "75c_angle_above", -45: "75g_angle_45", -35: "75a_angle_35"}
	for i in main.rig.ANGLES.size():  # from the shots' 35 degrees, round to it
		for id in (["dig", "dig_down", "stairs"] if i == 0 else ["dig_down"]):
			if not await kit.pick_tool(id) or not await _agrees(id):
				return false
		kit.hover(Vector2(24, 20))
		await _frame(Vector3(main.sim.dwarf_cell(0)) + Vector3(5, 0, 0), 24.0)
		if not await buttons.hud_shot(shots[int(main.rig.angle)]):
			return false
		if not await _next_angle():
			return false
	if not await _low_walls(true):
		return false
	for i in main.rig.ANGLES.size():
		for id in ["dig", "dig_down"]:
			if not await kit.pick_tool(id) or not await _agrees(id):
				return false
		kit.hover(Vector2(24, 20))
		await _frame(Vector3(main.sim.dwarf_cell(0)) + Vector3(5, 0, 0), 24.0)
		if not await buttons.hud_shot({35: "77a_low_walls_35", 45: "77h_low_walls_45", 60: "77b_low_walls_60", 90: "77c_low_walls_above"}[roundi(-main.rig.angle)]):
			return false
		if not await _next_angle():
			return false
	if not await _low_walls(false) or not await _next_angle():
		return false
	return await _digs() and await _ramp() and await _stockpile() and await _fell() \
		and await _rock() and await _ladder_and_room() and await _whole_world() \
		and await _staircase()


## The camera on `at`, `size` metres tall, with no glide under way.
func _frame(at: Vector3, size := ZOOM) -> void:
	main.rig._glide_y = NAN
	main.rig.position = at
	main.rig.set_zoom(size)
	await kit.frames(3)


## Where cell (x, z) of the level is on screen: the middle of its wall's top, or of its floor.
func _at(cell: Vector2i) -> Vector2:
	var level: int = main.sim.view_level()
	var hit := _map(cell)
	var y: float = main.world.cut_height() if hit.get("depth", 1) == 0 else float(level + 1 - hit.get("depth", 1))
	return main.camera.unproject_position(Vector3(cell.x + 0.5, y, cell.y + 0.5))


## What the map says of a cell.
func _map(cell: Vector2i) -> Dictionary:
	return main.slice.pick((Vector2(cell) + Vector2(0.5, 0.5)) * main.slice.cell_size())


## C, as the player presses it: the next angle, the look-at point, the zoom and the level kept.
func _next_angle() -> bool:
	var before := [main.rig.position, main.camera.size, main.sim.view_level(), main.rig._turned]
	var want: float = main.rig.ANGLES[(main.rig.ANGLES.find(main.rig.angle) + 1) % main.rig.ANGLES.size()]
	kit.key(KEY_C)
	await kit.frames(2)
	await _turned()
	var pitch: float = main.rig.rotation_degrees.x
	print("tools_3d angle %.1f, yaw %.1f, '%s'" % [pitch, main.rig._yaw, main.message.text])
	if absf(pitch - want) > 0.1 or before != [main.rig.position, main.camera.size,
			main.sim.view_level(), main.rig._turned]:
		return kit.fail("3D tools: C gives %.1f degrees, not %.1f, or moved the view" % [pitch, want])
	return await kit.crowns_agree("at %.0f degrees" % -pitch)


## From the four turns, the cells around the dwarves in sight say the same as on the map.
func _agrees(id: String) -> bool:
	var home: Vector3i = main.sim.dwarf_cell(0)
	for turn in 4:
		await _frame(Vector3(home.x + 6, LEVEL, home.z))
		var seen := 0
		var hidden := 0
		for z in range(home.z - 8, home.z + 9):
			for x in range(home.x - 6, home.x + 19):
				var cell := Vector2i(x, z)
				var want := _map(cell)
				if not want.hit or want.ramp != Vector3i.ZERO:
					continue
				var at := _at(cell)
				# A floor with terrain nearer the camera in front of it is out of sight.
				var ray: Dictionary = kit.pick_3d(at)
				if not ray.hit or ray.block != want.block:
					hidden += 1
					continue
				var got: Dictionary = main.pick_at(at)
				for part in ["hit", "cell", "block", "depth", "dig_error", "waits", "off_order"]:
					if got.get(part) != want.get(part):
						return kit.fail("3D tools: %s, turn %d, %s of cell %s is %s in 3D, %s on the map" % [
							id, turn, part, cell, got.get(part), want.get(part)])
				seen += 1
		print("tools_3d agrees %s angle=%.0f turn=%d cells=%d hidden=%d" % [id, -main.rig.angle, turn, seen, hidden])
		if seen < 200:
			return kit.fail("3D tools: only %d cells in sight" % seen)
		main.rig.rotate_step(1)
		await _turned()
	return true


## The camera's turn done (its tween stands still with game time stopped).
func _turned() -> void:
	Engine.time_scale = 1.0
	await kit.real_seconds(0.6)
	await kit.stop_time()


func _click(cell: Vector2i) -> void:
	var at := _at(cell)
	kit.hover(at)
	await kit.frames(2)
	kit.click(at)
	await kit.frames(2)
	if main.room_layout._room.has("levels"):  # stairs placed, one level: ordered
		kit.key(KEY_ENTER)
		await kit.frames(3)


## A drag from one cell to another, shot under way when `shot` is given.
func _drag(from: Vector2i, to: Vector2i, shot := "") -> void:
	var a := _at(from)
	var b := _at(to)
	kit.hover(a)
	await kit.frames(2)
	buttons.button(a, MOUSE_BUTTON_LEFT, true)
	await kit.frames(2)
	kit.hover(b)
	await kit.frames(3)
	if not shot.is_empty():
		await buttons.hud_shot(shot)
	buttons.button(b, MOUSE_BUTTON_LEFT, false)
	await kit.frames(3)


## The first rectangle of `size` cells near the dwarves where `accept` (a map pick) takes every
## cell, away from the dwarves; (-1, -1) when none.
func _find(size: Vector2i, accept: Callable) -> Vector2i:
	var home: Vector3i = main.sim.dwarf_cell(0)
	for reach in range(2, 24):
		for z in range(home.z - reach, home.z + reach + 1):
			for x in range(home.x - reach, home.x + reach + 1):
				var ok := true
				for dz in size.y:
					for dx in size.x:
						ok = ok and accept.call(_map(Vector2i(x + dx, z + dz)))
				if ok:
					return Vector2i(x, z)
	return Vector2i(-1, -1)


func _orders() -> Array:
	return Array(main.sim.designated_blocks())


func _expect(what: String, want: Array) -> bool:
	var got := _orders()
	print("tools_3d %s: %d orders, '%s' / '%s'" % [what, got.size(), main.message.text, main.journal.last()])
	if got.size() != want.size() or not want.all(func(b): return b in got):
		return kit.fail("3D tools: %s ordered %s, not %s" % [what, got, want])
	return true


## The floor blocks of the cells from `a` to `b`.
func _floor(a: Vector2i, b: Vector2i) -> Array:
	var out := []
	for z in range(mini(a.y, b.y), maxi(a.y, b.y) + 1):
		for x in range(mini(a.x, b.x), maxi(a.x, b.x) + 1):
			out.append(_map(Vector2i(x, z)).block)
	return out


## Dig on a floor and Dig down on a wall, a click or a drag: no order, and the HUD names the other tool.
func _wrong_digs(a: Vector2i, b: Vector2i) -> bool:
	var wall := _find(Vector2i(2, 1), func(h): return h.hit and h.depth == 0 and h.ramp == Vector3i.ZERO)
	for wrong in [["dig", a, b, "this is the floor, Dig down (2) takes it"],
			["dig_down", wall, wall + Vector2i.RIGHT, "this is a wall, Dig (1) takes it"]]:
		if not await kit.pick_tool(wrong[0]):
			return false
		await _frame(Vector3(wrong[1].x + 1, LEVEL, wrong[1].y + 1), 14.0)
		await _click(wrong[1])
		if not _expect("the wrong dig, a click", []) or not main.message.text.ends_with(wrong[3]):
			return kit.fail("3D tools: %s clicked on the other's block says '%s'" % [wrong[0], main.message.text])
		await buttons.hud_shot("74d_wrong_%s" % wrong[0])
		await _drag(wrong[1], wrong[2])
		if not _expect("the wrong dig, a drag", []) or not main.message.text.ends_with(wrong[3]):
			return kit.fail("3D tools: %s dragged on the other's blocks says '%s'" % [wrong[0], main.message.text])
	await _frame(Vector3(a.x + 2, LEVEL, a.y + 1.5), 14.0)
	return true


func _digs() -> bool:
	if not await kit.pick_tool("dig_down"):
		return false
	var a := _find(Vector2i(4, 3), func(h): return h.hit and h.depth == 1 and h.dig_error.is_empty() \
			and h.ramp == Vector3i.ZERO and not h.waits)
	if a.x < 0:
		return kit.fail("3D tools: no floor to dig")
	var b := a + Vector2i(3, 2)
	await _frame(Vector3(a.x + 2, LEVEL, a.y + 1.5), 14.0)
	if not await _wrong_digs(a, b):
		return false
	await _click(a)
	if not _expect("a click", _floor(a, a)):
		return false
	await _drag(a, b, "74a_drag_3d")
	if not _expect("a drag", _floor(a, b)):
		return false
	kit.hover(Vector2(24, 20))
	await kit.frames(2)
	await buttons.hud_shot("74b_dig_down_ordered_3d")
	if not await kit.pick_tool("cancel"):
		return false
	await _click(b)
	var left := _floor(a, b)
	left.erase(_map(b).block)
	if not _expect("cancel, a click", left):
		return false
	await _drag(b, a)
	return _expect("cancel, a drag", [])


func _ramp() -> bool:
	if not await kit.pick_tool("stairs"):
		return false
	var cell := _find(Vector2i(3, 3), func(h): return h.hit and h.depth == 1 and h.dig_error.is_empty() \
			and h.ramp == Vector3i.ZERO and not h.waits) + Vector2i.ONE
	await _frame(Vector3(cell.x, LEVEL, cell.y), 10.0)
	kit.hover(_at(cell))
	await kit.frames(3)
	var first: Vector3i = main.hover.get("order_rise", Vector3i.ZERO)
	kit.key(KEY_R)
	await kit.frames(3)
	var turned: Vector3i = main.hover.get("order_rise", Vector3i.ZERO)
	if turned == Vector3i.ZERO or turned == first:
		return kit.fail("3D tools: R does not turn the ramp (%s, %s)" % [first, turned])
	await buttons.hud_shot("74c_ramp_hover_3d")
	await _click(cell)
	var marks: Array = main.sim.order_marks().filter(func(m): return m.carve)
	if marks.size() != 1 or marks[0].block != _map(cell).block or marks[0].rise != turned:
		return kit.fail("3D tools: the ramp ordered is %s, not on %s rising %s" % [marks, cell, turned])
	return await _clear()


## A ramp, one beside it and the next step of the staircase, that one seen from the ramp's own level.
func _staircase() -> bool:
	main.set_level_cut(true)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	await kit.frames(3)
	if not await kit.pick_tool("stairs"):
		return false
	var flat := func(h): return h.hit and h.depth == 1 and h.dig_error.is_empty() \
			and h.ramp == Vector3i.ZERO and not h.waits and h.ramp_note.is_empty()
	var cell := _find(Vector2i(5, 5), flat) + Vector2i(2, 2)
	await _frame(Vector3(cell.x, LEVEL, cell.y), 10.0)
	await _click(cell)
	if not await _dug("the first ramp"):
		return false
	var first: Vector3i = _map(cell).block
	var rise: Vector3i = main.sim.ramp_at(first)
	var beside := cell + Vector2i(rise.z, rise.x)
	kit.hover(_at(beside))
	await kit.frames(3)
	if main.hover.order_rise != rise or main.hover.order_block != main.hover.block:
		return kit.fail("3D tools: beside a ramp rising %s, one rising %s" % [rise, main.hover.order_rise])
	await buttons.hud_shot("74l_ramp_beside_3d")
	kit.key(KEY_R)
	await kit.frames(3)
	if main.hover.ramp_note.is_empty() or main.message.text != main.hover.ramp_note:
		return kit.fail("3D tools: a ramp that joins nothing is not told ('%s')" % main.message.text)
	await buttons.hud_shot("74o_ramp_apart_3d")
	main.sim.set_view_level(first.y)
	main._on_level_changed()
	var foot := cell - Vector2i(rise.x, rise.z)
	kit.hover(_at(foot))
	await kit.frames(3)
	var next: Vector3i = first - rise + Vector3i.DOWN
	if main.hover.order_block != next or main.hover.order_rise != rise:
		return kit.fail("3D tools: at a ramp's foot, a ramp in %s rising %s, not in %s" % [
			main.hover.order_block, main.hover.order_rise, next])
	if not main.message.text.is_empty():
		return kit.fail("3D tools: still told '%s' on a ramp that joins" % main.message.text)
	await buttons.hud_shot("74m_ramp_next_step_3d")
	await _click(foot)
	if not await _dug("the next step"):
		return false
	if main.sim.ramp_at(next) != rise:
		return kit.fail("3D tools: the next step is not dug")
	kit.hover(Vector2(24, 20))
	await buttons.hud_shot("74n_staircase_3d")
	return true


## Game time run by hand until no order is left.
func _dug(what: String) -> bool:
	if main.sim.designated_blocks().is_empty():
		return kit.fail("3D tools: %s is not ordered (%s)" % [what, main.message.text])
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 60.0):
		return kit.fail("3D tools: %s is not dug in a minute" % what)
	await kit.frames(3)
	return true


## Every order taken back (the cancel tool over the whole level).
func _clear() -> bool:
	var size: Vector3i = main.sim.world_size()
	var tool: int = main.sim.tool()
	main.set_tool(main.tool_index("cancel"))
	main.sim.order_area(Vector3i(0, LEVEL - 1, 0), Vector3i(size.x - 1, LEVEL - 1, size.z - 1))
	main.set_tool(tool)
	main._orders_changed()
	await kit.frames(2)
	return _expect("cleared", [])


func _stockpile() -> bool:
	if not await kit.pick_tool("stockpile"):
		return false
	var a := _find(Vector2i(3, 2), func(h): return h.hit and h.depth == 1 and h.dig_error.is_empty())
	await _frame(Vector3(a.x + 1.5, LEVEL, a.y + 1), 12.0)
	await _drag(a, a + Vector2i(2, 1))
	var laid := _floor(a, a + Vector2i(2, 1)).all(func(b): return main.sim.stockpile_at(b))
	if not laid or main.sim.stockpile_tiles().size() != 6:
		return kit.fail("3D tools: the stockpile is %s" % main.sim.stockpile_tiles())
	await buttons.hud_shot("74d_stockpile_3d")
	await _drag(a, a + Vector2i(2, 1))
	if not main.sim.stockpile_tiles().is_empty():
		return kit.fail("3D tools: a drag from the stockpile does not take it out")
	return true


func _fell() -> bool:
	if not await kit.pick_tool("fell"):
		return false
	var home := Vector3(main.sim.dwarf_cell(0))
	var trees: Array = main.crowns._tree_props.keys().filter(func(c): return c.y == LEVEL)
	trees.sort_custom(func(a, b): return home.distance_to(Vector3(a)) < home.distance_to(Vector3(b)))
	for tree: Vector3i in trees:
		await _frame(Vector3(tree) + Vector3(0.5, 1, 0.5), 12.0)
		var height: int = main.crowns._tree_props[tree].get_meta("height")
		var crown: Vector2 = main.camera.unproject_position(Vector3(tree) + Vector3(0.5, height - 0.5, 0.5))
		if main.pick_at(crown).get("cell") != Vector2i(tree.x, tree.z):
			continue  # another tree stands in front
		kit.hover(crown)
		await kit.frames(2)
		kit.click(crown)
		await kit.frames(2)
		if not _expect("a click on a crown", [tree]):
			return false
		await buttons.hud_shot("74e_fell_3d")
		return await _cancel_tree(tree)
	return kit.fail("3D tools: no tree on the level")


func _cancel_tree(tree: Vector3i) -> bool:
	if not await kit.pick_tool("cancel"):
		return false
	await _click(Vector2i(tree.x, tree.z))
	return _expect("cancel, the tree", [])


## A drag over the wall tops of the mountain: a room in the rock, waiting for its way in.
func _rock() -> bool:
	if not await kit.pick_tool("dig"):
		return false
	var a := _find(Vector2i(4, 3), func(h): return h.hit and h.depth == 0 and h.dig_error.is_empty())
	if a.x < 0:
		return kit.fail("3D tools: no rock to dig")
	var b := a + Vector2i(3, 2)
	await _frame(Vector3(a.x + 2, LEVEL, a.y + 1.5), 14.0)
	await _drag(a, b, "74f_drag_rock_3d")
	if not _expect("a drag in the rock", _floor(a, b)):
		return false
	if not await kit.pick_tool("cancel"):
		return false
	await _drag(a, b)
	return _expect("cancel, the rock", [])


func _ladder_and_room() -> bool:
	if not await kit.pick_tool("ladder"):
		return false
	var cell := _find(Vector2i(1, 1), func(h): return h.hit and h.depth == 1 and h.dig_error.is_empty() \
			and main.sim.check_ladder(Vector3i(h.cell.x, LEVEL, h.cell.y), LEVEL - DEPTH).given == DEPTH)
	if cell.x < 0:
		return kit.fail("3D tools: no ladder %d levels down" % DEPTH)
	await _frame(Vector3(cell.x, LEVEL, cell.y), 12.0)
	var at := _at(cell)
	kit.hover(at)
	await kit.frames(2)
	kit.click(at)
	await kit.frames(2)
	for i in DEPTH:
		kit.key(KEY_PAGEDOWN)
	await kit.real_seconds(0.8)
	if main.ladder_plan._ladder.is_empty() or main.sim.view_level() != LEVEL - DEPTH:
		return kit.fail("3D tools: the ladder is not placed at its depth (%s)" % main.message.text)
	await buttons.hud_shot("74g_ladder_3d")
	kit.click(at)
	await kit.frames(2)
	print("tools_3d ladder: %s / %s" % [main.message.text, main.journal.last()])
	if _orders().size() < DEPTH or not main.ladder_plan._ladder.is_empty():
		return kit.fail("3D tools: the ladder is not ordered (%s)" % main.message.text)
	if not await kit.step_until(func(): return _orders().is_empty(), 120.0):
		return kit.fail("3D tools: the ladder is not dug")
	# A corridor, then a room off it, drawn from the corridor's opening.
	if not await kit.pick_tool("dig"):
		return false
	# Away from the ladder's own wall and from blocks under a ramp, which are not dug.
	var free := func(c: Vector2i) -> bool:
		var h := _map(c)
		return h.hit and h.depth == 0 and h.dig_error.is_empty()
	var ways := [Vector2i.RIGHT, Vector2i.LEFT, Vector2i.DOWN, Vector2i.UP].filter(func(w: Vector2i):
		return range(1, 5).all(func(i): return free.call(cell + w * i)) and range(2, 5).all(func(i):
			return range(1, 4).all(func(j): return free.call(cell + w * i + Vector2i(w.y, w.x) * j))))
	if ways.is_empty():
		return kit.fail("3D tools: no way out of the ladder's foot")
	var way: Vector2i = ways[0]
	var side := Vector2i(way.y, way.x)
	await _frame(Vector3(cell.x, LEVEL - DEPTH, cell.y), 12.0)
	await _drag(cell + way, cell + way * 4)
	if _orders().size() != 4:
		return kit.fail("3D tools: the corridor has %d orders, not 4" % _orders().size())
	if not await _from_the_level_above(cell + way * 3) \
			or not await kit.step_until(func(): return _orders().is_empty(), 120.0):
		return kit.fail("3D tools: the corridor is not dug")
	await kit.frames(3)
	var corridor := range(1, 5).map(func(i): return cell + way * i)
	for i in main.rig.ANGLES.size():
		if not await _corridor(corridor) or not await _next_angle():
			return false
	if not await _low_walls(true):
		return false
	for i in main.rig.ANGLES.size():
		if not await _corridor(corridor) or not await _next_angle():
			return false
	if not await _low_walls(false) or not await _ladder_signs(cell):
		return false
	var amid := cell + way * 3 + side * 2  # in the middle, clear of the side view
	await _frame(Vector3(amid.x, LEVEL - DEPTH, amid.y), 12.0)
	await _drag(cell + way * 2 + side, cell + way * 4 + side * 3)
	if _orders().size() != 9:
		return kit.fail("3D tools: the room has %d orders, not 9" % _orders().size())
	kit.settle_effects()
	await buttons.hud_shot("74h_underground_room_3d")
	if not await _low_walls(true):
		return false
	await kit.frames(3)
	for marker in main.get_node("Markers").get_children():
		var top: float = marker.position.y + marker.scale.y * marker.mesh.size.y / 2.0
		var bottom: float = marker.position.y - marker.scale.y * marker.mesh.size.y / 2.0
		if absf(bottom - main.sim.view_level()) > 0.05 or absf(top - (main.sim.view_level() + 0.3)) > 0.05:
			return kit.fail("3D tools: the order on %s is not its whole block, as low as the walls (top %.2f, scale %.2f)" % [
				marker.get_meta("block"), top, marker.scale.y])
	await buttons.hud_shot("77g_low_room_orders")
	# A drag's rectangle lies on the same tops.
	var from := _at(cell + way * 2 + side)
	kit.hover(from)
	await kit.frames(2)
	buttons.button(from, MOUSE_BUTTON_LEFT, true)
	kit.hover(_at(cell + way * 4 + side * 3))
	await kit.frames(3)
	var box: MeshInstance3D = main.highlight
	var over: float = box.position.y + box.scale.y * box.mesh.size.y / 2.0
	if not box.visible or absf(over - (main.sim.view_level() + 0.3)) > 0.05:
		return kit.fail("3D tools: the drag's rectangle is not at the low walls' height (top %.2f)" % over)
	kit.key(KEY_ESCAPE)
	await kit.frames(3)
	return await _low_walls(false)


## The corridor being dug: seen on its level, the digs shake the camera; its last block, dug from `cell`,
## seen from the level above, drawn low: nothing of the dwarf there or his pickaxe shows through the ground, and no
## dig shakes the camera. Fails unless.
func _from_the_level_above(cell: Vector2i) -> bool:
	var feels := main.get_children().filter(func(n): return n is DigFeel)
	var shaking := feels.map(func(f): return f.shakes_camera)
	var level := LEVEL - DEPTH
	var shook := {level: 0, level + 1: 0}
	var most := 0
	var looked := 0
	kit.hover(Vector2(24, 20))
	for look in [level, level + 1]:
		main.world.set_low_walls(look > level)  # the low ones hide the least
		main._apply_cut()
		main.sim.set_view_level(look)
		main._on_level_changed()
		await _frame(Vector3(cell.x + 0.5, look, cell.y + 0.5), 12.0)
		for f in feels:
			f.shakes_camera = true
			f._shake_px = 0.0
		var goal := 1 if look == level else 0  # blocks left as it is done
		for i in 1500:
			if _orders().size() <= goal:
				break
			kit.step(1.0 / 30.0)
			await kit.frames(1)
			for f in feels:
				if f._shake_px > 0.0:
					shook[look] += 1
				f._shake_px = 0.0
			# Whenever a pickaxe is at the top of its swing.
			var raised: bool = main.dwarves.any(func(v): return v._pickaxe.visible \
				and main.sim.dwarf_cell(v.index) == Vector3i(cell.x, level, cell.y) \
				and v._pickaxe.global_position.y > v.position.y + RAISED)
			if look > level and raised:
				looked += 1
				main.set_process(false)  # it shows them again each frame
				var with := await _over(cell)
				for view in main.dwarves:
					view.hide()
				var without := await _over(cell)
				main.set_process(true)
				var differ := 0 if with.get_data() == without.get_data() else 1
				most = maxi(most, differ)
				if differ > 0:
					await buttons.hud_shot("74k_dwarf_through_the_ground")
					break
	for i in feels.size():
		feels[i].shakes_camera = shaking[i]
	main.world.set_low_walls(false)
	main.sim.set_view_level(level)
	main._on_level_changed()
	await _frame(Vector3(cell.x + 0.5, level, cell.y + 0.5), 12.0)
	print("tools_3d dig seen from the level above: %s in %d looks, shakes by level %s" % [
		"something" if most > 0 else "nothing", looked, shook])
	if most > 0 or shook[level + 1] > 0:
		return kit.fail("3D tools: a dig shows on the level above (%s) or shakes it (%d times)" % [
			most > 0, shook[level + 1]])
	if looked == 0 or shook[level] == 0:
		return kit.fail("3D tools: no pickaxe raised under the level above, or no dig on the shown level shook the camera")
	return true


## The screen round the head of who stands in `cell`, under the shown level.
func _over(cell: Vector2i) -> Image:
	await kit.frames(2)
	await RenderingServer.frame_post_draw
	var at: Vector2 = main.camera.unproject_position(Vector3(cell.x + 0.5, main.sim.view_level(), cell.y + 0.5))
	return main.get_viewport().get_texture().get_image().get_region(Rect2i(Vector2i(at) - Vector2i(70, 70), Vector2i(140, 140)))


## The ladder on `cell` has the map's sign beside it in 3D at each angle, on its foot's level, one
## in its middle and its mouth's: in sight (its blue on screen, over whatever stands there) and off
## the shaft's middle.
func _ladder_signs(cell: Vector2i) -> bool:
	var names := "abcdefghijkl"
	var shot := 0
	for view in [[LEVEL - DEPTH, "↑"], [LEVEL - 1, "↕"], [LEVEL, "↓"]]:
		main.sim.set_view_level(view[0])
		main._on_level_changed()
		kit.hover(Vector2(24, 20))
		await _frame(Vector3(cell.x + 0.5, view[0], cell.y + 0.5), 24.0)
		kit.settle_effects()
		for i in main.rig.ANGLES.size():
			await kit.frames(3)
			var angle := roundi(-main.rig.angle)
			var signs: Array = main.world.ladder_signs().filter(func(s): return s.cell == cell)
			if signs.size() != 1 or signs[0].sign != view[1]:
				return kit.fail("3D tools: the ladder's sign on level %d is %s, not %s" % [view[0], signs, view[1]])
			var at: Vector2 = main.camera.unproject_position(signs[0].at)
			var metre: float = main.get_viewport().get_visible_rect().size.y / main.camera.size
			var shaft: Vector2 = main.camera.unproject_position(
				Vector3(cell.x + 0.5, main.world.cut_height(), cell.y + 0.5))
			await RenderingServer.frame_post_draw
			var image: Image = main.get_viewport().get_texture().get_image()
			var half := int(metre * 0.3)
			var blue := 0
			for y in range(-half, half + 1):
				for x in range(-half, half + 1):
					var c := image.get_pixelv(Vector2i(at) + Vector2i(x, y))
					blue += int(c.b > c.r * 1.3 and c.b > c.g * 1.15 and c.b > 0.35)
			var share := blue / pow(2.0 * half + 1.0, 2.0)
			print("tools_3d ladder sign level=%d angle=%d '%s': %.0f %% blue, %.2f m from the shaft" % [
				view[0], angle, view[1], 100.0 * share, at.distance_to(shaft) / metre])
			if share < 0.4 or at.distance_to(shaft) < 0.8 * metre:
				return kit.fail("3D tools: the ladder's sign is not in sight, or lies over its shaft")
			if not await buttons.hud_shot("76%s_ladder_sign_level%d_%d" % [names[shot], view[0], angle]):
				return false
			shot += 1
			if not await _next_angle():
				return false
	main.sim.set_view_level(LEVEL - DEPTH)
	main._on_level_changed()
	await _frame(Vector3(cell.x, LEVEL - DEPTH, cell.y), 12.0)
	return true


## X, as the player presses it: the walls low or full height, the view kept.
func _low_walls(on: bool) -> bool:
	var before := [main.rig.position, main.camera.size, main.sim.view_level(), main.rig.angle]
	kit.key(KEY_X)
	await kit.frames(3)
	print("tools_3d walls low=%s '%s'" % [main.world.low_walls(), main.message.text])
	if main.world.low_walls() != on or before != [main.rig.position, main.camera.size,
			main.sim.view_level(), main.rig.angle]:
		return kit.fail("3D tools: X does not turn the low walls %s, or moved the view" % ("on" if on else "off"))
	return true


## The pointer over the opening of the corridor (its cells), under the cut, finds its cells, never a
## wall, and each of them somewhere; its floor is in sight as much as the angle allows. With the dig tool, which takes the
## side of a wall (`TerrierView.picked_wall`), it may find instead a block beside the corridor, that can be dug.
func _corridor(corridor: Array) -> bool:
	var tool: int = main.sim.tool()
	main.set_tool(main.tool_index("dig"))
	for c: Vector2i in corridor:
		for i in 25:
			var got: Dictionary = main.pick_at(_over_opening(c, i))
			if not got.get("wall", false):
				if got.get("depth") != 1 and not got.get("ladder", false):
					return kit.fail("3D tools: Dig over corridor cell %s points at %s" % [c, got])
				continue
			var beside := false
			for way: Vector2i in [Vector2i.LEFT, Vector2i.RIGHT, Vector2i.UP, Vector2i.DOWN]:
				var open: Dictionary = main.slice.pick((Vector2(got.cell + way) + Vector2(0.5, 0.5)) * main.slice.cell_size())
				beside = beside or open.get("depth") == 1 or open.get("ladder", false)
			if not beside or got.block.y != main.sim.view_level() or not got.dig_error.is_empty():
				return kit.fail("3D tools: Dig over corridor cell %s points at the wall %s" % [c, got])
	main.set_tool(main.tool_index("dig_down"))
	var good := _corridor_floor(corridor)
	main.set_tool(tool)
	return good and await _corridor_shot()


## The `i`th of 25 points over the cell `c` of the corridor, at the height of its opening, on the screen.
func _over_opening(c: Vector2i, i: int) -> Vector2:
	var within := Vector3(0.1 + 0.2 * (i % 5), 0.0, 0.1 + 0.2 * floorf(i / 5.0))
	return main.camera.unproject_position(
		Vector3(c.x, main.sim.view_level() + (0.3 if main.world.low_walls() else 0.999), c.y) + within)


func _corridor_floor(corridor: Array) -> bool:
	var found := {}
	var floor_seen := 0
	for c: Vector2i in corridor:
		for i in 25:
			var within := Vector3(0.1 + 0.2 * (i % 5), 0.0, 0.1 + 0.2 * floorf(i / 5.0))
			var got: Dictionary = main.pick_at(_over_opening(c, i))
			if got.get("depth") != 1 and not got.get("ladder", false):  # the ladder in it is seen from its side
				return kit.fail("3D tools: the opening over corridor cell %s points at %s" % [c, got])
			found[got.cell] = true
			var on_floor := Vector3(c.x, main.sim.view_level(), c.y) + within
			var ray: Dictionary = kit.pick_3d(main.camera.unproject_position(on_floor))
			if ray.hit and ray.block == Vector3i(c.x, main.sim.view_level() - 1, c.y):
				floor_seen += 1
	var share := floor_seen / (25.0 * corridor.size())
	var angle: int = int(-main.rig.angle)
	print(("low walls, " if main.world.low_walls() else "") + "tools_3d corridor at %d degrees: %d cells pointed at, %.0f %% of its floor in sight" % [
		angle, found.size(), 100.0 * share])
	if not corridor.all(func(c): return found.has(c)):
		return kit.fail("3D tools: at %d degrees some corridor cells cannot be pointed at" % angle)
	var low: bool = main.world.low_walls()
	if share < ({35: 0.6, 45: 0.65, 60: 0.75, 90: 1.0} if low else {35: 0.0, 45: 0.15, 60: 0.5, 90: 1.0})[angle]:
		return kit.fail("3D tools: at %d degrees only %.0f %% of the corridor's floor is in sight" % [angle, 100.0 * share])
	return true


func _corridor_shot() -> bool:
	var low: bool = main.world.low_walls()
	var angle: int = int(-main.rig.angle)
	kit.settle_effects()
	kit.hover(Vector2(24, 20))
	await kit.frames(3)
	return await buttons.hud_shot(({35: "77d_low_corridor_35", 45: "77i_low_corridor_45", 60: "77e_low_corridor_60", 90: "77f_low_corridor_above"} if low \
		else {35: "75d_corridor_35", 45: "75h_corridor_45", 60: "75e_corridor_60", 90: "75f_corridor_above"})[angle])


## The whole world shown: a click gives no order and says why.
func _whole_world() -> bool:
	var before := _orders().size()
	kit.key(KEY_L)
	await kit.frames(3)
	var middle: Vector2 = main.get_viewport().get_visible_rect().get_center()
	kit.hover(middle)
	await kit.frames(2)
	kit.click(middle)
	await kit.frames(2)
	print("tools_3d whole world: '%s'" % main.message.text)
	if _orders().size() != before or main.hover.get("hit", false) or not "Pick a tool" in main.message.text:
		return kit.fail("3D tools: the whole world takes an order, or says nothing")
	return await buttons.hud_shot("74i_whole_world_3d")
