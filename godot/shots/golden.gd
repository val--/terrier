extends "res://shots/room_stairs.gd"
## The golden set (`--golden-only`, in no other run; tools/golden-shots runs it): a few shots of all the eye would notice, the same on every
## pixel from one run to the next, to compare two builds (tools/compare-shots). In the shots' own world, the fort of fort.gd (`_fort`); in a
## larger one (`--world=128 --calm-land`, the game's), the open country (`_land`). It checks little: the other scenarios do.

const Layout := preload("res://shots/layout.gd")
const STAIRS_VIEW := ["", Vector2(32.0, 32.0), 11.0]
## Metres of view height round one dwarf, closer than the player gets.
const CLOSE_UP := 3.0
## Where the pointer rests: on the level's panel, in every view. On the help (kit.park_mouse) its tip comes up.
const REST := Vector2(40, 60)


func run() -> bool:
	if main.sim.world_size().x > 48:
		return await _land()
	return await _fort()


func _fort() -> bool:
	if not await _dig(3):
		return false
	kit.hover(REST)
	main.set_lamplight(true)
	main.set_minimap(true)
	await _draw_faces()
	await _film(["", Vector2(26.0, 27.0), 16.0], "g01_level_cut")
	var at_work := func(d): return main.sim.dwarf_activity(d.index) == "digging"
	if not await kit.step_until(func(): return main.dwarves.any(at_work), 60.0):
		return kit.fail("golden: nobody digs")
	await _close_up(main.dwarves.filter(at_work)[0], "g02_dwarf_digging")
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("golden: the hall is not dug")
	if not await _items() or not await _stairs():
		return false
	# The whole colony: from the planning view, from its side, on the map.
	main.plan_rooms = true
	main.set_tool(main.tool_index("room"))
	Engine.time_scale = 1.0
	await kit.real_seconds(2.0)
	await kit.shot("g07_planning")
	main.set_tool(main.tool_index("dig"))
	main.plan_rooms = false
	await kit.frames(3)
	main.set_view_2d(true)
	main.slice.lively = true
	main.legend_on = true
	main.map_camera.position = Fort.CENTRE * main.slice.cell_size()
	main.map_camera.set_zoom_level(Layout.DEFAULT_MAP_ZOOM)
	await kit.real_seconds(1.0)
	await kit.shot("g08_map")
	main.legend_on = false
	main.set_view_2d(false)
	main.pick_dwarf(0)
	await kit.real_seconds(1.5)
	await kit.shot("g09_dwarf_eye")
	main.pick_dwarf(0)
	return true


## Stones on the floors, a stockpile filling up.
func _items() -> bool:
	var pile := Fort.STOCKPILE
	var laid: Dictionary = main.sim.stockpile(Vector3i(pile.position.x, LEVEL - 1, pile.position.y),
		Vector3i(pile.end.x - 1, LEVEL - 1, pile.end.y - 1))
	if not laid.ok:
		return kit.fail("golden: the stockpile refused: %s" % laid.text)
	if not await kit.step_until(func(): return main.sim.item_counts().stacked >= 20, Fort.HAUL_LIMIT):
		return kit.fail("golden: nothing stacked")
	await _film(["", Vector2(20.0, 27.0), 8.0], "g03_stockpile")
	return true


## A room laid out with stairs, its section open; ordered; dug.
func _stairs() -> bool:
	if not await kit.pick_tool("room") or not await _lay_out():
		return false
	Engine.time_scale = 1.0
	await _press("stairs")
	await kit.shot("g04_room_section")
	kit.key(KEY_ENTER)
	await kit.frames(4)
	main.set_tool(main.tool_index("dig"))
	kit.hover(REST)
	await kit.frames(3)
	await _film(STAIRS_VIEW, "g05_room_ordered")
	if main.sim.designated_blocks().is_empty():
		return kit.fail("golden: no room ordered: %s" % main.message.text)
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("golden: the room is not dug")
	kit.settle_effects()
	main.markers._refresh_markers()
	await _film(STAIRS_VIEW, "g06_stairs_dug")
	return true


## The game's meadow and hills, its HUD: noon, evening, night, from high up; a dwarf from near and his looks; trees felled.
func _land() -> bool:
	main.set_caverns(false)
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.rig.follow = null
	main.set_view_2d(false)
	main.set_minimap(true)
	main.rig.set_angle(main.START_ANGLE)
	main.set_level_cut(false)
	kit.hover(REST)
	await kit.frames(3)
	await kit.real_seconds(1.5)
	await _draw_faces()
	var home: Vector3 = main.dwarves[0].position
	for one: Array in [["g10_noon", 12.0, 24.0], ["g11_evening", 19.2, 24.0], ["g12_night", 23.0, 14.0], ["g13_high_up", 12.0, 160.0]]:
		main.daylight.held = one[1]
		main.rig.position = home
		main.rig.set_zoom(one[2])
		await kit.real_seconds(1.5)
		await kit.shot(one[0])
	main.daylight.held = 15.0
	await _close_up(main.dwarves[0], "g14_dwarf")
	main.open_wardrobe(0)
	Engine.time_scale = 1.0
	await kit.real_seconds(1.0)
	await kit.shot("g15_wardrobe")
	main.wardrobe.close()
	main.eye.close()
	main.rig.follow = null
	var trees: Array = main.crowns._tree_props.keys()
	trees.sort_custom(func(a, b): return Vector3(a).distance_to(home) < Vector3(b).distance_to(home))
	main.set_tool(main.tool_index("fell"))
	for tree: Vector3i in trees.slice(0, 2):
		var refused: String = main.sim.order(tree + Vector3i.DOWN, Vector3i.ZERO)
		if not refused.is_empty():
			return kit.fail("golden: felling %s refused: %s" % [tree, refused])
	main.markers._refresh_markers()
	if not await kit.step_until(func(): return main.sim.item_counts().loose >= 3, 200.0):
		return kit.fail("golden: no tree felled")
	main.set_level_cut(true)
	main.sim.set_view_level(trees[0].y)
	main._on_level_changed()
	main.rig.position = Vector3(trees[0]) + Vector3(0.5, 0.6, 0.5)
	main.rig.set_zoom(10.0)
	Engine.time_scale = 1.0
	await kit.real_seconds(2.0)  # the tree falls on the frames' time
	await kit.shot("g16_trees_felled")
	return true


## The faces of the dwarves' list drawn again: each is drawn once and kept, and the first ones, drawn while Godot still made its
## fast shaders ready on the side, were by chance a level off on a few pixels.
func _draw_faces() -> void:
	var drawn := func() -> bool: return main.portraits._drawing < 0 and main.portraits._asked.is_empty()
	await kit.frames(1)  # asked for by the list
	while not drawn.call():
		await kit.frames(1)
	for i in main.dwarves.size():
		main.portraits.redo(i)
	while not drawn.call():
		await kit.frames(1)
	await kit.frames(2)


## `view`, a dwarf, CLOSE_UP metres tall and from the front, time stopped; what stands before him is clipped.
func _close_up(view: Node3D, name: String) -> void:
	await kit.stop_time()
	var yaw: float = main.rig._yaw
	var facing: Vector3 = main.sim.dwarf_facing(view.index)
	main.rig.follow = null
	main.rig._set_yaw(rad_to_deg(atan2(facing.x, facing.z)) + 30.0)
	main.rig.position = view.position + Vector3.UP * 0.6
	main.camera.size = CLOSE_UP
	main.camera.near = CLOSE_UP * main.rig.LENS - 0.7
	await kit.frames(4)
	main.camera.near = CLOSE_UP * main.rig.LENS - 0.7
	await kit.frames(1)
	await kit.shot(name)
	main.camera.near = 0.1
	main.rig._set_yaw(yaw)
