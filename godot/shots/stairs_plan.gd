extends "res://shots/planning.gd"
## Shots 123 (`--stairs-plan-only`, in no other run): the stairs tool in the planning view, by the fort of fort.gd: it opens with the tool on the
## level shown, a click in a room dug starts stairs on its floor whatever the level shown (123a), their end is pulled down and up (123b, 123c), all
## of them up (123d), turned by the pill, moved with the mouse; from the grass down into a room, it is told (123e); ordered (123f).
## Their card leads them up to the surface (123h), drops them, orders them and cancels them, with the mouse (123g). The room tool and
## the stairs tool keep the view from one to the other. Fails unless each does what it says.


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("stairs plan shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("stairs plan shots: the fort is not dug")
	Engine.time_scale = 1.0
	kit.settle_effects()
	main.markers._refresh_markers()
	main.plan_rooms = true
	main.set_level_cut(true)
	main.sim.set_view_level(main.sim.dwarf_cell(0).y)
	main._on_level_changed()
	return await _comes_with_it() and await _from_a_room() and await _joins() and await _goes()


func _comes_with_it() -> bool:
	var level: int = main.sim.view_level()
	if not await kit.pick_tool("stairs"):
		return false
	await _arrive()
	if not _shown("with the stairs tool") or main.sim.view_level() != level:
		return kit.fail("stairs plan shots: opened on level %d for %d" % [main.sim.view_level(), level])
	await kit.shot("123_opened")
	return await _down_to_here()


## In ground nothing is dug in, a click brings stairs down to the level shown from the surface over it.
func _down_to_here() -> bool:
	var level: int = main.sim.view_level()
	main.sim.set_view_level(level - 2)
	main._on_level_changed()
	await _arrive()
	var at := Vector2.INF
	for i in 60:
		var on := _screen() * Vector2(0.3 + 0.05 * (i % 10), 0.35 + 0.06 * (i / 10))
		kit.hover(on)
		await kit.frames(2)
		if main._planned_room().is_empty() and main.hover.hit and not main.sim.stairs_down_to(Vector3i(main.hover.block.x, level - 2, main.hover.block.z)).is_empty():
			at = on
			break
	if not at.is_finite():
		return kit.fail("stairs plan shots: nowhere to come down from the surface")
	await kit.shot("123i_down_to_here")
	await _click(at)
	var stairs: Dictionary = main.room_layout._check_room()
	if not stairs.has("stairs") or not stairs.ok or stairs.start.y + stairs.levels != level - 2 or not str(main.sim.check_stairs(stairs.start, -1, 0, -1).start.y) == str(main.sim.column_tops(stairs.start.x, stairs.start.z).x):
		return kit.fail("stairs plan shots: a click in the ground at level %d: %s" % [level - 2, stairs.get("text")])
	main.cancel_drag("")
	main.sim.set_view_level(level)
	main._on_level_changed()
	await _arrive()
	return true


## The floor of the largest room dug.
func _hall() -> Dictionary:
	var best: Dictionary = main.planning.rooms[0]
	for room: Dictionary in main.planning.rooms:
		if (room.high.x - room.low.x) * (room.high.z - room.low.z) > (best.high.x - best.low.x) * (best.high.z - best.low.z):
			best = room
	return best


func _click(at: Vector2) -> void:
	kit.hover(at)
	await kit.frames(3)
	await _drag(at, at)
	await kit.frames(3)


func _pull_part(part: String, by: Vector3) -> Dictionary:
	await _arrive()
	for one: String in main.grips._grips:
		if main.tools.get_global_rect().has_point(main.grips.middle_of(one)):
			kit.fail("stairs plan shots: %s is under the tool bar" % one)
			return {}
	await kit.frames(2)
	var at: Vector2 = main.grips.middle_of(part)
	if not at.is_finite() or not Rect2(Vector2.ZERO, _screen()).has_point(at) or main.room_card.get_rect().has_point(at):
		kit.fail("stairs plan shots: the grip %s is at %s" % [part, at])
		return {}
	var stand: Vector3 = main.grips.anchor(part)
	await _drag(at, at + main.camera.unproject_position(stand + by) - main.camera.unproject_position(stand))
	await kit.frames(3)
	return main.room_layout._check_room()


func _from_a_room() -> bool:
	var hall := _hall()
	var cell := Vector3i((hall.low.x + hall.high.x) / 2, hall.low.y, (hall.low.z + hall.high.z) / 2)
	var at: Vector2 = main.camera.unproject_position(Vector3(cell) + Vector3(0.5, 0.0, 0.5))
	kit.hover(at)
	await kit.frames(4)
	await kit.shot("123a_pointed_at")
	var orders: int = main.sim.designated_blocks().size()
	await _click(at)
	var stairs: Dictionary = main.room_layout._check_room()
	if not stairs.has("stairs") or stairs.start != cell or main.sim.view_level() != cell.y:
		return kit.fail("stairs plan shots: a click on %s lays out %s from %s" % [cell, stairs.get("text"), stairs.get("start")])
	var from: int = stairs.levels
	stairs = await _pull_part("end", Vector3.UP * (-3 - from + (1 if from > 0 else 0)))
	if stairs.is_empty():
		return false
	await _arrive()
	await kit.shot("123b_pulled_down")
	if stairs.levels >= 0:
		return kit.fail("stairs plan shots: from %d, pulled down: %s" % [from, stairs.text])
	var was: int = stairs.levels
	stairs = await _pull_part("end", Vector3.UP)
	await _arrive()
	await kit.shot("123c_pulled_up_one")
	if stairs.is_empty() or stairs.levels != was + 1:
		return kit.fail("stairs plan shots: %d, pulled up one: %s" % [was, stairs.get("text")])
	stairs = await _pull_part("deep", Vector3.DOWN)
	if stairs.is_empty() or stairs.start != cell + Vector3i.DOWN or main.sim.view_level() != cell.y - 1:
		return kit.fail("stairs plan shots: all pulled down: from %s, level %d" % [stairs.get("start"), main.sim.view_level()])
	stairs = await _pull_part("deep", Vector3.UP)
	await _arrive()
	await kit.shot("123d_back")
	if stairs.is_empty() or stairs.start != cell:
		return kit.fail("stairs plan shots: not back on %s" % cell)
	var low: Vector3i = stairs.low
	await _click(main.grips.middle_of("turn"))
	stairs = main.room_layout._check_room()
	if stairs.is_empty() or stairs.low == low and stairs.ok:
		return kit.fail("stairs plan shots: the pill does not turn them")
	await _arrive()
	var body: Vector2 = main.camera.unproject_position((Vector3(stairs.low) + Vector3(stairs.high) + Vector3.ONE) / 2.0)
	await _drag(body, body + main.camera.unproject_position(Vector3(cell) + Vector3(2.0, 0.0, 0.0)) - main.camera.unproject_position(Vector3(cell)))
	await kit.frames(3)
	stairs = main.room_layout._check_room()
	if stairs.is_empty() or stairs.start == cell or stairs.start.y != cell.y:
		return kit.fail("stairs plan shots: dragged, they start at %s" % stairs.get("start"))
	# From the middle of the room, where nothing can go up, their card leads them out in one click, and Home does too.
	var were: Dictionary = main.room_layout._room.duplicate()
	var levels: int = stairs.levels
	main.room_layout._set_stairs(-1, -1)
	await _arrive()
	if not main.room_card._surface.is_visible_in_tree():
		return kit.fail("stairs plan shots: under ground, no way up to the surface is offered")
	await _click(main.room_card._surface.get_global_rect().get_center())
	stairs = main.room_layout._check_room()
	await _arrive()
	await kit.shot("123h_to_the_surface")
	if stairs.is_empty() or not stairs.ok or stairs.levels < 1 or not str(stairs.outlets[0].place).begins_with("outside") or main.room_card._surface.visible:
		return kit.fail("stairs plan shots: up to the surface: %s" % stairs.get("text"))
	main.room_layout._room.merge({"from": cell, "to": cell, "levels": -1, "first": -1}, true)
	kit.key(KEY_HOME)
	await kit.frames(3)
	stairs = main.room_layout._check_room()
	if not stairs.ok or stairs.outlets.is_empty() or not str(stairs.outlets[0].place).begins_with("outside"):
		return kit.fail("stairs plan shots: Home does not lead them up as their button does")
	# Moved by a click, they still go there; told how far, they do not any more.
	var moved := cell + Vector3i(1, 0, 1)
	await _arrive()
	await _click(main.camera.unproject_position(Vector3(moved) + Vector3(0.5, 0.0, 0.5)))
	stairs = main.room_layout._check_room()
	if not stairs.ok or stairs.outlets.is_empty() or not str(stairs.outlets[0].place).begins_with("outside"):
		return kit.fail("stairs plan shots: led up, then moved by a click: %s" % stairs.get("text"))
	main.room_layout._room = were
	main.room_layout._set_stairs(levels, levels)
	await kit.frames(3)
	stairs = main.room_layout._check_room()
	# A click on a cell near them moves them there: it ordered them, and the dwarves dug at once.
	for to: Vector3i in [Vector3i(hall.low.x, hall.low.y, hall.high.z), Vector3i(hall.high.x - 1, hall.low.y, hall.low.z + 1)]:
		await _arrive()
		await _click(main.camera.unproject_position(Vector3(to) + Vector3(0.5, 0.0, 0.5)))
		stairs = main.room_layout._check_room()
		if stairs.is_empty() or stairs.start != to or stairs.levels != levels:
			return kit.fail("stairs plan shots: a click on %s: %s from %s" % [to, stairs.get("text"), stairs.get("start")])
	await _arrive()
	await kit.shot("123d_clicked_elsewhere")
	if main.sim.designated_blocks().size() != orders:
		return kit.fail("stairs plan shots: pulling them ordered something")
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	return true if main.room_layout._room.is_empty() and not main.grips.visible else kit.fail("stairs plan shots: Esc leaves them")


## Down from the grass over the hall, as far as its floor.
func _joins() -> bool:
	var hall := _hall()
	var found := {}
	for z in range(hall.low.z, hall.high.z + 1):
		for x in range(hall.low.x, hall.high.x + 1):
			var top: int = main.sim.surface_level(x + 0.5, z + 0.5)
			for turn in 4:
				var there: Dictionary = main.sim.check_stairs(Vector3i(x, top, z), hall.low.y - top, turn, -1)
				if found.is_empty() and there.ok and there.has("arrival"):
					found = {"cell": Vector3i(x, top, z), "levels": hall.low.y - top, "turn": there.turn}
	if found.is_empty():
		print("stairs plan: none from the grass into the hall")
		found = {"cell": Vector3i(hall.low.x - 3, main.sim.surface_level(hall.low.x - 2.5, hall.low.z + 0.5), hall.low.z), "levels": -2, "turn": 0}
	main.sim.set_view_level(found.cell.y)
	main._on_level_changed()
	await _arrive()
	var at: Vector2 = main.camera.unproject_position(Vector3(found.cell) + Vector3(0.5, 0.0, 0.5))
	kit.hover(at)
	await kit.frames(4)
	await kit.shot("123e_over_the_grass")
	main.room_layout._room = {"from": found.cell, "to": found.cell, "levels": found.levels, "turn": found.turn}
	await kit.frames(3)
	await _arrive()
	await kit.shot("123e_from_the_grass")
	print("stairs plan: %s, told %s, joined %s" % [main.room_layout._check_room().text, main.grips.told(), main.planning.joined])
	if not main.room_layout._check_room().ok:
		return kit.fail("stairs plan shots: from the grass: %s" % main.room_layout._check_room().text)
	var laid: Dictionary = main.room_layout._room.duplicate()
	if not _card_reads("Dig them"):
		return false
	if not await _push(main.room_card._drop) or not main.room_layout._room.is_empty() or not main.sim.designated_blocks().is_empty():
		return kit.fail("stairs plan shots: Drop them pressed, they are still there")
	main.room_layout._room = laid.duplicate()
	await kit.frames(3)
	await _arrive()
	if not await _push(main.room_card._order) or main.sim.rooms_ordered().size() != 1:
		return kit.fail("stairs plan shots: Dig them pressed, ordered: %s" % [main.sim.rooms_ordered()])
	main.room_layout.open_ordered_room(main.sim.rooms_ordered()[0])
	await kit.frames(3)
	await _arrive()
	await kit.shot("123g_to_cancel")
	if not _card_reads("Nothing to change") or not main.room_card._cancel.visible:
		return kit.fail("stairs plan shots: ordered, their card does not cancel them")
	if not await _push(main.room_card._cancel):
		return false
	if main._ask_cancel.visible:  # a dwarf struck them already
		main._ask_cancel.get_ok_button().pressed.emit()
		main._ask_cancel.hide()
		await kit.frames(3)
	if not main.sim.rooms_ordered().is_empty():
		return kit.fail("stairs plan shots: Cancel them pressed, they are still ordered")
	main.room_layout._room = laid
	await kit.frames(3)
	kit.key(KEY_ENTER)
	await kit.frames(6)
	await kit.shot("123f_ordered")
	if main.sim.designated_blocks().is_empty() or not main.room_layout._room.is_empty() or not _shown("once ordered"):
		return kit.fail("stairs plan shots: Enter orders nothing")
	return true


## Their card says how far they go, its button `does`, and it covers no grip; their tag is not there twice.
func _card_reads(does: String) -> bool:
	var card: Control = main.room_card
	var place := card.get_global_rect()
	print("card: %s | %s | %s | %s | %s at %s" % [card._title.text, card._verdict.text, card._order.text, card._drop.text, card._cancel.text, place])
	if not card.visible or main.stairs_tag.visible or card._access.visible or card._title.text != main.room_layout._check_room().label or not card._order.text.begins_with(does):
		return kit.fail("stairs plan shots: the card says %s, %s" % [card._title.text, card._order.text])
	for other: Rect2 in main.grips.places() + [main.section.get_global_rect(), main.tools.get_global_rect(), main.level_panel.get_global_rect()]:
		if place.intersects(other):
			return kit.fail("stairs plan shots: the card at %s covers %s" % [place, other])
	return true


func _goes() -> bool:
	await kit.pick_tool("room")
	await kit.frames(3)
	if not _shown("with the room tool after the stairs"):
		return false
	await kit.pick_tool("stairs")
	await kit.frames(3)
	if not _shown("with the stairs tool after the room's"):
		return false
	kit.key(KEY_ESCAPE)
	await kit.frames(4)
	if main.planning.on or main._tool_is("stairs"):
		return kit.fail("stairs plan shots: Esc does not put the tool down")
	return true
