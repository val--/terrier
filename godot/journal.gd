extends PanelContainer
## The journal: the colony's events, newest last (discoveries, orders given or cancelled, orders
## dropped, a full stockpile, needs, chats; main.gd `_tell` and `_process`). Discoveries get a line
## each; a pair of dwarves' chats get one at most every CHAT_LINE_GAP_TICKS. Two looks (main.gd
## `_layout_hud`): in the map-first split, a panel of its own under the 3D view (`dock`) with every
## line kept (up to HISTORY), scrolling, the wheel over it scrolling it; elsewhere a box of the last
## LINES lines, the pointer passing through it (`undock`).

const LINES := 6
## Lines kept for the docked panel; older ones are dropped.
const HISTORY := 200
## Ticks (one minute of game time) before a pair of dwarves' next chat gets a line again.
const CHAT_LINE_GAP_TICKS := 600

var label: Label
var _title: Label
var _scroll: ScrollContainer
var _style: StyleBoxFlat
var _lines: Array[String] = []
var _docked := true  # _init undocks it
## The docked panel shows the newest line, unless the player scrolled up to read older ones.
var _follow := true
## By pair of dwarves ("a-b", lower index first), the tick of the last chat told.
var _chat_told := {}


## `panel_color`: the HUD's panel colour (a little see-through for the box, opaque docked).
func _init(panel_color: Color) -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_style = StyleBoxFlat.new()
	_style.bg_color = panel_color
	_style.set_content_margin_all(8.0)
	add_theme_stylebox_override("panel", _style)
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(column)
	_title = Label.new()
	_title.text = "Journal"
	_title.add_theme_font_size_override("font_size", 13)
	_title.add_theme_color_override("font_color", Color("e8e4da", 0.6))
	column.add_child(_title)
	_scroll = ScrollContainer.new()
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	column.add_child(_scroll)
	label = Label.new()
	label.add_theme_font_size_override("font_size", 14)
	label.add_theme_color_override("font_color", Color("e8e4da"))
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_scroll.add_child(label)
	var bar := _scroll.get_v_scroll_bar()
	bar.changed.connect(func(): if _follow: _scroll.scroll_vertical = int(bar.max_value))
	bar.value_changed.connect(func(v: float): _follow = v >= bar.max_value - bar.page - 1.0)
	undock()


## The split's panel: every line, scrolling, the wheel over it scrolling it (it takes the mouse:
## nothing under it is hovered, zoomed or ordered).
func dock() -> void:
	if _docked:
		return
	_docked = true
	mouse_filter = Control.MOUSE_FILTER_STOP
	_style.bg_color.a = 1.0
	_style.set_corner_radius_all(0)
	_title.visible = true
	_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO
	_scroll.mouse_filter = Control.MOUSE_FILTER_STOP
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_follow = true
	_show()


## The box of the last LINES lines, sized to them, the pointer passing through.
func undock() -> void:
	if not _docked:
		return
	_docked = false
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_style.bg_color.a = 0.85
	_style.set_corner_radius_all(6)
	_title.visible = false
	_scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.autowrap_mode = TextServer.AUTOWRAP_OFF
	_show()


## Adds a line, dropping the oldest past HISTORY.
func tell(line: String) -> void:
	_lines.append(line)
	if _lines.size() > HISTORY:
		_lines.pop_front()
	_show()


## The newest line ("" before any).
func last() -> String:
	return _lines[-1] if not _lines.is_empty() else ""


## The lines kept, oldest first.
func lines() -> Array[String]:
	return _lines.duplicate()


## The docked panel's scroll offset and its largest, in pixels (for the shots).
func scrolled() -> Vector2:
	return Vector2(_scroll.scroll_vertical, _scroll.get_v_scroll_bar().max_value - _scroll.get_v_scroll_bar().page)


func _show() -> void:
	label.text = "\n".join(_lines if _docked else _lines.slice(-LINES))
	visible = _docked or not _lines.is_empty()


## A chat_started event: told unless the same pair's last chat was told less than
## CHAT_LINE_GAP_TICKS ago.
func tell_chat(e: Dictionary, tick: int) -> void:
	var pair := "%d-%d" % [mini(e.a, e.b), maxi(e.a, e.b)]
	if tick - _chat_told.get(pair, -CHAT_LINE_GAP_TICKS) >= CHAT_LINE_GAP_TICKS:
		_chat_told[pair] = tick
		tell("%s and %s are chatting" % [e.a_name, e.b_name])
