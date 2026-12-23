extends RefCounted
## Shots 67a to 67i, the tool bar (`--toolbar-only` runs it alone, in no other run), set up as
## map_first.gd (seed 42, the map-first layout, the map on the dwarves' level), whose helpers it
## borrows: each shot fails when two parts of the HUD overlap or one leaves the window
## (map_first.gd `_shot`). On the map alone (the 3D view hidden): Dig, the start (67a; fails unless
## the bar's backing is opaque over the map, `_opaque`); Fell picked by its key (67b); the pointer
## on Ramp up, its tip above it naming it and its use (67c; fails unless). The split: the bar inside
## the map half with a margin (67d; fails unless). The full-screen 3D view (Tab): the bar greyed,
## Fell still marked, the line above it saying the view is look-only and how to go back (67e; fails
## unless); the pointer on Ramp down: the line names it, no tip (67f; fails unless). Ladder's key
## there: back on the map with Ladder (67g; fails unless); Tab, and a click on Cancel's cell: back on
## the map with Cancel (67h; fails unless). A contact sheet of the bar with each tool selected in
## turn, by its key (67i).

const ShotKit := preload("res://shots/kit.gd")
const MapFirst := preload("res://shots/map_first.gd")
const ToolBar := preload("res://tool_bar.gd")
## A shot's crop of the bar: this much around it (the tip and the line above it fit).
const CROP_MARGIN := Vector2i(8, 44)

var kit: ShotKit
var main: Node3D
var map_first: MapFirst


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	map_first = MapFirst.new(shot_kit)


func run() -> bool:
	if main.sim.seed != 42:
		return kit.fail("toolbar shots: made for seed 42, not %d" % main.sim.seed)
	var view: Vector2 = main.get_viewport().get_visible_rect().size
	print("toolbar window %s" % view)
	main.sim.set_dwarf_count(3)
	main.sim.set_free_time(false)
	main.add_dwarf_views()
	main._refresh_markers()
	main.slice.lively = false
	main.rig.follow = null
	main.sim.set_view_level(MapFirst.LEVEL)
	main.map_first = true
	main.legend_on = false
	main.set_view_2d(true)
	map_first._look_at(MapFirst.CENTRE)
	main.set_inset(main.INSET_HIDDEN)
	main.journal.tell("Shots: the journal, beside the tool bar")
	await kit.park_mouse()
	if not await kit.pick_tool("dig"):
		return false
	_measure("map, Dig")
	if not await _opaque() or not await map_first._shot("67a_bar_map"):
		return false
	if not await kit.pick_tool("fell"):
		return false
	await kit.seconds(0.3)  # the message laid out
	if not await map_first._shot("67b_bar_map_selected"):
		return false
	if not await _hover_tip("ramp_up") or not await map_first._shot("67c_bar_map_hover_tip"):
		return false
	await kit.park_mouse()
	main.set_inset(main.INSET_SPLIT)
	await kit.seconds(0.3)
	_measure("split")
	var bar_end: float = main.tools.get_global_rect().end.x
	if bar_end > main._map_rect().end.x - 12.0:
		return kit.fail("toolbar shots: in the split the bar ends at x %.0f, past the map half (%.0f) less 12" % [
			bar_end, main._map_rect().end.x])
	if not await map_first._shot("67d_bar_split"):
		return false
	return await _in_3d() and await _sheet()


## Prints the bar's size and place: its width is the report's measure.
func _measure(where: String) -> void:
	var bar: Rect2 = main.tools.get_global_rect()
	print("toolbar %s: bar %s, width %.0f, right edge %.0f" % [where, bar, bar.size.x, bar.end.x])


## The bar's backing, over the busy map, is the HUD's opaque panel: left of the first cell, and
## right of the selected tool's short name (Dig) over the map's glyphs, down the middle half of
## the bar, every pixel is HUD_PANEL (a see-through backing lets the glyphs' colours through).
func _opaque() -> bool:
	await RenderingServer.frame_post_draw
	var image: Image = kit.node.get_viewport().get_texture().get_image()
	var bar: Rect2 = main.tools.get_global_rect()
	var xs: Array = range(int(bar.position.x) + 1, int(bar.position.x) + 4)
	xs.append_array(range(int(bar.end.x) - 44, int(bar.end.x) - 1))
	var want: Color = main.HUD_PANEL
	var worst := 0.0
	for y in range(int(bar.position.y + bar.size.y * 0.25), int(bar.position.y + bar.size.y * 0.75)):
		for x in xs:
			var c := image.get_pixel(x, y)
			worst = maxf(worst, maxf(absf(c.r - want.r), maxf(absf(c.g - want.g), absf(c.b - want.b))))
	print("toolbar backing: worst channel off HUD_PANEL %.3f over %d columns" % [worst, xs.size()])
	if worst > 0.01:  # opaque: 0.002 (rounding); at alpha 0.86: 0.025
		return kit.fail("toolbar shots: the bar's backing lets the map through (%.3f off)" % worst)
	return true


## The pointer on tool `id`'s cell: its tip shows above the bar, naming it and how it is used.
func _hover_tip(id: String) -> bool:
	var i: int = main.tool_index(id)
	kit.hover(main.tools.cell(i).get_global_rect().get_center())
	await _frames(3)
	var tip: PanelContainer = main.tools.tip
	var text: String = tip.get_child(0).text
	var want: String = "%d  %s: %s" % [i + 1, main._tools[i].name, ToolBar.how(main._tools[i])]
	print("toolbar tip over %s: visible=%s '%s' at %s" % [id, tip.visible, text, tip.get_global_rect()])
	if not tip.visible or text != want or tip.get_global_rect().end.y > main.tools.get_global_rect().position.y:
		return kit.fail("toolbar shots: over %s the tip says '%s' (visible %s), not '%s' above the bar" % [
			id, text, tip.visible, want])
	if main.hover.get("hit", false):
		return kit.fail("toolbar shots: the map is hovered through the bar")
	return true


## The full-screen 3D view: the bar greyed with its line, a hovered cell named in the line; a key
## and a click on a cell there go back to the map with that tool.
func _in_3d() -> bool:
	await kit.park_mouse()
	kit.key(KEY_TAB)
	await kit.seconds(0.8)
	var fell: int = main.tool_index("fell")
	var line: Label = main.tools.line
	print("toolbar 3d: view_2d=%s greyed=%s line='%s' fell lit=%s" % [main.view_2d, main.tools.greyed,
		line.text, main.tools.is_lit(fell)])
	if main.view_2d or not main.tools.visible or not main.tools.greyed or not line.visible \
			or not line.text.contains("look-only") or not line.text.contains("go back to the map") \
			or not main.tools.is_lit(fell):
		return kit.fail("toolbar shots: the 3D view's bar is not greyed with its line and Fell marked")
	if main.help.text.replace(main.NO_BREAK, " ").contains("to look only"):
		return kit.fail("toolbar shots: the 3D help still says it is look-only beside the bar's line")
	_measure("3D")
	if not await map_first._shot("67e_bar_3d"):
		return false
	var ramp_down: int = main.tool_index("ramp_down")
	kit.hover(main.tools.cell(ramp_down).get_global_rect().get_center())
	await _frames(3)
	var want: String = "%d %s" % [ramp_down + 1, main._tools[ramp_down].name]
	print("toolbar 3d hover: line='%s' tip=%s" % [line.text, main.tools.tip.visible])
	if not line.text.begins_with(want) or main.tools.tip.visible:
		return kit.fail("toolbar shots: over a greyed cell the line says '%s', not '%s…' (tip %s)" % [
			line.text, want, main.tools.tip.visible])
	if not await map_first._shot("67f_bar_3d_hover"):
		return false
	await kit.park_mouse()
	# Ladder's key in the 3D view: the map, with Ladder (the real key, not kit.pick_tool, which
	# goes back to 3D).
	var ladder: int = main.tool_index("ladder")
	kit.key(KEY_1 + ladder)
	await kit.seconds(0.3)
	if not await _back_on_map(ladder, "Ladder's key") or not await map_first._shot("67g_bar_key_back_on_map"):
		return false
	kit.key(KEY_TAB)
	await kit.seconds(0.5)
	if main.view_2d:
		return kit.fail("toolbar shots: Tab did not go to the 3D view again")
	var cancel: int = main.tool_index("cancel")
	kit.click(main.tools.cell(cancel).get_global_rect().get_center())
	await kit.seconds(0.3)
	if not await _back_on_map(cancel, "a click on Cancel's cell") or not await map_first._shot("67h_bar_click_back_on_map"):
		return false
	await kit.park_mouse()
	return true


## The map shown, tool `index` picked and lit, the bar not greyed; fails unless, after `what`.
func _back_on_map(index: int, what: String) -> bool:
	print("toolbar back: %s view_2d=%s tool=%d greyed=%s lit=%s message='%s'" % [what, main.view_2d,
		main.sim.tool(), main.tools.greyed, main.tools.is_lit(index), main.message.text])
	if not main.view_2d or main.sim.tool() != index or main.tools.greyed or not main.tools.is_lit(index) \
			or main.tools.line.visible:
		return kit.fail("toolbar shots: in the 3D view, %s did not go back to the map with %s" % [what,
			main._tools[index].name])
	return true


## The bar with each tool selected in turn by its key, on the map alone, cropped: a contact sheet.
func _sheet() -> bool:
	main.set_inset(main.INSET_HIDDEN)
	await kit.park_mouse()
	var frames: Array[Image] = []
	for t in main._tools:
		if not await kit.pick_tool(t.id):
			return false
		await RenderingServer.frame_post_draw
		var bar := Rect2i(main.tools.get_global_rect())
		var crop := Rect2i(bar.position - CROP_MARGIN, bar.size + CROP_MARGIN * 2)
		crop = crop.intersection(Rect2i(Vector2i.ZERO, Vector2i(main.get_viewport().get_visible_rect().size)))
		frames.append(kit.node.get_viewport().get_texture().get_image().get_region(crop))
	kit.save_sheet("67i_bar_each_tool", frames, -1, "", 1)
	return await kit.pick_tool("dig")


func _frames(n: int) -> void:
	for i in n:
		await kit.node.get_tree().process_frame
