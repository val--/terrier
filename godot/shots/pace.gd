extends RefCounted
## Shot 57, two paces (`--pace-only` runs it alone; in no other run), on a new game of the
## seed-42 world with two dwarves, free time off: each sent to dig a rock block of the
## mountain's west face (items.gd's), dwarf 1 made tired first (sleep below its low mark; needs
## are off, so he works on). Dwarf 0 hurries to his block (TerrierSim.dwarf_move's `hurry`: the
## walk clip faster, a slight lean), dwarf 1 ambles: 8 frames 0.125 game seconds apart, the
## camera still, in one sheet (57_paces_walk_sheet.png). Fails unless, as the frames begin, dwarf
## 0 hurries on a flat step and dwarf 1 walks one.

const ShotKit := preload("res://shots/kit.gd")
## Seed 42: rock blocks of the mountain's west face, dug from the meadow west of them.
const FACE: Array[Vector3i] = [Vector3i(22, 7, 21), Vector3i(22, 7, 24)]
## Dwarf 1's sleep, a fraction of full: below the low mark (600 of 4 800), above urgent.
const TIRED := 0.1
const FRAMES := 8
const EVERY := 0.125
## The crops' width, in metres.
const WIDTH := 8.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("pace shot: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(2)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	if main.world.level_mode():
		main.set_level_cut(false)
	main.set_tool(main.tool_index("dig"))
	main.set_view_2d(false)
	main.rig.follow = null
	await kit.park_mouse()
	main.sim.set_dwarf_needs(1, 1.0, TIRED)
	main.rig.set_zoom(WIDTH)
	await kit.seconds(0.8)
	for block in FACE:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("pace shot: dig at %s refused: %s" % [block, error])
	main._refresh_markers()
	var walking := func(i: int) -> bool: return main.sim.dwarf_move(i).kind == "walk"
	var start := Time.get_ticks_msec()
	while not (walking.call(0) and walking.call(1)):
		if Time.get_ticks_msec() - start > 5000:
			return kit.fail("pace shot: both dwarves not on a flat step within 5 s")
		await kit.node.get_tree().process_frame
	var moves := [main.sim.dwarf_move(0), main.sim.dwarf_move(1)]
	print("pace_sheet hurry=%s,%s seconds=%.2f,%.2f" % [moves[0].hurry, moves[1].hurry,
		moves[0].seconds, moves[1].seconds])
	if not moves[0].hurry or moves[1].hurry:
		return kit.fail("pace shot: dwarf 0 should hurry and dwarf 1 (tired) walk")
	# Still, on the two and a little towards the face, where both go.
	var at: Vector3 = (main.sim.dwarf_position(0) + main.sim.dwarf_position(1)) / 2.0
	at = at.lerp(Vector3(FACE[0] + FACE[1]) / 2.0 + Vector3(0.0, 1.0, 0.5), 0.3)
	main.rig.position = at
	var frames: Array[Image] = []
	for k in FRAMES:
		await RenderingServer.frame_post_draw
		frames.append(_crop(at))
		await kit.seconds(EVERY)
	kit.save_sheet("57_paces_walk", frames, -1, "", 4)
	return true


## A 4:3 crop `WIDTH` metres wide around `point`.
func _crop(point: Vector3) -> Image:
	var view := Vector2i(kit.node.get_viewport().get_visible_rect().size)
	var w := int(WIDTH * view.y / main.camera.size)
	var c := Vector2i(main.camera.unproject_position(point))
	var crop := Rect2i(c - Vector2i(w / 2, w * 3 / 8), Vector2i(w, w * 3 / 4)).intersection(Rect2i(Vector2i.ZERO, view))
	return kit.node.get_viewport().get_texture().get_image().get_region(crop)
