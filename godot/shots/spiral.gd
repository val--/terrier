extends RefCounted
## Shots 62 and 63, a spiral stair ordered by a drag of the spiral tool (key 8); `--spiral-only`
## runs it alone (in no other run), set up as stair.gd (seed 42, one dwarf, on his level LEVEL),
## whose helpers it borrows. A spiral down of LEVELS levels from FROM, dragged WAY: its preview
## mid-drag on the map (62a: `▼` on the ramps, `#` on the landings, each column's nearest step with
## its level offset) and in 3D (62b: wedges and landing boxes), dropped; dragged again on the map
## and released: queued on the map (62c) and in 3D (62d); fails unless the HUD said "Spiral down: N
## levels" and "Spiral down ordered: N levels" and N ramps are queued. All dug (fails unless every
## ramp rises as ordered): in 3D from above, the level cut at its last landing (63a: the last turn,
## the last ramp going on down) and its middle (63b), the map at its middle (63c); a dig down on the
## meadow past its top makes the dwarf walk up it: caught mid-spiral, time stopped, in 3D and on the
## map (63d, 63e); fails unless his feet are on the ground he walks.

const ShotKit := preload("res://shots/kit.gd")
const Stair := preload("res://shots/stair.gd")
const FAST := 4.0
const LEVEL := 7
## Down to level 1 (the bedrock under it), on the meadow. Not every start the sim takes whole
## will do: the unknown reads as rock, and a hidden cavern under the spiral fails its lower steps
## when dug (from (18, 6, 14) north, the fourth ramp finds one). This one is dug whole.
const LEVELS := 6
const FROM := Vector3i(22, LEVEL - 1, 14)
const WAY := Vector3i(0, 0, -1)

var kit: ShotKit
var main: Node3D
var stair: Stair


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	stair = Stair.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("spiral shots: made for seed 42, not %d" % main.sim.seed)
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.legend_on = false
	main._layout_hud()
	main.rig.follow = null
	main.sim.set_view_level(LEVEL)
	await kit.park_mouse()
	if not await kit.pick_tool(KEY_8):
		return false
	var label: String = main.tools.get_child(7).get_child(0).text
	if label != "8 Spiral down":
		return kit.fail("spiral shots: the tool bar says '%s'" % label)
	var down := _start()
	if down.is_empty():
		return kit.fail("spiral shots: the sim does not take the spiral from %s whole" % FROM)
	print("spiral_down from=%s to=%s levels=%d centre=%s" % [down.from, down.to, down.levels,
		down.centre])
	return await _preview(down) and await _order(down) and await _dig(down) and await _walk(down)


## The spiral from FROM: {from, to, levels, check, centre (its pillar's top)}; empty unless the
## sim takes it whole.
func _start() -> Dictionary:
	var to: Vector3i = FROM + WAY * (LEVELS - 1)
	var check: Dictionary = main.sim.check_stair(FROM, to)
	if check.get("given", 0) != 2 * LEVELS - 1 or check.has("stop"):
		return {}
	var pillar: Vector3i = FROM + Vector3i(-WAY.z, 0, WAY.x)  # a quarter turn clockwise
	return {"from": FROM, "to": to, "levels": LEVELS, "check": check,
		"centre": Vector3(pillar) + Vector3(0.5, 1.0, 0.5)}


## The drag on the map, then in 3D with the level cut on: shot mid-drag, dropped.
func _preview(down: Dictionary) -> bool:
	main.set_view_2d(true)
	stair._look_at(Vector2(down.centre.x, down.centre.z), 4.0)
	await kit.seconds(0.3)
	stair._press(stair._cell_on_screen(down.from), true)
	await kit.seconds(0.2)
	kit.hover(stair._cell_on_screen(down.to))
	await kit.seconds(0.3)
	var say: String = main.message.text
	print("spiral_preview_map say='%s'" % say)
	if not say.begins_with("Spiral down: %d levels, to level " % down.levels):
		return kit.fail("spiral shots: the map drag's HUD says '%s'" % say)
	await kit.shot("62a_spiral_down_drag_map")
	if not await stair._drop(KEY_8, stair._cell_on_screen(down.to), "62a"):
		return false
	main.set_view_2d(false)
	main.set_level_cut(true)
	# A cell and a half nearer than its middle (the level cut sets the height): its foot clears the
	# tool bar.
	var basis: Basis = main.rig.global_basis
	var nearer := Vector3(basis.z.x, 0, basis.z.z).normalized() * 1.5
	main.rig.position = stair._middle(down.check.steps) + Vector3(0, 2, 0) + nearer
	main.rig.set_zoom(12.0)
	await kit.seconds(1.0)
	var a: Dictionary = stair._block_on_screen(down.from)
	# The end: the centre of its top, on the press plane (main._drag_end).
	var b: Vector2 = main.camera.unproject_position(Vector3(down.to) + Vector3(0.5, 1.0, 0.5))
	if a.is_empty() or not main.pick_at(b).hit:
		return kit.fail("spiral shots: the drag's start or end is not in sight in 3D")
	stair._press(a.screen, true)
	await kit.seconds(0.2)
	kit.hover(b)
	await kit.seconds(0.4)
	var shown: int = main._stair_preview.get_child_count()
	print("spiral_preview_3d say='%s' shown=%d" % [main.message.text, shown])
	if shown != 2 * down.levels - 1:
		return kit.fail("spiral shots: %d wedges and boxes in 3D, not %d" % [shown, 2 * down.levels - 1])
	await kit.shot("62b_spiral_down_drag_3d")
	return await stair._drop(KEY_8, b, "62b")


## The drag on the map, released: every level queued.
func _order(down: Dictionary) -> bool:
	main.set_view_2d(true)
	stair._look_at(Vector2(down.centre.x, down.centre.z), 4.0)
	await kit.seconds(0.3)
	stair._press(stair._cell_on_screen(down.from), true)
	await kit.seconds(0.2)
	kit.hover(stair._cell_on_screen(down.to))
	await kit.seconds(0.3)
	stair._press(stair._cell_on_screen(down.to), false)
	await kit.seconds(0.3)
	var said: String = main.message.text
	var ramps: int = main.sim.order_marks().filter(func(m): return m.carve).size()
	print("spiral_ordered say='%s' ramps=%d orders=%d" % [said, ramps,
		main.sim.designated_blocks().size()])
	if ramps != down.levels or not said.begins_with("Spiral down ordered: %d levels" % down.levels):
		return kit.fail("spiral shots: %d ramps ordered of %d ('%s')" % [ramps, down.levels, said])
	await kit.park_mouse()
	await kit.shot("62c_spiral_queued_map")
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.position = down.centre + Vector3(0, 2, 0)
	main.rig.set_zoom(12.0)
	await kit.seconds(1.0)
	await kit.shot("62d_spiral_queued_3d")
	return true


## Everything dug, then the spiral from above with the level cut at its last landing (on the last
## ramp's level the ramp is a pit, hidden by its walls) and its middle.
func _dig(down: Dictionary) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 180000:
			Engine.time_scale = 1.0
			return kit.fail("spiral shots: orders left after 180 s: %s, the dwarf at %s" % [
				main.sim.designated_blocks(), main.sim.dwarf_cell(0)])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	var steps: Array = down.check.steps
	var rises: Array = down.check.rises
	for i in steps.size():
		if rises[i] != Vector3i.ZERO and main.sim.ramp_at(steps[i]) != rises[i]:
			return kit.fail("spiral shots: %s is not a ramp rising %s" % [steps[i], rises[i]])
	print("spiral_done levels=%d dwarf=%s" % [down.levels, main.sim.dwarf_cell(0)])
	var middle: int = steps[steps.size() / 2].y
	main.set_view_2d(false)
	main.set_level_cut(true)
	main.rig.set_zoom(10.0)
	for shot in [["63a_spiral_done_bottom_3d", steps[-2].y], ["63b_spiral_done_middle_3d", middle]]:
		main.sim.set_view_level(shot[1])
		main._on_level_changed()
		main.rig.position = Vector3(down.centre.x, shot[1] + 1, down.centre.z)
		await kit.seconds(1.2)
		await kit.shot(shot[0])
	main.set_view_2d(true)
	stair._look_at(Vector2(down.centre.x, down.centre.z), 4.0)
	await stair._frames(5)
	await kit.shot("63c_spiral_done_middle_map")
	return true


## A dig down on the meadow past the spiral's top: the dwarf walks up it, caught mid-spiral.
func _walk(down: Dictionary) -> bool:
	var steps: Array = down.check.steps
	var away: Vector3i = down.check.rises[0]  # behind the top: the way the first ramp rises
	var given := false
	main.sim.set_tool(3)
	for k in range(3, 8):
		if main.sim.order(steps[0] + away * k, Vector3i.ZERO).is_empty():
			given = true
			break
	if not given:
		return kit.fail("spiral shots: no dig down past the spiral's top")
	var middle := steps.slice(3, steps.size() - 3)
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	var from: Vector3i = main.sim.dwarf_cell(0)
	while not (main.sim.dwarf_cell(0) in middle and main.sim.dwarf_cell(0) != from):
		if Time.get_ticks_msec() - start > 30000:
			Engine.time_scale = 1.0
			return kit.fail("spiral shots: the dwarf did not walk up the spiral (at %s)" % [
				main.sim.dwarf_cell(0)])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 0.0
	var at: Vector3i = main.sim.dwarf_cell(0)
	var feet: Vector3 = main.sim.dwarf_position(0)
	var ground: float = main.sim.ground_height(feet.x, feet.z, feet.y)
	print("spiral_walking from=%s at=%s feet=%s ground=%.3f move=%s" % [from, at, feet, ground,
		main.sim.dwarf_move(0).kind])
	if absf(feet.y - ground) > 0.02:
		return kit.fail("spiral shots: his feet are %.2f off the ground" % (feet.y - ground))
	await stair._at_level(at, "63d_spiral_walk_up_3d", "63e_spiral_walk_up_map")
	Engine.time_scale = 1.0
	await kit.seconds(0.2)
	return true
