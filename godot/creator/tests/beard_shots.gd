extends SceneTree
## Close-ups of beards in the creator, to judge a beard piece by eye (docs/dwarves.md "Identity pieces for
## male_v3", procedural beards). For each beard id given: the head from the front, three-quarter
## left and right, in profile (the sunlit side, then the side in shade) and from below the chin,
## bare and then under the hard hat with bushy brows, in Chestnut hair, and one shot at the game's
## zoom (hat on). With two ids, also a sheet of the first above the second from the same angles.
## Run it on the virtual display only:
##
##     tools/xvfb-godot --path godot --script res://creator/tests/beard_shots.gd -- \
##         --out="$PWD/out/beard-proc" --beards=beard_short,beard_short_proc

const CREATOR := "res://creator/creator.tscn"
const HAIR := "#6b4126"  # Chestnut
const HAT := "helmet_b"
const BROWS := "brows_bushy"
## Name -> [yaw, pitch] of the turntable, degrees.
const VIEWS := {"front": [0.0, -4.0], "tq_left": [38.0, -6.0], "tq_right": [-38.0, -6.0], "profile": [-90.0, -2.0], "profile_shade": [90.0, -2.0], "below": [18.0, 42.0]}
## The view's target: this far under the point between the eyes (metres), the turntable's yaw
## counted from where the head faces (the idle clip turns it).
const BELOW_EYES := 0.09
const DISTANCE := 0.95
const CROP := Rect2i(280, 0, 720, 720)
const TILE := 480

var _out := ""
var _beards := PackedStringArray()


func _initialize() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out="):
			_out = arg.trim_prefix("--out=")
		elif arg.begins_with("--beards="):
			_beards = arg.trim_prefix("--beards=").split(",", false)
	if _out == "" or _beards.is_empty() or DisplayServer.get_name() != "X11":
		push_error("beard_shots: needs --out=DIR --beards=ID[,ID], on tools/xvfb-godot (display: %s)" % DisplayServer.get_name())
		quit(1)
		return
	_run.call_deferred()


func _run() -> void:
	DirAccess.make_dir_recursive_absolute(_out)
	var creator: Node = (load(CREATOR) as PackedScene).instantiate()
	root.add_child(creator)
	await process_frame
	var problems := PackedStringArray(creator.catalogue.errors)
	creator.reset_look()
	creator.set_colour("shared", "hair", Color.html(HAIR))
	creator.ui_layer.visible = false
	# The bind pose, head straight (the idle clip turns it): the creator no longer poses the dwarf.
	creator.playing = false
	creator.set_process(false)
	creator.rig.skeleton.reset_bone_poses()
	var rows := {}
	for id in _beards:
		if creator.catalogue.part("beard", id).is_empty():
			problems.append("no beard %s in the catalogue" % id)
			continue
		creator.equip("beard", id)
		if creator.state.parts.get("beard", {}).get("id", "") != id:
			problems.append("beard %s did not go on" % id)
			continue
		for dressed in [false, true]:
			creator.equip("headwear", HAT if dressed else "")
			creator.equip("eyebrows", BROWS if dressed else "")
			creator.ui_layer.visible = false
			var tiles := []
			for view in VIEWS:
				var face := _face(creator.rig.skeleton)
				creator.stage.focus = face[0]
				creator.stage.set_orbit(face[1] + VIEWS[view][0], VIEWS[view][1], DISTANCE)
				var img := (await _grab()).get_region(CROP)
				img.save_png(_out.path_join("%s_%s%s.png" % [id, view, "_hat" if dressed else ""]))
				tiles.append(img)
			if not dressed:
				rows[id] = tiles
			_sheet([tiles], "%s_closeups%s" % [id, "_hat" if dressed else ""])
		creator.set_view(1)  # the game view, at the game's default zoom
		creator.ui_layer.visible = false
		var game := await _grab()
		game.save_png(_out.path_join("%s_game_zoom.png" % id))
		var crop := game.get_region(Rect2i(game.get_width() / 2 - 80, game.get_height() / 2 - 100, 160, 160))
		crop.resize(640, 640, Image.INTERPOLATE_NEAREST)
		crop.save_png(_out.path_join("%s_game_zoom_x4.png" % id))
		creator.set_view(0)
	if rows.size() == 2:
		_sheet(rows.values(), "compare_%s_vs_%s" % [rows.keys()[0], rows.keys()[1]])
	problems.append_array(creator.rig.errors)
	for p in problems:
		push_error("beard_shots: " + p)
	print("beard_shots: wrote ", _out, ", ", problems.size(), " problem(s)")
	quit(1 if not problems.is_empty() else 0)


## Where the face is and the yaw it faces (degrees), from the head and eye joints as posed.
func _face(skeleton: Skeleton3D) -> Array:
	var at := func(bone: String) -> Vector3:
		return skeleton.global_transform * skeleton.get_bone_global_pose(skeleton.find_bone(bone)).origin
	var eyes: Vector3 = (at.call("L_Eye") + at.call("R_Eye")) / 2.0
	var ahead: Vector3 = eyes - at.call("Head")
	return [eyes + Vector3(0, -BELOW_EYES, 0), rad_to_deg(atan2(ahead.x, ahead.z))]


func _grab() -> Image:
	for i in 6:
		await process_frame
	await RenderingServer.frame_post_draw
	var img := root.get_texture().get_image()
	img.convert(Image.FORMAT_RGB8)
	return img


func _sheet(rows: Array, name: String) -> void:
	var sheet := Image.create(TILE * rows[0].size(), TILE * rows.size(), false, Image.FORMAT_RGB8)
	for r in rows.size():
		for c in rows[r].size():
			var tile: Image = rows[r][c].duplicate()
			tile.resize(TILE, TILE, Image.INTERPOLATE_LANCZOS)
			sheet.blit_rect(tile, Rect2i(0, 0, TILE, TILE), Vector2i(c * TILE, r * TILE))
	sheet.save_png(_out.path_join(name + ".png"))
