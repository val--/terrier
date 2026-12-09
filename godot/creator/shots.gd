extends Node
## Scripted screenshots and checks of the character creator (creator.gd `--shots=<dir>`), on a
## virtual display only:
##
##     tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/creator"
##
## Writes the UI with the legacy dwarf, rigid placeholders worn (walking, and at the dig's impact
## from the side), the skinned binding test, the game view (default zoom, a 4x crop of it, zoom
## 12), the hands close-ups, contact sheets of both climbs, both ramps and the dig with their
## props, then quits. Exit code 1 if the catalogue has a problem, a piece does not go on, a
## skinned piece is not bound to the base's skeleton, a hidden slot shows, the wearing rules
## break, or a preset does not come back the same after saving and loading.
##
## The binding test loads skinned shells from TEST_SKINNED, a folder outside the catalogue (the
## user never sees them), puts them on, checks and shoots them, then takes them out again.

const Stage := preload("res://creator/stage.gd")
## The area between the two side panels at 1280x720, where the dwarf is.
const FREE := Rect2i(340, 40, 600, 640)
const TILE := Vector2i(300, 400)
const TEST_SKINNED := "res://creator/tests/skinned"

var creator: Node
var _dir := ""
var _failures := PackedStringArray()


func run() -> void:
	_dir = creator.shots_dir
	if DisplayServer.get_name() != "X11":
		push_error("creator shots: run them with tools/xvfb-godot only (display is %s)" % DisplayServer.get_name())
		get_tree().quit(1)
		return
	DirAccess.make_dir_recursive_absolute(_dir)
	var cat = creator.catalogue
	for e in cat.errors:
		_fail("catalogue: " + e)
	print("creator shots: %d base(s); pieces per slot: %s" % [cat.bases.size(),
		JSON.stringify(cat.slot_ids.map(func(s): return "%s %d" % [s, cat.parts[s].size()]))])
	_check_rules()
	creator.playing = false

	# 1. The UI with the legacy dwarf as he is.
	creator.reset_look()
	await _pose("idle", 0)
	await _shot("01_ui_legacy")
	print("creator shots: zone references (sRGB, from the texture and mask): ", creator.rig.reference_colours())

	# The legacy base has fused clothes: no top, bottom or footwear in the user's catalogue.
	for slot in ["top", "bottom", "footwear"]:
		if not cat.pieces_for(slot, creator.state.base).is_empty():
			_fail("%s: the legacy base should offer no pieces in the catalogue" % slot)

	# 2. Rigid placeholders: hood on Head (hides the bun), pack on Spine02, long beard on Head.
	for spec in [["headwear", "hood_placeholder"], ["back", "pack_placeholder"], ["hair", "bun_placeholder"],
			["beard", "long_beard_placeholder"]]:
		creator.equip(spec[0], spec[1])
		if not creator.state.parts.has(spec[0]):
			_fail("could not put on %s/%s: %s" % [spec[0], spec[1], creator.rig.errors])
	_check_hidden("hair")
	creator.set_colour("shared", "skin", Color("e8b896"))
	await _pose("walk", 20)
	await _shot("02_rigid_placeholders")
	creator.stage.set_orbit(90.0, -6.0, 3.4)
	await _pose("dig", 11)
	await _shot("02b_dig_impact_side")
	await _binding_test()
	creator.equip("back", "")

	# The user's view of the "weird hand": idle frame 280, turntable from the dwarf's left-front.
	creator.ui_layer.visible = false
	creator.stage.set_orbit(35.0, -10.0, 2.6)
	await _pose("idle", 280)
	var user := await _shot("04c_user_angle_idle280")
	var arm := user.get_region(Rect2i(740, 300, 220, 260))
	arm.resize(440, 520, Image.INTERPOLATE_NEAREST)
	_save(arm, "04c_user_angle_idle280_arm_x2")
	creator.ui_layer.visible = true
	creator.stage.reset_view()

	# 3. The game view: the game's camera at its default zoom (and a 4x crop of the middle), then 12.
	creator.set_view(Stage.View.GAME)
	await _pose("idle", 0)
	var img := await _shot("03_game_view")
	var crop := img.get_region(Rect2i(640 - 80, 360 - 60, 160, 120))
	crop.resize(640, 480, Image.INTERPOLATE_NEAREST)
	_save(crop, "03b_game_view_crop_x4")
	creator.stage.game_zoom = 12.0
	await _pose("idle", 0)
	await _shot("03c_game_view_zoom12")
	creator.stage.game_zoom = Stage.GAME_ZOOM_DEFAULT
	await _pose("walk", 20)
	await _shot("03d_game_view_walk")

	# 4. Hands, bare (the base's own), idle and at the dig's impact.
	creator.set_view(Stage.View.HANDS)
	for spec in [[0, "left"], [1, "right"], [-1, "both"]]:
		creator.set_hand(spec[0])
		await _pose("idle", 0)
		await _shot("04_hands_" + spec[1])
	creator.set_hand(1)
	await _pose("dig", 11)
	await _shot("04b_hands_right_dig_impact")
	creator.set_hand(0)

	# 5. Clips with their props, from the side and from the game's corner.
	creator.set_view(Stage.View.TURNTABLE)
	await _sheet("climb_up", [0, 10, 20, 26, 32, 40, 50, 60], 95.0, 4.6, "05_climb_up")
	await _sheet("climb_up", [0, 20, 32, 44, 60], 135.0, 4.8, "05b_climb_up_corner")
	await _sheet("climb_down", [0, 8, 14, 20, 26, 36], 95.0, 4.6, "06_climb_down")
	await _sheet("ramp_up", [0, 18, 36, 54, 72, 90, 108, 126], 95.0, 7.5, "07_ramp_up")
	await _sheet("ramp_down", [0, 11, 22, 33, 44, 55, 66, 77], 95.0, 6.5, "07b_ramp_down")
	await _sheet("dig", [0, 3, 5, 8, 10, 11, 13, 16], 115.0, 3.4, "08_dig")
	creator.set_clip("climb_up")
	creator.stage.set_orbit(90.0, -8.0, 4.6)
	await _pose("climb_up", 30)
	await _shot("05c_climb_up_ui")

	# 6. Presets: save, reset, load, compare.
	var before: Dictionary = creator.state.duplicate(true)
	var path: String = creator.save_preset("Shots round trip", _dir)
	creator.reset_look()
	if path == "" or not creator.load_preset(path):
		_fail("preset round trip: could not save or load " + path)
	elif JSON.stringify(creator.state, "", true) != JSON.stringify(before, "", true):
		_fail("preset round trip changed the look:\n  %s\n  %s" % [JSON.stringify(before, "", true), JSON.stringify(creator.state, "", true)])
	else:
		print("creator shots: preset round trip ok (%s)" % path)
	# Every preset in the project loads with all it names.
	for p in creator.preset_files():
		var d: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(p))
		if not creator.load_preset(p) or creator.state.parts.size() != d.get("parts", {}).size() \
				or not creator.rig.errors.is_empty():
			_fail("preset %s does not load whole: %s" % [p, creator.state])
		else:
			print("creator shots: preset ok: ", p)
	await _pose("idle", 0)
	await _shot("09a_example_preset")

	# 7. Randomise a few times: every piece it picks must go on.
	for i in 5:
		creator.randomise()
		if not creator.rig.errors.is_empty():
			_fail("randomise: " + str(creator.rig.errors))
	creator.set_view(Stage.View.TURNTABLE)
	creator.stage.reset_view()
	await _pose("idle", 0)
	await _shot("09_randomised")

	if _failures.is_empty():
		print("creator shots: all checks passed, images in ", _dir)
		get_tree().quit(0)
	else:
		for f in _failures:
			printerr("creator shots: FAIL ", f)
		get_tree().quit(1)


## Skinned binding test: shells cut from the legacy dwarf's own mesh (test-only, not in the
## catalogue) go on, are bound to the base's skeleton, and are shot walking and mid-climb; then
## they come off and leave the catalogue again.
func _binding_test() -> void:
	var cat = creator.catalogue
	var shells: Array = cat.load_parts(TEST_SKINNED)
	for e in cat.errors:
		_fail("binding test catalogue: " + e)
	if shells.size() != 3:
		_fail("binding test: expected 3 shells in %s, read %d" % [TEST_SKINNED, shells.size()])
	for p in shells:
		creator.equip(p.slot, p.id)
		if not creator.state.parts.has(p.slot):
			_fail("binding test: could not put on %s: %s" % [p.id, creator.rig.errors])
	_check_skinned()
	creator.ui_layer.visible = false
	creator.stage.set_orbit(40.0, -10.0, 3.2)
	await _pose("walk", 20)
	await _shot("02c_binding_test_walk")
	creator.set_clip("climb_up")
	creator.stage.set_orbit(95.0, -14.0, 4.6)
	await _pose("climb_up", 32)
	await _shot("02d_binding_test_climb")
	creator.ui_layer.visible = true
	for p in shells:
		creator.equip(p.slot, "")
		cat.parts[p.slot].erase(p)
	creator.set_clip("idle")
	creator.stage.reset_view()


## Every skinned piece's meshes are bound to the base's skeleton, with every bind on a bone of it.
func _check_skinned() -> void:
	var skel: Skeleton3D = creator.rig.skeleton
	var found := 0
	for mi in skel.get_children():
		if mi is MeshInstance3D and mi.skin != null and mi.name.begins_with("Slot_"):
			found += 1
			if mi.get_node_or_null(mi.skeleton) != skel:
				_fail("%s is not bound to the base's skeleton" % mi.name)
			for i in mi.skin.get_bind_count():
				if skel.find_bone(mi.skin.get_bind_name(i)) < 0:
					_fail("%s binds a bone the base lacks: %s" % [mi.name, mi.skin.get_bind_name(i)])
	if found < 3:
		_fail("expected the three skinned placeholders on the skeleton, found %d" % found)
	else:
		print("creator shots: %d skinned meshes bound to the base skeleton" % found)


func _check_hidden(slot: String) -> void:
	var hidden: Dictionary = creator.catalogue.hidden_slots(creator.state.parts)
	if not hidden.has(slot):
		_fail("%s should be hidden by the headwear" % slot)
	for node in creator.rig._slot_nodes.get(slot, []):
		if node.visible:
			_fail("%s is hidden by %s but still shown" % [slot, hidden.get(slot)])


## The wearing rules on plain data, with a made-up conflicting piece.
func _check_rules() -> void:
	var cat = creator.catalogue
	var fake := {"id": "test_cape", "slot": "back", "name": "Test cape", "conflicts": ["headwear"], "hides": ["hair"],
		"bases": [], "colours": [], "mode": "rigid", "placeholder": true}
	cat.parts["back"].append(fake)
	var worn := {}
	cat.equip(worn, "headwear", "hood_placeholder")
	cat.equip(worn, "hair", "bun_placeholder")
	var removed: Array = cat.equip(worn, "back", "test_cape")
	if removed != ["headwear"] or worn.has("headwear") or not worn.has("back"):
		_fail("conflicts: a back piece conflicting with headwear left %s (removed %s)" % [worn.keys(), removed])
	cat.equip(worn, "headwear", "hat_placeholder")  # conflict the other way round
	if worn.has("back") or not worn.has("headwear"):
		_fail("conflicts: headwear did not take off the conflicting back piece: %s" % [worn.keys()])
	var hidden: Dictionary = cat.hidden_slots(worn)
	if hidden.size() != 1 or hidden.get("hair") != "Wide hat":
		_fail("hides: expected the hat to hide the hair, got %s" % hidden)
	cat.parts["back"].erase(fake)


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
	var err := img.save_png(path)
	if err != OK:
		_fail("could not save %s: %s" % [path, error_string(err)])
	else:
		print("creator shots: saved ", path)


## One row of frames of `clip` (30 fps frame numbers), from a fixed turntable angle, cropped to the
## free middle of the screen; frames also saved alone under <name>/.
func _sheet(clip: String, frames: Array, yaw: float, distance: float, name: String) -> void:
	creator.set_clip(clip)
	creator.stage.set_orbit(yaw, -14.0, distance)
	creator.ui_layer.visible = false
	var sheet := Image.create(TILE.x * frames.size(), TILE.y, false, Image.FORMAT_RGB8)
	DirAccess.make_dir_recursive_absolute(_dir.path_join(name))
	for i in frames.size():
		await _pose(clip, frames[i])
		await RenderingServer.frame_post_draw
		var img := get_viewport().get_texture().get_image().get_region(FREE)
		img.convert(Image.FORMAT_RGB8)
		img.save_png(_dir.path_join(name).path_join("f%03d.png" % frames[i]))
		img.resize(TILE.x, TILE.y, Image.INTERPOLATE_BILINEAR)
		sheet.blit_rect(img, Rect2i(Vector2i.ZERO, TILE), Vector2i(i * TILE.x, 0))
	creator.ui_layer.visible = true
	_save(sheet, name + "_sheet")


func _fail(message: String) -> void:
	_failures.append(message)
	push_error("creator shots: " + message)
