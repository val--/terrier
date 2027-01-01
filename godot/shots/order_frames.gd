extends "res://shots/room_stairs.gd"
## Shot 131 (`--order-frames-only`, in no other run): the fort of fort.gd dug on the seed-42 world and a room 2 high beside it, all its walls ordered
## dug, with stairs and ladders. Fails unless, from the eight turns of the camera, the picture is the same whatever order the markers were made in
## (order_markers.gd DRAW_ORDER): two that cross in a corner, as far from the camera as each other, were drawn in an order that changed by itself.


## In how many orders the markers are made, at each turn.
const SHUFFLES := 6


func _shape_it() -> bool:
	while main.room_layout._room_height > 2:
		kit.key(KEY_PAGEDOWN)
		await kit.frames(3)
	return true


func _dig_it() -> bool:
	var room: Dictionary = main.room_layout._check_room()
	kit.key(KEY_ENTER)
	await kit.frames(4)
	await kit.park_mouse()
	if not await kit.step_until(func(): return main.sim.designated_blocks().is_empty(), Fort.DIG_LIMIT):
		return kit.fail("order frames shots: the room is not dug")
	kit.put_aside()
	kit.settle_effects()
	for dwarf in main.dwarves:  # his hatched silhouette, in several pieces, has shades of its own
		for shape: Node in dwarf.find_children("*", "GeometryInstance3D", true, false):
			shape.layers = 0
	var given := 0
	var end: Vector3i = room.high + Vector3i.ONE
	main.set_tool(main.tool_index("stairs"))
	for z in [room.low.z, end.z - 1]:
		given += int(main.sim.order(Vector3i(end.x, room.low.y, z), Vector3i.RIGHT).is_empty())
	for x in [room.low.x, end.x - 2]:
		given += int(main.sim.order_ladder(Vector3i(x, room.low.y, room.low.z + 1), room.low.y - 2).ok)
	for y in range(room.low.y, end.y):
		for x in range(room.low.x - 1, end.x + 1):
			for z in range(room.low.z - 1, end.z + 1):
				if x < room.low.x or z < room.low.z or x == end.x or z == end.z:
					given += int(main.sim.order_dig(Vector3i(x, y, z)).is_empty())
	print("order frames: %s to %s, %d walls ordered" % [room.low, room.high, given])
	if given < 20:
		return kit.fail("order frames shots: only %d orders taken" % given)
	main.markers._refresh_markers()
	main.rig.position = Vector3(room.low + room.high) / 2.0
	main.rig.set_zoom(9.0)
	await kit.frames(20)
	seed(1)
	var most := 0
	for turn in 8:
		main.rig._turned = turn
		main.rig.set_angle(main.rig.angle)
		await kit.frames(4)
		main.markers._fit_markers()
		await kit.frames(4)
		var first: PackedInt32Array = await _picture()
		if turn == 0:
			await kit.shot("131_order_frames")
		var differ: Array[int] = []
		for i in SHUFFLES:
			_make_in_another_order()
			await kit.frames(2)
			differ.append(_unlike(first, await _picture()))
		print("order frames: turn %d, pixels that differ made in another order: %s" % [turn, differ])
		most = maxi(most, differ.max())
	return true if most == 0 else kit.fail("order frames shots: %d pixels change with the order the markers were made in" % most)


func _make_in_another_order() -> void:
	var markers: Node = main.get_node(^"Markers")
	var all := markers.get_children()
	for marker in all:
		markers.remove_child(marker)
	all.shuffle()
	for marker in all:
		markers.add_child(marker)


## The picture's pixels, a number each.
func _picture() -> PackedInt32Array:
	await RenderingServer.frame_post_draw
	var image: Image = main.get_viewport().get_texture().get_image()
	image.convert(Image.FORMAT_RGBA8)
	return image.get_data().to_int32_array()


func _unlike(a: PackedInt32Array, b: PackedInt32Array) -> int:
	var n := 0
	if a != b:
		for i in a.size():
			n += int(a[i] != b[i])
	return n
