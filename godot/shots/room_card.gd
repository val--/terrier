extends "res://shots/planning.gd"
## Shots 124 (`--room-card-only`, in no other run): the card of a room laid out in the planning view, by the fort of fort.gd, used with the mouse alone:
## its access chosen, a room too high made to fit, one ordered, then cancelled, one dropped. It covers no grip, no panel and not the room; a pale
## dwarf stands on its floor, clear of its ways.


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("room card shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("room card shots: the fort is not dug")
	Engine.time_scale = 1.0
	main.plan_rooms = true
	main.set_level_cut(true)
	main.sim.set_view_level(LEVEL)
	main._on_level_changed()
	if not await kit.pick_tool("room"):
		return false
	await _arrive()
	if main.room_card.visible or main.room_ghost.visible:
		return kit.fail("room card shots: a card, or a ghost, with no room laid out")
	var low: Vector3i = main.planning.rooms[0].low + Vector3i(-9, -2, 0)
	low.x = maxi(low.x, 2)
	main.sim.set_view_level(low.y)
	main._on_level_changed()
	main._pull_room(low, low + Vector3i(4, 2, 3))
	if not await _reads("124a_ready", "ground above") or not main._check_room().ok:
		return kit.fail("room card shots: it is not ready: %s" % main._check_room().verdict)
	var stood: Vector2 = main.room_card.position
	for kind: String in ["stairs", "spiral", ""]:
		if not await _push(main.room_card._kinds[kind]):
			return false
		if main._room_access != kind or not await _reads("124b_%s" % (kind if kind else "ladder"), "5 × 4, 3 high"):
			return kit.fail("room card shots: %s pressed, its access is %s" % [kind, main._room_access])
		if main.room_card.position.distance_to(stood) > 2.0:
			return kit.fail("room card shots: %s pressed, the card goes from %s to %s" % [kind, stood, main.room_card.position])
	# It goes with its room when the view is panned.
	var off: Vector2 = main.room_card.position - main.camera.unproject_position(Vector3(low))
	main.rig.glide_over(Vector2(low.x - 1.0, low.z + 6.0))
	if not await _reads("124c_panned", "5 × 4, 3 high"):
		return false
	var now: Vector2 = main.room_card.position - main.camera.unproject_position(Vector3(low))
	if main.room_card.position.distance_to(stood) < 20.0 or now.length() > off.length() + 260.0:
		return kit.fail("room card shots: the view panned, the card goes from %s to %s of its room" % [off, now])
	main._pull_room(low, low + Vector3i(4, 8, 3))
	if not await _reads("124c_too_high", "high") or not main.room_card._order.text.begins_with("Make it"):
		return kit.fail("room card shots: too high, its button says %s" % main.room_card._order.text)
	if not await _push(main.room_card._order) or not main._check_room().ok:
		return kit.fail("room card shots: made to fit, it is still refused")
	if not await _push(main.room_card._order) or main.sim.rooms_ordered().size() != 1 or main.room_card.visible:
		return kit.fail("room card shots: Dig it pressed, ordered: %s" % [main.sim.rooms_ordered()])
	main.open_ordered_room(main.sim.rooms_ordered()[0])
	if not await _reads("124d_ordered", "5 × 4") or not main.room_card._cancel.visible or not main.room_card._order.disabled:
		return kit.fail("room card shots: ordered, its buttons are not those to cancel it")
	if not await _push(main.room_card._cancel):
		return false
	if main._ask_cancel.visible:  # a dwarf struck it already
		main._ask_cancel.get_ok_button().pressed.emit()
		main._ask_cancel.hide()
		await kit.frames(3)
	if not main.sim.rooms_ordered().is_empty():
		return kit.fail("room card shots: Cancel it pressed, it is still ordered")
	main._open_dug_room(main.planning.rooms[0])
	if not await _reads("124e_dug", "high") or not main.room_card._order.text.begins_with("Change it"):
		return false
	if not await _push(main.room_card._drop) or not main._room.is_empty() or main.room_ghost.visible:
		return kit.fail("room card shots: closed, it is still laid out")
	return true


## The card is there, says `text`, and covers nothing.
func _reads(name: String, text: String) -> bool:
	await _arrive()
	await kit.frames(3)
	await kit.shot(name)
	var card: Control = main.room_card
	var place := card.get_global_rect()
	print("card %s: %s | %s | %s at %s" % [name, card._title.text, card._verdict.text, card._order.text, place])
	if not card.visible or not card._title.text.contains(text):
		return kit.fail("room card shots: %s: it says %s" % [name, card._title.text])
	if not Rect2(Vector2.ZERO, _screen()).encloses(place):
		return kit.fail("room card shots: %s: out of the view at %s" % [name, place])
	for other: Rect2 in main.grips.places() + [main.section.get_global_rect(), main.tools.get_global_rect(), main.level_label.get_global_rect(), main.message.get_global_rect()]:
		if place.intersects(other):
			return kit.fail("room card shots: %s: at %s it covers %s" % [name, place, other])
	var room: Dictionary = main._check_room()
	var ghost: Vector3i = main.room_ghost.cell
	if main.room_ghost.visible and (ghost.y != room.low.y or ghost in room.way or ghost in room.entry or ghost != ghost.clamp(room.low, room.high)):
		return kit.fail("room card shots: %s: the ghost stands at %s" % [name, ghost])
	return true


func _push(button: Button) -> bool:
	var at := button.get_global_rect().get_center()
	kit.hover(at)
	await kit.frames(2)
	if main.get_viewport().gui_get_hovered_control() != button:
		return kit.fail("room card shots: over %s is %s" % [button.text, main.get_viewport().gui_get_hovered_control()])
	kit.click(at)
	await kit.frames(4)
	return true
