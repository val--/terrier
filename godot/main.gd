extends Node3D
## Thin glue: forwards frame time to the Rust TerrierSim, clicks and hover to the view on
## screen (TerrierView in 3D, TerrierSlice on the 2D map), places props, shows feedback.
## Tab switches views; the simulation ticks the same way in both. Logic lives in Rust.

const OK_COLOR := Color(1, 0.86, 0.3, 0.4)
const NOPE_COLOR := Color(0.6, 0.7, 0.85, 0.22)
const REFUSED_COLOR := Color(1, 0.2, 0.15, 0.65)
# Keys are matched by position (physical keycode, named after US QWERTY), so one press does
# one thing on any layout; the help shows the labels of the active layout (ZQSD on AZERTY).
const HELP_3D := "Left click: dig   {Q} / {E}: rotate   Wheel or +/-: zoom   {W}{A}{S}{D} or middle drag: pan   {F}: follow dwarf   Tab: 2D map   F3: performance   F4: camera shake"
const HELP_2D := "Left click: dig the block the cell shows   PgUp / PgDn or {E} / {Q}: level up / down   Wheel or +/-: zoom   {W}{A}{S}{D} or middle drag: pan   Tab: 3D view   F3: performance"

@onready var sim: TerrierSim = $Sim
@onready var world: TerrierView = $World
@onready var slice: TerrierSlice = $Slice
@onready var map_camera: Camera2D = $Slice/Camera
@onready var rig: Node3D = $CameraRig
@onready var camera: Camera3D = $CameraRig/Camera3D
@onready var highlight: MeshInstance3D = $Highlight
@onready var help: Label = $HUD/Help
@onready var level_label: Label = $HUD/Level
@onready var message: Label = $HUD/Message

const DwarfView := preload("res://dwarf_view.gd")
const DigFeel := preload("res://dig_feel.gd")

var dwarf: DwarfView
## Hit and break effects (dig_feel.gd: where they are tuned).
var feel: DigFeel
var hover := {}
var view_2d := false
## Time spent in the bridge (sim advance, plus the 3D terrain rebuild in 3D) and in the hover
## pick last frame, for the F3 readout and --bench.
var sim_usec := 0
var hover_usec := 0
var _refused_flash := 0.0
var _marker_mesh: BoxMesh
var _marker_wedge: PrismMesh
## The hover highlight: the scene's box over a cube, this wedge over a ramp (same material).
var _highlight_box: Mesh
var _highlight_wedge: PrismMesh


func _ready() -> void:
	var i := 0
	for o in sim.objects():
		var node := Props.tree(i) if o.kind == "tree" else Props.boulder(i)
		node.position = o.position
		$Props.add_child(node)
		i += 1
	dwarf = DwarfView.new()
	dwarf.sim = sim
	add_child(dwarf)
	feel = DigFeel.new()
	feel.sim = sim
	feel.dwarf = dwarf
	feel.camera = camera
	feel.slice = slice
	add_child(feel)
	dwarf.impact.connect(feel.on_impact)
	var size := sim.world_size()
	rig.position = Vector3(size.x / 2.0, size.y / 3.0, size.z / 2.0)

	_marker_mesh = BoxMesh.new()
	_marker_mesh.size = Vector3.ONE * 1.03
	var m := StandardMaterial3D.new()
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.albedo_color = Color(1, 0.5, 0.05, 0.6)
	_marker_mesh.material = m
	_marker_wedge = PrismMesh.new()
	_marker_wedge.left_to_right = 0.0
	_marker_wedge.size = _marker_mesh.size
	_marker_wedge.material = m
	_highlight_box = highlight.mesh
	_highlight_wedge = PrismMesh.new()
	_highlight_wedge.left_to_right = 0.0  # the high side at -X; turned to face the ramp's rise
	_highlight_wedge.size = (_highlight_box as BoxMesh).size
	_highlight_wedge.material = _highlight_box.material
	_apply_view()

	add_child(load("res://perf_overlay.gd").new())
	for arg in OS.get_cmdline_user_args():
		if arg == "--bench" or arg == "--bench-matrix":
			var bench: Node = load("res://bench.gd").new()
			bench.matrix = arg == "--bench-matrix"
			add_child(bench)
		elif arg.begins_with("--shots="):
			var shots: Node = load("res://debug_shots.gd").new()
			shots.out_dir = arg.trim_prefix("--shots=")
			add_child(shots)


func _process(delta: float) -> void:
	var start := Time.get_ticks_usec()
	var events := sim.advance(delta)
	if not view_2d:
		var rebuilt := world.sync_terrain()
		if rebuilt.chunks > 0:
			print("terrain_rebuilt chunks=%d usec=%d" % [rebuilt.chunks, rebuilt.usec])
	sim_usec = Time.get_ticks_usec() - start
	for e in events:
		match e.type:
			"dig_hit":
				dwarf.on_dig_hit(e)
			"order_completed":
				_refresh_markers()
			"order_failed":
				_say("Order dropped: %s" % e.reason, false)
				_refresh_markers()
	if not view_2d:
		dwarf.follow_sim()
		var f := sim.dwarf_facing(0)
		dwarf.rotation.y = lerp_angle(dwarf.rotation.y, atan2(f.x, f.z), minf(1.0, 12.0 * delta))
	start = Time.get_ticks_usec()
	_update_hover(get_viewport().get_mouse_position())
	hover_usec = Time.get_ticks_usec() - start
	if view_2d:
		level_label.text = _level_text()
	_refused_flash = maxf(0.0, _refused_flash - delta)
	message.modulate.a = maxf(0.0, message.modulate.a - delta * 0.4)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed:
		# Zoom keys go by the character on the key, not its position: "+" (or "=" on the same
		# key), "-", and the keypad's. Held keys repeat through echo events.
		var zoom := 0
		match event.keycode:
			KEY_PLUS, KEY_EQUAL, KEY_KP_ADD: zoom = 1
			KEY_MINUS, KEY_KP_SUBTRACT: zoom = -1
		if zoom != 0:
			if view_2d:
				map_camera.zoom_step(zoom)
			else:
				rig.zoom_step(zoom)
			return
		match event.physical_keycode:
			KEY_TAB when not event.echo:
				set_view_2d(not view_2d)
			KEY_F4 when not event.echo:
				_say("Camera shake: %d%%" % roundi(100.0 * feel.cycle_shake()), true)
			KEY_F when not event.echo and not view_2d:
				rig.follow = null if rig.follow != null else dwarf
				_say("Follow dwarf: %s (panning stops it)" % ("on" if rig.follow != null else "off"), true)
			KEY_PAGEUP, KEY_E when view_2d:
				slice.set_level(slice.level() + 1)
			KEY_PAGEDOWN, KEY_Q when view_2d:
				slice.set_level(slice.level() - 1)
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		order_dig_at(event.position)


## Shows the 2D map or the 3D view. Nothing in the simulation changes; the other view's
## camera is centred on the same spot.
func set_view_2d(on: bool) -> void:
	if on == view_2d:
		return
	view_2d = on
	var cell := slice.cell_size()
	if view_2d:
		map_camera.position = Vector2(rig.position.x, rig.position.z) * cell
	else:
		rig.position.x = map_camera.position.x / cell
		rig.position.z = map_camera.position.y / cell
	_apply_view()


func _apply_view() -> void:
	# The 3D scene is not rendered, nor its terrain rebuilt, while the map is shown.
	get_viewport().disable_3d = view_2d
	slice.visible = view_2d
	map_camera.enabled = view_2d
	map_camera.process_mode = Node.PROCESS_MODE_INHERIT if view_2d else Node.PROCESS_MODE_DISABLED
	rig.process_mode = Node.PROCESS_MODE_DISABLED if view_2d else Node.PROCESS_MODE_INHERIT
	highlight.visible = false
	slice.set_highlight(false, Vector2i.ZERO, Color())
	level_label.visible = view_2d
	var labels := {}
	for key in [KEY_W, KEY_A, KEY_S, KEY_D, KEY_Q, KEY_E, KEY_F]:
		var label := DisplayServer.keyboard_get_label_from_physical(key)
		labels[OS.get_keycode_string(key)] = OS.get_keycode_string(label if label != KEY_NONE else key)
	help.text = (HELP_2D if view_2d else HELP_3D).format(labels)


## Gives a dig order on the block under a screen position (also used by debug_shots.gd).
func order_dig_at(screen_pos: Vector2) -> void:
	_update_hover(screen_pos)
	if not hover.hit:
		return
	var error: String = sim.order_dig(hover.block)
	if error.is_empty():
		_say("Dig ordered", true)
		_refresh_markers()
	else:
		_say("Can't dig: %s" % error, false)
		_refused_flash = 0.6


## What is under a screen position in the current view: `{hit, block, kind, dig_error, ...}`.
func pick_at(screen_pos: Vector2) -> Dictionary:
	if view_2d:
		return slice.pick(slice.get_global_transform_with_canvas().affine_inverse() * screen_pos)
	return world.pick(camera.project_ray_origin(screen_pos), camera.project_ray_normal(screen_pos))


func _update_hover(screen_pos: Vector2) -> void:
	# The HUD text is UI: nothing is hovered (or dug, it stops the click) through it.
	hover = {"hit": false} if get_viewport().gui_get_hovered_control() else pick_at(screen_pos)
	var color := OK_COLOR if hover.get("dig_error", "").is_empty() else NOPE_COLOR
	if _refused_flash > 0.0:
		color = REFUSED_COLOR
	if view_2d:
		slice.set_highlight(hover.hit, hover.get("cell", Vector2i.ZERO), color)
		return
	highlight.visible = hover.hit
	if hover.hit:
		highlight.position = Vector3(hover.block) + Vector3.ONE * 0.5
		var rise: Vector3i = hover.ramp
		highlight.mesh = _highlight_box if rise == Vector3i.ZERO else _highlight_wedge
		highlight.rotation.y = atan2(rise.z, -rise.x)  # the wedge's -X high side towards the rise
		(highlight.mesh.material as StandardMaterial3D).albedo_color = color


func _level_text() -> String:
	var text := "Level %d" % slice.level()
	if hover.hit:
		var b: Vector3i = hover.block
		var what: String = hover.kind.to_lower()
		var rise: Vector3i = hover.ramp
		if rise != Vector3i.ZERO:
			what += " ramp rising %s," % {Vector3i(1, 0, 0): "east", Vector3i(-1, 0, 0): "west",
				Vector3i(0, 0, 1): "south", Vector3i(0, 0, -1): "north"}[rise]
		match hover.depth:
			0: what += " on this level" if rise != Vector3i.ZERO else " wall on this level"
			1: what += " floor"
			2: what += ", 1 level down"
			_: what += ", %d levels down" % (hover.depth - 1)
		text += "      click digs: %s (block %d, %d, %d)" % [what, b.x, b.y, b.z]
	return text


func _refresh_markers() -> void:
	for child in $Markers.get_children():
		child.queue_free()
	for block in sim.designated_blocks():
		var marker := MeshInstance3D.new()
		var rise: Vector3i = sim.ramp_at(block)
		marker.mesh = _marker_mesh if rise == Vector3i.ZERO else _marker_wedge
		marker.rotation.y = atan2(rise.z, -rise.x)
		marker.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		marker.position = Vector3(block) + Vector3.ONE * 0.5
		$Markers.add_child(marker)


func _say(text: String, good: bool) -> void:
	message.text = text
	message.add_theme_color_override("font_color", Color("e8f6d0") if good else Color("ff8a7a"))
	message.modulate.a = 1.0
