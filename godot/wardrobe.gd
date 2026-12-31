extends PanelContainer
## The wardrobe (V, or a click on a dwarf in the whole world): one dwarf's looks, changed under the
## player's eyes. His name (arrows: the next dwarf), a portrait that turns with the mouse, then a
## row per part of his face and of his clothes (dwarf_looks.gd FACE, CLOTHES): arrows to go through
## the pieces, "none" among them, and a line of colours. Every change is worn at once
## (`changed`: main.gd dresses him and keeps it). N, or the arrows under the portrait, has him go
## through what he does in the game (portrait.gd MOVES). The game goes on meanwhile.

signal changed(index: int, look: Dictionary)
signal closed
## The arrows by his name: another dwarf, whom main.gd opens.
signal asked(index: int)

const DwarfLooks := preload("res://dwarf_looks.gd")
const GameSpeed := preload("res://game_speed.gd")
const Portrait := preload("res://portrait.gd")
const UiKit := preload("res://creator/ui_kit.gd")
const HudStyle := preload("res://hud_style.gd")
const WIDTH := 404.0
const PORTRAIT := Vector2i(376, 250)
const LABELS := {"hair": "Hair", "beard": "Beard", "moustache": "Moustache", "eyebrows": "Eyebrows",
	"outfit": "Outfit", "headwear": "Hat"}

var index := -1
var look := {}
var _names: Callable
var _count := 0
var _born: Callable
var _title: Label
var _rows: VBoxContainer
var _scroll: ScrollContainer
var _frame: SubViewportContainer
var _view: SubViewport
var _portrait: Portrait
var _items: Dictionary
var _move: Label
var _camera: Camera3D
var _look_at := Vector2(0.62, 1.0)  # Portrait.view, eased
var _last_usec := 0


## `names(index) -> String`; `born(index) -> Dictionary`: the looks he was born with; `items`: what he
## can carry (Portrait).
func _init(names: Callable, born: Callable, items: Dictionary) -> void:
	_items = items
	_names = names
	_born = born
	visible = false
	theme = HudStyle.theme()
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(12.0, 10.0)))
	custom_minimum_size.x = WIDTH


func _ready() -> void:
	var column := VBoxContainer.new()
	add_child(column)
	var head := HBoxContainer.new()
	column.add_child(head)
	head.add_child(UiKit.button("◀", func(): _go(-1), "The dwarf before"))
	_title = Label.new()
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	HudStyle.title(_title, 20)
	head.add_child(_title)
	head.add_child(UiKit.button("▶", func(): _go(1), "The next dwarf"))
	head.add_child(UiKit.button("✕", close, "Close (Esc)"))
	column.add_child(_picture())
	var moves := HBoxContainer.new()
	column.add_child(moves)
	moves.add_child(UiKit.button("◀", func(): next_move(-1), "What he did before (Shift+N)"))
	_move = Label.new()
	_move.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_move.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	moves.add_child(_move)
	moves.add_child(UiKit.button("N ▶", func(): next_move(1), "The next thing he does (N)"))
	var ways := HBoxContainer.new()
	column.add_child(ways)
	for way in [["Surprise me", func(): _change(DwarfLooks.roll(randi(), randi() % 60)), "New looks at random"],
			["As born", func(): _change(_born.call(index)), "The looks he came with"]]:
		var b := UiKit.button(way[0], way[1], way[2])
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		ways.add_child(b)
	_scroll = ScrollContainer.new()
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(_scroll)
	_rows = VBoxContainer.new()
	_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.add_child(_rows)


## Metres from the camera his shadows are drawn to: past him, at his farthest (Portrait.MOVES `far`).
const SHADOWS_TO := 9.0


## A small world of his own: the game's sky and sun, him, and a camera at his chest.
func _picture() -> Control:
	var frame := SubViewportContainer.new()
	frame.custom_minimum_size = PORTRAIT
	frame.stretch = true
	_frame = frame
	frame.tooltip_text = "Drag to turn him"
	_view = SubViewport.new()
	_view.size = PORTRAIT
	_view.own_world_3d = true
	_view.msaa_3d = Viewport.MSAA_4X
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	frame.add_child(_view)
	var sky := WorldEnvironment.new()
	sky.environment = preload("res://environment.tres").duplicate()
	sky.environment.background_mode = Environment.BG_COLOR
	sky.environment.background_color = Color(0.36, 0.45, 0.52)
	sky.environment.fog_enabled = false
	sky.environment.ambient_light_sky_contribution = 0.25  # the sky's blue greys dark skin in shade
	sky.environment.ambient_light_energy = 0.8
	_view.add_child(sky)
	var sun: DirectionalLight3D = preload("res://sun.tscn").instantiate()
	sun.rotation_degrees = Vector3(-38, 30, 0)
	# One close, soft shadow, not the game's: a hard hat's on a dark temple read as ragged black hair.
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	sun.directional_shadow_max_distance = SHADOWS_TO
	sun.shadow_blur = 2.5
	sun.shadow_opacity = 0.7
	sun.light_energy = 1.0  # the game's, this close, washed out fair skin
	_view.add_child(sun)
	_camera = Camera3D.new()
	_camera.fov = 26.0
	_view.add_child(_camera)
	_aim()
	frame.gui_input.connect(func(event: InputEvent):
		if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
			_portrait.turn += event.relative.x * 0.012)
	return frame


## Shows dwarf `who`, one of `count`, in `his` looks.
func open(who: int, count: int, his: Dictionary) -> void:
	index = who
	_count = count
	_title.text = _names.call(who)
	if _portrait == null:
		_portrait = Portrait.new(_items)
		_view.add_child(_portrait)
	if not visible:
		next_move(-_portrait.move)  # standing
	look = his.duplicate(true)
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	visible = true
	if _portrait.move == 0:
		_portrait.gestures.wave()
	_show()


func close() -> void:
	if not visible:
		return
	visible = false
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	closed.emit()


## `step` further in what he does (Portrait.MOVES).
func next_move(step: int) -> void:
	_portrait.play(_portrait.move + step)
	_move.text = Portrait.MOVES[_portrait.move].name


## The camera before the middle of what he does.
func _aim() -> void:
	var at := Vector3(0, _look_at.x, 0)
	_camera.look_at_from_position(at + Vector3(0, 0.33, 3.0) * _look_at.y, at)


func _go(step: int) -> void:
	asked.emit(posmod(index + step, _count))


func _change(new_look: Dictionary) -> void:
	look = new_look
	_show()
	changed.emit(index, look)


func _show() -> void:
	_portrait.dress(look)
	for row in _rows.get_children():
		_rows.remove_child(row)
		row.queue_free()
	var cat := DwarfLooks.catalogue()
	_rows.add_child(UiKit.header("Face"))
	for s in cat.shared:
		_shared_row(s)
	for z in DwarfLooks.base().colours:
		if z.shared == "" and z.palette == "eyes":
			_colours("Eyes", z.palette, look.base_colours, z.id)
	for slot in DwarfLooks.FACE:
		_piece_row(slot)
	_rows.add_child(UiKit.header("Clothes"))
	for slot in DwarfLooks.CLOTHES:
		_piece_row(slot)
	for z in DwarfLooks.base().colours:
		if z.shared == "" and z.palette != "eyes" and not look.parts.has("outfit"):
			_colours(z.label, z.palette, look.base_colours, z.id)
	_rows.add_child(UiKit.header("Build"))
	var wide := HSlider.new()
	wide.min_value = DwarfLooks.WIDE[0]
	wide.max_value = DwarfLooks.WIDE[1]
	wide.step = 0.01
	wide.value = look.get("wide", 1.0)
	wide.focus_mode = Control.FOCUS_NONE
	wide.tooltip_text = "Slim or stout"
	wide.value_changed.connect(func(v: float):
		look.wide = v
		_portrait.dress(look)
		changed.emit(index, look))
	_rows.add_child(wide)


func _shared_row(s: Dictionary) -> void:
	_colours("Skin" if s.id == "skin" else s.label + " colour", s.palette, look.shared, s.id, "As his hair" if s.follows != "" else "")


## `slot`'s piece between two arrows, then its colours.
func _piece_row(slot: String) -> void:
	var pieces := DwarfLooks.offered(slot)
	var ids: Array = [""] + pieces.map(func(p): return p.id)
	var worn: String = look.parts[slot].id if look.parts.has(slot) else ""
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = LABELS[slot]
	label.custom_minimum_size.x = 96
	row.add_child(label)
	var pick := func(step: int):
		DwarfLooks.wear(look, slot, ids[posmod(ids.find(worn) + step, ids.size())])
		_change(look)
	row.add_child(UiKit.button("◀", pick.bind(-1)))
	var name := Label.new()
	name.text = "Underwear" if worn == "" and slot == "outfit" else "None" if worn == "" \
		else DwarfLooks.catalogue().part(slot, worn).name
	name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	name.clip_text = true
	row.add_child(name)
	row.add_child(UiKit.button("▶", pick.bind(1)))
	_rows.add_child(row)
	if worn == "":
		return
	for z in DwarfLooks.catalogue().part(slot, worn).colours:
		if z.shared == "":
			_colours("  " + z.label, z.palette, look.parts[slot].colours, z.id)


## A line of colours: `chosen[id]`, the one picked, or none for the piece's own (`none` says so;
## empty: "Its own colour").
func _colours(text: String, palette: String, chosen: Dictionary, id: String, none := "") -> void:
	var row := HBoxContainer.new()
	var label := UiKit.muted(text)
	label.custom_minimum_size.x = 96
	label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(label)
	var now: Variant = Color.html(chosen[id]) if chosen.get(id) != null else null
	var line := UiKit.swatches(DwarfLooks.catalogue().palette(palette), now, none if none != "" else "Its own colour",
		func(c: Variant):
			if c == null:
				chosen.erase(id)
			else:
				chosen[id] = "#" + (c as Color).to_html(false)
			_change(look))
	line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(line)
	_rows.add_child(row)


## At the window's left edge, from `top` down to `bottom` (pixels).
func place(top: float, bottom: float) -> void:
	# In a low window the portrait gives way to the rows.
	_frame.custom_minimum_size.y = clampf((bottom - top) * 0.36, 150.0, PORTRAIT.y)
	size = Vector2(WIDTH, maxf(bottom - top, 320.0))
	position = Vector2(12.0, top)


## The portrait moves with the player's time: paused, he still breathes.
func _process(_delta: float) -> void:
	var now := GameSpeed.usec()
	var real := minf((now - _last_usec) / 1e6, 0.1)
	_last_usec = now
	if visible and _portrait != null:
		_portrait.advance(real)
		_look_at = _look_at.lerp(_portrait.view(), 1.0 - exp(-8.0 * real))
		_aim()
