extends PanelContainer
## The journal: the colony's events, newest last (discoveries, orders given or cancelled, orders
## dropped, a full stockpile, needs, chats; main.gd `_tell` and `_process`). Discoveries get a line
## each; a pair of dwarves' chats get one at most every CHAT_LINE_GAP_TICKS, in the place of the chat just
## before it: a crowd's chatter does not push the news out. A box of the last LINES
## lines, the pointer passing through it. A line told again right after itself
## is not added: the line counts it instead ("Dig ordered ×7", `tell`). No game time on the lines:
## the game has no clock the player sees yet (a day is a need's measure, not shown).

const LINES := 6
## Lines kept (`lines`, for the shots); older ones are dropped.
const HISTORY := 200
## Ticks (one minute of game time) before a pair of dwarves' next chat gets a line again.
const CHAT_LINE_GAP_TICKS := 600

var label: Label
## The lines shown, oldest first, and of the newest the text told and how many times running.
var _lines: Array[String] = []
var _last_told := ""
var _repeats := 0
## Whether the newest line is a chat.
var _chat_last := false
## Lines told in all, repeats included (`told`).
var _told := 0
## By pair of dwarves ("a-b", lower index first), the tick of the last chat told.
var _chat_told := {}


## `panel_color`: the HUD's panel colour, a little see-through here.
func _init(panel_color: Color) -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var style := StyleBoxFlat.new()
	style.bg_color = Color(panel_color, 0.85)
	style.set_corner_radius_all(6)
	style.set_content_margin_all(8.0)
	add_theme_stylebox_override("panel", style)
	label = Label.new()
	label.add_theme_font_size_override("font_size", 14)
	label.add_theme_color_override("font_color", Color("e8e4da"))
	add_child(label)
	_show()


## Adds a line, dropping the oldest past HISTORY; the same as the newest, counts it on that line
## instead ("<line> ×2", "×3"...). Only lines told one after the other merge.
func tell(line: String) -> void:
	_told += 1
	_chat_last = false
	if not _lines.is_empty() and line == _last_told:
		_repeats += 1
		_lines[-1] = "%s ×%d" % [line, _repeats]
	else:
		_last_told = line
		_repeats = 1
		_lines.append(line)
		if _lines.size() > HISTORY:
			_lines.pop_front()
	_show()


## The newest line as shown, its count included ("" before any).
func last() -> String:
	return _lines[-1] if not _lines.is_empty() else ""


## The lines kept as shown, oldest first.
func lines() -> Array[String]:
	return _lines.duplicate()


## How many lines were told in all, repeats included (a line told again adds none to `lines`).
func told() -> int:
	return _told


func _show() -> void:
	label.text = "\n".join(_lines.slice(-LINES))
	visible = not _lines.is_empty()


## A chat_started event: told unless the same pair's last chat was told less than
## CHAT_LINE_GAP_TICKS ago.
func tell_chat(e: Dictionary, tick: int) -> void:
	var pair := "%d-%d" % [mini(e.a, e.b), maxi(e.a, e.b)]
	if tick - _chat_told.get(pair, -CHAT_LINE_GAP_TICKS) >= CHAT_LINE_GAP_TICKS:
		_chat_told[pair] = tick
		if _chat_last:
			_lines.pop_back()
			_last_told = ""
		tell("%s and %s are chatting" % [e.a_name, e.b_name])
		_chat_last = true
