extends RefCounted
## Shots 132a to 132g (`--wall-sides-only --world=128`, in no other run): on the seed-42 world, 128 across, a cliff at least two levels high looked at cut one level over its
## foot, the game paused. Fails unless the side of each of its blocks gives, with the dig tool, that block on its own level; a click there orders it
## and the view goes to its level; from over it again the cancel tool takes the order off by the same side; a drag along the foot orders the row; and the
## floor before it is still a floor, and the block a dwarf is on his way to is marked before he strikes it;
## looking only, the sides in the open are hatched with the tops.

const ShotKit := preload("res://shots/kit.gd")
## How many blocks side by side the cliff's foot has.
const WIDE := 3

var kit: ShotKit
var main: Node3D


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main


func run() -> bool:
	if not await kit.press_pause(true):  # the view still glides, as with a player
		return false
	if not main._level_cut():
		kit.key(KEY_L)
		await kit.frames(3)
	var foot := _find_cliff()
	if foot == Vector3i.MIN:
		return kit.fail("wall sides: no cliff %d wide and 2 high in the open" % WIDE)
	if not await kit.pick_tool("dig"):
		return false
	main.sim.set_view_level(foot.y + 1)
	main.rig.follow = null
	main.rig.set_angle(-45.0)
	for turn in 8:  # from where the cliff faces
		main.rig._turned = turn
		main.rig.set_angle(-45.0)
		await kit.frames(3)
		if main.camera.global_basis.z.dot(Vector3(_out)) > 0.6:
			break
	main.rig.position = Vector3(foot + _along) + Vector3.UP
	main.rig.set_zoom(12.0)
	await kit.frames(20)  # the view glides to its level
	for i in WIDE:
		for up in 2:
			var block := foot + _along * i + Vector3i.UP * up
			var at := _side(block)
			kit.hover(at)
			await kit.frames(2)
			if main.hover.get("block") != block or not main.hover.dig_error.is_empty():
				return kit.fail("wall sides: the side of %s gives %s (%s)" % [block, main.hover.get("block"), main.hover.get("dig_error")])
			var told: String = (main._aim_tag.get_child(0) as Label).text
			if not told.ends_with("level %s" % main.sim.level_name(block.y)):
				return kit.fail("wall sides: %s is told as '%s'" % [block, told])
	var floor_at: Vector2 = main.camera.unproject_position(Vector3(foot + _out) + Vector3(0.5, 0.0, 0.5))
	kit.hover(floor_at)
	await kit.frames(2)
	if main.hover.get("wall", false) or main.hover.block.y >= foot.y:
		return kit.fail("wall sides: the floor gives %s" % main.hover.get("block"))
	kit.hover(_side(foot + _along))
	await kit.frames(3)
	await kit.shot("132a_side_from_above")
	var mid := foot + _along
	kit.click(_side(mid))
	await kit.frames(20)  # the view glides to its level
	if not _ordered([mid], "a click on it"):
		return false
	if main.sim.view_level() != foot.y:
		return kit.fail("wall sides: the view stays on level %d" % main.sim.view_level())
	if not await _from_above("cancel"):
		return false
	kit.click(_side(mid))
	await kit.frames(5)
	if not _ordered([], "the cancel tool on it") or main.sim.view_level() != foot.y + 1:
		return false
	if not await kit.pick_tool("dig"):
		return false
	var row: Array[Vector3i] = []
	for i in WIDE:
		row.append(foot + _along * i)
	kit.press(_side(row[0]), true)
	await kit.frames(3)
	kit.hover(_side(row[-1]))
	await kit.frames(3)
	await kit.shot("132b_drag_along")
	kit.press(_side(row[-1]), false)
	await kit.frames(20)  # the view glides to its level
	if not _ordered(row, "a drag along it"):
		return false
	if not await _from_above("dig"):
		return false
	kit.put_aside()
	await kit.frames(3)
	await kit.shot("132c_ordered_from_above")
	kit.key(KEY_PAGEDOWN)
	await kit.frames(3)
	for deep in range(1, 5):
		main.sim.order_dig(foot + _along - _out * deep)
	main.markers._refresh_markers()
	await kit.frames(20)
	await kit.shot("132d_tunnel_ordered")
	main.rig.turn_view(1)  # from aside: the sides of what is to be dug, through the rock
	await kit.frames(20)
	await kit.shot("132e_tunnel_from_aside")
	kit.key(KEY_SPACE)
	if not await kit.until(func(): return not main.sim.dwarf_target(0).is_empty() and main.sim.dwarf_activity(0) == "walking", 20.0):
		return kit.fail("wall sides: nobody goes to dig")
	kit.key(KEY_SPACE)
	for i in 30:  # at its brightest
		await kit.frames(1)
		if main._work_marks._box.material.get_shader_parameter("beat") > 0.85:
			break
	if not main._work_marks._marks[0].visible or main._work_marks._marks[0].get_instance_shader_parameter("taken") != 1.0:
		return kit.fail("wall sides: the block he goes to is not marked")
	await kit.shot("132f_taken")
	kit.key(KEY_0)
	await kit.frames(20)
	await kit.shot("132g_hatched_on_its_face")
	var open: int = main.sim.open_sides(main.sim.loose_orders(main.sim.view_level())).size() / 2
	if not main._work_signs.visible or open == 0 or main._work_signs._sides.multimesh.instance_count != open:
		return kit.fail("wall sides: looking only, %d sides hatched, %d in the open" % [main._work_signs._sides.multimesh.instance_count, open])
	return true


## The level over the foot, `tool` in hand.
func _from_above(tool: String) -> bool:
	if not await kit.pick_tool(tool):
		return false
	kit.key(KEY_PAGEUP)
	await kit.frames(3)
	if main.sim.view_level() != _foot_level + 1:
		return kit.fail("wall sides: PgUp goes to level %d" % main.sim.view_level())
	await kit.frames(20)  # the view glides to its level
	return true


var _foot_level := 0
## The way the cliff faces, and along it.
var _out := Vector3i.ZERO
var _along := Vector3i.ZERO


## Where the middle of the side `block` shows is on screen.
func _side(block: Vector3i) -> Vector2:
	return main.camera.unproject_position(Vector3(block) + Vector3.ONE * 0.5 + Vector3(_out) * 0.52)


func _ordered(want: Array, what: String) -> bool:
	var got: Array = Array(main.sim.designated_blocks())
	got.sort()
	want.sort()
	print("wall sides: %s, orders %s, '%s'" % [what, got, main.message.text])
	return got == want or kit.fail("wall sides: %s orders %s, not %s (%s)" % [what, got, want, main.message.text])


## The first block of a row of WIDE side by side along `_along`, facing `_out`, two levels of rock or more over a floor in the open.
func _find_cliff() -> Vector3i:
	var size: Vector3i = main.sim.world_size()
	main.sim.set_view_level(size.y - 1)
	main.set_tool(main.tool_index("cancel"))  # the cheapest to ask with
	var tops := PackedInt32Array()  # of each column, its ground; -1 where it is a ramp
	for z in size.z:
		for x in size.x:
			var hit: Dictionary = main.slice.pick((Vector2(x, z) + Vector2(0.5, 0.5)) * main.slice.cell_size())
			tops.append(hit.block.y if hit.hit and hit.ramp == Vector3i.ZERO else -1)
	for out: Vector3i in [Vector3i.LEFT, Vector3i.RIGHT, Vector3i.FORWARD, Vector3i.BACK]:
		var along := Vector3i(absi(out.z), 0, absi(out.x))
		for z in range(6, size.z - 6):
			for x in range(6, size.x - 6):
				var at := z * size.x + x
				var front := out.z * size.x + out.x
				var ground := tops[at + front]
				var all := ground > 0
				for i in WIDE:
					var here := at + i * (along.z * size.x + along.x)
					all = all and tops[here] >= ground + 2 and tops[here + front] == ground
				if all:
					_foot_level = ground + 1
					_out = out
					_along = along
					return Vector3i(x, _foot_level, z)
	return Vector3i.MIN
