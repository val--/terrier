extends Node3D
## Character creator test scene (README "Character creator"): try dwarf bases with pieces on
## them (hair, beards, headwear, clothes, back and hand items), recolour them from curated
## palettes, and watch them play every clip next to the props the clip needs, close up, on the
## hands, or at the game's real size. Separate from the game: main.tscn never loads it.
##
##     godot --path godot res://creator/creator.tscn
##
## Everything it offers comes from the catalogue files (catalogue.gd): a new base or piece shows
## up once its files are in place and imported. Presets are JSON in res://creator/presets/.
## Screenshots without a desktop (exit code 1 on failure):
##
##     tools/xvfb-godot --path godot res://creator/creator.tscn -- --shots="$PWD/out/creator"

const Catalogue := preload("res://creator/catalogue.gd")
const DwarfRig := preload("res://creator/dwarf_rig.gd")
const Stage := preload("res://creator/stage.gd")
const Ui := preload("res://creator/ui_kit.gd")
const Shots := preload("res://creator/shots.gd")

const PRESET_FORMAT := 1
const PRESETS_DIR := "res://creator/presets"
const FPS := 30.0
## Each clip's prop, where it starts, and where the turntable looks (the middle of the action).
const CLIP_SETUPS := {
	"dig": {"prop": "rock", "focus": Vector3(0, 0.6, 0.4)},
	"climb_up": {"prop": "ledge_up", "focus": Vector3(0, 1.0, 0.6)},
	"climb_down": {"prop": "ledge_down", "start": Vector3(0, 1, 0), "focus": Vector3(0, 0.9, 0.5)},
	"ramp_up": {"prop": "ramp_up", "start": Vector3(0, 0, -0.5), "focus": Vector3(0, 0.9, 1.0)},
	"ramp_down": {"prop": "ramp_down", "start": Vector3(0, 1, -1.0), "focus": Vector3(0, 0.9, 0.5)},
}
## Ramp clips walk this far (metres along +Z) at the clip's own ground speed, then start over.
const RAMP_WALK := 3.0
const VIEW_NAMES := ["Turntable", "Game view", "Hands"]

var catalogue := Catalogue.new()
var stage: Stage
var rig: DwarfRig
## The UI layer (shots hide it for clean crops).
var ui_layer: CanvasLayer:
	get:
		return _layer
## The look being edited; also the preset format:
## {format, base, shared: {id: "#hex"}, base_colours: {zone: "#hex"},
##  parts: {slot: {id, colours: {zone: "#hex"}}}}. A colour left out is the default.
var state := {}
var clip := "idle"
var playing := true
var speed := 1.0
## Seconds into the clip's timeline (a ramp clip's timeline is the whole walk).
var t := 0.0
var show_props := true
var shots_dir := ""

var _layer: CanvasLayer
var _ui_root: Control
var _base_select: OptionButton
var _base_note: Label
var _slots_box: VBoxContainer
var _colours_box: VBoxContainer
var _view_buttons: Array[Button] = []
var _view_extra: HFlowContainer
var _clip_select: OptionButton
var _play_button: Button
var _speed_slider: HSlider
var _speed_label: Label
var _frame_slider: HSlider
var _frame_label: Label
var _preset_name: LineEdit
var _preset_select: OptionButton
var _status: Label
var _status_time := 0.0
var _rng := RandomNumberGenerator.new()


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--shots="):
			shots_dir = arg.trim_prefix("--shots=")
	get_window().title = "Terrier: dwarf creator"
	catalogue.load_all()
	stage = Stage.new()
	add_child(stage)
	_build_ui()
	get_viewport().size_changed.connect(_fit_ui_scale)
	_fit_ui_scale()
	if catalogue.bases.is_empty():
		_say("No base body in %s: nothing to show." % Catalogue.BASES_DIR, true)
	else:
		reset_look()
	if not catalogue.errors.is_empty():
		_say("%d catalogue problem(s), see the log: %s" % [catalogue.errors.size(), catalogue.errors[0]], true)
	if shots_dir != "":
		var shots := Shots.new()
		shots.creator = self
		add_child(shots)
		shots.run.call_deferred()


# --- The look -------------------------------------------------------------------------------------


## Back to the first base, nothing worn, original colours, idle.
func reset_look() -> void:
	var base_id: String = state.get("base", catalogue.bases[0].id) if not state.is_empty() else catalogue.bases[0].id
	state = {"format": PRESET_FORMAT, "base": base_id, "shared": {}, "base_colours": {}, "parts": {}}
	_rebuild_dwarf()
	set_clip("idle")
	t = 0.0
	stage.reset_view()


func set_base(id: String) -> void:
	state.base = id
	_rebuild_dwarf()


## Puts piece `id` ("" for none) in `slot`, taking off what conflicts with it.
func equip(slot: String, id: String) -> void:
	var removed := catalogue.equip(state.parts, slot, id)
	for s in removed:
		rig.equip(s, {})
	if not rig.equip(slot, catalogue.part(slot, id) if id != "" else {}):
		state.parts.erase(slot)
		_say("Could not put on %s: %s" % [id, rig.errors[-1]], true)
	elif not removed.is_empty():
		_say("Took off: %s (conflicts with %s)" % [", ".join(removed), catalogue.part(slot, id).name])
	_apply_hidden()
	_apply_colours()
	_refresh_slots()


## Steps through `slot`'s pieces that fit the base, with "none" between the last and the first.
func cycle(slot: String, step: int) -> void:
	var ids := [""] + catalogue.pieces_for(slot, state.base).map(func(p): return p.id)
	var now: String = state.parts.get(slot, {}).get("id", "")
	equip(slot, ids[posmod(ids.find(now) + step, ids.size())])


## `owner`: "shared", "base" or a slot. `c`: a Color or null (back to the default).
func set_colour(owner: String, zone: String, c: Variant) -> void:
	var into: Dictionary
	match owner:
		"shared": into = state.shared
		"base": into = state.base_colours
		_: into = state.parts[owner].colours
	if c == null:
		into.erase(zone)
	else:
		into[zone] = "#" + (c as Color).to_html(false)
	_apply_colours()
	_refresh_slots()
	_refresh_colours()


func randomise() -> void:
	var worn := {}
	for slot in catalogue.slot_ids:
		var pieces := catalogue.pieces_for(slot, state.base)
		if pieces.is_empty() or _rng.randf() < 0.35:
			continue
		catalogue.equip(worn, slot, pieces[_rng.randi_range(0, pieces.size() - 1)].id)
	state.parts = worn
	state.shared = {}
	for s in catalogue.shared:
		state.shared[s.id] = _random_hex(s.palette)
	state.base_colours = {}
	for z in _base().colours:
		if z.shared == "":
			state.base_colours[z.id] = _random_hex(z.palette)
	for slot in worn:
		for z in catalogue.part(slot, worn[slot].id).colours:
			if z.shared == "":
				worn[slot].colours[z.id] = _random_hex(z.palette)
	_rebuild_dwarf()


func _random_hex(palette: String) -> String:
	var p := catalogue.palette(palette)
	return "#" + (p[_rng.randi_range(0, p.size() - 1)].colour as Color).to_html(false)


func _base() -> Dictionary:
	return catalogue.base(state.base)


## Rebuilds the dwarf from `state`: base, worn pieces (dropping those that do not fit), colours.
func _rebuild_dwarf() -> void:
	if rig != null:
		remove_child(rig)
		rig.queue_free()
	rig = DwarfRig.new()
	add_child(rig)
	if not rig.build(_base()):
		_say("Base %s does not load: %s" % [state.base, rig.errors[0]], true)
		return
	rig.feet.ground = stage.ground_height
	var dropped := []
	for slot in state.parts.keys():
		var p := catalogue.part(slot, state.parts[slot].id)
		if p.is_empty() or not (p.bases.is_empty() or state.base in p.bases) or not rig.equip(slot, p):
			state.parts.erase(slot)
			dropped.append(slot)
	if not dropped.is_empty():
		_say("Left off (does not fit this base): " + ", ".join(dropped), true)
	_apply_hidden()
	_apply_colours()
	_refresh_base()
	_refresh_slots()
	_refresh_colours()
	_refresh_clips()


func _apply_hidden() -> void:
	var hidden := catalogue.hidden_slots(state.parts)
	for slot in state.parts:
		rig.set_slot_visible(slot, not hidden.has(slot))


func _apply_colours() -> void:
	for z in _base().colours:
		rig.set_colour("base", z.id, _zone_value("base", z))
	for slot in state.parts:
		for z in catalogue.part(slot, state.parts[slot].id).colours:
			rig.set_colour(slot, z.id, _zone_value(slot, z))


## The colour a zone shows: the one chosen (the shared one for a shared zone), else the piece's
## default, else null (the texture's own colours).
func _zone_value(owner: String, z: Dictionary) -> Variant:
	var hex := ""
	if z.shared != "":
		hex = state.shared.get(z.shared, "")
	elif owner == "base":
		hex = state.base_colours.get(z.id, "")
	else:
		hex = state.parts[owner].colours.get(z.id, "")
	return Color.html(hex) if hex != "" else z.default


# --- Animation -----------------------------------------------------------------------------------


func set_clip(name: String) -> void:
	clip = name
	t = 0.0
	var setup: Dictionary = CLIP_SETUPS.get(clip, {})
	stage.focus = setup.get("focus", Vector3(0, 0.6, 0))
	_apply_props()
	if _clip_select != null:
		var names := rig.clip_names()
		_clip_select.select(names.find(clip))
	_sync_timeline_ui()


func _apply_props() -> void:
	stage.set_prop(CLIP_SETUPS.get(clip, {}).get("prop", "") if show_props else "")


## The clip's timeline in seconds: a ramp clip walks RAMP_WALK at its ground speed (looping the
## clip); any other is the clip itself.
func timeline() -> float:
	var ramp := _ramp_speed()
	return RAMP_WALK / ramp if ramp > 0.0 else rig.clip_length(clip)


## A ramp clip's ground speed in m/s at 1x (dwarf_clips.json), or 0 if it is not walked.
func _ramp_speed() -> float:
	if not clip.begins_with("ramp") or not rig.clips.has(clip):
		return 0.0
	return float(rig.clips[clip].get("ground_speed_heights_per_second", 0.0)) * rig.height


## Poses the dwarf at `t`: the clip's frame, and where its root is (climbs follow their root path
## from the clips file, ramps walk along the ramp), with feet on the ground except while climbing.
func apply_time() -> void:
	var length := rig.clip_length(clip)
	var setup: Dictionary = CLIP_SETUPS.get(clip, {})
	var pos: Vector3 = setup.get("start", Vector3.ZERO)
	var clip_t := fposmod(t, length) if length > 0.0 else 0.0
	var climbing: bool = clip.begins_with("climb") and rig.clips.has(clip) and rig.clips[clip].has("root")
	if climbing:
		clip_t = clampf(t, 0.0, length)
		var r := _climb_root(rig.clips[clip].root, clip_t / length)
		pos += Vector3(0, r.y, r.x)
	elif _ramp_speed() > 0.0:
		pos.z += t * _ramp_speed()
		pos.y = stage.ground_height(pos.x, pos.z)
	rig.position = pos
	rig.feet.body_y = pos.y
	rig.feet.influence = 0.0 if climbing else 1.0
	rig.pose(clip, clip_t)
	stage.dwarf_at = pos


## The clips file's root path ([[along, up], ...] per frame, in blocks) at `progress` 0..1.
func _climb_root(root: Array, progress: float) -> Vector2:
	var f := clampf(progress, 0.0, 1.0) * (root.size() - 1)
	var i := mini(floori(f), root.size() - 2)
	return Vector2(root[i][0], root[i][1]).lerp(Vector2(root[i + 1][0], root[i + 1][1]), f - i)


func _process(delta: float) -> void:
	if rig == null or rig.player == null:
		return
	if playing:
		var span := timeline()
		t = fposmod(t + delta * speed, span) if span > 0.0 else 0.0
	apply_time()
	stage.hands = rig.hand_points()
	_sync_timeline_ui()
	if _status_time > 0.0:
		_status_time -= delta
		if _status_time <= 0.0:
			_status.text = ""


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		if event.button_mask & MOUSE_BUTTON_MASK_LEFT:
			stage.orbit(event.relative)
		elif event.button_mask & (MOUSE_BUTTON_MASK_RIGHT | MOUSE_BUTTON_MASK_MIDDLE):
			stage.pan(event.relative)
	elif event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			stage.zoom(1)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			stage.zoom(-1)
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.physical_keycode:
			KEY_SPACE:
				_toggle_play()
			KEY_Q:
				stage.turn_game(-1)
			KEY_E:
				stage.turn_game(1)


# --- Presets -------------------------------------------------------------------------------------


## Writes the look as `<name>.json` in PRESETS_DIR (or `dir`). Returns the path, "" on failure.
func save_preset(name: String, dir := PRESETS_DIR) -> String:
	var file := name.strip_edges().to_lower().replace(" ", "_").validate_filename()
	if file == "":
		_say("Give the preset a name first.", true)
		return ""
	DirAccess.make_dir_recursive_absolute(dir)
	var path := dir.path_join(file + ".json")
	var data := state.duplicate(true)
	data.name = name.strip_edges()
	var f := FileAccess.open(path, FileAccess.WRITE)
	if f == null:
		_say("Could not write %s: %s" % [path, error_string(FileAccess.get_open_error())], true)
		return ""
	f.store_string(JSON.stringify(data, "  ", false) + "\n")
	f.close()
	_say("Saved preset \"%s\" (%s)" % [data.name, path])
	_refresh_presets()
	return path


## Loads a preset file; what it names that is missing or does not fit is left out, and said.
func load_preset(path: String) -> bool:
	var d: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if not d is Dictionary or d.get("format") != PRESET_FORMAT:
		_say("%s is not a format-%d preset" % [path, PRESET_FORMAT], true)
		return false
	if catalogue.base(str(d.get("base", ""))).is_empty():
		_say("%s: no base %s in the catalogue" % [path, d.get("base")], true)
		return false
	var skipped := []
	var worn := {}
	var parts: Dictionary = d.get("parts", {})
	for slot in parts:
		var id := str(parts[slot].get("id", ""))
		if catalogue.part(slot, id).is_empty():
			skipped.append("%s/%s" % [slot, id])
			continue
		catalogue.equip(worn, slot, id)
		worn[slot].colours = _hex_only(parts[slot].get("colours", {}), skipped)
	state = {"format": PRESET_FORMAT, "base": str(d.base), "shared": _hex_only(d.get("shared", {}), skipped),
		"base_colours": _hex_only(d.get("base_colours", {}), skipped), "parts": worn}
	_rebuild_dwarf()
	if skipped.is_empty():
		_say("Loaded preset \"%s\"" % d.get("name", path.get_file()))
	else:
		_say("Loaded \"%s\", left out: %s" % [d.get("name", path.get_file()), ", ".join(skipped)], true)
	return true


func _hex_only(colours: Dictionary, skipped: Array) -> Dictionary:
	var out := {}
	for k in colours:
		if Color.html_is_valid(str(colours[k])):
			out[k] = str(colours[k])
		else:
			skipped.append("colour %s" % k)
	return out


func preset_files() -> PackedStringArray:
	var out := PackedStringArray()
	if DirAccess.dir_exists_absolute(PRESETS_DIR):
		for f in DirAccess.get_files_at(PRESETS_DIR):
			if f.get_extension() == "json":
				out.append(PRESETS_DIR.path_join(f))
	return out


# --- UI ------------------------------------------------------------------------------------------


func _build_ui() -> void:
	_layer = CanvasLayer.new()
	add_child(_layer)
	_ui_root = Control.new()
	_ui_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_ui_root.theme = Ui.make_theme()
	_layer.add_child(_ui_root)

	var left := _side_panel(true)
	var title := Label.new()
	title.text = "Dwarf creator"
	title.add_theme_font_size_override("font_size", 22)
	left.add_child(title)
	left.add_child(Ui.header("Base body"))
	_base_select = OptionButton.new()
	_base_select.focus_mode = Control.FOCUS_NONE
	_base_select.item_selected.connect(func(i): set_base(catalogue.bases[i].id))
	left.add_child(_base_select)
	_base_note = Ui.muted("")
	left.add_child(_base_note)
	left.add_child(Ui.header("Pieces"))
	_slots_box = VBoxContainer.new()
	_slots_box.add_theme_constant_override("separation", 8)
	left.add_child(_slots_box)

	var right := _side_panel(false)
	right.add_child(Ui.header("Colours"))
	_colours_box = VBoxContainer.new()
	right.add_child(_colours_box)

	right.add_child(Ui.header("View"))
	var views := HBoxContainer.new()
	for i in VIEW_NAMES.size():
		var b := Ui.button(VIEW_NAMES[i], func(): set_view(i))
		b.toggle_mode = true
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		views.add_child(b)
		_view_buttons.append(b)
	right.add_child(views)
	_view_extra = HFlowContainer.new()
	right.add_child(_view_extra)

	right.add_child(Ui.header("Animation"))
	_clip_select = OptionButton.new()
	_clip_select.focus_mode = Control.FOCUS_NONE
	_clip_select.item_selected.connect(func(i): set_clip(rig.clip_names()[i]))
	right.add_child(_clip_select)
	var play_row := HBoxContainer.new()
	_play_button = Ui.button("Pause", _toggle_play, "Space")
	_play_button.custom_minimum_size.x = 76
	play_row.add_child(_play_button)
	_speed_slider = HSlider.new()
	_speed_slider.min_value = 0.05
	_speed_slider.max_value = 2.0
	_speed_slider.step = 0.05
	_speed_slider.value = 1.0
	_speed_slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_speed_slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_speed_slider.focus_mode = Control.FOCUS_NONE
	_speed_slider.value_changed.connect(_on_speed)
	play_row.add_child(_speed_slider)
	_speed_label = Label.new()
	_speed_label.text = "1.00×"
	_speed_label.custom_minimum_size.x = 46
	play_row.add_child(_speed_label)
	right.add_child(play_row)
	_frame_slider = HSlider.new()
	_frame_slider.step = 1.0
	_frame_slider.focus_mode = Control.FOCUS_NONE
	_frame_slider.value_changed.connect(_on_scrub)
	right.add_child(_frame_slider)
	_frame_label = Ui.muted("", 12)
	right.add_child(_frame_label)
	var props := CheckBox.new()
	props.text = "Show props (ledge, ramp, rock)"
	props.button_pressed = true
	props.focus_mode = Control.FOCUS_NONE
	props.toggled.connect(_on_props)
	right.add_child(props)

	right.add_child(Ui.header("Presets"))
	var save_row := HBoxContainer.new()
	_preset_name = LineEdit.new()
	_preset_name.placeholder_text = "Preset name"
	_preset_name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	save_row.add_child(_preset_name)
	save_row.add_child(Ui.button("Save", func(): save_preset(_preset_name.text)))
	right.add_child(save_row)
	var load_row := HBoxContainer.new()
	_preset_select = OptionButton.new()
	_preset_select.focus_mode = Control.FOCUS_NONE
	_preset_select.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_preset_select.clip_text = true
	load_row.add_child(_preset_select)
	load_row.add_child(Ui.button("Load", _load_selected))
	right.add_child(load_row)
	var look_row := HBoxContainer.new()
	for spec in [["Randomise", randomise], ["Reset", reset_look]]:
		var b := Ui.button(spec[0], spec[1])
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		look_row.add_child(b)
	right.add_child(look_row)
	_refresh_presets()

	var hint := Ui.muted("Drag: orbit   Right drag: pan   Wheel: zoom   Space: play / pause", 12)
	hint.autowrap_mode = TextServer.AUTOWRAP_OFF
	hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hint.anchor_left = 0.5
	hint.anchor_right = 0.5
	hint.offset_left = -300
	hint.offset_right = 300
	hint.offset_top = 14
	hint.offset_bottom = 34
	hint.add_theme_constant_override("outline_size", 5)
	hint.add_theme_color_override("font_color", Ui.TEXT)
	_ui_root.add_child(hint)
	_status = Label.new()
	_status.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.anchor_left = 0.5
	_status.anchor_right = 0.5
	_status.anchor_top = 1.0
	_status.anchor_bottom = 1.0
	_status.offset_left = -300
	_status.offset_right = 300
	_status.offset_top = -64
	_status.offset_bottom = -16
	_status.vertical_alignment = VERTICAL_ALIGNMENT_BOTTOM
	_status.add_theme_constant_override("outline_size", 6)
	_ui_root.add_child(_status)
	set_view(Stage.View.TURNTABLE)


## A rounded panel down one side with a scrolling column; returns the column.
func _side_panel(left: bool) -> VBoxContainer:
	var panel := PanelContainer.new()
	panel.anchor_top = 0.0
	panel.anchor_bottom = 1.0
	panel.anchor_left = 0.0 if left else 1.0
	panel.anchor_right = panel.anchor_left
	var width := 318.0 if left else 304.0
	panel.offset_top = 12
	panel.offset_bottom = -12
	panel.offset_left = 12.0 if left else -12.0 - width
	panel.offset_right = 12.0 + width if left else -12.0
	_ui_root.add_child(panel)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	panel.add_child(scroll)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(col)
	return col


## Laid out for 1280x720; bigger windows scale the UI up (whole steps of 0.25), while the 3D view
## keeps the game's pixels per metre for the game view.
func _fit_ui_scale() -> void:
	var size := get_viewport().get_visible_rect().size
	var k := maxf(1.0, floorf(minf(size.x / 1280.0, size.y / 720.0) * 4.0) / 4.0)
	_layer.scale = Vector2.ONE * k
	_ui_root.position = Vector2.ZERO
	_ui_root.size = size / k


func _on_speed(v: float) -> void:
	speed = v
	_speed_label.text = "%.2f×" % v


func _on_scrub(v: float) -> void:
	playing = false
	t = v / FPS
	_sync_play_button()


func _on_props(on: bool) -> void:
	show_props = on
	_apply_props()


func _load_selected() -> void:
	if _preset_select.selected >= 0 and not _preset_select.disabled:
		load_preset(_preset_select.get_item_metadata(_preset_select.selected))


func set_view(v: int) -> void:
	stage.set_view(v)
	for i in _view_buttons.size():
		_view_buttons[i].set_pressed_no_signal(i == v)
	for c in _view_extra.get_children():
		c.queue_free()
	match v:
		Stage.View.TURNTABLE:
			var spin := CheckBox.new()
			spin.text = "Auto-spin"
			spin.focus_mode = Control.FOCUS_NONE
			spin.button_pressed = stage.auto_spin
			spin.toggled.connect(func(on): stage.auto_spin = on)
			_view_extra.add_child(spin)
		Stage.View.GAME:
			var zoom := OptionButton.new()
			zoom.focus_mode = Control.FOCUS_NONE
			for z in Stage.GAME_ZOOMS:
				zoom.add_item("Zoom %d%s" % [z, " (default)" if z == Stage.GAME_ZOOM_DEFAULT else ""])
			zoom.select(Stage.GAME_ZOOMS.find(stage.game_zoom) if stage.game_zoom in Stage.GAME_ZOOMS else -1)
			zoom.item_selected.connect(func(i): stage.game_zoom = Stage.GAME_ZOOMS[i])
			_view_extra.add_child(zoom)
			_view_extra.add_child(Ui.button("⟲", func(): stage.turn_game(-1), "Turn the camera (Q)"))
			_view_extra.add_child(Ui.button("⟳", func(): stage.turn_game(1), "Turn the camera (E)"))
		Stage.View.HANDS:
			for spec in [["Left", 0], ["Both", -1], ["Right", 1]]:
				var b := Ui.button(spec[0], func(): set_hand(spec[1]))
				b.toggle_mode = true
				b.set_pressed_no_signal(stage.hand == spec[1])
				_view_extra.add_child(b)
	_view_extra.add_child(Ui.button("Reset view", stage.reset_view))


## Which hand the hands view frames: an index into the base's `hands`, or -1 for both. Starts
## from a front three-quarter view on that hand's side.
func set_hand(i: int) -> void:
	stage.hand = i
	set_view(Stage.View.HANDS)
	stage.reset_view()


func _toggle_play() -> void:
	playing = not playing
	_sync_play_button()


func _sync_play_button() -> void:
	if _play_button != null:
		_play_button.text = "Pause" if playing else "Play"


func _sync_timeline_ui() -> void:
	if _frame_slider == null or rig == null or rig.player == null:
		return
	_frame_slider.set_value_no_signal(0.0)  # a lower max would clamp the value with a signal
	_frame_slider.max_value = roundf(timeline() * FPS)
	_frame_slider.set_value_no_signal(roundf(t * FPS))
	var length := rig.clip_length(clip)
	var frame := roundi(fposmod(t, length) * FPS) if not clip.begins_with("climb") else roundi(minf(t, length) * FPS)
	var text := "Frame %d / %d   (%.2f s)" % [frame, roundi(length * FPS), t]
	if _ramp_speed() > 0.0:
		text += "   walking %.2f m/s" % (_ramp_speed() * speed)
	_frame_label.text = text
	_sync_play_button()


func _refresh_base() -> void:
	_base_select.clear()
	for b in catalogue.bases:
		_base_select.add_item(b.name + (" (placeholder)" if b.placeholder else ""))
	_base_select.select(catalogue.bases.find(_base()))
	_base_note.text = _base().note


func _refresh_clips() -> void:
	_clip_select.clear()
	var names := rig.clip_names()
	for n in names:
		_clip_select.add_item(n.capitalize())
	if not clip in names:
		clip = names[0]
	set_clip(clip)


func _refresh_presets() -> void:
	_preset_select.clear()
	for p in preset_files():
		_preset_select.add_item(p.get_file().get_basename().capitalize())
		_preset_select.set_item_metadata(_preset_select.item_count - 1, p)
	if _preset_select.item_count == 0:
		_preset_select.add_item("No presets yet")
		_preset_select.disabled = true
	else:
		_preset_select.disabled = false


func _refresh_slots() -> void:
	for c in _slots_box.get_children():
		c.queue_free()
	var hidden := catalogue.hidden_slots(state.parts)
	for s in catalogue.slots:
		var slot: String = s.id
		var pieces := catalogue.pieces_for(slot, state.base)
		var worn: Dictionary = state.parts.get(slot, {})
		var p := catalogue.part(slot, worn.get("id", "")) if not worn.is_empty() else {}
		var block := VBoxContainer.new()
		block.add_theme_constant_override("separation", 3)
		var row := HBoxContainer.new()
		var label := Label.new()
		label.text = s.label
		label.custom_minimum_size.x = 84
		row.add_child(label)
		var prev := Ui.button("‹", func(): cycle(slot, -1), "Previous")
		var next := Ui.button("›", func(): cycle(slot, 1), "Next")
		prev.disabled = pieces.is_empty()
		next.disabled = pieces.is_empty()
		row.add_child(prev)
		var name := Label.new()
		name.text = p.name if not p.is_empty() else ("None" if not pieces.is_empty() else "None (no pieces for this base yet)")
		name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		name.custom_minimum_size.x = 100
		if pieces.is_empty():
			name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
			name.add_theme_font_size_override("font_size", 12)
		else:
			name.clip_text = true
		if p.is_empty():
			name.add_theme_color_override("font_color", Ui.MUTED)
		row.add_child(name)
		row.add_child(next)
		block.add_child(row)
		if not p.is_empty():
			var tags := HFlowContainer.new()  # wraps instead of widening the panel
			if p.placeholder:
				tags.add_child(Ui.badge("PLACEHOLDER", Ui.PLACEHOLDER))
			tags.add_child(Ui.badge(p.mode.to_upper() + (" · " + p.bone if p.mode == "rigid" else ""), Ui.MUTED))
			if hidden.has(slot):
				tags.add_child(Ui.badge("hidden by " + hidden[slot], Ui.ACCENT))
			block.add_child(tags)
			for z in p.colours:
				if z.shared != "":
					continue
				var zl := Ui.muted(z.label, 12)
				block.add_child(zl)
				var hex: String = worn.colours.get(z.id, "")
				block.add_child(Ui.swatches(catalogue.palette(z.palette), Color.html(hex) if hex != "" else null,
					"Default", func(c): set_colour(slot, z.id, c)))
		_slots_box.add_child(block)


func _refresh_colours() -> void:
	for c in _colours_box.get_children():
		c.queue_free()
	for s in catalogue.shared:
		_colours_box.add_child(Ui.muted(s.label, 13))
		var hex: String = state.shared.get(s.id, "")
		_colours_box.add_child(Ui.swatches(catalogue.palette(s.palette), Color.html(hex) if hex != "" else null,
			"Original / piece default", func(c): set_colour("shared", s.id, c)))
	for z in _base().get("colours", []):
		if z.shared != "":
			continue
		_colours_box.add_child(Ui.muted(z.label, 13))
		var hex: String = state.base_colours.get(z.id, "")
		_colours_box.add_child(Ui.swatches(catalogue.palette(z.palette), Color.html(hex) if hex != "" else null,
			"Original", func(c): set_colour("base", z.id, c)))


## A line at the bottom of the screen for a few seconds (`problem`: also a warning in the log).
func _say(text: String, problem := false) -> void:
	if problem:
		push_warning("creator: " + text)
	else:
		print("creator: ", text)
	if _status != null:
		_status.text = text
		_status.add_theme_color_override("font_color", Ui.PLACEHOLDER if problem else Ui.TEXT)
		_status_time = 6.0
