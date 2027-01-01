extends RefCounted
## The room or the stairs laid out, before they are ordered: where they are, their height, their ways in and out, and what the mouse and the keys change of them (`main.room_layout`).

const Main := preload("res://main.gd")

## How far, in pixels, the mouse may move between a press and its release for a click.
const TAP := 8.0
const MOST_WAYS := 6
## A room's access where it does best (TerrierSim.check_room).
const ANYWHERE := Vector3i(0, -1, 0)

var main: Main
## How far over the room its own ladder or spiral goes, and its other ways out (TerrierSim.check_room). Never changed in place.
var _room_up := 0
## Where its way in is to start, when it needs one.
var _room_entry := ANYWHERE
## The way in it was given was taken off (`_drop_entry`): it cannot be ordered until another of its ways out leads to it.
var _no_entry := false
var _room_more: Array[Vector4i] = []
## What the mouse holds of the room laid out, in the view (_room_press); empty: nothing.
var _grab := {}
## The room tool's floor laid out (room_click): `from` and `to`, two corners on its level; while its drag
## goes on, they are the drag's. `check`, `key`: as the ladder's (_check_room). Its height, kept from one
## to the next.
var _room := {}
var _room_height := 2
## The access asked for ("stairs", "spiral", or "": a ladder where it needs one), kept too, and where (TerrierSim.check_room).
var _room_access := ""
var _room_at := ANYWHERE
var _room_check := {}
## Which of its ways out the view is at, where it comes out (`outlets`, _see_out), -1 for none; and what the view goes back to: `level` and `at`.
var _seen := -1
var _seen_from := {}
var _seen_at := Vector3i.ZERO
## The room already dug under the pointer (_dug_room_at).
var _dug_room := {}


func _init(of: Main) -> void:
	main = of


## The stairs tool's click (also used by the shots): its stairs are placed there, one level down from a floor or up in a wall as the hover shows them.
## They are laid out then as a room is (`_room`, with `levels` and `turn`): the level keys say how far they go, R turns them, a click on another
## cell moves them there, as far as they went; Enter or their button orders them, no click does.
func stairs_click(screen_pos: Vector2) -> void:
	if main.planning.on:
		var room := main._planned_room()
		if not room.is_empty() and room.low.y != main.sim.view_level():
			main.sim.set_view_level(room.low.y)
			main._on_level_changed()
	main._update_hover(screen_pos)
	if not main.hover.hit:
		return
	var at := Vector3i(main.hover.block.x, main.sim.view_level(), main.hover.block.z)
	if not _room.has("levels") and _open_ordered_at(at):  # laid out already, they move: they are not left for others
		return
	var from: Dictionary = main.sim.stairs_from(main.hover.block)
	var was := _room
	# In the planning view, ground with nothing dug by: they come down to it from the surface.
	var down: Dictionary = main.sim.stairs_down_to(at) if main.planning.on and not was.has("levels") else {}
	if not down.is_empty():
		main._level_before = Vector2i(-1, -1)
		from = down
		main.sim.set_view_level(down.cell.y)
		main._on_level_changed()
	_room = {"from": from.cell, "to": from.cell, "levels": from.levels, "turn": from.turn, "first": signi(from.levels)}
	if was.has("levels"):
		if was.has("id"):
			_room.id = was.id
		if was.get("first", from.levels) == from.levels:  # not from a floor to a wall
			_room.levels = was.levels
			_room.turn = was.turn
	if was.get("surface", false):
		_stairs_to_surface()
	main._update_hover(screen_pos)


## The stairs laid out go `levels` up, or down when under 0; `way`: what 0 becomes, there being none.
func _set_stairs(levels: int, way: int) -> void:
	_room.erase("surface")
	_room.levels = levels if levels != 0 else signi(way)
	_room.levels = _check_room().levels  # no further than the world
	main._rehover()


## Home, or their card's button: the stairs laid out go up to the open air, from their cell or the nearest one of its level they can go up from. They
## still do when a click moves them, until they are told how far to go.
func _stairs_to_surface() -> void:
	var way: Dictionary = main.sim.stairs_to_surface(_room.from, _room.get("id", -1))
	if way.is_empty():
		main._say("No stairs can reach the surface from near here", false)
		return
	_room.merge({"from": way.cell, "to": way.cell, "levels": way.levels, "turn": way.turn, "first": 1, "surface": true}, true)
	main._rehover()


## R: the stairs laid out go to the next place there is for them round their cell.
func _swing_stairs() -> void:
	var was: Dictionary = _check_room()
	_room.turn = was.turn + 1
	var now := _check_room()
	_room.turn = now.turn
	if now.low == was.low and now.way == was.way:
		main._say("No other way for these stairs", false)
	main._rehover()


func _choose_access(kind: String) -> void:
	_room_access = kind
	_no_entry = false
	_room_at = ANYWHERE
	_room_up = 0
	main._rehover()


func _drop_laid() -> void:
	var there := _check_room()
	if there.get("as_is", false):  # as it was ordered, or dug: nothing is given up
		main.cancel_drag("")
		return
	main.cancel_drag("Stairs dropped" if _room.has("levels") else "Room dropped")


## The card and the ghost dwarf of the room laid out in the planning view, clear of `told`, what is written there already.
func _place_room_card(told: Array[Rect2]) -> void:
	var room := _check_room() if _has_grips() else {}
	main.room_ghost.follow(room, -main.camera.global_basis.z)
	var frame := Rect2()
	if not room.is_empty():
		var ways: Array = room.way + room.entry
		for more: Dictionary in room.more:
			ways += more.way
		frame = main._box_on_screen(Vector3(room.low), Vector3(room.high + Vector3i.ONE))
		for block: Vector3i in ways:
			frame = frame.merge(main._box_on_screen(Vector3(block), Vector3(block + Vector3i.ONE)))
	var view := main.get_viewport().get_visible_rect().size
	var taken: Array = told.duplicate()
	for panel: Control in [main.section, main.minimap, main.journal, main.level_panel, main.pause_mark, main.help, main.altitude]:
		if panel.is_visible_in_tree():
			taken.append(panel.get_global_rect())
	var over: float = main.tools.get_global_rect().position.y - 8.0
	var dug: Array = [] if room.is_empty() else main.planning.rooms.map(func(one): return main._box_on_screen(Vector3(one.low), Vector3(one.high + Vector3i.ONE)))
	main.room_card.follow(room, "none" if room.get("no_entry", false) and room.access.is_empty() else _room_access, frame, Rect2(8.0, 8.0, view.x - 16.0, over - 8.0), taken, dug, not _grab.is_empty(), main.camera.global_transform)


## The tag at the end of the stairs laid out, clear of the HUD; in the planning view their card says it (room_card.gd).
func _place_stairs_tag() -> void:
	var stairs := _check_room()
	if not stairs.has("stairs") or _has_grips():
		main.stairs_tag.follow({}, Vector2.INF, Rect2())
		return
	var up: bool = stairs.levels > 0
	var low := Vector3(stairs.low)
	var high := Vector3(stairs.high) + Vector3.ONE
	var end := main._on_screen(Vector3((low.x + high.x) / 2.0, high.y if up else low.y, (low.z + high.z) / 2.0), true)
	var half := 0.0
	for corner in 4:  # clear of all of it
		var at := main._on_screen(Vector3(low.x if corner % 2 == 0 else high.x, high.y if up else low.y, low.z if corner < 2 else high.z), true)
		end.y = minf(end.y, at.y) if up else maxf(end.y, at.y)
		half = maxf(half, absf(at.x - end.x))
	var view := main.get_viewport().get_visible_rect().size
	var right := main.section.position.x if main.section.visible else view.x
	var under := main.level_panel.get_rect().end.y
	main.stairs_tag.follow(stairs, end, Rect2(6.0, under + 6.0, right - 12.0, main.tools.get_rect().position.y - under - 40.0), half)


## Lays the room ordered `room` (TerrierSim.rooms_ordered) out as it is, to be changed, called off, or given a way in; the room tool is
## taken, and its floor's level shown.
func open_ordered_room(room: Dictionary) -> void:
	if not main._tools_on():
		main.set_level_cut(true)
	main.cancel_drag("")
	var stairs: Dictionary = room.stairs
	var tool := "room" if stairs.is_empty() else "stairs"
	if not main._tool_is(tool):
		main.set_tool(main.tool_index(tool))
	var level: int = room.low.y if stairs.is_empty() else stairs.cell.y
	if main.sim.view_level() != level:
		main.sim.set_view_level(level)
		main._on_level_changed()
	if not stairs.is_empty():
		_room = {"from": stairs.cell, "to": stairs.cell, "levels": stairs.levels, "turn": 0, "id": room.id}
		main._rehover()
		return
	_room = {"from": room.low, "to": Vector3i(room.high.x, room.low.y, room.high.z), "id": room.id}
	_room_at = room.at
	_room_access = room.access
	_room_up = room.up
	_room_entry = room.entry
	_no_entry = false
	_room_more = room.more
	_set_room_height(room.high.y - room.low.y + 1)


## The room ordered at `block`, or under the pointer; false when there is none.
func _open_ordered_at(block: Vector3i) -> bool:
	var id: int = main.sim.ordered_room_at(block)
	if id < 0 and main.hover.get("hit", false):
		id = main.sim.ordered_room_at(main.hover.block)
	if id < 0 or id == _room.get("id", -1):
		return false
	for room: Dictionary in main.sim.rooms_ordered():
		if room.id == id:
			open_ordered_room(room)
			return true
	return false


## The section's button: the room laid out, ordered already, is cancelled.
func _call_off_room() -> void:
	var id: int = _check_room().ordered
	var begun := main.sim.rooms_ordered().filter(func(r): return r.id == id and r.begun)
	main._cancel_sure(begun.map(func(r): return {"stairs": not r.stairs.is_empty(), "done": r.done, "left": r.left}), _call_off.bind(id))


func _call_off(id: int) -> void:
	var text: String = main.sim.cancel_room(id)
	_room = {}
	_look_back()
	main._tell(text)
	main._orders_changed()
	main._rehover()


## The section's button, on a room too high for the ground it is in: it goes down, its floor's level with it, or is made lower.
func _fit_room() -> void:
	var fit := _check_room()
	if fit.is_empty() or fit.tall == 0:
		return
	if fit.has("stairs"):
		_set_stairs(fit.tall * signi(fit.levels), fit.levels)
		return
	var sunk: bool = main._level_before.x >= 0 and main.sim.view_level() == main._level_before.y
	_put_room(fit.low + Vector3i.DOWN * fit.down)
	if sunk:  # still not a level the player chose
		main._level_before.y = main.sim.view_level()
	_set_room_height(fit.tall)


## The room laid out moved as it is, with the place chosen for its access, its lowest corner block at `low` or as near as the world goes; the
## level shown is its floor's.
func _put_room(low: Vector3i) -> void:
	var there := _check_room()
	if there.is_empty() or _room.get("dug", false):
		return
	if there.has("stairs"):  # `low`: their first cell
		var to := low.clamp(Vector3i.UP, main.sim.world_size() - Vector3i.ONE)
		var up: int = to.y - _room.from.y
		if to == _room.from:
			return
		_room.from = to
		_room.to = to
		if _seen >= 0:
			_seen_from.level += up
		elif up != 0:
			main.sim.set_view_level(main.sim.view_level() + up)
			main._on_level_changed()
		main._rehover()
		return
	var size: Vector3i = there.high - there.low
	low = low.clamp(Vector3i.UP, main.sim.world_size() - Vector3i.ONE - size)
	var by: Vector3i = low - Vector3i(there.low)
	if by == Vector3i.ZERO:
		return
	_room.from += by
	_room.to += by
	if _room_at != ANYWHERE:
		_room_at += by
	if _room_entry != ANYWHERE:
		_room_entry += by
	var ways: Array[Vector4i] = []
	for way in _room_more:
		ways.append(way + Vector4i(by.x, by.z, 0, 0))
	_room_more = ways
	if _seen >= 0:
		_seen_from.level = low.y
		_seen_from.at += Vector2(by.x, by.z)
	elif main.sim.view_level() != low.y:
		main.sim.set_view_level(low.y)
		main._on_level_changed()
	main._rehover()


## O, or the section's button: the view goes to where the room's next way out comes out, whatever is there, then back to the room.
func _see_out() -> void:
	var room := _check_room()
	if room.is_empty() or _room.is_empty() or not _grab.is_empty():
		return
	if _seen + 1 >= room.outlets.size():
		if _seen < 0:
			main._refuse("Nothing is dug to get out of it: no way out to see")
			return
		_look_back()
	else:
		if _seen < 0:
			_seen_from = {"level": main.sim.view_level(), "at": Vector2(main.rig.heading().x, main.rig.heading().z)}
		_seen += 1
		_look_out(room.outlets[_seen].at)
	main._rehover()


## The view goes to the cell `at` a way out comes out on, on its level.
func _look_out(at: Vector3i) -> void:
	_seen_at = at
	main.rig.follow = null
	if main.sim.view_level() != at.y:
		main.sim.set_view_level(at.y)
		main._on_level_changed()
	main.rig.glide_over(Vector2(at.x + 0.5, at.z + 0.5))


## The view goes back where it was before it went to a way out.
func _look_back() -> void:
	if _seen < 0:
		return
	_seen = -1
	if main.sim.view_level() != _seen_from.level:
		main.sim.set_view_level(_seen_from.level)
		main._on_level_changed()
	main.rig.glide_over(_seen_from.at)


## The view stays with the way out it is at when that is moved, but not under the hand that moves it: only its level then, once let go.
func _keep_seen(room: Dictionary) -> void:
	if _seen < 0 or not _grab.is_empty() or room.is_empty() or room.outlets.is_empty():
		return
	_seen = mini(_seen, room.outlets.size() - 1)
	var at: Vector3i = room.outlets[_seen].at
	if at == _seen_at:
		return
	var there := Vector2(main.rig.heading().x, main.rig.heading().z)
	_look_out(at)
	if there.distance_to(Vector2(at.x, at.z)) < 0.3 * main.camera.size:
		main.rig.glide_over(there)


## The way out seen in the view, `part` of the room (`outlets`), is wanted at the cell `to`: its foot goes to the wall nearest it, straight
## before it when it goes straight; `_grab.foot`, `_grab.at_foot`: where both were.
func _put_outlet(part: String, to: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty():
		return
	if room.has("stairs"):
		_put_room(_grab.low + to - _grab.foot)
		return
	var foot: Vector3i = _grab.at_foot + to - _grab.foot
	if room.access != "spiral" or part != "access":
		var was := _in_wall(Vector2i(_grab.foot.x, _grab.foot.z), room.low, room.high)
		var aside := was - Vector2i(_grab.at_foot.x, _grab.at_foot.z)
		var cell := _in_wall(Vector2i(to.x, to.z), room.low, room.high)
		if _out_of(cell, room) == _out_of(was, room):
			cell = _in_wall(cell - aside, room.low, room.high)
		foot = Vector3i(cell.x, room.low.y, cell.y)
	if part == "entry" or (part == "access" and room.access.is_empty()):
		_put_entry(foot)
	elif part.begins_with("way:"):
		_put_way(int(part.get_slice(":", 1)), foot)
	else:
		_put_access(foot)


## The way out of the room through the wall the cell `cell` (x, z) is in.
func _out_of(cell: Vector2i, room: Dictionary) -> Vector2i:
	return cell - cell.clamp(Vector2i(room.low.x, room.low.z), Vector2i(room.high.x, room.high.z))


## The grips of the room or the stairs laid out are shown: they are in the planning view, looked at themselves.
func _has_grips() -> bool:
	return main.planning.on and not main.view_2d and not _room.is_empty() and _seen < 0


## The grip held follows the pointer (room_grips.gd).
func _pull_grip(mouse: Vector2) -> void:
	var part: String = _grab.part.trim_prefix("grip:")
	if part in ["drop", "turn"] or part.begins_with("del:") or not _grab.moved and mouse.distance_to(_grab.at) <= TAP:
		return
	_grab.moved = true
	var low: Vector3i = _grab.low
	var high: Vector3i = _grab.high
	if part.begins_with("add_"):
		var count := _room_more.size()
		var to := main._ground_at(mouse, low.y).floor()
		var cell := _in_wall(Vector2i(to), low, high)
		if _room_more.any(func(w): return w.x == cell.x and w.y == cell.y):  # over another: past it
			return
		_add_way(part == "add_stairs", Vector3i(int(to.x), low.y, int(to.y)))
		if _room_more.size() > count:  # its foot is under the pointer from here on
			var foot: Vector3i = _check_room().more[count].foot
			_grab = {"part": "way:%d" % count, "at": mouse, "y": float(low.y), "start": Vector2(foot.x + 0.5, foot.z + 0.5), "low": low, "foot": foot, "moved": true}
		else:
			_grab = {"part": "", "at": Vector2.INF}
		return
	var by := roundi(main.grips.pulled_to(part, mouse, _grab.stand) - _grab.start)
	var most := main.sim.world_size() - Vector3i.ONE
	match part:
		"x0": low.x = clampi(low.x - by, 0, high.x)
		"x1": high.x = clampi(high.x + by, low.x, most.x)
		"z0": low.z = clampi(low.z - by, 0, high.z)
		"z1": high.z = clampi(high.z + by, low.z, most.z)
		"high": high.y = maxi(high.y + by, low.y)
		"deep":
			_put_room(low + Vector3i.UP * by)
			return
		"end":
			if _grab.levels + by != _room.levels:
				_set_stairs(_grab.levels + by, -signi(_grab.levels))
			return
		_:
			_raise_way(int(part.get_slice(":", 1)), _grab.top + by)
			return
	var there := _check_room()
	if low != there.low or high != there.high:
		_pull_room(low, high)


## What of the room laid out is under the pointer in the view: `{part, y}`, "access" (its ladder or its stairs, seen through the
## room too), "grip:" and one of its grips, or "room", and how high in the world it was met; empty: nothing. "out:" and its part: where that comes out, when the view is there.
func _room_part(mouse: Vector2) -> Dictionary:
	var room := _check_room()
	if room.is_empty() or _room.is_empty() or main.get_viewport().gui_get_hovered_control() != null:
		return {}
	var grip: String = main.grips.part_at(mouse) if _has_grips() else ""
	if not grip.is_empty():
		return {"part": "grip:" + grip, "y": float(room.low.y)}
	var low := Vector3(room.low)
	var size := Vector3(room.high - room.low) + Vector3.ONE
	var steps: Array = [] if room.well else room.way + room.landings
	var entry: Array = [] if room.has("stairs") else room.entry
	for out: Dictionary in room.outlets if _seen >= 0 else []:
		if out.at.y != main.sim.view_level():
			continue
		var on_it := false
		if main.view_2d:
			on_it = main._ground_at(mouse, out.at.y).floor() == Vector2(out.at.x, out.at.z)
		else:
			var ray: Array[Vector3] = main.rig.ray(mouse)
			on_it = AABB(Vector3(out.at) - Vector3(0.2, 0.0, 0.2), Vector3(1.4, 0.5, 1.4)).intersects_ray(ray[0], ray[1]) != null
		if on_it:
			return {"part": "out:%s" % out.part, "y": float(out.at.y)}
	if main.view_2d:
		var on := main._ground_at(mouse, low.y).floor()
		for i: int in room.more.size():
			if room.more[i].way.any(func(b): return Vector2(b.x, b.z) == on):
				return {"part": "way:%d" % i, "y": low.y}
		if entry.any(func(b): return Vector2(b.x, b.z) == on):
			return {"part": "access" if room.goes_on else "entry", "y": low.y}
		if steps.any(func(b): return Vector2(b.x, b.z) == on):
			return {"part": "access", "y": low.y}
		if not room.dug and Rect2(low.x, low.z, size.x, size.z).has_point(on + Vector2(0.5, 0.5)):
			return {"part": "room", "y": low.y}
		return {}
	var sight: Array[Vector3] = main.rig.ray(mouse)
	var from := sight[0]
	var along := sight[1]
	var met: Variant = null
	var part := ""
	for i in range(-2, room.more.size()):
		for b: Vector3i in entry if i == -2 else steps if i < 0 else room.more[i].way:
			var at: Variant = AABB(Vector3(b), Vector3.ONE).intersects_ray(from, along)
			if at != null and (met == null or from.distance_squared_to(at) < from.distance_squared_to(met)):
				met = at
				part = "entry" if i == -2 else "access" if i < 0 else "way:%d" % i
	if part == "entry" and room.goes_on:  # one staircase: it is moved whole
		part = "access"
	if met != null:
		return {"part": part, "y": met.y}
	met = null if room.dug else AABB(low, size).intersects_ray(from, along)
	return {} if met == null else {"part": "room", "y": met.y}


## The mouse pressed while a room is laid out: it takes the room, or its access, under it. No order is given by it.
func _room_press(mouse: Vector2) -> void:
	var there := _check_room()
	_grab = _room_part(mouse)
	if _grab.is_empty():
		_grab = {"part": "", "at": mouse}
		return
	_grab.at = mouse
	_grab.start = main._ground_at(mouse, _grab.y)
	_grab.low = there.get("start", there.low)
	if _grab.part.begins_with("grip:"):
		var grip: String = _grab.part.trim_prefix("grip:")
		_grab.high = there.high
		_grab.moved = false
		_grab.levels = there.get("levels", 0)
		if grip.begins_with("top:"):
			_grab.top = main.grips.top_of(int(grip.get_slice(":", 1))).y
		_grab.stand = main.grips.anchor(grip)
		_grab.start = main.grips.pulled_to(grip, mouse, _grab.stand)
		return
	if _grab.part.begins_with("out:"):
		var part: String = _grab.part.trim_prefix("out:")
		_grab.foot = there.outlets.filter(func(out): return out.part == part)[0].at
		_grab.at_foot = there.more[int(part.get_slice(":", 1))].foot if part.begins_with("way:") else there.entry[0] if part == "entry" or there.access == "" else there.foot
		_grab.moved = false
		return
	_grab.foot = there.more[int(_grab.part.get_slice(":", 1))].foot if _grab.part.begins_with("way:") else there.entry[0] if _grab.part == "entry" else there.foot
	_grab.moved = false


## What the mouse holds follows it, from cell to cell.
func _pull_grab(mouse: Vector2) -> void:
	var part: String = _grab.get("part", "")
	if _room.is_empty():
		_grab = {}
	var shape := Input.CURSOR_ARROW
	if not _room.is_empty():
		var over: String = part if not part.is_empty() else _room_part(mouse).get("part", "")
		shape = {"room": Input.CURSOR_MOVE, "access": Input.CURSOR_DRAG, "entry": Input.CURSOR_DRAG, "way": Input.CURSOR_DRAG, "out": Input.CURSOR_DRAG}.get(over.get_slice(":", 0), Input.CURSOR_ARROW)
		if over.begins_with("grip:"):
			shape = main.grips.cursor_of(over.trim_prefix("grip:"))
		main._over_grip = over.trim_prefix("grip:") if over.begins_with("grip:") else ""
	if Input.get_current_cursor_shape() != shape and main.get_viewport().gui_get_hovered_control() == null:
		Input.set_default_cursor_shape(shape)
	if _grab.is_empty() or part.is_empty():
		return
	if part.begins_with("grip:"):
		_pull_grip(mouse)
		return
	var by := Vector2i((main._ground_at(mouse, _grab.y) - _grab.start).round())
	if by == Vector2i.ZERO and not _grab.moved:
		return
	_grab.moved = true
	var step := Vector3i(by.x, 0, by.y)
	if part == "room":
		_put_room(_grab.low + step)
	elif part.begins_with("out:"):
		_put_outlet(part.trim_prefix("out:"), _grab.foot + step)
	elif part == "entry":
		_put_entry(_grab.foot + step)
	elif part.begins_with("way:"):
		_put_way(int(part.get_slice(":", 1)), _grab.foot + step)
	else:
		_put_access(_grab.foot + step)


func _room_release(mouse: Vector2) -> void:
	_pull_grab(mouse)
	var tapped: bool = not _grab.get("moved", false) and mouse.distance_to(_grab.get("at", mouse)) <= TAP
	var part: String = _grab.get("part", "")
	_grab = {}
	if part.begins_with("grip:"):
		if tapped and part.begins_with("grip:del:"):
			_drop_way(int(part.get_slice(":", 2)))
		elif tapped and part == "grip:drop":
			_drop_entry()
		elif tapped and part == "grip:turn":
			_swing_stairs()
		elif tapped and part.begins_with("grip:add_"):
			_add_way(part == "grip:add_stairs", Vector3i.DOWN)
		main._update_hover(mouse)
		return
	if tapped and _seen < 0:
		_room_tap()
	else:
		main._update_hover(mouse)


## Asks for the room's access nearest `cell`: in the wall there, or, for a spiral, its four cells from it on.
func _put_access(cell: Vector3i) -> void:
	var room := _check_room()
	var low: Vector3i = room.low
	var high: Vector3i = room.high
	var at := Vector2i(cell.x, cell.z)
	var least := Vector2i(low.x, low.z)
	var most := Vector2i(high.x, high.z)
	if room.access == "spiral":
		at = at.clamp(least, (most - Vector2i.ONE).max(least))
	else:
		at = _in_wall(at, low, high)
	_room_at = Vector3i(at.x, low.y, at.y)
	if _one_staircase(room):
		_room_entry = _room_at
	main._rehover()


## Asks for the room's way in to start in the wall nearest `cell`; it goes where the nearest there is does.
func _put_entry(cell: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty():
		return
	var at := _in_wall(Vector2i(cell.x, cell.z), room.low, room.high)
	_room_entry = Vector3i(at.x, room.low.y, at.y)
	if _one_staircase(room):
		_room_at = _room_entry
	main._rehover()


## Whether the stairs of the room and its way in are one: whichever part of them is held, all goes. A place left to the other half pulled it back.
func _one_staircase(room: Dictionary) -> bool:
	return _room_access == "stairs" and (room.goes_on or room.access.is_empty())


## The cell of a wall of the room from `low` to `high` nearest the cell `at` (x, z).
func _in_wall(at: Vector2i, low: Vector3i, high: Vector3i) -> Vector2i:
	var least := Vector2i(low.x, low.z)
	var most := Vector2i(high.x, high.z)
	var out := (at - at.clamp(least, most)).abs()
	if out == Vector2i.ZERO:  # inside: out through the nearest wall
		var ways := [[at.x - least.x, Vector2i(least.x - 1, at.y)], [most.x - at.x, Vector2i(most.x + 1, at.y)],
			[at.y - least.y, Vector2i(at.x, least.y - 1)], [most.y - at.y, Vector2i(at.x, most.y + 1)]]
		ways.sort_custom(func(a, b): return a[0] < b[0])
		return ways[0][1]
	if out.x >= out.y:
		return Vector2i(clampi(at.x, least.x - 1, most.x + 1), clampi(at.y, least.y, most.y))
	return Vector2i(clampi(at.x, least.x, most.x), clampi(at.y, least.y - 1, most.y + 1))


## The room's other ways out are now `ways`.
func _set_ways(ways: Array[Vector4i]) -> void:
	_room_more = ways
	main._rehover()


## One more way out in the wall at `at`, or, under the world, at the first place of its walls where it can be, along the one at the back of the section
## first. It goes up to the open air when that is near, else as high as the room.
func _add_way(stairs: bool, at: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty() or room.well:
		return
	if not room.ok and not room.no_entry:  # no place in its walls would do
		main._refuse(room.verdict)
		return
	if _room_more.size() >= MOST_WAYS:
		main._refuse("%d ways out besides its own: no more" % MOST_WAYS)
		return
	var tall: int = room.high.y - room.low.y + 1
	# The ground may be higher over that wall: it stops where it comes out.
	var levels: int = tall + room.over + 6 if room.over <= 8 else tall
	if room.no_entry:  # it is to lead out
		levels = 40
	var cells: Array[Vector2i] = []
	if at.y >= 0:
		cells.append(_in_wall(Vector2i(at.x, at.z), room.low, room.high))
	else:
		for x in range(room.low.x, room.high.x + 1):
			cells.append_array([Vector2i(x, room.low.z - 1), Vector2i(x, room.high.z + 1)])
		for z in range(room.low.z, room.high.z + 1):
			cells.append_array([Vector2i(room.high.x + 1, z), Vector2i(room.low.x - 1, z)])
		var back: Vector3i = main.section.ahead()
		var middle := Vector2(room.low.x + room.high.x, room.low.z + room.high.z) / 2.0
		var others: Array = room.more.map(func(way): return way.foot)
		if not room.way.is_empty():
			others.append(room.foot)
		others.append_array(room.entry.slice(0, 1))
		# Clear of the others in the section, where one in front of another cannot be told from it, nor taken by its top.
		var off := func(cell: Vector2i) -> float:
			var hidden := func(o: Vector3i) -> bool: return absi((o.x - cell.x) * back.z - (o.z - cell.y) * back.x) < 2
			return _off_back(cell, middle, back) + (1000.0 if others.any(hidden) else 0.0)
		cells.sort_custom(func(a, b): return off.call(a) < off.call(b))
	var was := _room_more
	var ground := _room_floor()
	for cell in cells:
		if was.any(func(w): return w.x == cell.x and w.y == cell.y):
			continue
		var ways := was.duplicate()
		ways.append(Vector4i(cell.x, cell.y, int(stairs), levels))
		var there: Dictionary = {} if at.y >= 0 else main.sim.check_room(ground[0], ground[1], _room_tall(), _room_access, _room_at, _room.get("id", -1), _room_up, ways, _room_entry)
		if there.is_empty() or there.ok and (there.entry.is_empty() or not room.no_entry):
			_set_ways(ways)
			return
	main._refuse("No place in its walls for %s" % ("more stairs" if stairs else "one more ladder"))


func _off_back(cell: Vector2i, middle: Vector2, back: Vector3i) -> float:
	var off := Vector2(cell) - middle
	return off.length() - 100.0 * signf(off.dot(Vector2(back.x, back.z)))


func _put_way(index: int, at: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty() or index >= _room_more.size():
		return
	var cell := _in_wall(Vector2i(at.x, at.z), room.low, room.high)
	if _room_more.any(func(w): return w.x == cell.x and w.y == cell.y):
		return
	var ways := _room_more.duplicate()
	ways[index].x = cell.x
	ways[index].y = cell.y
	_set_ways(ways)


func _drop_way(index: int) -> void:
	var ways := _room_more.duplicate()
	if index < ways.size():
		ways.remove_at(index)
	_set_ways(ways)


## The room's way in is taken off, stairs of its own that go on in it with it.
func _drop_entry() -> void:
	_no_entry = true
	_room_entry = ANYWHERE
	if _room_access == "stairs":
		_room_access = ""
		_room_at = ANYWHERE
	main._rehover()


## `room` (TerrierSim.check_room) without the way in it would be given: refused for that.
func _without_entry(room: Dictionary) -> void:
	var size: Vector3i = room.high - room.low + Vector3i.ONE
	room.no_entry = true
	room.ok = false
	room.mends = false
	room.goes_on = false
	room.entry = []
	room.entry_kind = ""
	room.outlets = room.outlets.filter(func(out): return out.part != "entry")
	room.verdict = "No way in: add a ladder or stairs"
	room.tone = "bad"
	room.text = "Room: %d × %d, %d high, no way in: add a ladder or stairs" % [size.x, size.z, size.y]


## The way out `index` goes up to the level `top`, or as near as it can; -1: the room's own.
func _raise_way(index: int, top: int) -> void:
	var room := _check_room()
	if room.is_empty():
		return
	if index < 0:
		_room_up = clampi(top - room.high.y, 2 if room.access == "spiral" else 0, 16)
		_set_ways(_room_more)
	elif index < _room_more.size():
		var ways := _room_more.duplicate()
		ways[index].w = clampi(top - room.low.y + 1, 1, 40)
		_set_ways(ways)


## A way out as TerrierSim.check_room gives it, where and as high as it is asked, when it cannot be there.
func _asked_way(way: Vector4i, low: Vector3i, high: Vector3i) -> Dictionary:
	var foot := Vector3i(way.x, low.y, way.y)
	var wall := Vector3i(signi(int(way.x > high.x) - int(way.x < low.x)), 0, signi(int(way.y > high.z) - int(way.y < low.z)))
	var blocks: Array[Vector3i] = []
	var rises: Array[Vector3i] = []
	for k in way.w:
		blocks.append(foot + Vector3i.UP * k + (wall * k if way.z == 1 else Vector3i.ZERO))
		if way.z == 1:
			rises.append(wall)
	return {"foot": foot, "wall": wall, "way": blocks, "rises": rises}


## The room already dug under the pointer (TerrierSim.room_at; empty: none), `block` being the hovered one on the level shown, asked
## again when it or the ground changes.
func _dug_room_at(block: Vector3i) -> Dictionary:
	if not main.hover.hit:
		return {}
	var key := [block, main.hover.block, main.sim.terrain_version()]
	if _dug_room.get("key", []) != key:
		var room: Dictionary = main.sim.room_at(block)
		if room.is_empty() and main.hover.block.y + 1 != block.y:  # its floor seen from higher up
			room = main.sim.room_at(main.hover.block + Vector3i.UP)
		_dug_room = {"key": key, "room": room}
	return _dug_room.room


## Lays the dug room `dug` out as it is, to be changed in its section; false when there is none.
func _open_dug_room(dug: Dictionary) -> bool:
	if dug.is_empty():
		return false
	_room = {"from": dug.low, "to": Vector3i(dug.high.x, dug.low.y, dug.high.z), "dug": true}
	_forget_ways()
	_room_access = dug.access
	_set_room_height(dug.high.y - dug.low.y + 1)
	return true


## The room laid out has no place chosen for its access nor its way in, and no other way out.
func _forget_ways() -> void:
	_room_at = ANYWHERE
	_room_up = 0
	_room_entry = ANYWHERE
	_no_entry = false
	_room_more = []


## A click in the view while a room is laid out orders nothing: stairs go to the cell clicked; while that is one ordered or dug, not changed yet, a click on another such
## takes that one.
func _room_tap() -> void:
	var there := _check_room()
	if there.has("stairs") and not there.as_is:
		var mouse: Vector2 = main.get_viewport().get_mouse_position()
		main._update_hover(mouse)
		var on: Vector3i = main.hover.block if main.hover.get("hit", false) else there.low
		if on.x < there.low.x or on.x > there.high.x or on.z < there.low.z or on.z > there.high.z:
			stairs_click(mouse)
		return
	if there.is_empty() or not there.as_is or not main.hover.hit or main._open_planned(main.get_viewport().get_mouse_position()):
		return
	var at := Vector3i(main.hover.block.x, main.sim.view_level(), main.hover.block.z)
	if _open_ordered_at(at):
		return
	var other := _dug_room_at(at)
	if not there.has("stairs") and not other.is_empty() and other.low != there.low:
		_open_dug_room(other)
	elif there.has("stairs") and (at.x < there.low.x or at.x > there.high.x or at.z < there.low.z or at.z > there.high.z):
		# Beside stairs ordered already, which stay as they are: others are laid out there.
		main.cancel_drag("")
		stairs_click(main.get_viewport().get_mouse_position())


## Enter, or the section's button: orders the room laid out (TerrierSim.order_room), or says why not; it stays laid out then,
## to be made lower, say.
func room_click() -> void:
	var there := _check_room()
	if there.is_empty() or there.as_is:
		return
	if there.get("no_entry", false):  # the sim would give it one
		main._refuse(there.text)
		return
	var done: Dictionary = main.sim.order_stairs(_room.from, _room.levels, _room.turn, _room.get("id", -1)) if there.has("stairs") else main.sim.order_room(_room.from, _room.to, _room_tall(), _room_access, _room_at,
		_room.get("id", -1), _room_up, _room_more, _room_entry)
	if done.ok:
		_room = {}
		main._level_before = Vector2i(-1, -1)
		_look_back()
		main._tell(done.text)
		main._orders_changed()
	else:
		main._refuse(done.text)
	main._rehover()


## True while a room is laid out, its drag under way or done.
func _room_shown() -> bool:
	return not _room.is_empty() or (not main._drag.is_empty() and main._tools[main.sim.tool()].drag == "room")


func _set_room_height(height: int) -> void:
	_room_height = height
	_room_height = _room_tall()
	main._rehover()


## The rectangle of the floor laid out, its drag under way or done: from a corner to the other.
func _room_floor() -> Array[Vector3i]:
	var from: Vector3i = _room.get("from", main._drag.get("block", Vector3i.ZERO))
	var to: Vector3i = _room.to if _room.has("to") else main._drag_end()
	to.y = from.y
	return [from, to]


## How high it is: as last set, within what it can have.
func _room_tall() -> int:
	var ground := _room_floor()
	var allowed: Vector2i = main.sim.room_heights(ground[0], ground[1], _room_access)
	return clampi(_room_height, allowed.x, allowed.y)


## `hint` without what the card says in the planning view: its buttons name their keys.
func _beside_card(hint: String) -> String:
	if not _has_grips():
		return hint
	var rest := "   ".join(Array(hint.split("   ")).filter(func(part): return not part.begins_with("Enter:") and not part.begins_with("Esc:")))
	return rest.left(1).to_upper() + rest.substr(1)


## What to do next with the room laid out (`room`: _check_room).
func _room_hint(room: Dictionary) -> String:
	if room.has("stairs"):
		var act := "click: move them   Enter: %s   " % ("change them" if room.ordered >= 0 else "dig them" if room.laid.is_empty() else "build them") if room.ok else "Enter: go %d   " % room.tall if room.tall > 0 else ""
		return "PgUp / PgDn: how far   R: turn   %s" % ("Esc: close" if room.as_is else act + "Esc: drop them")
	var spiral := _room_access == "spiral"
	if _room.is_empty():
		return "2 × 2: a stairwell alone" if spiral and not room.well else "PgUp / PgDn: height"
	if room.as_is:
		return "%s, or choose another access" % ("pull its grips" if main.planning.on else "shape it in the section")
	if room.no_entry:
		return "Esc: drop it"
	if not room.ok:
		return "Enter: do it   Esc: drop it" if room.tall > 0 else "%sEsc: drop it" % ("" if room.dug else "drag it elsewhere   ")
	var order := "   %sEnter: %s   Esc: drop it" % ["" if room.dug else "drag: move it   ", "change it" if room.ordered >= 0 or room.dug else "dig it"]
	if not room.laid.is_empty():  # a long line already
		return order.strip_edges()
	if room.well:
		return "PgUp / PgDn: how far up" + order
	if spiral and room.ok:
		return "its stairs can be dragged" + order
	if not spiral and room.high.x - room.low.x == 1 and room.high.z - room.low.z == 1:
		return "Spiral, in the section: a stairwell alone" + order
	return "PgUp / PgDn: height" + order


## The room laid out, shaped in its section: its lowest and highest corner blocks.
func _pull_room(low: Vector3i, high: Vector3i) -> void:
	_room = {"from": low, "to": Vector3i(high.x, low.y, high.z), "id": _room.get("id", -1), "dug": _room.get("dug", false)}
	var ways: Array[Vector4i] = []
	for way in _room_more:  # each stays in its wall
		var at := _in_wall(Vector2i(way.x, way.y), low, high)
		if not ways.any(func(w): return w.x == at.x and w.y == at.y):
			ways.append(Vector4i(at.x, at.y, way.z, way.w))
	_room_more = ways
	_set_room_height(high.y - low.y + 1)


## What the room laid out would order (TerrierSim.check_room), asked again when it, the sim's tick or the
## orders change; empty when there is none.
func _check_room() -> Dictionary:
	if not _room_shown():
		_room_check = {}
		return {}
	if _room.has("levels"):
		var asked := [_room.from, _room.levels, _room.turn, _room.get("id", -1), main.sim.tick_count(), main._orders_stamp]
		if _room_check.get("key", []) != asked:
			_room_check = main.sim.check_stairs(asked[0], asked[1], asked[2], asked[3])
			_room_check.key = asked
			_room_check.dug = false
		return _room_check
	var ground := _room_floor()
	var from := ground[0]
	var to := ground[1]
	var tall := _room_tall()
	var key := [from, to, tall, _room_access, _room_at, _room_up, _room_more, _room_entry, _no_entry, main.sim.tick_count(), main._orders_stamp]
	if _room_check.get("key", []) != key:
		_room_check = main.sim.check_room(from, to, tall, _room_access, _room_at, _room.get("id", -1), _room_up, _room_more, _room_entry)
		if _room_check.more.is_empty() and not _room_more.is_empty():  # refused: shown where they were asked
			_room_check.more = _room_more.map(func(way): return _asked_way(way, _room_check.low, _room_check.high))
		_room_check.no_entry = false
		if _no_entry and _room_check.ok and not _room_check.entry.is_empty():
			_without_entry(_room_check)
		_room_check.key = key
		_room_check.dug = _room.get("dug", false)
	return _room_check
