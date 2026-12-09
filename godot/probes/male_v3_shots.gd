extends Node
## Probe only (phase B1 of the modular bases, assets/characters/dwarf-male-v3/manifest.json):
## screenshots of the `male_v3` base in the character creator, driven through the creator's own
## functions (creator.gd, stage.gd), without changing them. Virtual display only:
##
##     tools/xvfb-godot --path godot res://probes/male_v3_shots.tscn -- --out="$PWD/out/male_v3"
##
## Writes: turntable front and back; the hands view (both, then right) at idle; the right hand
## through the dig (grip close-ups); climb_up with the ledge and ramp_up as contact sheets; the
## game view at its default zoom (and a 4x crop); three recolourings of skin, underwear and eyes
## (whole body and face). Exit code 1 if the base does not load or a colour zone is missing.

const CREATOR := preload("res://creator/creator.tscn")
const Stage := preload("res://creator/stage.gd")
const BASE := "male_v3"
const FREE := Rect2i(340, 40, 600, 640)  # between the creator's side panels at 1280x720
const TILE := Vector2i(300, 400)
const VARIANTS := [
	{"name": "a", "skin": "#f3d2b8", "underwear": "#4a6fa8", "iris": "#4a78b0"},
	{"name": "b", "skin": "#a26b4f", "underwear": "#b8433f", "iris": "#4f7d4a"},
	{"name": "c", "skin": "#5c3a2b", "underwear": "#d8b448", "iris": "#b07a2a"},
]

var creator: Node
var _dir := ""
var _failures := PackedStringArray()


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out="):
			_dir = arg.trim_prefix("--out=")
	if _dir == "" or DisplayServer.get_name() != "X11":
		push_error("male_v3 shots: run with tools/xvfb-godot and --out=<dir> (display is %s)" % DisplayServer.get_name())
		get_tree().quit(1)
		return
	DirAccess.make_dir_recursive_absolute(_dir)
	creator = CREATOR.instantiate()
	add_child(creator)
	_run.call_deferred()


func _run() -> void:
	if creator.catalogue.base(BASE).is_empty():
		_fail("no base %s in the catalogue: %s" % [BASE, creator.catalogue.errors])
		_finish()
		return
	creator.set_base(BASE)
	creator.reset_look()
	if not creator.rig.errors.is_empty():
		_fail("base %s does not load: %s" % [BASE, creator.rig.errors])
		_finish()
		return
	creator._refresh_base()
	print("male_v3 shots: clips ", creator.rig.clip_names(), ", zones ",
		creator.rig.base.colours.map(func(z): return z.id), ", references ", creator.rig.reference_colours())
	creator.playing = false

	# 1. Turntable, with the UI, then front and back alone.
	await _pose("idle", 0)
	await _shot("01_ui_turntable")
	creator.ui_layer.visible = false
	for spec in [["02_front", 0.0], ["02b_back", 180.0], ["02c_three_quarter", 35.0]]:
		creator.stage.set_orbit(spec[1], -6.0, 3.2)
		await _pose("idle", 0)
		await _shot(spec[0])

	# 2. Hands view: both, then right, at idle (bare open hands, fingers visible).
	creator.ui_layer.visible = true
	creator.set_hand(-1)
	await _pose("idle", 0)
	await _shot("03_hands_both_idle")
	creator.set_hand(1)
	await _pose("idle", 0)
	await _shot("03b_hands_right_idle")

	# 3. The dig's grip: the right hand through the strike.
	creator.ui_layer.visible = false
	creator.show_props = false  # the rock would hide the hand at the impact
	creator.set_hand(1)
	creator.stage.set_orbit(-60.0, -10.0, 0.75)
	await _sheet("dig", [0, 3, 5, 8, 11, 14], -1.0, 0.0, "04_dig_grip_right_hand")
	creator.stage.set_orbit(-100.0, -5.0, 0.7)
	await _pose("dig", 11)
	await _shot("04b_dig_grip_impact_side")
	creator.show_props = true

	# 4. climb_up with its ledge (fingers on the ledge) and ramp_up, from the side.
	creator.set_view(Stage.View.TURNTABLE)
	await _sheet("climb_up", [0, 14, 20, 26, 32, 40, 47, 60], 95.0, 4.6, "05_climb_up")
	creator.set_clip("climb_up")
	creator.stage.set_orbit(130.0, -25.0, 2.0)
	await _pose("climb_up", 32)
	await _shot("05b_climb_up_hands_on_ledge")
	await _sheet("ramp_up", [0, 18, 36, 54, 72, 90], 95.0, 7.5, "06_ramp_up")

	# 5. The game view at its default zoom, and a 4x crop of the dwarf.
	creator.ui_layer.visible = true
	creator.set_view(Stage.View.GAME)
	creator.stage.reset_view()
	await _pose("idle", 0)
	var img := await _shot("07_game_view")
	var crop := img.get_region(Rect2i(640 - 80, 360 - 60, 160, 120))
	crop.resize(640, 480, Image.INTERPOLATE_NEAREST)
	_save(crop, "07b_game_view_crop_x4")
	await _pose("walk", 20)
	await _shot("07c_game_view_walk")

	# 6. Recolourings: skin (shared), underwear and eyes (the base's zones).
	creator.set_view(Stage.View.TURNTABLE)
	creator.set_clip("idle")
	for v in VARIANTS:
		creator.set_colour("shared", "skin", Color(v.skin))
		creator.set_colour("base", "underwear", Color(v.underwear))
		creator.set_colour("base", "iris", Color(v.iris))
		creator.ui_layer.visible = true
		creator.stage.focus = Vector3(0, 0.6, 0)
		creator.stage.set_orbit(20.0, -6.0, 3.2)
		await _pose("idle", 0)
		await _shot("08_recolour_%s" % v.name)
		creator.ui_layer.visible = false
		creator.stage.focus = Vector3(0, 0.98, 0)
		creator.stage.set_orbit(0.0, -4.0, 0.9)
		await _pose("idle", 0)
		await _shot("08_recolour_%s_face" % v.name)
	_finish()


func _finish() -> void:
	if _failures.is_empty():
		print("male_v3 shots: done, images in ", _dir)
		get_tree().quit(0)
	else:
		for f in _failures:
			printerr("male_v3 shots: FAIL ", f)
		get_tree().quit(1)


func _pose(clip: String, frame: int) -> void:
	if creator.clip != clip:
		creator.set_clip(clip)
	creator.t = frame / 30.0
	creator.playing = false
	for i in 4:
		await get_tree().process_frame


func _shot(name: String) -> Image:
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image()
	_save(img, name)
	return img


func _save(img: Image, name: String) -> void:
	var path := _dir.path_join(name + ".png")
	if img.save_png(path) != OK:
		_fail("could not save " + path)
	else:
		print("male_v3 shots: saved ", path)


## One row of frames of `clip`; yaw < 0 keeps the current view (the hands view), else a side
## turntable at `yaw` and `distance`.
func _sheet(clip: String, frames: Array, yaw: float, distance: float, name: String) -> void:
	creator.set_clip(clip)
	if yaw >= 0.0:
		creator.stage.set_orbit(yaw, -14.0, distance)
	var sheet := Image.create(TILE.x * frames.size(), TILE.y, false, Image.FORMAT_RGB8)
	for i in frames.size():
		await _pose(clip, frames[i])
		await RenderingServer.frame_post_draw
		var img := get_viewport().get_texture().get_image().get_region(FREE)
		img.convert(Image.FORMAT_RGB8)
		img.resize(TILE.x, TILE.y, Image.INTERPOLATE_BILINEAR)
		sheet.blit_rect(img, Rect2i(Vector2i.ZERO, TILE), Vector2i(i * TILE.x, 0))
	_save(sheet, name + "_sheet")


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("male_v3 shots: " + message)
