extends RefCounted
## Shot 30, free time, last of the run: a new game on the same seed with 3 dwarves and free time
## on (the run turns it off for the scenarios of work before it), some free time at a faster
## clock, then the 2D map on the dwarves' level while two of them chat, the journal telling it
## and the cursor on one of them, so the level line says who he chats with. Fails if no chat
## starts, or the journal or the hover line do not say so.

const ShotKit := preload("res://shots/kit.gd")
const FAST := 4.0
## Game seconds of free time before looking for a chat.
const SETTLE := 20.0

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(true)
	main._refresh_markers()
	main.set_view_2d(true)
	await kit.park_mouse()
	Engine.time_scale = FAST
	var start_tick: int = main.sim.tick_count()
	var start := Time.get_ticks_msec()
	var pair := []
	while pair.is_empty():
		if Time.get_ticks_msec() - start > 120000:
			Engine.time_scale = 1.0
			return kit.fail("free time shots: no chat after 120 s")
		await kit.node.get_tree().process_frame
		if main.sim.tick_count() - start_tick < SETTLE * 10:
			continue
		for i in main.sim.dwarf_count():
			var j: int = main.sim.dwarf_chat_partner(i)
			if j >= 0:
				pair = [i, j]
				break
	Engine.time_scale = 1.0
	if not main.journal.visible or not main.journal_text.text.contains(" are chatting"):
		return kit.fail("free time shots: the journal tells no chat (%s)" % main.journal_text.text)
	var cell: Vector3i = main.sim.dwarf_cell(pair[0])
	var other: Vector3i = main.sim.dwarf_cell(pair[1])
	if main.sim.view_level() != cell.y:
		main.sim.set_view_level(cell.y)
	var cs: float = main.slice.cell_size()
	main.map_camera.position = (Vector2(cell.x, cell.z) + Vector2(other.x, other.z) + Vector2.ONE) * cs / 2.0
	main.map_camera.set_zoom_level(4.0)
	await kit.seconds(0.2)
	var local := (Vector2(cell.x, cell.z) + Vector2(0.5, 0.5)) * cs
	kit.hover(main.slice.get_global_transform_with_canvas() * local)
	await kit.seconds(0.3)
	if not main.level_label.text.contains("chatting with"):
		return kit.fail("free time shots: the hover does not say the dwarf chats (%s)" % main.level_label.text)
	await kit.shot("30_map_free_time_chat")
	print("shots: free time, dwarves %d and %d chat at tick %d; journal: %s; hover: %s" % [
		pair[0], pair[1], main.sim.tick_count(), main.journal_text.text.replace("\n", " | "),
		main.level_label.text.replace("\n", " | ")])
	return true
