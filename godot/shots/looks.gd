extends RefCounted
## Shots 82a to 82g, the dwarves' looks (dwarf_looks.gd) and the wardrobe (wardrobe.gd);
## `--looks-only` runs it alone (in no other run).
## - Born: fails unless a dwarf's looks come out the same twice, neighbours differ, all are in
##   the miner's outfit and hat, every rolled piece is in the catalogue, nobody wears a moustache over a beard, and each of the first
##   ROLLED dwarves goes onto the rig without an error (fitted to its skeleton).
## - The wardrobe: a click on a dwarf in the whole world opens it on him (82a), the arrows go to the
##   next; without his outfit he is in his underwear and bareheaded (82b); put back, the hard hat
##   comes with it (82c) and his hair and beard are still there; a beard is taken off (82d);
##   he waves, his open hand up (82f), and stands on one leg, looking aside (82g);
##   N has him go through all he does in the game (82h_*).
##   Fails unless the dwarf in the game wears what the panel shows, the panel stays inside the
##   window clear of the tool bar, Escape and V close and open it.
## - Kept: looks changed are read back from their file, another game's are not touched.

const ShotKit := preload("res://shots/kit.gd")
const DwarfLooks := preload("res://dwarf_looks.gd")
const DwarfRig := preload("res://creator/dwarf_rig.gd")
const COUNT := 4
const ROLLED := 24

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(COUNT)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	await kit.park_mouse()
	return _born() and _kept() and await _wardrobe()


func _born() -> bool:
	var cat := DwarfLooks.catalogue()
	var rig := DwarfRig.new()
	rig.in_game = true
	main.add_child(rig)
	rig.build(DwarfLooks.base())
	var before := ""
	for i in ROLLED:
		var look := DwarfLooks.roll(42, i)
		var text := JSON.stringify(look)
		if text != JSON.stringify(DwarfLooks.roll(42, i)) or text == before:
			return kit.fail("looks shots: dwarf %d is not born the same twice, or as his neighbour" % i)
		before = text
		if look.parts.has("moustache") and look.parts.has("beard"):
			return kit.fail("looks shots: dwarf %d has a moustache over his beard" % i)
		if look.parts.outfit.id != DwarfLooks.OUTFIT or look.parts.headwear.id != DwarfLooks.HAT:
			return kit.fail("looks shots: dwarf %d is not born in the miner's outfit and hat" % i)
		DwarfLooks.dress(rig, look)
		for slot in look.parts:
			if cat.part(slot, look.parts[slot].id).is_empty() or rig.worn(slot) != look.parts[slot].id:
				return kit.fail("looks shots: dwarf %d does not get his %s %s" % [i, slot, look.parts[slot].id])
	if not rig.errors.is_empty():
		return kit.fail("looks shots: %s" % rig.errors[0])
	for slot: String in DwarfLooks.FACE + DwarfLooks.CLOTHES:
		for piece in DwarfLooks.offered(slot):
			if not rig.equip(slot, piece):
				return kit.fail("looks shots: %s" % rig.errors[-1])
	main.remove_child(rig)
	rig.queue_free()
	print("looks_born %d dwarves" % ROLLED)
	return true


func _kept() -> bool:
	var save: String = kit.out_dir.path_join("kept.save")
	DirAccess.remove_absolute(save + ".looks.json")
	var look := DwarfLooks.roll(42, 1)
	look.wide = 1.05
	if not DwarfLooks.new(save).change(42, 1, look):
		return kit.fail("looks shots: changed looks are not written")
	var read := DwarfLooks.new(save)
	if JSON.stringify(read.of(42, 1)) != JSON.stringify(look):
		return kit.fail("looks shots: changed looks are not read back")
	if JSON.stringify(read.of(43, 1)) != JSON.stringify(DwarfLooks.roll(43, 1)):
		return kit.fail("looks shots: another game's dwarf has them too")
	return true


func _wardrobe() -> bool:
	main.set_view_2d(false)
	main.world.set_level_mode(false)
	main.rig.follow = main.dwarves[1]
	main.rig.set_zoom(2.5)
	await kit.seconds(1.5)
	var at: Vector2 = main.camera.unproject_position(main.dwarves[1].global_position + Vector3.UP * 0.55)
	if main.dwarf_at(at) != 1:
		return kit.fail("looks shots: dwarf 1 is not found under the mouse (%d)" % main.dwarf_at(at))
	kit.click(at)
	await kit.seconds(0.6)
	var w: Control = main.wardrobe
	if not w.visible or w.index != 1:
		return kit.fail("looks shots: a click on dwarf 1 does not open his wardrobe")
	await kit.shot("82a_wardrobe")
	var window: Vector2 = main.get_viewport().get_visible_rect().size
	if not Rect2(Vector2.ZERO, window).encloses(w.get_global_rect()):
		return kit.fail("looks shots: the wardrobe goes out of the window (%s in %s)" % [w.get_global_rect(), window])
	if w.get_global_rect().intersects(main.tools.get_global_rect()):
		return kit.fail("looks shots: the wardrobe covers the tool bar")
	var look: Dictionary = w.look
	var hair: Dictionary = look.parts.get("hair", {}).duplicate(true)
	DwarfLooks.wear(look, "outfit", "")
	w._change(look)
	if not await _same("82b_underwear", {"outfit": "", "headwear": ""}):
		return false
	DwarfLooks.wear(look, "outfit", "miner")
	w._change(look)
	if not await _same("82c_outfit", {"outfit": "miner", "headwear": DwarfLooks.HAT, "hair": hair.get("id", "")}):
		return false
	DwarfLooks.wear(look, "beard", "")
	w._change(look)
	if not await _same("82d_no_beard", {"beard": "", "hair": hair.get("id", "")}):
		return false
	# Waving, his hand is up by his head, its fingers straight.
	var skel: Skeleton3D = w._portrait.rig.skeleton
	w._portrait.gestures.wave()
	await kit.real_seconds(1.0)
	await kit.shot("82f_wave")
	var up := [Vector3.ZERO]  # read as the gesture is laid over the clip: the skeleton drops it after the frame
	var read := func():
		var joint := func(bone: String) -> Vector3: return skel.get_bone_global_pose(skel.find_bone(bone)).origin
		up[0] = joint.call("R_Mid3") - joint.call("R_Hand")
	w._portrait.gestures.modification_processed.connect(read, CONNECT_ONE_SHOT)
	await kit.frames(3)
	if w._portrait.gestures._hold[0] < 0.99 or up[0].normalized().y < 0.8:
		return kit.fail("looks shots: the hand waved is not up and open (%.2f, %s)" % [w._portrait.gestures._hold[0], up[0]])
	if not await _stands(w) or not await _moves(w):
		return false
	w._go(1)
	await kit.frames(3)
	if w.index != 2 or main.rig.follow != main.dwarves[2]:
		return kit.fail("looks shots: the arrow does not go to the next dwarf")
	for shown in [[KEY_ESCAPE, false], [KEY_V, true], [KEY_V, false]]:
		kit.key(shown[0])
		await kit.frames(3)
		if w.visible != shown[1]:
			return kit.fail("looks shots: the wardrobe is %s" % ("still open" if w.visible else "not opened by V"))
	main.rig.follow = null
	main.rig.set_zoom(6.0)
	await kit.seconds(0.6)
	await kit.shot("82e_dwarves")
	return true


## Fails unless, his weight on his right leg and his eye held by a point to his right, his head turns to it
## and his hips go over that leg while his feet stay where they are.
func _stands(w: Control) -> bool:
	var skel: Skeleton3D = w._portrait.rig.skeleton
	var g = w._portrait.gestures
	var now := {}
	var read := func():
		for bone in ["Hip", "L_Foot", "R_Foot"]:
			now[bone] = skel.get_bone_global_pose(skel.find_bone(bone)).origin
		var head := skel.find_bone("Head")
		var ahead := skel.get_bone_global_pose(head).basis * skel.get_bone_global_rest(head).basis.inverse() * Vector3(1, 0, 0)
		now.turn = rad_to_deg(atan2(ahead.z, ahead.x))
	g.modification_processed.connect(read)
	await kit.real_seconds(1.5)  # the wave is over
	w._portrait.rig.player.speed_scale = 0.0  # the clip held: it moves his feet itself
	await kit.frames(3)
	var before := now.duplicate()
	g.set_mood(g.Mood.REST)
	g._stance_left = 60.0
	g._lean_to = 1.0
	g.gaze = skel.global_transform * Vector3(2.0, 0.7, 1.7)
	await kit.real_seconds(2.5)
	await kit.shot("82g_standing")
	g.modification_processed.disconnect(read)
	g.gaze = Vector3.INF
	g.set_mood(g.Mood.NONE)
	w._portrait.rig.player.speed_scale = 1.0
	var slid: float = maxf(now.L_Foot.distance_to(before.L_Foot), now.R_Foot.distance_to(before.R_Foot))
	var over: float = now.Hip.z - before.Hip.z
	print("looks_standing head %.0f deg (from %.0f), hips %.3f over, feet %.3f" % [now.turn, before.turn, over, slid])
	if now.turn - before.turn < 20.0 or over < 0.02 or slid > 0.01:
		return kit.fail("looks shots: he does not look aside, his weight on one leg, his feet still")
	return true


## N goes through all he does in the game and comes back to standing (82h_*, one shot each). Fails unless each
## plays its clip, he stays in the picture, the pickaxe, what he carries (in his hands) and his hat are out only when used, and Shift+N goes back.
func _moves(w: Control) -> bool:
	var p = w._portrait
	var look: Dictionary = w.look
	DwarfLooks.wear(look, "outfit", "miner")
	w._change(look)
	for i in range(1, p.MOVES.size() + 1):
		kit.key(KEY_N)
		var what: Dictionary = p.MOVES[i % p.MOVES.size()]
		await kit.real_seconds(1.3)
		await kit.shot("82h_%02d_%s" % [i, what.name.to_lower().replace(",", "").replace(" ", "_")])
		var clip: String = what.get("clip", "idle")
		if p.move != i % p.MOVES.size() or w._move.text != what.name or p.rig.player.assigned_animation != clip:
			return kit.fail("looks shots: N does not have him go on to \"%s\"" % what.name)
		var skel: Skeleton3D = p.rig.skeleton
		var picture := Rect2(Vector2.ZERO, w._view.size).grow(-2.0)
		for bone in ["Head", "Hip", "L_Hand", "R_Hand", "L_Foot", "R_Foot"]:
			var at: Vector3 = skel.global_transform * skel.get_bone_global_pose(skel.find_bone(bone)).origin
			if not picture.has_point(w._camera.unproject_position(at)):
				return kit.fail("looks shots: %s: his %s is out of the picture" % [what.name, bone])
		if what.has("carry") and not await _in_hand(p, what):
			return false
		var out: Array = p._held.keys().filter(func(kind): return p._held[kind].is_visible_in_tree())
		var due: Array = [what.carry] if what.has("carry") else ["loaf"] if clip == "eat" else []
		if out != due or p.rig.model.find_child("Pickaxe", true, false).visible != (clip == "dig") or (p._hat != null) != (clip == "sleep"):
			return kit.fail("looks shots: %s: he holds %s, not %s, or his pickaxe or hat is wrong" % [what.name, out, due])
	w.next_move(-1)
	if p.move != p.MOVES.size() - 1:
		return kit.fail("looks shots: the arrow does not go back to the last move")
	w.next_move(1)
	return true


## Fails unless what he carries is by his right wrist, and by the left too unless it is on his shoulder, clear of
## his head.
func _in_hand(p: Node3D, what: Dictionary) -> bool:
	var skel: Skeleton3D = p.rig.skeleton
	var at := {}  # as the gesture is laid over the clip: the skeleton drops it after the frame
	var read := func():
		for bone in ["R_Hand", "L_Hand", "Head", p.gestures.ITEM_BONES[what.carry]]:
			at[bone] = skel.get_bone_global_pose(skel.find_bone(bone)).origin
	p.gestures.modification_processed.connect(read, CONNECT_ONE_SHOT)
	await kit.frames(3)
	var item: Vector3 = at[p.gestures.ITEM_BONES[what.carry]]
	var far := [item.distance_to(at.R_Hand), item.distance_to(at.L_Hand), item.distance_to(at.Head)]
	print("looks_carrying %s: %.2f from his right wrist, %.2f from the left, %.2f from his head" % ([what.carry] + far))
	if far[0] > 0.2 or what.carry != "log" and far[1] > 0.2 or far[2] < 0.22:
		return kit.fail("looks shots: %s: it is not in his hands" % what.name)
	return true


## Fails unless dwarf 1 and the portrait wear `parts` (slot -> id, "" for none).
func _same(name: String, parts: Dictionary) -> bool:
	await kit.seconds(0.4)
	await kit.shot(name)
	for slot in parts:
		for rig in [main.dwarves[1]._rig, main.wardrobe._portrait.rig]:
			if rig.worn(slot) != parts[slot]:
				return kit.fail("looks shots: %s: %s is \"%s\", not \"%s\"" % [name, slot, rig.worn(slot), parts[slot]])
	return true
