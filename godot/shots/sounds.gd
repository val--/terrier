extends RefCounted
## Shots 134 (`--sounds-only`, in no other run): what is heard (sounds.gd), told by its `played`, the machine silent. One dwarf of the seed-42 world
## goes and digs a block of rock, then one of the meadow, then fells a tree. Fails unless each stroke is heard once, as what it strikes, the last as
## a block that breaks; his feet are heard on the grass, once for each half of his walk; the tree cracks as it goes
## and thumps once it is down; a dig nobody sees is muffled; the pause holds what is heard; and the key goes from full to low to none, where nothing plays.

const ShotKit := preload("res://shots/kit.gd")
const Layout := preload("res://shots/layout.gd")
const Sounds := preload("res://sounds.gd")
const GameSpeed := preload("res://game_speed.gd")
## Rock in the mountain's west face, as in felling.gd.
const ROCK := Vector3i(22, 7, 21)
## The walk is looked at this slow: a frame is a tenth of a second here, and a foot is down for three.
const SLOW := 0.2
## The steps heard may be this many off those of his clips: he sets off and stops within one, and changes gait.
const LEEWAY := 3
const MOST := 90.0

var kit: ShotKit
var main: Node3D
## Each sound played but the birds': [kind, where, muffled].
var heard := []
var strokes := []


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	main.sim.set_dwarf_count(1)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main.markers._refresh_markers()
	if main.world.level_mode():
		main.set_level_cut(false)
	main.rig.set_zoom(12.0)
	main.rig.follow = main.dwarves[0]
	await kit.park_mouse()
	if not AudioServer.is_bus_mute(0):
		return kit.fail("sounds: a scripted run is heard")
	main.sounds.played.connect(func(kind, at, bus):
		if bus != Sounds.AIR:
			heard.append([kind, at, bus == Sounds.MUFFLED]))
	main.dwarves[0].impact.connect(func(e): strokes.append(e))
	return await _walk() and await _dig(ROCK, "rock", false) and await _dig(_turf(), "earth", false) and await _unseen() \
		and await _fell() and await _pause() and await _key()


## His way to the rock, slowly.
func _walk() -> bool:
	if not _order(ROCK):
		return false
	var view = main.dwarves[0]
	await kit.seconds(0.1)
	heard.clear()
	Engine.time_scale = SLOW
	var halves := 0  # of his walk gone through: a foot comes down in each
	var was := -1
	while main.sim.dwarf_activity(0) != "digging":
		await main.get_tree().process_frame
		var clip: AnimationPlayer = view._player
		if clip.current_animation.is_empty():
			continue
		var half := floori(2.0 * clip.current_animation_position / clip.current_animation_length)
		halves += int(half != was)
		was = half
	Engine.time_scale = 1.0
	var steps := _heard("step_")
	print("sounds: %d steps for %d halves of his walk; %s" % [steps.size(), halves, _names(steps)])
	if steps.size() < 4 or absi(steps.size() - halves) > LEEWAY:
		return kit.fail("sounds: %d steps for %d halves of his walk" % [steps.size(), halves])
	if steps.any(func(one): return one[0] != "step_grass" or one[2]):
		return kit.fail("sounds: not all his steps on the meadow are on grass")
	for i in range(1, steps.size()):
		var gap: float = steps[i][1].distance_to(steps[i - 1][1])
		if gap < 0.1:
			return kit.fail("sounds: one step heard twice, %.2f m apart" % gap)
	return true


## A block of the meadow's turf two steps from him.
func _turf() -> Vector3i:
	var under: Vector3i = main.sim.dwarf_cell(0) + Vector3i.DOWN
	for way: Vector3i in [Vector3i.LEFT, Vector3i.FORWARD, Vector3i.BACK, Vector3i.RIGHT]:
		if main.sim.is_grass_floor(under + 2 * way) and main.sim.is_grass_floor(under + way):
			return under + 2 * way
	return Vector3i.ZERO  # refused, and told


func _order(block: Vector3i) -> bool:
	var error: String = main.sim.order(block, Vector3i.ZERO)
	main.markers._refresh_markers()
	return error.is_empty() or kit.fail("sounds: dig at %s refused: %s" % [block, error])


## `block` dug: the walk may have ordered it already.
func _dig(block: Vector3i, of: String, muffled: bool) -> bool:
	if block != ROCK and not _order(block):
		return false
	if block != ROCK:
		strokes.clear()
		heard.clear()
	if not await kit.until_dug(MOST):
		return kit.fail("sounds: %s not dug" % block)
	await kit.frames(2)
	var blows := heard.filter(func(one): return not one[0].begins_with("step_"))
	var want := strokes.map(func(e): return ("break_" if e.hit >= e.hits_needed else "pick_") + of)
	print("sounds: %s%s" % [_names(blows), ", muffled" if muffled else ""])
	if blows.map(func(one): return one[0]) != want or want.size() < 2 or want[-1] != "break_" + of:
		return kit.fail("sounds: %s heard for the strokes %s" % [_names(blows), want])
	if blows.any(func(one): return one[2] != muffled or Vector3i(one[1].floor()) != block):
		return kit.fail("sounds: a stroke on %s is not heard there, or not as it is seen" % block)
	return true


## Cut at a level over him, he is heard through the rock.
func _unseen() -> bool:
	var under := _turf()
	main.sim.set_view_level(under.y + 5)
	main.set_level_cut(true)
	main._on_level_changed()
	main.rig.follow = null
	var good := await _dig(under, "earth", true)
	main.set_level_cut(false)
	main.sim.set_view_level(ROCK.y)
	main._on_level_changed()
	main.rig.follow = main.dwarves[0]
	return good


func _fell() -> bool:
	var trees: Array = main.sim.objects().filter(func(o): return o.kind == "tree" and int(o.position.y) == ROCK.y).map(
		func(o): return Vector3i(o.position.floor()))
	var from := Vector3(main.sim.dwarf_cell(0))
	trees.sort_custom(func(a, b): return from.distance_to(a) < from.distance_to(b))
	if not await kit.pick_tool("fell"):
		return false
	var error := await kit.order_on_map(trees[0] + Vector3i.DOWN)
	if not trees[0] in main.sim.designated_blocks():
		return kit.fail("sounds: the tree at %s not ordered: %s" % [trees[0], error])
	heard.clear()
	strokes.clear()
	Engine.time_scale = ShotKit.FAST
	var start := kit.msec()
	while _heard("tree_land").is_empty():
		if kit.msec() - start > MOST * 1000.0:
			Engine.time_scale = 1.0
			return kit.fail("sounds: no tree heard to land: %s" % _names(heard))
		await main.get_tree().process_frame
	Engine.time_scale = 1.0
	var blows := heard.filter(func(one): return not one[0].begins_with("step_"))
	print("sounds: %s" % _names(blows))
	var want := strokes.map(func(_e): return "pick_wood") + ["tree_crack", "tree_land"]
	return blows.map(func(one): return one[0]) == want or kit.fail("sounds: %s heard for a tree felled" % _names(blows))


## The crash still goes on: Space holds it, and lets it go on.
func _pause() -> bool:
	main.sounds.tree_lands(main.rig.position)
	await kit.frames(1)
	var going: Array = main.sounds._voices.trees.filter(func(v): return v.playing)
	if going.is_empty():
		return kit.fail("sounds: no voice has the crash")
	var crash: AudioStreamPlayer3D = going[-1]
	for on in [true, false]:
		if not await kit.press_pause(on):
			return false
		await kit.frames(2)
		if crash.stream_paused != on:
			return kit.fail("sounds: the pause %s, not the sounds" % on)
	return true


func _key() -> bool:
	var layout := Layout.new(kit)
	main.set_minimap(true)
	for volume: float in [Sounds.VOLUMES[1], Sounds.VOLUMES[2], Sounds.VOLUMES[0]]:
		kit.click(main.sound_key.key.get_global_rect().get_center())
		await kit.frames(3)
		heard.clear()
		main.sounds.tree_gives(main.rig.position)
		var bus := AudioServer.get_bus_index(Sounds.BUS)
		if main.sounds.volume != volume or AudioServer.is_bus_mute(bus) != (volume == 0.0) or heard.is_empty() != (volume == 0.0):
			return kit.fail("sounds: volume %s, not %s, and heard %s" % [main.sounds.volume, volume, _names(heard)])
		await kit.park_mouse()
		if not await layout.hud_shot("134_sound_%d" % roundi(volume * 100.0)):
			return false
	return true


func _heard(begins: String) -> Array:
	return heard.filter(func(one): return one[0].begins_with(begins))


func _names(some: Array) -> String:
	return ", ".join(some.map(func(one): return one[0]))
