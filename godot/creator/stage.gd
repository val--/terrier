extends Node3D
## The character creator's world: the game's sky, sun and grass, the props the clips need (a
## one-block ledge for the climbs, a 45° ramp, a rock block to dig), and one camera with three
## views:
##
## - TURNTABLE: perspective, orbit by dragging, zoom with the wheel, pan with the right button;
## - GAME: the game's camera (camera_rig.gd: orthographic, true isometric pitch, 90° turns) at the
##   default zoom, so the dwarf is drawn at the size the player sees (at the same window height);
## - HANDS: perspective close-up on one hand, or both, following them through the clip.
##
## Lighting and blocks look as in the game: the same environment.tres and sun.tscn as main.tscn,
## and the block colours and shading of the game's chunk mesher (TerrierSim.block_palette).

enum View { TURNTABLE, GAME, HANDS }

## Game camera: the game's own constants (camera_rig.gd), and its first yaw.
const CameraRig := preload("res://camera_rig.gd")
const GAME_PITCH := CameraRig.PITCH
const GAME_YAW := -45.0
const GAME_DISTANCE := CameraRig.DISTANCE
const GAME_ZOOM_DEFAULT := CameraRig.ZOOM_DEFAULT
## The zoom menu (metres of view height): 42 shows the whole map, the game's default is among them.
const GAME_ZOOMS := [42.0, 30.0, GAME_ZOOM_DEFAULT, 12.0, 8.0]
## Grass around the dwarf: cells from -GROUND to GROUND on both axes.
const GROUND := 40
const MARKER_SHADER := preload("res://dwarf_marker.gdshader")

const TURNTABLE_DEFAULT := {"yaw": 28.0, "pitch": -10.0, "distance": 3.6}
const HANDS_DEFAULT := {"yaw": 10.0, "pitch": -12.0, "distance": 0.95}
const HANDS_BOTH_DISTANCE := 1.9

var view := View.TURNTABLE
var camera: Camera3D
var sun: DirectionalLight3D
## Turntable target, set per clip by the creator (the middle of the action).
var focus := Vector3(0, 0.6, 0)
## Hand points in the world (set every frame by the creator) and which one HANDS frames:
## -1 both, else an index.
var hands: Array = []
var hand := 0
var game_zoom := GAME_ZOOM_DEFAULT
var game_turn := 0
var auto_spin := false

var _orbit := TURNTABLE_DEFAULT.duplicate()
var _hands_orbit := HANDS_DEFAULT.duplicate()
var _pan := Vector3.ZERO
var _hand_target := Vector3.ZERO
var _props := {}  # kind -> MeshInstance3D
var _prop := ""
var _marker: MeshInstance3D
## Where the dwarf stands (for the game camera and the ground ring).
var dwarf_at := Vector3.ZERO
## Block colours and shading: {grass, dirt, rock: {top, side}, side_shade, ramp_low, ramp_high}.
static var _palette: Dictionary = TerrierSim.block_palette()


func _ready() -> void:
	var we := WorldEnvironment.new()
	we.environment = preload("res://environment.tres")
	add_child(we)
	sun = preload("res://sun.tscn").instantiate()
	add_child(sun)

	var ground := []
	for x in range(-GROUND, GROUND + 1):
		for z in range(-GROUND, GROUND + 1):
			ground.append([Vector3i(x, -1, z), "grass", 0])
			ground.append([Vector3i(x, -2, z), "dirt", 0])
	add_child(_block_view(ground))
	# One cell wide, so the side views see the hands and feet at the edge.
	var row := func(z: int, y: int, kind: String, ramp := 0) -> Array:
		return [[Vector3i(0, y, z), kind, ramp]]
	_props["ledge_up"] = _block_view(row.call(1, 0, "grass") + row.call(2, 0, "grass"))
	_props["ledge_down"] = _block_view(row.call(-1, 0, "grass") + row.call(0, 0, "grass"))
	_props["ramp_up"] = _block_view(row.call(1, 0, "grass", 1) + row.call(2, 0, "grass") + row.call(3, 0, "grass"))
	_props["ramp_down"] = _block_view(row.call(-1, 0, "grass") + row.call(0, 0, "grass") + row.call(1, 0, "grass", -1))
	_props["rock"] = _block_view([[Vector3i(0, 0, 1), "rock", 0]])
	for kind in _props:
		_props[kind].visible = false
		add_child(_props[kind])
	# Scale references, as the game places them (props.gd).
	for spec in [[Vector3(3, 0, -2), 0, 4], [Vector3(-4, 0, 3), 1, 3], [Vector3(-3, 0, -4), 2, 3]]:
		var tree := Props.tree(spec[1], spec[2])
		tree.position = spec[0]
		add_child(tree)
	var boulder := Props.boulder(1)
	boulder.position = Vector3(3, 0, 3)
	add_child(boulder)
	_add_marker()
	camera = Camera3D.new()
	camera.near = 0.05
	camera.far = 400.0
	add_child(camera)
	camera.make_current()
	set_view(View.TURNTABLE)


## Shows the prop for a clip: "", "ledge_up", "ledge_down", "ramp_up", "ramp_down" or "rock".
func set_prop(kind: String) -> void:
	assert(kind == "" or _props.has(kind), "creator stage: no prop %s" % kind)
	_prop = kind
	for k in _props:
		_props[k].visible = k == kind


## Ground height at (x, z) for foot placement (the shown prop's slope or step, else 0).
func ground_height(x: float, z: float, _near := 0.0) -> float:
	if absf(x) > 0.5:
		return 0.0
	match _prop:
		"ledge_up":
			return 1.0 if z >= 0.5 and z <= 2.5 else 0.0
		"ledge_down":
			return 1.0 if z >= -1.5 and z < 0.5 else 0.0
		"ramp_up":
			return clampf(z - 0.5, 0.0, 1.0) if z <= 3.5 else 0.0
		"ramp_down":
			return clampf(1.5 - z, 0.0, 1.0) if z >= -1.5 else 0.0
	return 0.0


## The ground's up direction under (x, z): tilted on a ramp's slope.
func ground_normal(x: float, z: float) -> Vector3:
	if absf(x) <= 0.5 and z > 0.5 and z < 1.5:
		if _prop == "ramp_up":
			return Vector3(0, 1, -1).normalized()
		if _prop == "ramp_down":
			return Vector3(0, 1, 1).normalized()
	return Vector3.UP


func set_view(v: View) -> void:
	view = v
	var game := v == View.GAME
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL if game else Camera3D.PROJECTION_PERSPECTIVE
	camera.fov = 30.0
	camera.near = 0.1 if game else 0.05
	camera.h_offset = 0.0
	camera.v_offset = 0.0
	_marker.visible = game
	# The game's shadow range for the game camera; a short one keeps close-ups sharp.
	sun.directional_shadow_max_distance = 140.0 if game else 14.0
	_update_camera(0.0)


func reset_view() -> void:
	match view:
		View.TURNTABLE:
			_orbit = TURNTABLE_DEFAULT.duplicate()
			_pan = Vector3.ZERO
		View.GAME:
			game_zoom = GAME_ZOOM_DEFAULT
			game_turn = 0
		View.HANDS:
			_hands_orbit = HANDS_DEFAULT.duplicate()
			# From the front, a little to that hand's side (the base faces +Z, its left is +X).
			_hands_orbit.yaw = [HANDS_DEFAULT.yaw * 4.0, -HANDS_DEFAULT.yaw * 4.0][hand] if hand in [0, 1] else 0.0
	_update_camera(0.0)


## Sets the turntable's (or the hands view's) orbit: degrees, metres.
func set_orbit(yaw: float, pitch: float, distance: float) -> void:
	var o: Dictionary = _hands_orbit if view == View.HANDS else _orbit
	o.yaw = yaw
	o.pitch = pitch
	o.distance = distance
	_pan = Vector3.ZERO
	_update_camera(0.0)


## Mouse drag in pixels: orbit (turntable, hands).
func orbit(delta: Vector2) -> void:
	var o: Dictionary = _hands_orbit if view == View.HANDS else _orbit
	if view == View.GAME:
		return
	o.yaw -= delta.x * 0.4
	o.pitch = clampf(o.pitch - delta.y * 0.3, -80.0, 60.0)


## Right drag in pixels: moves the turntable's target in the view plane.
func pan(delta: Vector2) -> void:
	if view != View.TURNTABLE:
		return
	var px: float = 2.0 * _orbit.distance * tan(deg_to_rad(camera.fov / 2.0)) / get_viewport().get_visible_rect().size.y
	_pan += (-camera.global_basis.x * delta.x + camera.global_basis.y * delta.y) * px


## Wheel notches (positive zooms in).
func zoom(steps: int) -> void:
	match view:
		View.TURNTABLE:
			_orbit.distance = clampf(_orbit.distance / pow(1.12, steps), 0.6, 14.0)
		View.HANDS:
			_hands_orbit.distance = clampf(_hands_orbit.distance / pow(1.12, steps), 0.25, 4.0)
		View.GAME:
			game_zoom = clampf(game_zoom / pow(CameraRig.ZOOM_STEP, steps), CameraRig.ZOOM_MIN, CameraRig.ZOOM_MAX)


func turn_game(step: int) -> void:
	game_turn += step


func _process(delta: float) -> void:
	_update_camera(delta)
	var normal := ground_normal(dwarf_at.x, dwarf_at.z)
	var at := Vector3(dwarf_at.x, ground_height(dwarf_at.x, dwarf_at.z), dwarf_at.z)
	_marker.global_transform = Transform3D(Basis(Quaternion(Vector3.UP, normal)), at + normal * 0.03)


func _update_camera(delta: float) -> void:
	match view:
		View.TURNTABLE:
			if auto_spin:
				_orbit.yaw += 20.0 * delta
			_place(focus + _pan, _orbit)
		View.HANDS:
			var target := _hands_point()
			# Eased, so the close-up follows the hands without shaking with every keyframe.
			_hand_target = target if delta == 0.0 or _hand_target == Vector3.ZERO else _hand_target.lerp(target, minf(1.0, 10.0 * delta))
			var o := _hands_orbit.duplicate()
			if hand < 0:
				o.distance = maxf(o.distance, HANDS_BOTH_DISTANCE)
			_place(_hand_target, o)
		View.GAME:
			camera.size = game_zoom
			var basis := Basis.from_euler(Vector3(deg_to_rad(GAME_PITCH), deg_to_rad(GAME_YAW + 90.0 * game_turn), 0))
			var target := dwarf_at + Vector3(0, 0.5, 0)
			camera.global_transform = Transform3D(basis, target + basis * Vector3(0, 0, GAME_DISTANCE))


func _hands_point() -> Vector3:
	if hands.is_empty():
		return focus
	if hand < 0 or hand >= hands.size():
		var sum := Vector3.ZERO
		for p in hands:
			sum += p
		return sum / hands.size()
	return hands[hand]


func _place(target: Vector3, o: Dictionary) -> void:
	var basis := Basis.from_euler(Vector3(deg_to_rad(o.pitch), deg_to_rad(o.yaw), 0))
	camera.global_transform = Transform3D(basis, target + basis * Vector3(0, 0, o.distance))


func _add_marker() -> void:
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE * 0.9  # dwarf_view.gd MARKER_SIZE
	quad.orientation = PlaneMesh.FACE_Y
	var m := ShaderMaterial.new()
	m.shader = MARKER_SHADER
	quad.material = m
	_marker = MeshInstance3D.new()
	_marker.mesh = quad
	_marker.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_marker)


# --- Blocks in the game's look ---------------------------------------------------------------------


## One mesh for blocks [[cell, kind, ramp]]: a cell (x, y, z) fills x and z +-0.5 around its centre
## and y to y + 1. `ramp` 0 is a cube, +1 a wedge rising towards +Z, -1 one rising towards -Z.
## Faces between two cubes of the list are left out; vertex colours as the game's chunk mesher
## (sides a little darker, ramps darker at the low end, light at the high end), minus its ambient
## occlusion.
static func blocks(list: Array) -> Mesh:
	var solid := {}
	for b in list:
		if b[2] == 0:
			solid[b[0]] = true
	var side_shade: float = _palette.side_shade
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	for b in list:
		var c: Vector3i = b[0]
		var kind: String = b[1]
		var ramp: int = b[2]
		var o := Vector3(c.x - 0.5, c.y, c.z - 0.5)
		var top: Color = _palette[kind].top
		var side: Color = _palette[kind].side
		var j := TerrierSim.block_jitter(c)
		if ramp == 0:
			for n in [Vector3i.UP, Vector3i.LEFT, Vector3i.RIGHT, Vector3i.FORWARD, Vector3i.BACK]:
				if solid.has(c + n):
					continue
				var col := (top if n == Vector3i.UP else side * side_shade) * j
				_quad(st, o, Vector3(n), [col, col, col, col])
		else:
			_wedge(st, o, ramp, top * j, side * side_shade * j)
	st.index()
	return st.commit()


## What they are drawn with: their vertex colours.
static func block_material() -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.vertex_color_use_as_albedo = true
	mat.vertex_color_is_srgb = true
	mat.roughness = 0.95
	return mat


func _block_view(list: Array) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	mi.mesh = blocks(list)
	mi.material_override = block_material()
	return mi


## The unit cube face of a cell at `o` (its low corner) facing `n`, counter-clockwise from
## outside.
static func _quad(st: SurfaceTool, o: Vector3, n: Vector3, cols: Array) -> void:
	var corners: Array
	match Vector3i(n):
		Vector3i.UP: corners = [Vector3(0, 1, 0), Vector3(0, 1, 1), Vector3(1, 1, 1), Vector3(1, 1, 0)]
		Vector3i.LEFT: corners = [Vector3(0, 0, 0), Vector3(0, 0, 1), Vector3(0, 1, 1), Vector3(0, 1, 0)]
		Vector3i.RIGHT: corners = [Vector3(1, 0, 1), Vector3(1, 0, 0), Vector3(1, 1, 0), Vector3(1, 1, 1)]
		Vector3i.FORWARD: corners = [Vector3(1, 0, 0), Vector3(0, 0, 0), Vector3(0, 1, 0), Vector3(1, 1, 0)]
		Vector3i.BACK: corners = [Vector3(0, 0, 1), Vector3(1, 0, 1), Vector3(1, 1, 1), Vector3(0, 1, 1)]
	_poly(st, n, corners.map(func(p): return o + p), cols)


## A wedge in the cell at `o`, rising towards +Z (`dir` 1) or -Z (-1): slope, two triangle
## sides, the high end's face. Shaded dark at the low end, light at the high end.
static func _wedge(st: SurfaceTool, o: Vector3, dir: int, top: Color, side: Color) -> void:
	var low: float = _palette.ramp_low
	var high: float = _palette.ramp_high
	var lo := top * low
	var hi := top * high
	var s_lo := side * low
	var s_hi := side * high
	if dir > 0:
		_poly(st, Vector3(0, 1, -1).normalized(), [o + Vector3(0, 0, 0), o + Vector3(0, 1, 1), o + Vector3(1, 1, 1), o + Vector3(1, 0, 0)], [lo, hi, hi, lo])
		_poly(st, Vector3.LEFT, [o + Vector3(0, 0, 0), o + Vector3(0, 0, 1), o + Vector3(0, 1, 1)], [s_lo, s_hi, s_hi])
		_poly(st, Vector3.RIGHT, [o + Vector3(1, 0, 1), o + Vector3(1, 0, 0), o + Vector3(1, 1, 1)], [s_hi, s_lo, s_hi])
		_poly(st, Vector3.BACK, [o + Vector3(0, 0, 1), o + Vector3(1, 0, 1), o + Vector3(1, 1, 1), o + Vector3(0, 1, 1)], [s_hi, s_hi, s_hi, s_hi])
	else:
		_poly(st, Vector3(0, 1, 1).normalized(), [o + Vector3(0, 1, 0), o + Vector3(0, 0, 1), o + Vector3(1, 0, 1), o + Vector3(1, 1, 0)], [hi, lo, lo, hi])
		_poly(st, Vector3.LEFT, [o + Vector3(0, 0, 0), o + Vector3(0, 0, 1), o + Vector3(0, 1, 0)], [s_hi, s_lo, s_hi])
		_poly(st, Vector3.RIGHT, [o + Vector3(1, 0, 1), o + Vector3(1, 0, 0), o + Vector3(1, 1, 0)], [s_lo, s_hi, s_hi])
		_poly(st, Vector3.FORWARD, [o + Vector3(1, 0, 0), o + Vector3(0, 0, 0), o + Vector3(0, 1, 0), o + Vector3(1, 1, 0)], [s_hi, s_hi, s_hi, s_hi])


## A flat polygon (3 or 4 corners, counter-clockwise from outside) as triangles.
static func _poly(st: SurfaceTool, n: Vector3, pts: Array, cols: Array) -> void:
	var tris := [0, 1, 2] if pts.size() == 3 else [0, 1, 2, 0, 2, 3]
	# Godot's front faces are clockwise seen from outside: emit in reverse.
	for k in range(tris.size() - 1, -1, -1):
		var i: int = tris[k]
		st.set_normal(n)
		st.set_color(cols[i])
		st.add_vertex(pts[i])
