extends Control
## A tag over each room ordered and not finished (TerrierSim.rooms_ordered), in both views and whatever the level shown: how it gets on, with a
## dot, green when it does, amber while it waits, red when it needs the player, and how much of it is done. In 3D its box is drawn
## too, thin; off the level shown, only its place on the ground, fainter, and its tag says how far its floor is. The tag stands beside its room,
## clear of the work in it, with a button that says what a click on it does: its room opens in the room tool.

signal opened(room: Dictionary)
signal pointed_at

const TONES := {"good": Color("7bd46b"), "wait": Color("ffc857"), "bad": Color("ff6b5e")}
const FONT_SIZE := 13
const PAD := Vector2(9.0, 5.0)
const BAR := 4.0
const DOT := 4.5
## How far from the room's side, in pixels, the height of its button, and how often they are asked for, in the player's seconds.
const OFF := 26.0
const BUTTON := 24.0
const EVERY := 0.4
const PALE := Color("f4f1ea")
const DIM := Color(0.75, 0.78, 0.83)

var rooms: Array = []
## The one laid out in the room tool: its section says it all.
var editing := -1
## The one whose tag is under the pointer, -1 for none: its place is shown on the ground when it is on another level.
var pointed := -1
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
		var place := _beside(room, tag, avoid)
		tag.visible = place.has_area()
		# Two rooms one over the other: the second tag goes up.
		while tag.visible and taken.any(func(r: Rect2) -> bool: return r.intersects(place)):
			place.position.y -= tag.size.y + 3.0
		if tag.visible:  # one behind the camera has no place: every other would meet it, for ever
			taken.append(place)
			tag.position = place.position.round()
		tag.mouse_filter = MOUSE_FILTER_STOP if free else MOUSE_FILTER_IGNORE
	for id: int in _tags.keys():
		if not seen.has(id):
			if pointed == id:
				pointed = -1
			_tags[id].queue_free()
			_tags.erase(id)
	return asked


## Where the tag of `room` goes: to the right of it, or to its left, over it, under it, the first clear of the panels `avoid`; of a room larger
## than the view, inside it. Without area when the room is out of the view. The corner it is tied to is the tag's "tie".
func _beside(room: Dictionary, tag: Control, avoid: Array) -> Rect2:
	var y: float = float(mark_height(room)) if room.away != 0 else room.high.y + 1.0 if all_levels else minf(room.high.y, _level) + 1.0
	var ends: Array[Vector2] = []
	for k in 4:
		var at: Vector2 = on_screen.call(Vector3(room.low.x if k & 1 else room.high.x + 1, y, room.low.z if k & 2 else room.high.z + 1))
		if not at.is_finite():
			return Rect2()
		ends.append(at)
	var frame := Rect2(ends[0], Vector2.ZERO)
	for at in ends:
		frame = frame.expand(at)
	var view := Rect2(Vector2.ZERO, size).grow(-8.0)
	if not view.intersects(frame.grow(1.0)):
		return Rect2()
	var far := func(way: Vector2) -> Vector2:
		var best := ends[0]
		for at in ends:
			if at.dot(way) > best.dot(way) + 0.5:
				best = at
		return best
	var half := tag.size / 2.0
	var places: Array[Rect2] = []
	for way: Vector2 in [Vector2.RIGHT, Vector2.LEFT, Vector2.UP, Vector2.DOWN]:
		var tie: Vector2 = far.call(way)
		var place := Rect2(tie + way * (OFF + (half * way).length()) - half, tag.size)
		if view.encloses(place) and not avoid.any(func(r: Rect2) -> bool: return r.intersects(place)):
			_tie(tag, tie - place.position if room.away == 0 or room.id == pointed else Vector2.INF)
			return place
		places.append(place)
	for place in places:
		place.position = place.position.clamp(view.position, view.end - tag.size)
		if not avoid.any(func(r: Rect2) -> bool: return r.intersects(place)):
			_tie(tag, Vector2.INF)
			return place
	return Rect2()


func _tie(tag: Control, to: Vector2) -> void:
	to = to.round()
	if tag.get_meta("tie", Vector2.INF) != to:
		tag.set_meta("tie", to)
		tag.queue_redraw()


## What its button says.
static func act_of(room: Dictionary) -> String:
	return "%s %s" % ["See to these" if room.tone == "bad" else "Change these", "stairs"] if not room.get("stairs", {}).is_empty() \
		else "See to this room" if room.tone == "bad" else "Change this room"


## The tag of a room on the screen, for the shots; null when it has none.
func tag_of(id: int) -> Control:
	return _tags.get(id)


func _point_at(id: int, tag: Control) -> void:
	pointed = id
	tag.queue_redraw()
	pointed_at.emit()


static func line_of(room: Dictionary) -> String:
	var text: String = room.text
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
		tag.mouse_entered.connect(_point_at.bind(room.id, tag))
		tag.mouse_exited.connect(_point_at.bind(-1, tag))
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
		tag.size = Vector2(ceilf(wide + 2.0 * PAD.x + 3.0 * DOT), FONT_SIZE + 4.0 * PAD.y + BAR + 4.0 + BUTTON)
		tag.queue_redraw()
	return tag


func _draw_tag(tag: Control) -> void:
	var room: Dictionary = tag.get_meta("room")
	var tone: Color = TONES[room.tone]
	var font := get_theme_font("font", "Label")
	var on := tag.is_visible_in_tree() and Rect2(Vector2.ZERO, tag.size).has_point(tag.get_local_mouse_position())
	var tie: Vector2 = tag.get_meta("tie", Vector2.INF)
	if tie.is_finite():
		var from := tie.clamp(Vector2.ZERO, tag.size)
		for line: Array in [[Color(0.0, 0.0, 0.0, 0.6), 4.0], [tone, 2.0]]:
			tag.draw_line(from, tie, line[0], line[1], true)
		tag.draw_circle(tie, 3.5, tone)
	_panel.border_color = tone
	tag.draw_style_box(_panel, Rect2(Vector2.ZERO, tag.size))
	var line := PAD.y + FONT_SIZE + 1.0
	tag.draw_circle(Vector2(PAD.x + DOT, line - FONT_SIZE * 0.35), DOT, tone)
	tag.draw_string(font, Vector2(PAD.x + 3.0 * DOT, line), line_of(room), HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, PALE)
	tag.draw_string(font, Vector2(PAD.x, line), done_of(room), HORIZONTAL_ALIGNMENT_RIGHT, tag.size.x - 2.0 * PAD.x, FONT_SIZE, DIM)
	var button := Rect2(PAD.x, tag.size.y - PAD.y - BUTTON, tag.size.x - 2.0 * PAD.x, BUTTON)
	tag.draw_style_box(_button_box(on), button)
	var said := act_of(room)
	var ink := Color("1b1f27") if on else PALE
	var wide := font.get_string_size(said, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x
	var from_x := button.get_center().x - (wide + 20.0) / 2.0
	_draw_pencil(tag, Vector2(from_x + 6.0, button.get_center().y), ink)
	tag.draw_string(font, Vector2(from_x + 20.0, button.get_center().y + FONT_SIZE * 0.36), said, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, ink)
	var bar := Rect2(PAD.x, button.position.y - PAD.y - BAR, tag.size.x - 2.0 * PAD.x, BAR)
	tag.draw_rect(bar, Color(PALE, 0.18))
	bar.size.x *= float(room.total - room.left) / maxf(room.total, 1.0)
	tag.draw_rect(bar, tone)


## All of the tag takes the click; the button shows it.
func _button_box(on: bool) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color("ffc857") if on else Color(PALE, 0.16)
	box.border_color = Color("ffc857") if on else Color(PALE, 0.55)
	box.set_border_width_all(1)
	box.set_corner_radius_all(5)
	return box


func _draw_pencil(tag: Control, at: Vector2, ink: Color) -> void:
	var way := Vector2(1.0, -1.0).normalized()
	tag.draw_line(at - way * 3.0, at + way * 6.5, ink, 4.0, true)
	var aside := way.orthogonal() * 2.0
	tag.draw_colored_polygon(PackedVector2Array([at - way * 7.5, at - way * 3.5 + aside, at - way * 3.5 - aside]), ink)
