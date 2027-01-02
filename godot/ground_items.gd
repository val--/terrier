extends RefCounted
## What lies on the ground and what the dwarves carry of it: stones, logs, crates, the stockpile's floor and rails (`main.items`).

const Main := preload("res://main.gd")
const DwarfView := preload("res://dwarf_view.gd")
const BirchLogs := preload("res://birch_logs.gd")
const DigFeel := preload("res://dig_feel.gd")
const DwarfEye := preload("res://dwarf_eye.gd")
const XRay := preload("res://xray.gd")

## A log in 3D (Props.LOGS), about as thick as a tree's trunk and two thirds of a block long at
## most, lying on the floor (_refresh_items).
const LOG_RADIUS := 0.1
## Where the logs of a cell lie, in the order they come, in log radii from the cell's centre:
## across the pile, and up. Two lie side by side, five make a pile of three with two on top, all
## inside the cell whichever way the pile is turned.
const LOG_PILE: Array[Vector2] = [Vector2(0, 0), Vector2(-2.05, 0), Vector2(2.05, 0),
	Vector2(-1.03, 1.78), Vector2(1.03, 1.78)]
## A stockpile in 3D: its floor is trodden, what is left of its colour on grass and on bare ground (stockpile.gdshader),
## and logs lie end to end round the whole, but along a wall: how thick, their middle how high and how far in from the edge of a cell,
## and how much longer than it, so that they cross at the corners.
const TRODDEN_GRASS := Color(1.0, 0.77, 0.80)
const TRODDEN_GROUND := Color(0.90, 0.80, 0.70)
const RAIL_RADIUS := 0.052
const RAIL_UP := 0.03
const RAIL_IN := 0.07
const RAIL_LENGTH := 1.02
## What is put down grows to its size in so many seconds; it lies at most so far from him.
const PUT_GROWS := 0.25
const PUT_NEAR := 1.6
## How wide the dark under a stone, a crate and a pile of logs is (metres; _ground_items), and how dark.
const STONE_DARK := 0.52
const CRATE_DARK := 1.4
const PILE_DARK := 1.45
## Its share in the sun, whose shadow falls behind them.
const DARK_IN_SUN := 0.9
## How far off its cell's middle, at least and at most, what stones lie there loose are (metres), towards one of its
## corners, give or take STREWN_ASIDE (radians): in the middle he who stands or walks there had them through his boots.
const STREWN := [0.38, 0.43]
const STREWN_ASIDE := 0.2
## Game seconds from one lighting of the items to the next (_light_items).
const RELIGHT_EVERY := 0.06

var main: Main
## Items in 3D: a stone or a log per item (TerrierSim.item_pebbles), a crate per cell of rations, by how many; a multimesh per shape (_item_views); the
## stockpile's tiles (TerrierSim.stockpile_tiles), and what they were last built for: [items
## version, level cut, level].
var _pebbles: Array[MultiMeshInstance3D] = []
## The stones, crates and logs the level cut or the planning view hides from the player, for the eyes of the dwarf looked from alone.
var _eye_pebbles: Array[MultiMeshInstance3D] = []
var _eye_rations: Array[MultiMeshInstance3D] = []
var _eye_logs: Array[MultiMeshInstance3D] = []
## By cell, where the stones that lie loose on its floor are drawn (DwarfView.stones).
var _loose_stones := {}
## By cell, how its crate is drawn (DwarfView.crates).
var _crates := {}
## The cells whose middle a pile takes: stacked stones, logs, a crate (DwarfView.piles).
var _piles := {}
## By dwarf index, the pebble he holds while he carries a stone.
var _carried: Array[MeshInstance3D] = []
## Logs in 3D, as the pebbles, and by dwarf index the log he holds while he carries one.
var _logs: Array[MultiMeshInstance3D] = []
## Which logs are birch (birch_logs.gd), and the first of `_logs` that draws one: after the brown ones, as many.
var birch: BirchLogs
var _birch_from := 0
var _rations: Array[MultiMeshInstance3D] = []
## The loaf of a carried ration.
var _loaf: Mesh
var _berries: Mesh
var _carried_logs: Array[MeshInstance3D] = []
var _tiles: MultiMeshInstance3D
## The logs round it, by shape.
var _rails: Array[MultiMeshInstance3D] = []
## And by cell, the two ends of each, seen from above (DwarfView.rails).
var _rail_ends := {}
var _items_key := []
## Where the items lie, by the MultiMesh that draws them (_show_items), and the seconds till the lamps, which
## move, light them anew (_light_items).
var _item_feet := {}
## And their places, by the same.
var _item_places := {}
var _relight_in := 0.0
var _lit_by_night := false
var _dark: MultiMeshInstance3D  # under them (_ground_items)
## What was just put down, growing: [its MultiMesh, its place, how far on it is] (`_grow_landed`).
var _landed: Array = []


func _init(of: Main) -> void:
	main = of


## The dig effects of the dwarf shown by `view` (add_dwarf_views gives each his own).
func _feel_of(view: DwarfView) -> DigFeel:
	for node in main.get_children():
		if node is DigFeel and node.dwarf == view:
			return node as DigFeel
	return null


## The one of `shapes` (an item's: _pebbles, _logs) dwarf `index` carries.
func _shape_for(shapes: Array[MultiMeshInstance3D], index: int) -> Mesh:
	return shapes[index % shapes.size()].multimesh.mesh


## The same of a log, birch or not.
func _log_for(index: int) -> Mesh:
	return _logs[index % _birch_from + (_birch_from if birch.carried.has(index) else 0)].multimesh.mesh


## The crates and logs that `under_cut` leaves out, for the eyes of the dwarf looked from: as `_refresh_items` lays them.
func _show_unseen(under_cut: Callable) -> void:
	var hidden := func(p: Vector3) -> bool: return not under_cut.call(p)
	var crates := _crates_of(Array(main.sim.item_pebbles("ration")).filter(hidden))
	var feet := crates.values().map(func(c: Array): return c[0])
	_show_items(_eye_rations, feet, feet.map(_crate_place),
		crates.values().map(func(c: Array): return mini(c[1], _eye_rations.size()) - 1))
	feet = Array(main.sim.item_pebbles("log")).filter(func(p: Vector3): return hidden.call(p) and not main.crowns._falling.has(Vector3i(p.floor())))
	var many := {}
	var places := []
	for foot: Vector3 in feet:
		var cell := Vector3i(foot.floor())
		many[cell] = many.get(cell, -1) + 1
		places.append(_log_place(cell, foot.y, many[cell]))
	_show_items(_eye_logs, feet, places, feet.map(func(p: Vector3): return posmod(roundi(17.0 * p.x + 29.0 * p.z), _birch_from)))


## The crates the rations at `points` lie in, by cell: [the crate's foot, how many rations].
func _crates_of(points: Array) -> Dictionary:
	var crates := {}
	for p: Vector3 in points:
		var cell := Vector3i(p.floor())
		var crate: Array = crates.get_or_add(cell, [Vector3(cell.x + 0.5, p.y, cell.z + 0.5), 0])
		crate[1] += 1
	return crates


## Where the crate of the cell around `p` lies, its foot at that height: along a side of the cell, a little askew.
func _crate_place(p: Vector3) -> Transform3D:
	var askew := fposmod(3.1 * p.x + 5.3 * p.z, 1.0) - 0.5
	var side := PI / 2.0 * ((int(p.x) + int(p.z)) & 1)
	return Transform3D(Basis(Vector3.UP, side + 0.4 * askew), p)


## How the logs of a pile on `cell` are turned, along its x.
func _pile_turn(cell: Vector3i) -> Basis:
	var askew := fposmod(3.1 * cell.x + 5.3 * cell.z, 1.0) - 0.5
	return Basis(Vector3.UP, PI / 2.0 * ((cell.x + cell.z) & 1) + 0.3 * askew)


## Where the `nth` log of the pile on `cell` lies, its floor at `y`: on its side, along the pile's x; the logs side by side along its z.
func _log_place(cell: Vector3i, y: float, nth: int) -> Transform3D:
	var turn := _pile_turn(cell)
	var slot: Vector2 = LOG_PILE[nth % LOG_PILE.size()] * LOG_RADIUS
	return Transform3D(turn * Basis(Vector3.FORWARD, PI / 2.0), Vector3(cell.x + 0.5, y, cell.z + 0.5) + turn * Vector3(0, LOG_RADIUS + slot.y, slot.x))


## A multimesh for each shape of an item's model (Props.item_shapes), empty.
func _item_views(path: String, through := true, pale := false) -> Array[MultiMeshInstance3D]:
	var material := Props.rock_material()
	if through:  # seen through terrain, the carried ones too
		XRay.apply(material, XRay.stone_pass)
	var views: Array[MultiMeshInstance3D] = []
	for shape in Props.item_shapes(path, material, pale):
		var view := MultiMeshInstance3D.new()
		view.multimesh = MultiMesh.new()
		view.multimesh.transform_format = MultiMesh.TRANSFORM_3D
		view.multimesh.use_colors = true  # the depth fade (_refresh_items)
		view.multimesh.mesh = shape
		view.layers = DwarfEye.BOTH
		main.add_child(view)
		views.append(view)
	return views


## Shows the items lying at `feet`, each as one of `shapes` (its index in `picks`; none given: by
## where it lies), at its transform in `places`, darkened as the ground there, to a point (TerrierView.figure_fade_at).
func _show_items(shapes: Array[MultiMeshInstance3D], feet: Array, places: Array, picks := []) -> void:
	var put_down := _put_down() if shapes == _pebbles or shapes == _logs else []
	var by_shape := shapes.map(func(_shape): return [])
	for i in feet.size():
		var pick: int = roundi(17.0 * feet[i].x + 29.0 * feet[i].z) if picks.is_empty() else picks[i]
		by_shape[posmod(pick, shapes.size())].append(i)
	for k in shapes.size():
		var shown := shapes[k].multimesh
		var before: PackedVector3Array = _item_feet.get(shown, PackedVector3Array()) if not put_down.is_empty() else PackedVector3Array()
		shown.instance_count = by_shape[k].size()
		_item_feet[shown] = PackedVector3Array(by_shape[k].map(func(i): return feet[i]))
		_item_places[shown] = by_shape[k].map(func(i): return places[i])
		for n in by_shape[k].size():
			var i: int = by_shape[k][n]
			shown.set_instance_transform(n, places[i])
			if put_down.any(func(at: Vector3) -> bool: return at.distance_to(feet[i]) < PUT_NEAR) and not before.has(feet[i]):
				_landed.append([shown, places[i], 0.0])
		main.world.light_items(shown, _item_feet[shown])


## Where the dwarves are who had something in their hands the frame before and no longer have.
func _put_down() -> Array:
	return main.dwarves.filter(func(v): return v._gestures != null and not v._gestures.carries.is_empty() and main.sim.dwarf_carrying(v.index).is_empty()) \
		.map(func(v): return v.position)


## What was just put down grows from its size in his hands to its own, on its foot.
func _grow_landed(delta: float) -> void:
	for one: Array in _landed:
		one[2] += delta / PUT_GROWS
		var shown: MultiMesh = one[0]
		var place: Transform3D = one[1]
		var n: int = _item_places[shown].find(place)
		if n < 0:  # taken again
			one[2] = 1.0
			continue
		var size := lerpf(DwarfView.SIZE, 1.0, smoothstep(0.0, 1.0, one[2]))
		var foot := Vector3(place.origin.x, _item_feet[shown][n].y, place.origin.z)
		shown.set_instance_transform(n, Transform3D(place.basis * size, foot.lerp(place.origin, size)))
	_landed = _landed.filter(func(one: Array) -> bool: return one[2] < 1.0)


## Puts a carried item of `kind` in the dwarf's hands (DwarfView.hold_point, where his carry pose
## holds it), or at `fallback` on the placeholder dwarf, which has no hands.
func _hang_carried(view: DwarfView, kind: String, item: Node3D, fallback: Vector3) -> void:
	var hold := view.hold_point(kind)
	if hold == null:
		item.position = fallback
		hold = view
	hold.add_child(item)


## The items are lit anew every RELIGHT_EVERY, by the hour, and by the lamps when these are on.
func _light_items(delta: float) -> void:
	_relight_in -= delta
	if _relight_in <= 0.0 and (main._level_cut() or main.world.night() > 0.0 or _lit_by_night):
		_lit_by_night = main.world.night() > 0.0
		_relight_in = RELIGHT_EVERY
		for shown: MultiMesh in _item_feet:
			if not _item_feet[shown].is_empty():
				main.world.light_items(shown, _item_feet[shown])


## The pebbles, crates and logs of the items on the ground and the stockpile's tiles, rebuilt when the items, the
## stockpile or the level cut change (or a tree's fall ends); those above the cut are left out, and
## the logs of a tree still falling. Each pebble of a shape and turned its own way, by where it lies; the logs of
## a cell piled on its centre (LOG_PILE), the pile along a side of the cell, a little askew.
func _refresh_items() -> void:
	var walls_of: int = main.sim.terrain_version() if _tiles.multimesh.instance_count > 0 else -1  # the stockpile's
	var storey: Array = [main.planning.lidded, main.planning.storey.y] if main.planning.on else []
	var key := [main.sim.items_version(), birch.version, main._level_cut(), main.modelled(), storey, main.sim.view_level(), main.world.low_walls(), main._roofs, walls_of, main._eye_on]
	if key == _items_key:
		return
	_items_key = key
	var cut := main._level_cut()
	var under_cut := func(p: Vector3): return main.planning.shows(p) if main.planning.on else not cut or main.world.cut_keeps(p.y)
	var drawn := func(p: Vector3): return Vector3(p.x, main.world.drawn_height(p.y), p.z)
	# On its foot, `height` tall, turned its own way.
	var standing := func(p: Vector3, height: float, by: Vector2):
		var turn := Basis(Vector3.UP, fposmod(by.x * p.x + by.y * p.z, TAU))
		return Transform3D(turn, drawn.call(p) + Vector3(0, height / 2.0, 0))
	var tiles := main.sim.stockpile_tiles()
	var strewn := _strewn_stones(tiles)
	var feet := strewn.filter(under_cut)
	if main.planning.on:  # those that lie about hid the rooms' floors
		var kept := {}
		for at: Vector3 in tiles:
			kept[Vector3i(at.floor())] = true
		feet = feet.filter(func(p: Vector3): return kept.has(Vector3i(p.floor())))
	_show_items(_pebbles, feet, feet.map(standing.bind(Props.STONE_HEIGHT, Vector2(3.1, 5.3))))
	var unseen := []
	if main._eye_on:
		var seen := {}
		for p: Vector3 in feet:
			seen[p] = true
		unseen = strewn.filter(func(p: Vector3): return not seen.has(p))
	_show_items(_eye_pebbles, unseen, unseen.map(standing.bind(Props.STONE_HEIGHT, Vector2(3.1, 5.3))))
	var stones := feet
	_loose_stones = {}
	for p: Vector3 in feet:
		var cell := Vector3i(p.floor())
		if p.y - cell.y < 0.05 and main.sim.ramp_at(cell) == Vector3i.ZERO:
			_loose_stones.get_or_add(cell, []).append(drawn.call(p))
	for at: Vector3 in tiles:
		_loose_stones.erase(Vector3i(at.floor()))
	_piles = {}
	for p: Vector3 in stones:
		if not _loose_stones.has(Vector3i(p.floor())):
			_piles[Vector3i(p.floor())] = true
	# The rations of a cell in one crate, as full as they are many, along a side of the cell, a
	# little askew.
	var crates := _crates_of(Array(main.sim.item_pebbles("ration")).filter(under_cut))
	feet = crates.values().map(func(c: Array): return c[0])
	var laid := feet.map(func(p: Vector3):
		return Transform3D(_crate_place(p).basis, drawn.call(p)))
	_crates = {}
	for i in feet.size():
		_crates[Vector3i(feet[i].floor())] = laid[i]
		_piles[Vector3i(feet[i].floor())] = true
	_show_items(_rations, feet, laid,
		crates.values().map(func(c: Array): return mini(c[1], _rations.size()) - 1))
	if main._eye_on:
		_show_unseen(under_cut)
	else:
		for views in [_eye_rations, _eye_logs]:
			_show_items(views, [], [])
	feet = Array(main.sim.item_pebbles("log")).filter(func(p: Vector3):
		return under_cut.call(p) and not main.crowns._falling.has(Vector3i(p.floor())))
	var places := []
	var piles := {}  # by cell: [logs so far, the pile's floor centre]
	for foot in feet:
		var cell := Vector3i(foot.floor())
		if not piles.has(cell):
			_piles[cell] = true
			piles[cell] = [0, Vector3(cell.x + 0.5, drawn.call(foot).y, cell.z + 0.5)]
		var pile: Array = piles[cell]
		places.append(_log_place(cell, pile[1].y, pile[0]))
		pile[0] += 1
	var picks := []
	var nth := {}
	for foot: Vector3 in feet:
		var cell := Vector3i(foot.floor())
		nth[cell] = nth.get(cell, -1) + 1
		var pale: bool = birch.pile(cell, piles[cell][0])[nth[cell]]
		picks.append(posmod(roundi(17.0 * foot.x + 29.0 * foot.z), _birch_from) + (_birch_from if pale else 0))
	_show_items(_logs, feet, places, picks)
	_ground_items(stones, crates.values().map(func(c: Array): return c[0]), piles.keys().filter(func(cell: Vector3i):
		return not main.crowns._rolling.has(cell)).map(func(cell: Vector3i): return piles[cell][1]), drawn)
	var floors := []
	var walled := {}  # the sides of a cell a wall bounds: no log there, it lay half in the rock
	var walls := main.sim.stockpile_walls()
	for i in tiles.size():
		if under_cut.call(tiles[i]):
			floors.append(tiles[i])
			walled[tiles[i]] = walls[i]
	_tiles.multimesh.instance_count = floors.size()
	var held := {}
	var rails := []  # each: its floor's point, the way out
	_rail_ends = {}
	for at: Vector3 in floors:
		held[Vector3i(at.floor())] = true
	for i in floors.size():
		var cell := Vector3i(floors[i].floor())
		_tiles.multimesh.set_instance_color(i, TRODDEN_GRASS if main.sim.is_grass_floor(cell + Vector3i.DOWN) else TRODDEN_GROUND)
		var edge := []
		for way: Vector3i in [Vector3i.LEFT, Vector3i.RIGHT, Vector3i.FORWARD, Vector3i.BACK]:
			var ends: bool = not held.has(cell + way) and not walled[floors[i]] >> edge.size() & 1
			edge.append(1.0 if ends else 0.0)
			if ends:
				var middle: Vector3 = floors[i] + Vector3(way) * (0.5 - RAIL_IN)
				rails.append([middle, way])
				var half := Vector2(way.z, way.x) * 0.5
				_rail_ends.get_or_add(cell, []).append([Vector2(middle.x, middle.z) - half, Vector2(middle.x, middle.z) + half])
		_tiles.multimesh.set_instance_custom_data(i, Color(edge[0], edge[1], edge[2], edge[3]))
	var pick := func(rail: Array): return posmod(hash(rail[0]), _rails.size())
	_show_items(_rails, rails.map(func(rail: Array): return rail[0]), rails.map(func(rail: Array):
		var at: Vector3 = rail[0]
		var length := _rails[pick.call(rail)].multimesh.mesh.get_aabb().size.y
		var toss := fposmod(3.1 * at.x + 5.3 * at.z, 1.0)
		var along := Vector3.UP.cross(Vector3(rail[1])) * (1.0 if toss < 0.5 else -1.0)
		var turn := Basis(Vector3.UP, 0.05 * (toss - 0.5)) * Basis(Quaternion(Vector3.UP, along))
		var thick := RAIL_RADIUS / LOG_RADIUS * lerpf(0.9, 1.1, fposmod(7.0 * toss, 1.0))
		var shape := Basis.from_scale(Vector3(thick, RAIL_LENGTH / length, thick))
		return Transform3D(turn * shape, drawn.call(at) + Vector3(0, RAIL_UP, 0))), rails.map(pick))
	floors = floors.map(drawn)
	for i in floors.size():
		_tiles.multimesh.set_instance_transform(i, Transform3D(Basis(), floors[i] + Vector3(0, 0.012, 0)))


## The stones' feet (TerrierSim.item_pebbles), those that lie loose on a flat floor moved to a corner of their cell,
## a cell's together, by where it is: one alone right there, a pile with its narrow side out. `tiles`: the stockpile's (TerrierSim.stockpile_tiles),
## where they stay as they are.
func _strewn_stones(tiles: PackedVector3Array) -> Array:
	var stacked := {}
	for at: Vector3 in tiles:
		stacked[Vector3i(at.floor())] = true
	var all := Array(main.sim.item_pebbles("stone"))
	var many := {}
	for p: Vector3 in all:
		many[Vector3i(p.floor())] = many.get(Vector3i(p.floor()), 0) + 1
	return all.map(func(p: Vector3):
		var cell := Vector3i(p.floor())
		if stacked.has(cell) or main.sim.ramp_at(cell) != Vector3i.ZERO:
			return p
		var toss := hash(cell)
		var middle := Vector3(cell.x + 0.5, p.y, cell.z + 0.5)
		var turn := Basis(Vector3.UP, PI / 4.0 + PI / 2.0 * (toss & 3) + STREWN_ASIDE * ((toss >> 2 & 255) / 127.5 - 1.0))
		var in_pile := p - middle if many[cell] > 1 else Vector3.ZERO
		return middle + turn * (in_pile + Vector3(0, 0, lerpf(STREWN[0], STREWN[1], (toss >> 10 & 255) / 255.0))))


## The dark under what lies about, without which it seemed to float: a soft disc under each stone (at `stones`),
## crate and pile of logs, none on a ramp, which it would cut. `drawn`: where a point is drawn.
func _ground_items(stones: Array, crates: Array, piles: Array, drawn: Callable) -> void:
	var discs := []
	var shares := []
	for lot in [[stones, STONE_DARK], [crates, CRATE_DARK], [piles, PILE_DARK]]:
		for p: Vector3 in lot[0]:
			var covered: bool = main.sim.surface_level(p.x, p.z) > p.y + 1.0
			if covered and not main._level_cut() and not main.modelled() or main.sim.ramp_at(Vector3i(p.floor())) != Vector3i.ZERO:
				continue
			shares.append(1.0 if covered else DARK_IN_SUN)
			discs.append(Transform3D(Basis.from_scale(Vector3(lot[1], 1.0, lot[1])), drawn.call(p) + Vector3(0, 0.008, 0)))
	_dark.multimesh.instance_count = discs.size()
	for i in discs.size():
		_dark.multimesh.set_instance_transform(i, discs[i])
		_dark.multimesh.set_instance_color(i, Color(1, 1, 1, shares[i]))
