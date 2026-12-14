extends RefCounted
## The cut style comparison, run last and only with `--cut-style-sheets=<dir>` (readability.gd
## shoots scene 1, the opening view): on the staircase and tunnel carve.gd and levels.gd made, at
## the default zoom and camera turn, each scene in every cut style, saved in that folder as
## `<scene>_<style>.png`. Scene 2: one level into the ground, with caps; 3: the tunnel level with
## the dwarf; 5: ramps at the cut (a hillside of natural ramps, on their level); then the rock over
## the tunnel is dug out, two levels of it, and 4b: from the surface, the shaft it leaves down to
## the tunnel floor and the hole dug in it (deep but narrow: the camera does not see its bottom,
## so B writes its depth over it); 4a: from the mountain, the meadow and a basin three and four
## levels down, for the depth fade.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var top: Vector3i = kit.stairs_top
	var d: Vector3i = kit.stairs_dir
	var ground := top.y
	var tunnel := ground - 3
	main.rig.follow = null
	main.rig.set_zoom(main.rig.ZOOM_DEFAULT)
	main.set_level_cut(true)

	await _scene("2_one_level_down", ground - 1, Vector3(top + d * 4))
	var dwarf_at: Vector3i = main.sim.dwarf_cell(0)
	if dwarf_at.y != tunnel:
		return kit.fail("cut styles: the dwarf is not in the tunnel (%s)" % dwarf_at)
	await _scene("3_tunnel_dwarf", tunnel, Vector3(dwarf_at))
	# The ramp with the most others on its level within two cells (a hillside), nearest the
	# opening view's centre among equals.
	var size: Vector3i = main.sim.world_size()
	var centre := Vector2(size.x / 2.0, size.z / 2.0)
	var ramps: Array = main.sim.ramps().map(func(r): return r.block)
	var ramp := Vector3i(-1, -1, -1)
	var best := -INF
	for b in ramps:
		var near := 0
		for o in ramps:
			if o.y == b.y and absi(o.x - b.x) <= 2 and absi(o.z - b.z) <= 2:
				near += 1
		var score: float = near - Vector2(b.x, b.z).distance_to(centre) / 100.0
		if score > best:
			best = score
			ramp = b
	if ramp.y < 0:
		return kit.fail("cut styles: no ramp in the world")
	await _scene("5_ramp_at_cut", ramp.y, Vector3(ramp))

	# The rock over the tunnel's four cells, from the top: the level under the staircase's top,
	# dug from the surface (where the ground is lower it is open already), then the one above the
	# tunnel.
	for y in [tunnel + 2, tunnel + 1]:
		for i in range(4, 8):
			var block: Vector3i = top + d * i
			block.y = y
			var error: String = main.sim.order_dig(block)
			if error == "nothing to dig there":
				continue  # the ground is lower there: already open
			if not error.is_empty():
				return kit.fail("cut styles: digging %s over the tunnel refused: %s" % [block, error])
		if not await _wait_done():
			return false
	await _scene("4b_dug_shaft", ground, Vector3(top + d * 5))
	# Deeper drops than a dig makes in a shot run: from the mountain, three levels over the
	# spawn's ground, at the opening view's centre, the meadow three levels down and the basin in
	# it four.
	await _scene("4a_drop_from_mountain", kit.spawn_level + 3, Vector3(size.x / 2.0 - 0.5, 0, size.z / 2.0 - 0.5))
	return true


## Level `level`, the view centred on `at` (its x and z; the height follows the level), shot in
## every style.
func _scene(name: String, level: int, at: Vector3) -> void:
	main.step_level(level - main.sim.view_level())
	main.rig.position.x = at.x + 0.5
	main.rig.position.z = at.z + 0.5
	await kit.park_mouse()
	await kit.seconds(1.5)
	main.message.modulate.a = 0.0
	print("shots: cut styles, %s: level %d, view centre %s, level line: %s" % [
		name, level, main.rig.position, main.level_label.text])
	await kit.cut_style_shots(kit.style_dir, name)


func _wait_done() -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 180000:
			Engine.time_scale = 1.0
			return kit.fail("cut styles: the digs over the tunnel not done after 180 s (%s)" % main.message.text)
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true
