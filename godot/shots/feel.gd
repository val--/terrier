extends RefCounted
## Shots 16 and 17, the dig effects (dig_feel.gd) as bursts of consecutive frames (see `run`).

const ShotKit := preload("res://shots/kit.gd")

## Seed 42: the foot of the mountain's west face (x, z).
const FOOT := Vector2(22.0, 22.5)
## How far from the dwarf the block dug on the map may be, in cells.
const NEAR := 12

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


## Dig effects (dig_feel.gd), as bursts of consecutive frames ShotKit.BURST_DT of game time apart, in
## slow motion: on a rock (5 hits), a hit from the game camera (default zoom), then a hit and the break
## close up (4 m view); on a second block, the break from the game camera; then on the 2D map, the
## last hit and the break of a third block. Each burst is saved as crops around the struck face
## (`feel/<name>_NN.png`) and a contact sheet (`<name>_sheet.png`: left to right, top to bottom,
## the first frame showing an impact framed in orange). Checks that the camera ends where it was,
## with no shake offset left, and that the debris is gone a second later. False after failing.
func run() -> bool:
	DirAccess.make_dir_recursive_absolute(kit.out_dir.path_join("feel"))
	kit.track_impacts()
	main.camera.near = 0.1
	main.rig.set_zoom(22.0)
	main.rig.position = main.dwarf.position
	await kit.park_mouse()
	var dwarf_at: Vector3 = main.dwarf.position
	var near := func(h): return dwarf_at.distance_to(Vector3(h.block) + Vector3.ONE * 0.5)
	var is_rock := func(h): return h.dig_error.is_empty() and not h.waits and h.kind == "Rock"
	var rock := kit.find_block(is_rock, near)
	if rock.is_empty():  # run alone, he is still out on the meadow: the mountain's foot
		main.rig.position = Vector3(FOOT.x, dwarf_at.y, FOOT.y)
		await kit.seconds(0.2)
		rock = kit.find_block(is_rock, near)
	if rock.is_empty():
		return kit.fail("feel shots: no diggable rock near the dwarf")
	var first: Dictionary = await _order_and_frame(rock.block, main.rig.ZOOM_DEFAULT)
	if first.is_empty():
		return false
	if first.hits_needed < 5:
		return kit.fail("feel shots: rock takes %d hits, the bursts need 5" % first.hits_needed)
	if not await kit.burst("16a_feel_hit_game", rock.block, 3, 0.1, 27, 360):
		return false
	var face_at: Vector3 = Vector3(rock.block) + Vector3.ONE * 0.5 + Vector3(first.face) * 0.5
	main.rig.position = face_at
	main.camera.size = 4.0  # under the player's zoom limit, for detail
	if not await kit.burst("16b_feel_hit_close", rock.block, 4, 0.1, 27, 640):
		return false
	if not await kit.burst("16c_feel_break_close", rock.block, 5, 0.1, 33, 640):
		return false
	Engine.time_scale = 1.0
	await kit.seconds(1.0)
	if not _check_feel_settled(face_at):
		return false

	main.rig.set_zoom(22.0)
	main.rig.position = main.dwarf.position
	await kit.seconds(0.4)
	dwarf_at = main.dwarf.position
	var other := kit.find_block(func(h): return h.dig_error.is_empty() and not h.waits, near)
	if other.is_empty():
		return kit.fail("feel shots: no second diggable block")
	var hit1: Dictionary = await _order_and_frame(other.block, main.rig.ZOOM_DEFAULT)
	if hit1.is_empty():
		return false
	if not await kit.burst("16d_feel_break_game", other.block, hit1.hits_needed, 0.1, 33, 360):
		return false
	Engine.time_scale = 1.0
	await kit.seconds(1.0)
	if not _check_feel_settled(main.rig.position):
		return false
	return await _feel_map_shots()


## The 2D map's acknowledgment: the hit before the break and the break of a block on the dwarf's
## level, one burst at 30 frames per game second.
func _feel_map_shots() -> bool:
	main.set_view_2d(not main.view_2d)
	await kit.seconds(0.3)
	if not main.view_2d:
		return kit.fail("feel shots: the map alone is not shown")
	var cs: float = main.slice.cell_size()
	var dwarf_cell: Vector3i = main.sim.dwarf_cell(0)
	main.sim.set_view_level(dwarf_cell.y)
	var size: Vector3i = main.sim.world_size()
	var target := {}
	var best := INF
	for z in range(maxi(0, dwarf_cell.z - NEAR), mini(size.z, dwarf_cell.z + NEAR + 1)):
		for x in range(maxi(0, dwarf_cell.x - NEAR), mini(size.x, dwarf_cell.x + NEAR + 1)):
			var hit: Dictionary = main.slice.pick((Vector2(x, z) + Vector2(0.5, 0.5)) * cs)
			# A wall or floor, not grass if possible (two hits leave no hit before the break).
			var d := Vector2(x - dwarf_cell.x, z - dwarf_cell.z).length() \
				+ (0.0 if hit.get("depth", 9) <= 1 else 50.0) + (20.0 if hit.get("kind") == "Grass" else 0.0)
			if hit.hit and hit.dig_error.is_empty() and not hit.waits and d < best:
				best = d
				target = hit
	if target.is_empty():
		return kit.fail("feel shots: no diggable cell near the dwarf on the map")
	var local := (Vector2(target.cell) + Vector2(0.5, 0.5)) * cs
	main.map_camera.position = local
	main.map_camera.set_zoom_level(5.0)
	await kit.seconds(0.3)
	var screen: Vector2 = main.slice.get_global_transform_with_canvas() * local
	var error: String = main.sim.order_dig(target.block)
	if not error.is_empty():
		return kit.fail("feel shots: map dig refused: " + error)
	main._refresh_markers()
	print("shots: feel map target %s (%s, depth %d)" % [target.block, target.kind, target.depth])
	var needed := 0
	var start := Time.get_ticks_msec()
	while kit.last_hit.get("target") != target.block:
		if Time.get_ticks_msec() - start > 60000:
			return kit.fail("feel shots: no hit on the map target")
		await kit.node.get_tree().process_frame
	needed = kit.last_hit.hits_needed
	var crop := Rect2i(Vector2i(screen) - Vector2i(120, 90), Vector2i(240, 180))
	Engine.time_scale = ShotKit.BURST_SLOW
	# The hit before the break, then the break; only the break if the first hit was that one.
	var from_hit := needed - 1 if needed >= 3 else needed
	var ok := await kit.burst("17_feel_map", target.block, from_hit, 0.1, 36, 0, 1.0 / 30.0, crop)
	Engine.time_scale = 1.0
	if not ok:
		return false
	main.set_view_2d(not main.view_2d)
	await kit.seconds(0.3)
	return true


## Orders a dig on `block` (as a click does, markers included), waits for its first hit, then
## switches to slow motion (ShotKit.BURST_SLOW) and turns and zooms the camera (orthographic, `zoom` m
## tall) onto the struck face, from a side that sees it. Returns that first hit's event, or {}
## after failing.
func _order_and_frame(block: Vector3i, zoom: float) -> Dictionary:
	var error: String = main.sim.order_dig(block)
	if not error.is_empty():
		kit.fail("feel shots: dig refused: " + error)
		return {}
	main._refresh_markers()
	var start := Time.get_ticks_msec()
	while kit.last_hit.get("target") != block:
		if Time.get_ticks_msec() - start > 60000:
			kit.fail("feel shots: no hit on %s" % block)
			return {}
		main.rig.position = main.dwarf.position
		await kit.node.get_tree().process_frame
	var first := kit.last_hit.duplicate()
	Engine.time_scale = ShotKit.BURST_SLOW  # the next hits must not pass while the camera turns
	var n := Vector3(first.face)
	var face_at := Vector3(block) + Vector3.ONE * 0.5 + n * 0.5
	main.rig.position = face_at
	main.rig.set_zoom(zoom)
	# Of the four camera turns, the nearest whose view ray reaches the face with no terrain in front.
	var turn := 0
	for t in [0, 1, -1, 2]:
		var forward := Basis.from_euler(Vector3(deg_to_rad(main.rig.PITCH),
			main.rig.rotation.y + deg_to_rad(90.0 * t), 0)) * Vector3.FORWARD
		var seen: Dictionary = main.world.pick(face_at + n * 0.01 - forward * 60.0, forward)
		if seen.get("block") == block:
			turn = t
			break
	if turn != 0:
		main.rig.rotate_step(turn)
	await kit.seconds(0.35)
	print("shots: feel target %s (%s, %d hits), struck face %s, camera turned %d" % [
		block, first.kind, first.hits_needed, first.face, turn])
	return first


## No shake offset left, the rig where it was put, and the chips and dust gone.
func _check_feel_settled(rig_at: Vector3) -> bool:
	var cam: Camera3D = main.camera
	print("shots: after the effects, camera offset (%.4f, %.4f), rig moved %.4f, %d chips and %d puffs alive" % [
		cam.h_offset, cam.v_offset, main.rig.position.distance_to(rig_at),
		main.feel._chips.size(), main.feel._dust.size()])
	if cam.h_offset != 0.0 or cam.v_offset != 0.0 or not main.rig.position.is_equal_approx(rig_at):
		return kit.fail("feel shots: the camera did not come back after the shake")
	if not main.feel._chips.is_empty() or not main.feel._dust.is_empty():
		return kit.fail("feel shots: debris still alive a second after the last hit")
	return true
