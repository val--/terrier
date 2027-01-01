extends RefCounted
## Shots 65a to 65c and the foot-slide check, on a new game of the seed-42 world with two
## dwarves, free time off: each sent to dig a rock block of the mountain's west face (pace.gd's
## setup), dwarf 1 made tired first, so dwarf 0 hurries there and dwarf 1 ambles (sim Pace).
## Game time stands still (Engine.time_scale 0) and the game is run by hand in fixed steps
## (`kit.step`), so the check sees the same walks whatever the frame rate. Per pace, how fast a
## planted foot moves over the ground against the pace's speed (0 = no sliding). Fails above
## SLIDE_LIMIT, and when a pace has under MIN_PLANTED of planted-foot time to measure. Three
## frames of the two walking, close up (65a to 65c).
##
## Then one dwarf's walk clip as he is drawn, gestures.gd's changes included (the check above reads the
## clip's pose): walking tired and under a stone, a planted foot stays where the clip has it (STRAY), no toe
## goes under the ground, and the tired one lifts his feet at most DRAGGED of the clip's height. Walking or
## running, he takes at most MOST_STEPS a second.
##
## Counted: flat steps only (a ramp or a climb lifts the feet, its clips are made on flat ground
## and foot_placement.gd puts them on the slope), the model turned to its facing (main.gd eases a
## turn: the body pivots over the planted foot), and from SETTLE after the clip or its rate
## changes (a cross-fade mixes two strides). A foot is planted when its ankle is within
## PLANTED_BAND of the lowest seen at that pace, as the build script measures the clip's ground
## speed; heights are taken in the body's own frame, the clip's.

const ShotKit := preload("res://shots/kit.gd")
const Pace := preload("res://shots/pace.gd")  # its FACE blocks, TIRED gauge and crop WIDTH
## Game seconds per step.
const STEP := 1.0 / 240.0
## Most game seconds the two walks may take.
const MOST := 20.0
const SLIDE_LIMIT := 0.25
const PLANTED_BAND := 0.008
const MIN_PLANTED := 0.5
## Model units (he is 0.95 tall), and a share of the clip's step height.
const STRAY := 0.003
const DRAGGED := 0.7
## Metres a second of a hurried walk (sim FAST_STEP_TICKS).
const HURRY := 2.0
const MOST_STEPS := 4.0
## Of the walk cycle, when the left foot is flat on the ground; and a corner, radians.
const SOLE_DOWN := 0.2
const CORNER := 0.6
## Points of the walk cycle looked at.
const POINTS := 24
## Radians: the model this close to its facing counts as turned.
const TURNED := 0.02
## The longest cross-fade (dwarf_view.gd's DIG_BLEND_OUT), in game seconds.
const SETTLE := 0.3
## Game seconds into the walks of the close-ups 65a, 65b, 65c.
const SHOTS_AT := [1.0, 1.6, 2.2]

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("feet shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(2)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	if main.world.level_mode():
		main.set_level_cut(false)
	main.set_tool(main.tool_index("dig"))
	main.set_view_2d(false)
	main.rig.follow = null
	await kit.park_mouse()
	if not main.dwarf.has_model():
		print("shots: no dwarf model, no foot-slide check")
		return true
	var gauges: Dictionary = main.sim.dwarf_needs(1)
	main.sim.set_dwarf_needs(1, 1.0, Pace.TIRED)
	main.rig.set_zoom(Pace.WIDTH)
	await kit.seconds(0.5)
	Engine.time_scale = 0.0
	var ok := await _walks() and await _heavy()
	Engine.time_scale = 1.0
	main.sim.set_dwarf_needs(1, gauges.hunger, gauges.sleep)
	return ok


## Orders the two digs and runs the game in steps until both walks end, measuring each dwarf's
## planted foot per pace. False after failing.
func _walks() -> bool:
	for block in Pace.FACE:
		var error: String = main.sim.order(block, Vector3i.ZERO)
		if not error.is_empty():
			return kit.fail("feet shots: dig at %s refused: %s" % [block, error])
	main.markers._refresh_markers()
	var samples := {"hurry": [], "walk": []}  # per pace: [ankle height, horizontal move]
	var speeds := {}
	var state := []  # per dwarf: {prev, clip, since, walked}
	for view in main.dwarves:
		state.append({"prev": [], "clip": [], "since": 0.0, "walked": false})
	var t := 0.0
	var shots := 0
	while range(state.size()).any(func(i): return not state[i].walked or main.sim.dwarf_activity(i) == "walking"):
		if t > MOST:
			return kit.fail("feet shots: the walks took over %.0f s" % MOST)
		kit.step(STEP)
		t += STEP
		for view in main.dwarves:
			_measure(view, state[view.index], samples, speeds)
		if shots < SHOTS_AT.size() and t >= SHOTS_AT[shots]:
			main.rig.position = (main.dwarves[0].position + main.dwarves[1].position) / 2.0 + Vector3(0, 0.6, 0)
			await kit.shot("65%s_feet_paces" % "abc"[shots])
			shots += 1
	print("shots: both walks done in %.2f game seconds" % t)
	var ok := true
	for pace in samples:
		ok = _judge(pace, samples[pace], speeds.get(pace, 0.0)) and ok
	if not ok:
		return kit.fail("feet shots: foot sliding (see above)")
	return true


## The tired and the laden step against the plain one, over one cycle. False after failing.
func _heavy() -> bool:
	var view = main.dwarves[1]
	var body = view._gestures
	var skel: Skeleton3D = body.get_skeleton()
	var bones: Array = ["R_Foot", "L_Foot", "R_ToeBase", "L_ToeBase"].map(func(b): return skel.find_bone(b))
	var drawn := []
	var note := func() -> void:  # read here: the skeleton drops its modifiers' poses after the frame
		drawn.assign(bones.map(func(b): return skel.get_bone_global_pose(b).origin))
	main.set_process(false)
	view.set_process(false)
	view._player.stop()  # and what was left of a cross-fade: time stands still
	body.modification_processed.connect(note)
	view._player.play("walk", 0.0)
	var cycle: float = view._player.current_animation_length
	var cycles := {}
	for how in ["plain", "tired", "laden"]:
		body.walking = true
		body.load = float(how == "laden")
		body.set_mood(body.Mood.TIRED if how == "tired" else body.Mood.NONE)
		for k in 60:
			body.advance(0.05)
		cycles[how] = []
		for k in POINTS:
			view._player.seek(cycle * k / POINTS, true)
			for i in 2:
				await main.get_tree().process_frame
			cycles[how].append(drawn.duplicate())
	body.modification_processed.disconnect(note)
	if not await _corner(view, skel, cycle):
		return false
	view._activity = ""  # the view plays its own clip again
	view.set_process(true)
	main.set_process(true)
	var floor_at := [INF, INF]  # the lowest ankle and toe of the plain walk
	for at in cycles.plain:
		for k in 4:
			floor_at[k / 2] = minf(floor_at[k / 2], at[k].y)
	var lifts := {}
	for how in cycles:
		var stray := 0.0
		var under := 0.0
		lifts[how] = 0.0
		for p in POINTS:
			for k in 2:
				var plain: Vector3 = cycles.plain[p][k]
				var at: Vector3 = cycles[how][p][k]
				if plain.y < floor_at[0] + PLANTED_BAND:
					stray = maxf(stray, at.distance_to(plain))
				lifts[how] = maxf(lifts[how], at.y - floor_at[0])
				under = maxf(under, floor_at[1] - cycles[how][p][k + 2].y)
		print("shots: %s step: planted foot %.4f off the clip's, ankle up %.3f, toe %.4f under" % [how, stray, lifts[how], under])
		if stray > STRAY or under > STRAY:
			return kit.fail("feet shots: a foot slides or sinks in the %s step" % how)
	var rates := {"walk": TerrierSim.walk_speed() / view._walk_speed, "run": HURRY / view._gait_speed.run}
	for clip in rates:
		var steps: float = 2.0 * rates[clip] / view._player.get_animation(clip).length
		print("shots: %s: %.1f steps a second" % [clip, steps])
		if steps > MOST_STEPS:
			return kit.fail("feet shots: a dwarf patters (%s)" % clip)
	if lifts.tired > DRAGGED * lifts.plain:
		return kit.fail("feet shots: the tired one does not drag his feet")
	return true


## His left foot down, he turns and goes on by hand: held (foot_placement.gd), it stays; not held, it goes
## along, or this checks nothing. False after failing.
func _corner(view: Node3D, skel: Skeleton3D, cycle: float) -> bool:
	var toe := skel.find_bone("L_ToeBase")
	var at := [Vector3.ZERO]
	var note := func() -> void: at[0] = skel.global_transform * skel.get_bone_global_pose(toe).origin
	view._feet.modification_processed.connect(note)
	view._feet.influence = 1.0
	view._player.seek(cycle * SOLE_DOWN, true)
	view._feet._slip = [Vector3.ZERO, Vector3.ZERO]  # left by the cycles gone through with time stopped
	view._feet._stepping = [false, false]
	var stood: Transform3D = view.transform
	var went := {}
	for holds in [false, true]:
		view.transform = stood
		view._feet.holds = holds
		for i in 2:
			await main.get_tree().process_frame
		var from: Vector3 = at[0]
		view.rotate_y(CORNER)
		view.position += stood.basis.z.normalized() * 0.08
		for i in 2:
			await main.get_tree().process_frame
		went[holds] = Vector2(at[0].x - from.x, at[0].z - from.z).length()
	view.transform = stood
	view._feet.modification_processed.disconnect(note)
	print("shots: corner: the planted foot goes %.3f m, %.3f m if not held" % [went[true], went[false]])
	if went[true] > 0.005 or went[false] < 0.02:
		return kit.fail("feet shots: a planted foot does not stay where it is as he turns")
	return true


## Adds this step's samples of `view`'s feet to `samples` when the step counts (see the top).
func _measure(view: Node3D, s: Dictionary, samples: Dictionary, speeds: Dictionary) -> void:
	var i: int = view.index
	var skel: Skeleton3D = view.find_children("*", "Skeleton3D", true, false)[0]
	var player: AnimationPlayer = view.find_children("*", "AnimationPlayer", true, false)[0]
	s.walked = s.walked or main.sim.dwarf_activity(i) == "walking"
	s.since += STEP
	var clip := [player.current_animation, player.get_playing_speed()]
	if clip != s.clip:
		s.clip = clip
		s.since = 0.0
	var at := []
	for bone in ["L_Foot", "R_Foot"]:
		at.append(skel.global_transform * skel.get_bone_global_pose(skel.find_bone(bone)).origin)
	var move: Dictionary = main.sim.dwarf_move(i)
	var facing: Vector3 = main.sim.dwarf_facing(i)
	var turned := absf(angle_difference(view.rotation.y, atan2(facing.x, facing.z)))
	if s.prev.size() == 2 and move.kind == "walk" and s.since >= SETTLE and turned < TURNED:
		var pace := "hurry" if move.hurry else "walk"
		var body: Transform3D = view.body.global_transform.affine_inverse()
		for k in 2:
			var d: Vector3 = at[k] - s.prev[k]
			samples[pace].append([(body * at[k]).y, Vector2(d.x, d.z).length()])
		speeds[pace] = 1.0 / move.seconds
	s.prev = at


## Prints the planted foot's speed over the ground at `pace` (moving at `speed`); false when it
## slides or there is too little to measure.
func _judge(pace: String, s: Array, speed: float) -> bool:
	if s.is_empty():
		print("shots: no counted %s steps to measure foot sliding" % pace)
		return false
	var lowest: float = s.map(func(x): return x[0]).min()
	var moved := 0.0
	var planted := 0.0
	for x in s:
		if x[0] < lowest + PLANTED_BAND:
			moved += x[1]
			planted += STEP
	print("shots: %s: a planted foot moves %.2f m/s over the ground at %.2f m/s (%d%%; %.2f s planted-foot time of %.2f s counted)" % [
		pace, moved / planted, speed, roundi(100.0 * moved / planted / speed), planted, s.size() * STEP])
	if planted < MIN_PLANTED:
		print("shots: too little planted-foot time at %s to measure sliding (%.2f s, %.2f s needed)" % [
			pace, planted, MIN_PLANTED])
		return false
	if moved / planted > SLIDE_LIMIT * speed:
		print("shots: the feet slide at %s" % pace)
		return false
	return true
