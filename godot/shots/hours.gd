extends RefCounted
## Shots 126 (`--hours-only`, in no other run): the day and the night (daylight.gd), on the meadow and through a dwarf's eyes: dawn, noon, evening and night. Fails unless the hour goes on
## with the game, the ground goes from day to night without a jump and is only just seen at night, and the dwarves out of doors have their lamps lit
## at night and out by day, and the wind carries pollen in the afternoon and leaves in the evening, at no other time and never under the ground.

const ShotKit := preload("res://shots/kit.gd")
const Daylight := preload("res://daylight.gd")
const MOMENTS := [["dawn", 6.3], ["noon", 12.0], ["evening", 19.2], ["night", 23.0]]
## The most the ground's brightness (0 to 1) may change in a quarter of an hour, and what it is at night, of noon's.
const JUMP := 0.15
const NIGHT := Vector2(0.02, 0.2)

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(4)
	main.add_dwarf_views()
	main.set_view_2d(false)
	main.set_level_cut(false)
	await kit.park_mouse()
	await kit.step_for(6.0)
	main.daylight.held = -1.0  # as in a game
	var before: float = main.sim.hour()
	await kit.step_for(20.0)
	if absf(main.sim.hour() - before - 20.0 / 900.0 * 24.0) > 0.05:
		return kit.fail("hours: from %.2f to %.2f in 20 seconds" % [before, main.sim.hour()])
	await kit.frames(2)
	if not main.sky_clock._name.text.begins_with("Day 1 · Morning") or main.daylight.share.g > 0.95:
		return kit.fail("hours: not told, or not shown: %s, light %s" % [main.sky_clock._name.text, main.daylight.share])
	main.rig.follow = null
	main.rig.position = main.dwarves[0].position
	for one in MOMENTS:
		main.daylight.held = one[1]
		main.rig.set_zoom(14.0)
		for i in 16:
			kit.step(0.05)
		await kit.frames(3)
		await kit.shot("126_%s" % one[0])
		var out: Array = main.dwarves.filter(func(d): return main.world.is_outdoors(d.position))
		var lit: Array = out.filter(func(d): return d.lamp_lit())
		print("hours %s outdoors=%d lit=%d" % [one[0], out.size(), lit.size()])
		if out.is_empty() or lit.size() != (out.size() if one[0] == "night" else 0) and one[0] in ["noon", "night"]:
			return kit.fail("hours: %d lamps lit of %d at %s" % [lit.size(), out.size(), one[0]])
	if not await _in_the_wind():
		return false
	main.pick_dwarf(0)
	for one in MOMENTS:
		main.daylight.held = one[1]
		for i in 4:
			kit.step(0.05)
		await kit.frames(4)
		await kit.shot("126_eyes_%s" % one[0])
	main.eye.closed.emit()
	return await _sweep()


func _in_the_wind() -> bool:
	for one in [[12.0, false, false], [16.3, true, false], [19.2, true, true], [23.0, false, false]]:
		main.daylight.held = one[0]
		await kit.frames(2)
		var sky: Daylight = main.daylight
		if sky._pollen.visible != one[1] or sky._leaves.visible != one[2]:
			return kit.fail("hours: at %s, pollen %s, leaves %s" % [one[0], sky._pollen.visible, sky._leaves.visible])
		if one[2] and sky._leaves.multimesh.instance_count == 0:
			return kit.fail("hours: no tree has leaves to lose")
	main.set_level_cut(true)
	main.sim.set_view_level(main.sim.level_zero() - 2)
	main.daylight.held = 19.2
	await kit.frames(2)
	if main.daylight._pollen.visible or main.daylight._leaves.visible:
		return kit.fail("hours: leaves or pollen under the ground")
	main.set_level_cut(false)
	return true


## The ground's light all round the clock, the lamps out, far from the dwarves.
func _sweep() -> bool:
	main.set_lamplight(false)
	for cut in [false, true]:
		main.set_level_cut(cut)
		if cut:
			main.sim.set_view_level(int(main.dwarves[0].position.y + 0.5))
		var seen := []
		for q in 97:
			main.daylight.held = q * 0.25 if q < 96 else 23.99
			await kit.frames(2)
			seen.append(_light())
		var noon: float = seen[48]
		var most := 0.0
		for q in 96:
			most = maxf(most, absf(seen[q + 1] - seen[q]))
		print("hours cut=%s noon=%.2f night=%.2f most=%.3f" % [cut, noon, seen[0], most])
		if most > JUMP:
			return kit.fail("hours: the light jumps by %.3f" % most)
		if seen[0] < NIGHT.x * noon or seen[0] > NIGHT.y * noon:
			return kit.fail("hours: %.2f at night, %.2f at noon" % [seen[0], noon])
	main.set_lamplight(true)
	return true


## The mean brightness of the middle of the screen.
func _light() -> float:
	var seen: Image = kit.node.get_viewport().get_texture().get_image()
	var part := seen.get_region(Rect2i(seen.get_size() / 4, seen.get_size() / 2))
	part.convert(Image.FORMAT_RGB8)
	part.resize(1, 1, Image.INTERPOLATE_TRILINEAR)
	part.resize(1, 1)
	var one := part.get_pixel(0, 0)
	return one.get_luminance()
