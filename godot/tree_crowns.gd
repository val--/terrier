extends RefCounted
## The trees as they fall, and the crowns thinned before what they hide (`main.crowns`).

const Main := preload("res://main.gd")
const DigFeel := preload("res://dig_feel.gd")

## A felled tree's prop tips over this long (seconds), away from the dwarf who felled it or the
## open side across (TerrierSim.tree_fall), until its crown rests on the ground (Props.rest_angle);
## it lies there FELL_REST, its leaves come off (FELL_SHED), and its bare trunk is the logs, which
## roll to their pile (LOGS_ROLL, one LOGS_APART after the other, LOGS_HOP high). With no side open
## it sinks where it stands, as long (_fell_prop).
const FELL_TIME := 0.6
const FELL_REST := 0.1
const FELL_SHED := 0.5
const LOGS_ROLL := 0.4
const LOGS_APART := 0.08
const LOGS_HOP := 0.18
## A crown between the camera and a dwarf, an item or an order is thinned (tree.gdshader `thin`:
## this share of its pixels left out), so the player sees who works under it and what lies there:
## its leaves are on the line from the thing's middle to the camera (_crown_hides). A tree beside
## it stays whole. Looked for only where the crown's axis, from CROWN_FROM of the tree's height
## (where the crowns start) up to its middle (1.1 m under the top), passes within CROWN_REACH
## metres of the thing, across the view (no crown is wider). A dwarf is looked at by his head
## (DWARF_LOOK up), what a low tier hides first.
const CROWN_THIN := 0.6
const CROWN_REACH := 1.6
const CROWN_FROM := 0.5
const DWARF_LOOK := 0.68
## Crowns stand up towards the camera: the columns looked in for a point's are this far ahead of
## it along the view at rig.PITCH, less at a steeper angle (_crown_ahead).
const CROWN_AHEAD := 2.5
## _tree_squares' squares: this many columns a side.
const TREE_SQUARE := 8

var main: Main
## The standing trees' props, by their cell.
var _tree_props := {}
## The standing trees' props by square of TREE_SQUARE x TREE_SQUARE columns, each as [its column
## (x, z), the prop], for _thin_crowns.
var _tree_squares := {}
## The crowns thinned (_thin_crowns), those hiding an item or an order, and what that was found
## for: [items key, the view's direction]; emptied when the orders or the trees change.
var _thinned := {}
var _thin_static := {}
var _thin_key := []
## Whether the crowns wait for the next frame: the one a block is dug has enough to do.
var _thin_waits := false
## By still point (_still_points) in sight, the crowns hiding it from _thin_seen.
var _thin_points := {}
var _thin_seen := []
## Per dwarf view, the crowns hiding him and what that was found for: [the point looked at, the
## view's direction, the crowns]; emptied when the trees change.
var _thin_dwarves := {}
## Cells whose logs wait for their tree's fall to end before they show (_fell_prop).
var _falling := {}
## The logs rolling from where a felled tree's trunk lay to their pile (_roll_logs), by its cell:
## [the seconds since, the places along the trunk].
var _rolling := {}


func _init(of: Main) -> void:
	main = of


## How wide the crown of the tree `o` may be (its radius, metres) not to go through those of the other trees of `placed`.
func _tree_room(o: Dictionary, placed: Array) -> float:
	var room := INF
	for other in placed:
		if other.kind == "tree" and other.position != o.position:
			var way := Vector2(other.position.x - o.position.x, other.position.z - o.position.z)
			if maxf(absf(way.x), absf(way.y)) < Props.CROWN_FAR:
				room = minf(room, way.length() / 2.0)
	return room


## A felled tree's prop, the one standing on cell `at`, felled by `hit` (the breaking dig_hit;
## empty: unknown, it falls towards +z): it tips over from its foot away from that dwarf, or to
## the open side across (TerrierSim.tree_fall: never through terrain), faster and faster
## (FELL_TIME), until its crown rests on the ground (Props.rest_angle; meta "fall": that side
## times that angle, zero when it sinks in place), its crown raising dust where it lands
## (DigFeel.thud); it lies there FELL_REST, its leaves come off (FELL_SHED), and its trunk goes
## as its logs show in its place (_refresh_items), which roll to their pile (_roll_logs).
func _fell_prop(at: Vector3i, hit: Dictionary) -> void:
	var prop: Node3D = _tree_props.get(at)
	if prop == null:
		push_error("no tree prop at %s to fell" % at)
		return
	_tree_props.erase(at)
	if Props.is_birch(prop.get_meta("variant")):
		main.items.birch.felled(at, main.sim)
	var column := Vector2i(at.x, at.z)
	_tree_squares[column / TREE_SQUARE].erase([column, prop])
	_thin_key = []
	_thin_dwarves.clear()
	for hiding: Dictionary in _thin_points.values():
		hiding.erase(prop)
	prop.set_meta("felled", true)
	var away := Vector3.BACK
	var effects: DigFeel = null
	if not hit.is_empty():
		var from: Vector3 = main.dwarves[hit.dwarf].position
		var flat := Vector3(prop.position.x - from.x, 0.0, prop.position.z - from.z)
		if flat.length() > 1e-3:
			away = flat.normalized()
		effects = main.items._feel_of(main.dwarves[hit.dwarf])
	var height: int = prop.get_meta("height")
	var side := Vector3(main.sim.tree_fall(at, height, away))
	var angle := Props.rest_angle(prop.get_meta("variant"), height) if side != Vector3.ZERO else 0.0
	prop.set_meta("fall", side * angle)
	var axis := Vector3.UP.cross(side) if side != Vector3.ZERO else Vector3.RIGHT
	var standing := prop.basis
	_falling[at] = true
	main.items._items_key = []
	Props.falling(prop)
	main.sounds.tree_gives(prop.position)
	var fall := main.create_tween()
	if side == Vector3.ZERO:  # nowhere to fall: it sinks into its foot
		fall.tween_property(prop, "scale", Vector3(1.0, 0.01, 1.0), FELL_TIME).set_trans(
			Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	else:
		fall.tween_method(func(a: float): prop.basis = Basis(axis, a) * standing, 0.0, angle,
			FELL_TIME).set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	var crown := prop.position + side * Props.crown_reach(prop.get_meta("variant"), height, angle) + Vector3.UP * 0.15
	if side != Vector3.ZERO:
		fall.tween_callback(main.sounds.tree_lands.bind(crown))
	if effects != null:
		fall.tween_callback(effects.thud.bind(crown, hit.top_color))
	fall.tween_interval(FELL_REST)
	if side != Vector3.ZERO:
		fall.tween_method(Props.shed.bind(prop), 0.0, 1.0, FELL_SHED)
	fall.tween_callback(func():
		if side != Vector3.ZERO and not main.view_2d:
			_rolling[at] = [0.0, _trunk_logs(prop)]
		prop.queue_free()
		_falling.erase(at)
		main.items._items_key = []
		if not main.view_2d:  # now: the trunk is gone before the next frame is drawn
			main.items._refresh_items()
			_roll_logs(0.0))


## Where the logs of the felled `prop` lie at first: along its trunk, end to end.
func _trunk_logs(prop: Node3D) -> Array:
	var many: int = main.sim.logs_per_tree()
	var part := Props.trunk_length(prop.get_meta("variant"), prop.get_meta("height")) / many
	return range(many).map(func(i: int):
		return prop.transform * Transform3D(Basis(), Vector3.UP * part * (i + 0.5)))


## Moves the logs of the trees just felled from their trunk's place to their pile's, by `delta`
## seconds.
func _roll_logs(delta: float) -> void:
	for at: Vector3i in _rolling.keys():
		var clock: float = _rolling[at][0] + delta
		_rolling[at][0] = clock
		var from: Array = _rolling[at][1]
		var k := 0
		for shape in main.items._logs:
			var shown := shape.multimesh
			for n in shown.instance_count:
				if Vector3i(main.items._item_feet[shown][n].floor()) != at or k >= from.size():
					continue
				var t := smoothstep(0.0, 1.0, (clock - LOGS_APART * k) / LOGS_ROLL)
				var place: Transform3D = main.items._item_places[shown][n]
				var start: Transform3D = from[k]
				if start.basis.y.dot(place.basis.y) < 0.0:  # a log has no head: turned the short way
					start.basis = start.basis * Basis(Vector3.RIGHT, PI)
				var now := start.interpolate_with(place, t)
				now.origin.y += LOGS_HOP * 4.0 * t * (1.0 - t)
				shown.set_instance_transform(n, now)
				k += 1
		if clock > LOGS_ROLL + LOGS_APART * from.size():
			_rolling.erase(at)
			main.items._items_key = []  # their pile's shade, now that they lie there


## Thins the crowns between the camera and a dwarf, an item or an order in sight (CROWN_THIN), and draws
## the others whole; those hiding an item or an order are found when it comes in sight or the view
## turns, those hiding a dwarf when he moves or the view turns.
func _thin_crowns() -> void:
	var toward := main.camera.global_basis.z
	# From where the camera is, by metres: moved, it sees past other crowns.
	var seen := [toward.snapped(Vector3.ONE * 0.01), main.camera.global_position.snapped(Vector3.ONE * 2.0)]
	var key := [main.items._items_key, seen, main.planning.on, main.modelled()]
	# `_hover_terrain` is the last frame's until the hover is looked at, after this.
	_thin_waits = not _thin_waits and key != _thin_key and seen == _thin_seen and main.sim.terrain_version() != main._hover_terrain
	if key != _thin_key and not _thin_waits:
		_thin_key = key
		if key[1] != _thin_seen:
			_thin_seen = key[1]
			_thin_points = {}
		var points := {}
		_thin_static = {}
		for p: Vector3 in _still_points():
			if not main.world.is_out_of_sight(p):
				points[p] = _thin_points[p] if _thin_points.has(p) else _crowns_hiding([p])
				_thin_static.merge(points[p])
		_thin_points = points
	var thin := {}
	for view in main.dwarves:
		if not view.visible or main.world.is_out_of_sight(view.position):
			continue
		var at := view.position + Vector3.UP * DWARF_LOOK
		var kept: Array = _thin_dwarves.get(view, [])
		if kept.is_empty() or kept[0] != at or kept[1] != seen:
			kept = [at, seen, _crowns_hiding([at])]
			_thin_dwarves[view] = kept
		thin.merge(kept[2])
	thin.merge(_thin_static)
	for prop in _thinned.keys() + thin.keys():
		if is_instance_valid(prop) and _thinned.has(prop) != thin.has(prop):
			for part in prop.get_children().slice(1):  # its crown, over its trunk
				part.set_instance_shader_parameter("thin", CROWN_THIN if thin.has(prop) else 0.0)
	_thinned = thin


## Where a crown must not hide an item or an order: each stone and log, the middle of each crate
## of rations, each marker's. None in the planning view: a thousand of them, looked at each time the view turned, took most of the frame.
func _still_points() -> Array:
	if main.planning.on or main.modelled():  # what stands before the pit is left out whole (planning.gd), and the model has no trees
		return []
	var points := main.items._strewn_stones(main.sim.stockpile_tiles()) + Array(main.sim.item_pebbles("log"))
	var crates := {}
	for p: Vector3 in main.sim.item_pebbles("ration"):
		crates[Vector3(floorf(p.x) + 0.5, p.y, floorf(p.z) + 0.5)] = true
	points = (points + crates.keys()).map(func(p: Vector3): return p + Vector3.UP * 0.1)
	for marker in main.markers._markers.values():
		points.append(Vector3(marker.get_meta("block")) + Vector3.ONE * 0.5)
	return points


## The standing trees whose crown hides one of `points` from the camera
## (_crown_hides), as keys: those in the squares of _tree_squares under each point's columns.
func _crowns_hiding(points: Array) -> Dictionary:
	var out := {}
	for p: Vector3 in points:
		var toward := (main.camera.global_position - p).normalized()
		var ahead := _crown_ahead(toward)
		var up_across := Vector3.UP - toward * toward.y
		var from := _crown_columns(p, ahead)
		var low := Vector2i((Vector2(from) / TREE_SQUARE).floor())
		var high := Vector2i((Vector2(from + Vector2i(8, 8)) / TREE_SQUARE).floor())
		for x in range(low.x, high.x + 1):
			for z in range(low.y, high.y + 1):
				for entry: Array in _tree_squares.get(Vector2i(x, z), []):
					var c: Vector2i = entry[0]
					if c.x >= from.x and c.y >= from.y and c.x < from.x + 9 and c.y < from.y + 9 \
							and _crown_hides(entry[1], p, toward, up_across):
						out[entry[1]] = true
	return out


## CROWN_AHEAD from a camera looking along -`toward`: as far as a crown leans over the ground on
## screen, nothing from above.
func _crown_ahead(toward: Vector3) -> Vector2:
	return Vector2(toward.x, toward.z) / toward.y * CROWN_AHEAD * tan(deg_to_rad(-main.rig.PITCH))


## The first corner of the 9 x 9 columns whose trees' crowns can hide point `p` (they stand up
## towards the camera: `ahead`, CROWN_AHEAD along the view).
func _crown_columns(p: Vector3, ahead: Vector2) -> Vector2i:
	return Vector2i((Vector2(p.x, p.z) + ahead).floor()) - Vector2i(4, 4)


## Whether the crown of the tree `prop` hides `p` from a camera looking along -`toward`
## (`up_across`, the crown's axis across the view): the line from `p` to the camera meets its
## leaves. Only a crown near that line is looked at so closely (CROWN_REACH).
func _crown_hides(prop: Node3D, p: Vector3, toward: Vector3, up_across: Vector3) -> bool:
	var height: float = prop.get_meta("height")
	var low := CROWN_FROM * height
	var d: Vector3 = prop.position + Vector3.UP * low - p
	var across := d - toward * d.dot(toward)
	# The point of the axis nearest the view line through p, across the view.
	# From above the axis is a point on screen.
	var length := up_across.length_squared()
	var s := 0.0 if length < 1e-6 else clampf(-across.dot(up_across) / length, 0.0,
		maxf(height - 1.1 - low, 0.0))
	var along := (d + Vector3.UP * s).dot(toward)
	return along > 0.0 and (across + up_across * s).length() < CROWN_REACH \
		and Props.crown_meets(prop, p, toward)
