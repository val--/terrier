extends RefCounted
## Shots 98 (`--watching-only`, in no other run): on the meadow, free time on, dwarves with nothing to do while others chat
## and one or two fell trees: one who watches two who chat (98a, his head close up 98b), then one who watches the work
## (98c, 98d), and one who glances aside as he walks (98e, 98f). Fails if any is not seen, if his face is not turned to what he watches, if one watches what he cannot
## see, or if one with nothing to do watches all the time, or one who walks more than GLANCES of it, if a glance lasts too long, or
## if one looks at another as he runs, climbs or is on a ramp.

const Gestures := preload("res://gestures.gd")
const COUNT := 7
const LIMIT := 900.0
const STEP := 0.05
## How far his eyes may be from what he watches (degrees), once turned to it for TURNED seconds.
const OFF := 12.0
const TURNED := 1.2
## A tree to fell every so many seconds.
const FELLS := 12.0
const GLANCES := 0.4
const DwarfView := preload("res://dwarf_view.gd")

var kit
var main: Node3D
var _since := {}  # a dwarf's number -> [what he watches, since when]
var _measured := 0
var _glance := {}  # a dwarf's number -> how long he has glanced aside, walking


func _init(shot_kit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(COUNT)
	main.sim.set_free_time(true)
	main.sim.set_needs(false)
	main.add_dwarf_views()
	main.set_tool(main.tool_index("fell"))
	main.set_view_2d(false)
	main.set_level_cut(false)
	await kit.park_mouse()
	await kit.stop_time()
	for v in main.dwarves:
		v._rig.skeleton.modifier_callback_mode_process = Skeleton3D.MODIFIER_CALLBACK_MODE_PROCESS_MANUAL
	main.get_node("HUD").visible = false
	var eye := Camera3D.new()
	eye.fov = 30.0
	main.add_child(eye)
	var kinds := {"chat": "ab", "work": "cd", "glance": "ef"}
	var idle := 0
	var watching := 0
	var walked := 0
	var glanced := 0
	var t := 0.0
	while t < LIMIT and (not kinds.is_empty() or _measured < 40 or t < 120.0):
		if fmod(t, FELLS) < STEP:
			_fell()
		_keep_all_in_sight()
		kit.step(STEP)
		t += STEP
		if roundi(t / STEP) % 20 == 0:
			await main.get_tree().process_frame
		for v in main.dwarves:
			v._rig.skeleton.advance(STEP)
			if v._gestures.mood == Gestures.Mood.REST:
				idle += 1
				watching += int(v._watched >= 0)
			if v._greets_left <= 0.0 and v._gestures.mood == Gestures.Mood.NONE and not v._watches.is_empty() and v._activity != "walking":
				return kit.fail("watching shots: dwarf %d watches dwarf %d, %s" % [v.index, v._watched, v._activity])
			if v._activity == "walking" and v._gestures.mood == Gestures.Mood.NONE:
				walked += 1
				var glances: bool = not v._watches.is_empty()
				glanced += int(glances)
				_glance[v.index] = _glance.get(v.index, 0.0) + STEP if glances else 0.0
				if _glance[v.index] > DwarfView.GLANCE[1] + 0.2:
					return kit.fail("watching shots: dwarf %d walks on, his eyes on dwarf %d for %.1f s" % [v.index, v._watched, _glance[v.index]])
				if kinds.has("glance") and glances and absf(v._gestures._look.x) > 20.0:
					print("watching glance dwarf=%d at the %s of=%d t=%.0f turned=%.0f" % [v.index, v._watches, v._watched, t, v._gestures._look.x])
					kit.settle_effects()
					await _shoot(eye, v, "98e_glance", false)
					await _shoot(eye, v, "98f_glance_close", true)
					kinds.erase("glance")
			else:
				_glance[v.index] = 0.0
			var off := _off(v, t)
			if off < 0.0:
				continue
			_measured += 1
			if off > OFF:
				return kit.fail("watching shots: dwarf %d looks %.0f degrees off the %s of dwarf %d" % [v.index, off, v._watches, v._watched])
			if kinds.has(v._watches) and v._watches == v._doing(v._watched):
				var kind: String = v._watches
				print("watching %s dwarf=%d of=%d t=%.0f off=%.0f" % [kind, v.index, v._watched, t, off])
				kit.settle_effects()
				await _shoot(eye, v, "98%s_%s" % [kinds[kind][0], kind], false)
				await _shoot(eye, v, "98%s_%s_close" % [kinds[kind][1], kind], true)
				kinds.erase(kind)
	eye.queue_free()
	main.get_node("HUD").visible = true
	Engine.time_scale = 1.0
	var share := watching / maxf(idle, 1.0)
	print("watching measured=%d share=%.2f of %.0f s idle" % [_measured, share, idle * STEP])
	var glances := glanced / maxf(walked, 1.0)
	print("watching glances share=%.2f of %.0f s walked" % [glances, walked * STEP])
	if not kinds.is_empty():
		return kit.fail("watching shots: not seen in %.0f s: %s" % [LIMIT, kinds.keys()])
	if glances > GLANCES:
		return kit.fail("watching shots: they glance aside %.0f %% of their walks" % (100.0 * glances))
	if share > 0.9:
		return kit.fail("watching shots: they watch %.0f %% of the time" % (100.0 * share))
	return true


## How far `v`'s eyes are from what he has watched for TURNED seconds (degrees), -1 when he has not, or when it is
## further round than his head and eyes turn, or changed.
func _off(v: Node3D, t: float) -> float:
	var g = v._gestures
	if v._unseen or v._watches.is_empty() or g.mood != Gestures.Mood.REST:
		_since.erase(v.index)
		return -1.0
	var to: Vector2 = g._looks_to(0.0)
	var was: Array = _since.get(v.index, [-1, 0.0, to])
	if was[0] != v._watched or was[2].distance_to(to) > 3.0:
		_since[v.index] = [v._watched, t, to]
		return -1.0
	# A hand at his face holds his head back from it (Gestures.HEAD_AWAY).
	var held: bool = range(2).any(func(i): return g._with_head[i] * g._hold[i] > 0.1)
	if t - was[1] < TURNED or held or absf(to.x) > Gestures.HEAD_MOST.x + Gestures.EYES_MOST.x - 0.5:
		return -1.0
	return absf(to.x - g._look.x - g._eyes.x)


## The colony in the picture: who is out of it stands still (DwarfView.be_seen).
func _keep_all_in_sight() -> void:
	var middle := Vector3.ZERO
	for v in main.dwarves:
		middle += v.position / COUNT
	var far := 0.0
	for v in main.dwarves:
		far = maxf(far, middle.distance_to(v.position))
	main.rig.position = middle
	main.rig.set_zoom(2.5 * far + 10.0)


## Orders the nearest tree to a dwarf with nothing to do, a few steps from him.
func _fell() -> void:
	for v in main.dwarves:
		if v._gestures.mood != Gestures.Mood.REST:
			continue
		var trees: Array = main.sim.objects().filter(func(o): return o.kind == "tree")
		trees.sort_custom(func(m, n): return m.position.distance_to(v.position) < n.position.distance_to(v.position))
		for o in trees.slice(0, 40):
			if main.sim.order(Vector3i(o.position.floor()) + Vector3i.DOWN, Vector3i.ZERO).is_empty():
				return


## `v` and what he watches; or his face `close`, from before him.
func _shoot(eye: Camera3D, v: Node3D, named: String, close: bool) -> void:
	var head: Vector3 = v.global_position + Vector3.UP * 0.8
	var ahead: Vector3 = v.body.global_basis.z.normalized()
	if close:
		eye.look_at_from_position(head + ahead * 2.6 + Vector3.UP * 0.7, head)
	else:
		var other: Vector3 = main.sim.dwarf_position(v._watched) + Vector3.UP * 0.5
		var mid := (head + other) / 2.0
		var far := maxf(head.distance_to(other), 2.0)
		var side := (other - head).cross(Vector3.UP).normalized()
		if side.dot(ahead) < 0.0:
			side = -side
		eye.look_at_from_position(mid + side * far * 1.5 + Vector3.UP * (far * 0.7 + 0.6), mid)
	eye.make_current()
	await kit.frames(3)
	await kit.shot(named)
	main.rig.camera.make_current()  # the game's own: who is out of its sight stands still (DwarfView.be_seen)
