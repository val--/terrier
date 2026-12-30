extends RefCounted
## Which logs are birch, for the 3D view: the simulation knows only logs. Followed from the birch they come from, on the ground,
## into a dwarf's hands and to the stockpile, and kept beside the save (`<save>.birch.json`) as the dwarves' looks are.

## The logs of the cells that hold a birch's, lowest first: cell -> [is it birch]. The last one goes first.
var cells := {}
## The dwarves who carry a birch's, by index: index -> true.
var carried := {}
## Changes with `cells`.
var version := 0
## Where it is kept; empty: it is not.
var path := ""
var _held := {}  # the dwarves who carried a log when last seen: index -> true
var _items := -1
var _counts := {}  # how many logs lie in each cell


## `deeper`: so many levels were put under the world since it was saved (TerrierSim.deepen).
func _init(save_path: String, sim: TerrierSim, deeper := 0) -> void:
	path = save_path + ".birch.json" if not save_path.is_empty() else ""
	if path.is_empty() or not FileAccess.file_exists(path):
		return
	var kept: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if not kept is Dictionary or int(kept.get("seed", -1)) != sim.seed:
		return
	for row: Array in kept.get("cells", []):
		cells[Vector3i(row[0], row[1] + deeper, row[2])] = Array(row[3])
	for index in kept.get("carried", []):
		if index < sim.dwarf_count() and sim.dwarf_carrying(index) == "log":
			carried[int(index)] = true
	for index in sim.dwarf_count():
		if sim.dwarf_carrying(index) == "log":
			_held[index] = true


## Written with the save.
func keep(sim: TerrierSim) -> void:
	if path.is_empty():
		return
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		push_warning("birch logs: %s cannot be written" % path)
		return
	file.store_string(JSON.stringify({"seed": sim.seed, "carried": carried.keys(),
		"cells": cells.keys().map(func(c: Vector3i): return [c.x, c.y, c.z, cells[c]])}))


## A birch fell on `cell`: the logs there are its own.
func felled(cell: Vector3i, sim: TerrierSim) -> void:
	_count(sim)
	var pile := []
	pile.resize(_counts.get(cell, 0))
	pile.fill(true)
	if not pile.is_empty():
		cells[cell] = pile
		version += 1


## Every frame, after the simulation's: what was picked up, put down or fell since.
func follow(sim: TerrierSim) -> void:
	if sim.items_version() == _items:
		return
	var before := _counts
	_count(sim)
	for index in sim.dwarf_count():
		var holds := sim.dwarf_carrying(index) == "log"
		if holds == _held.has(index):
			continue
		var at := _changed(sim.dwarf_cell(index), before, -1 if holds else 1)
		if holds:
			_held[index] = true
			if cells.has(at) and cells[at].pop_back():
				carried[index] = true
			before[at] = before.get(at, 0) - 1
		else:
			_held.erase(index)
			var birch := carried.erase(index)
			if birch or cells.has(at):
				_fit(at, before.get(at, 0))
				cells[at].append(birch)
			before[at] = before.get(at, 0) + 1
	# What a dig let fall lies lower now; what else went, went from the top.
	for cell: Vector3i in cells.keys():
		if not _counts.has(cell):
			for down in range(1, 5):
				var under := cell + Vector3i.DOWN * down
				if _counts.has(under) and not cells.has(under):
					cells[under] = cells[cell]
					_fit(under, _counts[under])
					break
		_fit(cell, _counts.get(cell, 0))
		if not cells[cell].has(true):
			cells.erase(cell)
	version += 1


## Makes the pile known in `cell` `n` logs high, those not known brown.
func _fit(cell: Vector3i, n: int) -> void:
	var pile_there: Array = cells.get_or_add(cell, [])
	while pile_there.size() < n:
		pile_there.append(false)
	pile_there.resize(n)


## How the logs of `cell` lie, `n` of them.
func pile(cell: Vector3i, n: int) -> Array:
	var known: Array = cells.get(cell, [])
	return range(n).map(func(i: int): return i < known.size() and known[i])


func _count(sim: TerrierSim) -> void:
	_items = sim.items_version()
	_counts = {}
	for p in sim.item_pebbles("log"):
		var cell := Vector3i(p.floor())
		_counts[cell] = _counts.get(cell, 0) + 1


## The cell on or beside `near` whose logs went the way of `by` since `before`; none: `near`.
func _changed(near: Vector3i, before: Dictionary, by: int) -> Vector3i:
	for off: Vector3i in [Vector3i.ZERO, Vector3i.LEFT, Vector3i.RIGHT, Vector3i.FORWARD, Vector3i.BACK, Vector3i.DOWN, Vector3i.UP]:
		if (_counts.get(near + off, 0) - before.get(near + off, 0)) * by > 0:
			return near + off
	return near
