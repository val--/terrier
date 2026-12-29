extends RefCounted
## Shots 00, before any other on the untouched world: the level cut at the opening view and the
## default zoom, two levels under the dwarf's spawn (level 5 on the default world, the level of the
## owner's screenshot; mostly cut rock from here), then one level under it (level 6, where the
## meadow's floor shows), which is measured. Fails unless the cut is readable there, measured on
## the pixels:
## - contrast: the brightest caps of cut blocks (90th percentile of relative luminance over block
##   interiors found by picking) against the darkest floor of the level (10th percentile): at
##   least MIN_CONTRAST, the WCAG minimum for graphics, so no cut block looks like floor;
## - contour: on caps beside open space, a point just inside the open edge is at least
##   EDGE_RATIO times as bright as the cap's middle (its centre at the cut, as drawn), on
##   MIN_EDGE_SHARE of those edges. A side towards the high end of a ramp on the level, or along
##   a hill's slope but for rock, is not an open edge: no contour is drawn there (`mesher::build_caps`), and over the ramp the sample
##   ray falls to the ground below, as over open space.
## A hill's top is not measured: it shows its turf (`mesher::is_turf`), not the mass.
## Points under the help, the level line and the gauge are not sampled. Blocks are found by
## picking the 3D view (kit.pick_3d).
## Then the level line must say where the surface is, with the gauge; the cut, level and camera go
## back as they were.

const ShotKit := preload("res://shots/kit.gd")
const MIN_CONTRAST := 3.0
const EDGE_RATIO := 3.0
const MIN_EDGE_SHARE := 0.6
## Open cap edges needed on screen to measure the contour: most of the opening view's at
## level 6 border a hill's slope, where no contour is drawn.
const MIN_EDGES := 6
## Inside the contour (0.1 wide; `cut_style::RIM`).
const EDGE_INSET := 0.035
const STEP := 16
## Where it looks: the foot of the mountain's west face (x, z), its mass beside the open meadow.
const FOOT := Vector2(17.0, 22.5)
## Sampled screen area: under the help and level lines, above the tool bar.
const AREA := Rect2i(40, 110, 1200, 490)

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	var screen: Vector2 = kit.node.get_viewport().get_visible_rect().size
	if screen.x < AREA.end.x or screen.y < AREA.end.y:  # off the image every pixel reads black
		return kit.fail("readability: a window of at least %s is needed (1280 x 720), not %s" % [AREA.end, screen])
	var rig_at: Vector3 = main.rig.position
	main.rig.position = Vector3(FOOT.x, rig_at.y, FOOT.y)
	var level_was: int = main.sim.view_level()
	var level: int = main.sim.dwarf_cell(0).y - 2
	main.sim.set_view_level(level)
	await kit.park_mouse()
	kit.key(KEY_L)
	await kit.seconds(1.5)  # the glide to the level
	if not main.world.level_mode():
		return kit.fail("readability: L did not turn the level cut on")
	main.get_node("Props").visible = false  # trees and their shadows are not the floor's own light
	for step in 2:
		main.message.modulate.a = 0.0  # the level messages, out of the comparison
		var samples := _samples(level)
		print("shots: readability at level %d: %d cap and %d floor samples, %d open cap edges" % [
			level, samples.caps.size(), samples.floors.size(), samples.edges.size()])
		await kit.seconds(0.5)  # the next frame's sync_terrain rebuilds the caps, the one after shows them
		await RenderingServer.frame_post_draw
		var image: Image = kit.node.get_viewport().get_texture().get_image()
		var path: String = kit.out_dir.path_join("00_readability_level%d.png" % level)
		print("shots: saved %s (%s)" % [path, error_string(image.save_png(path))])
		var measured := step == 1
		if measured and (samples.caps.size() < 20 or samples.floors.size() < 20 or samples.edges.size() < MIN_EDGES):
			return kit.fail("readability: too few caps, floors or open edges on screen to measure")
		if not _readable(image, samples, level) and measured:
			return kit.fail("readability: the cut does not make level %d readable" % level)
		if step == 0:
			kit.key(KEY_PAGEUP)
			level += 1
			await kit.seconds(1.5)

	main.get_node("Props").visible = true
	var line: String = main.level_label.text
	if not "below the surface" in line or not main.gauge.visible:
		return kit.fail("readability: the level line does not say how far below the surface it is (%s) or there is no gauge" % line)
	print("shots: readability, level line: %s" % line)

	kit.key(KEY_L)
	main.sim.set_view_level(level_was)
	main.rig.glide_height(rig_at.y)
	await kit.seconds(1.5)
	main.rig.position = rig_at
	if main.world.level_mode() or main.gauge.visible:
		return kit.fail("readability: L did not bring the whole world back")
	return true


## Measures and prints the contrast and the contour (see the top), true when both pass. Cannot
## measure with too few samples: prints so and returns false.
func _readable(image: Image, samples: Dictionary, level: int) -> bool:
	if samples.caps.is_empty() or samples.floors.is_empty() or samples.edges.is_empty():
		print("shots: readability, level %d: nothing to measure" % level)
		return false
	var cap := _percentile(samples.caps.map(func(p): return _luminance(image, p)), 0.9)
	var ground := _percentile(samples.floors.map(func(p): return _luminance(image, p)), 0.1)
	var contrast := (maxf(cap, ground) + 0.05) / (minf(cap, ground) + 0.05)
	var bright := 0
	for e in samples.edges:
		if _luminance(image, e.edge) >= EDGE_RATIO * _luminance(image, e.middle):
			bright += 1
	var share := bright / float(samples.edges.size())
	var ok := contrast >= MIN_CONTRAST and share >= MIN_EDGE_SHARE
	print("shots: readability, level %d: darkest floor %.3f against brightest caps %.3f, contrast %.2f (min %.1f); contour on %d of %d open edges (%.0f%%, min %.0f%%): %s" % [
		level, ground, cap, contrast, MIN_CONTRAST, bright, samples.edges.size(),
		share * 100.0, MIN_EDGE_SHARE * 100.0, "readable" if ok else "not readable"])
	return ok


## Screen points over cap and floor interiors (picked, and the same block 5 px around), and open
## cap edges: {caps, floors, edges: [{edge, middle}]}.
func _samples(level: int) -> Dictionary:
	var caps := []
	var floors := []
	var cap_blocks := {}
	var hud := []
	for control in [main.help, main.level_label, main.gauge]:
		if control.visible:
			hud.append(control.get_global_rect().grow(6.0))
	for y in range(AREA.position.y, AREA.end.y, STEP):
		for x in range(AREA.position.x, AREA.end.x, STEP):
			var at := Vector2(x, y)
			if hud.any(func(r): return r.has_point(at)):
				continue
			var hit: Dictionary = kit.pick_3d(at)
			if not hit.hit or hit.normal != Vector3i.UP or not _same_block(at, hit.block):
				continue
			if hit.block.y == level:
				if hit.ramp != Vector3i.ZERO:
					continue  # the level's own ramps are not cut: no cap
				if main.world.is_turf(hit.block):
					continue  # a hill's top, drawn as its grass: not the mass
				caps.append(at)
				cap_blocks[hit.block] = hit.kind
			elif hit.block.y == level - 1:
				floors.append(at)
	var edges := []
	var cut: float = main.world.cut_height()
	for block in cap_blocks:
		if main.sim.ramp_at(block) != Vector3i.ZERO:
			continue
		var centre := Vector3(block) + Vector3(0.5, 0.0, 0.5)
		var middle: Vector2 = main.camera.unproject_position(centre + Vector3(0, cut - block.y, 0))
		for side in [Vector3(1, 0, 0), Vector3(-1, 0, 0), Vector3(0, 0, 1), Vector3(0, 0, -1)]:
			var ramp: Vector3i = main.sim.ramp_at(block + Vector3i(side))
			if ramp == -Vector3i(side) or ramp != Vector3i.ZERO and ramp != Vector3i(side) and cap_blocks[block] != "Rock":
				continue  # a slope up to the cap, or a hill's along its earth: no contour on that side
			var beyond: Vector3 = centre + side
			beyond.y = cut
			var past: Dictionary = kit.pick_3d(main.camera.unproject_position(beyond))
			# Just in front of a side that faces the camera, over open space, the ray meets that side.
			var near: Vector3 = centre + side * 0.75
			near.y = cut
			var front: Dictionary = kit.pick_3d(main.camera.unproject_position(near))
			var faces_us: bool = front.hit and front.block == block and front.normal == Vector3i(side)
			if not faces_us and (not past.hit or past.block.y >= level):
				continue  # not open space (a cut block, a ramp, or out of the world)
			var edge: Vector3 = centre + side * (0.5 - EDGE_INSET)
			edge.y = cut
			var on_screen: Vector2 = main.camera.unproject_position(edge)
			if AREA.has_point(Vector2i(on_screen)) and not hud.any(func(r): return r.has_point(on_screen)):
				edges.append({edge = on_screen, middle = middle})
	return {caps = caps, floors = floors, edges = edges}


func _same_block(at: Vector2, block: Vector3i) -> bool:
	for d in [Vector2(5, 0), Vector2(-5, 0), Vector2(0, 5), Vector2(0, -5)]:
		var hit: Dictionary = kit.pick_3d(at + d)
		if not hit.hit or hit.block != block:
			return false
	return true


## Relative luminance (linear, 0 to 1) of the pixel at `p`.
func _luminance(image: Image, p: Vector2) -> float:
	var c := image.get_pixelv(Vector2i(p)).srgb_to_linear()
	return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b


## The value at fraction `q` (0 to 1) of `values` sorted.
func _percentile(values: Array, q: float) -> float:
	values.sort()
	return values[clampi(int(q * values.size()), 0, values.size() - 1)]
