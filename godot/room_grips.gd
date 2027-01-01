extends Control
## What the room laid out is shaped by in the planning view (room_layout.gd, `_pull_grip`): a grip on each of its sides, one over its ceiling, its level
## in a pill that moves all of it up and down, one over each way out that goes as high as it is told, with a cross for those added, and two pills
## dragged to a wall for one more. Drawn over the world and under the panels; it takes no event: main.gd asks what is under the pointer.
## Beside where each way out comes out it is written whether it
## gets somewhere. Its parts: "x0", "x1", "z0", "z1" (its sides), "high", "deep", "top:i" and "del:i" (the way out added i, -1 its own), "drop" (the cross of its way in), "add_ladder", "add_stairs".
## Stairs laid out have three: "end", how far they go, "deep", and "turn", a pill.

const HudStyle := preload("res://hud_style.gd")
const AMBER := Color(1.0, 0.68, 0.25)
const PALE := Color(0.95, 0.94, 0.9)
const DARK := Color(0.08, 0.1, 0.13, 0.92)
const RED := Color(1.0, 0.45, 0.38)
## A grip's side, a pill's height, and how much farther than it either is taken, in pixels.
const SIDE := 24.0
const PILL := 26.0
const NEAR := 4.0
## How far out of its side a grip is, in cells, and over what it raises, in pixels.
const OUT := 0.75
const OVER := 30.0
const TEXT := 14
const SIDES := {"x0": Vector3.LEFT, "x1": Vector3.RIGHT, "z0": Vector3.FORWARD, "z1": Vector3.BACK}

const TONES := preload("res://room_tags.gd").TONES

## Where the tool bar starts: nothing of it can be taken under it. main.gd says.
var lowest := INF
## The part under the pointer, or held.
var over := ""
var _sim: TerrierSim
var _rig: Node3D
var _room := {}
## By part: {at: its place on the screen, way: the way it is pulled there, text: a pill's}.
var _grips := {}
var _drawn := []
## Of each way out: {place: on the screen, at: the point it is said of, text, leads}.
var _said: Array[Dictionary] = []
var _card := Rect2()


func _init(sim: TerrierSim, rig: Node3D) -> void:
	_sim = sim
	_rig = rig
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)


## Each frame: the grips of `room` (room_layout.gd _check_room; empty: none), `part` of it pointed at or held; `arrivals`: where its ways out come out (room_view.gd _arrivals); `card`: where its card
## stands (room_card.gd), kept clear of what is written of them,
## and tied to it by a line.
func follow(room: Dictionary, part: String, arrivals: Array = [], card := Rect2()) -> void:
	_room = room
	over = part
	visible = not room.is_empty()
	_grips = {} if room.is_empty() else _laid()
	_say_arrivals(arrivals, card)
	_card = card
	var seen := [_card, _grips, _said, over, room.get("low"), room.get("high")]
	if seen != _drawn:
		_drawn = seen
		queue_redraw()


## Where they all are on the screen.
func places() -> Array[Rect2]:
	var all: Array[Rect2] = []
	for part: String in _grips:
		all.append(_place(part))
	for one in _said:
		all.append(one.place)
	return all


## What is written of the ways out, for the shots.
func told() -> Array:
	return _said.map(func(one): return one.text)


## "Joins the room on level −4", of a way out's `place` (TerrierSim.check_room).
static func arrival_text(place: String) -> String:
	if place.begins_with("in "):
		return "Joins " + place.trim_prefix("in ")
	if place.begins_with("outside, "):
		return "Comes out " + place.trim_prefix("outside, ")
	return place.left(1).to_upper() + place.substr(1)


## To the left of its cell, else to its right, clear of the grips and of each other.
func _say_arrivals(arrivals: Array, card: Rect2) -> void:
	_said = []
	var taken: Array[Rect2] = [card]
	for part: String in _grips:
		taken.append(_place(part))
	var view := Rect2(Vector2.ZERO, get_viewport_rect().size)
	for out: Dictionary in arrivals:
		var at := _at(Vector3(out.at) + Vector3(0.5, 0.1, 0.5))
		if not at.is_finite() or not view.has_point(at):
			continue
		var text := arrival_text(out.place)
		var box := Vector2(_wide(text) + 20.0, PILL)
		var best := Rect2()
		for step in [0, -1, 1, -2, 2, -3, 3]:
			for left in [true, false]:
				var place := Rect2(Vector2(at.x - box.x - OVER if left else at.x + OVER, at.y - PILL / 2.0 + step * (PILL + 4.0)), box)
				if not best.has_area() and view.encloses(place) and not taken.any(func(r: Rect2) -> bool: return r.grow(2.0).intersects(place)):
					best = place
		if best.has_area():
			taken.append(best)
			_said.append({"place": best, "at": at, "text": text, "leads": out.leads})


## The part at `at` on the screen, or "".
func part_at(at: Vector2) -> String:
	for part: String in _grips:
		if _place(part).grow(NEAR).has_point(at):
			return part
	return ""


## The middle of `part` on the screen, for the shots; not finite when it is not there.
func middle_of(part: String) -> Vector2:
	return _place(part).get_center() if _grips.has(part) else Vector2.INF


## How far along the way `part` is pulled a point of the screen is, from `stand` (its `anchor` as it was taken), in cells.
func pulled_to(part: String, mouse: Vector2, stand: Vector3) -> float:
	var way: Vector3 = SIDES.get(part, Vector3.UP)
	var sight: Array[Vector3] = _rig.ray(mouse)
	var along := sight[1].normalized()
	var off := stand - sight[0]
	var across := way.dot(along)
	return (across * along.dot(off) - way.dot(off)) / maxf(1.0 - across * across, 0.02)


func cursor_of(part: String) -> Input.CursorShape:
	if part.begins_with("add"):
		return Input.CURSOR_DRAG
	if _is_cross(part) or part == "turn":
		return Input.CURSOR_POINTING_HAND
	if not SIDES.has(part) or not _grips.has(part):
		return Input.CURSOR_VSIZE
	var way: Vector2 = _grips[part].way
	if absf(way.x) > 2.0 * absf(way.y):
		return Input.CURSOR_HSIZE
	if absf(way.y) > 2.0 * absf(way.x):
		return Input.CURSOR_VSIZE
	return Input.CURSOR_FDIAGSIZE if way.x * way.y > 0.0 else Input.CURSOR_BDIAGSIZE


## The highest cell of the way out `index`, -1 the room's own; null for one whose height is the room's.
func top_of(index: int) -> Variant:
	if index >= 0:
		return _room.more[index].way[-1] if index < _room.more.size() else null
	if _room.access == "spiral" and not _room.well and not _room.landings.is_empty():
		return _room.landings[-1]
	return _room.way[-1] if _room.access == "ladder" and not _room.way.is_empty() else null


func _laid() -> Dictionary:
	if _room.has("stairs"):
		return _laid_stairs()
	var grips := {}
	for part: String in SIDES:
		_add(grips, part, _at(anchor(part)), _at(anchor(part) + SIDES[part]) - _at(anchor(part)))
	_add(grips, "high", _at(anchor("high")) - Vector2(0.0, OVER), Vector2.UP)
	for i in range(-1, _room.more.size()):
		if top_of(i) == null:
			continue
		var at := _at(anchor("top:%d" % i)) - Vector2(0.0, OVER)
		_add(grips, "top:%d" % i, at, Vector2.UP)
		if i >= 0 and grips.has("top:%d" % i):
			_add(grips, "del:%d" % i, grips["top:%d" % i].at + Vector2(SIDE + 6.0, 0.0), Vector2.ZERO)
	if not _room.entry.is_empty():
		_add(grips, "drop", _at(anchor("drop")) - Vector2(0.0, OVER), Vector2.ZERO)
	# The pills, by the corner of its floor farthest to the left.
	var corner := _left_corner(_room.low.y)
	if not corner.is_finite():
		return grips
	var pills := {}
	if not _room.dug:
		pills["deep"] = "Level %s" % _sim.level_name(_room.low.y)
	if not _room.well:
		pills["add_ladder"] = "+ Ladder"
		pills["add_stairs"] = "+ Stairs"
	var wide := 0.0
	for part: String in pills:
		wide = maxf(wide, _wide(pills[part]) + (18.0 if part == "deep" else 0.0))
	var spot := corner + Vector2(-wide / 2.0 - 34.0, 8.0)
	# On the screen whole, and clear of the grips.
	var tall := pills.size() * (PILL + 4.0)
	var screen := get_viewport_rect().size
	spot = spot.clamp(Vector2(wide / 2.0 + 8.0, 100.0), Vector2(screen.x - wide / 2.0 - 8.0, _bottom() - tall))
	var block := Rect2(spot - Vector2(wide / 2.0, PILL / 2.0), Vector2(wide, tall))
	for part: String in grips:
		var one := Rect2(grips[part].at - Vector2.ONE * SIDE / 2.0, Vector2.ONE * SIDE)
		if block.intersects(one):
			block.position.x = maxf(one.position.x - wide - 8.0, 8.0)
	for part: String in pills:
		grips[part] = {"at": block.position + Vector2(wide / 2.0, PILL / 2.0), "way": Vector2.UP, "text": pills[part], "wide": wide}
		block.position.y += PILL + 4.0
	return grips


## The corner of the floor at `y` farthest to the left on the screen; not finite when none is before the camera.
func _left_corner(y: float) -> Vector2:
	var corner := Vector2.INF
	for x: float in [_room.low.x, _room.high.x + 1.0]:
		for z: float in [_room.low.z, _room.high.z + 1.0]:
			var at := _at(Vector3(x, y, z))
			if at.is_finite() and (not corner.is_finite() or at.x < corner.x):
				corner = at
	return corner


## Their end, past which it is pulled, and the pills beside their start, on the side they do not go to.
func _laid_stairs() -> Dictionary:
	var grips := {}
	var up: bool = _room.levels > 0
	_add(grips, "end", _at(anchor("end")) + Vector2(0.0, -OVER if up else OVER), Vector2.UP)
	var corner := _left_corner(_room.start.y)
	if not corner.is_finite():
		return grips
	var pills := {"deep": "From level %s" % _sim.level_name(_room.start.y), "turn": "Turn"}
	var wide := _wide(pills.deep) + 18.0
	var tall := pills.size() * (PILL + 4.0)
	var screen := get_viewport_rect().size
	var from := corner + Vector2(-wide - 24.0, 0.0 if up else -tall)
	from = from.clamp(Vector2(8.0, 90.0), Vector2(screen.x - wide - 8.0, _bottom() - tall))
	if grips.has("end") and Rect2(from, Vector2(wide, tall)).intersects(Rect2(grips.end.at - Vector2.ONE * SIDE / 2.0, Vector2.ONE * SIDE)):
		from.x = maxf(grips.end.at.x - SIDE / 2.0 - wide - 8.0, 8.0)
	for part: String in pills:
		grips[part] = {"at": from + Vector2(wide, PILL) / 2.0, "way": Vector2.UP, "text": pills[part], "wide": wide}
		from.y += PILL + 4.0
	return grips


func _bottom() -> float:
	return minf(lowest - 8.0, get_viewport_rect().size.y - 90.0)


## `part` at `at`, moved up clear of those there.
func _add(grips: Dictionary, part: String, at: Vector2, way: Vector2) -> void:
	if not at.is_finite() or not way.is_finite():
		return
	for k in 4:
		if not grips.values().any(func(g): return absf(g.at.x - at.x) < SIDE + 2.0 and absf(g.at.y - at.y) < SIDE + 2.0):
			break
		at.y -= SIDE + 4.0
	grips[part] = {"at": at, "way": way}


## Where `part` stands in the world.
func anchor(part: String) -> Vector3:
	var low := Vector3(_room.low)
	var high := Vector3(_room.high) + Vector3.ONE
	if SIDES.has(part):
		return _by_side(part, low, high)
	if part == "end":
		return Vector3((low.x + high.x) / 2.0, high.y if _room.levels > 0 else low.y, (low.z + high.z) / 2.0)
	if part.begins_with("top:"):
		var top: Variant = top_of(int(part.get_slice(":", 1)))
		return Vector3(top) + Vector3(0.5, 1.0, 0.5) if top != null else low
	if part == "drop":
		return Vector3(_room.entry[-1]) + Vector3(0.5, 1.0, 0.5)
	if part == "deep":
		return Vector3(low.x, low.y, high.z)
	return Vector3((low.x + high.x) / 2.0, high.y, (low.z + high.z) / 2.0)


## Out of the middle of a side, on the floor, or as near the middle as no way out is.
func _by_side(part: String, low: Vector3, high: Vector3) -> Vector3:
	var out: Vector3 = SIDES[part]
	var middle := (low + high) / 2.0
	middle.y = low.y
	var at := middle + out * ((high - low) * out.abs()).length() / 2.0 + out * OUT
	var along := Vector3(out.z, 0.0, out.x).abs()
	var half := ((high - low) * along).length() / 2.0 - 0.5
	var ways: Array = _room.way + _room.entry
	for way: Dictionary in _room.more:
		ways = ways + way.way
	var step := 0.0
	while step <= half:
		for by: float in [step, -step]:
			var there := at + along * by
			if not ways.any(func(b: Vector3i) -> bool: return absf(b.x + 0.5 - there.x) < 1.0 and absf(b.z + 0.5 - there.z) < 1.0):
				return there
		step += 0.5
	return at


func _at(point: Vector3) -> Vector2:
	var camera: Camera3D = _rig.camera
	return Vector2.INF if camera.is_position_behind(point) else camera.unproject_position(point)


func _place(part: String) -> Rect2:
	var grip: Dictionary = _grips[part]
	var size := Vector2(grip.wide, PILL) if grip.has("text") else Vector2(SIDE, SIDE)
	return Rect2(grip.at - size / 2.0, size)


func _wide(text: String) -> float:
	return get_theme_font("font", "Label").get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, TEXT).x + 20.0


## What it does, beside the one pointed at.
func _tip(part: String) -> String:
	if _room.has("stairs"):
		return {"end": "%s to level %s" % ["Up" if _room.levels > 0 else "Down", _sim.level_name(_room.start.y + _room.levels)],
			"deep": "All of them, up or down", "turn": "Another place round their start"}.get(part, "")
	match part.get_slice(":", 0):
		"x0", "x1": return "%d wide" % (_room.high.x - _room.low.x + 1)
		"z0", "z1": return "%d wide" % (_room.high.z - _room.low.z + 1)
		"high": return "%d high" % (_room.high.y - _room.low.y + 1)
		"deep": return "The whole room, up or down"
		"del": return "Take it off"
		"drop": return "Take this way in off, to put another"
		"add_ladder", "add_stairs": return "Drag it to a wall, or click"
	var top: Variant = top_of(int(part.get_slice(":", 1)))
	return "" if top == null else "Up to level %s" % _sim.level_name(top.y)


func _draw() -> void:
	if _card.has_area():
		var to := _at((Vector3(_room.low) + Vector3(_room.high) + Vector3.ONE) / 2.0)
		if to.is_finite() and not _card.has_point(to):
			var from := to.clamp(_card.position + Vector2.ONE * 8.0, _card.end - Vector2.ONE * 8.0)
			draw_line(from, to, Color(0.0, 0.0, 0.0, 0.6), 4.0, true)
			draw_line(from, to, AMBER, 2.0, true)
			draw_circle(to, 5.0, Color(0.0, 0.0, 0.0, 0.6))
			draw_circle(to, 3.5, AMBER)
	for one in _said:
		var tone: Color = TONES.good if one.leads else RED
		var place: Rect2 = one.place
		var tie := Vector2(place.end.x if one.at.x > place.end.x else place.position.x, place.get_center().y)
		draw_line(tie, one.at, Color(0.0, 0.0, 0.0, 0.6), 4.0, true)
		draw_line(tie, one.at, tone, 2.0, true)
		_panel(place, tone)
		var sign_at := Vector2(place.position.x + 16.0, place.get_center().y)
		if one.leads:
			draw_polyline(PackedVector2Array([sign_at + Vector2(-5.0, 0.0), sign_at + Vector2(-1.5, 4.0), sign_at + Vector2(6.0, -5.0)]), tone, 2.5, true)
		else:
			for way: Vector2 in [Vector2(4.0, 4.0), Vector2(4.0, -4.0)]:
				draw_line(sign_at - way, sign_at + way, tone, 2.5, true)
		draw_string(get_theme_font("font", "Label"), place.position + Vector2(28.0, PILL / 2.0 + 5.0), one.text, HORIZONTAL_ALIGNMENT_LEFT, -1, TEXT, PALE)
	for part: String in _grips:
		if part != over:
			_draw_grip(part)
	if _grips.has(over):
		_draw_grip(over)
		var font := get_theme_font("font", "Label")
		var place := _place(over)
		var text := _tip(over)
		var wide := _wide(text)
		var at := Vector2(place.end.x + 6.0, place.position.y)
		if at.x + wide > size.x:
			at.x = place.position.x - wide - 6.0
		_panel(Rect2(at, Vector2(wide, PILL)), HudStyle.MUTED)
		draw_string(font, at + Vector2(10.0, PILL / 2.0 + 5.0), text, HORIZONTAL_ALIGNMENT_LEFT, -1, TEXT, PALE)


func _draw_grip(part: String) -> void:
	var grip: Dictionary = _grips[part]
	var place := _place(part)
	var hot := part == over
	var color := RED if _is_cross(part) else AMBER
	var called: bool = not hot and _room.get("no_entry", false) and part.begins_with("add")  # what it lacks
	_panel(place, color, hot, called)
	var ink := DARK if hot else color
	var middle := place.get_center()
	if grip.has("text"):
		var font := get_theme_font("font", "Label")
		var from := 28.0 if part == "deep" else 10.0
		draw_string(font, Vector2(place.position.x + from, middle.y + 5.0), grip.text, HORIZONTAL_ALIGNMENT_LEFT, -1, TEXT, DARK if hot else PALE)
		if part == "deep":
			_draw_arrows(Vector2(place.position.x + 15.0, middle.y), Vector2.UP, ink)
	elif _is_cross(part):
		for way: Vector2 in [Vector2(5.0, 5.0), Vector2(5.0, -5.0)]:
			draw_line(middle - way, middle + way, ink, 2.5, true)
	else:
		_draw_arrows(middle, grip.way.normalized() if grip.way.length() > 1.0 else Vector2.UP, ink)


func _is_cross(part: String) -> bool:
	return part == "drop" or part.begins_with("del")


func _draw_arrows(middle: Vector2, way: Vector2, ink: Color) -> void:
	var aside := way.orthogonal()
	draw_line(middle - way * 4.0, middle + way * 4.0, ink, 2.5, true)
	for one: Vector2 in [way, -way]:
		draw_colored_polygon(PackedVector2Array([middle + one * 9.0, middle + one * 3.0 + aside * 5.0, middle + one * 3.0 - aside * 5.0]), ink)


func _panel(place: Rect2, edge: Color, hot := false, called := false) -> void:
	draw_style_box(HudStyle.label_plate(edge, "pressed" if hot else "hover" if called else "normal"), place)
