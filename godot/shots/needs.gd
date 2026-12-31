extends RefCounted
## Shots 52 to 55, needs (`--needs-only` runs it alone; in no other run), on a new game of the
## seed-42 world with three dwarves, free time off. The starting food near the spawn: its crates
## in 3D (52a) and its `%` on the map (52b). Then dwarf 0's hunger and dwarf 1's sleep are put on
## their urgent marks (set_dwarf_needs), so the next tick crosses them and the journal tells it:
## dwarf 0 walks to the food and eats, caught eating, time stopped (53a in 3D, 53b on the map);
## dwarf 1 lies down where he stands and sleeps (54a in 3D with his "z", 54b on the plain map,
## 54c on the lively one), then hovered on the map, his line and the journal's (55). Last a
## stockpile is laid out on the meadow and a dwarf hauls a ration there: caught carrying the
## loaf, time stopped, close up in 3D (56; it rides like a stone, carry_ring.gd's 51d). Fails
## unless the 3D view draws a crate as full as each cell has rations, dwarf 0 eats and dwarf 1 sleeps within 60 s, his hat on the floor (and back on his head when told),
## the journal tells both, the hover says he sleeps and a dwarf carries a ration within 30 s.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Gauges as fractions of full, on the sim's urgent marks (HUNGER_URGENT 600 of 2 400,
## SLEEP_URGENT 240 of 4 800): the next tick takes each below it.
const HUNGRY := 0.25
const TIRED := 0.05
## The stockpile's corners (x, z) on the meadow, on the spawn's level (carry_ring.gd's).
const PILE := [Vector2i(16, 21), Vector2i(19, 24)]

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("needs shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_needs(true)  # the runner turns them off: on for the new game, with its food
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	if main.world.level_mode():
		main.set_level_cut(false)
	main.set_tool(main.tool_index("dig"))
	await kit.park_mouse()
	return await _food() and await _eat() and await _sleep() and await _carry()


## The starting food, in 3D and on the map.
func _food() -> bool:
	var rations := Array(main.sim.item_pebbles("ration"))
	if rations.is_empty():
		return kit.fail("needs shots: no starting food")
	var middle := Vector3.ZERO
	for p: Vector3 in rations:
		middle += p / rations.size()
	main.set_view_2d(false)
	main.rig.follow = null
	main.rig.position = middle
	main.rig.set_zoom(6.0)
	await kit.seconds(0.8)
	var held := 0
	for i in main._rations.size():
		held += (i + 1) * main._rations[i].multimesh.instance_count
	if held != rations.size():
		return kit.fail("needs shots: crates of %d rations drawn for %d" % [held, rations.size()])
	await kit.shot("52a_food_3d")
	_map_on(Vector3i(middle.floor()))
	await kit.seconds(0.5)
	await kit.shot("52b_food_map")
	print("needs_food rations=%d" % rations.size())
	# What the top row says of it (supplies.gd).
	var told: String = main.supplies.parts.ration.get_child(1).text
	if not main.supplies.visible or not told.begins_with("%d · " % main.sim.supplies().ration) or not told.ends_with(" days"):
		return kit.fail("needs shots: the top row says '%s' of %d rations" % [told, rations.size()])
	for one in [[0, 0.0, "no food left"], [3, 0.2, "3 · under a day"], [14, 1.9, "14 · 1 day"], [30, 2.2, "30 · 2 days"]]:
		if main.supplies.food_text(one[0], one[1]) != one[2]:
			return kit.fail("needs shots: '%s' for %s" % [main.supplies.food_text(one[0], one[1]), one])
	return true


## Dwarf 0 made very hungry: caught eating, in 3D and on the map.
func _eat() -> bool:
	main.sim.set_dwarf_needs(0, HUNGRY, 1.0)
	main.sim.set_dwarf_needs(1, 1.0, TIRED)
	if not await _until(func(): return main.sim.dwarf_need(0) == "eating", 60.0):
		return kit.fail("needs shots: dwarf 0 did not eat in 60 s (%s)" % main.sim.dwarf_activity(0))
	main.set_view_2d(false)
	main.rig.position = main.sim.dwarf_position(0)
	await kit.seconds(1.8)  # he sits down
	Engine.time_scale = 0.0
	var eater = main.dwarves[0]
	if eater._player.current_animation != "eat" or not eater.hold_point("loaf").visible:
		Engine.time_scale = 1.0
		return kit.fail("needs shots: he does not sit with his loaf (%s)" % eater._player.current_animation)
	main.rig.set_zoom(5.0)
	await _frames(20)
	await kit.shot("53a_eating_3d")
	_map_on(main.sim.dwarf_cell(0))
	await _frames(5)
	await kit.shot("53b_eating_map")
	print("needs_eating cell=%s why='%s'" % [main.sim.dwarf_cell(0), main.sim.dwarf_activity(0)])
	Engine.time_scale = 1.0
	return true


## Whether dwarf 0, awake, has his hat off.
func eater_bareheaded() -> bool:
	var awake = main.dwarves[0]
	return awake._hat != null or not awake._rig.skeleton.get_node("Slot_headwear").visible


## Dwarf 1, very tired, asleep: in 3D, on both maps, then hovered, with the journal.
func _sleep() -> bool:
	if not await _until(func(): return main.sim.dwarf_need(1) == "sleeping", 60.0):
		return kit.fail("needs shots: dwarf 1 did not sleep in 60 s (%s)" % main.sim.dwarf_activity(1))
	# In 3D, where the views follow the sim, he lies down at the game's pace.
	main.set_view_2d(false)
	main.rig.position = main.sim.dwarf_position(1)
	main.rig.set_zoom(5.0)
	await kit.seconds(3.0)
	Engine.time_scale = 0.0
	var sleeper = main.dwarves[1]
	if sleeper._player.current_animation != "sleep" or sleeper._rig.face.amounts().get("blink", 0.0) < 0.99:
		Engine.time_scale = 1.0
		return kit.fail("needs shots: he is not curled up with his eyes shut (%s)" % sleeper._player.current_animation)
	var worn: Node3D = sleeper._rig.skeleton.get_node("Slot_headwear")
	if sleeper._hat == null or worn.visible or eater_bareheaded():
		Engine.time_scale = 1.0
		return kit.fail("needs shots: the sleeper's hat is not on the floor, or another's is")
	sleeper.doff(false)
	if sleeper._hat != null or not worn.visible:
		Engine.time_scale = 1.0
		return kit.fail("needs shots: he does not put his hat back on")
	sleeper.doff(true)
	var told: String = main.journal.label.text
	if not (told.contains("very hungry") and told.contains("very tired")):
		Engine.time_scale = 1.0
		return kit.fail("needs shots: the journal does not tell both needs (%s)" % told)
	await _frames(20)
	await kit.shot("54a_sleeping_3d")
	var cell: Vector3i = main.sim.dwarf_cell(1)
	_map_on(cell)
	await _frames(5)
	await kit.shot("54b_sleeping_map_plain")
	main.slice.lively = true
	await _frames(20)
	await kit.shot("54c_sleeping_map_lively")
	main.slice.lively = false
	var local: Vector2 = (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	kit.hover(main.slice.get_global_transform_with_canvas() * local)
	await _frames(10)
	if not main.level_label.text.contains("sleeping"):
		Engine.time_scale = 1.0
		return kit.fail("needs shots: the hover does not say he sleeps (%s)" % main.level_label.text)
	await kit.shot("55_sleeping_hover_journal")
	print("needs_sleeping cell=%s hover='%s' journal='%s'" % [cell,
		main.level_label.text.replace("\n", " | "), told.replace("\n", " | ")])
	Engine.time_scale = 1.0
	await kit.park_mouse()
	return true


## A stockpile laid out on the meadow, a ration hauled there: caught carried, close up in 3D.
func _carry() -> bool:
	var level: int = main.sim.dwarf_cell(0).y - 1
	var laid: Dictionary = main.sim.stockpile(Vector3i(PILE[0].x, level, PILE[0].y),
		Vector3i(PILE[1].x, level, PILE[1].y))
	if not laid.ok:
		return kit.fail("needs shots: no stockpile: %s" % laid.text)
	# Run by hand (time stopped) to the pickup, then a step or two on his way: no frame runs past
	# the carry.
	if not await kit.step_until(func(): return _carrier() >= 0, 120.0):
		Engine.time_scale = 1.0
		return kit.fail("needs shots: nobody carried a ration in 120 game seconds")
	var who := _carrier()
	main.set_view_2d(false)
	await kit.step_for(0.3)
	if main.sim.dwarf_carrying(who) != "ration":
		Engine.time_scale = 1.0
		return kit.fail("needs shots: the ration was put down within 0.3 s")
	main.rig.position = main.sim.dwarf_position(who) + Vector3.UP * 0.6
	var size: float = main.rig.camera.size
	main.rig.camera.size = 3.0  # closer than the player's nearest zoom (ZOOM_MIN)
	await _frames(20)
	await kit.shot("56_ration_carried_3d")
	print("needs_carrying dwarf=%d cell=%s" % [who, main.sim.dwarf_cell(who)])
	main.rig.camera.size = size
	Engine.time_scale = 1.0
	return true


## The first dwarf carrying a ration, or -1.
func _carrier() -> int:
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_carrying(i) == "ration":
			return i
	return -1


## The plain map on `cell`'s level, centred on it.
func _map_on(cell: Vector3i) -> void:
	main.set_view_2d(true)
	if main.sim.view_level() != cell.y:
		main.sim.set_view_level(cell.y)
	main.map_camera.position = (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	main.map_camera.set_zoom_level(5.0)


## Runs the game fast until `done` says so; false after `limit` real seconds.
func _until(done: Callable, limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not done.call():
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## `n` frames drawn (time may be stopped).
func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame
