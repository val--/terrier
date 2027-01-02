extends RefCounted
## Shared helpers for the scripted screenshot run (debug_shots.gd runs the scenarios in shots/):
## waiting, shots and failing, input simulation, orders given on the map, picking and framing,
## and bursts of frames saved as contact sheets.

## Bursts run at this time scale (llvmpipe draws a frame in about 0.1 s) and keep a frame every
## BURST_DT of game time.
const BURST_SLOW := 0.04
const BURST_DT := 1.0 / 60.0
## One sim tick, in game seconds (sim.rs TICKS_PER_SECOND).
const TICK := 0.1
## Game seconds `chat_with_sign` gives the map's first sign over a chat: it comes within 1.2 s of
## the map drawing the chat (lively.rs SIGN_FIRST), the margin a tick and a frame.
const SIGN_DUE := 1.5
## A chat `lasting_chat` finds goes on this many game seconds more at least: its first sign comes
## while it lasts.
const LASTS := 2.0
## How fast `until` has the game go.
const FAST := 4.0

## The dig effects of a dwarf (`settle_effects`).
const DigFeel := preload("res://dig_feel.gd")
## The player's game speed and pause (Space). The shots' time control below (`stop_time`, `step`,
## Engine.time_scale set by the scenarios) composes with it by game_speed.gd's rule: it sets
## Engine.time_scale under the player's speed 1 only, a step runs game time paused or not, and a
## scenario that pauses (pause.gd) gives the pause back before setting Engine.time_scale again.
const GameSpeed := preload("res://game_speed.gd")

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
	spawn_level = main.sim.dwarf_cell(0).y


## From now on, keeps the dwarf's last hit for `burst` and the bursts' impact time.
func track_impacts() -> void:
	if main.dwarf.has_meta("tracked"):  # by an earlier scenario
		return
	main.dwarf.set_meta("tracked", true)
	main.dwarf.impact.connect(func(e):
		last_hit = e
		if impact_clock < 0.0:
			impact_clock = burst_clock + node.get_process_delta_time())


func seconds(s: float) -> void:
	await node.get_tree().create_timer(s).timeout


## Waits `s` real seconds, whatever the game's speed (`seconds` counts game time: paused, it
## would wait for ever).
func real_seconds(s: float) -> void:
	await node.get_tree().create_timer(s, true, false, true).timeout


## The shots' clock (GameSpeed.follow_frames), for a wait or its limit: never the machine's own, or how
## many frames go by would depend on how fast it draws.
func msec() -> int:
	return GameSpeed.usec() / 1000


## The longest a turn of the camera may take, in ms of the frames' real time.
const TURN_LIMIT := 5000


## Presses a key that turns the camera (Q, E, or O for its angle) and waits until it has turned: a wait
## of so many seconds ends before the turn does when frames are long. Fails when it is still turning after
## TURN_LIMIT, as with the game's time stopped, and returns false.
func turn_key(code: Key) -> bool:
	var before: Tween = main.rig._turning
	key(code)
	for i in 10:  # the key is handled within a frame or two
		if main.rig._turning != before:
			break
		await node.get_tree().process_frame
	var start := msec()
	while main.rig._turning != null and main.rig._turning.is_running():
		if msec() - start > TURN_LIMIT:
			return fail("the camera still turns %d ms after %s (time scale %s)" % [TURN_LIMIT, OS.get_keycode_string(code), Engine.time_scale])
		await node.get_tree().process_frame
	return true


## Waits for `n` frames drawn.
func frames(n: int) -> void:
	for i in n:
		await RenderingServer.frame_post_draw


## Waits for `n` passes of the game's loop, whether a frame is drawn or not; time may be stopped.
func passes(n: int) -> void:
	for i in n:
		await node.get_tree().process_frame


## Waits, the game sped up, until `done`; false after `limit` real seconds.
func until(done: Callable, limit: float) -> bool:
	Engine.time_scale = FAST
	var start := msec()
	while not done.call():
		if msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## `until` no order is left.
func until_dug(limit: float) -> bool:
	return await until(func(): return main.sim.designated_blocks().is_empty(), limit)


## Space, as the player presses it, until the game is paused (`on`) or running: fails unless
## within a few frames, the pause mark shown while paused only and Engine.time_scale following.
func press_pause(on: bool) -> bool:
	key(KEY_SPACE)
	for i in 5:
		if GameSpeed.paused() == on:
			break
		await node.get_tree().process_frame
	await node.get_tree().process_frame  # the HUD laid out with it
	if GameSpeed.paused() != on or main.pause_mark.visible != on \
			or (Engine.time_scale == 0.0) != on:
		return fail("Space did not %s the game (paused %s, mark %s, time scale %s)" % [
			"pause" if on else "resume", GameSpeed.paused(), main.pause_mark.visible, Engine.time_scale])
	return true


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


## The crowns tree_crowns.gd thins (_thin_crowns: kept from frame to frame, looked up square by square)
## are those a fresh look finds: every standing tree against every dwarf in sight, item and order
## (_crown_hides), from the camera to each: the view has depth. With the 3D view drawn, the camera still. Fails
## and returns false when they differ.
func crowns_agree(where: String) -> bool:
	main.items._refresh_items()
	for i in 2:  # after a dig, those over what stands still wait for a second look
		main.crowns._thin_crowns()
	var points: Array[Vector3] = []
	for p: Vector3 in main.crowns._still_points():
		if not main.world.is_buried(p):
			points.append(p)
	for view in main.dwarves:
		if view.visible and not main.world.is_buried(view.position):
			points.append(view.position + Vector3.UP * (main.crowns.DWARF_LOOK as float))
	var want := {}
	for p in points:
		var toward: Vector3 = (main.camera.global_position - p).normalized()
		var ahead: Vector2 = main.crowns._crown_ahead(toward)
		var up_across: Vector3 = Vector3.UP - toward * toward.y
		var window := Rect2i(main.crowns._crown_columns(p, ahead) as Vector2i, Vector2i(9, 9))
		for cell: Vector3i in main.crowns._tree_props:
			var prop: Node3D = main.crowns._tree_props[cell]
			if window.has_point(Vector2i(cell.x, cell.z)) and main.crowns._crown_hides(prop, p, toward, up_across):
				want[prop] = true
	var got: Dictionary = main.crowns._thinned
	if want.size() != got.size() or not want.keys().all(func(k): return got.has(k)):
		return fail("%s: %d crowns thinned, a fresh look at every tree finds %d" % [where,
			got.size(), want.size()])
	print("crowns_agree %s: %d thinned, %d points, %d trees" % [where, got.size(), points.size(),
		main.crowns._tree_props.size()])
	return true


## The orders' markers (order_markers.gd _refresh_markers, _fit_some), kept as blocks are dug, are what they would be made all anew.
func marks_agree(where: String) -> bool:
	main.markers._refresh_markers()
	await frames(4 + main.markers._markers.size() / main.markers.FIT_AT_ONCE)
	main.markers._refresh_markers()
	var told := func() -> Dictionary:
		var all := {}
		for block: Vector3i in main.markers._markers:
			var marker: MeshInstance3D = main.markers._markers[block]
			# A wedge's mesh is made for it: only whether there is one is told.
			var shared: bool = not marker.has_meta("carve") and not marker.has_meta("wind")
			all[block] = [marker.mesh if shared else marker.mesh != null, marker.visible, marker.transform if marker.visible else null, main.markers._boxes.drawn(marker), marker.has_node("Ghost")]
		return all
	var kept: Dictionary = told.call()
	for marker: Node in main.markers._markers.values():
		marker.queue_free()
	main.markers._markers = {}
	main.markers._refresh_markers()
	var anew: Dictionary = told.call()
	if kept.size() != anew.size() or anew.size() != main.sim.order_marks().size():
		return fail("%s: %d markers kept, %d made anew, %d orders" % [where, kept.size(), anew.size(), main.sim.order_marks().size()])
	for block: Vector3i in anew:
		if not kept.has(block) or kept[block] != anew[block]:
			return fail("%s: the marker of %s is %s, made anew %s" % [where, block, kept.get(block), anew[block]])
	print("marks_agree %s: %d" % [where, kept.size()])
	return true


func click(pos: Vector2) -> void:
	press(pos, true)
	press(pos, false)


## Presses (`down`) or releases the left button at `pos`, as the mouse does.
func press(pos: Vector2, down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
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


## Presses the key of tool `id` (tool.rs `Tool::id`; its key is its place on the bar, main.gd
## tool_index) and checks that the tool and the tool bar follow, in the view shown. Over the whole
## world in 3D the key cuts it at the level (main.gd pick_tool): checked, then the whole world is
## put back, its camera where it was, for the scenario to go on there.
func pick_tool(id: String) -> bool:
	var index: int = main.tool_index(id)
	if index < 0:
		return fail("no tool '%s'" % id)
	var in_2d: bool = main.view_2d
	var whole: bool = not main._tools_on()
	var rig_at: Vector3 = main.rig.position
	key(main.tool_key(main._tools[index]))
	for i in 10:  # the key is handled within a frame or two
		if main.sim.tool() == index and main._tools_on():
			break
		await node.get_tree().process_frame
	if main.sim.tool() != index:
		return fail("key %s did not pick %s (tool %d)" % [main._tools[index].key, id, main.sim.tool()])
	if main.view_2d != in_2d or not main._tools_on():
		return fail("key %s changed the view, or left the whole world uncut" % [main._tools[index].key])
	if not main.tools.is_lit(index):
		return fail("the tool bar does not light %s (key %s)" % [id, main._tools[index].key])
	if whole:
		main.set_level_cut(false)
		main.rig._glide_y = NAN
		main.rig.position = rig_at
	return true


## How many items the 3D view draws in `shapes` (ground_items.gd _pebbles, _logs, _rations).
func drawn_items(shapes: Array) -> int:
	var drawn := 0
	for shape in shapes:
		drawn += shape.multimesh.instance_count
	return drawn


## The display's pointer put at `pos`, and time for the display to tell of it: its own mouse move then comes with the
## next frame, not one or more later (a tip under the pointer waits from the last move).
func warp(pos: Vector2) -> void:
	Input.warp_mouse(pos)
	DisplayServer.mouse_get_position()  # asks the display, so the move is done
	OS.delay_msec(20)


## Puts the cursor at `pos`, as a mouse move does.
func hover(pos: Vector2) -> void:
	warp(pos)
	var ev := InputEventMouseMotion.new()
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)


## Moves the cursor over the help text, which takes the hover, so no block is highlighted.
## The warp alone sends no motion event here, so the GUI would not see the cursor arrive.
func park_mouse() -> void:
	put_aside()
	await seconds(0.6)


## `park_mouse` without its wait, for when game time stands still.
func put_aside() -> void:
	hover(Vector2(24, 20))


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)


## Where cell `c` (x, z) of the map is on screen: its centre.
func cell_on_map(c: Vector2i) -> Vector2:
	var local: Vector2 = (Vector2(c) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


## What the full-screen 3D view shows at a screen point (TerrierView.pick: `{hit, block, normal,
## kind, ramp, order_rise, dig_error, waits}`), for framing and measuring: the game points with TerrierView.pick_level (main.gd
## pick_at).
func pick_3d(pos: Vector2) -> Dictionary:
	return main.world.pick(main.camera.project_ray_origin(pos), main.camera.project_ray_normal(pos))


## Where cell (x, z) of `block` is on screen: its centre on the map alone; in the 3D view cut at the level,
## its floor's centre there, or a wall's cut top's.
func cell_on_screen(block: Vector3i) -> Vector2:
	var local: Vector2 = (Vector2(block.x, block.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	if main.view_2d:
		return main.slice.get_global_transform_with_canvas() * local
	var wall: bool = main.slice.pick(local).get("depth", 1) == 0
	return main.camera.unproject_position(Vector3(block.x + 0.5,
		main.world.cut_height() if wall else float(main.sim.view_level()), block.z + 0.5))


## Gives the current tool's order on `block` on the map alone: the map shown, the block's level (a solid block shows there as itself), the cursor on its cell
## (the stairs tool turned by R until its ramp rises towards `rise`), a click; then back to the 3D
## view with its camera and level as they were. Returns what the HUD said of it: the bottom
## message (a refusal), else the journal's newest line (an order given, main.gd `_tell`); "" after
## failing.
func order_on_map(block: Vector3i, rise := Vector3i.ZERO, down := false) -> String:
	var rig_at: Vector3 = main.rig.position
	var level: int = main.sim.view_level()
	main.set_view_2d(not main.view_2d)
	await node.get_tree().process_frame
	main.sim.set_view_level(block.y + int(down or main.sim.tool() == main.tool_index("dig_down")))  # a floor from the level over it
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
	await frames(4)
	if main.room_layout._room.has("levels"):  # the stairs tool's, placed, the game paused: one level, ordered
		key(KEY_ENTER)
		await frames(4)
	await seconds(0.2)
	var said: String = main.message.text if not main.message.text.is_empty() else main.journal.last()
	print("shots: ordered %s on the map: %s" % [block, said])
	main.set_view_2d(not main.view_2d)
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


## One game step of `h` seconds, run as a frame with that delta runs it: the sim and the views
## following it (main.gd), then their clips (dwarf_view.gd). Only with Engine.time_scale at 0,
## so frames add no game time of their own. The map's lively look, the dig effects (dig_feel.gd)
## and tweens (a tree's fall) move only with the frames' time: a step leaves them as they were.
func step(h: float) -> void:
	main._process(h)
	for view in main.dwarves:
		view._process(h)


## Stops game time (Engine.time_scale 0) for running the game by hand (`step`): after a frame, as
## the frame under way may have counted its time at the old scale (a script resumed by
## `process_frame` runs before main.gd's _process).
func stop_time() -> void:
	Engine.time_scale = 0.0
	await node.get_tree().process_frame


## Runs the game by hand in steps of `h` game seconds (`step`; game time stopped, and left so)
## until `done` is true, so no frame, however long, runs past the state a shot waits for; false
## when it is still false after `limit` game seconds.
func step_until(done: Callable, limit: float, h := TICK) -> bool:
	await stop_time()
	var t := 0.0
	while not done.call():
		if t > limit:
			return false
		step(h)
		t += h
	return true


## The dig effects (dig_feel.gd) run on to their end, by their own time only (`step` leaves them
## as they were): no flash of a block dug while the game ran by hand stays lit in a shot.
func settle_effects() -> void:
	for view in main.get_children():
		if view is DigFeel:
			view._process(5.0)


## Runs the game by hand for `s` game seconds, in steps of `h` (game time stopped, and left so).
func step_for(s: float, h := TICK) -> void:
	await stop_time()
	for i in roundi(s / h):
		step(h)


## Runs the game by hand, a tick at a time (`step`, game time stopped), until a chat is on for
## which `accept` (the two dwarves' indices, the lower first) is true and that goes on LASTS more at
## least (looked ahead, TerrierSim.dwarf_chat_ticks_left); returns the two, or [] after `limit`
## game seconds. The same chat is found whatever the frame rate.
func lasting_chat(accept: Callable, limit: float) -> Array:
	await stop_time()
	var lasts := roundi(LASTS / TICK)
	var first: int = main.sim.tick_count()
	while (main.sim.tick_count() - first) * TICK <= limit:
		for i in main.sim.dwarf_count():
			var j: int = main.sim.dwarf_chat_partner(i)
			if j > i and accept.call(i, j) and main.sim.dwarf_chat_ticks_left(i, lasts) >= lasts:
				return [i, j]
		step(TICK)
	return []


## The first chat found by `lasting_chat` (`accept`, `limit`), with its first chat sign up. The map's
## effects are dropped first, so no sign of an earlier chat is up and no dwarf's next sign is due
## later than a new chat's first (switching to the plain look drops them, lively.rs `clear`); then
## the game runs at normal speed again, `framed` (the two) is awaited (to put the camera on them),
## and the sign must be up within SIGN_DUE, counted in sim ticks: the chat lasts longer (LASTS).
## Returns the two, at normal speed; [] after failing as `who`.
func chat_with_sign(who: String, accept: Callable, framed: Callable, limit: float) -> Array:
	var pair: Array = await lasting_chat(accept, limit)
	if pair.is_empty():
		Engine.time_scale = 1.0
		fail("%s: no chat in %.0f game seconds" % [who, limit])
		return []
	print("shots: %s, dwarves %d and %d chat at tick %d" % [who, pair[0], pair[1], main.sim.tick_count()])
	main.slice.lively = false
	await node.get_tree().process_frame
	await RenderingServer.frame_post_draw
	main.slice.lively = true
	var start: int = main.sim.tick_count()
	Engine.time_scale = 1.0
	await framed.call(pair)
	while true:
		var over: PackedInt32Array = main.slice.effect_counts().signs_over
		if pair[0] in over or pair[1] in over:
			return pair
		if (main.sim.tick_count() - start) * TICK > SIGN_DUE:
			fail("%s: no sign over the chat of %d and %d" % [who, pair[0], pair[1]])
			return []
		await node.get_tree().process_frame
	return []


## Waits (at normal speed) until no dig order is left.
func wait_orders_done() -> bool:
	Engine.time_scale = 1.0
	var start := msec()
	while not main.sim.designated_blocks().is_empty():
		if msec() - start > 90000:
			return fail("ramp shots: dig not completed after 90 s")
		await node.get_tree().process_frame
	return true


## Waits until the dwarf's next hit on `block` is hit number `hit` and at most `lead` game seconds
## away, then keeps `count` frames `dt` game seconds apart. Saves crops of `crop` (or `width` px
## wide, 4:3, around the struck face) and a contact sheet; prints each frame's time from the first
## frame showing the impact. False after failing.
func burst(name: String, block: Vector3i, hit: int, lead: float, count: int, width: int,
		dt := BURST_DT, crop := Rect2i()) -> bool:
	var start := msec()
	while true:
		var landed: int = last_hit.hit if last_hit.get("target") == block else 0
		var left: float = main.sim.dwarf_next_hit_in(0)
		if landed == hit - 1 and left >= 0.0 and left <= lead:
			break
		if landed >= hit or msec() - start > 120000:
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


## With the stairs tool on a hovered block: presses R until the ramp rises towards `rise`, at most a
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
