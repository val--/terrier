extends Node3D
## Probe only (dwarf variants study, assets/concept/dwarf-variants/ETUDE.md), not part of the
## game: main.tscn never loads it, and it changes no game file. Shows the current dwarf
## (models/dwarf.glb, untouched) with
## - colour swaps: variant_body.gdshader with the masks tools/blender/probe_regions.py derives
##   from the baked texture (beard and hair, tunic, skin);
## - a rigid accessory on a bone (BoneAttachment3D): a hood or a hat on Head, a pack on Spine02;
## - builds from bone scales and lengths (body_shape.gd), before foot placement;
## plays idle, walk, dig and climb_up, writes contact sheets and the measured slips to
## --out=<dir>, then quits. Headless, on a virtual display only:
##
##     tools/xvfb-godot --path godot res://probes/variants.tscn -- --out="$PWD/out/variants"
##
## Add --measure-only for metrics.json alone, or --only-clip=<clip> for one clip sheet.
## Run `godot --headless --path godot --import` first after changing dwarf_regions.png.

const BODY_SHADER := preload("res://probes/variant_body.gdshader")
const BodyShape := preload("res://probes/body_shape.gd")
const FootPlacement := preload("res://foot_placement.gd")
const MODEL_PATH := "res://models/dwarf.glb"
const CLIPS_PATH := "res://models/dwarf_clips.json"
const REGIONS_PATH := "res://probes/dwarf_regions.png"
const HEIGHT := 1.15  # as dwarf_view.gd
const TILE := Vector2i(240, 330)

## Each region's mean colour in the texture (sRGB), as printed by tools/blender/probe_regions.py.
const REFS := {
	"beard": Color(0.669, 0.271, 0.125),
	"tunic": Color(0.5, 0.134, 0.156),
	"skin": Color(0.753, 0.525, 0.427),
}
## Colours as sRGB. Empty: the model's own material.
const COLORINGS := {
	"origine": {},
	"brun": {"beard": Color(0.32, 0.17, 0.08), "tunic": Color(0.17, 0.42, 0.2)},
	"noir": {"beard": Color(0.09, 0.08, 0.08), "tunic": Color(0.18, 0.3, 0.68), "skin": Color(0.5, 0.33, 0.23)},
	"blanc": {"beard": Color(0.9, 0.89, 0.85), "tunic": Color(0.86, 0.66, 0.16), "skin": Color(0.88, 0.69, 0.6)},
}
const BUILDS := {
	"origine": {},
	# Short legs, round belly, bigger head.
	"trapu": {"legs": 0.8, "scales": {"Spine01": 1.25, "Head": 1.2}},
	# Wide shoulders, big chest, thick arms (same arm length).
	"costaud": {"scales": {"Spine02": 1.2, "L_Upperarm": 1.25, "R_Upperarm": 1.25, "L_Forearm": 1.2,
		"R_Forearm": 1.2}, "lengths": {"L_Upperarm": 1.4, "R_Upperarm": 1.4}},
	# Long legs and torso, smaller head.
	"elance": {"legs": 1.2, "scales": {"Head": 0.9, "Spine01": 0.9}, "lengths": {"Spine02": 1.15, "NeckTwist01": 1.1}},
}
## Rows of the clip sheets.
const VARIANTS := [
	{"name": "origine", "colors": "origine", "build": "origine", "accessory": ""},
	{"name": "brun-trapu-capuche", "colors": "brun", "build": "trapu", "accessory": "hood"},
	{"name": "noir-costaud-sac", "colors": "noir", "build": "costaud", "accessory": "pack"},
	{"name": "blanc-elance-chapeau", "colors": "blanc", "build": "elance", "accessory": "hat"},
]
const CLIP_FRAMES := {
	"idle": [0, 60, 120, 180, 240, 300, 360, 420],
	"walk": [0, 9, 18, 27, 36, 45, 54, 63],
	"dig": [0, 3, 5, 8, 10, 11, 13, 16],
	"climb_up": [0, 8, 14, 20, 30, 40, 47, 54, 60],
}

var out_dir := ""
var _clips: Dictionary
var _scene: PackedScene
var _cam: Camera3D
var _block: MeshInstance3D
var _metrics := {}
var _measure_only := false
var _only_clip := ""  # debugging: one clip sheet, nothing else


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out="):
			out_dir = arg.trim_prefix("--out=")
		elif arg == "--measure-only":
			_measure_only = true
		elif arg.begins_with("--only-clip="):
			_only_clip = arg.trim_prefix("--only-clip=")
	assert(out_dir != "", "variants probe: pass -- --out=<dir>")
	assert(DisplayServer.get_name() == "X11", "variants probe: run it with tools/xvfb-godot only")
	DirAccess.make_dir_recursive_absolute(out_dir)
	_clips = JSON.parse_string(FileAccess.get_file_as_string(CLIPS_PATH))
	_scene = load(MODEL_PATH)
	_setup_world()
	await _run()
	var f := FileAccess.open(out_dir.path_join("metrics.json"), FileAccess.WRITE)
	f.store_string(JSON.stringify(_metrics, "  ", false) + "\n")
	print("variants: wrote ", out_dir.path_join("metrics.json"))
	get_tree().quit()


func _setup_world() -> void:
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.74, 0.86, 0.91)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.8, 0.85, 0.9)
	env.ambient_light_energy = 0.75
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	var we := WorldEnvironment.new()
	we.environment = env
	add_child(we)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-52, -35, 0)
	sun.light_color = Color(1, 0.96, 0.88)
	sun.shadow_enabled = true
	add_child(sun)
	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(40, 40)
	ground.mesh = plane
	ground.material_override = _flat(Color(0.47, 0.62, 0.33))
	add_child(ground)
	_block = MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(1.6, 1.0, 1.0)
	_block.mesh = box
	_block.material_override = _flat(Color(0.55, 0.55, 0.6))
	_block.position = Vector3(0, 0.5, 1.0)  # the climb's step: face at z = 0.5, top at 1 m
	_block.visible = false
	add_child(_block)
	_cam = Camera3D.new()
	_cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	add_child(_cam)
	_cam.make_current()


func _flat(c: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = c
	m.roughness = 0.9
	return m


# --- Building a variant -------------------------------------------------------------------------


## Returns {root, model, player, skeleton, pickaxe, feet}.
func _make(colors: String, build: String, accessory: String) -> Dictionary:
	var root := Node3D.new()
	add_child(root)
	var model: Node3D = _scene.instantiate()
	var skel: Skeleton3D = model.find_children("*", "Skeleton3D", true, false)[0]
	var body: MeshInstance3D = skel.find_children("*", "MeshInstance3D", true, false).filter(
		func(m): return m.skin != null)[0]
	var rest: AABB = body.get_aabb()
	var s := HEIGHT / rest.size.y
	model.scale = Vector3.ONE * s
	model.position.y = -rest.position.y * s
	model.rotation.y = -PI / 2  # Tripo faces +X; this faces +Z, as dwarf_view.gd
	root.add_child(model)
	var c: Dictionary = COLORINGS[colors]
	if not c.is_empty():
		var src: StandardMaterial3D = body.mesh.surface_get_material(0)
		var m := ShaderMaterial.new()
		m.shader = BODY_SHADER
		m.set_shader_parameter("albedo_tex", src.albedo_texture)
		m.set_shader_parameter("regions", load(REGIONS_PATH))
		for region in REFS:
			m.set_shader_parameter(region + "_ref", REFS[region])
			m.set_shader_parameter(region + "_color", c.get(region, REFS[region]))
		body.material_override = m
	var b: Dictionary = BUILDS[build]
	var shape: SkeletonModifier3D = BodyShape.new()
	shape.scales = b.get("scales", {})
	shape.lengths = b.get("lengths", {})
	shape.legs = b.get("legs", 1.0)
	skel.add_child(shape)
	var feet: SkeletonModifier3D = FootPlacement.new()
	feet.ground = func(_x: float, _z: float, _near: float) -> float: return 0.0
	skel.add_child(feet)
	if accessory != "":
		_add_accessory(skel, body, accessory)
	var player: AnimationPlayer = model.get_node("AnimationPlayer")
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	var pickaxe: Node3D = model.find_child("Pickaxe", true, false)
	pickaxe.visible = false
	return {"root": root, "model": model, "player": player, "skeleton": skel, "pickaxe": pickaxe,
		"feet": feet, "shape": shape, "scale": s, "globals": []}


## Bounds of the bind-pose vertices between two heights (skeleton space: +X forward, +Y up).
func _bounds(body: MeshInstance3D, y_min: float, y_max: float) -> AABB:
	var verts: PackedVector3Array = body.mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
	var box := AABB()
	var first := true
	for v in verts:
		if v.y < y_min or v.y > y_max:
			continue
		if first:
			box = AABB(v, Vector3.ZERO)
			first = false
		else:
			box = box.expand(v)
	return box


func _add_accessory(skel: Skeleton3D, body: MeshInstance3D, kind: String) -> void:
	assert(body.transform.is_equal_approx(Transform3D.IDENTITY), "body mesh is offset in the skeleton")
	var bone := "Spine02" if kind == "pack" else "Head"
	var rest := skel.get_bone_global_rest(skel.find_bone(bone))
	var att := BoneAttachment3D.new()
	att.bone_name = bone
	skel.add_child(att)
	var parts: Array = []  # [mesh, material colour, skeleton-space transform]
	if kind == "pack":
		var neck_y := skel.get_bone_global_rest(skel.find_bone("NeckTwist01")).origin.y
		var waist_y := skel.get_bone_global_rest(skel.find_bone("Waist")).origin.y
		var torso := _bounds(body, waist_y, neck_y)
		var size := Vector3(0.11, 0.2, 0.22)  # model units: depth (X), height, width
		var back := torso.position.x  # the back's surface (forward is +X)
		var centre := Vector3(back - size.x / 2 + 0.015, lerpf(waist_y, neck_y, 0.55), torso.get_center().z)
		var box := BoxMesh.new()
		box.size = size
		parts.append([box, Color(0.45, 0.27, 0.14), Transform3D(Basis(), centre)])
		var roll := CylinderMesh.new()
		roll.top_radius = 0.035
		roll.bottom_radius = 0.035
		roll.height = 0.26
		roll.radial_segments = 10
		parts.append([roll, Color(0.62, 0.2, 0.16),
			Transform3D(Basis(Vector3.RIGHT, PI / 2), centre + Vector3(0, size.y / 2 + 0.03, 0))])
	else:
		var head_y := rest.origin.y
		var top := _bounds(body, head_y, 10.0)  # helmet and skull above the head joint
		var c := top.get_center()
		if kind == "hood":
			# A dome over the helmet, tipped back so it leaves the face and drops to the nape.
			var dome := SphereMesh.new()
			dome.radius = 1.0
			dome.height = 1.0  # a hemisphere's height is its radius
			dome.is_hemisphere = true
			var r := Vector3(top.size.x * 0.62, top.size.y * 0.95, top.size.z * 0.6)
			var t := Transform3D(Basis(Vector3.BACK, deg_to_rad(28)) * Basis.from_scale(r),Vector3(c.x - 0.02, top.position.y + 0.01, c.z))
			parts.append([dome, Color(0.8, 0.63, 0.18), t])
		else:
			# A soft wide-brimmed hat over the helmet: brim and crown.
			var brim := CylinderMesh.new()
			brim.top_radius = top.size.z * 0.72
			brim.bottom_radius = top.size.z * 0.74
			brim.height = 0.015
			brim.radial_segments = 20
			var brim_y := top.position.y + top.size.y * 0.55
			parts.append([brim, Color(0.3, 0.2, 0.32), Transform3D(Basis(), Vector3(c.x, brim_y, c.z))])
			var crown := CylinderMesh.new()
			crown.top_radius = top.size.z * 0.36
			crown.bottom_radius = top.size.z * 0.47
			crown.height = top.size.y * 0.75
			crown.radial_segments = 16
			parts.append([crown, Color(0.3, 0.2, 0.32), Transform3D(Basis(), Vector3(c.x, brim_y + crown.height / 2, c.z))])
	for p in parts:
		var mi := MeshInstance3D.new()
		mi.mesh = p[0]
		var mat := _flat(p[1])
		mat.cull_mode = BaseMaterial3D.CULL_DISABLED
		mi.material_override = mat
		mi.transform = rest.affine_inverse() * (p[2] as Transform3D)
		att.add_child(mi)


# --- Posing and measuring -----------------------------------------------------------------------


## Poses `v` on `clip` at `frame` (30 fps) and waits until the skeleton has the final pose
## (clip, then body shape, then foot placement).
func _pose(v: Dictionary, clip: String, frame: int) -> void:
	var player: AnimationPlayer = v.player
	# Manual process mode: a seek alone on the playing clip was not applied (measured: the pose
	# stayed put while the position moved); playing it again first is.
	player.play(clip, 0.0)
	player.seek(frame / 30.0, true)
	var root: Node3D = v.root
	root.position = Vector3.ZERO
	(v.feet as SkeletonModifier3D).influence = 1.0
	if clip == "climb_up":
		var path: Array = _clips.climb_up.root
		var r: Array = path[mini(frame, path.size() - 1)]
		root.position = Vector3(0, r[1], r[0])  # blocks are metres; the dwarf faces +Z
		(v.feet as SkeletonModifier3D).influence = 0.0
	(v.pickaxe as Node3D).visible = clip == "dig"
	# Two frames, then the build applied by hand: read right after `skeleton_updated`, the bones
	# gave poses that did not follow the clip (the base's walking feet stood still); two frames
	# later they follow the clip but without the modifiers. Foot placement is left out: on this
	# flat ground it moves nothing.
	await get_tree().process_frame
	await get_tree().process_frame
	v.globals = (v.shape as SkeletonModifier3D).shaped_global_poses(v.skeleton)


func _world(v: Dictionary, bone: String) -> Vector3:
	var skel: Skeleton3D = v.skeleton
	return skel.global_transform * (v.globals[skel.find_bone(bone)] as Transform3D).origin


func _sole(v: Dictionary, side: String) -> Vector3:
	return (_world(v, side + "_Foot") + _world(v, side + "_ToeBase")) / 2.0


func _measure(v: Dictionary) -> Dictionary:
	var m := {}
	# Idle: the lowest sole over the clip (the clip plants the feet; shorter legs must not float).
	var low := INF
	for f in range(0, 460, 10):
		await _pose(v, "idle", f)
		low = minf(low, minf(_sole(v, "L").y, _sole(v, "R").y))
	m.idle_lowest_sole_cm = snappedf(low * 100.0, 0.01)
	# Walk: the planted (lower) foot slides back; its speed is what the view matches to the sim.
	var n := 71  # frames in the loop
	var prev := {}
	var speeds := []
	for f in n + 1:
		await _pose(v, "walk", f % n)
		var feet := {"L": _sole(v, "L"), "R": _sole(v, "R")}
		var down := "L" if feet.L.y < feet.R.y else "R"
		if prev.has(down) and f % n != 0:
			speeds.append(-(feet[down].z - prev[down].z) * 30.0)
		prev = feet
	speeds.sort()
	m.walk_ground_speed_m_s = snappedf(speeds[speeds.size() / 2], 0.0001)
	# Dig: where the pick's grip is at impact.
	await _pose(v, "dig", 11)
	var grip := _world(v, "R_Tool")
	m.dig_impact_grip_m = [snappedf(grip.x, 0.001), snappedf(grip.y, 0.001), snappedf(grip.z, 0.001)]
	# Climb up: how far each planted hand or foot moves in the world while the clip plants it.
	# The right fist is R_Tool, the point the build script plants; the left fist is a point it
	# carries on L_Forearm, not a bone, so it is left out.
	var bones := {"hand_R": "R_Tool", "foot_L": "L_Foot", "foot_R": "R_Foot"}
	var drift := {}
	var hang := {}
	for key in bones:
		var worst := 0.0
		for span in _clips.climb_up.planted[key]:
			var start := Vector3.ZERO
			for f in range(span[0], span[1] + 1):
				await _pose(v, "climb_up", f)
				var p := _world(v, bones[key])
				if f == span[0]:
					start = p
				worst = maxf(worst, p.distance_to(start))
				if f == 30 and key.begins_with("hand"):
					hang[key] = snappedf((p.y - 1.0) * 100.0, 0.1)
		drift[key] = snappedf(worst * 100.0, 0.1)
	m.climb_up_planted_drift_cm = drift
	m.climb_up_hand_height_over_ledge_cm_at_frame_30 = hang
	await _pose(v, "idle", 0)
	m.head_joint_height_m = snappedf(_world(v, "Head").y, 0.001)
	return m


# --- Sheets -------------------------------------------------------------------------------------


func _grab(crop: Rect2i) -> Image:
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image().get_region(crop)
	img.resize(TILE.x, TILE.y, Image.INTERPOLATE_BILINEAR)
	return img


func _save_sheet(name: String, rows: Array, cols: int) -> void:
	var sheet := Image.create(TILE.x * cols, TILE.y * rows.size(), false, Image.FORMAT_RGB8)
	sheet.fill(Color.WHITE)
	for r in rows.size():
		for c in (rows[r] as Array).size():
			var tile: Image = rows[r][c]
			tile.convert(Image.FORMAT_RGB8)
			sheet.blit_rect(tile, Rect2i(Vector2i.ZERO, TILE), Vector2i(c * TILE.x, r * TILE.y))
	var path := out_dir.path_join(name + ".png")
	print("variants: saved %s (%s)" % [path, error_string(sheet.save_png(path))])


func _aim(target: Vector3, dir: Vector3, size: float) -> void:
	_cam.size = size
	_cam.look_at_from_position(target + dir.normalized() * 20.0, target)


func _crop() -> Rect2i:
	var vp := get_viewport().get_visible_rect().size
	var h := int(vp.y * 0.96)
	var w := int(h * float(TILE.x) / TILE.y)
	return Rect2i(int(vp.x - w) / 2, int(vp.y - h) / 2, w, h)


func _run() -> void:
	var rows := []
	var made := []
	if _measure_only:
		for spec in VARIANTS:
			made.append(_make(spec.colors, spec.build, spec.accessory))
		await _measure_all(made)
		return
	# Colours alone, on the original build: front, three-quarter, back.
	if _only_clip == "":
		for colors in COLORINGS:
			var v := _make(colors, "origine", "")
			var row := []
			for dir in [Vector3(0, 0.25, 1), Vector3(1, 0.3, 1), Vector3(-0.3, 0.25, -1)]:
				await _pose(v, "idle", 0)
				_aim(Vector3(0, 0.62, 0), dir, 1.3)
				await _pose(v, "idle", 0)
				row.append(await _grab(_crop()))
			rows.append(row)
			v.root.queue_free()
		_save_sheet("colours", rows, 3)

	# Each variant through each clip; then its measures.
	for spec in VARIANTS:
		made.append(_make(spec.colors, spec.build, spec.accessory))
	for v in made:
		v.root.visible = false
	for clip in CLIP_FRAMES:
		if _only_clip != "" and clip != _only_clip:
			continue
		rows = []
		_block.visible = clip == "climb_up"
		for v in made:
			v.root.visible = true
			var row := []
			for f in CLIP_FRAMES[clip]:
				if clip == "climb_up":
					_aim(Vector3(0, 0.95, 0.6), Vector3(1, 0.4, -0.6), 2.6)
				else:
					_aim(Vector3(0, 0.62, 0.05), Vector3(1, 0.3, 0.75), 1.5)
				await _pose(v, clip, f)
				await _pose(v, clip, f)
				row.append(await _grab(_crop()))
			rows.append(row)
			v.root.visible = false
		_save_sheet("clip_" + clip, rows, (CLIP_FRAMES[clip] as Array).size())
	_block.visible = false
	if _only_clip != "":
		return

	# The four side by side at the game's camera (isometric, orthographic), zoom 8 and 12.
	for i in made.size():
		var v: Dictionary = made[i]
		v.root.visible = true
	for zoom in [8.0, 12.0]:
		var tiles := []
		for phase in ["idle", "walk", "dig"]:
			for i in made.size():
				var v: Dictionary = made[i]
				await _pose(v, phase, [0, 20, 11][["idle", "walk", "dig"].find(phase)] + 7 * i)
				v.root.position = Vector3((i - 1.5) * 1.1, 0, 0)
			var dir := Basis.from_euler(Vector3(deg_to_rad(-35.264), deg_to_rad(-45.0), 0)) * Vector3.BACK
			_aim(Vector3(0, 0.6, 0), dir, zoom)
			await RenderingServer.frame_post_draw
			await RenderingServer.frame_post_draw
			var vp := get_viewport().get_texture().get_image()
			var w := int(vp.get_width() * 0.5)
			var h := int(vp.get_height() * 0.5)
			var img := vp.get_region(Rect2i((vp.get_width() - w) / 2, (vp.get_height() - h) / 2, w, h))
			tiles.append(img)
		var sheet := Image.create(tiles[0].get_width() * 3, tiles[0].get_height(), false, Image.FORMAT_RGB8)
		for i in tiles.size():
			var t: Image = tiles[i]
			t.convert(Image.FORMAT_RGB8)
			sheet.blit_rect(t, Rect2i(Vector2i.ZERO, t.get_size()), Vector2i(i * t.get_width(), 0))
		var path := out_dir.path_join("lineup_zoom%d.png" % int(zoom))
		print("variants: saved %s (%s)" % [path, error_string(sheet.save_png(path))])

	await _measure_all(made)


func _measure_all(made: Array) -> void:
	for i in made.size():
		var v: Dictionary = made[i]
		for j in made.size():
			made[j].root.visible = j == i
		_metrics[VARIANTS[i].name] = await _measure(v)
		print("variants: ", VARIANTS[i].name, " ", JSON.stringify(_metrics[VARIANTS[i].name]))
