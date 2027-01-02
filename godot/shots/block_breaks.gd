extends "res://shots/wall_sides.gd"
## Shots 133 (`--block-breaks-only --world=128`, in no other run): a dwarf digs a tunnel into the cliff of wall_sides.gd, seen through his own eyes at
## each of his strokes on the third block, side by side (133_strokes). Fails unless what is broken reads as a hole in the block, darker than the stone
## was, and not as stones stuck on it: paler than the wall, its facets seemed to grow on it stroke after stroke.

const DEEP := 3
## How much of the picture is looked at, round its middle.
const LOOKED := 0.5
## How much paler than after the first stroke it may be: 0.05 to 0.17 when the facets were.
const PALER := 0.04


func run() -> bool:
	var foot := _find_cliff()
	if foot == Vector3i.MIN:
		return kit.fail("block breaks: no cliff")
	main.sim.set_dwarf_count(1)
	main.add_dwarf_views()
	main.sim.set_free_time(false)
	for deep in DEEP:
		main.sim.order_dig(foot + _along - _out * deep)
	var last := foot + _along - _out * (DEEP - 1)
	var on_it := func() -> bool: return main.sim.dwarf_activity(0) == "digging" and main.sim.dwarf_target(0) == [last]
	if not await kit.step_until(on_it, 300.0):
		return kit.fail("block breaks: nobody digs %s" % last)
	Engine.time_scale = 1.0
	main.open_wardrobe(0)
	var feel: Node3D = main.find_child("DigFeel0", true, false)
	var strokes: Array[Image] = []
	var was := -1.0
	var still := 0
	for i in 600:
		await kit.frames(1)
		if not on_it.call():
			break
		still = still + 1 if feel._damage == was and feel._block == last else 0
		if feel._block == last and feel._damage != was:
			was = feel._damage
		if strokes.is_empty() and main.eye.visible or still == 4 and was > 0.0:  # the flash is over, the bite open
			await RenderingServer.frame_post_draw
			strokes.append(main.eye.camera.get_viewport().get_texture().get_image())
	if strokes.size() < 4:
		return kit.fail("block breaks: only %d strokes seen" % strokes.size())
	var size := strokes[0].get_size()
	var sheet := Image.create_empty(size.x * mini(strokes.size(), 4), size.y * ceili(strokes.size() / 4.0), false, Image.FORMAT_RGB8)
	var lights: Array[float] = []
	for i in strokes.size():
		var seen := strokes[i]
		seen.convert(Image.FORMAT_RGB8)
		sheet.blit_rect(seen, Rect2i(Vector2i.ZERO, size), Vector2i(i % 4, i / 4) * size)
		var part := seen.get_region(Rect2i(Vector2(size) * (1.0 - LOOKED) / 2.0, Vector2(size) * LOOKED))
		part.resize(1, 1, Image.INTERPOLATE_TRILINEAR)
		lights.append(part.get_pixel(0, 0).get_luminance())
	sheet.save_png(kit.out_dir.path_join("133_strokes.png"))
	print("block breaks: %d strokes, light %s" % [strokes.size(), lights])
	for i in range(2, lights.size()):
		if lights[i] > lights[1] + PALER:
			return kit.fail("block breaks: stroke %d makes the block paler: %s" % [i, lights])
	return true
