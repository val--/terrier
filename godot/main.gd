extends Node3D
## Thin glue: forwards frame time to the Rust TerrierSim, clicks and hover to the 2D map
## (TerrierSlice), places props, shows feedback. Tab switches views; the simulation ticks the same
## way in both. Logic lives in Rust. Orders are given on the map only: the full-screen 3D view is
## for looking (camera, level, cut), and a click there only says so.
## Both views show one level (TerrierSim.view_level): the map always, the 3D view in level mode
## (L), where everything above it is cut away. The digit keys pick the map's tool, a key being the
## tool's place on the tool bar (tool_bar.gd; the order is `Tool::ALL` in tool.rs): five orders,
## given by a click (the two digs and the felling also over a rectangle, by dragging), the
## stockpile, laid out by dragging a rectangle (a drag that starts on a stockpile cell takes
## cells out), the ladder: a click places it on a cell, PgDn / PgUp set its depth and way (from
## the level it was placed on to the level shown), the next click orders it, Esc or a right click
## drops it (ladder_click); and the cancel tool, whose click or drag cancels the orders the map
## shows in the cell or the rectangle (end_drag). R turns the ramp a ramp tool would carve. Hovering a ladder outlines it
## and names the levels it links.
## With the cut on, the level line also says where the level is against the surface at the view
## centre, with a gauge.
## F6 switches the map between its lively look (motion and light, the default) and the plain one;
## F7 adds scanlines and a vignette to the lively look (TerrierSlice, lively.rs).
## F8 (or `--ghost-terrain`) shows the terrain above the level cut as a ghost outdoors (a trial,
## off by default; _update_ghost).
## Map first (`map_first`, a prototype; README "Map first"): beside the map, a 3D view shows the
## same place for the eye only: the split (the start: the map left, the 3D view upper right, the
## journal under it), an inset in the top right corner, or hidden. One zoom drives the map and the
## 3D view (_link_zoom).
## Space pauses the game and resumes it (game_speed.gd: game time stops, the player's camera, HUD
## and orders do not); while paused, a "Paused" label at the top centre and a gold edge around the
## map and the 3D view say so (_layout_hud).

const OK_COLOR := Color(1, 0.86, 0.3, 0.4)
## The grey-blue of a hover where the order is refused, and of a drag or ladder level that orders
## nothing.
const GREY_BLUE := Color(0.6, 0.7, 0.85)
const NOPE_COLOR := Color(GREY_BLUE, 0.22)
## A refused order: the flash on a refused click, and a ramp tool's hover where its order is
## refused. A deep, nearly opaque red, apart from the orange dig markers (a lighter red, half
## transparent over the grass, read as orange).
const REFUSED_COLOR := Color(0.86, 0.04, 0.08, 0.92)
# Keys are matched by position (physical keycode, named after US QWERTY), so one press does
# one thing on any layout; the help shows the labels of the active layout (ZQSD on AZERTY).
## The full-screen 3D view's: the line above its greyed tool bar says it is look-only
## (tool_bar.gd `line`). In every help, {tool_keys}, {drag_keys} and {ladder_how} come from the
## tools (_update_help).
const HELP_3D := "{Q} / {E}: rotate   Wheel or +/-: zoom   {W}{A}{S}{D} or middle drag: pan   {F}: follow dwarf   Space: pause\n{L}: level cut on / off   PgUp / PgDn or {T} / {G}: level up / down   Tab: {tab}   F3: performance   F4: camera shake   F8: ghost terrain"
const HELP_2D := "Left click: use the tool on the block the cell shows ({drag_keys}: drag for an area)   {tool_keys}: tool   {R}: turn ramp   PgUp / PgDn, {T} / {G} or {E} / {Q}: level   Space: pause\nWheel or +/-: zoom   {W}{A}{S}{D} or middle drag: pan   Tab: {tab}   F3: performance   F6: lively / plain map   F7: scanlines   {K}: legend   {ladder_how}"
## The map-first layout's third help line, for the 3D view.
const HELP_INSET := "\n3D view, to look only: {V}: split / hidden / small   over it: {Q} / {E} rotate, middle drag pan   it pans and zooms with the map   F8: ghost terrain"
## The help's space inside a group, where a wrap never breaks (_whole_groups); the shots read the
## help with it turned back into a space.
const NO_BREAK := "\u00a0"
## The map's help in the split, whose map part has room for two lines: the main keys, and {H} for
## all of them (help_full); in the full help there, {H} for this one again.
const HELP_SPLIT := "Left click: use the tool   {tool_keys}: tool   {R}: turn ramp   PgUp / PgDn: level\nWheel: zoom   {W}{A}{S}{D}: pan   {V}: 3D split / hidden / small   Space: pause   {H}: all keys"
const HELP_SPLIT_BACK := "   {H}: fewer keys"
## inset_size's states; V goes from the split (the start) to hidden, the small inset, the split.
const INSET_HIDDEN := 0
const INSET_SMALL := 1
const INSET_SPLIT := 2
## The small inset's width, a share of the view's width; its height keeps the view's aspect.
const INSET_SMALL_WIDTH := 1.0 / 3.0
## How fast the inset's view closes on the map's centre, per second (exponential, as follow mode).
const INSET_TRACK_RATE := 10.0
## The split: the right column's share of the window's width (the 3D view over the journal), the
## map the rest; the 3D view's share of the column's height, the journal the rest. At 1280 x 720:
## the map 768 x 720, the 3D view 512 x 540 (510 x 538 drawn, inside its border), the journal
## 512 x 180 (6 lines and its title).
const SPLIT_RIGHT := 0.4
const SPLIT_3D := 0.75
const INSET_BORDER := Color(0.85, 0.82, 0.74, 0.9)
## While paused, the gold edge's width (pixels) around the map's part of the screen and the 3D view.
const PAUSE_EDGE := 3
## The bottom message (a toast) keeps this many pixels clear of the tool bar where it can
## (_layout_hud).
const MESSAGE_ROOM := 12.0
## A normal game (no --shots, no --bench*) starts on a world this many cells across; --world=N
## overrides it. The sim's own default (48) is untouched: the shots, the benches and the tests
## keep it.
const GAME_WORLD_SIDE := 128
## At the start, the map shows the first dwarf at least this many cells inside its edges (_ready).
const START_MARGIN := 8.0
## Markers and the hover box stop this far above the level cut (they would hide it).
const CUT_MARGIN := 0.03
## An item in 3D: a small grey box on the floor, one per pebble (_refresh_items).
const PEBBLE_SIZE := Vector3(0.2, 0.13, 0.17)
## Where the placeholder dwarf (no model file) holds the item he carries; the model holds it in
## his hands (DwarfView.hold_point): a pebble sitting on top of his right shoulder, as far
## out as the carried log (CARRIED_LOG_AT) and a little behind, clear of his beard and face from
## every side, its top under his helmet's brim (0.86 m up there) (his feet at the origin, facing +z).
const CARRIED_AT := Vector3(-0.29, 0.72 + PEBBLE_SIZE.y / 2.0, -0.13)
## A ration in 3D: a squat burlap sack, flat pale tan (apart from the stones' grey and the logs'
## brown), one per ration as the pebbles (_refresh_items); a carried one sits as a pebble does.
const SACK_SIZE := Vector3(0.2, 0.15, 0.2)
const SACK_COLOR := Color("c9ae78")
## A log in 3D: a brown cylinder with pale cut ends, about as thick as a tree's trunk (props.gd)
## and two thirds of a block long, lying on the floor (_refresh_items).
const LOG_RADIUS := 0.1
const LOG_LENGTH := 0.65
const LOG_COLOR := Color("8a5a32")
const LOG_END_COLOR := Color("e8cf9c")
## Where the logs of a cell lie, in the order they come, in log radii from the cell's centre:
## across the pile, and up. Two lie side by side, five make a pile of three with two on top, all
## inside the cell whichever way the pile is turned.
const LOG_PILE: Array[Vector2] = [Vector2(0, 0), Vector2(-2.05, 0), Vector2(2.05, 0),
	Vector2(-1.03, 1.78), Vector2(1.03, 1.78)]
## A carried log on the placeholder's right shoulder (the model's: DwarfView.hold_point), along his facing, so it sticks out before and behind him,
## clear of his head (the model's is 0.2 m either side of its middle, from 0.85 m up).
const CARRIED_LOG_AT := Vector3(-0.29, 0.79, 0.0)
## A felled tree's prop tips over this long (seconds), away from the dwarf who felled it or the
## open side across (TerrierSim.tree_fall), until its crown rests on the ground (Props.rest_angle);
## it lies there FELL_REST, then shrinks away and goes. With no side open it sinks where it
## stands, as long (_fell_prop).
const FELL_TIME := 0.6
const FELL_REST := 0.25
## A queued fell order's marker: a sleeve of the markers' orange around the tree's trunk, up its
## bare part in its own cell (the crowns start higher), so the dwarf chopping it beside the trunk
## stays in sight.
const FELL_MARKER_SIZE := Vector3(0.42, 0.9, 0.42)
## A crown between the camera and a dwarf, an item or an order is thinned (tree.gdshader `thin`:
## this share of its pixels left out), so the player sees who works under it and what lies there:
## its axis, from CROWN_FROM of the tree's height (where the crowns start) up to its middle
## (1.1 m under the top), passing within CROWN_REACH metres of the thing, across the view
## (_thin_crowns). A dwarf is looked at by his head (DWARF_LOOK up), what a low tier hides first.
const CROWN_THIN := 0.6
const CROWN_REACH := 1.6
const CROWN_FROM := 0.5
const DWARF_LOOK := 0.9
## Crowns stand up towards the camera: the columns looked in for a point's are this far ahead of
## it along the view.
const CROWN_AHEAD := 2.5
## _tree_squares' squares: this many columns a side.
const TREE_SQUARE := 8
## A stockpile cell in 3D: a flat tile of this tint on its floor (the map's quiet mauve, lighter).
const STOCKPILE_TINT := Color(0.56, 0.32, 0.66, 0.85)
## Queued orders in 3D: their markers (the orange of their see-through silhouette, xray.gd).
const ORDER_COLOR := XRay.ORDER
## A ladder order's ghost ladder (_fit_ghost): the orders' orange made almost white and opaque, so
## its rails and rungs read over the order's own box.
const LADDER_GHOST_COLOR := Color(1.0, 0.95, 0.82, 1.0)
## A dig tool's drag in 3D (drag_box.gdshader): a deeper orange than the markers, a thin fill
## that leaves the blocks it selects in sight, and a strong edge. Transparent surfaces blend in
## linear light, before the tonemap and the sRGB encoding, which lift what a bright colour adds
## to dark ground: alpha 0.2 turned the dark rock cap a solid red-brown. 0.1 reads as a light
## tint over the cap and over grass alike.
const DRAG_ORANGE := Color(1, 0.36, 0)
const DRAG_FILL := Color(DRAG_ORANGE, 0.1)
const DRAG_EDGE := Color(DRAG_ORANGE, 0.95)
## The same when the drag's rectangle has nothing the tool's order would take: the grey-blue of a
## refused hover.
const DRAG_NOTHING_FILL := Color(GREY_BLUE, 0.1)
const DRAG_NOTHING_EDGE := Color(GREY_BLUE, 0.95)
## The ladder tool's preview in 3D: a box over each block the ladder it would order digs, in the
## drag's orange, and over the block it stops on, grey-blue; seen through the terrain (the blocks
## under the level's floor too: _show_ladder_3d).
const LADDER_FILL := Color(DRAG_ORANGE, 0.5)
const LADDER_STOP := Color(GREY_BLUE, 0.5)

@onready var sim: TerrierSim = $Sim
@onready var world: TerrierView = $World
@onready var slice: TerrierSlice = $Slice
@onready var map_camera: Camera2D = $Slice/Camera
@onready var rig: Node3D = $CameraRig
@onready var camera: Camera3D = $CameraRig/Camera3D
@onready var highlight: MeshInstance3D = $Highlight
@onready var help: Label = $HUD/Help
@onready var level_label: Label = $HUD/Level
@onready var message: Label = $HUD/Message
## The tool bar, bottom left (tool_bar.gd): shown in every view, greyed in the full-screen 3D view.
var tools: ToolBar
## While the game is paused (Space, game_speed.gd), in every view: the "Paused" label, top centre
## under the help, and the gold edges around the map's part of the screen and the 3D view
## (_build_pause_mark, placed by _layout_hud).
var pause_mark: PanelContainer
var _pause_edges: Array[Panel] = []

const DwarfView := preload("res://dwarf_view.gd")
const DigFeel := preload("res://dig_feel.gd")
const LevelGauge := preload("res://level_gauge.gd")
const Journal := preload("res://journal.gd")
const ToolBar := preload("res://tool_bar.gd")
const XRay := preload("res://xray.gd")
const GameSpeed := preload("res://game_speed.gd")
## The dark panel behind the help and level lines (they run over bright grass and sky).
const HUD_PANEL := Color(0.08, 0.1, 0.13)
## The map legend's samples (_draw_legend_sample): a light frame round each, so a dark one (the
## solid ground's fill) reads on the dark panel; a wall's edge line this many pixels wide.
const LEGEND_FRAME := Color(0.56, 0.59, 0.64)
const LEGEND_LINE := 3.0

## One view per sim dwarf, by index. The first is `dwarf`: the camera follows him (F).
var dwarves: Array[DwarfView] = []
var dwarf: DwarfView
## The level gauge under the level line (3D, level cut on).
var gauge: LevelGauge
## The 2D map's legend, while the map is shown and `legend_on` (K), where _layout_hud puts it
## (_build_map_legend).
var map_legend: PanelContainer
## Off at the start of the map-first layout, on in the old one.
var legend_on := true
## The ghost terrain asked for (F8, `--ghost-terrain`), whether it shows (_update_ghost), and its
## material (ghost.gdshader).
var ghost_terrain := false
var _ghost_shown := false
var _ghost_material: ShaderMaterial
## The F3 readout (perf_overlay.gd), placed by _layout_hud.
var perf: CanvasLayer
## Hit and break effects (dig_feel.gd: where they are tuned), one per dwarf; this one is the first
## dwarf's, the only one that shakes the camera.
var feel: DigFeel
var hover := {}
var view_2d := false
## Time spent in the bridge (sim advance, plus the 3D terrain rebuild in 3D) and in the hover
## pick last frame, for the F3 readout and --bench.
var sim_usec := 0
var hover_usec := 0
## The whole of _process and its crown thinning (_thin_crowns, 0 when the 3D view is not drawn)
## last frame, for --bench-busy.
var process_usec := 0
var crowns_usec := 0
var _refused_flash := 0.0
## The props' depth fade overlays, by depth (_fade_overlay).
var _fades: Array[StandardMaterial3D] = []
var _marker_mesh: BoxMesh
var _marker_wedge: PrismMesh
var _fell_marker: BoxMesh
## The standing trees' props, by their cell.
var _tree_props := {}
## The standing trees' props by square of TREE_SQUARE x TREE_SQUARE columns, each as [its column
## (x, z), the prop], for _thin_crowns.
var _tree_squares := {}
## The crowns thinned (_thin_crowns), those hiding an item or an order, and what that was found
## for: [items key, the view's direction]; emptied when the orders or the trees change.
var _thinned := {}
var _thin_static := {}
var _thin_key := []
## Per dwarf view, the crowns hiding him and what that was found for: [the point looked at, the
## view's direction, the crowns]; emptied when the trees change.
var _thin_dwarves := {}
## Cells whose logs wait for their tree's fall to end before they show (_fell_prop).
var _falling := {}
## A queued ramp order's wedge: the markers' orange, seen through the block it is carved from
## (order_wedge.gdshader).
var _order_wedge_material: ShaderMaterial
## A ladder order's ghost ladder (_fit_ghost): the wedge material in LADDER_GHOST_COLOR.
var _ladder_ghost_material: ShaderMaterial
## The hover highlight: the scene's box over a cube, a wedge over a ramp (_wedge, same material).
var _highlight_box: Mesh
## The hover box's shape for a dig tool's drag, with its own look (DRAG_FILL, DRAG_EDGE).
var _drag_box: BoxMesh
## The hover's last wedge, and what it was built for: [block, rise, level cut, level].
var _wedge_mesh: ArrayMesh
var _wedge_key := []
## Per tool, in the tool bar's order (key = index + 1): {id, name, verb, group, ramp, drag}
## (TerrierSim.tool_info, from tool.rs `Tool::ALL`, the one table of tools).
var _tools: Array = []
## The order markers under $Markers, by what they show (_refresh_markers).
var _markers := {}
## The journal, bottom right (journal.gd).
var journal: Journal
## Items in 3D: a small grey box per pebble, a brown log per log (TerrierSim.item_pebbles), the
## stockpile's tiles (TerrierSim.stockpile_tiles), and what they were last built for: [items
## version, level cut, level].
var _pebbles: MultiMeshInstance3D
## By dwarf index, the pebble he holds while he carries a stone.
var _carried: Array[MeshInstance3D] = []
## Logs in 3D, as the pebbles, and by dwarf index the log he holds while he carries one.
var _logs: MultiMeshInstance3D
var _rations: MultiMeshInstance3D
var _carried_logs: Array[MeshInstance3D] = []
var _tiles: MultiMeshInstance3D
var _items_key := []
## The map-first layout (prototype; README "Map first"): on the map, a 3D inset (inset_size) shows
## the map's level around the map's centre, with the map's hover and drag preview, and takes no
## order; Tab still switches to the full-screen 3D view. Off (the shots and the benches but
## `--bench-layout`): the 3D view and the map take turns full screen.
var map_first := true
## The 3D view's state (INSET_HIDDEN, INSET_SMALL, INSET_SPLIT); V steps through them.
var inset_size := INSET_SPLIT
## The whole help in the split (H), else its two lines (HELP_SPLIT).
var help_full := false
## The bottom message is the level cut's "Level N" (set_level_cut), kept to the level shown.
var _level_toast := false
## The rig's zoom when _link_zoom last ran (the full-screen 3D view's own zoom, wheel or + / -,
## changes it, and the map follows), and the 3D view it ran for: [view_2d, inset_size].
var _linked_size := NAN
var _linked_view := []
## The 3D view's frame (in the split, its left border is the divider), the SubViewport drawing the
## main scene's 3D world in it, and its camera, a copy of the rig's made just before each draw
## (_sync_inset_camera).
var inset: PanelContainer
var _inset_frame: StyleBoxFlat
var inset_view: SubViewport
var _inset_camera: Camera3D
## By label, the [text, width] _fit last fitted it to.
var _fitted := {}
## The drag under way on the map (stockpile or dig tool): the pick where it started, with `at`
## its screen position and, for a dig tool, `area` (_check_area); empty when there is none.
var _drag := {}
## The ladder tool's preview in 3D: its boxes (_show_ladder_3d), their materials (LADDER_FILL,
## LADDER_STOP) and what they were built for.
var _ladder_preview: Node3D
var _ladder_materials: Array[StandardMaterial3D] = []
var _ladder_key := []
## The ladder tool placed (ladder_click): `cell`, the map cell it was placed on (on the level then
## shown), and `check`, what a click would order (TerrierSim.check_ladder) with `key`, what it was
## asked for; empty when it is not placed.
var _ladder := {}
## Counts the orders given or cancelled and the stockpile changes made on the map
## (_orders_changed). Answers kept on what the orders are (_check_ladder) are kept for it with the
## sim's tick: while paused the tick stands still, the orders do not.
var _orders_stamp := 0


func _ready() -> void:
	# --dwarves=N starts with N dwarves (3 by default); the scripted shots film one.
	var filming := Array(OS.get_cmdline_user_args()).any(func(a): return a.begins_with("--shots="))
	var dwarf_count := 1 if filming else 0
	# The shots and the benches start in the old layout (some switch to map first themselves).
	var benching := Array(OS.get_cmdline_user_args()).any(func(a): return a.begins_with("--bench"))
	map_first = not (filming or benching)
	legend_on = not map_first  # the map-first layout starts without the legend (K shows it)
	ghost_terrain = "--ghost-terrain" in OS.get_cmdline_user_args()
	_ghost_material = ShaderMaterial.new()
	_ghost_material.shader = preload("res://ghost.gdshader")
	if not (filming or benching):
		sim.set_world_size(GAME_WORLD_SIDE, GAME_WORLD_SIDE)
	# --caverns: a world with hidden caverns, the colony knowing only what it has seen (none by
	# default: it knows the whole world). The shots run in the world they were made for, with
	# caverns (underground.gd turns them off itself).
	if filming or "--caverns" in OS.get_cmdline_user_args():
		sim.set_caverns(true)
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--dwarves="):
			dwarf_count = arg.trim_prefix("--dwarves=").to_int()
			if dwarf_count < 1:
				printerr("--dwarves takes a number of dwarves, 1 or more")
				get_tree().quit(1)
				return
		# --world=N (N x N cells) or --world=XxZ (X east, Z south): another world size (128 x 128
		# in a normal game, 48 x 48 in the shots and benches); the levels stay as they are.
		elif arg.begins_with("--world="):
			var sides := arg.trim_prefix("--world=").split("x")
			if sides.size() > 2 or not Array(sides).all(func(s): return s.is_valid_int()):
				printerr("--world takes a size in cells: N or XxZ (--world=128, --world=128x96)")
				get_tree().quit(1)
				return
			var refused := sim.set_world_size(sides[0].to_int(), sides[-1].to_int())
			if refused != "":
				printerr("--world: %s" % refused)
				get_tree().quit(1)
				return
	if dwarf_count > 0:
		sim.set_dwarf_count(dwarf_count)
	var i := 0
	for o in sim.objects():
		var node := Props.tree(o.variant, o.height) if o.kind == "tree" else Props.boulder(i)
		node.position = o.position
		$Props.add_child(node)
		if o.kind == "tree":
			node.set_meta("height", o.height)
			node.set_meta("variant", o.variant)
			var cell := Vector3i(o.position.floor())
			_tree_props[cell] = node
			var square := Vector2i(cell.x, cell.z) / TREE_SQUARE
			_tree_squares[square] = _tree_squares.get(square, []) + [[Vector2i(cell.x, cell.z), node]]
		i += 1
	open_view()

	_marker_mesh = BoxMesh.new()
	_marker_mesh.size = Vector3.ONE * 1.03
	var m := StandardMaterial3D.new()
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.albedo_color = ORDER_COLOR
	m.next_pass = XRay.order_pass  # seen through terrain (xray.gd); a ramp order's wedge is not
	_marker_mesh.material = m
	_marker_wedge = PrismMesh.new()
	_marker_wedge.left_to_right = 0.0
	_marker_wedge.size = _marker_mesh.size
	_marker_wedge.material = m
	_fell_marker = BoxMesh.new()
	_fell_marker.size = FELL_MARKER_SIZE
	_fell_marker.material = m
	_order_wedge_material = ShaderMaterial.new()
	_order_wedge_material.shader = preload("res://order_wedge.gdshader")
	_order_wedge_material.set_shader_parameter("tint", m.albedo_color)
	_ladder_ghost_material = _order_wedge_material.duplicate()
	_ladder_ghost_material.set_shader_parameter("tint", LADDER_GHOST_COLOR)
	_highlight_box = highlight.mesh
	_drag_box = BoxMesh.new()
	_drag_box.size = (_highlight_box as BoxMesh).size
	var drag_material := ShaderMaterial.new()
	drag_material.shader = preload("res://drag_box.gdshader")
	drag_material.set_shader_parameter("fill", DRAG_FILL)
	drag_material.set_shader_parameter("edge", DRAG_EDGE)
	drag_material.set_shader_parameter("half_size", _drag_box.size / 2.0)
	_drag_box.material = drag_material
	for tint in [LADDER_FILL, LADDER_STOP]:
		var see := StandardMaterial3D.new()
		see.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		see.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		see.no_depth_test = true
		see.albedo_color = tint
		_ladder_materials.append(see)
	_ladder_preview = Node3D.new()
	add_child(_ladder_preview)
	_pebbles = MultiMeshInstance3D.new()
	_pebbles.multimesh = MultiMesh.new()
	_pebbles.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	var pebble := BoxMesh.new()
	pebble.size = PEBBLE_SIZE
	var grey := StandardMaterial3D.new()
	grey.albedo_color = Color(0.56, 0.55, 0.52)
	grey.roughness = 1.0
	pebble.material = grey
	XRay.apply(grey, XRay.stone_pass)  # the carried ones too
	_pebbles.multimesh.mesh = pebble
	add_child(_pebbles)
	_logs = MultiMeshInstance3D.new()
	_logs.multimesh = MultiMesh.new()
	_logs.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	var cylinder := CylinderMesh.new()
	cylinder.top_radius = LOG_RADIUS
	cylinder.bottom_radius = LOG_RADIUS
	cylinder.height = LOG_LENGTH
	cylinder.radial_segments = 8
	cylinder.rings = 1
	# Bark on the side, the pale cut wood on the two ends (the faces looking along the axis).
	var arrays := cylinder.get_mesh_arrays()
	var colors := PackedColorArray()
	for normal in arrays[Mesh.ARRAY_NORMAL]:
		colors.append(LOG_END_COLOR if absf(normal.y) > 0.9 else LOG_COLOR)
	arrays[Mesh.ARRAY_COLOR] = colors
	var log_mesh := ArrayMesh.new()
	log_mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var wood := StandardMaterial3D.new()
	wood.vertex_color_use_as_albedo = true
	wood.vertex_color_is_srgb = true
	wood.roughness = 1.0
	log_mesh.surface_set_material(0, wood)
	XRay.apply(wood, XRay.stone_pass)  # seen through terrain as the stones are
	_logs.multimesh.mesh = log_mesh
	add_child(_logs)
	_rations = MultiMeshInstance3D.new()
	_rations.multimesh = MultiMesh.new()
	_rations.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	var sack := SphereMesh.new()
	sack.radius = SACK_SIZE.x / 2.0
	sack.height = SACK_SIZE.y
	sack.radial_segments = 8
	sack.rings = 3
	var burlap := StandardMaterial3D.new()
	burlap.albedo_color = SACK_COLOR
	burlap.roughness = 1.0
	sack.material = burlap
	XRay.apply(burlap, XRay.stone_pass)
	_rations.multimesh.mesh = sack
	add_child(_rations)
	add_dwarf_views()
	dwarf = dwarves[0]
	_tiles = MultiMeshInstance3D.new()
	_tiles.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_tiles.multimesh = MultiMesh.new()
	_tiles.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	var tile := PlaneMesh.new()
	tile.size = Vector2(0.94, 0.94)
	var tint := StandardMaterial3D.new()
	tint.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	tint.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	tint.albedo_color = STOCKPILE_TINT
	tile.material = tint
	_tiles.multimesh.mesh = tile
	add_child(_tiles)
	_tools = sim.tool_info()
	tools = ToolBar.new(_tools, HUD_PANEL)
	tools.picked.connect(pick_tool)
	$HUD.add_child(tools)
	_update_tool_hud()
	_build_map_legend()
	_build_inset()
	_build_pause_mark()
	journal = Journal.new(HUD_PANEL)
	$HUD.add_child(journal)
	gauge = LevelGauge.new()
	gauge.mouse_filter = Control.MOUSE_FILTER_IGNORE
	$HUD.add_child(gauge)
	for label in [help, level_label, message]:
		var panel := StyleBoxFlat.new()
		panel.bg_color = HUD_PANEL
		panel.set_corner_radius_all(6)
		panel.content_margin_left = 8.0
		panel.content_margin_right = 8.0
		panel.content_margin_top = 3.0
		panel.content_margin_bottom = 3.0
		label.add_theme_stylebox_override("normal", panel)
	if map_first:
		set_view_2d(true)
	else:
		_apply_view()

	perf = load("res://perf_overlay.gd").new()
	add_child(perf)
	for arg in OS.get_cmdline_user_args():
		if arg == "--bench" or arg == "--bench-matrix":
			var bench: Node = load("res://bench.gd").new()
			bench.matrix = arg == "--bench-matrix"
			add_child(bench)
		elif arg == "--bench-levels" or arg == "--bench-layout" or arg == "--bench-busy":
			var bench: Node = load("res://bench.gd").new()
			bench.levels = arg == "--bench-levels"
			bench.layout = arg == "--bench-layout"
			bench.busy = arg == "--bench-busy"
			add_child(bench)
		elif arg.begins_with("--shots="):
			var shots: Node = load("res://debug_shots.gd").new()
			shots.out_dir = arg.trim_prefix("--shots=")
			for other in OS.get_cmdline_user_args():
				if other.begins_with("--unknown-shots="):
					shots.unknown_dir = other.trim_prefix("--unknown-shots=")
			add_child(shots)


## Where the view opens (_ready; big_world.gd, after switching to the map-first layout): on the
## world's centre, moved on a larger world (--world) just enough for the map's part of the screen
## (_map_rect, the map not shown yet) to show the first dwarf at least START_MARGIN cells inside
## its edges.
func open_view() -> void:
	var size := sim.world_size()
	var half := _map_rect(map_first).size / (slice.cell_size() * map_camera.zoom.x * 2.0)
	var first := Vector2(sim.dwarf_cell(0).x, sim.dwarf_cell(0).z) + Vector2(0.5, 0.5)
	var leeway := (half - Vector2.ONE * START_MARGIN).max(Vector2.ZERO)
	var centre := (Vector2(size.x, size.z) / 2.0).clamp(first - leeway, first + leeway)
	rig.position = Vector3(centre.x, size.y / 3.0, centre.y)


## `delta` is game time (game_speed.gd: 0 while paused); `real`, the player's time, for what
## belongs to him (the 3D view following the map, the HUD's fades).
func _process(delta: float) -> void:
	var start := Time.get_ticks_usec()
	var frame_start := start
	var real := GameSpeed.real(delta)
	var events := sim.advance(delta)
	if _level_cut() and rig.follow != null and sim.dwarf_cell(0).y != sim.view_level():
		sim.set_view_level(sim.dwarf_cell(0).y)  # follow mode: the cut follows the dwarf
		_on_level_changed()
	if _shows_3d():
		_update_ghost()
		_refresh_items()
		var rebuilt := world.sync_terrain()
		if rebuilt.chunks > 0:
			print("terrain_rebuilt chunks=%d usec=%d" % [rebuilt.chunks, rebuilt.usec])
		if rebuilt.cut_usec >= 0:
			print("level_cut level=%s caps=%d usec=%d" % [
				sim.view_level() if world.level_mode() else "none", rebuilt.caps, rebuilt.cut_usec])
	sim_usec = Time.get_ticks_usec() - start
	# The marks follow the orders and the world: a ramp order's headroom is cleared before its
	# ramp is carved, and every block change is a breaking hit.
	var marks_changed := false
	var breaking := {}  # the hits that felled a tree (before its tree_felled), by its cell
	for e in events:
		match e.type:
			"dig_hit":
				dwarves[e.dwarf].on_dig_hit(e)
				marks_changed = marks_changed or e.hit >= e.hits_needed
				if e.tree and e.hit >= e.hits_needed:
					breaking[e.target] = e
			"order_failed":  # something that happened, not the click just made: the journal
				journal.tell("Order dropped: %s" % e.reason)
				marks_changed = true
			"ladder_stopped":  # one line for the ladder, whose orders not done yet all went
				journal.tell(e.text)
				marks_changed = true
			"cavern_found":  # told once, in the journal (not the bottom message too)
				if view_2d:
					slice.cavern_found(e.at)
				journal.tell("Discovery: a cavern (%d blocks)" % e.blocks)
			"chat_started":
				journal.tell_chat(e, sim.tick_count())
			"stockpile_full":
				journal.tell("Stockpile full: %d left loose" % e.loose)
			"tree_felled":
				_fell_prop(e.at, breaking.get(e.at, {}))
			"journal":  # needs: urgent, empty, no food in reach, food low or gone
				journal.tell(e.text)
	if marks_changed:
		_refresh_markers()
	if _inset_on():
		_track_map(real)
	if _shows_3d():
		# Dwarves sharing or crossing a cell are drawn aside, so they brush past (3D only).
		var offsets := sim.dwarf_offsets()
		for view in dwarves:
			view.follow_sim(offsets[view.index], delta)
			var f := sim.dwarf_facing(view.index)
			view.rotation.y = lerp_angle(view.rotation.y, atan2(f.x, f.z), minf(1.0, 12.0 * delta))
			# Above the cut (on a higher level, or climbing onto one), a dwarf is cut away too.
			view.visible = not _level_cut() or view.position.y < world.cut_height()
			var carrying := sim.dwarf_carrying(view.index)
			_carried[view.index].visible = carrying == "stone" or carrying == "ration"
			var held: Mesh = _rations.multimesh.mesh if carrying == "ration" else _pebbles.multimesh.mesh
			if _carried[view.index].mesh != held:
				_carried[view.index].mesh = held
			_carried_logs[view.index].visible = carrying == "log"
		start = Time.get_ticks_usec()
		_thin_crowns()
		crowns_usec = Time.get_ticks_usec() - start
	else:
		crowns_usec = 0
	start = Time.get_ticks_usec()
	_update_hover(get_viewport().get_mouse_position())
	hover_usec = Time.get_ticks_usec() - start
	# The hovered dwarf (on the map): what he does and why, under the level line; several on one
	# cell: each with his activity.
	var who := ""
	if hover.get("hit", false):
		who = sim.who_on(hover.block)
	var lines: Array[String] = []
	if view_2d:
		lines.append(_level_text())
	elif _level_cut():
		lines.append(_level_cut_text())
	if not who.is_empty():
		lines.append(who)
	elif not hover.get("ladder_text", "").is_empty():
		lines.append(hover.ladder_text)
	elif rig.follow != null:  # the followed dwarf: what he does, and his needs
		var followed: Dictionary = sim.dwarf_needs(0)
		lines.append("%s: %s" % [followed.name, followed.text])
	level_label.visible = not lines.is_empty()
	if level_label.visible:
		level_label.text = "\n".join(lines)
	_layout_hud()
	_link_zoom()
	_update_gauge()
	_refused_flash = maxf(0.0, _refused_flash - real)
	message.modulate.a = maxf(0.0, message.modulate.a - real * 0.4)
	process_usec = Time.get_ticks_usec() - frame_start


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed:
		# The tool keys, a digit per tool (its place on the bar), by position, come first: on an
		# AZERTY layout the 6 key types "-". Zoom keys go by the character on the key, not its
		# position: "+" (or "=" on the same key), "-", and the keypad's; held keys repeat through
		# echo events. On AZERTY the key left of "=" (the "-" position) zooms out instead.
		var tool: int = event.physical_keycode - KEY_1
		if tool >= 0 and tool < _tools.size():
			if not event.echo:
				pick_tool(tool)
			return
		var zoom := 0
		match event.keycode:
			KEY_PLUS, KEY_EQUAL, KEY_KP_ADD: zoom = 1
			KEY_MINUS, KEY_KP_SUBTRACT: zoom = -1
		if zoom == 0 and event.physical_keycode == KEY_MINUS:
			zoom = -1
		if zoom != 0:
			if view_2d:  # over the map or its 3D view: the map's zoom, the 3D view's follows
				map_camera.zoom_step(zoom)
			else:
				rig.zoom_step(zoom)
			return
		match event.physical_keycode:
			KEY_TAB when not event.echo:
				set_view_2d(not view_2d)
			KEY_SPACE when not event.echo:
				toggle_pause()
			KEY_F4 when not event.echo:
				_say("Camera shake: %d%%" % roundi(100.0 * feel.cycle_shake()), true)
			KEY_F when not event.echo and not view_2d:
				rig.follow = null if rig.follow != null else dwarf
				_say("Follow dwarf: %s (panning stops it)" % ("on" if rig.follow != null else "off"), true)
			KEY_L when not event.echo and not view_2d:
				set_level_cut(not world.level_mode())
			KEY_F6 when not event.echo:
				slice.lively = not slice.lively
				_say("Map look: %s" % ("lively" if slice.lively else "plain"), true)
			KEY_F7 when not event.echo:
				slice.scanlines = not slice.scanlines
				_say("Scanlines: %s%s" % ["on" if slice.scanlines else "off",
					"" if slice.lively else " (with the lively look, F6)"], true)
			KEY_F8 when not event.echo:
				set_ghost_terrain(not ghost_terrain)
				_say("Ghost terrain above the level cut: %s" % ("on (outdoors only)" if ghost_terrain else "off"), true)
			KEY_R when not event.echo:
				turn_ramp()
			KEY_ESCAPE when not event.echo and not _ladder.is_empty():
				cancel_drag("Ladder dropped")
			KEY_PAGEUP, KEY_T:
				step_level(1)
			KEY_PAGEDOWN, KEY_G:
				step_level(-1)
			KEY_V when not event.echo and view_2d and map_first:
				var cancelled := cancel_drag("")
				set_inset((inset_size + 1) % 3)
				_say(_noting_cancel("3D view: %s" % ["hidden", "small inset", "split: map, 3D view and journal"][inset_size],
					cancelled), true)
			KEY_H when not event.echo and _split_on():
				help_full = not help_full
				_update_help()
				_layout_hud()
			KEY_K when not event.echo and view_2d:
				legend_on = not legend_on
				_layout_hud()
				_say("Legend: %s" % ("off" if not legend_on else "on" if map_legend.visible
					else "on, but no room for it here now"), true)
			KEY_E when view_2d and _over_inset():
				if not event.echo:
					rig.rotate_step(1)
			KEY_Q when view_2d and _over_inset():
				if not event.echo:
					rig.rotate_step(-1)
			KEY_E when view_2d:
				step_level(1)
			KEY_Q when view_2d:
				step_level(-1)
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT:
		if event.pressed and not _ladder.is_empty():
			cancel_drag("Ladder dropped")
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		# Presses over the inset never come here (it takes them: _on_inset_input); a drag released
		# over it is dropped, with no order. The full-screen 3D view takes no order.
		if event.pressed and not view_2d:
			_say("Orders are given on the map (Tab)", false)
		elif event.pressed and _tools[sim.tool()].drag == "ladder":
			ladder_click(event.position)
		elif event.pressed and not _tools[sim.tool()].drag.is_empty():
			start_drag(event.position)
		elif event.pressed:
			order_dig_at(event.position)
		elif not _drag.is_empty() and _over_inset():
			cancel_drag("Drag dropped over the 3D view")
		elif not _drag.is_empty():
			end_drag(event.position)


## A 3D view, with its dig effects and carried pebble, for each dwarf of the sim that has none
## yet (a new game with more dwarves, as the free time shots start); the views of dwarves the sim
## no longer has are freed (a new game with fewer, as the item shots start).
func add_dwarf_views() -> void:
	while dwarves.size() > sim.dwarf_count():
		var gone: DwarfView = dwarves.pop_back()
		_thin_dwarves.erase(gone)
		_carried.pop_back()
		_carried_logs.pop_back()
		for node in get_children():
			if node is DigFeel and node.dwarf == gone:
				remove_child(node)
				node.queue_free()
		remove_child(gone)
		gone.queue_free()
	for index in range(dwarves.size(), sim.dwarf_count()):
		var view := DwarfView.new()
		view.sim = sim
		view.index = index
		view.tint = TerrierSlice.dwarf_color(index)
		add_child(view)
		dwarves.append(view)
		var carried := MeshInstance3D.new()
		carried.mesh = _pebbles.multimesh.mesh
		carried.visible = false
		_hang_carried(view, "stone", carried, CARRIED_AT)
		_carried.append(carried)
		var carried_log := MeshInstance3D.new()
		carried_log.mesh = _logs.multimesh.mesh
		carried_log.rotation.x = PI / 2.0  # its axis along his facing
		carried_log.visible = false
		_hang_carried(view, "log", carried_log, CARRIED_LOG_AT)
		_carried_logs.append(carried_log)
		var effects := DigFeel.new()
		effects.sim = sim
		effects.dwarf = view
		effects.camera = camera
		effects.slice = slice
		effects.shakes_camera = index == 0
		add_child(effects)
		view.impact.connect(effects.on_impact)
		if index == 0:
			feel = effects


## Puts a carried item of `kind` in the dwarf's hands (DwarfView.hold_point, where his carry pose
## holds it), or at `fallback` on the placeholder dwarf, which has no hands.
func _hang_carried(view: DwarfView, kind: String, item: Node3D, fallback: Vector3) -> void:
	var hold := view.hold_point(kind)
	if hold == null:
		item.position = fallback
		hold = view
	hold.add_child(item)


## Shows the 2D map or the 3D view. Nothing in the simulation changes; the other view's
## camera is centred on the same spot.
func set_view_2d(on: bool) -> void:
	if on == view_2d:
		return
	cancel_drag()
	view_2d = on
	var cell := slice.cell_size()
	if view_2d:
		map_camera.position = Vector2(rig.position.x, rig.position.z) * cell
	else:
		rig.position.x = map_camera.position.x / cell
		rig.position.z = map_camera.position.y / cell
	_apply_view()


## Space: the game paused, or going on at the speed it paused at (game_speed.gd). Only game time
## stops: the views, the camera, the tools and the orders go on, and so does a drag under way. The
## pause mark shows at once.
func toggle_pause() -> void:
	GameSpeed.toggle_pause()
	_layout_hud()


func _apply_view() -> void:
	# The inset shows the map's level from where the map is (the rig put there at once, then kept
	# there by _track_map). The tools are the map's: the full-screen 3D view shows their bar
	# greyed, and a tool key or a click on a tool there goes back to the map (pick_tool).
	tools.greyed = not view_2d
	tools.refresh()
	var was_on := inset.visible
	inset.visible = _inset_on()
	inset_view.render_target_update_mode = (SubViewport.UPDATE_ALWAYS if inset.visible
		else SubViewport.UPDATE_DISABLED)
	# In the split, the frame's left and bottom borders divide it from the map and the journal.
	var split := inset_size == INSET_SPLIT
	_inset_frame.set_border_width_all(0 if split else 2)
	_inset_frame.border_width_left = 2
	_inset_frame.border_width_bottom = 2
	_inset_frame.set_content_margin_all(0.0 if split else 2.0)
	_inset_frame.content_margin_left = 2.0
	_inset_frame.content_margin_bottom = 2.0
	if inset.visible and not world.level_mode():
		world.set_level_mode(true)
	if inset.visible and not was_on:
		rig.follow = null
		var at := map_camera.position / slice.cell_size()
		rig.position = Vector3(at.x, sim.view_level() + rig.FOLLOW_OFFSET.y, at.y)
	rig.steered = view_2d
	# The 3D scene is not rendered full screen, nor its terrain rebuilt unless the inset shows it,
	# while the map is shown.
	get_viewport().disable_3d = view_2d
	slice.visible = view_2d
	map_camera.enabled = view_2d
	map_camera.process_mode = Node.PROCESS_MODE_INHERIT if view_2d else Node.PROCESS_MODE_DISABLED
	rig.process_mode = Node.PROCESS_MODE_INHERIT if _shows_3d() else Node.PROCESS_MODE_DISABLED
	highlight.visible = false
	world.set_ramp_preview(false, Vector3i.ZERO, Vector3i.ZERO)
	slice.set_highlight(false, Vector2i.ZERO, Color(), Vector3i.ZERO)
	level_label.visible = view_2d or world.level_mode()
	_update_help()
	_apply_cut()


## The help for the view shown: in the map-first layout's split, HELP_SPLIT unless help_full.
func _update_help() -> void:
	var labels := {}
	for key in [KEY_W, KEY_A, KEY_S, KEY_D, KEY_Q, KEY_E, KEY_F, KEY_L, KEY_T, KEY_G, KEY_R, KEY_V, KEY_K, KEY_H]:
		labels[OS.get_keycode_string(key)] = _key_label(key)
	labels.tool_keys = ToolBar.key_range(_tools.size())
	labels.drag_keys = ", ".join(_tool_keys(func(t): return t.drag in ["orders", "stockpile", "cancel"]))
	labels.ladder_how = "   ".join(_tool_keys(func(t): return t.drag == "ladder").map(
		func(k): return "%s: %s" % [k, ToolBar.how(_tools[int(k) - 1])]))
	if view_2d:
		labels.tab = "full 3D view" if map_first else "3D view"
	else:
		labels.tab = "map with 3D inset" if map_first else "2D map"
	var text := HELP_3D
	if _split_on() and not help_full:
		text = HELP_SPLIT
	elif view_2d:
		text = HELP_2D + (HELP_INSET if map_first else "") + (HELP_SPLIT_BACK if _split_on() else "")
	help.text = _whole_groups(text.format(labels))


## The help's groups (a key and what it does, three spaces apart) kept whole where the help wraps:
## the spaces inside a group are no-break spaces (NO_BREAK), so "{R}: turn ramp" never breaks
## after "turn". A group wider than the help's column still breaks (AUTOWRAP_WORD_SMART).
static func _whole_groups(text: String) -> String:
	var lines := text.split("\n")
	for i in lines.size():
		var groups := lines[i].split("   ")
		for j in groups.size():
			groups[j] = groups[j].replace(" ", NO_BREAK)
		lines[i] = "   ".join(groups)
	return "\n".join(lines)


## The keys of the tools for which `pred` (a tool_info entry) is true, in bar order.
func _tool_keys(pred: Callable) -> Array:
	return range(_tools.size()).filter(func(i): return pred.call(_tools[i])).map(func(i): return str(i + 1))


## The map-first layout's split is shown: the map half, the 3D half.
func _split_on() -> bool:
	return _inset_on() and inset_size == INSET_SPLIT


## The map-first layout's 3D view is shown (on the map, not hidden): the inset or the split.
func _inset_on() -> bool:
	return map_first and view_2d and inset_size != INSET_HIDDEN


## Where the map is seen on screen: the whole view, or its left part in the split (the 3D view
## and the journal take the right column, SPLIT_RIGHT). `on_map`: for the map shown (_ready asks
## before it is).
func _map_rect(on_map := view_2d) -> Rect2:
	var view := get_viewport().get_visible_rect().size
	if map_first and on_map and inset_size == INSET_SPLIT:
		view.x = floorf(view.x * (1.0 - SPLIT_RIGHT))
	return Rect2(Vector2.ZERO, view)


## The 3D world is drawn: full screen, or in the inset.
func _shows_3d() -> bool:
	return not view_2d or _inset_on()


## The pointer is over the 3D view (the inset or the split's right half).
func _over_inset() -> bool:
	return _inset_on() and inset.get_global_rect().has_point(get_viewport().get_mouse_position())


## The 3D view's state: INSET_HIDDEN, INSET_SMALL or INSET_SPLIT.
func set_inset(size: int) -> void:
	cancel_drag()
	inset_size = size
	_apply_view()
	_layout_hud()  # in its new place before the next pointer event
	_link_zoom()


## One zoom for the map and the 3D view (map-first layout; the old one keeps them apart): the 3D
## view shows the world at _zoom_link() times the map's scale (its pixels a metre against the
## map's a cell; a cell is a metre), in any of its states, so a switch (V, Tab) never changes the
## scale. On the map the map's zoom drives (the wheel or + / - over the map or over the 3D view:
## map_camera.gd, _on_inset_input); in the full-screen 3D view the rig's (its wheel, + / -), the
## map following. Both zoom about the centre the two share (_track_map). The rig's limits are the
## map's (map_camera.gd ZOOM_MIN, ZOOM_MAX) in the 3D view shown, so the two stop together; in the
## old layout the rig's own (camera_rig.gd ZOOM_MIN, ZOOM_MAX).
func _link_zoom() -> void:
	if not (map_first and _shows_3d()):
		_linked_view = []
		rig.zoom_min = rig.ZOOM_MIN
		rig.zoom_max = rig.ZOOM_MAX
		return
	var height := _view_3d_height()
	var metres := height / (_zoom_link() * slice.cell_size())  # the rig's size times the map's zoom
	rig.zoom_min = metres / map_camera.ZOOM_MAX
	rig.zoom_max = metres / map_camera.ZOOM_MIN
	var shown := [view_2d, inset_size]
	if view_2d or shown != _linked_view:  # the map drives, or the full-screen 3D view just opened
		rig.set_zoom(metres / map_camera.zoom.x)
	elif rig.camera.size != _linked_size:  # the full-screen 3D view zoomed: the map follows
		map_camera.set_zoom_level(metres / rig.camera.size)
	_linked_view = shown
	_linked_size = rig.camera.size


## The 3D view's pixels a metre over the map's pixels a cell: in the split, the 3D view and the map
## then show the same area of ground (the 3D view's ground is its screen area stretched by
## 1 / sin(pitch) along the view).
func _zoom_link() -> float:
	return sqrt(SPLIT_RIGHT * SPLIT_3D / ((1.0 - SPLIT_RIGHT) * sin(deg_to_rad(-rig.PITCH))))


## The height in pixels of the 3D view shown: the inset's (inside its frame), else the window's.
func _view_3d_height() -> float:
	if view_2d:
		return inset.size.y - _inset_frame.get_minimum_size().y
	return get_viewport().get_visible_rect().size.y


## The inset follows the map: the rig's look-at point glides to the map's centre (its height is the
## level's, glide_height on a level change).
func _track_map(delta: float) -> void:
	var at := map_camera.position / slice.cell_size()
	var t := 1.0 - exp(-INSET_TRACK_RATE * delta)
	rig.position.x = lerpf(rig.position.x, at.x, t)
	rig.position.z = lerpf(rig.position.z, at.y, t)


## The map-first layout's 3D view (placed by _layout_hud): a thin frame around a SubViewport that
## shares the main viewport's 3D world, through a camera of its own (_sync_inset_camera). It
## takes every mouse event over it (_on_inset_input), so nothing behind it is hovered or ordered.
func _build_inset() -> void:
	inset = PanelContainer.new()
	_inset_frame = StyleBoxFlat.new()
	_inset_frame.bg_color = HUD_PANEL
	_inset_frame.border_color = INSET_BORDER
	inset.add_theme_stylebox_override("panel", _inset_frame)
	inset.visible = false
	inset.gui_input.connect(_on_inset_input)
	var box := SubViewportContainer.new()
	box.stretch = true
	box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	inset.add_child(box)
	inset_view = SubViewport.new()
	inset_view.msaa_3d = get_viewport().msaa_3d
	box.add_child(inset_view)
	_inset_camera = Camera3D.new()
	_inset_camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	inset_view.add_child(_inset_camera)
	$HUD.add_child(inset)
	RenderingServer.frame_pre_draw.connect(_sync_inset_camera)


## The mouse over the inset: the 3D camera only, but the zoom. The wheel zooms both views
## (_link_zoom); a middle or right drag pans the 3D view, the map following (a drag of the ground
## in the inset moves both views).
func _on_inset_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.pressed:
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			map_camera.zoom_step(1)
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			map_camera.zoom_step(-1)
	elif event is InputEventMouseMotion and event.button_mask & (MOUSE_BUTTON_MASK_MIDDLE | MOUSE_BUTTON_MASK_RIGHT):
		# The rig pans by the main view's pixels: the inset's are bigger.
		rig._pan(event.relative * get_viewport().get_visible_rect().size.y / inset_view.size.y)
		map_camera.position = Vector2(rig.position.x, rig.position.z) * slice.cell_size()
	# Not passed on: the map camera would zoom and pan too, and main.gd order.
	inset.accept_event()


## The inset's camera takes the rig camera's place, zoom and shake once everything has moved this
## frame (the rotation tween too), just before the draw. Forced now: a transform change would
## otherwise reach the renderer only next frame.
func _sync_inset_camera() -> void:
	if not inset.visible:
		return
	_inset_camera.global_transform = camera.global_transform
	_inset_camera.force_update_transform()
	_inset_camera.size = camera.size
	_inset_camera.h_offset = camera.h_offset
	_inset_camera.v_offset = camera.v_offset
	_inset_camera.near = camera.near
	_inset_camera.far = camera.far


## The label of the key at the position of `key` (named after US QWERTY) on the active layout.
func _key_label(key: Key) -> String:
	var label := DisplayServer.keyboard_get_label_from_physical(key)
	return OS.get_keycode_string(label if label != KEY_NONE else key)


## True when the 3D view (full screen or the inset) is shown cut at the level.
func _level_cut() -> bool:
	return _shows_3d() and world.level_mode()


## Level mode in 3D: the world cut at the shared level, or the whole world. The view glides to
## the level's height.
func set_level_cut(on: bool) -> void:
	var cancelled := cancel_drag("")
	world.set_level_mode(on)
	level_label.visible = view_2d or on
	_say(_noting_cancel(_level_cut_toast() if on else "Whole world", cancelled), true)
	_level_toast = on
	_on_level_changed()


## The level cut's bottom message: the level it cuts at (set_level_cut; kept to the level shown
## while it shows, _on_level_changed).
func _level_cut_toast() -> String:
	return "Level %d (%s: whole world)" % [sim.view_level(), _key_label(KEY_L)]


## The ghost terrain on or off (F8; _update_ghost).
func set_ghost_terrain(on: bool) -> void:
	ghost_terrain = on
	_update_ghost()


## With the ghost terrain on, the level cut on and outdoors (the shown level at or above the
## surface at the view centre, as the level line says), the terrain above the cut shows as a grey,
## thinned ghost over the caps (ghost.gdshader); underground, none. Checked each frame the 3D view
## is drawn: the view centre moves.
func _update_ghost() -> void:
	var on := ghost_terrain and _level_cut() \
		and sim.view_level() >= sim.surface_level(rig.position.x, rig.position.z)
	if on != _ghost_shown:
		_ghost_shown = on
		world.set_ghost(_ghost_material if on else null)


## The level line in 3D with the cut on. It says where the level is against the surface at the
## view centre: the level just above the highest block of the columns there
## (the look-at point; the dwarf's column in follow mode), as "Level 5 · 10 below the surface at
## the view centre". The view centre, so the number answers "how deep is what I look at"; it
## changes as the view pans over hills, which the wording says.
func _level_cut_text() -> String:
	var whole := "%s: whole world" % _key_label(KEY_L)
	var surface := sim.surface_level(rig.position.x, rig.position.z)
	if surface < 0:
		return "Level %d   %s" % [sim.view_level(), whole]
	var k := sim.view_level() - surface
	var where := "surface level"
	if k < 0:
		where = "%d below the surface" % -k
	elif k > 0:
		where = "%d above the surface" % k
	return "Level %d · %s at the view centre   %s" % [sim.view_level(), where, whole]


## Lays the HUD out, every frame (the window may be resized). The map's part of the screen
## (_map_rect: the whole view, or the left part in the split) holds every part of the HUD but the
## small inset and the split's right column, and the map camera and the lively look are told it,
## so the map centres in it and its chat signs stay inside it. Top left the help, wrapped clear of
## the small inset, the level line under it and the gauge (3D) or the F3 readout (map first, on
## the map) under that; while paused, the pause label on the level line's row at the window's
## centre and the gold edges; the tool bar bottom left (greyed in the full-screen 3D view, its line
## above it); the message bottom centre; the journal bottom right, lifted above the tool bar (and
## the room of its tip or line) when beside it there is no room. The legend top right under the help
## in the old layout; in the map-first layout bottom left above the tool bar, left out while it
## would cover another part. The small inset top right; in the split, the right column: the 3D
## view on top (SPLIT_3D of the height), the journal docked under it.
func _layout_hud() -> void:
	var view := get_viewport().get_visible_rect().size
	var map := _map_rect()
	map_camera.set_view_shift(map.get_center() - view / 2.0)
	slice.view_rect = map
	var small := inset.visible and inset_size == INSET_SMALL
	if inset.visible and not small:
		inset.position = Vector2(map.end.x, 0.0)
		inset.size = Vector2(view.x - map.end.x, floorf(view.y * SPLIT_3D))
	elif small:
		inset.size = (view * INSET_SMALL_WIDTH).floor() + Vector2(4.0, 4.0)
		inset.position = Vector2(view.x - inset.size.x - 12.0, 8.0)
	var column := (inset.position.x if small else map.end.x) - help.position.x - 12.0
	_fit(help, column)
	level_label.position.y = help.position.y + help.size.y + 4.0
	# While paused: the label at the top centre of the window, under the help (which spans the top
	# of every view), on the level line's row, inside the map's part and left of the small inset;
	# the level line, left, wraps before it. The gold edges frame the map's part and the 3D view.
	pause_mark.visible = GameSpeed.paused()
	var level_column := column
	if pause_mark.visible:
		pause_mark.reset_size()
		var right := (inset.position.x if small else map.end.x) - 12.0 - pause_mark.size.x
		pause_mark.position = Vector2(clampf(floorf((view.x - pause_mark.size.x) / 2.0),
			map.position.x + 12.0, right), level_label.position.y)
		level_column = minf(column, pause_mark.position.x - 12.0 - help.position.x)
	var edges: Array[Rect2] = []
	if pause_mark.visible:
		edges.append(map)
		if inset.visible:
			edges.append(inset.get_global_rect())
	for i in _pause_edges.size():
		_pause_edges[i].visible = i < edges.size()
		if _pause_edges[i].visible:
			_pause_edges[i].position = edges[i].position
			_pause_edges[i].size = edges[i].size
	_fit(level_label, level_column)
	gauge.position = Vector2(help.position.x, level_label.position.y + level_label.size.y + 6.0)
	if view_2d and map_first:
		perf.place(Vector2(help.position.x, level_label.get_global_rect().end.y + 4.0), column)
	else:
		perf.place(Vector2(12.0, 88.0), 0.0)
	message.visible = not message.text.is_empty()
	_fit(message, map.size.x - 24.0)
	message.position = Vector2(map.position.x + (map.size.x - message.size.x) / 2.0,
		view.y - 24.0 - message.size.y)
	tools.reset_size()
	tools.position = Vector2(map.position.x + 12.0, view.y - 64.0 - tools.size.y)
	tools.place_popups(map.end.x)
	var bar := tools.reserved_rect()  # the bar, and above it the room of its tip or 3D line
	if tools.line.visible:
		bar = bar.merge(tools.line.get_global_rect())
	# The message keeps MESSAGE_ROOM clear of the bar: moved right of it where the map's part has
	# room (the map alone, the small inset, the full-screen 3D view), else it stays centred.
	if message.visible and message.get_global_rect().grow(MESSAGE_ROOM).intersects(bar):
		var x := bar.end.x + MESSAGE_ROOM + 4.0
		if x + message.size.x <= map.end.x - 12.0:
			message.position.x = x
	if _split_on():
		journal.dock()
		journal.position = Vector2(map.end.x, inset.get_rect().end.y)
		journal.size = view - journal.position
	else:
		journal.undock()
		journal.size = Vector2.ZERO
		journal.position = Vector2(map.end.x, view.y) - journal.size - Vector2(12.0, 64.0)
		if journal.position.x < bar.end.x + 12.0:
			journal.position.y = bar.position.y - 8.0 - journal.size.y
	map_legend.visible = view_2d and legend_on
	map_legend.size = Vector2.ZERO
	if not map_first:
		map_legend.position = Vector2(view.x - map_legend.size.x - 12.0, help.position.y + help.size.y + 8.0)
		return
	# Above the bar and the room of its tip: a tip never covers the legend's foot.
	map_legend.position = Vector2(help.position.x, bar.position.y - 8.0 - map_legend.size.y)
	var legend := map_legend.get_global_rect().grow(4.0)
	for other: Rect2 in [help.get_global_rect(), level_label.get_global_rect() if level_label.visible
			else Rect2(), journal.get_global_rect() if journal.visible else Rect2(), perf.rect(),
			inset.get_global_rect() if inset.visible else Rect2(),
			pause_mark.get_global_rect() if pause_mark.visible else Rect2()]:
		if other.has_area() and legend.intersects(other):
			map_legend.visible = false


## Fits a label's panel to its text, wrapped to `width` when wider; again only when the text or
## the width changed. The width is measured with the label's font: a Label's own minimum size lags
## behind a wrap change, and a control never shrinks by itself.
func _fit(label: Label, width: float) -> void:
	if _fitted.get(label, []) == [label.text, width]:
		return
	_fitted[label] = [label.text, width]
	var natural := label.get_theme_font("font").get_multiline_string_size(label.text,
		HORIZONTAL_ALIGNMENT_LEFT, -1.0, label.get_theme_font_size("font_size")).x
	natural = ceilf(natural) + 1.0 + label.get_theme_stylebox("normal").get_minimum_size().x
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size = Vector2(minf(natural, width), 0.0)
	label.size = Vector2.ZERO
	label.update_minimum_size()  # shaped again at the new width, so the height follows now
	label.size = Vector2.ZERO


func _update_gauge() -> void:
	gauge.visible = not view_2d and _level_cut()
	if gauge.visible:
		gauge.show_levels(sim.world_size().y, sim.surface_level(rig.position.x, rig.position.z),
			sim.view_level())


## One level up or down, in both views. In 3D, the first press out of the whole world only turns
## the cut on, at the current level; a manual change stops follow mode (as panning does). The
## ladder tool placed takes its depth from it; a drag is dropped.
func step_level(delta: int) -> void:
	if not view_2d and not world.level_mode():
		set_level_cut(true)  # drops the drag under way, saying so
		return
	var cancelled := false if not _ladder.is_empty() else cancel_drag()
	if not view_2d and rig.follow != null:
		rig.follow = null
		_say(_noting_cancel("Follow dwarf: off (the level was changed)", cancelled), true)
	sim.set_view_level(sim.view_level() + delta)
	_on_level_changed()


func _on_level_changed() -> void:
	if _level_toast:
		message.text = _level_cut_toast()
	if _level_cut():
		rig.glide_height(sim.view_level() + rig.FOLLOW_OFFSET.y)
	_apply_cut()


## Hides what the level cut takes away (props, markers; the dwarf in _process) and fits markers
## under the cut; nothing under the level's floor shows through the terrain (xray.gd). Trees
## (TerrierView.tree_clip, tree.gdshader) are hidden when they stand above the level, else whole,
## greyed above the cut, and they darken by the depth fade as terrain does.
## Boulders under the level's floor darken with the depth fade of the floor they stand on
## (TerrierView.depth_fade_color), by an overlay that multiplies what is drawn (the
## terrain's fade multiplies its colour the same way).
func _apply_cut() -> void:
	var top: float = world.cut_height() if _level_cut() else INF
	XRay.set_floor(sim.view_level() if _level_cut() else -INF)
	var fades := [null]
	var factors := []
	for depth in range(1, 4):
		var factor: Color = world.depth_fade_color(depth) if _level_cut() else Color.WHITE
		factors.append(factor)
		fades.append(null if factor == Color.WHITE else _fade_overlay(depth, factor))
	Props.fade_trees(float(sim.view_level()) if _level_cut() else -INF, factors)
	_ghost_material.set_shader_parameter("level", float(sim.view_level()))
	for prop in $Props.get_children():
		if prop.has_meta("height"):
			var clip: float = world.tree_clip(Vector3i(prop.position.floor()), prop.get_meta("height"))
			prop.visible = clip > prop.position.y
			for part in prop.get_children():
				part.set_instance_shader_parameter("cut_y", minf(clip, 1e9))
			continue
		prop.visible = prop.position.y < top
		var depth := clampi(roundi(sim.view_level() - prop.position.y), 0, 3) if _level_cut() else 0
		for part in prop.get_children():
			if part is GeometryInstance3D:
				part.material_overlay = fades[depth]
	for marker in $Markers.get_children():
		if marker.has_meta("carve"):
			marker.mesh = _wedge_for(marker.get_meta("block"), marker.get_meta("carve"), _order_wedge_material)
		else:
			_fit_under_cut(marker, marker.get_meta("block"))
		if marker.has_node("Ghost"):
			_fit_ghost(marker.get_node("Ghost"), marker.get_meta("block"))


## The overlay darkening props `depth` levels under the floor by `factor` (linear), one material
## per depth, kept.
func _fade_overlay(depth: int, factor: Color) -> StandardMaterial3D:
	while _fades.size() <= depth:
		var m := StandardMaterial3D.new()
		m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		m.blend_mode = BaseMaterial3D.BLEND_MODE_MUL
		m.disable_receive_shadows = true
		_fades.append(m)
	_fades[depth].albedo_color = factor.linear_to_srgb()
	return _fades[depth]


## Squashes a box or wedge of the size of a block, over `block` (a fell order's sleeve: standing on
## its floor), so it ends just above the level cut; hides it when its block is cut away.
func _fit_under_cut(node: MeshInstance3D, block: Vector3i) -> void:
	var size: float = node.mesh.get("size").y
	var bottom := block.y + (0.0 if node.mesh == _fell_marker else 0.5 - size / 2.0)
	var top := bottom + size
	if _level_cut():
		top = minf(top, world.cut_height() + CUT_MARGIN)
	node.visible = top > bottom
	node.scale.y = maxf(top - bottom, 0.001) / size
	node.position.y = (top + bottom) / 2.0


## A tool key or a click on the tool bar: the map with that tool (from the full-screen 3D view,
## which is look-only, back to the map first).
func pick_tool(index: int) -> void:
	if not view_2d:
		set_view_2d(true)
	set_tool(index)


## The index of the tool `id` (tool.rs `Tool::id`) on the bar, for the shots and benches; fails
## loudly on an unknown id.
func tool_index(id: String) -> int:
	for i in _tools.size():
		if _tools[i].id == id:
			return i
	push_error("no tool '%s'" % id)
	return -1


## Picks the map's tool by its index on the bar (its key is index + 1).
func set_tool(index: int) -> void:
	sim.set_tool(index)
	# No message naming the tool: the bar names the selected one. A drag under way is cancelled
	# ("Drag cancelled").
	cancel_drag()
	_update_tool_hud()


## R: a ramp tool's ramp on the hovered block turns to the next direction the sim accepts there.
func turn_ramp() -> void:
	if _tools[sim.tool()].ramp.is_empty() or not hover.get("hit", false):
		return
	if not sim.turn_ramp():
		_say("No other way to carve this ramp", false)
		return
	_update_hover(get_viewport().get_mouse_position())
	var entrance: Vector3i = hover.order_rise * (1 if _tools[sim.tool()].ramp == "down" else -1)
	_say("Ramp entrance on the %s side" % _compass(entrance), true)


## Gives the current tool's order on the block under a screen position (also used by
## debug_shots.gd).
func order_dig_at(screen_pos: Vector2) -> void:
	_update_hover(screen_pos)
	if not hover.hit:
		return
	var tool: Dictionary = _tools[sim.tool()]
	var error: String = sim.order(hover.block, hover.get("order_rise", Vector3i.ZERO))
	if error.is_empty():
		_tell("%s ordered" % tool.name)
		_orders_changed()
	else:
		_say("Can't %s: %s" % [tool.verb, error], false)
		_refused_flash = 0.6


## The stockpile and dig tools: a drag starts on the map, on the block under a screen
## position (also used by debug_shots.gd).
func start_drag(screen_pos: Vector2) -> void:
	_update_hover(screen_pos)
	_drag = hover.duplicate() if hover.hit else {}
	if hover.hit:
		_drag.at = screen_pos


## Drops the drag under way, with no order: its previews go, the HUD's readout of it gives way to
## `why` ("" says nothing: the caller says what it did, _noting_cancel). The one place a drag is
## cancelled, called by whatever changes the frame its rectangle is laid in: the view (Tab), the 3D
## view's state (V), the level (PgUp/PgDn, T/G, E/Q on the map), the level cut (L), the tool
## (its key, or a click on the bar); and a drag released over the 3D view or the HUD. The ladder
## tool placed is dropped the same way (but by a level change, which sets its depth), and by Esc or
## a right click. Whether there was one.
func cancel_drag(why := "Drag cancelled") -> bool:
	if _drag.is_empty() and _ladder.is_empty():
		return false
	_drag = {}
	_ladder = {}
	_update_hover(get_viewport().get_mouse_position())
	if not why.is_empty():
		_say(why, false)
	return true


## `text` for the HUD, saying a drag was cancelled too (`cancelled`, from cancel_drag("")).
func _noting_cancel(text: String, cancelled: bool) -> String:
	return text + (" (drag cancelled)" if cancelled else "")


## The drag ends over a screen position (where it started when nothing is there). The stockpile
## tool lays out or takes out the rectangle between (TerrierSim.stockpile). A dig tool gives its
## order over it (TerrierSim.order_area), or, ending on the block it started on, the click's
## order there (order_dig_at, as pressed). The cancel tool cancels the orders the map shows over
## it, or in the cell of a click (TerrierSim.order_area: "Cancelled 16 orders").
## Released over the HUD (the tool bar, the help), it is dropped, as over the 3D view.
func end_drag(screen_pos: Vector2) -> void:
	if get_viewport().gui_get_hovered_control():
		cancel_drag("Drag dropped over the HUD")
		return
	_update_hover(screen_pos)
	var from: Vector3i = _drag.block
	var to := _drag_end()
	var at: Vector2 = _drag.at
	_drag = {}
	var kind: String = _tools[sim.tool()].drag
	if kind == "orders" and to == from:
		order_dig_at(at)
		return
	var done: Dictionary
	match kind:
		"orders", "cancel": done = sim.order_area(from, to)
		_: done = sim.stockpile(from, to)
	if not done.ok:
		_say(done.text, false)
		_refused_flash = 0.6
	else:
		_tell(done.text)
		_orders_changed()
	_update_hover(screen_pos)


## The ladder tool's click (also used by the shots): unplaced, it is placed on the cell under the
## pointer, on the shown level (a wall's block, or the air over a floor), where the hover says it
## can start; placed, it orders the ladder from that level to the one shown now
## (TerrierSim.order_ladder), or, still on its own level, says to set the depth.
func ladder_click(screen_pos: Vector2) -> void:
	_update_hover(screen_pos)
	var tool: Dictionary = _tools[sim.tool()]
	if _ladder.is_empty():
		if not hover.hit:
			return
		if not hover.get("dig_error", "").is_empty():
			_say("Can't %s: %s" % [tool.verb, hover.dig_error], false)
			_refused_flash = 0.6
			return
		_ladder = {"cell": Vector3i(hover.block.x, sim.view_level(), hover.block.z)}
		_update_hover(screen_pos)
		return
	if _ladder.cell.y == sim.view_level():
		_say(_check_ladder().text, false)
		return
	var done: Dictionary = sim.order_ladder(_ladder.cell, sim.view_level())
	_ladder = {}
	if done.ok:
		_tell(done.text)
		_orders_changed()
	else:
		_say(done.text, false)
		_refused_flash = 0.6
	_update_hover(screen_pos)


## What the ladder tool placed would order from its level to the shown one
## (TerrierSim.check_ladder), asked again when the level, the sim's tick or the orders change
## (_orders_stamp: paused, orders change with no tick).
func _check_ladder() -> Dictionary:
	var key := [sim.view_level(), sim.tick_count(), _orders_stamp]
	if _ladder.get("key", []) != key:
		_ladder.key = key
		_ladder.check = sim.check_ladder(_ladder.cell, sim.view_level())
	return _ladder.check


## The block a drag under way ends on, on its start's level: the hovered cell's, the start block
## while no cell is hovered.
func _drag_end() -> Vector3i:
	return hover.block if hover.hit else _drag.block


## What a dig tool's drag under way would order up to `to` (TerrierSim.check_area), asked again
## only when its end changes.
func _check_area(to: Vector3i) -> Dictionary:
	if not _drag.has("area") or _drag.checked_to != to:
		_drag.checked_to = to
		_drag.area = sim.check_area(_drag.block, to)
	return _drag.area


## What the map shows under a screen position: `{hit, block, kind, dig_error, ...}`
## (TerrierSlice.pick).
func pick_at(screen_pos: Vector2) -> Dictionary:
	return slice.pick(slice.get_global_transform_with_canvas().affine_inverse() * screen_pos)


func _update_hover(screen_pos: Vector2) -> void:
	# Only the map is hovered: the full-screen 3D view takes no order. The HUD text is UI: nothing
	# is hovered (or dug, it stops the click) through it.
	var none: bool = not view_2d or get_viewport().gui_get_hovered_control() != null
	hover = {"hit": false} if none else pick_at(screen_pos)
	var ok: bool = hover.get("dig_error", "").is_empty()
	var color := OK_COLOR if ok else NOPE_COLOR
	var rise: Vector3i = hover.get("order_rise", Vector3i.ZERO)
	if (rise != Vector3i.ZERO and not ok) or _refused_flash > 0.0:
		color = REFUSED_COLOR
	# A drag shows its rectangle (TerrierSlice.set_area on the map, and in the 3D inset). The
	# stockpile's: on the map in the zone's mauve to lay out, veiled to take out; in 3D yellow to lay
	# out, grey-blue to take out. A dig tool's, once it leaves the block it started on (until then
	# the hover is the click's): orange, as the orders it gives (in 3D a translucent box with a
	# strong edge), and only around the blocks its order would take (_check_area), the HUD saying
	# its size and how many; when none would, the whole rectangle veiled on the map, grey-blue in
	# 3D. The cancel tool's, as the stockpile's taking out: veiled on the map and grey-blue in 3D,
	# around the orders it would cancel, the HUD counting them.
	var cancel: bool = _tools[sim.tool()].drag == "cancel"
	var orders: bool = _tools[sim.tool()].drag == "orders" or cancel
	var to: Vector3i = Vector3i.ZERO if _drag.is_empty() else _drag_end()
	var dragging: bool = not _drag.is_empty() and (not orders or to != _drag.block)
	var look: String = "orders" if orders else ("remove" if dragging and sim.stockpile_at(_drag.block) else "add")
	if cancel:
		look = "remove"
	var area_color: Color = NOPE_COLOR if look == "remove" else OK_COLOR
	var low: Vector3i = _drag.get("block", Vector3i.ZERO)
	var high := to
	if dragging and orders:
		var area := _check_area(to)
		_say(area.text, area.given > 0)
		if area.given > 0:
			low = area.low
			high = area.high
		else:
			look = "nothing"
	# The ladder tool placed: its readout, on the map the sign it will have on this level, in 3D a
	# box over each block it would order.
	var ladder := {}
	if not _ladder.is_empty():
		ladder = _check_ladder()
		_say(ladder.text, ladder.given > 0 or _ladder.cell.y == sim.view_level())
	_show_ladder_3d(ladder)
	if view_2d:
		slice.set_ladder(not _ladder.is_empty(), _ladder.get("cell", Vector3i.ZERO), ladder)
		# The ladder under the cursor, all of it (TerrierSim.ladder_hover).
		slice.set_ladder_hover(hover.get("ladder_cells", [] as Array[Vector3i]))
		# A ramp tool previews the ramp it would carve as a wedge, rising the way it would.
		slice.set_highlight(hover.hit and not dragging, hover.get("cell", Vector2i.ZERO), color, rise)
		slice.set_area(dragging, Vector2i(low.x, low.z), Vector2i(high.x, high.z), look)
		if not _inset_on():
			return
		# The inset shows the same hover and drag in 3D, below (in the full-screen 3D view nothing is
		# hovered: they hide).
	if dragging:
		_show_drag_3d(low, high, area_color, orders, look == "nothing" or cancel)
		return
	# In 3D a ramp tool shows the ramp its order would carve as it will be: the terrain around the
	# block shows the world with the order done (TerrierView.set_ramp_preview: the block turned
	# into the ramp, the one above cleared when solid), and the hover wedge lies over that ramp.
	# Where the order is refused, the block in red.
	var preview: bool = hover.hit and rise != Vector3i.ZERO and ok and _refused_flash <= 0.0
	world.set_ramp_preview(preview, hover.get("block", Vector3i.ZERO), rise)
	highlight.visible = hover.hit
	if not hover.hit:
		return
	(_highlight_box.material as StandardMaterial3D).albedo_color = color
	if not preview:
		rise = hover.ramp
	if rise == Vector3i.ZERO:
		highlight.mesh = _highlight_box
		highlight.position = Vector3(hover.block) + Vector3.ONE * 0.5
		highlight.scale = Vector3.ONE
		_fit_under_cut(highlight, hover.block)
	else:
		highlight.mesh = _wedge(hover.block, rise)
		highlight.position = Vector3.ZERO
		highlight.scale = Vector3.ONE


## A map drag shown in 3D (the inset): the hover box over the rectangle from `from` to `to`, on the drag start's level.
## The stockpile's flattened on its floor, in `tint`; a dig tool's (`blocks`) over the blocks it
## orders, with the hover box's margin and cut like it, in its own look (_drag_box), grey-blue
## when it orders `nothing`.
func _show_drag_3d(from: Vector3i, to: Vector3i, tint: Color, blocks: bool, nothing: bool) -> void:
	from.y = _drag.block.y
	var low := Vector3(mini(from.x, to.x), from.y + 1, mini(from.z, to.z))
	var high := Vector3(maxi(from.x, to.x) + 1, from.y + 1, maxi(from.z, to.z) + 1)
	var box: BoxMesh = _drag_box if blocks else _highlight_box as BoxMesh
	if not blocks:
		(box.material as StandardMaterial3D).albedo_color = tint
	highlight.mesh = box
	highlight.visible = true
	highlight.position = (low + high) / 2.0 + Vector3(0, 0.03, 0)
	highlight.scale = Vector3(high.x - low.x, 0.06, high.z - low.z) / box.size
	if blocks:
		var shader := box.material as ShaderMaterial
		shader.set_shader_parameter("fill", DRAG_NOTHING_FILL if nothing else DRAG_FILL)
		shader.set_shader_parameter("edge", DRAG_NOTHING_EDGE if nothing else DRAG_EDGE)
		var margin := box.size - Vector3.ONE
		highlight.scale.x = (high.x - low.x + margin.x) / box.size.x
		highlight.scale.z = (high.z - low.z + margin.z) / box.size.z
		_fit_under_cut(highlight, from)


## The ladder tool's preview in 3D: a box over each block of `ladder` (TerrierSim.check_ladder;
## empty: none) in LADDER_FILL, and over the block it stops on in LADDER_STOP, cut by the level
## cut like the hover's but drawn over the terrain, so the blocks under the level's floor show.
## Rebuilt when the ladder, the cut or the level change.
func _show_ladder_3d(ladder: Dictionary) -> void:
	var key := [ladder.get("steps", []), ladder.get("stop"), _level_cut(), sim.view_level()]
	if key == _ladder_key:
		return
	_ladder_key = key
	for child in _ladder_preview.get_children():
		child.queue_free()
	var blocks: Array = ladder.get("steps", []).duplicate()
	if ladder.has("stop"):
		blocks.append(ladder.stop)
	for i in blocks.size():
		var box := MeshInstance3D.new()
		box.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var stop: bool = ladder.has("stop") and i == blocks.size() - 1
		box.mesh = _highlight_box
		box.material_override = _ladder_materials[1 if stop else 0]
		box.position = Vector3(blocks[i]) + Vector3.ONE * 0.5
		_ladder_preview.add_child(box)
		_fit_under_cut(box, blocks[i])


## The hover's wedge (_wedge_for in the highlight's material), kept while nothing it depends on
## changes.
func _wedge(block: Vector3i, rise: Vector3i) -> ArrayMesh:
	var key := [block, rise, _level_cut(), sim.view_level()]
	if key != _wedge_key:
		_wedge_key = key
		_wedge_mesh = _wedge_for(block, rise, _highlight_box.material)
	return _wedge_mesh


## A wedge over the ramp on `block` rising towards `rise` (or the ramp an order there carves), just
## over the ramp by the highlight box's margin and cut like the ramps by the level cut
## (TerrierView.ramp_wedge). Translucent and depth-tested: what stands in front hides it.
func _wedge_for(block: Vector3i, rise: Vector3i, material: Material) -> ArrayMesh:
	var margin: float = ((_highlight_box as BoxMesh).size.y - 1.0) / 2.0
	return world.ramp_wedge(block, rise, margin, CUT_MARGIN, material)


## The compass name of a unit horizontal direction (x east, z south).
func _compass(d: Vector3i) -> String:
	return {Vector3i(1, 0, 0): "east", Vector3i(-1, 0, 0): "west", Vector3i(0, 0, 1): "south",
		Vector3i(0, 0, -1): "north"}[d]


func _level_text() -> String:
	var text := "Level %d" % sim.view_level()
	if hover.hit:
		var b: Vector3i = hover.block
		var what: String = hover.kind.to_lower()
		var rise: Vector3i = hover.ramp
		var ladder: bool = hover.get("ladder", false)
		if rise != Vector3i.ZERO:
			what += " ramp rising %s," % _compass(rise)
		elif ladder:
			what = "ladder in " + what  # a wooden ladder, in a shaft dug in that
		# Seen through open air, the floor named by its level, as the HUD names levels: the level
		# whose floor the block is (its top, for a ladder: the level it leads out onto).
		match hover.depth:
			0: what += " on this level" if rise != Vector3i.ZERO or ladder else " wall on this level"
			1: what += ", its top" if ladder else " floor"  # a ladder block under an open cell is its top
			_:
				if ladder:
					what += ", its top at level %d" % (b.y + 1)
				elif rise != Vector3i.ZERO:
					what += " at level %d" % (b.y + 1)
				else:
					what += " floor at level %d" % (b.y + 1)
		# An order given from the level just above or below, which the map shows as an orange tint
		# of the cell (TerrierSlice.pick's off_order): named with its level.
		var off_order: String = hover.get("off_order", "")
		if not off_order.is_empty():
			what += ", " + off_order
		# An order there that no dwarf can reach yet (a room drawn before its entrance) waits; one
		# given there would. The cancel tool hovers orders given.
		var tool: Dictionary = _tools[sim.tool()]
		if hover.get("waits", false):
			var given: bool = tool.drag == "cancel" or not hover.get("dig_error", "").is_empty()
			what += ", ordered, waiting: no way in yet" if given else ", no way in yet: the order would wait"
		var refused: String = hover.get("dig_error", "")
		if ladder and not refused.is_empty():
			# A ladder takes no order ("a ladder passes there"): the line says so, as the click would,
			# not "Dig: ladder" as if the tool would dig it.
			text += "      Can't %s: %s (%s, block %d, %d, %d)" % [tool.verb, refused, what, b.x, b.y, b.z]
		else:
			text += "      %s: %s (block %d, %d, %d)" % [tool.name, what, b.x, b.y, b.z]
	return text


## One marker per block with an order: a box over a block to remove (a dig, or the block above a
## ramp order's target, cleared by it), a wedge over a ramp being dug; for a ramp order, the wedge
## of the ramp it will carve, over the real world (the terrain changes only when it is done), seen
## through the blocks the order clears (order_wedge.gdshader) and cut like the hover's (_wedge_for).
## Markers whose mark is unchanged stay; the others are replaced.
func _refresh_markers() -> void:
	var marks: Array = sim.order_marks()
	var marked := {}
	for mark in marks:
		marked[mark.block] = true
	var kept := {}
	for mark in marks:
		var cleared := 2 if mark.carve and marked.has(mark.block + Vector3i.UP) else 1
		var key := "%s %s %s %d %s" % [mark.block, mark.rise, mark.carve, cleared, mark.ladder]
		kept[key] = _markers[key] if _markers.has(key) else _new_marker(mark, cleared)
	for key in _markers:
		if not kept.has(key):
			_markers[key].queue_free()
	_markers = kept
	_thin_key = []


func _new_marker(mark: Dictionary, cleared: int) -> MeshInstance3D:
	var marker := MeshInstance3D.new()
	var rise: Vector3i = mark.rise
	marker.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	marker.set_meta("block", mark.block)
	if mark.carve:
		marker.set_meta("carve", rise)
		marker.mesh = _wedge_for(mark.block, rise, _order_wedge_material)
		marker.set_instance_shader_parameter("box_min", Vector3(mark.block))
		marker.set_instance_shader_parameter("box_max", Vector3(mark.block) + Vector3(1, cleared, 1))
	else:
		marker.mesh = _marker_mesh if rise == Vector3i.ZERO else _marker_wedge
		if _tree_props.has(mark.block):  # a fell order: the tree's cell
			marker.mesh = _fell_marker
		marker.rotation.y = atan2(rise.z, -rise.x)
		marker.position = Vector3(mark.block) + Vector3.ONE * 0.5
		_fit_under_cut(marker, mark.block)
	if mark.ladder != Vector3i.ZERO:
		# A ladder level to carve: the box, and a ghost of the ladder it will hold, against its wall.
		var ghost := MeshInstance3D.new()
		ghost.name = "Ghost"
		ghost.top_level = true  # in world space, whatever the box's squash
		ghost.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		ghost.set_meta("ladder", mark.ladder)
		ghost.set_instance_shader_parameter("box_min", Vector3(mark.block))
		ghost.set_instance_shader_parameter("box_max", Vector3(mark.block) + Vector3.ONE)
		marker.add_child(ghost)
		_fit_ghost(ghost, mark.block)
	$Markers.add_child(marker)
	return marker


## A ladder order's ghost (_new_marker): the ladder to come, over its block (TerrierView.ladder_ghost,
## gone when the level cut takes the block away), in the ramp orders' wedge material and a lighter
## orange than the box, so it reads on it.
func _fit_ghost(ghost: MeshInstance3D, block: Vector3i) -> void:
	ghost.mesh = world.ladder_ghost(block, ghost.get_meta("ladder"), _ladder_ghost_material)


## A felled tree's prop, the one standing on cell `at`, felled by `hit` (the breaking dig_hit;
## empty: unknown, it falls towards +z): it tips over from its foot away from that dwarf, or to
## the open side across (TerrierSim.tree_fall: never through terrain), faster and faster
## (FELL_TIME), until its crown rests on the ground (Props.rest_angle; meta "fall": that side
## times that angle, zero when it sinks in place), its crown raising dust where it lands
## (DigFeel.thud); it lies there FELL_REST, then shrinks away and goes; its logs show only then
## (_refresh_items).
func _fell_prop(at: Vector3i, hit: Dictionary) -> void:
	var prop: Node3D = _tree_props.get(at)
	if prop == null:
		push_error("no tree prop at %s to fell" % at)
		return
	_tree_props.erase(at)
	var column := Vector2i(at.x, at.z)
	_tree_squares[column / TREE_SQUARE].erase([column, prop])
	_thin_key = []
	_thin_dwarves.clear()
	prop.set_meta("felled", true)
	var away := Vector3.BACK
	var effects: DigFeel = null
	if not hit.is_empty():
		var from: Vector3 = dwarves[hit.dwarf].position
		var flat := Vector3(prop.position.x - from.x, 0.0, prop.position.z - from.z)
		if flat.length() > 1e-3:
			away = flat.normalized()
		for node in get_children():
			if node is DigFeel and node.dwarf == dwarves[hit.dwarf]:
				effects = node
	var height: int = prop.get_meta("height")
	var side := Vector3(sim.tree_fall(at, height, away))
	var angle := Props.rest_angle(prop.get_meta("variant"), height) if side != Vector3.ZERO else 0.0
	prop.set_meta("fall", side * angle)
	var axis := Vector3.UP.cross(side) if side != Vector3.ZERO else Vector3.RIGHT
	var standing := prop.basis
	_falling[at] = true
	_items_key = []
	Props.falling(prop)
	var fall := create_tween()
	if side == Vector3.ZERO:  # nowhere to fall: it sinks into its foot
		fall.tween_property(prop, "scale", Vector3(1.0, 0.01, 1.0), FELL_TIME).set_trans(
			Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	else:
		fall.tween_method(func(a: float): prop.basis = Basis(axis, a) * standing, 0.0, angle,
			FELL_TIME).set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	if effects != null:
		var crown := prop.position + side * Props.crown_reach(prop.get_meta("variant"), height, angle) + Vector3.UP * 0.15
		fall.tween_callback(effects.thud.bind(crown, hit.top_color))
	fall.tween_interval(FELL_REST)
	fall.tween_property(prop, "scale", Vector3.ONE * 0.01, 0.15)
	fall.tween_callback(func():
		prop.queue_free()
		_falling.erase(at)
		_items_key = [])


## Thins the crowns between the camera and a dwarf, an item or an order (CROWN_THIN), and draws
## the others whole; those hiding items or orders are found again only when these or the view's
## turn change, those hiding a dwarf when he moves or the view turns.
func _thin_crowns() -> void:
	var toward := camera.global_basis.z
	var key := [_items_key, toward.snapped(Vector3.ONE * 0.01)]
	if key != _thin_key:
		_thin_key = key
		var points: Array = Array(sim.item_pebbles("stone")) + Array(sim.item_pebbles("log")) \
			+ Array(sim.item_pebbles("ration"))
		points = points.map(func(p: Vector3): return p + Vector3.UP * 0.1)
		for marker in _markers.values():
			points.append(Vector3(marker.get_meta("block")) + Vector3.ONE * 0.5)
		_thin_static = _crowns_hiding(points, toward)
	var thin := {}
	for view in dwarves:
		if not view.visible:
			continue
		var at := view.position + Vector3.UP * DWARF_LOOK
		var kept: Array = _thin_dwarves.get(view, [])
		if kept.is_empty() or kept[0] != at or kept[1] != toward:
			kept = [at, toward, _crowns_hiding([at], toward)]
			_thin_dwarves[view] = kept
		thin.merge(kept[2])
	thin.merge(_thin_static)
	for prop in _thinned.keys() + thin.keys():
		if is_instance_valid(prop) and _thinned.has(prop) != thin.has(prop):
			for part in prop.get_children().slice(1):  # its crown, over its trunk
				part.set_instance_shader_parameter("thin", CROWN_THIN if thin.has(prop) else 0.0)
	_thinned = thin


## The standing trees whose crown hides one of `points` from a camera looking along -`toward`
## (_crown_hides), as keys: those in the squares of _tree_squares under each point's columns.
func _crowns_hiding(points: Array, toward: Vector3) -> Dictionary:
	var out := {}
	var ahead := Vector2(toward.x, toward.z).normalized() * CROWN_AHEAD
	var up_across := Vector3.UP - toward * toward.y
	for p: Vector3 in points:
		var from := _crown_columns(p, ahead)
		var low := Vector2i((Vector2(from) / TREE_SQUARE).floor())
		var high := Vector2i((Vector2(from + Vector2i(8, 8)) / TREE_SQUARE).floor())
		for x in range(low.x, high.x + 1):
			for z in range(low.y, high.y + 1):
				for entry: Array in _tree_squares.get(Vector2i(x, z), []):
					var c: Vector2i = entry[0]
					if c.x >= from.x and c.y >= from.y and c.x < from.x + 9 and c.y < from.y + 9 \
							and _crown_hides(entry[1], p, toward, up_across):
						out[entry[1]] = true
	return out


## The first corner of the 9 x 9 columns whose trees' crowns can hide point `p` (they stand up
## towards the camera: `ahead`, CROWN_AHEAD along the view).
func _crown_columns(p: Vector3, ahead: Vector2) -> Vector2i:
	return Vector2i((Vector2(p.x, p.z) + ahead).floor()) - Vector2i(4, 4)


## Whether the crown of the tree `prop` hides `p` from a camera looking along -`toward`
## (CROWN_REACH; `up_across`, the crown's axis across the view). A crown is its axis, a segment
## (CROWN_FROM up to its middle), not its middle alone: a tall crown's low tier overhangs a dwarf
## by its trunk, its middle far above him.
func _crown_hides(prop: Node3D, p: Vector3, toward: Vector3, up_across: Vector3) -> bool:
	var height: float = prop.get_meta("height")
	var low := CROWN_FROM * height
	var d: Vector3 = prop.position + Vector3.UP * low - p
	var across := d - toward * d.dot(toward)
	# The point of the axis nearest the view line through p, across the view.
	var s := clampf(-across.dot(up_across) / up_across.length_squared(), 0.0,
		maxf(height - 1.1 - low, 0.0))
	var along := (d + Vector3.UP * s).dot(toward)
	return along > 0.0 and (across + up_across * s).length() < CROWN_REACH


## The pebbles, sacks and logs of the items on the ground and the stockpile's tiles, rebuilt when the items, the
## stockpile or the level cut change (or a tree's fall ends); those above the cut are left out, and
## the logs of a tree still falling. Each pebble turned its own way, by where it lies; the logs of
## a cell piled on its centre (LOG_PILE), the pile along a side of the cell, a little askew.
func _refresh_items() -> void:
	var key := [sim.items_version(), _level_cut(), sim.view_level()]
	if key == _items_key:
		return
	_items_key = key
	var top: float = world.cut_height() if _level_cut() else INF
	var under_cut := func(p: Vector3): return p.y < top
	var feet := Array(sim.item_pebbles("stone")).filter(under_cut)
	_pebbles.multimesh.instance_count = feet.size()
	for i in feet.size():
		var basis := Basis(Vector3.UP, fposmod(3.1 * feet[i].x + 5.3 * feet[i].z, TAU))
		_pebbles.multimesh.set_instance_transform(i, Transform3D(basis, feet[i] + Vector3(0, PEBBLE_SIZE.y / 2.0, 0)))
	feet = Array(sim.item_pebbles("ration")).filter(under_cut)
	_rations.multimesh.instance_count = feet.size()
	for i in feet.size():
		var basis := Basis(Vector3.UP, fposmod(2.3 * feet[i].x + 4.1 * feet[i].z, TAU))
		_rations.multimesh.set_instance_transform(i, Transform3D(basis, feet[i] + Vector3(0, SACK_SIZE.y / 2.0, 0)))
	feet = Array(sim.item_pebbles("log")).filter(func(p: Vector3):
		return under_cut.call(p) and not _falling.has(Vector3i(p.floor())))
	_logs.multimesh.instance_count = feet.size()
	var piles := {}  # by cell: [logs so far, the pile's floor centre, its turn]
	for i in feet.size():
		var cell := Vector3i(feet[i].floor())
		if not piles.has(cell):
			var askew := fposmod(3.1 * cell.x + 5.3 * cell.z, 1.0) - 0.5
			var turn := Basis(Vector3.UP, PI / 2.0 * ((cell.x + cell.z) & 1) + 0.3 * askew)
			piles[cell] = [0, Vector3(cell.x + 0.5, feet[i].y, cell.z + 0.5), turn]
		var pile: Array = piles[cell]
		var slot: Vector2 = LOG_PILE[pile[0] % LOG_PILE.size()] * LOG_RADIUS
		pile[0] += 1
		# On its side, along the pile's x; the pile's logs side by side along its z.
		var basis: Basis = pile[2] * Basis(Vector3.FORWARD, PI / 2.0)
		var at: Vector3 = pile[1] + pile[2] * Vector3(0, LOG_RADIUS + slot.y, slot.x)
		_logs.multimesh.set_instance_transform(i, Transform3D(basis, at))
	var floors := Array(sim.stockpile_tiles()).filter(under_cut)
	_tiles.multimesh.instance_count = floors.size()
	for i in floors.size():
		_tiles.multimesh.set_instance_transform(i, Transform3D(Basis(), floors[i] + Vector3(0, 0.012, 0)))


## Hidden caverns on or off, in a new game (TerrierSim.set_caverns; --caverns at the start), the
## legend following: with them, the unknown's row in place of the buried wall's.
func set_caverns(on: bool) -> void:
	sim.set_caverns(on)
	if map_legend != null:
		map_legend.queue_free()
		_build_map_legend()


## The 2D map's legend: one row per sign of the map (TerrierSlice.legend: the glyph table's own
## colours), in the map's font.
func _build_map_legend() -> void:
	map_legend = PanelContainer.new()
	var panel := StyleBoxFlat.new()
	panel.bg_color = HUD_PANEL
	panel.set_corner_radius_all(6)
	panel.set_content_margin_all(8.0)
	# Rows packed (no gap, 18 px each: 13 px text) and 4 px above and below them: at 1280 x 720
	# the legend's 24 rows fit between the level line and the room of the tool bar's tip, the map
	# alone's taller help too.
	panel.set_content_margin(SIDE_TOP, 4.0)
	panel.set_content_margin(SIDE_BOTTOM, 4.0)
	map_legend.add_theme_stylebox_override("panel", panel)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 0)
	map_legend.add_child(rows)
	for entry in slice.legend(sim.caverns()):
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 8)
		var glyph := Label.new()
		glyph.text = "" if entry.disc else entry.glyph
		glyph.custom_minimum_size = Vector2(18, 18)
		glyph.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		glyph.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		glyph.add_theme_font_override("font", slice.font)
		glyph.add_theme_font_size_override("font_size", roundi(15 * entry.size))
		glyph.add_theme_color_override("font_color", entry.fg)
		var cell := StyleBoxFlat.new()
		cell.bg_color = entry.bg
		glyph.add_theme_stylebox_override("normal", cell)
		glyph.clip_contents = true
		glyph.draw.connect(_draw_legend_sample.bind(glyph, entry))
		var label := Label.new()
		label.text = entry.name
		label.add_theme_font_size_override("font_size", 13)
		row.add_child(glyph)
		row.add_child(label)
		rows.add_child(row)
	$HUD.add_child(map_legend)


## What a legend sample shows over its fill and character (_build_map_legend): a wall's edge line
## along its east side, as on a wall west of a room (LEGEND_LINE wide); a dwarf's disc in its colour
## (TerrierSlice.draw_dwarf, the cell too small for his face, as on the map); the unknown's hatch; or
## the stripes of the next levels, an order's on the left half, dug-out space's on the right
## (TerrierSlice.pattern, pixel for pixel as the map draws them); then the light frame round it all.
func _draw_legend_sample(glyph: Label, entry: Dictionary) -> void:
	var size := glyph.size
	if entry.edge != null:
		glyph.draw_rect(Rect2(size.x - 1.0 - LEGEND_LINE, 1.0, LEGEND_LINE, size.y - 2.0), entry.edge)
	if entry.disc:
		TerrierSlice.draw_dwarf(glyph.get_canvas_item(), size / 2.0, size.y * 0.8, entry.fg, false)
	if entry.hatch:
		_draw_pattern(glyph, Rect2(Vector2.ZERO, size), TerrierSlice.pattern("unknown"))
	if entry.hints:
		var half := floorf(size.x / 2.0)
		_draw_pattern(glyph, Rect2(0, 0, half, size.y), TerrierSlice.pattern("order"))
		_draw_pattern(glyph, Rect2(half, 0, size.x - half, size.y), TerrierSlice.pattern("above rock"))
	glyph.draw_rect(Rect2(Vector2(0.5, 0.5), size - Vector2.ONE), LEGEND_FRAME, false, 1.0)


## A map pattern (TerrierSlice.pattern) over `rect` of `item`, one pixel at a time as the map's
## shader lights them (the swatch's corner as the map's origin).
func _draw_pattern(item: CanvasItem, rect: Rect2, pattern: Dictionary) -> void:
	for y in int(rect.size.y):
		for x in int(rect.size.x):
			var at := Vector2(rect.position.x + x, rect.position.y + y)
			var along: float = at.x - at.y if pattern.down else at.x + at.y
			if fposmod(along - pattern.phase, pattern.period) < pattern.width:
				item.draw_rect(Rect2(at, Vector2.ONE), pattern.color)


## The pause's marks, a state of the game, not a warning, nothing to click: the label (pause_mark),
## "Paused" in the tool bar's gold and its key, on the HUD's dark panel as the help and the level
## line are (no border, no button look), no taller than the level line beside which it shows; and
## the edges (_pause_edges), a thin gold frame each, laid over the map's part of the screen and over
## the 3D view (_layout_hud). Built after the 3D view: the edge over it is drawn over it.
func _build_pause_mark() -> void:
	pause_mark = PanelContainer.new()
	pause_mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var panel := StyleBoxFlat.new()
	panel.bg_color = HUD_PANEL
	panel.set_corner_radius_all(6)
	panel.content_margin_left = 10.0
	panel.content_margin_right = 10.0
	panel.content_margin_top = 1.0
	panel.content_margin_bottom = 1.0
	pause_mark.add_theme_stylebox_override("panel", panel)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	pause_mark.add_child(row)
	var bold := FontVariation.new()
	bold.base_font = ThemeDB.fallback_font
	bold.variation_embolden = 0.6
	var word := Label.new()
	word.text = "Paused"
	word.add_theme_font_override("font", bold)
	word.add_theme_font_size_override("font_size", 18)
	word.add_theme_color_override("font_color", ToolBar.GOLD)
	var key := Label.new()
	key.text = "Space to resume"
	key.add_theme_font_size_override("font_size", 14)
	key.add_theme_color_override("font_color", Color(ToolBar.PALE, 0.75))
	for label in [word, key]:
		label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		label.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(label)
	pause_mark.visible = false
	$HUD.add_child(pause_mark)
	for i in 2:
		var edge := Panel.new()
		edge.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var frame := StyleBoxFlat.new()
		frame.draw_center = false
		frame.border_color = Color(ToolBar.GOLD, 0.85)
		frame.set_border_width_all(PAUSE_EDGE)
		edge.add_theme_stylebox_override("panel", frame)
		edge.visible = false
		$HUD.add_child(edge)
		_pause_edges.append(edge)


## The tool bar lights the sim's tool.
func _update_tool_hud() -> void:
	tools.selected = sim.tool()
	tools.refresh()


## An order given or cancelled on the map, or the stockpile changed: the markers follow it now, and
## the answers kept on the orders are asked again (_orders_stamp), paused or not.
func _orders_changed() -> void:
	_orders_stamp += 1
	_refresh_markers()


## An order given or cancelled: a line in the journal, the colony's events. The bottom message,
## the readout of the click or drag that gave it, goes: the journal says what came of it.
func _tell(text: String) -> void:
	journal.tell(text)
	_level_toast = false
	message.text = ""


## Transient feedback, bottom centre of the map: the click or key just pressed (a refusal, a
## setting), a drag's or the ladder's readout, a hint. Events of the colony go to the journal
## (_tell, _process).
func _say(text: String, good: bool) -> void:
	_level_toast = false
	message.text = text
	message.add_theme_color_override("font_color", Color("e8f6d0") if good else Color("ff8a7a"))
	message.modulate.a = 1.0
