extends Control
## A tag over each room ordered and not finished (TerrierSim.rooms_ordered), in both views and whatever the level shown: how it gets on, with a
## dot, green when it does, amber while it waits, red when it needs the player, and how much of it is done. In 3D its box is drawn
## too, thin; off the level shown, only its place on the ground, fainter, and its tag says how far its floor is. A click on a tag opens its room in the room tool.

signal opened(room: Dictionary)

const TONES := {"good": Color("7bd46b"), "wait": Color("ffc857"), "bad": Color("ff6b5e")}
const FONT_SIZE := 13
const PAD := Vector2(9.0, 5.0)
const BAR := 4.0
const DOT := 4.5
## How far over the room's middle, in pixels, and how often they are asked for, in the player's seconds.
const OVER := 14.0
const EVERY := 0.4
const PALE := Color("f4f1ea")
const DIM := Color(0.75, 0.78, 0.83)

var rooms: Array = []
## The one laid out in the room tool: its section says it all.
var editing := -1
## The view shows every level (planning.gd): each room has its tag over it.
var all_levels := false
## Where a cell's corner is on the screen: main.gd gives it, for the view shown.
var on_screen: Callable
var _sim: TerrierSim
var _left := 0.0
var _level := -1
var _tags := {}
var _panel: StyleBoxFlat


func _init(sim: TerrierSim, panel_color: Color) -> void:
	_sim = sim
	mouse_filter = MOUSE_FILTER_IGNORE
	set_anchors_preset(PRESET_FULL_RECT)
	_panel = StyleBoxFlat.new()
	_panel.bg_color = panel_color
	_panel.set_corner_radius_all(6)
	_panel.set_border_width_all(2)


## Asks how the rooms get on, at once.
func refresh() -> void:
	_left = EVERY
	_level = _sim.view_level()
	rooms = _sim.rooms_ordered()
	for room: Dictionary in rooms:
		room.away = room.low.y - _level if not all_levels and (room.high.y < _level or room.low.y > _level) else 0


## Where the place of a room off the level shown is marked: on that level's floor, or the ground if it is lower.
func mark_height(room: Dictionary) -> int:
	var middle := (Vector3(room.low) + Vector3(room.high) + Vector3.ONE) / 2.0
	var ground := _sim.surface_level(middle.x, middle.z)
	return mini(_level, ground) if room.away < 0 and ground >= 0 else _level


## Each frame: `real` seconds since the last, `free` while the mouse draws nothing (a drag goes on under them). `avoid`: the panels
## no tag goes over. True when the rooms were asked for again.
func follow(real: float, free: bool, avoid: Array) -> bool:
	_left -= real
	var asked := _left <= 0.0 or _level != _sim.view_level()
	if asked:
		refresh()
	var seen := {}
	var taken: Array[Rect2] = []
	for room: Dictionary in rooms:
		if room.id == editing:
			continue
		var tag := _tag(room)
		seen[room.id] = true
		var middle := (Vector3(room.low) + Vector3(room.high) + Vector3.ONE) / 2.0
		var at: Vector2 = on_screen.call(Vector3(middle.x, room.high.y + 1.0 if room.away == 0 else float(mark_height(room)), middle.z))
		var place := Rect2(at - Vector2(tag.size.x / 2.0, tag.size.y + OVER), tag.size)
		tag.visible = at.is_finite() and Rect2(Vector2.ZERO, size).encloses(place) \
			and not avoid.any(func(r: Rect2) -> bool: return r.intersects(place))
		# Two rooms one over the other: the second tag goes up.
		while tag.visible and taken.any(func(r: Rect2) -> bool: return r.intersects(place)):
			place.position.y -= tag.size.y + 3.0
		if tag.visible:  # one behind the camera has no place: every other would meet it, for ever
			taken.append(place)
			tag.position = place.position.round()
		tag.mouse_filter = MOUSE_FILTER_STOP if free else MOUSE_FILTER_IGNORE
	for id: int in _tags.keys():
		if not seen.has(id):
			_tags[id].queue_free()
			_tags.erase(id)
	return asked


## The tag of a room on the screen, for the shots; null when it has none.
func tag_of(id: int) -> Control:
	return _tags.get(id)


static func line_of(room: Dictionary) -> String:
	var text: String = room.text if room.tone != "bad" else room.text + ". Click to see to it"
	var away: int = room.get("away", 0)
	return text if away == 0 else "%s · %d level%s %s" % [text, absi(away), "" if absi(away) == 1 else "s", "below" if away < 0 else "above"]


static func done_of(room: Dictionary) -> String:
	return "%d / %d" % [room.total - room.left, room.total]


func _tag(room: Dictionary) -> Control:
	var tag: Control = _tags.get(room.id)
	if tag == null:
		tag = Control.new()
		tag.mouse_default_cursor_shape = CURSOR_POINTING_HAND
		tag.draw.connect(_draw_tag.bind(tag))
		tag.mouse_entered.connect(tag.queue_redraw)
		tag.mouse_exited.connect(tag.queue_redraw)
		tag.gui_input.connect(func(event: InputEvent) -> void:
			if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
				tag.accept_event()
				opened.emit(tag.get_meta("room")))
		add_child(tag)
		_tags[room.id] = tag
	if tag.get_meta("room", {}) != room:
		tag.set_meta("room", room)
		var font := get_theme_font("font", "Label")
		var wide := font.get_string_size(line_of(room) + "   " + done_of(room), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
		tag.size = Vector2(ceilf(wide + 2.0 * PAD.x + 3.0 * DOT), FONT_SIZE + 3.0 * PAD.y + BAR + 4.0)
		tag.queue_redraw()
	return tag


func _draw_tag(tag: Control) -> void:
	var room: Dictionary = tag.get_meta("room")
	var tone: Color = TONES[room.tone]
	var font := get_theme_font("font", "Label")
	var on := tag.is_visible_in_tree() and Rect2(Vector2.ZERO, tag.size).has_point(tag.get_local_mouse_position())
	_panel.border_color = Color.WHITE if on else tone
	tag.draw_style_box(_panel, Rect2(Vector2.ZERO, tag.size))
	var line := PAD.y + FONT_SIZE + 1.0
	tag.draw_circle(Vector2(PAD.x + DOT, line - FONT_SIZE * 0.35), DOT, tone)
	tag.draw_string(font, Vector2(PAD.x + 3.0 * DOT, line), line_of(room), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, PALE)
	tag.draw_string(font, Vector2(PAD.x, line), done_of(room), HORIZONTAL_ALIGNMENT_RIGHT, tag.size.x - 2.0 * PAD.x, FONT_SIZE, DIM)
	var bar := Rect2(PAD.x, tag.size.y - PAD.y - BAR, tag.size.x - 2.0 * PAD.x, BAR)
	tag.draw_rect(bar, Color(PALE, 0.18))
	bar.size.x *= float(room.total - room.left) / maxf(room.total, 1.0)
	tag.draw_rect(bar, tone)
