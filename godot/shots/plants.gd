extends RefCounted
## No shot (`--plants-only`, in no other run): what grows is left out where it is too small to show (TerrierView.fit_plants), and nowhere else. The
## same views with it all drawn must be the same: the whole world, the level cut, and the ghost terrain over it.
## In the shots' own world: its hills rise over the cut.

const ShotKit := preload("res://shots/kit.gd")
## Metres of view height at which some chunks' plants are too small, then all.
const ZOOMS := [85.0, 105.0, 130.0]
const PITCHES := [-35.264, -60.0]
## A view height in pixels at which every plant is large enough.
const HUGE := 1e6
## Two pictures of one view may differ by 3 (of 255) on a few hundred pixels, plants or not; with chunks wrongly left out, by 99 and more at the worst.
const NOISE := 12

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.set_wind(0.0)
	main.rig.follow = null
	main.set_view_2d(false)
	await kit.park_mouse()
	# The level of the lowest ground: the hills are over the cut, for the ghost to show.
	var size: Vector3i = main.sim.world_size()
	var low := Vector3(0.0, INF, 0.0)
	for x in range(8, size.x - 8, 4):
		for z in range(8, size.z - 8, 4):
			var y: float = main.sim.surface_level(x + 0.5, z + 0.5)
			if y < low.y:
				low = Vector3(x + 0.5, y, z + 0.5)
	main.sim.set_view_level(int(low.y))
	var failed := PackedStringArray()
	for view in ["whole world", "level cut", "ghost terrain"]:
		main.set_level_cut(view != "whole world")
		main.set_ghost_terrain(view == "ghost terrain")
		main._on_level_changed()
		await kit.real_seconds(1.0)
		Engine.time_scale = 0.0
		main.rig.set_process(false)
		main.rig.position = low
		var most := 0
		for pitch: float in PITCHES:
			for zoom: float in ZOOMS:
				main.rig.set_zoom(zoom)
				main.rig.rotation.x = deg_to_rad(pitch)
				var fitted := await _picture()
				most = maxi(most, _hidden())
				RenderingServer.frame_pre_draw.disconnect(main._fit_plants)
				main.world.fit_plants(main.rig.camera, HUGE)
				var whole := await _picture()
				RenderingServer.frame_pre_draw.connect(main._fit_plants)
				if _differ(fitted, whole):
					failed.append("%s, %d m at %d degrees" % [view, zoom, pitch])
		print("plants shots: %s, %d chunks' plants hidden at the most" % [view, most])
		if view == "ghost terrain" and not main._ghost_shown:
			failed.append("the ghost terrain does not show")
		elif view == "whole world" and most == 0:  # the cut leaves some out by itself
			failed.append("%s: none left out" % view)
		main.rig.set_process(true)
		Engine.time_scale = 1.0
	if not failed.is_empty():
		return kit.fail("plants shots: not as with all the plants drawn: %s" % ", ".join(failed))
	return true


func _picture() -> Image:
	await kit.frames(4)
	await RenderingServer.frame_post_draw
	return main.get_viewport().get_texture().get_image()


func _hidden() -> int:
	return main.world.get_children().filter(func(n: Node) -> bool: return str(n.name).begins_with("tufts_") and not n.visible).size()


func _differ(a: Image, b: Image) -> bool:
	if a.get_data() == b.get_data():
		return false
	a.convert(Image.FORMAT_RGB8)
	b.convert(Image.FORMAT_RGB8)
	var one := a.get_data()
	var other := b.get_data()
	for i in one.size():
		if absi(one[i] - other[i]) > NOISE:
			return true
	return false
