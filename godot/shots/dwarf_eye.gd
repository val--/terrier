extends "res://shots/planning.gd"
## Shots 122 (`--dwarf-eye-only`, in no other run): what a dwarf sees (dwarf_eye.gd), in the fort of fort.gd as it is dug: a click on him opens
## it (122a), its picture is the same whatever level the main view is cut at (122b, 122c), without the orders' marks nor the ceilings cut away;
## the planning view and its ✕ close it, and all is shown to the player again. Whoever is clicked, the main view goes to him, at his level (122d), and
## asleep he sees nothing (122e). Followed under ground, the view goes down with him.

const DwarfEye := preload("res://dwarf_eye.gd")
## The share of the picture's pixels that may change with the main view: what the player's cut leaves out lies about there.
const SAME := 0.03


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("dwarf eye shots: made for seed 42, not %d" % main.sim.seed)
	if not await _dig(3):
		return false
	var under := func(i: int): return main.world.is_buried(main.dwarves[i].position + Vector3.UP * 0.5)
	var who := [-1]
	main.set_level_cut(false)
	if not await kit.step_until(func():
			for i in main.dwarves.size():
				if under.call(i):
					who[0] = i
			return who[0] >= 0 and not main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("dwarf eye shots: nobody went under ground")
	Engine.time_scale = 1.0
	main.open_wardrobe(who[0])
	var eye: DwarfEye = main.eye
	await kit.real_seconds(1.5)
	if not eye.visible or eye.index != who[0]:
		return kit.fail("dwarf eye shots: a click on a dwarf does not open it")
	# As he works, his eyes stay out of the rock: his head goes through a low ceiling, and he saw the surface.
	for i in 120:
		await kit.frames(1)
		var his: Node3D = main.dwarves[who[0]]
		var at: Vector3 = eye.camera.global_position
		if at.distance_to(main.world.clear_eyes(at, Vector3(his.position.x, his.real_y, his.position.z))) > 0.02:
			return kit.fail("dwarf eye shots: his eyes are in the rock at %s" % at)
	if not await kit.press_pause(true):
		return false
	await kit.real_seconds(1.5)
	await kit.shot("122a_dwarf_eye")
	var whole := await _seen(eye, "122a_seen")
	# No help is on his layer, and the pictures with and without them are the same.
	var helps: Array = [main.get_node("Markers"), main.highlight, main._work_marks, main._work_signs, main.room_view._room_outlines, main.items._tiles]
	for help: Node in helps:
		for part in [help] + help.find_children("*", "VisualInstance3D", true, false):
			if part is VisualInstance3D and part.layers & DwarfEye.SEEN:
				return kit.fail("dwarf eye shots: he sees %s, a help of the player's" % part.get_path())
	# Of himself he sees his arms alone, and nobody else does.
	var arms: Array[MeshInstance3D] = main.dwarves[who[0]]._arms
	if arms.is_empty() or arms.any(func(arm: MeshInstance3D) -> bool: return not arm.visible or arm.layers != DwarfEye.SEEN):
		return kit.fail("dwarf eye shots: he does not see his own arms")
	if main.dwarves[who[0]]._meshes.any(func(part: MeshInstance3D) -> bool: return part != main.dwarves[who[0]]._pickaxe and part.layers & DwarfEye.SEEN):
		return kit.fail("dwarf eye shots: his own head is before his eyes")
	if main.camera.cull_mask & DwarfEye.SEEN:
		return kit.fail("dwarf eye shots: the main view shows what is for him alone")
	var level := int(floorf(main.dwarves[who[0]].real_y + 0.05))
	for to: Array in [[level, "122b_cut_at_his_level"], [level - 1, "122c_cut_under_him"]]:
		main.set_level_cut(true)
		main.sim.set_view_level(to[0])
		await kit.real_seconds(1.5)
		await kit.shot(to[1])
		var off := _differ(whole, await _seen(eye, to[1] + "_seen"))
		print("dwarf eye shots: %s: %.1f %% of what he sees changed" % [to[1], 100.0 * off])
		if off > SAME:
			return kit.fail("dwarf eye shots: cut at level %d, %.0f %% of what he sees changed" % [to[0], 100.0 * off])
	eye.close()
	await kit.frames(3)
	if arms.any(func(arm: MeshInstance3D) -> bool: return arm.visible):
		return kit.fail("dwarf eye shots: closed, his arms are still drawn")
	if eye.visible or main._eye_on:
		return kit.fail("dwarf eye shots: its cross does not close it")
	for prop: Node3D in main.get_node("Props").get_children():
		for part in prop.find_children("*", "VisualInstance3D", true, false):
			if prop.visible and not part.layers & 1:
				return kit.fail("dwarf eye shots: closed, %s stays hidden from the player" % prop.name)
	if not await kit.press_pause(false):
		return false
	return await _goes_to_each() and await _dives() and await _asleep()


## The view goes to the dwarf clicked, whichever he is and whatever the level shown: it went by the level of the first one, and under the ground.
func _goes_to_each() -> bool:
	main.rig.set_zoom(10.0)
	for cut in [true, false]:
		for i in main.dwarves.size():
			main.set_level_cut(cut)
			main.sim.set_view_level(LEVEL + 6)
			main._on_level_changed()
			main.open_wardrobe(i)
			await kit.real_seconds(1.5)
			var feet: Vector3 = main.dwarves[i].global_position
			var at: Vector2 = main.camera.unproject_position(feet)
			var under: bool = main.world.is_buried(feet + Vector3.UP * 0.5)
			if under and not main.world.level_mode() or main.world.level_mode() and main.sim.view_level() != main.sim.dwarf_cell(i).y \
					and not main.world.is_in_tall_room(feet):
				return kit.fail("dwarf eye shots: dwarf %d is at level %d, the view at %d" % [i, main.sim.dwarf_cell(i).y, main.sim.view_level()])
			if at.distance_to(_screen() / 2.0) > 0.2 * _screen().y:
				return kit.fail("dwarf eye shots: dwarf %d, clicked, is at %s of the screen" % [i, at])
	await kit.shot("122d_goes_to_him")
	return true


## Followed in the whole world, he goes under ground and the view with him: it stayed over the meadow. Out again, the whole world is back.
func _dives() -> bool:
	main.set_level_cut(false)
	main.rig.follow = main.dwarves[0]
	var under := func() -> bool: return main.world.is_buried(main.dwarves[0].position + Vector3.UP * 0.5)
	for i in 40:
		kit.step(0.05)
	if under.call():
		return kit.fail("dwarf eye shots: he is under ground, the view over it")
	var down: bool = main.world.level_mode()
	main.rig.follow = null
	kit.step(0.05)
	if down and main._dived:
		return kit.fail("dwarf eye shots: left, he still leads the view")
	return true


func _asleep() -> bool:
	main.set_level_cut(true)
	main.sim.set_needs(true)
	main.sim.set_dwarf_needs(1, 1.0, 0.0)
	main.open_wardrobe(1)
	if not await kit.step_until(func(): return main.dwarves[1].eyes_shut(), 120.0):
		return kit.fail("dwarf eye shots: very tired, he does not sleep")
	Engine.time_scale = 1.0
	await kit.real_seconds(1.0)
	await kit.shot("122e_asleep")
	if main.eye.lids < 1.0:
		return kit.fail("dwarf eye shots: asleep, his eyes are open")
	main.open_wardrobe(0)
	await kit.frames(3)
	if main.eye.lids > 0.0 and not main.dwarves[0].eyes_shut():
		return kit.fail("dwarf eye shots: the one awake sees nothing either")
	return true


func _seen(eye: DwarfEye, name: String) -> Image:
	await kit.frames(2)
	var image := eye.camera.get_viewport().get_texture().get_image()
	image.save_png(kit.out_dir.path_join(name + ".png"))
	return image


## The share of the pixels that are not of the same hue: how light the dwarves and items are goes by the main view.
func _differ(a: Image, b: Image) -> float:
	var off := 0
	var all := 0
	for y in range(0, a.get_height(), 3):
		for x in range(0, a.get_width(), 3):
			var c := _hue(a.get_pixel(x, y))
			var d := _hue(b.get_pixel(x, y))
			all += 1
			if absf(c.x - d.x) + absf(c.y - d.y) + absf(c.z - d.z) > 0.2:
				off += 1
	return float(off) / all


func _hue(c: Color) -> Vector3:
	return Vector3(c.r, c.g, c.b) / maxf(c.r + c.g + c.b, 0.3)
