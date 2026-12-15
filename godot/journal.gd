extends PanelContainer
## The journal, bottom right of the HUD: the last LINES lines told, oldest first. Discoveries get
## a line each; a pair of dwarves' chats get one at most every CHAT_LINE_GAP_TICKS.

const LINES := 6
## Ticks (one minute of game time) before a pair of dwarves' next chat gets a line again.
const CHAT_LINE_GAP_TICKS := 600

var label: Label
var _lines: Array[String] = []
## By pair of dwarves ("a-b", lower index first), the tick of the last chat told.
var _chat_told := {}


## `panel_color`: the HUD's panel colour, a little see-through here.
func _init(panel_color: Color) -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var panel := StyleBoxFlat.new()
	panel.bg_color = panel_color
	panel.bg_color.a = 0.85
	panel.set_corner_radius_all(6)
	panel.set_content_margin_all(8.0)
	add_theme_stylebox_override("panel", panel)
	label = Label.new()
	label.add_theme_font_size_override("font_size", 14)
	label.add_theme_color_override("font_color", Color("e8e4da"))
	add_child(label)
	visible = false


## Adds a line, dropping the oldest past LINES.
func tell(line: String) -> void:
	_lines.append(line)
	if _lines.size() > LINES:
		_lines.pop_front()
	label.text = "\n".join(_lines)
	visible = true


## A chat_started event: told unless the same pair's last chat was told less than
## CHAT_LINE_GAP_TICKS ago.
func tell_chat(e: Dictionary, tick: int) -> void:
	var pair := "%d-%d" % [mini(e.a, e.b), maxi(e.a, e.b)]
	if tick - _chat_told.get(pair, -CHAT_LINE_GAP_TICKS) >= CHAT_LINE_GAP_TICKS:
		_chat_told[pair] = tick
		tell("%s and %s are chatting" % [e.a_name, e.b_name])
