extends Node
## Scripted screenshots and checks of the character creator (creator.gd `--shots=<dir>`), on a
## virtual display only:
##
##     tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/creator"
##
## Writes the UI as the creator opens (start preset, placeholders not offered), then, with the
## placeholders offered, the UI with the legacy dwarf, rigid placeholders worn (walking, and at the
## dig's impact from the side), the skinned binding test, the game view (default zoom, a 4x crop
## of it, zoom 12), the hands close-ups, contact sheets of both climbs, both ramps and the dig
## with their props, the regions test, a sheet of every skin swatch per base, then quits. Exit
## code 1 if the catalogue has a problem, the creator does not open on its start preset and
## default base (listed first) or offers a placeholder before "Show placeholders" is ticked, a
## piece does not go on, a skinned piece is not bound to the base's skeleton, a hidden slot shows, the wearing rules break, the game view is not at the game's
## default zoom, the body shows under a piece covering it (or a region next to it does not), the
## skin swatches do not render as an ordered range of skin tones, a preset does not come back
## the same after saving and loading, or the face test fails (`_face_test`). `--only=face` runs
## it alone; `--only=anim` runs the gesture clips' test alone (`_anim_test`; paused, it needs a
## base built with build_dwarf.py --gestures):
##
##     tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/face-rig/v2" --only=face
##     tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/anim-batch" --only=anim
##
## The binding test loads skinned shells from TEST_SKINNED, a folder outside the catalogue (the
## user never sees them), puts them on, checks and shoots them, then takes them out again. The
## regions test does the same with a male_v3 shell from TEST_REGIONS that covers the torso.

const Stage := preload("res://creator/stage.gd")
const FaceLayer := preload("res://creator/face_layer.gd")
## The area between the two side panels at 1280x720, where the dwarf is.
const FREE := Rect2i(340, 40, 600, 640)
const TILE := Vector2i(300, 400)
const TEST_SKINNED := "res://creator/tests/skinned"
const TEST_REGIONS := "res://creator/tests/regions"
## Head layering test pieces (build_head_pieces.gd): a hair cap with regions, eyebrows, moustache.
const TEST_HEAD := "res://creator/tests/head"
## What a hard hat covers of the hair in the head test, and what must still show under it.
const HAT_COVERS := ["hair_top", "hair_sides"]
const HAT_KEEPS := ["hair_back", "hair_long"]
## The base with fused clothes: the rigid placeholders and the binding test's shells are cut from
## it (the shells' sidecars name it too).
const LEGACY := "legacy_miner"
## The region the TEST_REGIONS shell covers, and the regions next to it (base.json names).
const COVERED := "torso"
const NEIGHBOURS := ["head", "upper_arms", "hips"]
## Share of a neighbour region's pixels that must render as without the cover (edges may blend).
const NEIGHBOUR_KEPT := 0.98
## Skin swatch checks, on the skin's pixels (those that change between the lightest and darkest
## swatch): a pixel is "near white" with every channel at least NEAR_WHITE_MIN and a spread of at
## most NEAR_WHITE_SPREAD (sRGB, 0-255). The recolour may show NEAR_WHITE_MARGIN (a share of the
## skin) more of them than the flat swatch colour does under the same light.
const NEAR_WHITE_MIN := 230
const NEAR_WHITE_SPREAD := 25
const NEAR_WHITE_MARGIN := 0.02
## Skin hue and saturation, on the same pixels, from the mean rendered colour: each swatch must
## render within SKIN_HUE_TOLERANCE degrees of its own hue, and keep at least as large a share of
## its saturation as the base's original texture keeps of its own (its skin zone's mean albedo)
## under the same light, less SKIN_SAT_MARGIN.
const SKIN_HUE_TOLERANCE := 8.0
const SKIN_SAT_MARGIN := 0.05
## Face under the hat (the start preset, 3/4 front): skin in the sun's shadow (the brim's) must
## stay within SHADE_HUE_TOLERANCE degrees of the lit skin's hue and keep SHADE_SAT_KEPT of its
## saturation (skin in shade, not grey); each eyebrow piece must still show under the hat on at
## least BROW_KEPT of the pixels it shows on without it (both counted with the sun's shadows off).
const SHADE_HUE_TOLERANCE := 10.0
const SHADE_SAT_KEPT := 0.7
const BROW_KEPT := 0.7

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
	if "--only=face" in OS.get_cmdline_user_args():
		await _face_test()
		_finish()
		return
	if "--only=anim" in OS.get_cmdline_user_args():
		await _anim_test()
		_finish()
		return
	print("creator shots: %d base(s); pieces per slot: %s" % [cat.bases.size(),
		JSON.stringify(cat.slot_ids.map(func(s): return "%s %d" % [s, cat.parts[s].size()]))])
	_check_rules()

	# 0. The UI as the creator opens, still playing; then what it opened on.
	for i in 8:
		await get_tree().process_frame
	await _shot("00_ui_at_start")
	_check_start()
	creator.playing = false

	# 1. The UI with the legacy dwarf as he is; the placeholders offered from here on.
	creator.set_show_placeholders(true)
	creator.state.base = LEGACY
	creator.reset_look()
	await _pose("idle", 0)
	await _shot("01_ui_legacy")
	print("creator shots: zone references (sRGB, from the texture and mask): ", creator.rig.reference_colours())

	# The legacy base has fused clothes: no top, bottom or footwear in the user's catalogue.
	for slot in ["top", "bottom", "footwear"]:
		if not cat.pieces_for(slot, creator.state.base).is_empty():
			_fail("%s: the legacy base should offer no pieces in the catalogue" % slot)

	# 2. Rigid placeholders: hood on Head, pack on Spine02, bun, long beard on Head. The bun has no
	# region map, so the hood (covering hair regions) leaves it shown.
	for spec in [["headwear", "hood_placeholder"], ["back", "pack_placeholder"], ["hair", "bun_placeholder"],
			["beard", "long_beard_placeholder"]]:
		creator.equip(spec[0], spec[1])
		if not creator.state.parts.has(spec[0]):
			_fail("could not put on %s/%s: %s" % [spec[0], spec[1], creator.rig.errors])
	creator.set_colour("shared", "skin", Color("e8a47d"))  # Peach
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
	if creator.stage.camera.size != Stage.CameraRig.ZOOM_DEFAULT:
		_fail("game view: zoom %.1f, the game's default is %.1f (camera_rig.gd ZOOM_DEFAULT)" % [
			creator.stage.camera.size, Stage.CameraRig.ZOOM_DEFAULT])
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

	# 5b. Body regions hidden under a covering piece; hair regions under a hard hat; every skin
	# swatch on every base.
	await _regions_test()
	await _head_test()
	await _face_shade_test()
	await _skin_swatches()

	# 6. Presets: save (format 2: identity and equipment apart), reset, load, compare; with an
	# identity piece, equipment, and a separate beard colour.
	for spec in [["beard", "beard_b"], ["top", "tunic_a"]]:
		if not cat.part(spec[0], spec[1]).is_empty():
			creator.equip(spec[0], spec[1])
	for s in cat.shared:
		if s.follows != "":
			creator.set_separate(s.id, true)
			creator.set_colour("shared", s.id, cat.palette(s.palette)[-1].colour)
	var before: Dictionary = creator.state.duplicate(true)
	var path: String = creator.save_preset("Shots round trip", _dir)
	creator.reset_look()
	var saved: Variant = JSON.parse_string(FileAccess.get_file_as_string(path)) if path != "" else null
	if not saved is Dictionary or saved.get("format") != creator.PRESET_FORMAT \
			or not saved.get("identity", {}).has("base") or not saved.get("equipment") is Dictionary \
			or saved.identity.parts.keys().any(func(k): return cat.section_of(k) != "identity") \
			or saved.equipment.parts.keys().any(func(k): return cat.section_of(k) != "equipment"):
		_fail("preset round trip: %s does not keep identity and equipment apart: %s" % [path, saved])
	if path == "" or not creator.load_preset(path):
		_fail("preset round trip: could not save or load " + path)
	elif JSON.stringify(creator.state, "", true) != JSON.stringify(before, "", true):
		_fail("preset round trip changed the look:\n  %s\n  %s" % [JSON.stringify(before, "", true), JSON.stringify(creator.state, "", true)])
	else:
		print("creator shots: preset round trip ok (%s, format %d)" % [path, saved.format])
	# Every preset in the project loads with all it names (format 2, or 1).
	for p in creator.preset_files():
		var d: Dictionary = creator.flat_preset(JSON.parse_string(FileAccess.get_file_as_string(p)))
		if d.is_empty() or not creator.load_preset(p) or creator.state.parts.size() != d.parts.size() \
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

	await _face_test()
	_finish()


func _finish() -> void:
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


## Regions test on the first base with body regions: the TEST_REGIONS shell (covers COVERED)
## goes on and the body stops drawing that region, while NEIGHBOURS still draw; a piece hiding the
## shell, or taking it off, draws it again. Shots: the shell on (10), and the body with the shell's
## own meshes turned off (10b). Pixels are compared with the sun's shadows off, so each surface's
## shade depends on itself alone: a region's pixels are those it draws, alone, exactly as in the
## whole body (the front-most surface there), and that change when it alone is hidden.
func _regions_test() -> void:
	var cat = creator.catalogue
	var with_regions: Array = cat.bases.filter(func(b): return not b.regions.is_empty())
	if with_regions.is_empty():
		_fail("regions test: no base with regions in the catalogue")
		return
	var b: Dictionary = with_regions[0]
	var shells: Array = cat.load_parts(TEST_REGIONS)
	for e in cat.errors:
		_fail("regions test catalogue: " + e)
	if shells.size() != 1 or shells[0].covers != [COVERED] or not b.id in shells[0].bases:
		_fail("regions test: expected one %s shell covering %s in %s, read %s" % [b.id, COVERED, TEST_REGIONS, shells])
		for p in shells:
			cat.parts[p.slot].erase(p)
		return
	var shell: Dictionary = shells[0]
	var bit: int = 1 << b.regions.ids[COVERED]
	creator.state.base = b.id
	creator.reset_look()
	creator.ui_layer.visible = false
	creator.stage.set_orbit(0.0, -6.0, 2.8)
	creator.equip(shell.slot, shell.id)
	if not creator.state.parts.has(shell.slot):
		_fail("regions test: could not put on %s: %s" % [shell.id, creator.rig.errors])
	if creator.rig.covered_bits() != bit:
		_fail("regions test: %s on, the body hides bits %d, expected %d (%s)" % [shell.id, creator.rig.covered_bits(), bit, COVERED])
	await _pose("idle", 0)
	await _shot("10_regions_shell")
	creator.rig.set_slot_visible(shell.slot, false)
	await _pose("idle", 0)
	await _shot("10b_regions_shell_off_torso_not_drawn")
	creator.equip(shell.slot, "")
	if creator.rig.covered_bits() != 0:
		_fail("regions test: shell off, the body still hides bits %d" % creator.rig.covered_bits())

	var sun: DirectionalLight3D = creator.stage.sun
	var shadows := sun.shadow_enabled
	sun.shadow_enabled = false
	var names: Array = b.regions.ids.keys()
	var whole := await _grab_covered([])
	var empty := await _grab_covered(names)
	var front := {}
	for r in [COVERED] + NEIGHBOURS:
		var alone := await _grab_covered(names.filter(func(x): return x != r))
		front[r] = _shown_by(_same_pixels(alone, whole, empty), whole, await _grab_covered([r]))
		if front[r].size() < 300:
			_fail("regions test: region %s shows only %d px from the front" % [r, front[r].size()])

	# The shell on, its own meshes off: the torso is not drawn, the regions next to it are.
	creator.equip(shell.slot, shell.id)
	var covered := await _grab_covered(null, shell.slot)
	var torso_drawn := _kept(covered, whole, front[COVERED])
	print("creator shots: regions: %s covered, %d of its %d front px still drawn" % [COVERED, torso_drawn, front[COVERED].size()])
	if torso_drawn > 0:
		var where := []
		for i in front[COVERED]:
			if covered[i] == whole[i] and covered[i + 1] == whole[i + 1] and covered[i + 2] == whole[i + 2] and where.size() < 10:
				where.append("(%d, %d) #%02x%02x%02x" % [FREE.position.x + (i / 3) % FREE.size.x, FREE.position.y + (i / 3) / FREE.size.x, covered[i], covered[i + 1], covered[i + 2]])
		_fail("regions test: %d px of %s still drawn under %s: %s" % [torso_drawn, COVERED, shell.id, ", ".join(where)])
	for r in NEIGHBOURS:
		var kept := _kept(covered, whole, front[r])
		print("creator shots: regions: %s next to it: %d of %d px drawn" % [r, kept, front[r].size()])
		if kept < NEIGHBOUR_KEPT * front[r].size():
			_fail("regions test: %s is not drawn with %s covered (%d of %d px)" % [r, COVERED, kept, front[r].size()])

	# A piece hiding the shell: the shell covers nothing while hidden.
	var hider: Dictionary = cat.part("back", "pack_placeholder").duplicate(true)
	hider.id = "test_hides_top"
	hider.name = "Test: hides the top"
	hider.hides = [shell.slot]
	cat.parts["back"].append(hider)
	creator.equip("back", hider.id)
	if creator.rig.covered_bits() != 0:
		_fail("regions test: shell hidden by %s, the body still hides bits %d" % [hider.id, creator.rig.covered_bits()])
	var hidden := await _grab_covered(null)
	var back_drawn := _kept(hidden, whole, front[COVERED])
	if back_drawn < NEIGHBOUR_KEPT * front[COVERED].size():
		_fail("regions test: shell hidden, %s drawn on %d of %d px only" % [COVERED, back_drawn, front[COVERED].size()])
	creator.equip("back", "")
	if creator.rig.covered_bits() != bit:
		_fail("regions test: hider off, the shell's cover is not back (bits %d)" % creator.rig.covered_bits())
	creator.equip(shell.slot, "")
	var bare := await _grab_covered(null)
	if _kept(bare, whole, front[COVERED]) < NEIGHBOUR_KEPT * front[COVERED].size():
		_fail("regions test: shell off, %s not drawn again" % COVERED)
	cat.parts["back"].erase(hider)
	cat.parts[shell.slot].erase(shell)
	sun.shadow_enabled = shadows
	creator.ui_layer.visible = true
	creator.state.base = cat.default_base
	creator.reset_look()


## The free middle of the screen as RGB8 bytes, a few frames after setting the body's hidden
## regions to `names` (null: as the creator set them) and hiding `slot`'s piece if given.
func _grab_covered(names: Variant, slot := "") -> PackedByteArray:
	if names != null:
		creator.rig.set_covered(names)
	if slot != "":
		creator.rig.set_slot_visible(slot, false)
	await _pose("idle", 0)
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image().get_region(FREE)
	img.convert(Image.FORMAT_RGB8)
	return img.get_data()


## Byte offsets of the pixels where `a` equals `b` and differs from `empty`.
func _same_pixels(a: PackedByteArray, b: PackedByteArray, empty: PackedByteArray) -> PackedInt32Array:
	var out := PackedInt32Array()
	for i in range(0, a.size(), 3):
		if a[i] == b[i] and a[i + 1] == b[i + 1] and a[i + 2] == b[i + 2] \
				and (a[i] != empty[i] or a[i + 1] != empty[i + 1] or a[i + 2] != empty[i + 2]):
			out.append(i)
	return out


## The `pixels` that change in `whole` when the region is hidden (`without`): those it really
## shows, not those where something in front of it happens to have its exact colour (the chin
## over the chest).
func _shown_by(pixels: PackedInt32Array, whole: PackedByteArray, without: PackedByteArray) -> PackedInt32Array:
	var out := PackedInt32Array()
	for i in pixels:
		if whole[i] != without[i] or whole[i + 1] != without[i + 1] or whole[i + 2] != without[i + 2]:
			out.append(i)
	return out


## How many of `pixels` show in `img` what they show in `whole`.
func _kept(img: PackedByteArray, whole: PackedByteArray, pixels: PackedInt32Array) -> int:
	var n := 0
	for i in pixels:
		if img[i] == whole[i] and img[i + 1] == whole[i + 1] and img[i + 2] == whole[i + 2]:
			n += 1
	return n


## Head layers on the base the test pieces fit (TEST_HEAD, outside the catalogue): the hair cap
## with its region map, eyebrows, moustache and a beard under a hard hat covering HAT_COVERS (a
## test copy of the catalogue's hard hat, or of the first rigid headwear that fits). The hat
## covers those hair regions and nothing else: pixels of hair_top are not drawn under it (shot
## with the hat's own meshes off) while those of HAT_KEEPS are; the beard, moustache and eyebrows
## still show. A test full helm hiding the beard and moustache (`hides`) takes them out. Pixels
## compared as in the regions test, from behind and above, with the sun's shadows off.
func _head_test() -> void:
	var cat = creator.catalogue
	var pieces: Array = cat.load_parts(TEST_HEAD)
	for e in cat.errors:
		_fail("head test catalogue: " + e)
	var cap: Array = pieces.filter(func(p): return p.slot == "hair" and not p.regions.is_empty())
	if pieces.size() != 3 or cap.is_empty():
		_fail("head test: expected a hair cap with regions, eyebrows and a moustache in %s, read %s" % [TEST_HEAD, pieces.map(func(p): return p.id)])
		for p in pieces:
			cat.parts[p.slot].erase(p)
		return
	var base_id: String = cap[0].bases[0]
	var hats: Array = cat.pieces_for("headwear", base_id).filter(func(p): return p.mode == "rigid" and not p.placeholder)
	if hats.is_empty():
		hats = cat.pieces_for("headwear", base_id).filter(func(p): return p.mode == "rigid")
	var hat: Dictionary = hats[0].duplicate(true)
	hat.id = "test_hard_hat"
	hat.name = "Test hard hat"
	hat.covers = HAT_COVERS
	hat.hides = []
	cat.parts["headwear"].append(hat)
	creator.state.base = base_id
	creator.reset_look()
	creator.ui_layer.visible = false
	for p in pieces:
		creator.equip(p.slot, p.id)
	var beards: Array = cat.pieces_for("beard", base_id).filter(func(p): return not p.placeholder)
	if not beards.is_empty():
		creator.equip("beard", beards[0].id)
	creator.equip("headwear", hat.id)
	for slot in ["hair", "eyebrows", "moustache", "headwear"]:
		if not creator.state.parts.has(slot):
			_fail("head test: could not put on the %s piece: %s" % [slot, creator.rig.errors])
	var ids: Dictionary = creator.rig.region_ids_of("hair")
	var want := 0
	for r in HAT_COVERS:
		want |= 1 << ids.get(r, 0)
	if creator.rig.covered_bits_of("hair") != want:
		_fail("head test: under the hat the hair hides bits %d, expected %d (%s)" % [creator.rig.covered_bits_of("hair"), want, HAT_COVERS])
	for slot in ["eyebrows", "moustache", "beard"]:
		for node in creator.rig._slot_nodes.get(slot, []):
			if not node.visible:
				_fail("head test: %s hidden under the hat (only a piece that says so may hide it)" % slot)
	creator.stage.focus = Vector3(0, 0.95, 0)
	creator.stage.set_orbit(205.0, -32.0, 1.5)
	await _pose("idle", 0)
	await _shot("12_head_layers_hat")
	creator.stage.set_orbit(25.0, -10.0, 1.4)
	await _pose("idle", 0)
	await _shot("12b_head_layers_hat_front")
	creator.stage.set_orbit(205.0, -32.0, 1.5)

	var sun: DirectionalLight3D = creator.stage.sun
	var shadows := sun.shadow_enabled
	sun.shadow_enabled = false
	creator.rig.set_slot_visible("headwear", false)
	var all: Array = creator.rig.base.regions.get("ids", {}).keys() + ids.keys()
	var whole := await _grab_covered([])
	var empty := await _grab_covered(all)
	var front := {}
	for r in ["hair_top", "hair_back"]:
		var alone := await _grab_covered(all.filter(func(x): return x != r))
		front[r] = _shown_by(_same_pixels(alone, whole, empty), whole, await _grab_covered([r]))
		if front[r].size() < 300:
			_fail("head test: hair region %s shows only %d px from behind" % [r, front[r].size()])
	creator._apply_hidden()  # the creator's own covers again, the hat's meshes still off
	creator.rig.set_slot_visible("headwear", false)
	var under := await _grab_covered(null)
	var img := Image.create_from_data(FREE.size.x, FREE.size.y, false, Image.FORMAT_RGB8, under)
	_save(img, "12c_head_layers_hat_off_hair_top_not_drawn")
	var top_drawn := _kept(under, whole, front.hair_top)
	var back_drawn := _kept(under, whole, front.hair_back)
	print("creator shots: head: under the hat, hair_top %d of %d px drawn, hair_back %d of %d" % [
		top_drawn, front.hair_top.size(), back_drawn, front.hair_back.size()])
	if top_drawn > 0:
		_fail("head test: %d px of hair_top still drawn under the hat" % top_drawn)
	if back_drawn < NEIGHBOUR_KEPT * front.hair_back.size():
		_fail("head test: hair_back drawn on %d of %d px under the hat" % [back_drawn, front.hair_back.size()])
	sun.shadow_enabled = shadows

	# A full helm that says so hides the beard and moustache (true exclusions).
	var helm := hat.duplicate(true)
	helm.id = "test_full_helm"
	helm.name = "Test full helm"
	helm.hides = ["beard", "moustache"]
	cat.parts["headwear"].append(helm)
	creator.equip("headwear", helm.id)
	_check_hidden("beard")
	_check_hidden("moustache")
	for p in pieces + [hat, helm]:
		cat.parts[p.slot].erase(p)
	creator.ui_layer.visible = true
	creator.state.base = cat.default_base
	creator.reset_look()


## The face as the user sees it with the start preset (hard hat, beard, eyebrows), turntable 3/4
## front, close: the skin the brim's shadow falls on must read as skin in shade (hue and
## saturation near the lit skin's), and the eyebrows must show. Skin pixels: those that change
## between the lightest and darkest skin swatch; in shadow: those the sun's shadows darken (by more
## than 20 in luma, 0-255); lit: those the shadows leave alone.
func _face_shade_test() -> void:
	var cat = creator.catalogue
	if not creator.load_preset(creator.START_PRESET):
		_fail("face test: the start preset does not load")
		return
	creator.ui_layer.visible = false
	creator.stage.focus = Vector3(0, 0.95, 0)
	creator.stage.set_orbit(30.0, -8.0, 1.3)
	var skin_tone: String = creator.state.shared.get("skin", "")
	var swatches: Array = cat.palette(cat.shared.filter(func(x): return x.id == "skin")[0].palette)
	creator.set_colour("shared", "skin", swatches[0].colour)
	var light := await _grab_covered(null)
	creator.set_colour("shared", "skin", swatches[-1].colour)
	var dark := await _grab_covered(null)
	creator.set_colour("shared", "skin", Color.html(skin_tone) if skin_tone != "" else null)
	var shaded := await _grab_covered(null)
	var img := Image.create_from_data(FREE.size.x, FREE.size.y, false, Image.FORMAT_RGB8, shaded)
	_save(img, "13_face_under_hat")
	var sun: DirectionalLight3D = creator.stage.sun
	sun.shadow_enabled = false
	var unshaded := await _grab_covered(null)
	sun.shadow_enabled = true
	var in_shade := PackedInt32Array()
	var lit := PackedInt32Array()
	for i in range(0, light.size(), 3):
		if absi(light[i] - dark[i]) + absi(light[i + 1] - dark[i + 1]) + absi(light[i + 2] - dark[i + 2]) <= 60:
			continue
		var drop := (unshaded[i] + unshaded[i + 1] + unshaded[i + 2] - shaded[i] - shaded[i + 1] - shaded[i + 2]) / 3.0
		if drop > 20.0:
			in_shade.append(i)
		elif absi(unshaded[i] - shaded[i]) + absi(unshaded[i + 1] - shaded[i + 1]) + absi(unshaded[i + 2] - shaded[i + 2]) <= 3:
			lit.append(i)
	if in_shade.size() < 300 or lit.size() < 300:
		_fail("face test: %d skin px in the brim's shadow, %d lit: the view does not show both" % [in_shade.size(), lit.size()])
	else:
		var a: Color = _skin_stats(shaded, in_shade).mean
		var b: Color = _skin_stats(shaded, lit).mean
		var hue_off := absf(fposmod(a.h - b.h + 0.5, 1.0) - 0.5) * 360.0
		print("creator shots: face: skin in shade #%s (hue %.0f, sat %.2f, %d px), lit #%s (hue %.0f, sat %.2f, %d px)" % [
			a.to_html(false), a.h * 360.0, a.s, in_shade.size(), b.to_html(false), b.h * 360.0, b.s, lit.size()])
		if hue_off > SHADE_HUE_TOLERANCE:
			_fail("face test: skin in the brim's shadow is %.0f degrees of hue off the lit skin" % hue_off)
		if a.s < SHADE_SAT_KEPT * b.s:
			_fail("face test: skin in the brim's shadow keeps %.2f of the lit skin's saturation (%.2f against %.2f)" % [a.s / b.s, a.s, b.s])
	if not creator.state.parts.has("eyebrows"):
		_fail("face test: the start preset wears no eyebrows")
	# Every eyebrow piece offered on the base must still show under the hat (not behind its brim).
	var worn_brows: String = creator.state.parts.get("eyebrows", {}).get("id", "")
	for brows in cat.pieces_for("eyebrows", creator.state.base).filter(func(p): return not p.placeholder):
		creator.equip("eyebrows", brows.id)
		var with_hat := await _brow_pixels()
		creator.rig.set_slot_visible("headwear", false)
		var no_hat := await _brow_pixels()
		creator.rig.set_slot_visible("headwear", true)
		print("creator shots: face: %s shows on %d px under the hat, %d without it" % [brows.id, with_hat, no_hat])
		if no_hat < 50 or with_hat < BROW_KEPT * no_hat:
			_save(Image.create_from_data(FREE.size.x, FREE.size.y, false, Image.FORMAT_RGB8, await _grab_covered(null)),
				"13b_face_under_hat_" + brows.id)
			_fail("face test: eyebrows %s show on %d px under the hat, %d without it (the brim hides them)" % [brows.id, with_hat, no_hat])
	if worn_brows != "":
		creator.equip("eyebrows", worn_brows)
	creator.ui_layer.visible = true
	creator.reset_look()


## How many pixels the eyebrows change (by more than 45, sum of RGB) against the same view
## without them, with the sun's shadows off: the brows' own visibility, not their cast shadow
## (which the brim's shadow would swallow under the hat).
func _brow_pixels() -> int:
	var sun: DirectionalLight3D = creator.stage.sun
	var shadows := sun.shadow_enabled
	sun.shadow_enabled = false
	var shown := await _grab_covered(null)
	creator.rig.set_slot_visible("eyebrows", false)
	var bare := await _grab_covered(null)
	creator.rig.set_slot_visible("eyebrows", true)
	sun.shadow_enabled = shadows
	var n := 0
	for i in range(0, bare.size(), 3):
		if absi(bare[i] - shown[i]) + absi(bare[i + 1] - shown[i + 1]) + absi(bare[i + 2] - shown[i + 2]) > 45:
			n += 1
	return n


## Every skin swatch on every base, face and chest: a sheet per base (`11_skin_<base>`, the
## palette's order; top row as the creator shows it, bottom row the swatch colour itself as the
## body's albedo, no texture), and on the skin's pixels the mean colour per swatch. Fails unless the
## means get darker in the palette's order and stay skin-like (red over green over blue), and the
## recolour renders no more of the skin near white than the flat swatch colour itself does under
## the same light (plus NEAR_WHITE_MARGIN).
func _skin_swatches() -> void:
	var cat = creator.catalogue
	var swatches: Array = cat.palette(cat.shared.filter(func(x): return x.id == "skin")[0].palette)
	for b in cat.bases:
		creator.state.base = b.id
		creator.reset_look()
		creator.ui_layer.visible = false
		creator.stage.focus = Vector3(0, 0.82, 0)
		creator.stage.set_orbit(18.0, -4.0, 1.6)
		var sheet := Image.create(TILE.x * swatches.size(), TILE.y * 2, false, Image.FORMAT_RGB8)
		var original := await _grab_covered(null)  # the texture's own skin, no colour chosen
		var shots := {"tinted": [], "flat": []}
		for row in shots:
			for i in swatches.size():
				creator.set_colour("shared", "skin", swatches[i].colour)
				if row == "flat":
					# The swatch colour itself as the albedo: no texture, no recolour.
					for m: ShaderMaterial in creator.rig._base_materials:
						m.set_shader_parameter("albedo_tex", null)
						m.set_shader_parameter("albedo_color", swatches[i].colour)
						m.set_shader_parameter("zone_on", Vector3.ZERO)
				var bytes := await _grab_covered(null)
				shots[row].append(bytes)
				var tile := Image.create_from_data(FREE.size.x, FREE.size.y, false, Image.FORMAT_RGB8, bytes)
				tile.resize(TILE.x, TILE.y, Image.INTERPOLATE_BILINEAR)
				sheet.blit_rect(tile, Rect2i(Vector2i.ZERO, TILE), Vector2i(i * TILE.x, TILE.y if row == "flat" else 0))
		_save(sheet, "11_skin_" + b.id)
		# Skin pixels: those the lightest and darkest swatches change by more than 60 (sum of RGB).
		var light: PackedByteArray = shots.tinted[0]
		var dark: PackedByteArray = shots.tinted[-1]
		var skin := PackedInt32Array()
		for i in range(0, light.size(), 3):
			if absi(light[i] - dark[i]) + absi(light[i + 1] - dark[i + 1]) + absi(light[i + 2] - dark[i + 2]) > 60:
				skin.append(i)
		if skin.size() < 500:
			_fail("skin swatches on %s: only %d skin pixels in view" % [b.id, skin.size()])
			continue
		# How much of its albedo's saturation the original texture keeps in this light.
		var zone: Array = b.colours.filter(func(z): return z.shared == "skin")
		var ref: Color = creator.rig._base_materials[0].get_shader_parameter("ref_" + (zone[0].channel if not zone.is_empty() and zone[0].channel != "" else "r"))
		var orig: Color = _skin_stats(original, skin).mean
		var kept: float = orig.s / maxf(ref.s, 1e-4)
		print("creator shots: skin on %s: original texture: albedo #%s (hue %.0f, sat %.2f) renders #%s (hue %.0f, sat %.2f): keeps %.2f of its saturation" % [
			b.id, ref.to_html(false), ref.h * 360.0, ref.s, orig.to_html(false), orig.h * 360.0, orig.s, kept])
		var prev_luma := INF
		for i in swatches.size():
			var tinted := _skin_stats(shots.tinted[i], skin)
			var flat := _skin_stats(shots.flat[i], skin)
			var colour: Color = tinted.mean
			var want: Color = swatches[i].colour
			var hue_off := absf(fposmod(colour.h - want.h + 0.5, 1.0) - 0.5) * 360.0
			var sat_kept := colour.s / maxf(want.s, 1e-4)
			print("creator shots: skin on %s: %-9s hue %.0f (swatch %.0f, off %.1f), sat %.2f (swatch %.2f, keeps %.2f, needs %.2f)" % [
				b.id, swatches[i].name, colour.h * 360.0, want.h * 360.0, hue_off, colour.s, want.s, sat_kept, kept - SKIN_SAT_MARGIN])
			if hue_off > SKIN_HUE_TOLERANCE:
				_fail("skin on %s: %s renders hue %.0f, the swatch is %.0f" % [b.id, swatches[i].name, colour.h * 360.0, want.h * 360.0])
			if sat_kept < kept - SKIN_SAT_MARGIN:
				_fail("skin on %s: %s keeps %.2f of the swatch's saturation (renders %.2f, swatch %.2f); the original texture keeps %.2f of its own" % [
					b.id, swatches[i].name, sat_kept, colour.s, want.s, kept])
			print("creator shots: skin on %s: %-9s %s -> mean #%s, luma %.3f, near white %.1f%% (flat colour: #%s, %.1f%%)" % [
				b.id, swatches[i].name, "#" + swatches[i].colour.to_html(false), colour.to_html(false),
				colour.get_luminance(), 100.0 * tinted.white, flat.mean.to_html(false), 100.0 * flat.white])
			if tinted.white > flat.white + NEAR_WHITE_MARGIN:
				_fail("skin on %s: %s renders near white on %.1f%% of the skin, the flat colour on %.1f%%" % [
					b.id, swatches[i].name, 100.0 * tinted.white, 100.0 * flat.white])
			if not (colour.r > colour.g and colour.g > colour.b):
				_fail("skin on %s: %s renders #%s, not a skin tone" % [b.id, swatches[i].name, colour.to_html(false)])
			if colour.get_luminance() >= prev_luma:
				_fail("skin on %s: %s is not darker than the swatch before it" % [b.id, swatches[i].name])
			prev_luma = colour.get_luminance()
	creator.ui_layer.visible = true
	creator.state.base = cat.default_base
	creator.reset_look()


## {mean: Color, white: share of `pixels` near white} over `pixels` (byte offsets) of `img`.
func _skin_stats(img: PackedByteArray, pixels: PackedInt32Array) -> Dictionary:
	var sum := Vector3.ZERO
	var white := 0
	for k in pixels:
		var c := Vector3(img[k], img[k + 1], img[k + 2])
		sum += c
		var lo := minf(c.x, minf(c.y, c.z))
		if lo >= NEAR_WHITE_MIN and maxf(c.x, maxf(c.y, c.z)) - lo <= NEAR_WHITE_SPREAD:
			white += 1
	var mean := sum / (255.0 * pixels.size())
	return {"mean": Color(mean.x, mean.y, mean.z), "white": float(white) / pixels.size()}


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


## The creator opened on START_PRESET (its base and pieces worn), with the default base listed
## first, and offered no placeholder (the pieces stay listed once "Show placeholders" is ticked).
func _check_start() -> void:
	var cat = creator.catalogue
	if cat.bases.is_empty() or cat.bases[0].id != cat.default_base:
		_fail("start: the default base %s is not listed first" % cat.default_base)
	var d: Dictionary = creator.flat_preset(JSON.parse_string(FileAccess.get_file_as_string(creator.START_PRESET)))
	if d.is_empty():
		_fail("start: no preset %s" % creator.START_PRESET)
		return
	if creator.state.base != d.base or creator.state.base != cat.default_base:
		_fail("start: opened on base %s, the start preset's is %s, the default %s" % [creator.state.base, d.base, cat.default_base])
	for slot in d.parts:
		if creator.state.parts.get(slot, {}).get("id", "") != d.parts[slot].id:
			_fail("start: %s is not wearing %s" % [slot, d.parts[slot].id])
	var placeholders := 0
	for slot in cat.slot_ids:
		for p in creator.offered(slot):
			if p.placeholder:
				_fail("start: %s/%s offered while placeholders are hidden" % [slot, p.id])
		placeholders += cat.pieces_for(slot, creator.state.base).filter(func(p): return p.placeholder).size()
	creator.set_show_placeholders(true)
	var shown := 0
	for slot in cat.slot_ids:
		shown += creator.offered(slot).filter(func(p): return p.placeholder).size()
	if placeholders == 0 or shown != placeholders:
		_fail("start: %d placeholder(s) fit %s, %d offered with the box ticked" % [placeholders, creator.state.base, shown])
	creator.set_show_placeholders(false)


func _check_hidden(slot: String) -> void:
	var hidden: Dictionary = creator.catalogue.hidden_slots(creator.state.parts)
	if not hidden.has(slot):
		_fail("%s should be hidden by another piece" % slot)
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
	# Headwear covers hair regions, it does not hide the hair; `hides` is for true exclusions.
	var hidden: Dictionary = cat.hidden_slots(worn)
	if not hidden.is_empty():
		_fail("hides: the hat should hide no slot (it covers hair regions), got %s" % hidden)
	cat.equip(worn, "back", "test_cape")
	hidden = cat.hidden_slots(worn)
	if hidden.size() != 1 or hidden.get("hair") != "Test cape":
		_fail("hides: expected the cape to hide the hair, got %s" % hidden)
	cat.parts["back"].erase(fake)
	# Covers: a piece shown covers its regions; hidden by another piece, it covers nothing.
	var top := {"id": "test_top", "slot": "top", "name": "Test top", "conflicts": [], "hides": [],
		"covers": ["torso", "upper_arms"], "bases": [], "colours": [], "mode": "skinned", "placeholder": true}
	var hood := {"id": "test_hood", "slot": "headwear", "name": "Test hood", "conflicts": [], "hides": ["top"],
		"covers": ["head"], "bases": [], "colours": [], "mode": "rigid", "placeholder": true}
	cat.parts["top"].append(top)
	cat.parts["headwear"].append(hood)
	worn = {}
	cat.equip(worn, "top", "test_top")
	if cat.covered_regions(worn) != ["torso", "upper_arms"]:
		_fail("covers: a top covering torso and upper_arms gave %s" % [cat.covered_regions(worn)])
	cat.equip(worn, "headwear", "test_hood")
	if cat.covered_regions(worn) != ["head"]:
		_fail("covers: the top hidden by the hood should cover nothing, got %s" % [cat.covered_regions(worn)])
	cat.parts["top"].erase(top)
	cat.parts["headwear"].erase(hood)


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


# --- Face rig (README "Face rig") ----------------------------------------------------------------

## The looks of the face sheets (README "Face rig"): beard, moustache, eyebrows.
const FACE_LOOKS := [["beard_b", "", "brows_bushy"], ["beard_short", "", "brows_thin"], ["", "moustache_handlebar", "brows_stern"]]
## The face crop of the close-up (pixels of the 1280x720 view, the face filling it).
const FACE_CROP := Rect2i(400, 120, 480, 480)
## A pose must change at least this share of the face crop's pixels (by more than PIXEL_STEP in a
## channel) to count as different from neutral.
const FACE_CHANGED_MIN := 0.01
const PIXEL_STEP := 12
## Pieces follow: piece vertices within NEAR_SKIN (model units) of the head's skin, paired with the
## nearest skin vertex. Over the pairs whose skin moves MOVED_MIN or more in a pose, the piece
## follows by 1 - sum |piece move - skin move| / sum |skin move| (1 moving as the skin does, 0 not
## moving at all, as a rigid piece on the head): at least FOLLOW_MIN, judged on PAIRS_MIN pairs
## or more (fewer are reported, not judged).
const NEAR_SKIN := 0.006
const MOVED_MIN := 0.001
const FOLLOW_MIN := 0.5
const PAIRS_MIN := 8
## The face close-ups: the camera's target (this far below the eyes, metres) and distance.
const FACE_BELOW_EYES := 0.05
const FACE_DISTANCE := 1.2
## The large close-ups (`_face_solo`): the bare face (beard, moustache, eyebrows), a 720 px square
## of the 1280x720 view, the camera this far from the face (metres); the profile also with
## FACE_PROFILE_HAIR. The blink's steps: amounts of the blink pose, both eyes cropped to
## BLINK_CROP at BLINK_DISTANCE.
const FACE_SOLO := ["", "", "brows_bushy"]
const FACE_PROFILE_HAIR := ["beard_short", "moustache_handlebar", "brows_bushy"]
const SOLO_CROP := Rect2i(280, 0, 720, 720)
const SOLO_DISTANCE := 0.8
const BLINK_STEPS := [0.0, 0.25, 0.5, 0.75, 1.0]
const BLINK_CROP := Rect2i(240, 210, 800, 300)
const BLINK_DISTANCE := 0.45
## Matching eyes: each iris ring's mean chromaticity (r, g, b over their sum; lighting changes
## brightness, not this), at most IRIS_CHROMA_MAX apart between the eyes (a brown and a grey-green
## iris are about 0.15 apart). The ring: IRIS_RING degrees off the eyeball's forward axis, within
## IRIS_ELEVATION (the lids cover the rest).
const IRIS_RING := [22.0, 30.0]
const IRIS_ELEVATION := [-26.0, 16.0]
const IRIS_CHROMA_MAX := 0.03
## Closed lids: the eye's front (LID_PATCH: yaw from, to, elevation from, to, degrees; just off the
## eyeball) must render at least LID_LUMA_KEPT of the cheek's luma (CHEEK_PATCH: model units, y
## half-width, below the eye's centre, z half-height) and within LID_CHROMA_MAX of its chroma.
const LID_PATCH := [-20.0, 20.0, -6.0, 15.0]
const CHEEK_PATCH := [0.008, 0.045, 0.008]
const LID_LUMA_KEPT := 0.8
const LID_CHROMA_MAX := 0.035
## The jaw fully open must change the bare profile's silhouette by this many pixels of SOLO_CROP
## (the first rig's 5 degrees changed 2330, too little to see in profile).
const JAW_SILHOUETTE_MIN := 3000


## The face layer on male_v3: each face piece of the catalogue (not the placeholders) follows the
## face in every pose (`_follow_check`); each pose's close-up differs from neutral; then the
## sheets: each expression (and blink, talk) on FACE_LOOKS close up, a profile mid-talk, a row at
## the game's zoom.
func _face_test() -> void:
	var cat = creator.catalogue
	creator.set_show_placeholders(false)
	creator.state.base = "male_v3"
	creator.reset_look()
	var face = creator.rig.face
	if face == null:
		_fail("face: male_v3 has no face layer: %s" % creator.rig.errors)
		return
	creator.ui_layer.visible = false
	var was_blinking := creator.blinking
	creator.set_blinking(false)
	creator.set_talking(false)
	var poses := {}
	for e in face.face.expressions:
		if e != "neutral":
			poses[e] = {e: 1.0}
	poses["blink"] = {"blink": 1.0}
	poses["talk"] = {"talk_jaw": 1.0, "talk_corners": 1.0}

	# Pieces follow the face.
	for slot in ["beard", "moustache", "eyebrows"]:
		for p in cat.pieces_for(slot, "male_v3"):
			if p.placeholder:
				continue
			creator.reset_look()
			creator.equip(slot, p.id)
			await _follow_check(slot, p.id, poses)
	creator.reset_look()
	face = creator.rig.face

	# Close-ups: each pose against neutral (the bare face), then the sheets.
	creator.set_view(Stage.View.TURNTABLE)
	await _pose("idle", 0)
	_face_camera(0.0)
	face.fixed = {"neutral": 1.0}
	var neutral := await _face_crop()
	for name in poses:
		face.fixed = poses[name]
		var img := await _face_crop()
		var changed := _changed_share(neutral, img)
		print("creator shots: face %s: %.1f %% of the close-up changed from neutral" % [name, changed * 100.0])
		if changed < FACE_CHANGED_MIN:
			_fail("face %s: its close-up looks like neutral (%.2f %% of pixels changed)" % [name, changed * 100.0])
	await _face_solo(poses)
	face = creator.rig.face
	var names := ["neutral"] + poses.keys()
	var tile := Vector2i(240, 240)
	var sheet := Image.create(tile.x * names.size(), tile.y * FACE_LOOKS.size(), false, Image.FORMAT_RGB8)
	for r in FACE_LOOKS.size():
		creator.reset_look()
		for i in 3:
			var id: String = FACE_LOOKS[r][i]
			if id != "" and not cat.part(["beard", "moustache", "eyebrows"][i], id).is_empty():
				creator.equip(["beard", "moustache", "eyebrows"][i], id)
		creator.set_colour("shared", "hair", Color("6b4126"))
		face = creator.rig.face
		await _pose("idle", 0)
		_face_camera(15.0)
		for c in names.size():
			face.fixed = {names[c]: 1.0} if poses.get(names[c]) == null else poses[names[c]]
			var img := await _face_crop()
			img.resize(tile.x, tile.y, Image.INTERPOLATE_LANCZOS)
			sheet.blit_rect(img, Rect2i(Vector2i.ZERO, tile), Vector2i(c * tile.x, r * tile.y))
	_save(sheet, "face_closeups_sheet")
	print("creator shots: face sheet columns: ", names, "; rows: ", FACE_LOOKS)
	# The game's zoom: each pose, the middle of the view cropped and enlarged 4x.
	creator.set_view(Stage.View.GAME)
	var row := Image.create(240 * names.size(), 240, false, Image.FORMAT_RGB8)
	for c in names.size():
		face.fixed = {names[c]: 1.0} if poses.get(names[c]) == null else poses[names[c]]
		await _pose("idle", 0)
		await RenderingServer.frame_post_draw
		var img := get_viewport().get_texture().get_image()
		img.convert(Image.FORMAT_RGB8)
		var skel: Skeleton3D = creator.rig.skeleton
		var head: Vector3 = skel.global_transform * skel.get_bone_global_pose(skel.find_bone("Head")).origin
		var at := Vector2i(creator.stage.camera.unproject_position(head))
		var crop := img.get_region(Rect2i(at.x - 20, at.y - 26, 40, 40))  # the head and shoulders, 6x
		crop.resize(240, 240, Image.INTERPOLATE_NEAREST)
		row.blit_rect(crop, Rect2i(0, 0, 240, 240), Vector2i(c * 240, 0))
	_save(row, "face_game_zoom_row")
	face.fixed = {}
	creator.set_blinking(was_blinking)
	creator.set_view(Stage.View.TURNTABLE)
	creator.stage.reset_view()
	creator.reset_look()
	creator.ui_layer.visible = true


## The bare face (FACE_SOLO), large: a still per pose (`face_<pose>`), the blink in BLINK_STEPS
## (`face_blink_steps`, native pixels), the profile at rest and with the jaw fully open, bare and
## with a beard and moustache (`face_profile_talk`), and the neutral face and the blink with the
## sun's shadows off (`face_*_shadowless`, to tell shading from paint). Checks, on the bare face
## from the front: the eyes' iris rings must match in colour (`_iris_chroma`); the closed lids
## must read as the skin of the cheek under them, not as a dark patch (`_patch`); in profile, the
## open jaw must change the silhouette (`_figure`) by JAW_SILHOUETTE_MIN pixels or more.
func _face_solo(poses: Dictionary) -> void:
	creator.reset_look()
	if not _has_all(FACE_SOLO):
		return
	_wear(FACE_SOLO)
	creator.set_colour("shared", "hair", Color("6b4126"))
	var face = creator.rig.face
	await _pose("idle", 0)
	var r: float = float(face.face.eye_radius)
	_face_camera(0.0, SOLO_DISTANCE)
	for name in ["neutral"] + poses.keys():
		face.fixed = {"neutral": 1.0} if name == "neutral" else poses[name]
		var img := await _face_crop(SOLO_CROP)
		_save(img, "face_" + name)
	# Matching eyes, neutral.
	face.fixed = {"neutral": 1.0}
	var full := await _face_crop(Rect2i(Vector2i.ZERO, get_viewport().get_visible_rect().size))
	var iris := {}
	var marks: Image = full.duplicate()
	for side in ["L", "R"]:
		iris[side] = _iris_chroma(full, side, r, marks)
	var iris_off: float = (iris.L[0] - iris.R[0]).length()
	print("creator shots: face eyes: iris chroma L %s (%d px), R %s (%d px), apart %.3f" % [iris.L[0], iris.L[1], iris.R[0], iris.R[1], iris_off])
	if iris.L[1] < 20 or iris.R[1] < 20:
		_fail("face eyes: too few iris pixels to judge (L %d, R %d)" % [iris.L[1], iris.R[1]])
	elif iris_off > IRIS_CHROMA_MAX:
		_fail("face eyes: the irises differ in colour (chroma %.3f apart, at most %.3f)" % [iris_off, IRIS_CHROMA_MAX])
	# Closed lids against the cheek under each eye, the sun's shadows off: the nose's shadow falls
	# on the left eye and not on the cheek under it.
	face.fixed = {"blink": 1.0}
	creator.stage.sun.shadow_enabled = false
	full = await _face_crop(Rect2i(Vector2i.ZERO, get_viewport().get_visible_rect().size))
	creator.stage.sun.shadow_enabled = true
	var marks_blink: Image = full.duplicate()
	for side in ["L", "R"]:
		var lid := _patch(full, side, LID_PATCH, r + 0.002, marks_blink, Color.MAGENTA)
		var cheek := _patch(full, side, CHEEK_PATCH, 0.0, marks_blink, Color.CYAN)
		var luma: float = lid.get_luminance() / maxf(cheek.get_luminance(), 1e-3)
		var chroma := (_chroma(lid) - _chroma(cheek)).length()
		print("creator shots: face blink %s: closed lid #%s, cheek #%s: luma %.2f of the cheek's, chroma %.3f apart" % [
			side, lid.to_html(false), cheek.to_html(false), luma, chroma])
		if luma < LID_LUMA_KEPT or chroma > LID_CHROMA_MAX:
			_fail("face blink %s: the closed lid does not read as skin (luma %.2f of the cheek's, at least %.2f; chroma %.3f apart, at most %.3f)" % [
				side, luma, LID_LUMA_KEPT, chroma, LID_CHROMA_MAX])
	# Where the checks sampled (iris rings green on neutral; closed lids magenta, cheeks cyan).
	_save(marks.get_region(SOLO_CROP), "face_check_iris")
	_save(marks_blink.get_region(SOLO_CROP), "face_check_lids")
	# The blink, step by step, both eyes in native pixels.
	_face_camera(0.0, BLINK_DISTANCE, 0.0)
	var steps := Image.create(BLINK_CROP.size.x, BLINK_CROP.size.y * BLINK_STEPS.size(), false, Image.FORMAT_RGB8)
	for i in BLINK_STEPS.size():
		face.fixed = {"blink": BLINK_STEPS[i]} if BLINK_STEPS[i] > 0.0 else {"neutral": 1.0}
		steps.blit_rect(await _face_crop(BLINK_CROP), Rect2i(Vector2i.ZERO, BLINK_CROP.size), Vector2i(0, i * BLINK_CROP.size.y))
	_save(steps, "face_blink_steps")
	# Shading or paint: the same with the sun's shadows off.
	var sun: DirectionalLight3D = creator.stage.sun
	sun.shadow_enabled = false
	_face_camera(0.0, SOLO_DISTANCE)
	for name in ["neutral", "blink"]:
		face.fixed = {name: 1.0}
		_save(await _face_crop(SOLO_CROP), "face_%s_shadowless" % name)
	sun.shadow_enabled = true
	# Profile: rest, jaw fully open; bare, then with a beard and moustache.
	var profile := Image.create(SOLO_CROP.size.x * 2, SOLO_CROP.size.y * 2, false, Image.FORMAT_RGB8)
	for row in 2:
		if row == 1:
			creator.reset_look()
			if not _has_all(FACE_PROFILE_HAIR):
				return
			_wear(FACE_PROFILE_HAIR)
			creator.set_colour("shared", "hair", Color("6b4126"))
			face = creator.rig.face
			await _pose("idle", 0)
		_face_camera(90.0, SOLO_DISTANCE)
		var shots := []
		for i in 2:
			face.fixed = {"neutral": 1.0} if i == 0 else {"talk_jaw": 1.0, "talk_corners": 1.0}
			shots.append(await _face_crop(SOLO_CROP))
			profile.blit_rect(shots[i], Rect2i(Vector2i.ZERO, SOLO_CROP.size), Vector2i(i * SOLO_CROP.size.x, row * SOLO_CROP.size.y))
		if row == 0:
			var moved := _figure_changed(shots[0], shots[1])
			print("creator shots: face profile: the open jaw changes the silhouette by %d px" % moved)
			if moved < JAW_SILHOUETTE_MIN:
				_fail("face profile: the open jaw changes the silhouette by %d px only (at least %d)" % [moved, JAW_SILHOUETTE_MIN])
	_save(profile, "face_profile_talk")
	face.fixed = {}
	creator.reset_look()


func _has_all(look: Array) -> bool:
	for i in 3:
		if look[i] != "" and creator.catalogue.part(["beard", "moustache", "eyebrows"][i], look[i]).is_empty():
			_fail("face: piece %s is not in the catalogue" % look[i])
			return false
	return true


## Wears [beard, moustache, eyebrows] ("" none).
func _wear(look: Array) -> void:
	for i in 3:
		if look[i] != "":
			creator.equip(["beard", "moustache", "eyebrows"][i], look[i])


## A point given in model units from eyeball `side`'s centre (model axes: +X forward, +Y left,
## +Z up), carried by that eyeball's pose, on screen.
func _eye_point(side: String, offset: Vector3) -> Vector2:
	var skel: Skeleton3D = creator.rig.skeleton
	var b := skel.find_bone(side + "_Eyeball")
	var rest := skel.get_bone_global_rest(b)
	var p := skel.get_bone_global_pose(b) * rest.affine_inverse() * (rest.origin + FaceLayer.MODEL_TO_SKELETON * offset)
	return creator.stage.camera.unproject_position(skel.global_transform * p)


## Mean chromaticity (r, g, b over their sum) of eye `side`'s iris ring on screen: points of the
## eyeball (radius `r`) IRIS_RING degrees off its forward axis, within IRIS_ELEVATION (the lids
## cover the rest), less the pupil and the white (by luma). [chroma, pixels].
func _iris_chroma(img: Image, side: String, r: float, mark: Image = null) -> Array:
	var sum := Vector3.ZERO
	var n := 0
	for a in range(int(IRIS_RING[0]), int(IRIS_RING[1]) + 1, 2):
		for phi in range(0, 360, 10):
			var d := Vector3(cos(deg_to_rad(a)), sin(deg_to_rad(a)) * cos(deg_to_rad(phi)), sin(deg_to_rad(a)) * sin(deg_to_rad(phi)))
			var elev := rad_to_deg(asin(d.z))
			if elev < IRIS_ELEVATION[0] or elev > IRIS_ELEVATION[1]:
				continue
			var at := Vector2i(_eye_point(side, d * r))
			var c := img.get_pixelv(at)
			if c.get_luminance() < 0.1 or c.get_luminance() > 0.75:
				continue
			if mark != null:
				mark.set_pixelv(at, Color.GREEN)
			sum += _chroma(c)
			n += 1
	return [sum / maxf(n, 1), n]


func _chroma(c: Color) -> Vector3:
	return Vector3(c.r, c.g, c.b) / maxf(c.r + c.g + c.b, 1e-3)


## Mean colour on screen of the points `spec` gives round eye `side` ([forward-axis yaw degrees
## from, to, elevation from, to] on a sphere of radius `r`; or, with r 0, [y half-width, z below the
## eye's centre, z half-height] in model units: the cheek seen from the front).
func _patch(img: Image, side: String, spec: Array, r: float, mark: Image = null, colour := Color.RED) -> Color:
	var sum := Color(0, 0, 0)
	var n := 0
	var pts := []
	if r > 0.0:
		for yaw in range(int(spec[0]), int(spec[1]) + 1, 4):
			for elev in range(int(spec[2]), int(spec[3]) + 1, 3):
				var y := deg_to_rad(yaw)
				var e := deg_to_rad(elev)
				pts.append(Vector3(cos(e) * cos(y), cos(e) * sin(y), sin(e)) * r)
	else:
		for k in 5:
			for j in 5:
				pts.append(Vector3(0.0, spec[0] * (k - 2) / 2.0, -spec[1] + spec[2] * (j - 2) / 2.0))
	for p in pts:
		var at := Vector2i(_eye_point(side, p))
		sum += img.get_pixelv(at)
		if mark != null:
			mark.set_pixelv(at, colour)
		n += 1
	return Color(sum.r / n, sum.g / n, sum.b / n)


## Pixels in the figure (skin, hair: red at least green and over blue; the sky is blue, the grass
## green) in one image and not the other.
func _figure_changed(a: Image, b: Image) -> int:
	var n := 0
	for y in a.get_height():
		for x in a.get_width():
			if _figure(a.get_pixel(x, y)) != _figure(b.get_pixel(x, y)):
				n += 1
	return n


func _figure(c: Color) -> bool:
	return c.r >= c.g and c.r > c.b + 0.03


## The turntable on the face (after a rebuild or a clip change reset its target), from `yaw`
## degrees (0 the front).
func _face_camera(yaw: float, distance := FACE_DISTANCE, below_eyes := FACE_BELOW_EYES) -> void:
	var skel: Skeleton3D = creator.rig.skeleton
	var eyes := Vector3.ZERO
	for b in ["L_Eyeball", "R_Eyeball"]:
		eyes += skel.global_transform * skel.get_bone_global_pose(skel.find_bone(b)).origin / 2.0
	creator.stage.focus = eyes + Vector3(0, -below_eyes, 0)
	creator.stage.set_orbit(yaw, -3.0, distance)


func _face_crop(crop := FACE_CROP) -> Image:
	for i in 3:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image().get_region(crop)
	img.convert(Image.FORMAT_RGB8)
	return img


## Share of pixels whose channels differ by more than PIXEL_STEP between two same-sized images.
func _changed_share(a: Image, b: Image) -> float:
	var n := 0
	for y in a.get_height():
		for x in a.get_width():
			var ca := a.get_pixel(x, y)
			var cb := b.get_pixel(x, y)
			if maxf(absf(ca.r - cb.r), maxf(absf(ca.g - cb.g), absf(ca.b - cb.b))) * 255.0 > PIXEL_STEP:
				n += 1
	return float(n) / (a.get_width() * a.get_height())


## Piece `id` in `slot` (worn) follows the face: per pose, its vertices near the skin move with
## the skin under them (CPU skinning of the body and the piece from the skeleton's poses, as the
## GPU does). A rigid piece stays with the head while the jaw, lids or brows move: it fails.
func _follow_check(slot: String, id: String, poses: Dictionary) -> void:
	var face = creator.rig.face
	var skel: Skeleton3D = creator.rig.skeleton
	var body := _body_mesh(skel)
	var pieces := _slot_meshes(skel, slot)
	if body == null or pieces.is_empty():
		_fail("face follow %s: no body or piece mesh found" % id)
		return
	face.fixed = {"neutral": 1.0}
	await _pose("idle", 0)
	var poses0 := await _modified_poses(skel, face)
	var body0 := _skinned_points(body, skel, poses0)
	var head_ids := PackedInt32Array()
	var top := -INF
	for p in body0:
		top = maxf(top, p.y)
	for i in body0.size():
		if body0[i].y > top - 0.35:  # the head and neck, model units (male_v3 is 0.951 tall)
			head_ids.append(i)
	var piece0 := PackedVector3Array()
	for mi in pieces:
		piece0.append_array(_skinned_points(mi, skel, poses0))
	# Pairs: each piece vertex near the skin, with its nearest head vertex.
	var pairs := []
	for j in piece0.size():
		var best := INF
		var bi := -1
		for i in head_ids:
			var d := piece0[j].distance_squared_to(body0[i])
			if d < best:
				best = d
				bi = i
		if sqrt(best) < NEAR_SKIN:
			pairs.append([j, bi])
	if pairs.is_empty():
		_fail("face follow %s: no vertex within %.3f of the skin" % [id, NEAR_SKIN])
		return
	var worst := ""
	var failed := false
	var any_moved := false
	for name in poses:
		face.fixed = poses[name]
		await _pose("idle", 0)
		var poses1 := await _modified_poses(skel, face)
		var body1 := _skinned_points(body, skel, poses1)
		var piece1 := PackedVector3Array()
		for mi in pieces:
			piece1.append_array(_skinned_points(mi, skel, poses1))
		var moved := 0
		var skin := 0.0
		var off := 0.0
		for pr in pairs:
			var db: Vector3 = body1[pr[1]] - body0[pr[1]]
			if db.length() < MOVED_MIN:
				continue
			moved += 1
			var dp: Vector3 = piece1[pr[0]] - piece0[pr[0]]
			skin += db.length()
			off += (dp - db).length()
		if moved == 0:
			continue
		any_moved = true
		var follows := 1.0 - off / skin
		worst += " %s %.2f (%d pairs%s)" % [name, follows, moved, ", too few to judge" if moved < PAIRS_MIN else ""]
		if follows < FOLLOW_MIN and moved >= PAIRS_MIN:
			failed = true
	face.fixed = {}
	if not any_moved:
		_fail("face follow %s: no pose moved the skin under it: the check saw nothing" % id)
	print("creator shots: face follow %s (%s, %d pairs near the skin): follows per pose:%s" % [id, slot, pairs.size(), worst])
	if failed:
		_fail("face follow %s: the face moves under it without it (follows per pose, at least %.2f:%s)" % [id, FOLLOW_MIN, worst])


func _body_mesh(skel: Skeleton3D) -> MeshInstance3D:
	for c in skel.find_children("*", "MeshInstance3D", true, false):
		if c.skin != null and not str(c.name).begins_with("Slot_"):
			return c
	return null


## The meshes of `slot`'s worn piece: skinned ones under the skeleton, or a rigid one's.
func _slot_meshes(skel: Skeleton3D, slot: String) -> Array:
	var out := []
	for c in skel.find_children("*", "MeshInstance3D", true, false):
		var n: Node = c
		while n != skel:
			if str(n.name).begins_with("Slot_" + slot):
				out.append(c)
				break
			n = n.get_parent()
	return out


## Every bone's global pose as the skeleton's modifiers (the face layer last) leave it this frame:
## they are only readable while `modification_processed` fires.
func _modified_poses(skel: Skeleton3D, face: SkeletonModifier3D) -> Array:
	var out := []
	var grab := func():
		out.clear()
		for b in skel.get_bone_count():
			out.append(skel.get_bone_global_pose(b))
	face.modification_processed.connect(grab)
	await get_tree().process_frame
	await get_tree().process_frame
	face.modification_processed.disconnect(grab)
	if out.is_empty():
		_fail("face: the face layer did not run")
		for b in skel.get_bone_count():
			out.append(skel.get_bone_global_pose(b))
	return out


## A mesh's vertices in skeleton space with the bones at `poses` (_modified_poses): skinned on the
## CPU (the skin's binds, four weights) as the GPU does, or, rigid, through its node transforms.
func _skinned_points(mi: MeshInstance3D, skel: Skeleton3D, poses: Array) -> PackedVector3Array:
	var out := PackedVector3Array()
	var mesh := mi.mesh
	if mi.skin == null:
		var to_skel := skel.global_transform.affine_inverse() * mi.global_transform
		for s in mesh.get_surface_count():
			for v in mesh.surface_get_arrays(s)[Mesh.ARRAY_VERTEX]:
				out.append(to_skel * v)
		return out
	var skin := mi.skin
	var binds := []
	for b in skin.get_bind_count():
		var name := skin.get_bind_name(b)
		var bone := skel.find_bone(name) if name != "" else skin.get_bind_bone(b)
		binds.append(poses[bone] * skin.get_bind_pose(b))
	for s in mesh.get_surface_count():
		var arrays := mesh.surface_get_arrays(s)
		var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var bones: PackedInt32Array = arrays[Mesh.ARRAY_BONES]
		var weights: PackedFloat32Array = arrays[Mesh.ARRAY_WEIGHTS]
		var k := bones.size() / verts.size()
		for i in verts.size():
			var p := Vector3.ZERO
			for j in k:
				var w := weights[i * k + j]
				if w > 0.0:
					p += (binds[bones[i * k + j]] * verts[i]) * w
			out.append(p)
	return out


# --- Gesture clips (README "Gesture clips") ------------------------------------------------------

## The look the gesture sheets are shot on: the creator's start preset.
const ANIM_FRAMES := 8  # tiles per clip sheet, evenly through the loop
const ANIM_YAW := 30.0
const ANIM_DISTANCE := 3.2
## The game-zoom strips: this many pixels around the dwarf (the game's default zoom), enlarged.
const GAME_CROP := 64
const GAME_SCALE := 4
## A gesture must read at the game's zoom: at its strongest frame it changes at least this many
## pixels of the GAME_CROP crop from idle's first frame (channels apart by more than PIXEL_STEP).
## Measured: idle itself (Tripo's sway and breath, 12 s) changes ANIM_IDLE_MEASURED at most.
const ANIM_CHANGED_MIN := 120
## Expressions on in the talk and listen strips, and the jaw's opening per tile in talk.
const ANIM_FACES := {"talk": "happy", "listen": "angry"}
const TALK_JAW := [0.3, 1.0, 0.5, 0.0, 0.8, 0.4, 1.0, 0.2]
const STRIP_DISTANCE := 1.5
const STRIP_CROP := Rect2i(400, 40, 480, 640)


## The standing clips (those without a prop or a path: not idle, walk or CLIP_SETUPS) on the start
## preset: per clip a sheet of ANIM_FRAMES frames from the front three-quarters (`anim_<clip>`),
## the same frames at the game's zoom (`anim_<clip>_game`; each must change the dwarf there, see
## ANIM_CHANGED_MIN), and for talk and listen a closer strip with an expression on
## (`anim_<clip>_face`, talk with the jaw moving).
func _anim_test() -> void:
	creator.load_preset(creator.START_PRESET)
	var clips := creator.rig.clip_names().filter(func(c): return not c in ["idle", "walk"] and not creator.CLIP_SETUPS.has(c))
	if clips.is_empty():
		_fail("anim: the base has no gesture clips")
		return
	print("creator shots: gesture clips ", clips)
	var was_blinking: bool = creator.blinking
	creator.set_blinking(false)
	creator.ui_layer.visible = false
	var face = creator.rig.face
	# Idle's own movement at the game's zoom, for reference.
	creator.set_view(Stage.View.GAME)
	var still := await _game_crop("idle", 0)
	var idle_most := 0
	for f in range(0, roundi(creator.rig.clip_length("idle") * 30.0), 30):
		idle_most = maxi(idle_most, _changed_pixels(still, await _game_crop("idle", f)))
	print("creator shots: anim: idle changes at most %d px at the game's zoom" % idle_most)
	for clip in clips:
		var n := roundi(creator.rig.clip_length(clip) * 30.0)
		var frames := range(ANIM_FRAMES).map(func(i): return i * n / ANIM_FRAMES)
		creator.set_view(Stage.View.TURNTABLE)
		await _sheet(clip, frames, ANIM_YAW, ANIM_DISTANCE, "anim_" + clip)
		creator.ui_layer.visible = false
		creator.set_view(Stage.View.GAME)
		var row := Image.create(GAME_CROP * GAME_SCALE * frames.size(), GAME_CROP * GAME_SCALE, false, Image.FORMAT_RGB8)
		var most := 0
		for i in frames.size():
			var img := await _game_crop(clip, frames[i])
			most = maxi(most, _changed_pixels(still, img))
			img.resize(GAME_CROP * GAME_SCALE, GAME_CROP * GAME_SCALE, Image.INTERPOLATE_NEAREST)
			row.blit_rect(img, Rect2i(Vector2i.ZERO, img.get_size()), Vector2i(i * GAME_CROP * GAME_SCALE, 0))
		_save(row, "anim_%s_game" % clip)
		print("creator shots: anim %s: frames %s; at the game's zoom changes up to %d px from idle" % [clip, frames, most])
		if most < ANIM_CHANGED_MIN:
			_fail("anim %s: changes only %d px at the game's zoom (at least %d; idle alone %d)" % [clip, most, ANIM_CHANGED_MIN, idle_most])
		if ANIM_FACES.has(clip) and face != null:
			creator.set_view(Stage.View.TURNTABLE)
			var strip := Image.create(STRIP_CROP.size.x / 2 * frames.size(), STRIP_CROP.size.y / 2, false, Image.FORMAT_RGB8)
			for i in frames.size():
				var fixed := {ANIM_FACES[clip]: 1.0}
				if clip in creator.rig.clips.get("face_talk", []):
					fixed["talk_jaw"] = TALK_JAW[i % TALK_JAW.size()]
					fixed["talk_corners"] = TALK_JAW[i % TALK_JAW.size()]
				face.fixed = fixed
				await _pose(clip, frames[i])
				var skel: Skeleton3D = creator.rig.skeleton
				var chest: Vector3 = skel.global_transform * skel.get_bone_global_pose(skel.find_bone("Spine02")).origin
				creator.stage.focus = chest + Vector3(0, 0.12, 0)
				creator.stage.set_orbit(ANIM_YAW, -6.0, STRIP_DISTANCE)
				var img := await _face_crop(STRIP_CROP)
				img.resize(STRIP_CROP.size.x / 2, STRIP_CROP.size.y / 2, Image.INTERPOLATE_LANCZOS)
				strip.blit_rect(img, Rect2i(Vector2i.ZERO, img.get_size()), Vector2i(i * STRIP_CROP.size.x / 2, 0))
			face.fixed = {}
			_save(strip, "anim_%s_face" % clip)
	creator.set_blinking(was_blinking)
	creator.set_view(Stage.View.TURNTABLE)
	creator.stage.reset_view()
	creator.ui_layer.visible = true
	creator.set_clip("idle")


## GAME_CROP pixels around the dwarf at frame `frame` of `clip`, in the game view.
func _game_crop(clip: String, frame: int) -> Image:
	await _pose(clip, frame)
	await RenderingServer.frame_post_draw
	var img := get_viewport().get_texture().get_image()
	img.convert(Image.FORMAT_RGB8)
	var at := Vector2i(creator.stage.camera.unproject_position(creator.rig.global_position + Vector3(0, 0.55, 0)))
	return img.get_region(Rect2i(at.x - GAME_CROP / 2, at.y - GAME_CROP / 2, GAME_CROP, GAME_CROP))


## Pixels whose channels differ by more than PIXEL_STEP between two same-sized images.
func _changed_pixels(a: Image, b: Image) -> int:
	var n := 0
	for y in a.get_height():
		for x in a.get_width():
			var p := a.get_pixel(x, y)
			var q := b.get_pixel(x, y)
			if maxf(maxf(absf(p.r - q.r), absf(p.g - q.g)), absf(p.b - q.b)) * 255.0 > PIXEL_STEP:
				n += 1
	return n
