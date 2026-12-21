extends RefCounted
## Shared helpers for the scripted screenshot run (debug_shots.gd runs the scenarios in shots/):
## waiting, shots and failing, input simulation, orders given on the map, picking and framing,
## and bursts of frames saved as contact sheets.

## Bursts run at this time scale (llvmpipe draws a frame in about 0.1 s) and keep a frame every
## BURST_DT of game time.
const BURST_SLOW := 0.04
const BURST_DT := 1.0 / 60.0

## The node running the shots (for the tree, the viewport and frame times), main.gd, and the
## output folder.
var node: Node
var main: Node3D
var out_dir := ""
## The ground level around the dwarf's spawn.
var spawn_level := 0
## Set by carve.gd for levels.gd: the dwarf's cell at the top of the staircase it carved, and the
## way the staircase and the tunnel at its foot go (a unit step along x or z).
var stairs_top := Vector3i.ZERO
var stairs_dir := Vector3i.ZERO
## Where unknown.gd saves the hidden underground review shots (`--unknown-shots=<dir>`); empty: none.
var unknown_dir := ""
## Feel bursts: the last dig_hit event, game seconds since the burst began, and when the first
## impact during it was shown (-1 before). Tracked from `track_impacts` on.
var last_hit := {}
var burst_clock := 0.0
var impact_clock := -1.0


func _init(runner: Node, main_node: Node3D, dir: String) -> void:
	node = runner
	main = main_node
	out_dir = dir


## From now on, keeps the dwarf's last hit for `burst` and the bursts' impact time.
func track_impacts() -> void:
	main.dwarf.impact.connect(func(e):
		last_hit = e
		if impact_clock < 0.0:
			impact_clock = burst_clock + node.get_process_delta_time())


func seconds(s: float) -> void:
	await node.get_tree().create_timer(s).timeout


func shot(name: String) -> void:
	await RenderingServer.frame_post_draw
	var path := out_dir.path_join(name + ".png")
	var err := node.get_viewport().get_texture().get_image().save_png(path)
	print("shots: saved %s (%s)" % [path, error_string(err)])


## Quits with code 1; returns false so callers can `return kit.fail(...)`.
func fail(reason: String) -> bool:
	printerr("shots: FAILED: ", reason)
	node.get_tree().quit(1)
	return false


## The crowns main.gd thins (_thin_crowns: kept from frame to frame, looked up square by square)
## are those a fresh look finds: every standing tree against every dwarf in sight, item and order
## (_crown_hides), from the view's direction now. With the 3D view drawn, the camera still. Fails
## and returns false when they differ.
func crowns_agree(where: String) -> bool:
	main._refresh_items()
	main._thin_crowns()
	var toward: Vector3 = main.camera.global_basis.z
	var ahead: Vector2 = Vector2(toward.x, toward.z).normalized() * main.CROWN_AHEAD
	var up_across: Vector3 = Vector3.UP - toward * toward.y
	var points: Array[Vector3] = []
	for kind in ["stone", "log", "ration"]:
		for p in main.sim.item_pebbles(kind):
			points.append(p + Vector3.UP * 0.1)
	for marker in main._markers.values():
		points.append(Vector3(marker.get_meta("block")) + Vector3.ONE * 0.5)
	for view in main.dwarves:
		if view.visible:
			points.append(view.position + Vector3.UP * (main.DWARF_LOOK as float))
	var want := {}
	for cell: Vector3i in main._tree_props:
		var prop: Node3D = main._tree_props[cell]
		for p in points:
			var window := Rect2i(main._crown_columns(p, ahead) as Vector2i, Vector2i(9, 9))
			if window.has_point(Vector2i(cell.x, cell.z)) and main._crown_hides(prop, p, toward, up_across):
				want[prop] = true
				break
	var got: Dictionary = main._thinned
	if want.size() != got.size() or not want.keys().all(func(k): return got.has(k)):
		return fail("%s: %d crowns thinned, a fresh look at every tree finds %d" % [where,
			got.size(), want.size()])
	print("crowns_agree %s: %d thinned, %d points, %d trees" % [where, got.size(), points.size(),
		main._tree_props.size()])
	return true


func click(pos: Vector2) -> void:
	for pressed in [true, false]:
		var ev := InputEventMouseButton.new()
		ev.button_index = MOUSE_BUTTON_LEFT
		ev.pressed = pressed
		ev.position = pos
		ev.global_position = pos
		Input.parse_input_event(ev)


func key(code: Key) -> void:
	for pressed in [true, false]:
		var ev := InputEventKey.new()
		ev.keycode = code
		ev.physical_keycode = code
		ev.pressed = pressed
		Input.parse_input_event(ev)


## Holds a key: `label` is the layout's keycode, `physical` its position (US QWERTY name).
func hold_key(label: Key, physical: Key) -> void:
	for pressed in [true, false]:
		var ev := InputEventKey.new()
		ev.keycode = label
		ev.physical_keycode = physical
		ev.pressed = pressed
		Input.parse_input_event(ev)
		await seconds(0.25)


## Presses a tool's key (1 to 6) and checks that the tool and the tool bar follow.
func pick_tool(code: Key) -> bool:
	key(code)
	var index := code - KEY_1
	var start := Time.get_ticks_msec()
	while main.sim.tool() != index:
		if Time.get_ticks_msec() - start > 3000:
			return fail("key %d did not pick tool %d (tool %d)" % [index + 1, index, main.sim.tool()])
		await node.get_tree().process_frame
	var lit: StyleBoxFlat = main.tools.get_child(index).get_theme_stylebox("panel")
	if lit.bg_color.a < 0.8:
		return fail("the tool bar does not light tool %d" % [index + 1])
	return true


## Puts the cursor at `pos`, as a mouse move does.
func hover(pos: Vector2) -> void:
	Input.warp_mouse(pos)
	var ev := InputEventMouseMotion.new()
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)


## Moves the cursor over the help text, which takes the hover, so no block is highlighted.
## The warp alone sends no motion event here, so the GUI would not see the cursor arrive.
func park_mouse() -> void:
	var at := Vector2(24, 20)
	Input.warp_mouse(at)
	var ev := InputEventMouseMotion.new()
	ev.position = at
	ev.global_position = at
	Input.parse_input_event(ev)
	await seconds(0.6)


## What the full-screen 3D view shows at a screen point (TerrierView.pick: `{hit, block, normal,
## kind, ramp, order_rise, dig_error}`), for framing and measuring: the game hovers and orders on
## the map only.
func pick_3d(pos: Vector2) -> Dictionary:
	return main.world.pick(main.camera.project_ray_origin(pos), main.camera.project_ray_normal(pos))


## Where cell (x, z) of `block` is on the map's screen: its centre.
func cell_on_screen(block: Vector3i) -> Vector2:
	var local: Vector2 = (Vector2(block.x, block.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


## Gives the current tool's order on `block` as the player does, the 3D view taking none: Tab to
## the map, the block's level (a solid block shows there as itself), the cursor on its cell
## (a ramp tool turned by R until its ramp rises towards `rise`), a click; then Tab back to the 3D
## view with its camera and level as they were. Returns the HUD message, "" after failing.
func order_on_map(block: Vector3i, rise := Vector3i.ZERO) -> String:
	var rig_at: Vector3 = main.rig.position
	var level: int = main.sim.view_level()
	key(KEY_TAB)
	await node.get_tree().process_frame
	main.sim.set_view_level(block.y)
	main._on_level_changed()
	main.map_camera.position = (Vector2(block.x, block.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	await seconds(0.2)
	var at := cell_on_screen(block)
	hover(at)
	await seconds(0.2)
	if main.hover.get("block") != block:
		fail("order on the map: the cell of %s shows %s" % [block, main.hover.get("block")])
		return ""
	if rise != Vector3i.ZERO and not await turn_ramp_to(rise, "order on the map"):
		return ""
	click(at)
	await seconds(0.2)
	var said: String = main.message.text
	print("shots: ordered %s on the map: %s" % [block, said])
	key(KEY_TAB)
	await node.get_tree().process_frame
	main.rig.position = rig_at
	main.sim.set_view_level(level)
	main._on_level_changed()
	return said


## Among blocks picked on a screen grid of the 3D view and passing `accept`, the one with the
## lowest `cost`; the result carries its "screen" point. Empty if none.
func find_block(accept: Callable, cost: Callable) -> Dictionary:
	var size := node.get_viewport().get_visible_rect().size
	var best := {}
	var best_cost := INF
	for y in range(40, int(size.y) - 40, 12):
		for x in range(40, int(size.x) - 40, 12):
			var hit: Dictionary = pick_3d(Vector2(x, y))
			if not hit.hit or not accept.call(hit):
				continue
			hit.screen = Vector2(x, y)
			var c: float = cost.call(hit)
			if c < best_cost:
				best_cost = c
				best = hit
	return best


## No block between the camera and `point` (on screen).
func in_sight(point: Vector3) -> bool:
	var hit: Dictionary = pick_3d(main.camera.unproject_position(point))
	if not hit.hit:
		return true
	var block_at := Vector3(hit.block) + Vector3.ONE * 0.5
	var cam: Vector3 = main.camera.global_position
	var forward: Vector3 = -main.camera.global_basis.z
	return forward.dot(block_at - cam) > forward.dot(point - cam) - 0.5


## Waits (at normal speed) until no dig order is left.
func wait_orders_done() -> bool:
	Engine.time_scale = 1.0
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			return fail("ramp shots: dig not completed after 90 s")
		await node.get_tree().process_frame
	return true


## Waits until the dwarf's next hit on `block` is hit number `hit` and at most `lead` game seconds
## away, then keeps `count` frames `dt` game seconds apart. Saves crops of `crop` (or `width` px
## wide, 4:3, around the struck face) and a contact sheet; prints each frame's time from the first
## frame showing the impact. False after failing.
func burst(name: String, block: Vector3i, hit: int, lead: float, count: int, width: int,
		dt := BURST_DT, crop := Rect2i()) -> bool:
	var start := Time.get_ticks_msec()
	while true:
		var landed: int = last_hit.hit if last_hit.get("target") == block else 0
		var left: float = main.sim.dwarf_next_hit_in(0)
		if landed == hit - 1 and left >= 0.0 and left <= lead:
			break
		if landed >= hit or Time.get_ticks_msec() - start > 120000:
			return fail("feel shots: missed hit %d on %s for %s (at hit %d)" % [hit, block, name, landed])
		await node.get_tree().process_frame
	if crop.size == Vector2i.ZERO:
		var face_at: Vector3 = Vector3(block) + Vector3.ONE * 0.5 + Vector3(last_hit.face) * 0.5
		var c := Vector2i(main.camera.unproject_position(face_at))
		var h := width * 3 / 4
		crop = Rect2i(c - Vector2i(width / 2, h / 2), Vector2i(width, h))
	crop = crop.intersection(Rect2i(Vector2i.ZERO, Vector2i(node.get_viewport().get_visible_rect().size)))
	burst_clock = 0.0
	impact_clock = -1.0
	var frames: Array[Image] = []
	var times: Array[float] = []
	var states := []  # dwarf height scale, camera shake offset in px of a 720 px view
	var next := 0.0
	while frames.size() < count:
		await RenderingServer.frame_post_draw
		burst_clock += node.get_process_delta_time()
		if burst_clock + 1e-6 < next:
			continue
		frames.append(node.get_viewport().get_texture().get_image().get_region(crop))
		times.append(burst_clock)
		var px: float = Vector2(main.camera.h_offset, main.camera.v_offset).length() * 720.0 / main.camera.size
		states.append("y%.3f s%.1f" % [main.dwarf.body.scale.y, px])
		next += dt
	if impact_clock < 0.0:
		return fail("feel shots: no impact during %s" % name)
	var first_impact := -1
	var labels := []
	for i in frames.size():
		frames[i].save_png(out_dir.path_join("feel/%s_%02d.png" % [name, i]))
		if first_impact < 0 and times[i] >= impact_clock - 1e-6:
			first_impact = i
		labels.append("%d:%+.0fms %s" % [i, (times[i] - impact_clock) * 1000.0, states[i]])
	save_sheet(name, frames, first_impact)
	print("shots: %s, %d frames (index: time from the first impact frame, dwarf height scale, shake px) %s" % [
		name, frames.size(), ", ".join(labels)])
	return true


## With a ramp tool on a hovered block: presses R until the ramp rises towards `rise`, at most a
## full turn. False after failing.
func turn_ramp_to(rise: Vector3i, what: String) -> bool:
	for i in 4:
		if main.hover.get("order_rise") == rise:
			return true
		key(KEY_R)
		await seconds(0.2)
	if main.hover.get("order_rise") == rise:
		return true
	return fail("%s: R does not turn the ramp to rise %s (it rises %s: %s)" % [what, rise,
		main.hover.get("order_rise"), main.hover.get("dig_error")])


## Dwarf `who` caught carrying, time stopped: his crop from the four camera turns at the default
## zoom (top row) and close up (`<name>_turns_sheet.png`), then, close up, his walk clip put at 8
## points over one cycle with time still stopped (`<name>_walk_sheet.png`): the sim does not
## move, so he holds what he carries in every frame (with time running he reaches the stockpile
## and drops it within the cycle). Leaves time stopped, the camera turned and zoomed as it found it.
func carry_sheets(name: String, who: int) -> void:
	var rig: Node3D = main.rig
	var yaw: float = rig._yaw
	var size: float = rig.camera.size
	var frames: Array[Image] = []
	for zoom in [rig.ZOOM_DEFAULT, 3.0]:
		for turn in 4:
			rig._set_yaw(yaw + 90.0 * turn)
			rig.camera.size = zoom
			rig.position = main.sim.dwarf_position(who) + Vector3.UP * 0.6
			for i in 5:
				await RenderingServer.frame_post_draw
			frames.append(_crop_dwarf(who, 1.6))
	save_sheet(name + "_turns", frames, -1, "", 4)
	rig._set_yaw(yaw)
	var player: AnimationPlayer = main.dwarves[who]._player
	var clip: String = player.current_animation
	var cycle: float = player.get_animation(clip).length
	frames.clear()
	for k in 8:
		player.seek(cycle * k / 8.0, true)
		for i in 2:
			await RenderingServer.frame_post_draw
		frames.append(_crop_dwarf(who, 1.6))
	print("shots: %s walk sheet: 8 points of one %s cycle, carrying %s" % [name, clip, main.sim.dwarf_carrying(who)])
	save_sheet(name + "_walk", frames, -1, "", 4)
	rig.camera.size = size


## A 4:3 crop `metres` wide around dwarf `who`'s middle.
func _crop_dwarf(who: int, metres: float) -> Image:
	var view := Vector2i(node.get_viewport().get_visible_rect().size)
	var w := int(metres * view.y / main.camera.size)
	var c := Vector2i(main.camera.unproject_position(main.dwarves[who].global_position + Vector3.UP * 0.6))
	var crop := Rect2i(c - Vector2i(w / 2, w * 3 / 8), Vector2i(w, w * 3 / 4)).intersection(Rect2i(Vector2i.ZERO, view))
	return node.get_viewport().get_texture().get_image().get_region(crop)


## Frames left to right, top to bottom, 4 px apart, small crops enlarged (nearest) to at least
## 480 px wide; frame `mark` framed in orange. Saved as `<name>_sheet.png` in the output folder,
## or at `path`; `cols` frames a row (0: as many as fit 1800 px, 3 to 9).
func save_sheet(name: String, frames: Array[Image], mark: int, path := "", cols := 0) -> void:
	var zoom := maxi(1, ceili(480.0 / frames[0].get_width()))
	var w := frames[0].get_width() * zoom
	var h := frames[0].get_height() * zoom
	if cols <= 0:
		cols = clampi(int(1800.0 / w), 3, 9)
	var rows := ceili(frames.size() / float(cols))
	var gap := 4
	var sheet := Image.create_empty(cols * (w + gap) + gap, rows * (h + gap) + gap, false, frames[0].get_format())
	sheet.fill(Color(0.1, 0.1, 0.12))
	for i in frames.size():
		var at := Vector2i(gap + (i % cols) * (w + gap), gap + (i / cols) * (h + gap))
		if i == mark:
			sheet.fill_rect(Rect2i(at - Vector2i(gap, gap), Vector2i(w + 2 * gap, h + 2 * gap)), Color(1, 0.55, 0.1))
		var tile := frames[i].duplicate() as Image
		tile.resize(w, h, Image.INTERPOLATE_NEAREST)
		sheet.blit_rect(tile, Rect2i(Vector2i.ZERO, Vector2i(w, h)), at)
	if path.is_empty():
		path = out_dir.path_join(name + "_sheet.png")
	print("shots: saved %s (%s)" % [path, error_string(sheet.save_png(path))])
