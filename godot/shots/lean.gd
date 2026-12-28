extends "res://shots/lamps.gd"
## Shots 97 (`--lean-only`, in no other run): in the fort of fort.gd dug on the seed-42 world, free time on, dwarves with their
## backs on its walls (dwarf_view.gd `_lean_on`), one alone (97a, from his side 97b) and one who chats (97c, 97d). Then the
## wall behind one is to be dug: he must be off it within OFF seconds, before it goes. Fails also if a
## back is ever on what an order is on, or on nothing.

const DWARVES := 8
const LIMIT := 900.0
const OFF := 1.5
const STEP := 0.05
## How far his back may be from square to it, looking at another (degrees).
const MOST_OFF := 25.0


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("lean shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(DWARVES):
		return false
	main.sim.set_free_time(true)
	await kit.stop_time()
	for v in main.dwarves:
		v._rig.skeleton.modifier_callback_mode_process = Skeleton3D.MODIFIER_CALLBACK_MODE_PROCESS_MANUAL
	main.get_node("HUD").visible = false
	var eye := Camera3D.new()
	eye.fov = 24.0
	main.add_child(eye)
	var kinds := {false: "ab", true: "cd"}
	var who: Node3D = null
	var t := 0.0
	while t < LIMIT and (not kinds.is_empty() or who == null):
		who = null
		if not _step():
			return false
		t += STEP
		if roundi(t / STEP) % 20 == 0:
			await main.get_tree().process_frame
		for v: Node3D in main.dwarves.filter(_leans):
			who = v
			var chats: bool = main.sim.dwarf_chat_partner(v.index) >= 0
			if kinds.has(chats):
				var named: String = "chats" if chats else "alone"
				kit.settle_effects()
				var off := rad_to_deg(angle_difference(v.body.global_rotation.y, atan2(-v._against.x, -v._against.z)))
				if absf(off) > MOST_OFF:
					return kit.fail("lean shots: dwarf %d has his side to %s, %.0f degrees off" % [v.index, v._against, off])
				print("lean %s dwarf=%d t=%.0f against=%s step=%s" % [named, v.index, t, v._against, v._step])
				await _shoot(eye, v, "97%s_%s" % [kinds[chats][0], named], 0.35)
				await _shoot(eye, v, "97%s_%s_side" % [kinds[chats][1], named], 1.45)
				kinds.erase(chats)
	if not kinds.is_empty() or who == null:
		return kit.fail("lean shots: not seen in %.0f s: %s" % [LIMIT, kinds])
	var wall: Vector3i = main.sim.dwarf_cell(who.index) + who._against
	var refused: String = main.sim.order(wall, Vector3i.ZERO)
	if not refused.is_empty():
		return kit.fail("lean shots: the wall at %s refused: %s" % [wall, refused])
	t = 0.0
	while who._gestures._rest > 0.05:
		if t > OFF or not main.sim.designated_blocks().has(wall):
			return kit.fail("lean shots: his back still on the wall to be dug after %.1f s" % t)
		if not _step():
			return false
		t += STEP
	print("lean off the wall to be dug in %.2f s" % t)
	eye.queue_free()
	main.get_node("HUD").visible = true
	Engine.time_scale = 1.0
	return true


func _leans(v: Node3D) -> bool:
	return v._against != Vector3i.ZERO and v._gestures.leans and v._gestures._rest > 0.98


## One step of the game by hand; false, the run failed, if a back is on what it must not be.
func _step() -> bool:
	kit.step(STEP)
	var orders: Array = main.sim.designated_blocks()
	for v in main.dwarves:
		v._rig.skeleton.advance(STEP)
		if v._gestures.leans:
			var on: Vector3i = main.sim.dwarf_cell(v.index) + v._against
			if orders.has(on) or main.world.backrest(main.sim.dwarf_cell(v.index), v._against) < 0.0:
				return kit.fail("lean shots: dwarf %d leans on %s" % [v.index, on])
	return true


## `v` from `aside` radians off straight before what he leans on.
func _shoot(eye: Camera3D, v: Node3D, named: String, aside: float) -> void:
	var out := Vector3(-v._against)
	var at := v.global_position + Vector3.UP * 0.5
	eye.look_at_from_position(at + out.rotated(Vector3.UP, aside) * 3.0 + Vector3.UP * 1.4, at)
	eye.make_current()
	await kit.frames(3)
	await kit.shot(named)
