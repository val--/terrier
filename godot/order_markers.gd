extends RefCounted
## The orders' markers: a box on each block to dig, a wedge on a ramp to carve, a mark round a tree to fell, fitted to the level cut (`main.markers`).

const Main := preload("res://main.gd")
const OrderBoxes := preload("res://order_boxes.gd")

## Markers and the hover box stop this far above the level cut (they would hide it).
const CUT_MARGIN := 0.03
## How many orders' markers are fitted a frame after a dig (_fit_some).
const FIT_AT_ONCE := 200
## What settles which of two markers as far from the camera as each other is drawn first, per block along each axis: two that cross in a room's
## corner were drawn in an order of their own each run. Under 0.1 m over a whole world, and no two blocks side by side or across a corner alike.
const DRAW_ORDER := Vector3(0.0001, 0.0007, 0.0003)
## A queued fell order's marker, as a forester's: a band of the markers' orange painted round the
## trunk, FELL_BAND = [its foot, its top, its radius], and the edge of the tree's cell on the ground,
## FELL_EDGE wide (a box round the trunk, before, hid it and the dwarf chopping).
const FELL_BAND := [0.36, 0.54, 0.15]
const FELL_EDGE := 0.07

var main: Main
var _marker_mesh: BoxMesh
## What draws the plain boxes (_draw_boxes).
var _boxes: OrderBoxes
var _marker_wedge: Mesh
var _fell_marker: ArrayMesh
## A queued ramp order's wedge: the markers' orange, seen through the block it is carved from
## (order_wedge.gdshader).
var _order_wedge_material: ShaderMaterial
## A ladder order's ghost ladder (_fit_ghost): the wedge material in LADDER_GHOST_COLOR.
var _ladder_ghost_material: ShaderMaterial
## The hover's last wedge, and what it was built for: [block, rise, level cut, level].
var _wedge_mesh: ArrayMesh
var _wedge_key := []
## The order markers under $Markers, by block (_refresh_markers).
var _markers := {}
## Those still to fit after a dig (_fit_some), whether to go through them all again, and what they were last all fitted to at once.
var _to_fit: Array = []
var _fit_again := false
var _fitted_cut := []
var _marker_stone: BoxMesh


func _init(of: Main) -> void:
	main = of


## Has the boxes of `mesh` drawn all at once, under $Markers but not among its children: those are the markers.
func _draw_boxes(mesh: BoxMesh) -> void:
	_marker_mesh = mesh
	_boxes = OrderBoxes.new(mesh, main.sim.world_size())
	main.get_node(^"Markers").add_child(_boxes, false, Node.INTERNAL_MODE_BACK)


## Fits the orders' markers to the level cut.
func _fit_markers() -> void:
	_fitted_cut = [main._level_cut(), main.sim.view_level()]
	_to_fit = []
	_fit_again = false
	for marker in main.get_node(^"Markers").get_children():
		_fit_marker(marker)


## Fits FIT_AT_ONCE of the markers a frame, once the terrain changed on the shown level (`_fit_again`).
func _fit_some() -> void:
	if _to_fit.is_empty() and _fit_again:
		_fit_again = false
		_to_fit = _markers.values()
	for i in mini(FIT_AT_ONCE, _to_fit.size()):
		var marker = _to_fit.pop_back()
		if is_instance_valid(marker):
			_fit_marker(marker)


func _fit_marker(marker: MeshInstance3D) -> void:
	if marker.has_meta("wind"):
		_fit_wind(marker)
		return
	if marker.has_meta("carve"):
		marker.mesh = _wedge_for(marker.get_meta("block"), marker.get_meta("carve"), _order_wedge_material)
		_fit_wedge_box(marker)
	else:
		_fit_box(marker)
		if marker.mesh == _marker_mesh:
			_boxes.put(marker)
	if marker.has_node("Ghost"):
		_fit_ghost(marker.get_node("Ghost"), marker.get_meta("block"))


## An order's box: on its wall, for one to smooth that shows whole, else on its block, under the level cut.
func _fit_box(marker: MeshInstance3D) -> void:
	var block: Vector3i = marker.get_meta("block")
	if marker.get_meta("wall", false) and (marker.get_meta("smooth") or main.world.rests(block)) and _lay_on_wall(marker, block):
		if block.y == main.sim.view_level() and not marker.get_meta("smooth"):
			_wrap_block(marker, block)
		return
	# In rock over the shown level it would lie on that level's own block, as if ordered there.
	if main._level_cut() and block.y > main.sim.view_level() and main.world.rests(block):
		marker.visible = false
		return
	marker.scale = Vector3.ONE
	marker.position = Vector3(block) + Vector3.ONE * 0.5
	_fit_under_cut(marker, block)


## Draws `marker`, laid on the side of the wall `block` of the shown level, back over all of the block: its cut top was a hole in the orange round it.
func _wrap_block(marker: MeshInstance3D, block: Vector3i) -> void:
	var laid := AABB(marker.position - marker.scale / 2.0, marker.scale)
	var low := Vector3(block)
	var high := low + Vector3.ONE
	low.y = main.world.drawn_height(low.y)
	high.y = minf(main.world.drawn_height(high.y), main.world.cut_height()) + CUT_MARGIN
	var all := laid.merge(AABB(low, high - low))
	marker.position = all.get_center()
	marker.scale = all.size / _marker_mesh.size


## The cells a ramp order clears, as drawn, for its wedge's shader (order_wedge.gdshader).
func _fit_wedge_box(marker: MeshInstance3D) -> void:
	var top := Vector3(marker.get_meta("block")) + Vector3(1, marker.get_meta("cleared"), 1)
	top.y = main.world.drawn_height(top.y)
	marker.set_instance_shader_parameter("box_max", top)


## The mesh of FELL_BAND and FELL_EDGE, its middle at the origin as a box's.
func _fell_mark(material: Material) -> ArrayMesh:
	var mark := SurfaceTool.new()
	mark.begin(Mesh.PRIMITIVE_TRIANGLES)
	var middle: float = FELL_BAND[1] / 2.0
	var band := CylinderMesh.new()
	band.height = FELL_BAND[1] - FELL_BAND[0]
	band.top_radius = FELL_BAND[2]
	band.bottom_radius = FELL_BAND[2]
	band.radial_segments = 10
	band.rings = 0
	band.cap_top = false
	band.cap_bottom = false
	mark.append_from(band, 0, Transform3D(Basis.IDENTITY, Vector3.UP * (FELL_BAND[1] - band.height / 2.0 - middle)))
	for turn in 4:
		var side := BoxMesh.new()
		side.size = Vector3(1.0 - FELL_EDGE, 0.02, FELL_EDGE)
		var at := Vector3(-FELL_EDGE / 2.0, 0.01 - middle, 0.5 - FELL_EDGE / 2.0)
		mark.append_from(side, 0, Transform3D(Basis.IDENTITY, at).rotated(Vector3.UP, turn * PI / 2.0))
	var mesh := mark.commit()
	mesh.surface_set_material(0, material)
	return mesh


## Squashes a box or wedge of the size of a block, over `block` (a fell order's: standing on
## its floor), so it ends just above the level cut; hides it when its block is cut away. An order to
## dig a block of the shown level is a slab on its cut top: a box hid what is dug behind it.
func _fit_under_cut(node: MeshInstance3D, block: Vector3i) -> void:
	var size: float = node.mesh.get_aabb().size.y
	var bottom := block.y + (0.0 if node.mesh == _fell_marker else 0.5 - size / 2.0)
	var top := bottom + size
	if main._level_cut() and (node.mesh != _fell_marker or block.y != main.sim.view_level()):  # trees stand whole
		top = minf(top, main.world.cut_height() + CUT_MARGIN)
		if node.mesh == _marker_mesh and block.y == main.sim.view_level():
			bottom = top - CUT_MARGIN
	node.visible = top > bottom
	node.scale.y = maxf(top - bottom, 0.001) / size
	node.position.y = (top + bottom) / 2.0


## Lays `node`, a box of one block, on the side of the wall `block` that shows whole in 3D, before a tall room, over all of it up to `to`: clear of
## the stone's facets. Does nothing and returns false for a wall cut as any (TerrierView.wall_shown).
func _lay_on_wall(node: MeshInstance3D, block: Vector3i, to := block) -> bool:
	var shown: Vector3i = main.world.wall_shown(block, main.camera.global_basis.z)
	if shown.y < 1:
		return false
	const THICK := 0.27  # as far as a raw wall stands out (mesher.rs `ROUGH_ROCK`)
	var way := Vector3(shown.x, 0.0, shown.z)
	var low := Vector3(block.min(to))
	var high := Vector3(block.max(to)) + Vector3.ONE
	low.y = main.world.drawn_height(low.y)
	high.y = main.world.drawn_height(high.y)
	var size := (high - low) * (Vector3.ONE - way.abs()) + THICK * way.abs()
	node.visible = true
	node.scale = size
	node.position = (low + high) / 2.0 + way * ((high - low) * way.abs()).length() / 2.0 + way * THICK / 2.0
	return true


## The hover's wedge (_wedge_for in the highlight's material), kept while nothing it depends on
## changes.
func _wedge(block: Vector3i, rise: Vector3i) -> ArrayMesh:
	var key := [block, rise, main._level_cut(), main.sim.view_level(), main.world.low_walls()]
	if key != _wedge_key:
		_wedge_key = key
		_wedge_mesh = _wedge_for(block, rise, main._highlight_box.material)
	return _wedge_mesh


## A wedge over the ramp on `block` rising towards `rise` (or the ramp an order there carves), just
## over the ramp by the highlight box's margin and cut like the ramps by the level cut
## (TerrierView.ramp_wedge). Translucent and depth-tested: what stands in front hides it.
func _wedge_for(block: Vector3i, rise: Vector3i, material: Material) -> ArrayMesh:
	var margin: float = ((main._highlight_box as BoxMesh).size.y - 1.0) / 2.0
	return main.world.ramp_wedge(block, rise, margin, CUT_MARGIN, material)


## One marker per block with an order: a box over a block to remove (a dig, or the block above a
## ramp order's target, cleared by it), a wedge over a ramp being dug; for a ramp order, the wedge
## of the ramp it will carve, over the real world (the terrain changes only when it is done), seen
## through the blocks the order clears (order_wedge.gdshader) and cut like the hover's (_wedge_for).
## Only those whose mark changed are replaced (TerrierSim.changed_marks): a thousand looked at for each block dug held the frame up.
func _refresh_markers() -> void:
	var marks: Dictionary = main.sim.changed_marks(_markers.is_empty())
	if _markers.is_empty():
		_boxes.clear()
	var touched := {}
	for block: Vector3i in marks.gone:
		if _markers.has(block):
			_boxes.drop(_markers[block])
			_markers[block].queue_free()
			_markers.erase(block)
		touched[block] = true
	for mark: Dictionary in marks.new:
		_markers[mark.block] = _new_marker(mark, mark.cleared)
		touched[mark.block] = true
	if touched.is_empty():
		return
	for block: Vector3i in touched.keys():
		for way: Vector3i in [Vector3i.LEFT, Vector3i.RIGHT, Vector3i.UP, Vector3i.DOWN, Vector3i.FORWARD, Vector3i.BACK]:
			touched[block + way] = true
	for block: Vector3i in touched:
		if _is_plain(block):
			_join_marker(_markers[block], block)
	main.crowns._thin_key = []


## Whether `block` has a plain box for a marker, which joins those round it.
func _is_plain(block: Vector3i) -> bool:
	return _markers.has(block) and _markers[block].mesh == _marker_mesh


## The marker of `block` as one with the plain ones round it (order_box.gdshader).
func _join_marker(marker: MeshInstance3D, block: Vector3i) -> void:
	var up := 0
	var down := 0
	for axis in 3:
		var step := Vector3i.ZERO
		step[axis] = 1
		up |= int(_is_plain(block + step)) << axis
		down |= int(_is_plain(block - step)) << axis
	var joined := Color(up, down, 0, 0)
	if not marker.has_meta("joined") or marker.get_meta("joined") != joined:
		marker.set_meta("joined", joined)
		_boxes.put(marker)


func _new_marker(mark: Dictionary, cleared: int) -> MeshInstance3D:
	var marker := MeshInstance3D.new()
	var rise: Vector3i = mark.rise
	marker.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	marker.set_meta("block", mark.block)
	marker.sorting_offset = DRAW_ORDER.dot(mark.block)
	if mark.wind > 0:  # a quarter of a spiral, as it will stand
		marker.set_meta("wind", [rise, mark.wind == 2])
		marker.set_instance_shader_parameter("box_min", Vector3(mark.block))
		marker.set_instance_shader_parameter("box_max", Vector3(mark.block) + Vector3(1.0, 2.0, 1.0))
		_fit_wind(marker)
	elif mark.carve:
		marker.set_meta("carve", rise)
		marker.mesh = _wedge_for(mark.block, rise, _order_wedge_material)
		marker.set_instance_shader_parameter("box_min", Vector3(mark.block))
		marker.set_meta("cleared", cleared)
		_fit_wedge_box(marker)
	else:
		marker.mesh = _marker_stone if mark.lay else _marker_mesh if rise == Vector3i.ZERO else _marker_wedge
		if main.crowns._tree_props.has(mark.block):  # a fell order: the tree's cell
			marker.mesh = _fell_marker
		marker.rotation.y = atan2(rise.z, -rise.x)
		marker.position = Vector3(mark.block) + Vector3.ONE * 0.5
		marker.set_meta("wall", mark.wall)
		marker.set_meta("smooth", mark.smooth)
		_fit_box(marker)
	if mark.ladder != Vector3i.ZERO:
		# A ladder level to carve: the box, and a ghost of the ladder it will hold, against its wall.
		var ghost := MeshInstance3D.new()
		ghost.name = "Ghost"
		ghost.top_level = true  # in world space, whatever the box's squash
		ghost.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		ghost.set_meta("ladder", mark.ladder)
		ghost.sorting_offset = marker.sorting_offset + 0.00005  # over its own box
		ghost.set_instance_shader_parameter("box_min", Vector3(mark.block))
		ghost.set_instance_shader_parameter("box_max", Vector3(mark.block) + Vector3.ONE)
		marker.add_child(ghost)
		_fit_ghost(ghost, mark.block)
	main.get_node(^"Markers").add_child(marker)
	return marker


## The marker of an order for a quarter of a spiral (_new_marker), gone when the level cut takes its block away.
func _fit_wind(marker: MeshInstance3D) -> void:
	var wind: Array = marker.get_meta("wind")
	var block: Array[Vector3i] = [marker.get_meta("block")]
	var way: Array[Vector3i] = [wind[0]]
	marker.mesh = main.world.spiral_ghost(block, way, wind[1], false, _order_wedge_material)


## A ladder order's ghost (_new_marker): the ladder to come, over its block (TerrierView.ladder_ghost,
## gone when the level cut takes the block away), in the ramp orders' wedge material and a lighter
## orange than the box, so it reads on it.
func _fit_ghost(ghost: MeshInstance3D, block: Vector3i) -> void:
	ghost.mesh = main.world.ladder_ghost(block, ghost.get_meta("ladder"), _ladder_ghost_material)
