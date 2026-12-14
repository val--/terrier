extends RefCounted
## The ramps for review (`--ramp-preview-shots=<dir>`, which runs this scenario alone, on the
## untouched world), at the play zoom (the dwarf about 80 px tall), on a flat stretch of meadow by
## the dwarf, the view turned so the ramps rise away from the camera, each at the surface and with
## the level cut one level down: a trench one block deep is dug; the ramp-up preview at its end (c)
## and the ramp-down preview on the surface (d); both ramps carved, the ramp up shot queued before
## (f, slowed down, the dwarf still far from it), out of the trench (a), and the ramp down from the
## surface (b); last a refused ramp down in red with its message (e). Saved as `<name>.png` and
## all of them on `sheet.png`. Fails if a preview does not show or the message runs off the
## screen.

const ShotKit := preload("res://shots/kit.gd")
## The dwarf (1.15 m) is about 80 px tall in the 720 px view: 720 / 80 x 1.15.
const PLAY_ZOOM := 10.4
const FAST := 4.0

var kit: ShotKit
var main: Node3D
var frames: Array[Image] = []
var dir := ""


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	dir = kit.ramp_dir


func run() -> bool:
	main.rig.follow = null
	await kit.park_mouse()
	var spot := _flat_spot()
	if spot.is_empty():
		return kit.fail("ramp shots: no flat stretch of ground near the dwarf")
	var o: Vector3i = spot.origin
	var d: Vector3i = spot.dir
	var s := o.y  # the surface level: a dwarf on it stands at this y
	print("shots: ramps, from %s going %s" % [o, d])
	# Turn the view until the ramps, rising along d, rise away from the camera (their slope
	# faces it).
	for i in 4:
		var forward: Vector3 = -main.camera.global_basis.z
		if forward.x * d.x + forward.z * d.z > 0.5:
			break
		main.rig.rotate_step(1)
		await kit.seconds(0.4)
	main.rig.set_zoom(PLAY_ZOOM)

	# The trench, one block deep, dug from its far end back, so the dwarf ends up away from the
	# ramp-up preview at that end.
	for k in [4, 3, 2]:
		if not await _order(KEY_1, o + d * k + Vector3i.DOWN, Vector3i.ZERO, "trench"):
			return false
	var wall: Vector3i = o + d * 5 + Vector3i.DOWN  # the trench's end, to become a ramp up
	var floor_block: Vector3i = o - d + Vector3i.DOWN  # by the dwarf's spot, to become a ramp down

	# c: the ramp-up preview at the trench's end; d: the ramp-down preview on the surface.
	if not await kit.pick_tool(KEY_3):
		return false
	if not await _preview(wall, d, "c1_ramp_up_preview_surface"):
		return false
	await _level(s - 1)
	if not await _preview(wall, d, "c2_ramp_up_preview_cut"):
		return false
	await _level(-1)
	if not await kit.pick_tool(KEY_2):
		return false
	if not await _preview(floor_block, d, "d1_ramp_down_preview_surface"):
		return false
	await _level(s - 1)
	if not await _preview(floor_block, d, "d2_ramp_down_preview_cut"):
		return false
	await _level(-1)

	# Both ramps carved, the ramp down with a pit at its foot (dug first, so the dwarf ends up
	# beside the ramp, not on it), then the ramp up, shot queued while the dwarf, at the ramp
	# down's top, is still far from it.
	await kit.park_mouse()
	if not await _order(KEY_1, o - d * 2 + Vector3i.DOWN, Vector3i.ZERO, "pit"):
		return false
	if not await _order(KEY_2, floor_block, d, "ramp down"):
		return false
	if not await _order(KEY_3, wall, d, "ramp up", "f%d_ramp_up_queued", s - 1):
		return false
	await kit.park_mouse()
	await _centre(wall)
	await _shot("a1_ramp_up_built_surface")
	await _level(s - 1)
	await _shot("a2_ramp_up_built_cut")
	await _level(-1)
	await _centre(floor_block)
	await _shot("b1_ramp_down_built_surface")
	await _level(s - 1)
	await _shot("b2_ramp_down_built_cut")
	await _level(-1)

	# e: a refused ramp down, in red, with its reason.
	if not await kit.pick_tool(KEY_2):
		return false
	await _centre(o)
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)  # wider, to find one
	await kit.seconds(0.4)
	var refused := kit.find_block(func(h): return not h.dig_error.is_empty() \
		and h.normal == Vector3i.UP and h.ramp == Vector3i.ZERO \
		and h.dig_error != "bedrock cannot be dug", func(h): return Vector3(h.block).distance_to(Vector3(o)))
	if refused.is_empty():
		return kit.fail("ramp shots: no refused ramp down in view")
	var block: Vector3i = refused.block
	main.rig.set_zoom(PLAY_ZOOM)
	await _centre(block)
	var pos: Vector2 = main.camera.unproject_position(Vector3(block) + Vector3(0.5, 1.0, 0.5))
	kit.hover(pos)
	await kit.seconds(0.4)
	kit.click(pos)
	await kit.seconds(0.8)  # past the click's flash: the hover's own look, the message still up
	var view := Rect2(Vector2.ZERO, kit.node.get_viewport().get_visible_rect().size)
	var box: Rect2 = main.message.get_global_rect()
	print("shots: ramps, refused on %s: %s (message box %s)" % [block, main.message.text, box])
	if not main.message.text.begins_with("Can't carve a ramp down: "):
		return kit.fail("ramp shots: the refusal shows no reason (%s)" % main.message.text)
	if not view.encloses(box) or main.message.get_line_count() > 2:
		return kit.fail("ramp shots: the message does not fit on screen (%s)" % box)
	if not main.highlight.visible \
			or (main._highlight_box.material as StandardMaterial3D).albedo_color != main.REFUSED_COLOR:
		return kit.fail("ramp shots: the refused block is not shown in red")
	await _shot("e_refused")

	kit.save_sheet("ramps", frames, -1, dir.path_join("sheet.png"))
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	if not await kit.pick_tool(KEY_1):
		return false
	return true


## A cell `origin` on the surface near the dwarf and a direction `dir` along which the ground is
## a flat floor with no prop from 2 cells behind it to 6 ahead (the pit, the ramp down, the trench
## and the ramp up with the floor at its top), nothing higher beside it: {origin, dir}, or empty.
func _flat_spot() -> Dictionary:
	var start: Vector3i = main.sim.dwarf_cell(0)
	var size: Vector3i = main.sim.world_size()
	var props := {}
	for obj in main.sim.objects():
		var p: Vector3 = obj.position
		props[Vector2i(floori(p.x), floori(p.z))] = true
	for r in 16:
		for dx in range(-r, r + 1):
			for dz in range(-r, r + 1):
				if maxi(absi(dx), absi(dz)) != r:
					continue
				var o := start + Vector3i(dx, 0, dz)
				for d in [Vector3i(1, 0, 0), Vector3i(0, 0, 1), Vector3i(-1, 0, 0), Vector3i(0, 0, -1)]:
					var flat := true
					for k in range(-2, 7):
						var c: Vector3i = o + d * k
						if c.x < 1 or c.z < 1 or c.x > size.x - 2 or c.z > size.z - 2 \
								or props.has(Vector2i(c.x, c.z)) \
								or main.sim.ground_height(c.x + 0.5, c.z + 0.5, start.y) != float(start.y) \
								or main.sim.surface_level(c.x + 0.5, c.z + 0.5) != start.y:
							flat = false
							break
					if flat:
						return {origin = o, dir = d}
	return {}


## Gives an order with the tool of `key` and waits until it is done. With `shot` (a name with a
## %d), first shoots it queued, slowed down, at the surface (1) and cut at `level` (2). False after
## failing.
func _order(key: Key, block: Vector3i, rise: Vector3i, what: String, shot := "", level := -1) -> bool:
	if not await kit.pick_tool(key):
		return false
	var error: String = main.sim.order(block, rise)
	if not error.is_empty():
		return kit.fail("ramp shots: %s at %s refused: %s" % [what, block, error])
	main._refresh_markers()
	if not shot.is_empty():
		Engine.time_scale = 0.05
		await kit.park_mouse()
		await _centre(block)
		await _shot(shot % 1)
		await _level(level)
		await _shot(shot % 2)
		await _level(-1)
		if not main.sim.designated_blocks().has(block):
			Engine.time_scale = 1.0
			return kit.fail("ramp shots: %s at %s done before its queued shots" % [what, block])
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("ramp shots: %s at %s not done after 90 s" % [what, block])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## The level cut on at `level`, or off for -1.
func _level(level: int) -> void:
	if level >= 0:
		main.sim.set_view_level(level)
		main._on_level_changed()
	if main.world.level_mode() != (level >= 0):
		kit.key(KEY_L)
	await kit.seconds(1.0)


func _centre(block: Vector3i) -> void:
	var y: float = main.rig.position.y if main.world.level_mode() else block.y + 1.0
	main.rig.position = Vector3(block.x + 0.5, y, block.z + 0.5)
	await kit.seconds(0.4)


## The current ramp tool's preview on `block`, rising towards `rise` (hovered on its top, or on
## the cut), shot as `name`. False after failing.
func _preview(block: Vector3i, rise: Vector3i, name: String) -> bool:
	await _centre(block)
	var top := minf(block.y + 1.0, main.world.cut_height())
	var pos: Vector2 = main.camera.unproject_position(Vector3(block) + Vector3(0.5, 0.0, 0.5) \
		+ Vector3(rise) * 0.25 + Vector3(0, top - block.y, 0))
	kit.hover(pos)
	await kit.seconds(0.3)
	if not await kit.turn_ramp_to(rise, name):
		return false
	await kit.seconds(0.3)
	if main.hover.get("block") != block or not main.highlight.visible \
			or not main.highlight.mesh is ArrayMesh:
		return kit.fail("ramp shots: no preview on %s for %s (hovered %s: %s)" % [block, name,
			main.hover.get("block"), main.hover.get("dig_error")])
	await _shot(name)
	return true


func _shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var image := kit.node.get_viewport().get_texture().get_image()
	frames.append(image)
	var path := dir.path_join(name + ".png")
	print("shots: saved %s (dwarf at %s) (%s)" % [path, main.sim.dwarf_cell(0), error_string(image.save_png(path))])
