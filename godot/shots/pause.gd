extends RefCounted
## Shots 71a to 71i, the pause (Space, game_speed.gd); `--pause-only` runs it alone (in no other
## run), on the seed-42 world in the map-first layout's split, lively map, as a game opens. The
## game starts running (fails unless). Each shot fails when two parts of the HUD overlap, the
## pause label included (map_first.gd `_shot`).
## - Frozen: with free time on, a dwarf digging the mountain's west face and another walking,
##   mid-step; Space. Over FROZEN_FRAMES frames drawn: fails unless the sim's tick, every dwarf's
##   position (sim and view, to 1e-6 m), turn and clip with its playback position (to 1e-6 s)
##   are unchanged, and the whole frame is the same to the pixel (the bottom message masked: its
##   fade is the player's) (71a). Panning (D held), the 3D view turning (E over it) and a hover
##   readout work meanwhile (fails unless the map moved, the turn ended and the level line names
##   the hovered block), all with no tick.
## - Resumed: Space. Fails unless the first frame's game time is no longer than the longest of
##   RUN_FRAMES frames before the pause (times STEP_TOLERANCE), it runs no more ticks than a frame
##   that long can (no paused time made up), and the walker's step and clip go no further than in
##   those frames (times STEP_TOLERANCE); then the tick goes on, and the digger's hits go on one
##   by one (no hit skipped).
## - Orders while paused: a dig area dragged, a ladder placed, set two levels down and ordered, a
##   dig and a cancel: fails unless each shows at once with no tick (the map's orange cells, the
##   ladder's signs on each level, the 3D markers and the ladder's ghosts, the journal's lines,
##   the ladder's readout), the ladder tool's kept answer is the sim's fresh one after an order
##   (main.gd `_check_ladder`), and the cancelled cell shows no order (71b); resumed, fails unless
##   a dwarf digs one of the orders left within ORDER_LIMIT game seconds.
## - The same state: two new games run by hand to tick AT, the same orders given at that tick, one
##   paused for them and resumed, one with game time only stopped by the shots; fails unless both
##   have the same save text (TerrierSim.save_text) at tick AT + AFTER, and it differs from a third
##   game given no order.
## - A tree falling (71c) and two dwarves chatting with the map's sign up (71d), paused: fails
##   unless the fall's tilt, the chat (partner, ticks left, sign) and the frame are unchanged over
##   FROZEN_FRAMES frames; resumed, unless the tree goes on falling and is gone, and the chat goes
##   on with its sign.
## - A camera shake under way when Space pauses, in the split: fails unless it settles to no
##   offset (both cameras) within SHAKE_SETTLE real seconds and the frame is then the unshaken one
##   (71j).
## - The marks in the four views, paused: the "Paused" label at the window's top centre under the
##   help, at the same place in each, and the gold edges on the map's part and on the 3D view
##   shown, in the split (71e), the map alone (71f), the small inset (71g) and the full-screen 3D
##   view (71h), the last three with a toast showing (V's, still fading after Tab), 16 px or more
##   from the label and clear of the tool bar by main.gd MESSAGE_ROOM; running, none of them
##   (71i, the split).

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")
const GameSpeed := preload("res://game_speed.gd")
const LEVEL := MapFirst.LEVEL
const CENTRE := MapFirst.CENTRE
const ZOOM := 3.0
## The mountain's west face on LEVEL and the rock behind it: the digger's blocks, those the sim
## takes of these columns (enough work to find him digging while another walks).
const FACE := Rect2i(22, 18, 3, 9)
## A dig area dragged on the meadow while paused: AREA_SIZE cells, the first such rectangle near
## AREA_NEAR whose every floor block the sim takes (`_find_area`); its first cell is cancelled.
const AREA_SIZE := Vector2i(3, 2)
const AREA_NEAR := Vector2i(15, 24)
## The ladder's depth, in levels.
const DEPTH := 2
const FROZEN_FRAMES := 12
const RUN_FRAMES := 10
## The first frame after the pause against the frames before it: at most this many times longer.
const STEP_TOLERANCE := 1.25
## Game seconds a dwarf has to start on an order given while paused.
const ORDER_LIMIT := 120.0
## The same-state runs: orders given at tick AT, compared AFTER ticks later.
const AT := 40
const AFTER := 600
## Dwarves in the tree's game and in the chat's.
const CROWD := 12
## The shots' slow motion while waiting for the tree's fall (FELL_TIME, 0.6 game seconds).
const SLOW := 0.3
## The tree is paused once it has tilted this share of the way down at least.
const TILT := 0.3
## Chat ticks looked ahead (TerrierSim.dwarf_chat_ticks_left).
const CHAT_AHEAD := 600
## Real seconds a shake has to settle once paused: its longest (dig_feel.gd SHAKE_BREAK_TIME,
## 0.3) and a margin.
const SHAKE_SETTLE := 0.6

var kit: ShotKit
var main: Node3D
var map_first: MapFirst
## Every dwarf's hits, [dwarf, target, hit] in order (`_track_hits`).
var _hits := []
## The frames at normal speed before the first pause (`_sample`), and the dwarf digging and the one
## walking then.
var _normal := []
var _pair := [-1, -1]
## The dig area's corner cells (x, z), the first cancelled (`_find_area`).
var _area := []


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("pause shots: made for seed 42, not %d" % main.sim.seed)
	if GameSpeed.paused() or Engine.time_scale != 1.0 or main.pause_mark.visible:
		return kit.fail("pause shots: the game does not start running (paused %s, time scale %s)" % [
			GameSpeed.paused(), Engine.time_scale])
	_new_game(4, true)
	main.map_first = true
	main.legend_on = false
	main.set_view_2d(true)
	main.set_inset(main.INSET_SPLIT)
	main.slice.lively = true
	_look(CENTRE)
	await kit.stop_time()  # from the game's start, game time run by hand until _frozen runs it
	await _park()
	if not await kit.pick_tool("dig"):
		return false
	_area = _find_area()
	if _area.is_empty():
		return kit.fail("pause shots: no %s area near %s whose floor the sim takes whole" % [AREA_SIZE, AREA_NEAR])
	var ok: bool = await _frozen() and await _resumed() and await _orders() and await _same_state() \
		and await _tree() and await _chat() and await _views()
	if GameSpeed.paused():
		GameSpeed.toggle_pause()
	Engine.time_scale = 1.0
	return ok


## A new game of `dwarves` on the seed-42 world, free time `free`, the map on LEVEL.
func _new_game(dwarves: int, free: bool) -> void:
	main.sim.set_dwarf_count(dwarves)
	main.sim.set_free_time(free)
	main.add_dwarf_views()
	main._refresh_markers()
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()


## The map on cell coordinates `at` at ZOOM, the 3D view put on it at once (it glides there by
## itself, on the player's time, paused or not: a still frame needs it there).
func _look(at: Vector2) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(ZOOM)
	main.rig.position.x = at.x
	main.rig.position.z = at.y


## What game time moves: the tick, and per dwarf his place in the sim and in 3D, his turn, his
## activity, his move's progress and his clip with its playback position.
func _state() -> Dictionary:
	var dwarves := []
	for view in main.dwarves:
		var player: AnimationPlayer = view._player
		var clip: String = player.current_animation if player != null else ""
		dwarves.append({"sim": main.sim.dwarf_position(view.index), "view": view.position,
			"turn": view.rotation.y, "activity": view._activity, "clip": clip,
			"at": player.current_animation_position if not clip.is_empty() else 0.0,
			"move": main.sim.dwarf_move(view.index).get("progress", -1.0)})
	return {"tick": main.sim.tick_count(), "dwarves": dwarves}


## How `b` differs from `a` (`_state`): "" when the same.
func _moved(a: Dictionary, b: Dictionary) -> String:
	if a.tick != b.tick:
		return "the tick went from %d to %d" % [a.tick, b.tick]
	for i in a.dwarves.size():
		var p: Dictionary = a.dwarves[i]
		var q: Dictionary = b.dwarves[i]
		if p.sim.distance_to(q.sim) > 1e-6 or p.view.distance_to(q.view) > 1e-6:
			return "dwarf %d moved from %s to %s" % [i, p.view, q.view]
		if absf(p.turn - q.turn) > 1e-6 or p.activity != q.activity or p.move != q.move:
			return "dwarf %d turned or changed move (%s %s, %s %s)" % [i, p.activity, p.move, q.activity, q.move]
		if p.clip != q.clip or absf(p.at - q.at) > 1e-6:
			return "dwarf %d's clip went from %s %.6f to %s %.6f" % [i, p.clip, p.at, q.clip, q.at]
	return ""


## The frame drawn now, the bottom message masked (its fade runs on the player's time).
func _frame() -> Image:
	var image: Image = kit.node.get_viewport().get_texture().get_image()
	if main.message.visible:
		image.fill_rect(Rect2i(main.message.get_global_rect()), Color.BLACK)
	return image


## Pixels of `b` that differ from `a`.
func _pixels_changed(a: Image, b: Image) -> int:
	if a.get_data() == b.get_data():
		return 0
	var n := 0
	for y in a.get_height():
		for x in a.get_width():
			if not a.get_pixel(x, y).is_equal_approx(b.get_pixel(x, y)):
				n += 1
	return n


## Paused now: FROZEN_FRAMES frames drawn change nothing game time moves, nor the frame; fails
## unless, as `what`.
func _holds_still(what: String) -> bool:
	await kit.frames(2)
	var before := _state()
	var image := _frame()
	await kit.frames(FROZEN_FRAMES)
	var moved := _moved(before, _state())
	var changed := _pixels_changed(image, _frame())
	print("pause %s: %d frames, tick %d, moved '%s', pixels changed %d" % [what, FROZEN_FRAMES,
		before.tick, moved, changed])
	if not moved.is_empty() or changed > 0:
		return kit.fail("pause shots: %s, paused for %d frames: %s, %d pixels changed" % [what,
			FROZEN_FRAMES, moved if not moved.is_empty() else "nothing moved", changed])
	return true


## The dwarf digging and the one walking mid-step, else [-1, -1].
func _digger_and_walker() -> Array:
	var digger := -1
	var walker := -1
	for view in main.dwarves:
		var move: Dictionary = main.sim.dwarf_move(view.index)
		if view._activity == "digging":
			digger = view.index
		elif view._activity == "walking" and move.get("progress", 0.0) > 0.15 and move.progress < 0.85:
			walker = view.index
	return [digger, walker]


## Keeps every dwarf's hits in _hits.
func _track_hits() -> void:
	for view in main.dwarves:
		view.impact.connect(func(e): _hits.append([view.index, e.target, e.hit]))


## The digger's hits (_hits): [target, hit].
func _digger_hits() -> Array:
	return _hits.filter(func(h): return h[0] == _pair[0]).map(func(h): return [h[1], h[2]])


## The pointer over the help text, as kit.park_mouse, waiting frames (paused, game seconds would
## not pass).
func _park() -> void:
	kit.hover(Vector2(24, 20))
	await kit.frames(3)


## One dwarf digs the face, another walks mid-step; frames at normal speed (kept for _resumed),
## then Space: everything game time moves holds still, the frame too, while the player pans,
## turns the 3D view and hovers.
func _frozen() -> bool:
	var given := 0
	for z in range(FACE.position.y, FACE.end.y):
		for x in range(FACE.position.x, FACE.end.x):
			given += int(main.sim.order(Vector3i(x, LEVEL, z), Vector3i.ZERO).is_empty())
	main._refresh_markers()
	if given < 3:
		return kit.fail("pause shots: %d blocks of the face taken, not 3 or more" % given)
	_track_hits()
	for attempt in 20:
		var busy := func() -> bool:
			var p := _digger_and_walker()
			return p[0] >= 0 and p[1] >= 0
		if not await kit.step_until(busy, 120.0, ShotKit.TICK / 4.0):
			return kit.fail("pause shots: no dwarf digging while another walks in 120 game seconds (%s, orders %s)" % [
				main.dwarves.map(func(v): return [v._activity, main.sim.dwarf_move(v.index)]),
				main.sim.designated_blocks()])
		_pair = _digger_and_walker()
		_look(CENTRE)
		Engine.time_scale = 1.0
		_normal = await _sample(RUN_FRAMES, _pair[1])
		kit.key(KEY_SPACE)
		await RenderingServer.frame_post_draw
		var now := _digger_and_walker()
		if now == _pair:
			break
		# One of them stopped meanwhile: again.
		if not await kit.press_pause(false):
			return false
	if not GameSpeed.paused() or not main.pause_mark.visible:
		return kit.fail("pause shots: Space did not pause the game")
	print("pause frozen: digger %d, walker %d (move %.2f), normal frames %s" % [_pair[0], _pair[1],
		main.sim.dwarf_move(_pair[1]).progress, _normal])
	if not await _holds_still("a dwarf digging, another walking"):
		return false
	if not await map_first._shot("71a_pause_frozen_split"):
		return false
	return await _player_goes_on()


## Per frame drawn, `n` frames: [game delta, ticks run, walker's view step, his clip's advance].
func _sample(n: int, walker: int) -> Array:
	var out := []
	var view: Node3D = main.dwarves[walker]
	var tick: int = main.sim.tick_count()
	var at: Vector3 = view.position
	var clip := _clip_at(walker)
	for i in n:
		await RenderingServer.frame_post_draw
		var c := _clip_at(walker)
		out.append([kit.node.get_process_delta_time(), main.sim.tick_count() - tick,
			view.position.distance_to(at), _advance(clip, c)])
		tick = main.sim.tick_count()
		at = view.position
		clip = c
	return out


## Dwarf `who`'s clip, its playback position and length.
func _clip_at(who: int) -> Array:
	var player: AnimationPlayer = main.dwarves[who]._player
	if player == null or player.current_animation.is_empty():
		return ["", 0.0, 1.0]
	return [player.current_animation, player.current_animation_position,
		player.get_animation(player.current_animation).length]


## How far a clip played from `a` to `b` (`_clip_at`), looping; 0 when the clip changed.
func _advance(a: Array, b: Array) -> float:
	return fposmod(b[1] - a[1], b[2]) if a[0] == b[0] else 0.0


## Paused: D held pans the map, E over the 3D view turns it to its end, a hover names its block;
## no tick meanwhile. Fails unless.
func _player_goes_on() -> bool:
	var tick: int = main.sim.tick_count()
	var cell := Vector2i(17, 21)
	kit.hover(kit.cell_on_screen(Vector3i(cell.x, LEVEL, cell.y)))
	await kit.frames(3)
	var line: String = main.level_label.text
	var yaw: float = main.rig._yaw
	var over_3d: Vector2 = main.inset.get_global_rect().get_center()
	kit.hover(over_3d)
	await kit.frames(2)
	kit.key(KEY_E)
	await kit.real_seconds(0.6)  # the turn lasts 0.25 s of the player's time
	var turned: float = main.rig._yaw - yaw
	kit.key(KEY_Q)  # and back
	await kit.real_seconds(0.6)
	await _park()
	var map_at: Vector2 = main.map_camera.position
	await _hold(KEY_D, 0.4)
	var panned: float = main.map_camera.position.x - map_at.x
	print("pause player: panned %.1f px, turned %.1f deg, level line '%s', tick %d -> %d" % [panned,
		turned, line.replace("\n", " | "), tick, main.sim.tick_count()])
	if panned <= 10.0:
		return kit.fail("pause shots: D held while paused panned the map %.1f px" % panned)
	if not is_equal_approx(turned, 90.0):
		return kit.fail("pause shots: E over the 3D view while paused turned it %.1f degrees, not 90" % turned)
	if not line.contains("(block %d, " % cell.x):
		return kit.fail("pause shots: the hover while paused says '%s'" % line)
	if main.sim.tick_count() != tick:
		return kit.fail("pause shots: a tick ran while paused (%d -> %d)" % [tick, main.sim.tick_count()])
	_look(CENTRE)
	await kit.frames(2)
	return true


## Holds a key (by position) `s` real seconds.
func _hold(code: Key, s: float) -> void:
	for pressed in [true, false]:
		var ev := InputEventKey.new()
		ev.keycode = code
		ev.physical_keycode = code
		ev.pressed = pressed
		Input.parse_input_event(ev)
		await kit.real_seconds(s if pressed else 0.1)


## Space again: the first frame runs no more game time than a frame before the pause did, the
## walker's step and clip no further; then the tick goes on and the digger's hits too, one by one.
func _resumed() -> bool:
	var walker: int = _pair[1]
	var tick: int = main.sim.tick_count()
	var at: Vector3 = main.dwarves[walker].position
	var clip := _clip_at(walker)
	var hits := _digger_hits().size()
	kit.key(KEY_SPACE)
	await RenderingServer.frame_post_draw
	if GameSpeed.paused() or main.pause_mark.visible:
		return kit.fail("pause shots: Space did not resume the game")
	var first := [kit.node.get_process_delta_time(), main.sim.tick_count() - tick,
		main.dwarves[walker].position.distance_to(at), _advance(clip, _clip_at(walker))]
	var most := [0.0, 0, 0.0, 0.0]
	for f in _normal:
		for k in 4:
			most[k] = maxf(most[k], f[k])
	# A frame that long runs at most this many ticks: more is time made up from the pause.
	var due := ceili(first[0] / ShotKit.TICK)
	print("pause resumed: first frame %s (at most %d ticks), the most of %d frames before %s" % [first,
		due, _normal.size(), most])
	if first[0] > most[0] * STEP_TOLERANCE or first[1] > due \
			or first[2] > most[2] * STEP_TOLERANCE + 1e-4 or first[3] > most[3] * STEP_TOLERANCE + 1e-4:
		return kit.fail("pause shots: the first frame after the pause ran %s (delta, ticks, step, clip), more than %s" % [
			first, most])
	var start := Time.get_ticks_msec()
	while _digger_hits().size() < hits + 1:
		if Time.get_ticks_msec() - start > 30000:
			return kit.fail("pause shots: the digger struck no more in 30 s after the pause (hits %s)" % [_hits])
		await kit.node.get_tree().process_frame
	if main.sim.tick_count() <= tick:
		return kit.fail("pause shots: no tick after the pause")
	var struck := _digger_hits()
	print("pause hits %s (paused after %d)" % [struck, hits])
	for i in range(1, struck.size()):
		var a: Array = struck[i - 1]
		var b: Array = struck[i]
		if not (b[0] == a[0] and b[1] == a[1] + 1) and b[1] != 1:
			return kit.fail("pause shots: hit %s after %s: a hit skipped" % [b, a])
	return true


## Paused: a dig area dragged, a ladder placed, set DEPTH levels down and ordered, a dig under the
## ladder tool placed again, a cancel: each shows at once with no tick; resumed, a dwarf digs one of
## the orders left.
func _orders() -> bool:
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), 900.0):
		return kit.fail("pause shots: the face not dug in 900 game seconds")
	Engine.time_scale = 1.0
	await kit.frames(2)
	if not await kit.press_pause(true):
		return false
	var tick: int = main.sim.tick_count()
	_look(CENTRE)
	await kit.frames(2)
	# The dig area.
	var a := kit.cell_on_screen(Vector3i(_area[0].x, LEVEL, _area[0].y))
	var b := kit.cell_on_screen(Vector3i(_area[1].x, LEVEL, _area[1].y))
	var cells: int = AREA_SIZE.x * AREA_SIZE.y
	if _orange(_area[0]) > 0.1:
		return kit.fail("pause shots: the area's cell %s is orange before any order" % _area[0])
	kit.hover(a)
	await kit.frames(2)
	map_first._button(a, MOUSE_BUTTON_LEFT, true)
	await kit.frames(2)
	kit.hover(b)
	await kit.frames(2)
	map_first._button(b, MOUSE_BUTTON_LEFT, false)
	await kit.frames(3)
	var given: int = main.sim.designated_blocks().size()
	print("pause area: %d orders, journal '%s', orange %.2f, markers %d" % [given, main.journal.last(),
		_orange(_area[0]), main._markers.size()])
	if given != cells or main.journal.last() != "Dig ordered on %d blocks" % cells \
			or _orange(_area[0]) < 0.4 or _orange(_area[1]) < 0.4 or main._markers.size() != cells:
		return kit.fail("pause shots: the area dragged while paused shows %d orders, journal '%s', %d markers" % [
			given, main.journal.last(), main._markers.size()])
	# The ladder.
	if not await kit.pick_tool("ladder"):
		return false
	var cell := _ladder_cell(Vector2i(CENTRE))
	if cell.x < 0:
		return kit.fail("pause shots: no meadow cell near the centre takes a ladder of %d levels" % DEPTH)
	if not await _place_ladder(cell):
		return false
	kit.click(kit.cell_on_screen(cell))
	await kit.frames(3)
	var said: String = main.journal.last()
	var ordered: int = main.sim.designated_blocks().size() - given
	var ghosts: int = main._markers.values().filter(func(m): return m.has_node("Ghost")).size()
	var signs := []
	for level in range(LEVEL - DEPTH, LEVEL + 1):
		main.sim.set_view_level(level)
		signs.append(main.slice.ladder_sign(Vector2i(cell.x, cell.z)))
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	print("pause ladder %s: journal '%s', %d ordered, %d ghosts, signs %s" % [cell, said, ordered,
		ghosts, signs])
	if not said.begins_with("Ordered: Ladder · level %d → %d" % [LEVEL, LEVEL - DEPTH]) \
			or ordered != DEPTH or ghosts != DEPTH or signs != ["↑", "↕", "↓"]:
		return kit.fail("pause shots: the ladder ordered while paused shows journal '%s', %d orders, %d ghosts, signs %s" % [
			said, ordered, ghosts, signs])
	if not await _kept_ladder_answer(cell):
		return false
	# The cancel.
	if not await kit.pick_tool("cancel"):
		return false
	var at := kit.cell_on_screen(Vector3i(_area[0].x, LEVEL, _area[0].y))
	var before: int = main.sim.designated_blocks().size()
	var markers: int = main._markers.size()
	# The journal's newest line is the dig cancelled under the ladder tool's, "Cancelled 1 order":
	# this one, told right after, counts on it.
	var told: int = main.journal.told()
	var want := "Cancelled 1 order ×2" if main.journal.last() == "Cancelled 1 order" else "Cancelled 1 order"
	kit.hover(at)
	await kit.frames(2)
	kit.click(at)
	await kit.frames(3)
	print("pause cancel: orders %d -> %d, journal '%s' (want '%s', %d told), orange %.2f, markers %d -> %d" % [
		before, main.sim.designated_blocks().size(), main.journal.last(), want, main.journal.told() - told,
		_orange(_area[0]), markers, main._markers.size()])
	if main.sim.designated_blocks().size() != before - 1 or main.journal.last() != want \
			or main.journal.told() != told + 1 \
			or _orange(_area[0]) > 0.1 or main._markers.size() != markers - 1:
		return kit.fail("pause shots: the cancel while paused shows %d orders of %d, journal '%s'" % [
			main.sim.designated_blocks().size(), before, main.journal.last()])
	if main.sim.tick_count() != tick:
		return kit.fail("pause shots: ticks ran while ordering paused (%d -> %d)" % [tick, main.sim.tick_count()])
	if not await kit.pick_tool("dig"):
		return false
	await _park()
	if not await map_first._shot("71b_pause_orders_split"):
		return false
	# Resumed: a dwarf digs one of them.
	var left: Array = main.sim.designated_blocks()
	if not await kit.press_pause(false):
		return false
	var digs := func() -> bool:
		for i in main.sim.dwarf_count():
			if main.sim.dwarf_activity(i) == "digging" and main.sim.designated_blocks().size() <= left.size():
				return true
		return main.sim.designated_blocks().size() < left.size()
	if not await kit.step_until(digs, ORDER_LIMIT, ShotKit.TICK / 4.0):
		return kit.fail("pause shots: no dwarf took an order given while paused in %.0f game seconds" % ORDER_LIMIT)
	print("pause orders taken: %d left of %d at tick %d" % [main.sim.designated_blocks().size(), left.size(),
		main.sim.tick_count()])
	Engine.time_scale = 1.0
	return true


## The AREA_SIZE rectangle of LEVEL's floor nearest AREA_NEAR whose every block the dig tool's
## drag would order (TerrierSim.check_area): its corner cells; empty when none.
func _find_area() -> Array:
	var best := []
	var best_cost := INF
	for dz in range(-5, 6):
		for dx in range(-5, 6):
			var a := AREA_NEAR + Vector2i(dx, dz)
			var b := a + AREA_SIZE - Vector2i.ONE
			var cost := absi(dx) + absi(dz)
			if cost >= best_cost:
				continue
			var check: Dictionary = main.sim.check_area(Vector3i(a.x, LEVEL - 1, a.y), Vector3i(b.x, LEVEL - 1, b.y))
			if check.given == AREA_SIZE.x * AREA_SIZE.y:
				best = [a, b]
				best_cost = cost
	return best


## The share of the pixels of map cell `c` on LEVEL (inside its edge) in the orders' orange.
func _orange(c: Vector2i) -> float:
	var image: Image = kit.node.get_viewport().get_texture().get_image()
	var centre := kit.cell_on_screen(Vector3i(c.x, LEVEL, c.y))
	var half: float = main.slice.get_global_transform_with_canvas().get_scale().x * main.slice.cell_size() / 2.0 - 2.0
	var n := 0
	var hot := 0
	for y in range(int(centre.y - half), int(centre.y + half)):
		for x in range(int(centre.x - half), int(centre.x + half)):
			var p := image.get_pixel(x, y)
			n += 1
			if p.r > 0.6 and p.r > p.g + 0.2 and p.g > p.b + 0.1:
				hot += 1
	return float(hot) / maxf(n, 1)


## The meadow cell on LEVEL nearest `near` (x, z), off the area and 2 cells or more from `away`,
## whose ladder DEPTH levels down the sim takes whole; x -1 when none.
func _ladder_cell(near: Vector2i, away := Vector2i(-99, -99)) -> Vector3i:
	var best := Vector3i(-1, -1, -1)
	var best_cost := INF
	var area := Rect2i(_area[0], _area[1] - _area[0] + Vector2i.ONE).grow(1)
	for dz in range(-6, 7):
		for dx in range(-6, 7):
			var cell := Vector3i(near.x + dx, LEVEL, near.y + dz)
			var cost := absi(dx) + absi(dz)
			var column := Vector2i(cell.x, cell.z)
			if cost >= best_cost or area.has_point(column) or (column - away).abs().x + (column - away).abs().y < 2:
				continue
			var check: Dictionary = main.sim.check_ladder(cell, LEVEL - DEPTH)
			if check.given == DEPTH and not check.has("stop"):
				best = cell
				best_cost = cost
	return best


## The ladder tool placed on `cell` and set DEPTH levels down (PgDn), paused: its readout and 3D
## boxes at once; fails unless.
func _place_ladder(cell: Vector3i) -> bool:
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	var at := kit.cell_on_screen(cell)
	kit.hover(at)
	await kit.frames(2)
	kit.click(at)
	await kit.frames(2)
	for i in DEPTH:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(2)
	kit.hover(kit.cell_on_screen(cell))
	await kit.frames(2)
	var say: String = main.message.text
	var want := "Ladder · level %d → %d · %d levels" % [LEVEL, LEVEL - DEPTH, DEPTH]
	print("pause ladder placed %s: '%s', %d boxes" % [cell, say, main._ladder_preview.get_child_count()])
	if main._ladder.get("cell") != cell or say != want or main._ladder_preview.get_child_count() != DEPTH:
		return kit.fail("pause shots: the ladder placed while paused says '%s' with %d boxes, not '%s'" % [
			say, main._ladder_preview.get_child_count(), want])
	return true


## The ladder tool placed again on `cell`'s column (its blocks ordered now): an order given while
## it is placed (no tick, paused), on its foot's floor, through main.gd's order path with the
## tool switched in the sim only (a tool key would drop it); fails unless the answer main.gd keeps
## (`_check_ladder`) is the sim's fresh one, then drops it (Esc).
func _kept_ladder_answer(ladder: Vector3i) -> bool:
	var cell := _ladder_cell(Vector2i(ladder.x, ladder.z), Vector2i(ladder.x, ladder.z))
	if cell.x < 0:
		return kit.fail("pause shots: no second cell for the ladder tool")
	if not await _place_ladder(cell):
		return false
	var kept: Dictionary = main._check_ladder()
	main.sim.set_tool(main.tool_index("dig"))
	main.order_dig_at(kit.cell_on_screen(cell))  # on the level shown: DEPTH levels down
	main.sim.set_tool(main.tool_index("ladder"))
	var now: Dictionary = main._check_ladder()
	var fresh: Dictionary = main.sim.check_ladder(cell, main.sim.view_level())
	print("pause ladder answer: before the order '%s' (%d), kept '%s' (%d), fresh '%s' (%d), journal '%s'" % [
		kept.text, kept.given, now.text, now.given, fresh.text, fresh.given, main.journal.last()])
	if now != fresh:
		return kit.fail("pause shots: the ladder tool's answer after an order while paused is '%s', the sim's '%s'" % [
			now.text, fresh.text])
	if now == kept:
		return kit.fail("pause shots: the order under the ladder tool changed nothing it answers ('%s'): no check" % now.text)
	var dig: Vector3i = main.hover.get("block", Vector3i.ZERO)
	kit.key(KEY_ESCAPE)
	await kit.frames(2)
	# That dig cancelled (the sim's cancel over its cell, on the level shown): the area and the
	# ladder are what is left.
	main.sim.set_tool(main.tool_index("cancel"))
	var done: Dictionary = main.sim.order_area(dig, dig)
	main._orders_changed()
	main._tell(done.text)
	main.set_tool(main.tool_index("ladder"))
	print("pause ladder answer: the dig at %s cancelled: %s" % [dig, done])
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	if not done.ok:
		return kit.fail("pause shots: the dig under the ladder tool not cancelled: %s" % done.text)
	return true


## Two new games run by hand to tick AT and given the same orders there, one paused for them and
## resumed, one with game time only stopped by the shots: the same save text AFTER ticks later,
## and not that of a game given none.
func _same_state() -> bool:
	var paused := await _run_to_end(true, true)
	var stopped := await _run_to_end(false, true)
	var none := await _run_to_end(false, false)
	if paused.is_empty() or stopped.is_empty() or none.is_empty():
		return false
	print("pause same_state: saves of %d, %d and %d bytes; paused == stopped %s, == no orders %s" % [
		paused.length(), stopped.length(), none.length(), paused == stopped, paused == none])
	if paused != stopped:
		return kit.fail("pause shots: the game paused for its orders ends unlike the one given them with time stopped")
	if paused == none:
		return kit.fail("pause shots: the orders changed nothing by tick %d: no check" % (AT + AFTER))
	return true


## A new game (4 dwarves, free time) run by hand to tick AT; there, `orders` given on the map
## (`pause`: Space before, Space after); run by hand to AT + AFTER. Its save text; "" after failing.
func _run_to_end(pause: bool, orders: bool) -> String:
	_new_game(4, true)
	_look(CENTRE)
	await kit.frames(2)
	if not await kit.step_until(func(): return main.sim.tick_count() >= AT, 60.0) \
			or main.sim.tick_count() != AT:
		kit.fail("pause shots: the game not run to tick %d (%d)" % [AT, main.sim.tick_count()])
		return ""
	if pause and not await kit.press_pause(true):
		return ""
	if orders:
		await kit.frames(2)
		var a := kit.cell_on_screen(Vector3i(_area[0].x, LEVEL, _area[0].y))
		var b := kit.cell_on_screen(Vector3i(_area[1].x, LEVEL, _area[1].y))
		if not await kit.pick_tool("dig"):
			return ""
		kit.hover(a)
		await kit.frames(2)
		map_first._button(a, MOUSE_BUTTON_LEFT, true)
		await kit.frames(2)
		kit.hover(b)
		await kit.frames(2)
		map_first._button(b, MOUSE_BUTTON_LEFT, false)
		await kit.frames(2)
		if not await kit.pick_tool("cancel"):
			return ""
		kit.click(a)
		await kit.frames(2)
		if not await kit.pick_tool("dig"):
			return ""
		await _park()
	var given: int = main.sim.designated_blocks().size()
	if main.sim.tick_count() != AT:
		kit.fail("pause shots: ticks ran while ordering at tick %d (%d)" % [AT, main.sim.tick_count()])
		return ""
	if pause and not await kit.press_pause(false):
		return ""
	if not await kit.step_until(func(): return main.sim.tick_count() >= AT + AFTER, 120.0):
		kit.fail("pause shots: the game not run to tick %d" % (AT + AFTER))
		return ""
	print("pause run paused=%s orders=%s: %d orders at tick %d, %d left at tick %d" % [pause, orders,
		given, AT, main.sim.designated_blocks().size(), main.sim.tick_count()])
	if main.sim.tick_count() != AT + AFTER:
		kit.fail("pause shots: the run passed tick %d (%d)" % [AT + AFTER, main.sim.tick_count()])
		return ""
	if orders and given != AREA_SIZE.x * AREA_SIZE.y - 1:
		kit.fail("pause shots: %d orders given at tick %d, not %d (the area, one cancelled)" % [given, AT,
			AREA_SIZE.x * AREA_SIZE.y - 1])
		return ""
	return main.sim.save_text()


## A new game of one dwarf, free time off: a tree near him felled; paused mid-fall, it holds
## still; resumed, it falls on and goes.
func _tree() -> bool:
	_new_game(1, false)
	var dwarf: Vector3i = main.sim.dwarf_cell(0)
	var tree := Vector3i(-1, -1, -1)
	for o in main.sim.objects():
		var at := Vector3i(o.position.floor())
		if o.kind == "tree" and at.y == dwarf.y and (tree.x < 0
				or Vector2(at.x - dwarf.x, at.z - dwarf.z).length() < Vector2(tree.x - dwarf.x, tree.z - dwarf.z).length()):
			tree = at
	if tree.x < 0:
		return kit.fail("pause shots: no tree on the dwarf's level %d" % dwarf.y)
	main.sim.set_view_level(tree.y)
	main._on_level_changed()
	main.set_tool(main.tool_index("fell"))
	var error: String = main.sim.order(tree + Vector3i.DOWN, Vector3i.ZERO)
	if not error.is_empty():
		return kit.fail("pause shots: felling %s refused: %s" % [tree, error])
	main._refresh_markers()
	main.set_tool(main.tool_index("dig"))
	if not await kit.step_until(func(): return main.sim.dwarf_activity(0) == "digging", 120.0):
		return kit.fail("pause shots: the dwarf not chopping the tree at %s in 120 game seconds" % tree)
	_look(Vector2(tree.x + 0.5, tree.z + 0.5))
	main.map_camera.set_zoom_level(6.0)  # close in the 3D view
	Engine.time_scale = SLOW  # the shots' slow motion: the fall lasts long enough to pause in it
	var start := Time.get_ticks_msec()
	while main._falling.is_empty():
		if Time.get_ticks_msec() - start > 90000:
			return kit.fail("pause shots: the tree at %s not felled in 90 s" % tree)
		await kit.node.get_tree().process_frame
	var prop: Node3D = null
	for node in main.get_node("Props").get_children():
		if node.has_meta("felled"):
			prop = node
	var tilt := func() -> float: return prop.basis.y.angle_to(Vector3.UP) if is_instance_valid(prop) else -1.0
	var lying: float = (prop.get_meta("fall") as Vector3).length()
	while tilt.call() >= 0.0 and tilt.call() < lying * TILT:  # into the fall, for the shot
		await kit.node.get_tree().process_frame
	if not await kit.press_pause(true):
		return false
	var paused_at: float = tilt.call()
	print("pause tree %s: paused at a tilt of %.3f of %.3f rad" % [tree, paused_at, lying])
	if paused_at <= 0.0 or paused_at >= lying:
		return kit.fail("pause shots: the tree paused at a tilt of %.3f rad, not mid-fall (0 to %.3f)" % [paused_at, lying])
	if not await _holds_still("a tree falling"):
		return false
	if tilt.call() != paused_at:
		return kit.fail("pause shots: the tree's tilt went from %.3f to %.3f while paused" % [paused_at, tilt.call()])
	if not await map_first._shot("71c_pause_tree_falling"):
		return false
	if not await kit.press_pause(false):
		return false
	await kit.frames(2)
	var after: float = tilt.call()
	start = Time.get_ticks_msec()
	while not main._falling.is_empty():
		if Time.get_ticks_msec() - start > 10000:
			return kit.fail("pause shots: the tree still falling 10 s after the pause")
		await kit.node.get_tree().process_frame
	print("pause tree: resumed, tilt %.3f two frames on, gone %s" % [after, not is_instance_valid(prop) or prop.is_queued_for_deletion()])
	if after <= paused_at and after != -1.0:
		return kit.fail("pause shots: the tree did not fall on after the pause (tilt %.3f)" % after)
	return true


## A new game of CROWD dwarves on free time, lively: a chat with its sign on the map; paused, it
## holds still; resumed, it goes on with its sign.
func _chat() -> bool:
	_new_game(CROWD, true)
	main.slice.lively = true
	var framed := func(pair: Array) -> void:
		var a: Vector3i = main.sim.dwarf_cell(pair[0])
		main.sim.set_view_level(a.y)
		main._on_level_changed()
		_look(Vector2(a.x + 0.5, a.z + 0.5))
		main.map_camera.set_zoom_level(5.0)
		await kit.seconds(0.2)
	var pair := await kit.chat_with_sign("pause shots", func(_i, _j): return true, framed, 240.0)
	if pair.is_empty():
		return false
	if not await kit.press_pause(true):
		return false
	var left: int = main.sim.dwarf_chat_ticks_left(pair[0], CHAT_AHEAD)
	var over: PackedInt32Array = main.slice.effect_counts().signs_over
	if not await _holds_still("two dwarves chatting"):
		return false
	var still: bool = main.sim.dwarf_chat_partner(pair[0]) == pair[1] \
		and main.sim.dwarf_chat_ticks_left(pair[0], CHAT_AHEAD) == left \
		and main.slice.effect_counts().signs_over == over
	print("pause chat %s: %d ticks left, signs over %s, the same paused %s" % [pair, left, over, still])
	if not still or not (pair[0] in over or pair[1] in over):
		return kit.fail("pause shots: the chat of %s changed while paused, or shows no sign" % [pair])
	if not await map_first._shot("71d_pause_chat"):
		return false
	if not await kit.press_pause(false):
		return false
	var tick: int = main.sim.tick_count()
	var start := Time.get_ticks_msec()
	while main.sim.tick_count() < tick + 3:
		if Time.get_ticks_msec() - start > 10000:
			return kit.fail("pause shots: no tick after the chat's pause")
		await kit.node.get_tree().process_frame
	var on: int = main.sim.dwarf_chat_ticks_left(pair[0], CHAT_AHEAD)
	var signs: PackedInt32Array = main.slice.effect_counts().signs_over
	print("pause chat resumed: %d ticks left (from %d), signs over %s" % [on, left, signs])
	if main.sim.dwarf_chat_partner(pair[0]) != pair[1] or on >= left or not (pair[0] in signs or pair[1] in signs):
		return kit.fail("pause shots: the chat of %s did not go on after the pause (%d ticks left, signs %s)" % [
			pair, on, signs])
	return true


## A camera shake under way when Space pauses (_shake); then the marks, paused, in the split, the
## map alone, the small inset and the full-screen 3D view: the label at the same place in each
## (the window's top centre, under the help), the gold edges on the map's part and on the 3D view
## shown, a toast clear of the label; then running, none of them.
func _views() -> bool:
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	main.set_inset(main.INSET_SPLIT)
	_look(CENTRE)
	await _park()
	if not await _shake():
		return false
	var names := ["71e_pause_split", "71f_pause_map_alone", "71g_pause_small_inset", "71h_pause_full_3d"]
	var at := []
	for i in names.size():
		if i == 1 or i == 2:
			kit.key(KEY_V)  # its toast shows: "3D view: hidden", "3D view: small inset"
		elif i == 3:
			kit.key(KEY_TAB)  # the small inset's toast still fading
		await kit.frames(3)
		if not _marks_placed(names[i], i > 0):
			return false
		at.append(main.pause_mark.get_global_rect())
		if not await map_first._shot(names[i]):
			return false
	if at.any(func(r: Rect2): return r.position.x != at[0].position.x):
		return kit.fail("pause shots: the pause label moves across the views: %s" % [at])
	if not await kit.press_pause(false):
		return false
	# Running: the full-screen 3D view, Tab to the small inset, V to the split, V to the map alone,
	# then V twice back to the split.
	for k in [KEY_NONE, KEY_TAB, KEY_V, KEY_V]:
		if k != KEY_NONE:
			kit.key(k)
		await kit.frames(3)
		if main.pause_mark.visible or main._pause_edges.any(func(e): return e.visible):
			return kit.fail("pause shots: the pause label or edge shows while running (view 2D %s, inset %d)" % [
				main.view_2d, main.inset_size])
	for i in 2:
		kit.key(KEY_V)
		await kit.frames(2)
	if main.inset_size != main.INSET_SPLIT or not main.view_2d:
		return kit.fail("pause shots: not back in the split (%d, map %s)" % [main.inset_size, main.view_2d])
	return await map_first._shot("71i_running_split")


## Paused, in view `what`: the label 4 px under the help, in the window's upper half, horizontally
## centred in the window (to a pixel); the edges on the
## map's part and on the 3D view if shown; with `toast`, the bottom message showing, 16 px or
## more from the label and, but in the split (no room beside the bar), main.MESSAGE_ROOM or more
## from the tool bar and the room above it. Fails unless.
func _marks_placed(what: String, toast: bool) -> bool:
	var window := Rect2(Vector2.ZERO, main.get_viewport().get_visible_rect().size)
	var mark: Rect2 = main.pause_mark.get_global_rect()
	var help: Rect2 = main.help.get_global_rect()
	var want: Array[Rect2] = [main._map_rect()]
	if main.inset.visible:
		want.append(main.inset.get_global_rect())
	var edges: Array = main._pause_edges.filter(func(e): return e.visible).map(func(e): return e.get_global_rect())
	var message: Rect2 = main.message.get_global_rect()
	var gap := INF
	if main.message.visible:
		gap = maxf(message.position.y - mark.end.y, mark.position.y - message.end.y)
	print("pause marks %s: label %s, help %s, edges %s (want %s), toast '%s' %s, gap %.0f" % [what,
		mark, help, edges, want, main.message.text, message if main.message.visible else "hidden", gap])
	if not main.pause_mark.visible or not window.encloses(mark) or mark.end.y > window.size.y / 2.0 \
			or absf(mark.position.y - (help.end.y + 4.0)) > 0.5 \
			or absf(mark.get_center().x - window.get_center().x) > 1.0:
		return kit.fail("pause shots: %s, the pause label %s is not at the top centre under the help %s" % [
			what, mark, help])
	if edges.size() != want.size() or range(want.size()).any(func(i): return not edges[i].is_equal_approx(want[i])):
		return kit.fail("pause shots: %s, the gold edges %s are not on the map's part and the 3D view %s" % [
			what, edges, want])
	if toast and (not main.message.visible or gap < 16.0):
		return kit.fail("pause shots: %s, the toast '%s' %s is %.0f px from the pause label" % [what,
			main.message.text, message, gap])
	var bar: Rect2 = main.tools.reserved_rect()
	if main.tools.line.visible:
		bar = bar.merge(main.tools.line.get_global_rect())
	if toast and not main._split_on() and message.grow(main.MESSAGE_ROOM - 0.5).intersects(bar):
		return kit.fail("pause shots: %s, the toast %s is within %.0f px of the tool bar %s" % [what,
			message, main.MESSAGE_ROOM, bar])
	return true


## The camera shaking (the dig effects' breaking shake, dig_feel.gd) when Space pauses, in the
## split: after SHAKE_SETTLE real seconds paused, fails unless the camera and the 3D view's camera
## are back at no offset and a frame drawn then is the same as one drawn after the shake's own end
## (nothing else moves while paused). Leaves the game paused.
func _shake() -> bool:
	var feel: Node3D = main.feel
	feel._start_shake(feel.SHAKE_BREAK_PX, feel.SHAKE_BREAK_TIME)
	await kit.frames(1)
	var offset := func() -> Vector2: return Vector2(main.camera.h_offset, main.camera.v_offset)
	var shaking: Vector2 = offset.call()
	kit.key(KEY_SPACE)
	await kit.frames(1)
	var paused_at: Vector2 = offset.call()
	var px := func(v: Vector2) -> float: return v.length() * 720.0 / main.camera.size
	print("pause shake: offset running %.2f px, as Space paused %.2f px (envelope %.3f)" % [px.call(shaking),
		px.call(paused_at), feel._shake_envelope()])
	if not GameSpeed.paused() or shaking == Vector2.ZERO or paused_at == Vector2.ZERO:
		return kit.fail("pause shots: no shake under way as Space paused (offsets %s, %s)" % [shaking, paused_at])
	await kit.real_seconds(SHAKE_SETTLE)
	await kit.frames(2)
	var settled: Vector2 = offset.call()
	var inset := Vector2(main._inset_camera.h_offset, main._inset_camera.v_offset)
	var image := _frame()
	feel._shake_t = INF  # the shake over by its own clock: the picture with no offset
	await kit.frames(2)
	var changed := _pixels_changed(image, _frame())
	print("pause shake: after %.1f real s paused, offset %s, 3D view's %s, pixels off the unshaken frame %d" % [
		SHAKE_SETTLE, settled, inset, changed])
	if settled != Vector2.ZERO or inset != Vector2.ZERO or changed > 0:
		return kit.fail("pause shots: a shake paused leaves the picture displaced (offset %s, 3D view's %s, %d pixels)" % [
			settled, inset, changed])
	return await map_first._shot("71j_pause_after_shake_split")
