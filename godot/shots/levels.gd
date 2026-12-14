extends RefCounted
## Shots 29a to 29l, the level cut, on the staircase and tunnel carve.gd made: L cuts the 3D view
## at the surface, PgDn one level into the ground (dark caps on every cut block), then the tunnel
## level with the dwarf in it. The tunnel floor is hovered and picked through the cut (dig down,
## tool 4), the level below shows the hole without the dwarf (above the cut), digging out the
## staircase's last ramp is refused as a trap, the 2D map shows the same level and a ramp
## preview, a ramp up is carved at the tunnel's end, follow mode takes the level along with the
## dwarf, and L brings the whole world back.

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
	if d == Vector3i.ZERO:
		return kit.fail("level shots: carve.gd left no staircase")
	var ground := top.y
	var tunnel := ground - 3
	main.rig.follow = null
	main.rig.set_zoom(14.0)
	main.rig.position = Vector3(top + d * 4) + Vector3(0.5, 0.5, 0.5)
	main.sim.set_view_level(ground)
	await kit.park_mouse()
	kit.key(KEY_L)
	await kit.seconds(1.0)
	if not main.world.level_mode() or not main.level_label.visible:
		return kit.fail("level shots: L did not turn the level cut on")
	if not "level cut" in main.help.text:
		return kit.fail("level shots: the help line does not show the level cut key")
	await kit.shot("29a_level_surface")

	kit.key(KEY_PAGEDOWN)
	await kit.seconds(1.0)
	if main.sim.view_level() != ground - 1:
		return kit.fail("level shots: PgDn did not lower the level in 3D")
	await kit.shot("29b_level_ground_caps")

	kit.key(KEY_PAGEDOWN)
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(1.2)
	if main.sim.view_level() != tunnel:
		return kit.fail("level shots: two PgDn did not reach the tunnel level")
	var cell: Vector3i = main.sim.dwarf_cell(0)
	print("shots: levels, dwarf at %s, shown: %s, rig height %.2f" % [cell, main.dwarf.visible, main.rig.position.y])
	if cell.y != tunnel or not main.dwarf.visible:
		return kit.fail("level shots: the dwarf is not shown in the tunnel")
	await kit.shot("29c_level_tunnel_dwarf")

	# The tunnel floor, picked through the rock the cut takes away, and dug down (tool 4).
	if not await kit.pick_tool(KEY_4):
		return false
	var floor_block: Vector3i = top + d * 5
	floor_block.y = tunnel - 1
	var pos: Vector2 = main.camera.unproject_position(Vector3(floor_block) + Vector3(0.5, 1.0, 0.5))
	kit.hover(pos)
	await kit.seconds(0.4)
	print("shots: levels, tunnel floor %s, hovered %s (%s)" % [floor_block, main.hover.get("block"), main.hover.get("dig_error")])
	if main.hover.get("block") != floor_block or not main.hover.dig_error.is_empty():
		return kit.fail("level shots: the tunnel floor cannot be hovered and dug down")
	await kit.shot("29d_hover_tunnel_floor")
	kit.click(pos)
	await kit.seconds(0.3)
	if not floor_block in main.sim.designated_blocks():
		return kit.fail("level shots: the click did not order the dig down (message: %s)" % main.message.text)
	if not await _wait_done("the dig down"):
		return false

	# One level down the hole's floor shows, and the dwarf, above the cut, does not.
	kit.key(KEY_PAGEDOWN)
	await kit.seconds(1.0)
	var below: Vector3i = floor_block + Vector3i.DOWN
	pos = main.camera.unproject_position(Vector3(below) + Vector3(0.5, 1.0, 0.5))
	kit.hover(pos)
	await kit.seconds(0.4)
	print("shots: levels, hole floor %s, hovered %s, dwarf shown: %s" % [below, main.hover.get("block"), main.dwarf.visible])
	if main.hover.get("block") != below:
		return kit.fail("level shots: the hole's floor cannot be hovered")
	if main.dwarf.visible:
		return kit.fail("level shots: the dwarf, above the cut, is still shown")
	await kit.shot("29e_level_below_hole")

	# Back on the tunnel level, digging out the staircase's last ramp would leave the dwarf in
	# the tunnel under a step he cannot climb: refused, with the reason.
	kit.key(KEY_PAGEUP)
	if not await kit.pick_tool(KEY_1):
		return false
	await kit.seconds(0.8)
	var last_ramp: Vector3i = top + d * 3
	last_ramp.y = tunnel
	pos = main.camera.unproject_position(Vector3(last_ramp) + Vector3(0.5, main.world.cut_height() - tunnel, 0.5) - Vector3(d) * 0.25)
	kit.hover(pos)
	await kit.seconds(0.4)
	print("shots: levels, last ramp %s, hovered %s (%s)" % [last_ramp, main.hover.get("block"), main.hover.get("dig_error")])
	if main.hover.get("block") != last_ramp:
		return kit.fail("level shots: the staircase's last ramp cannot be hovered")
	kit.click(pos)
	await kit.seconds(0.2)
	print("shots: levels, trap: %s" % main.message.text)
	if main.message.text != "Can't dig: a dwarf would be cut off from ground he can reach now":
		return kit.fail("level shots: the trap order was not refused with its reason")
	await kit.shot("29f_trap_refused")

	# The 2D map shows the same level, and a ramp tool previews its ramp there too (▲ / ▼).
	kit.key(KEY_TAB)
	await kit.seconds(0.3)
	main.map_camera.position = (Vector2(floor_block.x, floor_block.z) + Vector2(0.5, 0.5)) * main.slice.cell_size()
	main.map_camera.set_zoom_level(4.0)
	await kit.park_mouse()
	if main.sim.view_level() != tunnel:
		return kit.fail("level shots: the map does not show the 3D view's level")
	await kit.shot("29g_map_same_level")
	if not await kit.pick_tool(KEY_2):
		return false
	var tunnel_floor: Vector3i = top + d * 4  # the dwarf is further on
	tunnel_floor.y = tunnel - 1
	var local: Vector2 = (Vector2(tunnel_floor.x, tunnel_floor.z) + Vector2(0.5, 0.5) - Vector2(d.x, d.z) * 0.35) * main.slice.cell_size()
	pos = main.slice.get_global_transform_with_canvas() * local
	kit.hover(pos)
	await kit.seconds(0.4)
	print("shots: levels, map ramp preview on %s, rise %s (%s)" % [main.hover.get("block"), main.hover.get("order_rise"), main.hover.get("dig_error")])
	if main.hover.get("block") == tunnel_floor and not await kit.turn_ramp_to(-d, "level shots, map ramp"):
		return false
	if main.hover.get("block") != tunnel_floor or main.hover.get("order_rise") != -d:
		return kit.fail("level shots: the map does not preview the ramp")
	await kit.shot("29h_map_ramp_preview")
	kit.key(KEY_TAB)
	await kit.seconds(0.5)
	if main.sim.view_level() != tunnel or not main.world.level_mode():
		return kit.fail("level shots: back in 3D, the cut is not at the map's level")

	# A ramp up at the tunnel's end, in the cut wall: it rises away from the tunnel (the only side
	# to work from), and the block above it is cleared.
	if not await kit.pick_tool(KEY_3):
		return false
	var wall: Vector3i = top + d * (4 + 4)
	wall.y = tunnel
	main.rig.position = Vector3(wall - d * 2) + Vector3(0.5, main.rig.FOLLOW_OFFSET.y, 0.5)
	await kit.seconds(0.5)
	pos = main.camera.unproject_position(Vector3(wall) + Vector3(0.5, main.world.cut_height() - wall.y, 0.5) - Vector3(d) * 0.35)
	kit.hover(pos)
	await kit.seconds(0.4)
	print("shots: levels, ramp up on %s: hovered %s, rise %s (%s)" % [wall, main.hover.get("block"), main.hover.get("order_rise"), main.hover.get("dig_error")])
	if main.hover.get("block") == wall and not await kit.turn_ramp_to(d, "level shots, ramp up"):
		return false
	if main.hover.get("block") != wall or main.hover.get("order_rise") != d or not main.hover.dig_error.is_empty():
		return kit.fail("level shots: the tunnel's end wall does not take a ramp up rising away")
	await kit.shot("29i_ramp_up_preview")
	kit.click(pos)
	await kit.seconds(0.2)
	if not wall in main.sim.designated_blocks():
		return kit.fail("level shots: the click did not order the ramp up (message: %s)" % main.message.text)
	if not await _wait_done("the ramp up"):
		return false
	if main.sim.ramp_at(wall) != d:
		return kit.fail("level shots: %s is not a ramp rising %s" % [wall, d])
	await kit.park_mouse()
	await kit.shot("29j_ramp_up_carved")
	kit.key(KEY_PAGEUP)
	await kit.seconds(1.0)
	await kit.shot("29k_ramp_up_from_above")

	# Follow mode: the cut goes to the dwarf's level and stays with him.
	kit.key(KEY_F)
	await kit.seconds(0.8)
	print("shots: levels, follow: level %d, dwarf at %s" % [main.sim.view_level(), main.sim.dwarf_cell(0)])
	if main.sim.view_level() != main.sim.dwarf_cell(0).y:
		return kit.fail("level shots: in follow mode the level does not follow the dwarf")
	await kit.shot("29l_follow_level")
	kit.key(KEY_F)
	if not await kit.pick_tool(KEY_1):
		return false

	kit.key(KEY_L)
	await kit.seconds(0.5)
	if main.world.level_mode() or not main.dwarf.visible:
		return kit.fail("level shots: L did not bring the whole world back")
	return true


func _wait_done(what: String) -> bool:
	Engine.time_scale = FAST
	var start := Time.get_ticks_msec()
	while not main.sim.designated_blocks().is_empty():
		if Time.get_ticks_msec() - start > 90000:
			Engine.time_scale = 1.0
			return kit.fail("level shots: %s not done after 90 s (message: %s)" % [what, main.message.text])
		await kit.node.get_tree().process_frame
	Engine.time_scale = 1.0
	return true

