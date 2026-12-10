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
## skin swatches do not render as an ordered range of skin tones, or a preset does not come back
## the same after saving and loading.
##
## The binding test loads skinned shells from TEST_SKINNED, a folder outside the catalogue (the
## user never sees them), puts them on, checks and shoots them, then takes them out again. The
## regions test does the same with a male_v3 shell from TEST_REGIONS that covers the torso.

const Stage := preload("res://creator/stage.gd")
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
## whole body (the front-most surface there).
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
		front[r] = _same_pixels(alone, whole, empty)
		if front[r].size() < 300:
			_fail("regions test: region %s shows only %d px from the front" % [r, front[r].size()])

	# The shell on, its own meshes off: the torso is not drawn, the regions next to it are.
	creator.equip(shell.slot, shell.id)
	var covered := await _grab_covered(null, shell.slot)
	var torso_drawn := _kept(covered, whole, front[COVERED])
	print("creator shots: regions: %s covered, %d of its %d front px still drawn" % [COVERED, torso_drawn, front[COVERED].size()])
	if torso_drawn > 0:
		_fail("regions test: %d px of %s still drawn under %s" % [torso_drawn, COVERED, shell.id])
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
		front[r] = _same_pixels(await _grab_covered(all.filter(func(x): return x != r)), whole, empty)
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
