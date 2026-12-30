extends RefCounted
## Shots 67a to 67i, the tool bar (`--toolbar-only` runs it alone, in no other run), set up as
## layout.gd (seed 42, on the dwarves' level), whose helpers it
## borrows: each shot fails when two parts of the HUD overlap or one leaves the window
## (layout.gd `hud_shot`). On the map alone (main.gd set_view_2d): Dig, the start (67a; fails unless
## the bar's backing is opaque over the map, `_opaque`); Fell picked by its key (67b); the pointer
## on Stairs, its tip above it naming it and its use (67c; fails unless). The 3D view with its mini-map: the bar as on
## the map, Fell still selected (67e; fails unless); the pointer on Stairs, its tip (67f; fails
## unless); Ladder's key picks it, still in 3D (67g; fails unless). Its tip over the eye,
## then a click on it: the whole world, the
## bar greyed but the eye lit, the line above it saying why, and naming the tool under the pointer
## (67h; fails unless); a click on Cancel's cell cuts at the level again, with Cancel; 0 from the
## full-screen map goes to the whole world in 3D (fails unless). A contact sheet of the bar with each tool selected in
## turn, by its key (67i).

const ShotKit := preload("res://shots/kit.gd")
const Layout := preload("res://shots/layout.gd")
const ToolBar := preload("res://tool_bar.gd")
## A shot's crop of the bar: this much around it (the tip and the line above it fit).
const CROP_MARGIN := Vector2i(8, 44)

var kit: ShotKit
var main: Node3D
var layout: Layout


func _init(shot_kit: ShotKit) -> void:
	kit = shot_kit
	main = kit.main
	layout = Layout.new(shot_kit)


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
	main.sim.set_view_level(Layout.LEVEL)
	main.legend_on = false
	main.set_view_2d(true)
	layout.look_at(Layout.CENTRE)
	main.journal.tell("Shots: the journal, beside the tool bar")
	await kit.park_mouse()
	if not await kit.pick_tool("dig"):
		return false
	_measure("map, Dig")
	if not await _opaque() or not await layout.hud_shot("67a_bar_map"):
		return false
	if not await kit.pick_tool("fell"):
		return false
	await kit.seconds(0.3)  # the message laid out
	if not await layout.hud_shot("67b_bar_map_selected"):
		return false
	if not await _hover_tip("stairs") or not await layout.hud_shot("67c_bar_map_hover_tip"):
		return false
	await kit.park_mouse()
	return await _in_3d() and await _sheet()


## Prints the bar's size and place: its width is the report's measure.
func _measure(where: String) -> void:
	var bar: Rect2 = main.tools.get_global_rect()
	print("toolbar %s: bar %s, width %.0f, right edge %.0f" % [where, bar, bar.size.x, bar.end.x])


## The bar's backing, over the busy map, is opaque: left of the first cell, and right of the selected
## tool's short name (Dig), down the middle half of the bar, every pixel is the same with the map and
## without (a see-through backing lets the glyphs' colours through).
func _opaque() -> bool:
	await RenderingServer.frame_post_draw
	var image: Image = kit.node.get_viewport().get_texture().get_image()
	main.slice.modulate = Color.BLACK
	await _frames(2)
	await RenderingServer.frame_post_draw
	var without: Image = kit.node.get_viewport().get_texture().get_image()
	main.slice.modulate = Color.WHITE
	var bar: Rect2 = main.tools.get_global_rect()
	var xs: Array = range(int(bar.position.x) + 3, int(bar.position.x) + 12)
	xs.append_array(range(int(bar.end.x) - 44, int(bar.end.x) - 3))
	var worst := 0.0
	for y in range(int(bar.position.y + bar.size.y * 0.25), int(bar.position.y + bar.size.y * 0.75)):
		for x in xs:
			var c := image.get_pixel(x, y)
			var want := without.get_pixel(x, y)
			worst = maxf(worst, maxf(absf(c.r - want.r), maxf(absf(c.g - want.g), absf(c.b - want.b))))
	print("toolbar backing: worst channel changed by the map %.3f over %d columns" % [worst, xs.size()])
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
	var want: String = "%s  %s: %s" % [main._tools[i].key, main._tools[i].name, ToolBar.how(main._tools[i])]
	print("toolbar tip over %s: visible=%s '%s' at %s" % [id, tip.visible, text, tip.get_global_rect()])
	if not tip.visible or text != want or tip.get_global_rect().end.y > main.tools.get_global_rect().position.y:
		return kit.fail("toolbar shots: over %s the tip says '%s' (visible %s), not '%s' above the bar" % [
			id, text, tip.visible, want])
	if main.hover.get("hit", false):
		return kit.fail("toolbar shots: the map is hovered through the bar")
	return true


## The full-screen 3D view: the bar works as on the map; over the whole world it is greyed with its
## line, and a click on a cell there cuts at the level with that tool.
func _in_3d() -> bool:
	await kit.park_mouse()
	layout.open()
	await kit.seconds(0.8)
	if not _active_in_3d(main.tool_index("fell"), "the map"):
		return false
	_measure("3D")
	if not await layout.hud_shot("67e_bar_3d"):
		return false
	if not await _hover_tip("stairs") or not await layout.hud_shot("67f_bar_3d_hover_tip"):
		return false
	await kit.park_mouse()
	var ladder: int = main.tool_index("ladder")
	kit.key(main.tool_key(main._tools[ladder]))
	await kit.seconds(0.3)
	if not _active_in_3d(ladder, "Ladder's key") or not await layout.hud_shot("67g_bar_3d_key"):
		return false
	var eye: Vector2 = main.tools.eye.get_global_rect().get_center()
	kit.hover(eye)
	await _frames(3)
	if not main.tools.tip.visible or not main.tools.tip.get_child(0).text.begins_with("0  View"):
		return kit.fail("toolbar shots: no tip over the eye")
	kit.click(eye)
	await kit.park_mouse()
	await kit.seconds(0.3)
	if not main.looking or main._tools_on() or not main.tools.is_lit(ToolBar.LOOK):
		return kit.fail("toolbar shots: a click on the eye does not put the tool down on its level")
	kit.click(eye)
	await kit.park_mouse()
	await kit.seconds(0.3)
	if main.world.level_mode():
		return kit.fail("toolbar shots: a second click on the eye does not show the whole world")
	var line: Label = main.tools.line
	print("toolbar whole world: greyed=%s line='%s'" % [main.tools.greyed, line.text])
	if not main.tools.greyed or not line.visible or not line.text.begins_with("Pick a tool") \
			or not main.tools.is_lit(ToolBar.LOOK) or main.tools.is_lit(ladder) \
			or main.tools.shown_name() != ToolBar.LOOK_NAME:
		return kit.fail("toolbar shots: over the whole world the bar is not greyed with its line and the eye lit")
	var cancel: int = main.tool_index("cancel")
	var at: Vector2 = main.tools.cell(cancel).get_global_rect().get_center()
	kit.hover(at)
	await _frames(3)
	var want: String = "%s %s" % [main._tools[cancel].key, main._tools[cancel].name]
	if not line.text.begins_with(want) or main.tools.tip.visible:
		return kit.fail("toolbar shots: over a greyed cell the line says '%s', not '%s…' (tip %s)" % [
			line.text, want, main.tools.tip.visible])
	if not await layout.hud_shot("67h_bar_3d_whole_world"):
		return false
	kit.click(at)
	await kit.seconds(0.3)
	if not _active_in_3d(cancel, "a click on Cancel's cell"):
		return false
	main.set_view_2d(true)
	await kit.seconds(0.3)
	kit.key(KEY_0)
	await kit.seconds(0.3)
	if main.view_2d or not main.looking or not main.tools.is_lit(ToolBar.LOOK):
		return kit.fail("toolbar shots: 0 on the full-screen map does not show its level in 3D, to look only")
	await kit.park_mouse()
	return true


## The full-screen 3D view shown, cut at the level, tool `index` picked and lit, the bar not greyed;
## fails unless, after `what`.
func _active_in_3d(index: int, what: String) -> bool:
	print("toolbar 3d: %s view_2d=%s tool=%d greyed=%s lit=%s" % [what, main.view_2d,
		main.sim.tool(), main.tools.greyed, main.tools.is_lit(index)])
	if main.view_2d or not main.world.level_mode() or main.sim.tool() != index or main.tools.greyed \
			or not main.tools.is_lit(index) or main.tools.line.visible:
		return kit.fail("toolbar shots: after %s, the 3D view's bar is not active with %s" % [what,
			main._tools[index].name])
	return true


## The bar with each tool selected in turn by its key, on the map alone, cropped: a contact sheet.
func _sheet() -> bool:
	main.set_view_2d(true)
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
