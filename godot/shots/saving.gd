extends RefCounted
## Shots 81 (`--saving-only --save=<file>`): the game saved and gone on from (save_game.gd). The scene
## starts afresh between the phases, as the game does at each start, so each start of the shots is
## one phase (PHASE, on the root node): a colony at work, saved as the window closes (81a); the same
## one gone on from (81b); the last save damaged, the one before it taken; the New game button, its
## question (81c) and the new world (81d), then the save by itself and a save that fails. <file> is
## the scenario's own: whatever game is there goes. Fails unless the game resumed is the one saved
## (the same save text, props, order marks, grounds, level and place), the damaged file and the old
## colony are kept, and a failure is told once.

const ShotKit := preload("res://shots/kit.gd")
const PHASE := &"saving_phase"
const SAID := &"saving_said"

var kit: ShotKit
var main: Node3D
var root: Window
var file := ""


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	root = main.get_tree().root


func run() -> bool:
	if not main.saves.on():
		return kit.fail("saving shots: run with --save=<file>, a file of their own")
	file = main.saves.path
	# As the player sees it.
	main.set_minimap(true)
	main.world.set_level_mode(true)
	main.tools.greyed = false
	main.tools.refresh()
	main._on_level_changed()
	main.rig.set_angle(main.START_ANGLE)
	match root.get_meta(PHASE, 0):
		0: return _clean()
		1: return await _play()
		2: return await _resumed()
		3: return await _damaged()
		_: return await _new()


## Starts the scene again for `phase`, this game not saved any more; the run goes on there.
func _again(phase: int) -> bool:
	main.saves.path = ""
	root.set_meta(PHASE, phase)
	main.get_tree().reload_current_scene.call_deferred()
	return false


func _clean() -> bool:
	for name in DirAccess.get_files_at(file.get_base_dir()):
		if name.begins_with(file.get_file()):
			DirAccess.remove_absolute(file.get_base_dir().path_join(name))
	return _again(1)


func _play() -> bool:
	if main.journal.last() == "Game resumed":
		return kit.fail("saving shots: a game resumed from no save")
	var tree: Dictionary = {}
	var at: Vector3i = main.sim.dwarf_cell(0)
	for o in main.sim.objects():
		if o.kind == "tree" and (tree.is_empty()
				or o.position.distance_to(Vector3(at)) < tree.position.distance_to(Vector3(at))):
			tree = o
	var trees: int = main.crowns._tree_props.size()
	if not await kit.pick_tool("fell"):
		return false
	var under := Vector3i(tree.position.floor()) + Vector3i.DOWN
	var refused: String = main.sim.order(under, Vector3i.ZERO)
	if not refused.is_empty():
		return kit.fail("saving shots: the tree is not ordered: %s" % refused)
	Engine.time_scale = 6.0
	for i in 600:
		if main.crowns._tree_props.size() < trees:
			break
		await kit.seconds(0.2)
	if main.crowns._tree_props.size() != trees - 1:
		return kit.fail("saving shots: the tree is not felled")
	if not await kit.pick_tool("dig_down"):
		return false
	at = main.sim.dwarf_cell(0) + Vector3i.DOWN
	main.sim.order_area(at + Vector3i(-3, 0, -3), at + Vector3i(3, 0, 3))
	var ordered: int = main.sim.order_marks().size()
	main._orders_changed()
	for i in 600:
		if main.sim.order_marks().size() <= ordered / 2:
			break
		await kit.seconds(0.2)
	Engine.time_scale = 1.0
	if ordered < 10 or main.sim.order_marks().is_empty():
		return kit.fail("saving shots: %d blocks ordered, %d left" % [ordered, main.sim.order_marks().size()])
	var early: String = main.saves.save(main.sim, main._looked_at(), main._orders_stamp)
	if not early.is_empty():
		return kit.fail("saving shots: not saved: %s" % early)
	var before: int = main.sim.tick_count()
	main.sim.set_view_level(at.y)
	main._on_level_changed()
	main.rig._glide_y = NAN
	main.rig.position = Vector3(at) + Vector3(2.5, 0, 1.5)
	await kit.seconds(1.0)
	await kit.shot("81a_before")
	main.notification(Node.NOTIFICATION_WM_CLOSE_REQUEST)
	root.set_meta(SAID, {"text": main.sim.save_text(), "look": main._looked_at(), "before": before,
		"trees": trees - 1, "marks": main.markers._markers.size(), "roofs": main.world.roofs().get_image().get_data()})
	return _again(2)


func _resumed() -> bool:
	var said: Dictionary = root.get_meta(SAID)
	if main.sim.save_text() != said.text:
		return kit.fail("saving shots: the game resumed is not the one saved")
	if main.journal.last() != "Game resumed" or main._looked_at() != said.look:
		return kit.fail("saving shots: resumed at %s, not %s ('%s')" % [
			main._looked_at(), said.look, main.journal.last()])
	if main.crowns._tree_props.size() != said.trees or main.markers._markers.size() != said.marks:
		return kit.fail("saving shots: %d trees and %d order marks, not %d and %d" % [
			main.crowns._tree_props.size(), main.markers._markers.size(), said.trees, said.marks])
	# Now, not in a while: a dwarf would have dug a block meanwhile.
	main.world.sync_terrain()
	if main.world.roofs().get_image().get_data() != said.roofs:
		return kit.fail("saving shots: the ground's heights are not those of the game saved")
	await kit.seconds(0.5)
	await kit.shot("81b_resumed")
	var damaged := FileAccess.open(file, FileAccess.WRITE)
	damaged.store_string("terrier-game 1 4 5")
	damaged.close()
	return _again(3)


func _damaged() -> bool:
	var said: Dictionary = root.get_meta(SAID)
	var told: Array[String] = main.journal.lines()
	if main.sim.tick_count() != said.before or told.size() != 2 or told[1] != "Game resumed" \
			or not told[0].begins_with("A save could not be read: kept as "):
		return kit.fail("saving shots: with the last save damaged, at tick %d (not %d): %s" % [
			main.sim.tick_count(), said.before, told])
	if not FileAccess.file_exists(file.get_base_dir().path_join(told[0].get_slice("kept as ", 1))):
		return kit.fail("saving shots: the damaged save is not kept")
	await kit.seconds(0.5)
	var button: Rect2 = main.new_game.get_global_rect()
	kit.hover(button.get_center())
	await kit.frames(3)
	kit.click(button.get_center())
	await kit.seconds(0.4)
	if not main._ask_new.visible:
		return kit.fail("saving shots: the button asks nothing")
	await kit.shot("81c_question")
	root.set_meta(PHASE, 4)
	root.set_meta(SAID, {"size": main.sim.world_size(), "seed": main.sim.seed})
	var ok: Button = main._ask_new.get_ok_button()
	kit.click(Vector2(main._ask_new.position) + ok.get_global_rect().get_center())
	await kit.seconds(2.0)
	return kit.fail("saving shots: the question's button starts nothing")


func _new() -> bool:
	var said: Dictionary = root.get_meta(SAID)
	if main.sim.tick_count() > 5 or main.sim.seed == said.seed or main.sim.world_size() != said.size \
			or not main.journal.lines().is_empty() or not main.markers._markers.is_empty():
		return kit.fail("saving shots: no new game: tick %d, seed %d, %s" % [
			main.sim.tick_count(), main.sim.seed, main.journal.lines()])
	if FileAccess.file_exists(file) or not FileAccess.file_exists(file + ".previous"):
		return kit.fail("saving shots: the old colony is not put aside")
	await kit.seconds(0.5)
	await kit.shot("81d_new")
	main.saves._left = 0.0
	await kit.frames(3)
	if not FileAccess.file_exists(file):
		return kit.fail("saving shots: the game does not save by itself")
	var start := Time.get_ticks_usec()
	main.sim.save_game(file, Vector3i.ZERO)
	print("saving: %d us" % (Time.get_ticks_usec() - start))
	main.saves.path = file.get_base_dir().path_join("nowhere/game.save")
	for i in 2:
		await kit.seconds(0.3)
		main.saves._left = 0.0
		await kit.frames(3)
	var told: Array[String] = main.journal.lines()
	if told.size() != 1 or not told[0].begins_with("The game could not be saved: ") or main.journal.told() != 1:
		return kit.fail("saving shots: a save that fails is told %d times: %s" % [main.journal.told(), told])
	return true
