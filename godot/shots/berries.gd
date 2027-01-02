extends RefCounted
## Shots 135, berries (`--berries-only`, in no other run), on a new game with four dwarves and its food: each eats once, and with nothing else to do
## they go and pick as much. A bush full of berries (135a), one picking it, close (135b) and as the player sees it (135c), his bush bare once he leaves
## with an armful (135d), and the food there, as much as before. Fails unless he stands by his bush, bent over it and turned to it, the bush is
## redrawn bare, he holds berries and not a loaf, and the top row says what they do.

const ShotKit := preload("res://shots/kit.gd")
const HUNGRY := 0.36  # under HUNGER_LOW (900 of 2 400) in a few ticks

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_needs(true)
	main.sim.set_dwarf_count(4)
	main.add_dwarf_views()
	main.set_view_2d(false)
	main.set_level_cut(false)
	main.rig.follow = null
	await kit.park_mouse()
	var stored: int = main.sim.supplies().ration
	for i in 4:
		main.sim.set_dwarf_needs(i, HUNGRY, 1.0)
	if not await kit.step_until(func(): return _picker() >= 0, 120.0):
		return _stop("nobody picks berries in 120 s, %d rations of %d" % [main.sim.supplies().ration, stored])
	var who := _picker()
	var cell: Vector3i = main.sim.dwarf_cell(who)
	var bush: Vector3i = cell + main.sim.dwarf_picks(who)
	if not main.sim.ripe_bush(bush) or not main.world.bush_at(bush):
		return _stop("the bush he picks at %s is not ripe, or not drawn" % bush)
	var red := await _look_at(bush, 3.0, "135a_bush")
	await kit.step_for(2.2)
	if main.sim.dwarf_picks(who) == Vector3i.ZERO:
		return _stop("he has picked it in 2 s")
	var view = main.dwarves[who]
	var far := Vector2(view.position.x - bush.x - 0.5, view.position.z - bush.z - 0.5).length()
	var ahead: float = view.global_basis.z.normalized().dot((Vector3(bush) + Vector3(0.5, 0.0, 0.5) - view.position).normalized())
	print("berries: he is %.2f from his bush, turned to it by %.2f" % [far, ahead])
	if far > 0.72 or far < 0.45 or ahead < 0.9 or not view._gestures.picks:
		return _stop("he does not stand over his bush")
	await _look_at(bush, 3.0, "135b_picking")
	for i in 7:
		await kit.step_for(0.1)
	await _look_at(bush, 3.0, "135b_picking_other_hand")
	await _look_at(bush, 14.0, "135c_picking_game")
	if not await kit.step_until(func(): return main.sim.carries_berries(who), 10.0):
		return _stop("he does not get them")
	await kit.step_for(0.7)
	if main.sim.ripe_bush(bush) or main.items._carried[who].mesh != main.items._berries or not main.items._carried[who].visible:
		return _stop("the bush is not bare, or he does not hold berries")
	var bare := await _look_at(bush, 3.0, "135d_bare")
	print("berries: %d red points on the bush, %d once picked" % [red, bare])
	if red < 200 or bare > red / 4:
		return _stop("the picture does not tell a full bush (%d) from a bare one (%d)" % [red, bare])
	main.rig.position = view.position
	await _look_at(Vector3i(view.position.floor()), 2.5, "135e_carried")
	var line: String = main.sim.dwarf_needs(who).text
	if not line.contains("bringing berries"):
		return _stop("his line: %s" % line)
	if not await kit.step_until(func(): return main.sim.supplies().ration >= stored, 240.0, 0.2):
		return _stop("%d rations of %d" % [main.sim.supplies().ration, stored])
	await kit.frames(40)
	if not main.supplies.parts.ration.tooltip_text.contains("pick berries"):
		return _stop("the top row: %s" % main.supplies.parts.ration.tooltip_text)
	Engine.time_scale = 1.0
	return true


func _stop(why: String) -> bool:
	Engine.time_scale = 1.0
	return kit.fail("berries: " + why)


func _picker() -> int:
	for i in main.sim.dwarf_count():
		if main.sim.dwarf_picks(i) != Vector3i.ZERO:
			return i
	return -1


## The picture `name` of `cell`, as large as `size` blocks. How many points near its middle are as red as berries.
func _look_at(cell: Vector3i, size: float, name: String) -> int:
	main.rig.position = Vector3(cell) + Vector3(0.5, 0.2, 0.5)
	main.rig.set_zoom(maxf(size, 5.0))
	var before: float = main.rig.camera.size
	if size < 5.0:
		main.rig.camera.size = size
	await kit.passes(20)
	await kit.shot(name)
	var seen: Image = main.get_viewport().get_texture().get_image()
	main.rig.camera.size = before
	var middle: Vector2i = seen.get_size() / 2
	var red := 0
	for y in range(middle.y - 130, middle.y + 130):
		for x in range(middle.x - 130, middle.x + 130):
			var c := seen.get_pixel(x, y)
			red += int(c.r > 0.4 and c.g < 0.45 * c.r and c.b < 0.5 * c.r)
	return red
