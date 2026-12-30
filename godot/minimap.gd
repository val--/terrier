extends PanelContainer
## The mini-map, top right over the 3D view: the shown level as the character map (TerrierSlice, drawn in
## a SubViewport of its own), north up, on the point the 3D view looks at. The outline on it is the ground
## the 3D view shows, the arrow on its edge the way up the screen. It takes no order: a click or a drag on it moves the 3D view
## there (`picked`), the wheel over it zooms it alone.

## A cell of the map clicked: x, z in cells.
signal picked(at: Vector2)

## Its width, a share of the window's, and its height, a share of its width.
const WIDTH := 0.28
const ASPECT := 0.75
## The map camera's zoom at the start (8 pixels a cell) and its limits.
const ZOOM := 1.0
const ZOOM_MIN := 0.4
const ZOOM_MAX := 4.0
const ZOOM_STEP := 1.15
const BORDER := Color(0.85, 0.82, 0.74, 0.9)
const OUTLINE := Color(1.0, 0.92, 0.6, 0.85)
const SECTION := Color(1.0, 0.89, 0.47, 0.6)
## The arrow's length in pixels.
const ARROW := 9.0

var view: SubViewport
var map_camera: Camera2D
## The line of the section shown (section_view.gd), x and z in cells; empty: none.
var section_line := PackedVector2Array()
var _slice: TerrierSlice
var _camera: Camera3D
var _rig: Node3D
var _marks: Control
var _level: Label


func _init(slice: TerrierSlice, rig: Node3D, camera: Camera3D, panel_color: Color) -> void:
	_slice = slice
	_rig = rig
	_camera = camera
	var frame := StyleBoxFlat.new()
	frame.bg_color = panel_color
	frame.border_color = BORDER
	frame.set_border_width_all(2)
	frame.set_content_margin_all(2.0)
	add_theme_stylebox_override("panel", frame)
	var box := SubViewportContainer.new()
	box.stretch = true
	box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(box)
	view = SubViewport.new()
	view.disable_3d = true
	view.gui_disable_input = true
	box.add_child(view)
	map_camera = Camera2D.new()
	map_camera.zoom = Vector2.ONE * ZOOM
	view.add_child(map_camera)
	_marks = Control.new()
	_marks.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_marks.clip_contents = true
	_marks.draw.connect(_draw_marks)
	add_child(_marks)
	_level = Label.new()
	_level.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_level.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_level.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_level.add_theme_font_size_override("font_size", 13)
	var back := StyleBoxFlat.new()
	back.bg_color = Color(panel_color, 0.85)
	back.content_margin_left = 6.0
	back.content_margin_right = 6.0
	_level.add_theme_stylebox_override("normal", back)
	add_child(_level)


func _process(_delta: float) -> void:
	if not is_visible_in_tree():
		return
	map_camera.position = Vector2(_rig.position.x, _rig.position.z) * _slice.cell_size()
	_level.text = "Level %s" % _slice.sim.level_name(_slice.sim.view_level())
	_marks.queue_redraw()


## Where the ground point `at` (cells) is in the mini-map, in pixels.
func on_map(at: Vector2) -> Vector2:
	return Vector2(view.size) / 2.0 + (at * _slice.cell_size() - map_camera.position) * map_camera.zoom.x


## The cell (x, z, with fractions) at `at`, pixels in the mini-map.
func cell_at(at: Vector2) -> Vector2:
	return ((at - Vector2(view.size) / 2.0) / map_camera.zoom.x + map_camera.position) / _slice.cell_size()


## The corners of the 3D view on the ground of the shown level, in cells, clockwise from its top left.
func seen() -> PackedVector2Array:
	var size := _camera.get_viewport().get_visible_rect().size
	var out := PackedVector2Array()
	for corner: Vector2 in [Vector2.ZERO, Vector2(size.x, 0.0), size, Vector2(0.0, size.y)]:
		var from := _camera.project_ray_origin(corner)
		var along := _camera.project_ray_normal(corner)
		var p := from + along * ((_slice.sim.view_level() - from.y) / along.y)
		out.append(Vector2(p.x, p.z))
	return out


func _draw_marks() -> void:
	if section_line.size() == 2:
		_marks.draw_line(on_map(section_line[0]), on_map(section_line[1]), SECTION, 1.0)
	var corners := PackedVector2Array()
	for corner in seen():
		corners.append(on_map(corner))
	var up := ((corners[0] + corners[1]) - (corners[2] + corners[3])).normalized()
	var across := up.orthogonal() * ARROW * 0.5
	# On the middle of the outline's top edge, or as far that way as the mini-map goes.
	var centre := Vector2(view.size) / 2.0
	var room := centre - Vector2.ONE * ARROW * 1.5
	var out := (corners[0] + corners[1]) / 2.0 - centre
	centre += out * minf(1.0, minf(room.x / maxf(absf(out.x), 0.01), room.y / maxf(absf(out.y), 0.01)))
	corners.append(corners[0])
	_marks.draw_polyline(corners, OUTLINE, 1.5, true)
	_marks.draw_colored_polygon([centre + up * ARROW, centre - up * ARROW * 0.5 + across,
		centre - up * ARROW * 0.5 - across], OUTLINE)


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_LEFT: _pick(event.position)
			MOUSE_BUTTON_WHEEL_UP: _zoom(ZOOM_STEP)
			MOUSE_BUTTON_WHEEL_DOWN: _zoom(1.0 / ZOOM_STEP)
	elif event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT and _picking:
		_pick(event.position)
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		_picking = event.pressed
	accept_event()  # the 3D view under it neither zooms, pans nor takes an order


## A press on the mini-map is held: moving on goes on moving the view.
var _picking := false


func _pick(at: Vector2) -> void:
	picked.emit(cell_at(at - _marks.position))


func _zoom(by: float) -> void:
	map_camera.zoom = Vector2.ONE * clampf(map_camera.zoom.x * by, ZOOM_MIN, ZOOM_MAX)
