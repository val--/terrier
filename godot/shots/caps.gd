extends RefCounted
## No shot (`--caps-only`, in no other run): the caps of the levels left, kept and put back (view3d/cut_caps.rs `turn_cut`), are those a view made
## anew builds, and so are the hills' tops: after a dig on a level left, a ramp previewed on it, an older save loaded, rock put under the
## world, a world of another size. Fails too when nothing kept was put back, or nothing changed on the level come back to.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var sim: TerrierSim = main.sim
	sim.set_dwarf_count(8)  # a new game
	sim.set_free_time(false)
	main.add_dwarf_views()
	main.rig.follow = null
	main.set_level_cut(true)
	Engine.time_scale = 0.0  # the digs below are stepped by hand
	await kit.frames(3)
	var top := sim.dwarf_cell(0).y
	var floor_at := sim.dwarf_cell(0) + Vector3i.DOWN
	var under := top - 1
	if not _round("as the game starts", top):
		return false

	# Digs on a level that is not shown.
	var was := _show(under)
	_show(top)
	sim.set_tool(main.tool_index("dig_down"))
	var said: Dictionary = sim.order_area(floor_at + Vector3i(-3, 0, -3), floor_at + Vector3i(3, 0, 3))
	if not said.ok or not _dig(12):
		return kit.fail("kept caps: nothing dug: %s" % said.text)
	if not _comes_back("dug meanwhile", under, was) or not _round("dug", top):
		return false

	# A ramp previewed on the level left, gone when it is shown again.
	was = _show(under)
	var previewed := was
	for aside in range(4, 12):  # the first one that can be laid
		main.world.set_ramp_preview(true, floor_at + Vector3i(aside, 0, 0), Vector3i.RIGHT)
		previewed = _show(under)
		if _changed(was, previewed) > 0:
			break
	if _changed(was, previewed) == 0:
		return kit.fail("kept caps: no ramp previewed shows")
	_show(top)
	main.world.set_ramp_preview(false, Vector3i.ZERO, Vector3i.ZERO)
	if not _comes_back("a ramp previewed, then not", under, previewed):
		return false

	# Another world, shown on the levels kept of this one.
	var file := OS.get_user_data_dir().path_join("caps_check.save")
	var failed: String = sim.save_game(file, Vector3i(floor_at.x, top, floor_at.z))
	if not failed.is_empty() or not _dig(12):
		return kit.fail("kept caps: not saved, or nothing dug since: %s" % failed)
	was = _show(under)
	_show(top)
	failed = sim.load_game(file).error
	DirAccess.remove_absolute(file)
	if not failed.is_empty():
		return kit.fail("kept caps: not loaded: %s" % failed)
	if not _comes_back("an older save loaded", under, was) or not _round("loaded", top):
		return false
	var more: int = sim.deepen(48)
	if more == 0 or not _round("deeper", top + more) or not _round("deeper, on the levels of before", top):
		return false
	for side: int in [32, 48]:
		failed = sim.set_world_size(side, side)
		if not failed.is_empty():
			return kit.fail("kept caps: no world %d across: %s" % [side, failed])
		main.world.sync_terrain()
		await kit.frames(3)  # the tiles let go are freed at the end of the frame
		if not _round("%d across" % side, sim.view_level()):
			return false
	Engine.time_scale = 1.0
	return true


## Shows `level` and returns what its caps are: per tile, its mesh.
func _show(level: int) -> Array[Mesh]:
	main.sim.set_view_level(level)
	main.world.sync_terrain()
	return _caps(main.world)


func _caps(view: TerrierView) -> Array[Mesh]:
	var caps: Array[Mesh] = []
	for node in view.get_children():
		if node.name.begins_with("level_caps_") and node.visible:
			caps.append(node.mesh)
	return caps


## How many tiles do not look the same in both.
func _changed(a: Array[Mesh], b: Array[Mesh]) -> int:
	var changed := 0
	for i in a.size():
		changed += int(_arrays(a[i]) != _arrays(b[i]))
	return changed


## How many tiles have the very same mesh in both.
func _same(a: Array[Mesh], b: Array[Mesh]) -> int:
	var same := 0
	for i in mini(a.size(), b.size()):
		same += int(a[i] == b[i])
	return same


## Steps until `n` more blocks are dug, the caps shown following.
func _dig(n: int) -> bool:
	var version: int = main.sim.terrain_version()
	for i in 6000:
		main.sim.advance(kit.TICK)
		if main.sim.terrain_version() != version:
			version = main.sim.terrain_version()
			main.world.sync_terrain()
			n -= 1
			if n == 0:
				return true
	return false


## Shows `level` again, `was` its caps when it was left: all agree, and some are not the same any more.
func _comes_back(where: String, level: int, was: Array[Mesh]) -> bool:
	var now := _show(level)
	if not _agree(where):
		return false
	if _changed(was, now) == 0:
		return kit.fail("kept caps: %s: nothing changed on level %d" % [where, level])
	return true


## Two levels down from `top` and back up over it, each level seen twice.
func _round(where: String, top: int) -> bool:
	var seen := {}
	for level: int in [top, top - 1, top - 2, top - 1, top, top + 1, top]:
		var now := _show(level)
		if seen.has(level) and _same(seen[level], now) != now.size():
			return kit.fail("kept caps: %s: level %d is built again, nothing changed on it" % [where, level])
		seen[level] = now
		if not _agree("%s, level %d" % [where, level]):
			return false
	print("kept caps: %s: agree" % where)
	return true


## The caps shown, and the tops of the hills, are those of a view made anew.
func _agree(where: String) -> bool:
	var anew := TerrierView.new()
	anew.sim = main.sim
	main.add_child(anew)
	anew.set_level_mode(true)
	anew.sync_terrain()
	var kept := _caps(main.world)
	var fresh := _caps(anew)
	var off := []
	for i in fresh.size():
		if i >= kept.size() or _arrays(kept[i]) != _arrays(fresh[i]):
			off.append(i)
	var size: Vector3i = main.sim.world_size()
	var level: int = main.sim.view_level()
	var hills := 0
	for x in size.x:
		for z in size.z:
			var block := Vector3i(x, level, z)
			hills += int(main.world.is_turf(block) != anew.is_turf(block))
	anew.free()
	if kept.size() != fresh.size() or not off.is_empty() or hills > 0:
		return kit.fail("kept caps: %s: %d tiles for %d, tiles %s and %d hill tops are not those made anew" % [where, kept.size(), fresh.size(), off, hills])
	return true


func _arrays(mesh: Mesh) -> Array:
	return mesh.surface_get_arrays(0) if mesh != null else []
