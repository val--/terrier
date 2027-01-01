extends RefCounted
## Shots 51 (`--carry-ring-only`, in no other run): on a new game of the seed-42 world with 5
## dwarves, free time off, the ring under each dwarf in his map colour (TerrierSlice.dwarf_color):
## at the default zoom (51a), close up (51b), with the level cut on at their level (51c). Then one
## of them digs a rock block of the mountain's west face, a stockpile is laid out on the meadow
## and the nearest dwarf hauls the stone: caught carrying it, time stopped, close up from three
## sides (51d; 51e, behind the cliff: his see-through silhouette and ring; 51f), the stone on his
## right shoulder, held at once though he took it out of sight; then sheets of him from the four turns and over one walk cycle (51g,
## kit.carry_sheets). Fails unless one carries the stone.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Seed 42: a rock block of the mountain's west face, dug from the meadow (items.gd's first).
const FACE := Vector3i(22, 7, 21)
## The stockpile's corners (x, z) on the meadow, on the spawn's level (items.gd's).
const PILE := [Vector2i(16, 21), Vector2i(19, 24)]

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("carry/ring shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(5)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	if main.world.level_mode():
		main.set_level_cut(false)
	main.set_tool(main.tool_index("dig"))
	main.set_view_2d(false)
	main.rig.follow = null
	await kit.park_mouse()
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	await kit.seconds(0.8)
	await kit.shot("51a_rings_3d_default_zoom")
	main.rig.set_zoom(6.0)
	await kit.seconds(0.5)
	await kit.shot("51b_rings_3d_close")
	main.set_level_cut(true)
	await kit.seconds(0.5)
	await kit.shot("51c_rings_3d_level_cut")
	main.set_level_cut(false)
	return await _carry()


func _carry() -> bool:
	var error: String = main.sim.order(FACE, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("carry/ring shots: dig at %s refused: %s" % [FACE, error])
	main.markers._refresh_markers()
	Engine.time_scale = FAST
	var start := kit.msec()
	while not main.sim.designated_blocks().is_empty():
		if kit.msec() - start > 60000:
			Engine.time_scale = 1.0
			return kit.fail("carry/ring shots: dig not done in 60 s")
		await kit.node.get_tree().process_frame
	var level: int = main.sim.dwarf_cell(0).y - 1
	var laid: Dictionary = main.sim.stockpile(Vector3i(PILE[0].x, level, PILE[0].y),
		Vector3i(PILE[1].x, level, PILE[1].y))
	if not laid.ok:
		Engine.time_scale = 1.0
		return kit.fail("carry/ring shots: no stockpile: %s" % laid.text)
	# Run by hand (time stopped) to the pickup, then a step or two on his way: no frame runs past
	# the carry.
	# The camera far off meanwhile: seen again, he has it in his arms at once (DwarfView.be_seen).
	main.rig.position += Vector3(60.0, 0.0, -60.0)
	if not await kit.step_until(func(): return _carrier() >= 0, 120.0):
		Engine.time_scale = 1.0
		return kit.fail("carry/ring shots: nobody carried the stone in 120 game seconds")
	var who := _carrier()
	if not _holds_at_once(who):
		Engine.time_scale = 1.0
		return false
	await kit.step_for(0.3)
	if main.sim.dwarf_carrying(who) != "stone":
		Engine.time_scale = 1.0
		return kit.fail("carry/ring shots: the stone was put down within 0.3 s")
	print("carrying dwarf=%d cell=%s" % [who, main.sim.dwarf_cell(who)])
	main.rig.position = main.sim.dwarf_position(who) + Vector3.UP * 0.6
	main.rig.camera.size = 3.0  # closer than the player's nearest zoom (ZOOM_MIN)
	await kit.passes(20)
	await kit.shot("51d_stone_carried_close")
	# Quarter turns at once (the rig's tween stands still with time): from one side the cliff
	# hides him, his see-through silhouette and ring in his colour; from the other he shows.
	main.rig._set_yaw(45.0)
	await kit.passes(10)
	await kit.shot("51e_stone_carried_xray_turned")
	main.rig._set_yaw(-135.0)
	await kit.passes(10)
	await kit.shot("51f_stone_carried_close_turned")
	await kit.carry_sheets("51g_stone_carried", who)
	main.rig._set_yaw(-45.0)
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	Engine.time_scale = 1.0
	return true


## Whether dwarf `who`, out of sight when he took the stone, holds it as soon as he is seen.
func _holds_at_once(who: int) -> bool:
	var view: Node3D = main.dwarves[who]
	if not view._unseen:
		return kit.fail("carry/ring shots: he was to take the stone out of sight")
	main.rig.position = main.sim.dwarf_position(who)
	kit.step(0.0)
	var g: Node = view._gestures
	var off: float = (g._hand[0] as Vector3).distance_to(g.POSES[g.CARRIES.stone[0][0]])
	print("carrying seen again: %s, held %.2f, his hand %.3f off it" % [not view._unseen, g.held(), off])
	if view._unseen or g.held() < 0.99 or off > 0.01 or absf(view.load_node.scale.x - 1.0) > 0.01:
		return kit.fail("carry/ring shots: seen again, he does not hold the stone yet")
	return true


## The first dwarf carrying a stone, or -1.
func _carrier() -> int:
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_carrying(i) == "stone":
			return i
	return -1
