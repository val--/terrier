extends RefCounted
## Shots 43 to 47, tree felling, last of the run (`--felling-only` runs it alone), on a new game
## of the seed-42 world with one dwarf, free time off, on his level (LEVEL). He first digs two
## blocks of the mountain's west face (FACE), for two stones. Then the Fell tool drags a
## square of SIDE cells on the map, as a player does, over the most trees of that level (the
## square found from TerrierSim.objects, clear of the stockpile's cells): the drag's preview and
## its readout (43a), then the trees queued, time stopped, on the plain map, the lively one and
## the lively one with scanlines (43b to 43d), and their markers in 3D (43e). Fails unless the
## readout counts the trees and the release orders them. The dwarf caught felling, a few frames
## after a hit, its chips in the air: in 3D (44a; fails without chips), then on the lively map
## (44b). In slow motion in 3D, saved as frames and a contact sheet under feel/: a hit on the next
## tree at the default zoom (44d), then its breaking hit and fall close up (44e), whose frame
## mid-fall is kept whole (44c); fails unless the tree tilts over from its foot as planned (away
## from the dwarf or to an open side, never back on him; until its crown rests on the ground) and
## is gone at the end. The logs on the ground once every tree is down, in 3D close up
## and at the default zoom, and on the map (45a, 45c, 45b); fails unless the sim counts three logs
## a tree and the 3D view draws each. Then the stockpile tool lays out PILE, and the dwarf
## hauls: caught carrying a log, time stopped (46a in 3D, 46c from the other side, 46d sheets
## from the four turns and over one walk cycle, 46b on the map); last every item stacked, stones and logs side by side, once free time has walked him off
## them (47a on the plain map, 47b in 3D, 47c on the lively map). Fails unless he carries a log
## and every item ends up stacked. Last, Fell's key and the tree nearest him ordered on the map
## (kit.order_on_map), its marker in 3D (47e); fails unless the tree is ordered and the thinned
## crowns are those a fresh look finds.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## The haul's: fourteen trips across the meadow.
const HAUL_FAST := 10.0
## The dwarf's level on seed 42: he stands at y = 7 on the meadow west of the mountain.
const LEVEL := 7
## Seed 42: two rock blocks of the mountain's west face at his level, dug from the meadow (as in
## items.gd).
const FACE: Array[Vector3i] = [Vector3i(22, LEVEL, 21), Vector3i(22, LEVEL, 24)]
## The stockpile's rectangle on the meadow west of the face: two corner cells (x, z), as in
## items.gd.
const PILE := [Vector2i(16, 21), Vector2i(19, 24)]
## The felling drag's square: this many cells a side.
const SIDE := 5
## Logs per felled tree (the sim's LOGS_PER_TREE).
const LOGS_PER_TREE := 3
## The close-up 3D shots' zoom (the camera's closest).
const CLOSE := 8.0
## A chopping shot is taken this long (game seconds) after the hit: the chips in the air.
const CHIPS_AGE := 0.2
## The fall's frames: this many, this far apart (game seconds) from just before the breaking hit.
const FALL_FRAMES := 40
const FALL_DT := 0.05
## The slow-motion hit (44d) and fall (44e) start this many game seconds before their hit.
const LEAD := 0.1
## Game seconds per step run by hand to them (kit.step), and the most it runs.
const STEP := ShotKit.TICK / 4.0
const MOST := 60.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("felling shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	if main.world.level_mode():
		main.set_level_cut(false)
	main.sim.set_view_level(LEVEL)
	main.set_tool(main.tool_index("dig"))
	await kit.park_mouse()
	if not await _stones():
		return false
	var square := _best_square()
	if square.is_empty():
		return kit.fail("felling shots: no %d x %d square with 3 trees or more on level %d" % [
			SIDE, SIDE, LEVEL])
	print("fell_square from=%s to=%s trees=%d" % [square.from, square.to, square.trees])
	return await _order(square) and await _felling() and await _logs(square) \
		and await _haul() and await _order_tree()


## The two face blocks dug, one order at a time: two stones.
func _stones() -> bool:
	for block in FACE:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("felling shots: dig at %s refused: %s" % [block, error])
		main._refresh_markers()
		if not await _until_done(60.0):
			return kit.fail("felling shots: dig at %s not done in 60 s" % block)
	return true


## The SIDE x SIDE square of cells, clear of PILE, holding the most trees standing on LEVEL (the
## nearest to PILE among equals): {from, to (corner cells x, z), trees}; empty under 3 trees.
func _best_square() -> Dictionary:
	var trees: Array[Vector2i] = []
	for o in main.sim.objects():
		if o.kind == "tree" and int(o.position.y) == LEVEL:
			trees.append(Vector2i(floori(o.position.x), floori(o.position.z)))
	var pile := Rect2i(PILE[0], PILE[1] - PILE[0] + Vector2i.ONE)
	var centre := Vector2(PILE[0] + PILE[1]) / 2.0
	var best := {}
	for t in trees:
		for dx in SIDE:
			for dz in SIDE:
				var rect := Rect2i(t - Vector2i(dx, dz), Vector2i(SIDE, SIDE))
				if rect.intersects(pile):
					continue
				var count := trees.filter(func(u): return rect.has_point(u)).size()
				var far := Vector2(rect.get_center()).distance_to(centre)
				if best.is_empty() or count > best.trees or (count == best.trees and far < best.far):
					best = {"from": rect.position, "to": rect.end - Vector2i.ONE, "trees": count, "far": far}
	return best if not best.is_empty() and best.trees >= 3 else {}


## Key 6, then a drag over the square on the map: its preview and readout; then, time stopped, the
## trees queued on the map (plain, lively, scanlines) and in 3D.
func _order(square: Dictionary) -> bool:
	main.set_view_2d(true)
	var mid := Vector2(square.from + square.to) / 2.0 + Vector2(0.5, 0.5)
	_look_at(mid, 4.0)
	await kit.seconds(0.3)
	if not await kit.pick_tool("fell"):
		return false
	var a := _cell_on_screen(square.from)
	var b := _cell_on_screen(square.to)
	_press(a, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.3)
	var readout: String = main.message.text
	print("fell_drag readout='%s'" % readout)
	var want := "Fell: %d × %d, " % [SIDE, SIDE]
	if not readout.begins_with(want) or not readout.trim_suffix("   Esc: drop it").ends_with("trees to fell"):
		return kit.fail("felling shots: the drag's readout is '%s', not '%s… trees to fell'" % [readout, want])
	await kit.shot("43a_fell_drag_map")
	Engine.time_scale = 0.0  # the trees queued, none taken yet
	_press(b, false)
	await _frames(3)
	var ordered: int = main.sim.designated_blocks().size()
	print("fell_ordered trees=%d message='%s'" % [ordered, main.message.text])
	if ordered < 3 or not readout.begins_with(want + "%d trees" % ordered):
		Engine.time_scale = 1.0
		return kit.fail("felling shots: the drag ordered %d trees, its readout said '%s' (%s)" % [
			ordered, readout, main.message.text])
	square.ordered = ordered
	_park()
	await _frames(5)
	await kit.shot("43b_fell_queued_map_plain")
	main.slice.lively = true
	await _frames(20)
	await kit.shot("43c_fell_queued_map_lively")
	main.slice.scanlines = true
	await _frames(10)
	await kit.shot("43d_fell_queued_map_scanlines")
	main.slice.scanlines = false
	main.slice.lively = false
	main.set_view_2d(false)
	main.rig.position = Vector3(mid.x, LEVEL, mid.y)
	main.rig.set_zoom(9.0)
	await _frames(20)
	await kit.shot("43e_fell_queued_3d")
	if not kit.crowns_agree("felling shots, trees ordered"):
		return false
	Engine.time_scale = 1.0
	return true


## The dwarf caught just after a hit on a tree, in 3D then on the lively map; then, in slow
## motion, a hit at the default zoom and a tree's fall close up.
func _felling() -> bool:
	kit.track_impacts()
	DirAccess.make_dir_recursive_absolute(kit.out_dir.path_join("feel"))
	main.rig.set_zoom(CLOSE)
	if not await _just_hit(30.0):
		return kit.fail("felling shots: the dwarf hit no tree in 30 s")
	var chips: int = main.feel._chips.size()
	print("felling_caught dwarf_cell=%s chips=%d why='%s'" % [main.sim.dwarf_cell(0), chips,
		main.sim.who_on(main.sim.dwarf_cell(0) - Vector3i(0, 1, 0))])
	if chips == 0:
		return kit.fail("felling shots: no chips in the air %.2f s after a hit on a tree" % CHIPS_AGE)
	main.rig.position = main.sim.dwarf_position(0)
	await _frames(5)
	await kit.shot("44a_felling_3d")
	main.set_view_2d(true)
	main.slice.lively = true
	var cell: Vector3i = main.sim.dwarf_cell(0)
	_look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 5.0)
	if not await _just_hit(30.0):
		return kit.fail("felling shots: the dwarf hit no tree on the map in 30 s")
	await _frames(3)
	await kit.shot("44b_felling_map_lively")
	main.slice.lively = false
	main.set_view_2d(false)
	# The next tree, its first hit landed and its second LEAD away: that hit at the default zoom,
	# then its fall. Run by hand (time stopped) to there, so no frame runs past the second hit.
	if not await kit.step_until(func(): return kit.last_hit.get("hit", 0) == 1 \
			and _hit_due(kit.last_hit.target), MOST, STEP):
		Engine.time_scale = 1.0
		return kit.fail("felling shots: the dwarf started no other tree in %.0f game seconds" % MOST)
	var tree: Vector3i = kit.last_hit.target
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	Engine.time_scale = ShotKit.BURST_SLOW
	var ok: bool = await kit.burst("44d_fell_hit_game", tree, 2, LEAD, 16, 240, 0.05)
	Engine.time_scale = 1.0
	return ok and await _fall(tree)


## The breaking hit on `tree` and its fall, in slow motion, close up: FALL_FRAMES crops saved
## under feel/ with a contact sheet, each frame's time from the hit and the tree's tilt printed;
## the first frame tilted 25 to 45 degrees also whole (44c). False unless it tilts from its foot
## the way main.gd planned (meta "fall": TerrierSim.tree_fall's side, never back towards the
## dwarf, times Props.rest_angle), as far as planned, and is gone by the last frame.
func _fall(tree: Vector3i) -> bool:
	var foot := Vector3(tree.x + 0.5, tree.y, tree.z + 0.5)
	var prop: Node3D = null
	for p in main.get_node("Props").get_children():
		if p.position.is_equal_approx(foot):
			prop = p
	if prop == null:
		return kit.fail("felling shots: no tree prop at %s" % foot)
	var away: Vector3 = foot - main.sim.dwarf_position(0)
	away.y = 0.0
	away = away.normalized()
	main.rig.position = foot + away * 0.6
	main.rig.set_zoom(CLOSE)
	var needed: int = kit.last_hit.hits_needed
	# Run by hand (time stopped) to the hit before the breaking one, the breaking hit LEAD away:
	# no frame runs past it.
	if not await kit.step_until(func(): return kit.last_hit.target == tree and kit.last_hit.hit == needed - 1 \
			and _hit_due(tree), MOST, STEP):
		Engine.time_scale = 1.0
		return kit.fail("felling shots: hit %d on the tree at %s not reached in %.0f game seconds (at hit %d on %s)" % [
			needed - 1, tree, MOST, kit.last_hit.hit, kit.last_hit.target])
	Engine.time_scale = ShotKit.BURST_SLOW
	var centre := Vector2i(main.camera.unproject_position(foot + away * 0.6 + Vector3.UP * 0.5))
	var crop := Rect2i(centre - Vector2i(240, 180), Vector2i(480, 360)).intersection(
		Rect2i(Vector2i.ZERO, Vector2i(kit.node.get_viewport().get_visible_rect().size)))
	var frames: Array[Image] = []
	var labels := []
	var clock := 0.0
	var fell_at := -1.0
	var next := 0.0
	var most := 0.0
	var lean := 0.0
	var mid_saved := false
	var plan := Vector3.ZERO
	var up_at_most := Vector3.UP
	while frames.size() < FALL_FRAMES:
		await RenderingServer.frame_post_draw
		clock += kit.node.get_process_delta_time()
		if fell_at < 0.0 and (not is_instance_valid(prop) or prop.has_meta("felled")):
			fell_at = clock
		if clock + 1e-6 < next:
			continue
		next += FALL_DT
		var image := kit.node.get_viewport().get_texture().get_image()
		frames.append(image.get_region(crop))
		var tilt := -1.0
		if is_instance_valid(prop) and not prop.is_queued_for_deletion():
			plan = prop.get_meta("fall", plan)
			var up: Vector3 = prop.global_basis.y.normalized()
			tilt = rad_to_deg(up.angle_to(Vector3.UP))
			if tilt > most:
				most = tilt
				up_at_most = up
				lean = Vector3(up.x, 0.0, up.z).normalized().dot(away)
			if not mid_saved and tilt >= 25.0 and tilt <= 45.0:
				mid_saved = true
				image.save_png(kit.out_dir.path_join("44c_tree_falling_3d.png"))
				print("shots: saved 44c_tree_falling_3d.png, tilt %.0f deg" % tilt)
		var since := "before" if fell_at < 0.0 else "%+.0fms" % ((clock - fell_at) * 1000.0)
		labels.append("%d:%s %s" % [frames.size() - 1, since, "gone" if tilt < 0.0 else "%.0fdeg" % tilt])
	Engine.time_scale = 1.0
	for i in frames.size():
		frames[i].save_png(kit.out_dir.path_join("feel/44e_fall_%02d.png" % i))
	kit.save_sheet("44e_fall", frames, -1)
	var side := plan.normalized()
	var planned := rad_to_deg(plan.length())
	print("shots: 44e_fall, %d frames (index: time from the fell event, tilt) %s; most %.0f deg (planned %.0f, side %s), lean away %.2f" % [
		frames.size(), ", ".join(labels), most, planned, side, lean])
	if planned < 40.0 or side.dot(away) < -0.5:
		return kit.fail("felling shots: the tree was to fall %.0f degrees towards %s, the dwarf's side being %s" % [planned, side, -away])
	if absf(most - planned) > 2.0 or Vector3(up_at_most.x, 0.0, up_at_most.z).normalized().dot(side) < 0.95:
		return kit.fail("felling shots: the tree tilted at most %.0f degrees, not %.0f towards %s" % [most, planned, side])
	if is_instance_valid(prop) and not prop.is_queued_for_deletion():
		return kit.fail("felling shots: the felled tree is still there %.2f s after its last hit" % clock)
	if not mid_saved:
		return kit.fail("felling shots: no frame caught the tree mid-fall")
	return true


## Every tree felled: the logs in 3D and on the map.
func _logs(square: Dictionary) -> bool:
	if not await _until_done(120.0):
		return kit.fail("felling shots: trees still ordered after 120 s")
	var trees: int = square.ordered
	var loose: int = main.sim.item_counts().loose
	var logs := loose - FACE.size()
	print("logs_on_ground loose=%d logs=%d" % [loose, logs])
	var mid := Vector2(square.from + square.to) / 2.0 + Vector2(0.5, 0.5)
	main.rig.position = Vector3(mid.x, LEVEL, mid.y)
	main.rig.set_zoom(CLOSE)
	await kit.seconds(1.2)  # the last tree's fall over: its logs show
	var drawn: int = kit.drawn_items(main._logs)
	if drawn != logs or logs != LOGS_PER_TREE * trees:
		return kit.fail("felling shots: %d logs loose, %d drawn, for %d trees felled" % [logs, drawn, trees])
	await kit.shot("45a_logs_3d")
	if not kit.crowns_agree("felling shots, trees felled"):
		return false
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	await kit.seconds(0.2)
	await kit.shot("45c_logs_3d_default_zoom")
	main.set_view_2d(true)
	_look_at(mid, 5.0)
	await kit.seconds(0.4)
	await kit.shot("45b_logs_map")
	return true


## Key 5 lays out PILE; the dwarf caught carrying a log (time stopped), then every item stacked.
func _haul() -> bool:
	var total: int = main.sim.item_counts().loose
	var pile_mid := Vector2(PILE[0] + PILE[1]) / 2.0 + Vector2(0.5, 0.5)
	_look_at(pile_mid, 4.0)
	await kit.seconds(0.3)
	if not await kit.pick_tool("stockpile"):
		return false
	_press(_cell_on_screen(PILE[0]), true)
	await kit.seconds(0.2)
	kit.hover(_cell_on_screen(PILE[1]))
	await kit.seconds(0.3)
	_press(_cell_on_screen(PILE[1]), false)
	await kit.seconds(0.2)
	if main.sim.stockpile_tiles().is_empty():
		return kit.fail("felling shots: the drag laid out no stockpile (%s)" % main.message.text)
	await kit.park_mouse()
	# Run by hand (time stopped) to the log picked up, then 1 game second on: no frame runs past
	# the carry.
	if not await kit.step_until(func(): return main.sim.dwarf_carrying(0) == "log", 240.0):
		Engine.time_scale = 1.0
		return kit.fail("felling shots: the dwarf carried no log in 240 game seconds")
	await kit.step_for(1.0)
	if main.sim.dwarf_carrying(0) != "log":
		Engine.time_scale = 1.0
		return kit.fail("felling shots: the dwarf put the log down within 1 s of game time")
	var cell: Vector3i = main.sim.dwarf_cell(0)
	print("log_carried dwarf_cell=%s why='%s'" % [cell, main.sim.who_on(cell - Vector3i(0, 1, 0))])
	main.set_view_2d(false)
	main.rig.position = main.sim.dwarf_position(0)
	main.rig.set_zoom(CLOSE)
	await _frames(20)
	await kit.shot("46a_log_carried_3d")
	if not kit.crowns_agree("felling shots, a log carried"):
		return false
	main.rig._set_yaw(main.rig._yaw + 180.0)  # the other side, time still stopped
	await _frames(5)
	await kit.shot("46c_log_carried_3d_other_side")
	main.rig._set_yaw(main.rig._yaw - 180.0)
	await kit.carry_sheets("46d_log_carried", 0)
	main.set_view_2d(true)
	_look_at(Vector2(cell.x + 0.5, cell.z + 0.5), 5.0)
	await _frames(5)
	await kit.shot("46b_log_carried_map")
	Engine.time_scale = HAUL_FAST
	var start := Time.get_ticks_msec()
	while main.sim.item_counts().loose > 0 or not main.sim.dwarf_carrying(0).is_empty():
		if Time.get_ticks_msec() - start > 180000:
			Engine.time_scale = 1.0
			return kit.fail("felling shots: items still loose after 180 s: %s" % main.sim.item_counts())
		await kit.node.get_tree().process_frame
	var counts: Dictionary = main.sim.item_counts()
	print("stacked items=%d of %d" % [counts.stacked, total])
	if counts.stacked != total:
		Engine.time_scale = 1.0
		return kit.fail("felling shots: %d items stacked of %d" % [counts.stacked, total])
	main.sim.set_free_time(true)  # he walks off the stacks, so the shots show them all
	start = Time.get_ticks_msec()
	while _on_pile(main.sim.dwarf_cell(0)):
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("felling shots: the dwarf stayed on the stockpile for 30 s")
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	main.sim.set_free_time(false)
	_look_at(pile_mid, 5.0)
	await kit.seconds(0.3)
	await kit.shot("47a_stacks_map")
	main.set_view_2d(false)
	main.rig.position = Vector3(pile_mid.x, LEVEL, pile_mid.y)
	main.rig.set_zoom(CLOSE)
	await kit.seconds(0.8)
	await kit.shot("47b_stacks_3d")
	if not kit.crowns_agree("felling shots, items stacked"):
		return false
	main.set_view_2d(true)
	main.slice.lively = true
	await kit.seconds(0.3)
	await kit.shot("47c_stacks_map_lively")
	main.slice.lively = false
	return true


## Key 6 and the tree nearest the dwarf ordered on the map, by its ground block (as a click on its
## cell picks), then its marker in 3D.
func _order_tree() -> bool:
	var foot := Vector3.INF
	for o in main.sim.objects():
		if o.kind == "tree" and int(o.position.y) == LEVEL and (foot == Vector3.INF \
				or o.position.distance_to(main.sim.dwarf_position(0)) < foot.distance_to(main.sim.dwarf_position(0))):
			foot = o.position
	if foot == Vector3.INF:
		return kit.fail("felling shots: no tree left on level %d" % LEVEL)
	main.set_view_2d(false)
	main.rig.position = foot
	main.rig.set_zoom(8.0)
	await kit.seconds(0.6)
	if not await kit.pick_tool("fell"):
		return false
	var tree := Vector3i(floori(foot.x), LEVEL, floori(foot.z))
	if (await kit.order_on_map(tree + Vector3i.DOWN)).is_empty():
		return false
	print("fell_order tree=%s message='%s'" % [tree, main.message.text])
	if not tree in main.sim.designated_blocks():
		return kit.fail("felling shots: the map click under %s ordered nothing (%s)" % [
			tree, main.message.text])
	await kit.park_mouse()
	await kit.shot("47e_fell_queued_3d")
	return kit.crowns_agree("felling shots, a tree ordered")


## Sped up until the dwarf chops with his next hit near, then in slow motion until a hit has
## landed and CHIPS_AGE game seconds more (its chips in the air), then time stopped; false after
## `limit` real seconds.
func _just_hit(limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while main.sim.dwarf_activity(0) != "digging" or main.sim.dwarf_next_hit_in(0) > 0.45:
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = ShotKit.BURST_SLOW
	var before: Dictionary = kit.last_hit
	while is_same(kit.last_hit, before):
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	var since := 0.0
	while since < CHIPS_AGE:
		await kit.node.get_tree().process_frame
		since += kit.node.get_process_delta_time()
	Engine.time_scale = 0.0
	return true


## The dwarf's next hit, on `tree`, is at most LEAD game seconds away.
func _hit_due(tree: Vector3i) -> bool:
	var left: float = main.sim.dwarf_next_hit_in(0)
	return kit.last_hit.get("target") == tree and left >= 0.0 and left <= LEAD


## Whether `cell` lies within PILE's rectangle (x, z).
func _on_pile(cell: Vector3i) -> bool:
	return cell.x >= PILE[0].x and cell.x <= PILE[1].x and cell.z >= PILE[0].y and cell.z <= PILE[1].y


## The cursor over the help text, as kit.park_mouse, without waiting on game time (it may be
## stopped).
func _park() -> void:
	var at := Vector2(24, 20)
	Input.warp_mouse(at)
	var ev := InputEventMouseMotion.new()
	ev.position = at
	ev.global_position = at
	Input.parse_input_event(ev)


## `n` frames drawn (time may be stopped).
func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame


## Where cell `c` (x, z) of the map is on screen: its centre.
func _cell_on_screen(c: Vector2i) -> Vector2:
	var local: Vector2 = (Vector2(c) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	return main.slice.get_global_transform_with_canvas() * local


## Presses (`down`) or releases the left button at `pos`, as the mouse does.
func _press(pos: Vector2, down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	ev.position = pos
	ev.global_position = pos
	Input.parse_input_event(ev)


## Waits, the game sped up, until no order is left; false after `limit` real seconds.
func _until_done(limit: float) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > limit * 1000.0:
			Engine.time_scale = 1.0
			return false
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true


## The map camera on cell coordinates `at` (x, z; cell centres at .5), at `zoom`.
func _look_at(at: Vector2, zoom: float) -> void:
	main.map_camera.position = at * main.slice.cell_size()
	main.map_camera.set_zoom_level(zoom)
