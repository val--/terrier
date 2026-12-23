extends RefCounted
## Shots 41a to 41d, a larger world (`--world`; `--big-world-only` runs it alone, on the world the
## game started with): the map-first layout as a new game opens it, the split (the map left, the
## 3D view and the journal right), lively map (41a), the map zoomed out to its limit (41b), then
## back to its opening zoom and Tab to the full-screen 3D view at that zoom (41c), zoomed out to
## its limit (41d), and there the whole world, level cut off (41e). 41a fails unless the first
## dwarf is on the map's part of the screen and the 3D view shows, and, on a world wider and deeper
## than that part at the opening zoom, unless the map covers the whole part.

const ShotKit := preload("res://shots/kit.gd")

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var size: Vector3i = main.sim.world_size()
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	main.slice.lively = true
	main.map_first = true
	main.open_view()  # where a new game opens, for the map-first layout (the shots start in the old)
	main.set_view_2d(true)
	await kit.park_mouse()
	await kit.seconds(1.0)
	var cs: float = main.slice.cell_size()
	var to_screen: Transform2D = main.slice.get_global_transform_with_canvas()
	var map := Rect2(to_screen * Vector2.ZERO, to_screen.basis_xform(Vector2(size.x, size.z) * cs))
	var dwarf: Vector3i = main.sim.dwarf_cell(0)
	var at: Vector2 = to_screen * ((Vector2(dwarf.x, dwarf.z) + Vector2(0.5, 0.5)) * cs)
	var part: Rect2 = main._map_rect()
	var covers := map.encloses(part)
	print("big_world size=%s view=%s map_zoom=%.2f map_on_screen=%s covers=%s dwarf=%s at %s" % [
		size, view, main.map_camera.zoom.x, map, covers, dwarf, at])
	if not part.has_point(at):
		return kit.fail("big world: the first dwarf, at %s, is off screen" % at)
	if not main.inset.visible:
		return kit.fail("big world: no 3D view beside the map")
	var cells: Vector2 = part.size / (cs * main.map_camera.zoom.x)
	if size.x > cells.x and size.z > cells.y and not covers:
		return kit.fail("big world: the map, at %s, leaves part of its part %s empty" % [map, part])
	await kit.shot("41a_big_map_first")
	var opening: float = main.map_camera.zoom.x
	main.map_camera.set_zoom_level(main.map_camera.ZOOM_MIN)
	await kit.seconds(0.5)
	await kit.shot("41b_big_map_whole")
	main.map_camera.set_zoom_level(opening)  # the full-screen 3D view opens at the map's zoom
	kit.key(KEY_TAB)
	await kit.seconds(1.5)
	if main.view_2d:
		return kit.fail("big world: Tab does not show the full-screen 3D view")
	await kit.shot("41c_big_3d")
	main.rig.set_zoom(main.rig.ZOOM_MAX)
	await kit.seconds(1.5)
	await kit.shot("41d_big_3d_far")
	main.set_level_cut(false)
	await kit.seconds(1.5)
	await kit.shot("41e_big_3d_whole_world")
	return true
