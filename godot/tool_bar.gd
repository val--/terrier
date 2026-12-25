extends PanelContainer
## The tool bar, bottom left of the map's part of the screen (main.gd `_layout_hud` places it):
## one cell per tool in the sim's order (TerrierSim.tool_info, from `Tool::ALL` in
## crates/gd/src/tool.rs, the one table: a tool's key is its position + 1), its icon
## (ui/icons/<id>.svg) with the key digit clear of it, a separator between two groups, the selected
## tool's name at the end. A hovered cell names its tool and how it is used in `tip`, above it.
## Greyed (the 3D view of the whole world, where no level is shown to order on): dim, the selected cell outlined and tinted gold, its
## name gold too, and `line` above the bar says why and how to go back; over a cell, `line` names
## that tool instead (no tip covers it). A click on a cell emits `picked`, greyed or not. The
## backing is opaque: the map's glyphs do not show through.

signal picked(index: int)

const PALE := Color("f4f1ea")
const INK := Color("1d232c")
const GOLD := Color(1, 0.86, 0.3)
## A cell: the key digit in its left column (DIGIT_W), the icon (ICON px, as imported: the SVGs are
## drawn at that size, so it is never scaled) right of it, 1 px from the cell's edge, so the digit
## never touches the drawing.
const CELL := Vector2(44, 36)
const ICON := 28
const DIGIT_W := 14
const DIGIT_SIZE := 16
const LABEL_SIZE := 13
const LINE_SIZE := 14
## Between two groups: a gap of SEP_GAP each side of a SEP_W px rule.
const SEP_GAP := 6
const SEP_W := 2

## The sim's tools (TerrierSim.tool_info), the selected one's index, whether greyed (whole world), the
## hovered cell's index (-1: none).
var tools: Array = []
var selected := 0
var greyed := false
var hovered := -1
## The hovered tool's name and use, above it (not while greyed).
var tip: PanelContainer
## While greyed, above the bar: why orders cannot be given here and how to cut at the level.
var line: Label
var _cells: Array[Panel] = []
var _icons: Array[TextureRect] = []
var _digits: Array[Label] = []
var _name: Label
var _tip_label: Label
var _bold: FontVariation


## How a tool is used, from what its drag does (TerrierSim.tool_info `drag`, `ramp`): for its tip
## and main.gd's help.
static func how(tool: Dictionary) -> String:
	match tool.drag:
		"orders": return "click, or drag for an area"
		"stockpile": return "drag an area (from a stockpile: take it out)"
		"cancel": return "click or drag over orders"
		"ladder": return "click, PgDn / PgUp, click"
	return "click (R turns the ramp)" if not tool.ramp.is_empty() else "click"


## The keys of every tool, as the help says them: "1-8".
static func key_range(count: int) -> String:
	return "1-%d" % count


## `tool_info`: TerrierSim.tool_info; `panel`: the HUD's panel colour (the bar's backing).
func _init(tool_info: Array, panel: Color) -> void:
	tools = tool_info
	_bold = FontVariation.new()
	_bold.base_font = ThemeDB.fallback_font
	_bold.variation_embolden = 0.6
	var back := StyleBoxFlat.new()
	back.bg_color = panel
	back.set_corner_radius_all(6)
	back.set_content_margin_all(4.0)
	add_theme_stylebox_override("panel", back)
	mouse_exited.connect(_set_hovered.bind(-1))
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 2)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(row)
	for i in tools.size():
		if i > 0 and tools[i].group != tools[i - 1].group:
			var sep := ColorRect.new()
			sep.color = Color(PALE, 0.55)
			sep.custom_minimum_size = Vector2(SEP_W, 30)
			sep.size_flags_vertical = Control.SIZE_SHRINK_CENTER
			sep.mouse_filter = Control.MOUSE_FILTER_IGNORE
			var gap := MarginContainer.new()
			gap.add_theme_constant_override("margin_left", SEP_GAP)
			gap.add_theme_constant_override("margin_right", SEP_GAP)
			gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
			gap.add_child(sep)
			row.add_child(gap)
		row.add_child(_build_cell(i))
	_name = Label.new()
	_name.add_theme_font_override("font", _bold)
	_name.add_theme_font_size_override("font_size", LABEL_SIZE)
	_name.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	# As wide as the longest name, so the bar keeps its width whichever tool is selected.
	var widest := 0.0
	for t in tools:
		widest = maxf(widest, _bold.get_string_size(t.name, HORIZONTAL_ALIGNMENT_LEFT, -1, LABEL_SIZE).x)
	_name.custom_minimum_size = Vector2(ceilf(widest) + 14.0, 0)
	var name_box := MarginContainer.new()
	name_box.add_theme_constant_override("margin_left", 8)
	name_box.add_theme_constant_override("margin_right", 4)
	name_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	name_box.add_child(_name)
	row.add_child(name_box)
	tip = PanelContainer.new()
	tip.top_level = true
	tip.z_index = 1
	tip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var tip_style := StyleBoxFlat.new()
	tip_style.bg_color = Color(panel, 0.97)
	tip_style.border_color = Color(PALE, 0.3)
	tip_style.set_border_width_all(1)
	tip_style.set_corner_radius_all(4)
	tip_style.content_margin_left = 8
	tip_style.content_margin_right = 8
	tip_style.content_margin_top = 2
	tip_style.content_margin_bottom = 3
	tip.add_theme_stylebox_override("panel", tip_style)
	_tip_label = Label.new()
	_tip_label.add_theme_font_size_override("font_size", LABEL_SIZE)
	_tip_label.add_theme_color_override("font_color", PALE)
	tip.add_child(_tip_label)
	tip.visible = false
	add_child(tip)
	line = Label.new()
	line.top_level = true
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.add_theme_font_size_override("font_size", LINE_SIZE)
	line.add_theme_color_override("font_color", PALE)
	var line_style := StyleBoxFlat.new()
	line_style.bg_color = panel
	line_style.set_corner_radius_all(6)
	line_style.content_margin_left = 8
	line_style.content_margin_right = 8
	line_style.content_margin_top = 3
	line_style.content_margin_bottom = 4
	line.add_theme_stylebox_override("normal", line_style)
	line.visible = false
	add_child(line)
	refresh()


## A cell: its key digit top left, its icon right of it; hovered, it says so (`_set_hovered`); a
## left press picks its tool.
func _build_cell(i: int) -> Panel:
	var cell := Panel.new()
	cell.custom_minimum_size = CELL
	cell.mouse_entered.connect(_set_hovered.bind(i))
	cell.mouse_exited.connect(_set_hovered.bind(-1))
	cell.gui_input.connect(_on_cell_input.bind(i))
	var digit := Label.new()
	digit.text = str(i + 1)
	digit.add_theme_font_override("font", _bold)
	digit.add_theme_font_size_override("font_size", DIGIT_SIZE)
	digit.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	digit.position = Vector2(0, -1)
	digit.size = Vector2(DIGIT_W, 20)
	digit.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cell.add_child(digit)
	var icon := TextureRect.new()
	icon.texture = load("res://ui/icons/%s.svg" % tools[i].id)
	if icon.texture == null or icon.texture.get_size() != Vector2(ICON, ICON):
		push_error("tool bar: ui/icons/%s.svg is missing or not %d px" % [tools[i].id, ICON])
	icon.stretch_mode = TextureRect.STRETCH_KEEP
	icon.texture_filter = CanvasItem.TEXTURE_FILTER_NEAREST  # drawn 1:1, whole pixels
	icon.position = Vector2(CELL.x - ICON - 1, (CELL.y - ICON) / 2.0)
	icon.size = Vector2(ICON, ICON)
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cell.add_child(icon)
	_cells.append(cell)
	_icons.append(icon)
	_digits.append(digit)
	return cell


func _on_cell_input(event: InputEvent, i: int) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and event.pressed:
		accept_event()
		picked.emit(i)


func _set_hovered(i: int) -> void:
	# Leaving a cell for the bar's backing (a separator, the name) leaves no cell hovered.
	if i < 0 and _cells.any(func(c: Panel): return c.get_global_rect().has_point(get_global_mouse_position())):
		return
	hovered = i
	refresh()


## The cell's look for its state, the name, the tip and the line, after any change.
func refresh() -> void:
	for i in _cells.size():
		var on := i == selected
		var over := i == hovered
		var style := StyleBoxFlat.new()
		style.set_corner_radius_all(4)
		style.bg_color = Color(0, 0, 0, 0)
		var ink := PALE
		var digit := PALE
		if greyed:
			ink = Color(PALE, 0.8 if over else 0.34)
			digit = Color(PALE, 0.8 if over else 0.55)
			if on:
				style.bg_color = Color(GOLD, 0.2)
				style.border_color = Color(GOLD, 0.9)
				style.set_border_width_all(2)
				ink = Color(GOLD, 1.0 if over else 0.9)
				digit = ink
			elif over:
				style.border_color = Color(PALE, 0.4)
				style.set_border_width_all(1)
		elif on:
			style.bg_color = Color(GOLD, 0.92)
			ink = INK
			digit = INK
		elif over:
			style.bg_color = Color(PALE, 0.16)
			style.border_color = Color(PALE, 0.55)
			style.set_border_width_all(1)
		_cells[i].add_theme_stylebox_override("panel", style)
		_icons[i].modulate = ink
		_digits[i].add_theme_color_override("font_color", digit)
	_name.text = tools[selected].name
	_name.add_theme_color_override("font_color", Color(GOLD, 0.8) if greyed else GOLD)
	tip.visible = hovered >= 0 and not greyed
	if tip.visible:
		_tip_label.text = "%d  %s: %s" % [hovered + 1, tools[hovered].name, how(tools[hovered])]
		tip.reset_size()
	line.visible = greyed
	if greyed:
		line.text = ("%d %s: click to cut at the level with this tool" % [hovered + 1, tools[hovered].name]
			if hovered >= 0 else "Whole world, to look only: press a tool key (%s) or click a tool to cut at the level"
				% key_range(tools.size()))
		line.reset_size()
	place_popups()


## Puts the tip above the hovered cell (inside the bar's span, so it stays on the map's part) and
## the line above the bar, both left of `right` when given (the map's right edge).
func place_popups(right := INF) -> void:
	var bar := get_global_rect()
	if tip.visible:
		var cell := _cells[hovered].get_global_rect()
		var x := clampf(cell.get_center().x - tip.size.x / 2.0, bar.position.x, minf(bar.end.x, right) - tip.size.x)
		tip.global_position = Vector2(roundf(maxf(x, bar.position.x)), bar.position.y - 6.0 - tip.size.y)
	if line.visible:
		line.global_position = Vector2(bar.position.x, bar.position.y - 6.0 - line.size.y)


## The bar and the room above it its tip or its line take (shown or not), in global coordinates:
## what the HUD keeps clear (main.gd `_layout_hud`).
func reserved_rect() -> Rect2:
	var bar := get_global_rect()
	var room := maxf(tip.get_combined_minimum_size().y, line.get_combined_minimum_size().y) + 6.0
	return Rect2(bar.position - Vector2(0.0, room), bar.size + Vector2(0.0, room))


## The cell's look says the tool is selected (gold backing, or a gold outline while greyed): for
## the shots, read from the style drawn.
func is_lit(i: int) -> bool:
	var style: StyleBoxFlat = _cells[i].get_theme_stylebox("panel")
	var gold := func(c: Color) -> bool: return c.r > 0.9 and c.g > 0.8 and c.b < 0.4 and c.a > 0.5
	return gold.call(style.border_color) and style.border_width_left >= 2 if greyed else gold.call(style.bg_color)


## The name shown at the bar's end: the selected tool's.
func shown_name() -> String:
	return _name.text


## A tool's cell (the shots hover and click it).
func cell(i: int) -> Control:
	return _cells[i]


## The cells shown: one per tool.
func cell_count() -> int:
	return _cells.size()
