extends Node3D
## Thin glue: forwards frame time to the Rust TerrierSim, clicks and hover to the 3D view, places props,
## shows feedback. Logic lives in Rust. One layout: the 3D view, full screen, and the mini-map top right
## (minimap.gd). The mini-map shows the same level as a character map (TerrierSlice). Orders are given in the 3D view cut at
## the level (L; TerrierView.pick_level): everything above the level (TerrierSim.view_level) is cut away.
## The digit keys pick the tool, a key being the
## tool's place on the tool bar (tool_bar.gd; the order is `Tool::ALL` in tool.rs): five orders,
## given by a click (the two digs and the felling also over a rectangle, by dragging), the
## stockpile, laid out by dragging a rectangle (a drag that starts on a stockpile cell takes
## cells out), the ladder: a click places it on a cell, PgDn / PgUp set its depth and way (from
## the level it was placed on to the level shown), the next click orders it, Esc or a right click
## drops it (ladder_click); and the cancel tool, whose click or drag cancels the orders the map
## shows in the cell or the rectangle (end_drag). R turns the stairs the stairs tool would carve. Hovering
## a ladder names the levels it links.
## With the cut on, the level line also says where the level is against the surface at the view
## centre; the whole colony is seen from the side under the mini-map (side_view.gd).
## The map full screen (set_view_2d, of the shots alone: no key shows it) takes the same tools for the same cells.
## F6 switches the map between its lively look (motion and light, the default) and the plain one;
## F7 adds scanlines and a vignette to the lively look (TerrierSlice, lively.rs).
## While the room tool or the stairs tool is held the 3D view is the planning view (planning.gd, set_planning; P: on or off): all the colony at once, its land open.
## F8 (or `--ghost-terrain`) shows the terrain above the level cut as a ghost outdoors (a trial,
## off by default; _update_ghost).
## F9 turns the lamps on the dwarves' hats on or off underground, in the level cut (a trial, on by
## default; `--no-lamps`; _shine).
## The keys beside the hour, `,` and `.` set how fast it goes (speed_keys.gd).
## Space pauses the game and resumes it (game_speed.gd: game time stops, the player's camera, HUD
## and orders do not); while paused, a "Paused" label at the top centre and a gold edge around the
## window say so (_layout_hud).

const OK_COLOR := Color(1, 0.86, 0.3, 0.4)
## The grey-blue of a hover where the order is refused, and of a drag or ladder level that orders
## nothing.
const GREY_BLUE := Color(0.6, 0.7, 0.85)
const NOPE_COLOR := Color(GREY_BLUE, 0.22)
## A refused order: the flash on a refused click, and the stairs tool's hover where its order is
## refused. A deep, nearly opaque red, apart from the orange dig markers (a lighter red, half
## transparent over the grass, read as orange).
const REFUSED_COLOR := Color(0.86, 0.04, 0.08, 0.92)
## The same over a block in 3D: a thick frame and hardly any fill (half red over the grass, it read as an
## order's orange); over a ramp, one tone.
const REFUSED_FILL := Color(0.86, 0.04, 0.08, 0.08)
const REFUSED_WIDTH := 0.11
const REFUSED_SLOPE := 0.75
## A block an order leaves out because something stands on it: in 3D a red tile on its top with
## the thing's icon (BLOCKED_ICONS, by TerrierSim.check_area `what`), BLOCKED_ICON m wide, kept
## BLOCKED_TIME seconds after the order.
const BLOCKED_ICONS := {
	"tree": preload("res://ui/blocked/tree.svg"),
	"boulder": preload("res://ui/blocked/boulder.svg"),
	"ramp": preload("res://ui/blocked/ramp.svg"),
	"ladder": preload("res://ui/blocked/ladder.svg"),
}
const BLOCKED_ICON := 0.72
const BLOCKED_TIME := 4.0
# Keys are matched by position (physical keycode, named after US QWERTY), so one press does
# one thing on any layout; the help shows the labels of the active layout (ZQSD on AZERTY).
## The help: one small label that names the key to all of them (HELP_ALL, help_full), by what they are
## for, a line each. {tool_keys} comes from the tools (_update_help).
const HELP := "{H}: keys"
const HELP_ALL := "Orders:   Left click: use the tool   {tool_keys}: tool   0: view only, no tool; again: whole world, then what is dug   {R}: turn stairs   Home: stairs up to the surface   {O}: see where a room's stairs come out\nCamera:   {W}{A}{S}{D} or middle drag: pan   Wheel or +/-: zoom   {Q} / {E}: rotate   {C}: angle   F4: shake on / off\nLevels:   PgUp / PgDn or {T} / {G}: level up / down   {L}: level cut on / off   {X}: low / full walls   F8: ghost terrain\nPlanning (room and stairs tools):   Right drag: turn   {X}: hide what is over the level   {P}: planning view on / off\nMap:   {K}: legend   F6: lively / plain   F7: scanlines   Mini-map: click to go there, wheel to zoom it\nDwarves:   {F}: follow one   {V} or click him in the whole world: his looks ({N}: what he does)   F9: hat lamps\nGame:   Space: pause   {slower} or {faster} key: slower or faster (1×, 2×, 4×)   F3: performance\n{H}: close"
## The help's space inside a group, where a wrap never breaks (_whole_groups); the shots read the
## help with it turned back into a space.
const NO_BREAK := "\u00a0"
## What the player chose for the views, kept from game to game.
const VIEW_FILE := "user://view.cfg"
## The 3D view's angle in a first game (camera_rig.gd ANGLES).
const START_ANGLE := -45.0
## While paused, the gold edge's width (pixels) around the window.
const PAUSE_EDGE := 3
## The bottom message (a toast) keeps this many pixels clear of the tool bar where it can
## (_layout_hud).
const MESSAGE_ROOM := 12.0
## The side view leaves the journal this many pixels, its lines and a gap (_layout_hud).
const JOURNAL_ROOM := 160.0
## A normal game (no --shots, no --bench* but --bench-play) starts on a world this many cells across; --world=N
## overrides it. The sim's own default (48) is untouched: the shots, the benches (but --bench-play) and the tests
## keep it.
const GAME_WORLD_SIDE := 128
## And so many levels high at least, a game saved with fewer too (TerrierSim.deepen): about 30 under the meadow, 20 over it. 24 without it, in the
## shots and the benches (but --bench-play) but with --deep.
const GAME_WORLD_LEVELS := 48
## Markers and the hover box stop this far above the level cut (they would hide it).
const CUT_MARGIN := 0.03
const FIT_STEP := 4.0
## How many orders' markers are fitted a frame after a dig (_fit_some).
const FIT_AT_ONCE := 200
## See `_move_rim`, in levels.
const RIM_FAR := 3.5
## How dark the sun's shadows are over the level cut: whole, the trees' weigh on its floors.
const CUT_SHADOW := 0.65
## The same over the whole world: whole, they were black under the trees and navy blue at a cave's mouth, and
## white flowers turned violet in them.
const WHOLE_SHADOW := 0.8
## No wall (torch_at); how tall a torch is under its flame's middle, in metres, and how near it a click is on it, in pixels.
const NO_TORCH := Vector3i(-1, -1, -1)
const TORCH_TALL := 0.4
const TORCH_CLICK := 14.0
const DIVE_AFTER := 0.3
const RISE_AFTER := 1.0
## What is round the model (_show_model).
const MODEL_NIGHT := Color(0.07, 0.09, 0.13)
## The sun's energy there: at the whole world's (sun.tscn, over a deeper meadow) the cut's pale
## floors were washed out.
const CUT_SUN := 1.12
## Where the placeholder dwarf (no model file) holds the item he carries; the model holds it in
## his hands (DwarfView.hold_point): a pebble sitting on top of his right shoulder, as far
## out as the carried log (CARRIED_LOG_AT) and a little behind, clear of his beard and face from
## every side, its top under his helmet's brim (0.86 m up there) (his feet at the origin, facing +z).
const CARRIED_AT := Vector3(-0.29, 0.72 + Props.STONE_HEIGHT / 2.0, -0.13)
## A log in 3D (Props.LOGS), about as thick as a tree's trunk and two thirds of a block long at
## most, lying on the floor (_refresh_items).
const LOG_RADIUS := 0.1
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
## it lies there FELL_REST, its leaves come off (FELL_SHED), and its bare trunk is the logs, which
## roll to their pile (LOGS_ROLL, one LOGS_APART after the other, LOGS_HOP high). With no side open
## it sinks where it stands, as long (_fell_prop).
const FELL_TIME := 0.6
const FELL_REST := 0.1
const FELL_SHED := 0.5
const LOGS_ROLL := 0.4
const LOGS_APART := 0.08
const LOGS_HOP := 0.18
## A queued fell order's marker, as a forester's: a band of the markers' orange painted round the
## trunk, FELL_BAND = [its foot, its top, its radius], and the edge of the tree's cell on the ground,
## FELL_EDGE wide (a box round the trunk, before, hid it and the dwarf chopping).
const FELL_BAND := [0.36, 0.54, 0.15]
const FELL_EDGE := 0.07
## A crown between the camera and a dwarf, an item or an order is thinned (tree.gdshader `thin`:
## this share of its pixels left out), so the player sees who works under it and what lies there:
## its leaves are on the line from the thing's middle to the camera (_crown_hides). A tree beside
## it stays whole. Looked for only where the crown's axis, from CROWN_FROM of the tree's height
## (where the crowns start) up to its middle (1.1 m under the top), passes within CROWN_REACH
## metres of the thing, across the view (no crown is wider). A dwarf is looked at by his head
## (DWARF_LOOK up), what a low tier hides first.
const CROWN_THIN := 0.6
const CROWN_REACH := 1.6
const CROWN_FROM := 0.5
const DWARF_LOOK := 0.68
## Crowns stand up towards the camera: the columns looked in for a point's are this far ahead of
## it along the view at rig.PITCH, less at a steeper angle (_crown_ahead).
const CROWN_AHEAD := 2.5
## _tree_squares' squares: this many columns a side.
const TREE_SQUARE := 8
## A stockpile in 3D: its floor is trodden, what is left of its colour on grass and on bare ground (stockpile.gdshader),
## and logs lie end to end round the whole, but along a wall: how thick, their middle how high and how far in from the edge of a cell,
## and how much longer than it, so that they cross at the corners.
const TRODDEN_GRASS := Color(1.0, 0.77, 0.80)
const TRODDEN_GROUND := Color(0.90, 0.80, 0.70)
const RAIL_RADIUS := 0.052
const RAIL_UP := 0.03
const RAIL_IN := 0.07
const RAIL_LENGTH := 1.02
## Queued orders in 3D: their markers (the orange of their see-through silhouette, xray.gd).
const STONE_TINT := Color(0.82, 0.86, 0.92)
const ORDER_COLOR := XRay.ORDER
## A block to dig or smooth: a light fill and strong edges (order_box.gdshader), so what it covers stays in
## sight (filled at ORDER_COLOR's alpha, a hall to smooth was one orange slab).
const ORDER_FILL := Color(ORDER_COLOR, 0.13)
const ORDER_EDGE := Color(ORDER_COLOR, 0.85)
const ORDER_EDGE_WIDTH := 0.045
const ORDER_SLOPE := 0.32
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
## The ladder tool's preview in 3D: a box over each block the ladder it would order digs, edged in
## the drag's orange, and over the block it stops on, in grey-blue; seen through the terrain (the blocks
## under the level's floor too: _show_ladder_3d).
const LADDER_TINT := DRAG_ORANGE
const LADDER_STOP := GREY_BLUE

@onready var sim: TerrierSim = $Sim
@onready var world: TerrierView = $World
@onready var slice: TerrierSlice = $Slice
@onready var map_camera: Camera2D = $Slice/Camera
@onready var rig: Node3D = $CameraRig
@onready var camera: Camera3D = $CameraRig/Camera3D
@onready var highlight: MeshInstance3D = $Highlight
@onready var help: Label = $HUD/Help
@onready var level_label: Label = $HUD/Level
## The level shown, with its buttons, and under it `level_label`: where it is, what is pointed at, who is followed.
var level_panel: PanelContainer
var level_title: Label
var dial: Dial
var portraits: Portraits
## What the player pulls the mini-map and the side view by, and the sizes he gave them, shares of the window's: `wide`, of both; `map` and
## `side`, how high each is. 0: their own.
var sizers: Array[PanelSizer] = []
var _sizes := {"wide": 0.0, "map": 0.0, "side": 0.0}
## Their sizes when an edge was pressed, in pixels: the width, the map's height, the side view's.
var _pulled_from := Vector3.ZERO
## Who is in the colony and how he is.
var colony: ColonyList
@onready var message: Label = $HUD/Message
## The tool bar, bottom left (tool_bar.gd): greyed over the whole world.
var tools: ToolBar
## While the game is paused (Space, game_speed.gd): the "Paused" label, top centre under the help, and
## the gold edge around the window (_build_pause_mark, placed by _layout_hud).
var pause_mark: PanelContainer
var _pause_edge: Panel
var _pause_key: Label
## A room is laid out, and the game paused for it (_hold_time).
var _laying := false
var _time_held := false
const HELD := "until it is ordered or dropped"
const CLOSED := "until you close it"
## How far, in pixels, the mouse may move between a press and its release for a click.
const TAP := 8.0
## How far over the room its own ladder or spiral goes, and its other ways out (TerrierSim.check_room). Never changed in place.
var _room_up := 0
## Where its way in is to start, when it needs one.
var _room_entry := ANYWHERE
## The way in it was given was taken off (`_drop_entry`): it cannot be ordered until another of its ways out leads to it.
var _no_entry := false
var _room_more: Array[Vector4i] = []
const MOST_WAYS := 6
## What is put down grows to its size in so many seconds; it lies at most so far from him.
const PUT_GROWS := 0.25
const PUT_NEAR := 1.6
## Half the width of the thread up planned stairs, and how thick their landings are drawn, in cells.
const THREAD := 0.07
const LANDING := 0.12
## A room two high, and a level of ground over it: how far under the ground the planning view opens at the least.
const UNDER := 3
## What the mouse holds of the room laid out, in the view (_room_press); empty: nothing.
var _grab := {}

const DwarfView := preload("res://dwarf_view.gd")
const BirchLogs := preload("res://birch_logs.gd")
const DwarfLooks := preload("res://dwarf_looks.gd")
const Wardrobe := preload("res://wardrobe.gd")
const HudStyle := preload("res://hud_style.gd")
const ColonyList := preload("res://colony_list.gd")
const Dial := preload("res://dial.gd")
const PanelSizer := preload("res://panel_sizer.gd")
const Portraits := preload("res://portraits.gd")
const DigFeel := preload("res://dig_feel.gd")
const SideView := preload("res://side_view.gd")
const DwarfEye := preload("res://dwarf_eye.gd")
const Altitude := preload("res://altitude.gd")
const Daylight := preload("res://daylight.gd")
const SkyClock := preload("res://sky_clock.gd")
const SpeedKeys := preload("res://speed_keys.gd")
const Supplies := preload("res://supplies.gd")
const Journal := preload("res://journal.gd")
## How wide the dark under a stone, a crate and a pile of logs is (metres; _ground_items), and how dark.
const STONE_DARK := 0.52
const CRATE_DARK := 1.4
const PILE_DARK := 1.45
const DARK := 0.55
## Its share in the sun, whose shadow falls behind them.
const DARK_IN_SUN := 0.9
## How far off its cell's middle, at least and at most, what stones lie there loose are (metres), towards one of its
## corners, give or take STREWN_ASIDE (radians): in the middle he who stands or walks there had them through his boots.
const STREWN := [0.38, 0.43]
const STREWN_ASIDE := 0.2
## Game seconds from one lighting of the items to the next (_light_items).
const RELIGHT_EVERY := 0.06
const Greetings := preload("res://greetings.gd")
const ToolBar := preload("res://tool_bar.gd")
const XRay := preload("res://xray.gd")
const GameSpeed := preload("res://game_speed.gd")
const MiniMap := preload("res://minimap.gd")
const SectionView := preload("res://section_view.gd")
const Planning := preload("res://planning.gd")
const RoomGrips := preload("res://room_grips.gd")
const RoomTags := preload("res://room_tags.gd")
const StairsTag := preload("res://stairs_tag.gd")
const RoomCard := preload("res://room_card.gd")
const RoomGhost := preload("res://room_ghost.gd")
## A room's access where it does best (TerrierSim.check_room).
const ANYWHERE := Vector3i(0, -1, 0)
const SaveGame := preload("res://save_game.gd")
## The dark panel behind the help and level lines (they run over bright grass and sky).
const HUD_PANEL := HudStyle.BACK
## What the tool bar, the journal and the eye leave under them: the message's line.
const LOW_ROW := 44.0
## A window lower than this gives the dial's room to the wardrobe.
const LOW_WINDOW := 820.0
## The panels on the right are between these shares of the window's width, and the mini-map at least so high, in pixels.
const PANEL_WIDE := Vector2(0.14, 0.45)
const MAP_LEAST := 110.0
## The map legend's samples (_build_map_legend): a light frame round each, so a dark one (the
## solid ground's fill, the unknown's black) reads on the dark panel.
const LEGEND_FRAME := Color(0.56, 0.59, 0.64)

## One view per sim dwarf, by index. The first is `dwarf`: the camera follows him (F).
var dwarves: Array[DwarfView] = []
var dwarf: DwarfView
## The colony from the side with the level shown on it, under the mini-map (3D).
var side: SideView
## What a clicked dwarf sees (dwarf_eye.gd), and whether the world is shown to him now (_show_eye).
var eye: DwarfEye
var _eye_on := false
## The haze and clouds of a view from high up.
var altitude: Altitude
var daylight: Daylight
var sky_clock: SkyClock
var speed_keys: SpeedKeys
var supplies: Supplies
## The map's legend (K; off at the start), where _layout_hud puts it (_build_map_legend).
var map_legend: PanelContainer
var legend_on := false
## The ghost terrain asked for (F8, `--ghost-terrain`), whether it shows (_update_ghost), and its
## material (ghost.gdshader).
var ghost_terrain := false
## The hats' lamps underground (F9; _shine).
var lamplight := true
var _ghost_shown := false
var _ghost_material: ShaderMaterial
## The F3 readout (perf_overlay.gd), placed by _layout_hud.
var perf: CanvasLayer
## Hit and break effects (dig_feel.gd: where they are tuned), one per dwarf; this one is the first
## dwarf's, the only one that shakes the camera.
var feel: DigFeel
var hover := {}
## The main screen shows the map, full screen, not the 3D view (set_view_2d).
var view_2d := false
## The mini-map, and whether it shows (the shots and the benches but --bench-play start without: most measure the screen).
var minimap: MiniMap
## The room tool's section, under it (_show_room).
var section: SectionView
## How each room ordered gets on, over it, and its box in 3D (_outline_rooms), with what they were built for.
var room_tags: RoomTags
var stairs_tag: StairsTag
var room_card: RoomCard
var room_ghost: RoomGhost
var planning: Planning
## The room tool goes with it (P; not in the shots and benches, made for the level cut).
var plan_rooms := true
## The level shown before the view opened, and the one it took so that a room fits under the ground, when it did.
var _level_before := Vector2i(-1, -1)
var _arrival_material: ShaderMaterial
var _arrow_material: StandardMaterial3D
## The arrow's mesh (_arrow), made once.
var _arrow_mesh: ArrayMesh
var _astray_material: StandardMaterial3D
## The room's box while the view is where a way out of it comes out.
var _under_materials: Array[ShaderMaterial] = []
var _room_outlines: Node3D
var _outlines_key := []
var minimap_on := true
## Time spent in the bridge (sim advance, plus the 3D terrain rebuild in 3D) and in the hover
## pick last frame, for the F3 readout and --bench.
var sim_usec := 0
var hover_usec := 0
## The whole of _process and its crown thinning (_thin_crowns, 0 when the 3D view is not drawn)
## last frame, for --bench-busy.
var process_usec := 0
var crowns_usec := 0
## Seconds the hover box shows a refusal (_refuse), and what is left of them.
const REFUSED_FLASH := 0.6
var _refused_flash := 0.0
## The blocks shown as left out (_show_blocked), what they were last shown for: [them, level
## cut, level], their tiles and icons in 3D; after an order, how long they stay, which they are
## and the [level cut, level] they were given at.
var _blocked_view: Node3D
var _blocked_key := []
var _blocked_tile: PlaneMesh
var _blocked_left := 0.0
var _blocked_told: Array = []
var _blocked_at := []
## The props' depth fade overlays, by factor (_fade_overlay).
var _fades := {}
## The hour's light in them.
var _faded_by := Color.WHITE
var _marker_mesh: BoxMesh
## Its material, by which of the blocks round it are ordered too (_join_marker).
var _marker_looks := {}
var _work_marks := WorkMarks.new()
## Looking only, what stands for the orders' marks (`_mark_sites`).
var _work_signs := preload("res://work_signs.gd").new()
var _marker_wedge: Mesh
var _fell_marker: ArrayMesh
## The standing trees' props, by their cell.
var _tree_props := {}
## The standing trees' props by square of TREE_SQUARE x TREE_SQUARE columns, each as [its column
## (x, z), the prop], for _thin_crowns.
var _tree_squares := {}
## The crowns thinned (_thin_crowns), those hiding an item or an order, and what that was found
## for: [items key, the view's direction]; emptied when the orders or the trees change.
var _thinned := {}
## The sun's energy over the whole world (sun.tscn).
@onready var _whole_sun: float = $Sun.light_energy
var _thin_static := {}
var _thin_key := []
## Whether the crowns, and the shadows' fit, wait for the next frame: the one a block is dug has enough to do.
var _thin_waits := false
var _shadows_wait := false
## By still point (_still_points) in sight, the crowns hiding it from _thin_seen.
var _thin_points := {}
var _thin_seen := []
## The height the cut's rim is drawn at now (_move_rim).
var _rim := INF
## The ground's heights given to the see-through pass (XRay.set_roofs).
var _roofs: Texture2D
## Per dwarf view, the crowns hiding him and what that was found for: [the point looked at, the
## view's direction, the crowns]; emptied when the trees change.
var _thin_dwarves := {}
## Cells whose logs wait for their tree's fall to end before they show (_fell_prop).
var _falling := {}
## The logs rolling from where a felled tree's trunk lay to their pile (_roll_logs), by its cell:
## [the seconds since, the places along the trunk].
var _rolling := {}
## A queued ramp order's wedge: the markers' orange, seen through the block it is carved from
## (order_wedge.gdshader).
var _order_wedge_material: ShaderMaterial
## A ladder order's ghost ladder (_fit_ghost): the wedge material in LADDER_GHOST_COLOR.
var _ladder_ghost_material: ShaderMaterial
## The stairs tool's warning shown (a pick's `ramp_note`), taken away with its cause.
var _ramp_note := ""
## The hover highlight over a stockpile laid out (the scene's box), and a wedge over a ramp (_wedge, same material); over a block, _aim_box.
var _highlight_box: Mesh
## The hover's over a block, the same in OK_COLOR or NOPE_COLOR: its edges strong, and seen through the ground, so one sees how far down it goes.
var _aim_box: BoxMesh
## What it is on and on which level, by the pointer (_tell_aim).
var _aim_tag: PanelContainer
## The hover box's shape for a dig tool's drag, with its own look (DRAG_FILL, DRAG_EDGE).
var _drag_box: BoxMesh
## The hover's box where the order is refused (REFUSED_FILL, edges in REFUSED_COLOR).
var _refused_box: BoxMesh
## The hover's last wedge, and what it was built for: [block, rise, level cut, level].
var _wedge_mesh: ArrayMesh
var _wedge_key := []
## Per tool, in the tool bar's order: {id, name, key, verb, group, ramp, drag}
## (TerrierSim.tool_info, from tool.rs `Tool::ALL`, the one table of tools).
var _tools: Array = []
## Which way the camera was when the markers were fitted (_fit_markers), as signs of x and z.
var _marked_from := Vector2i.ZERO
## Where the pointer was, on which level, and the terrain, when `hover` was last looked at; whether it waits for the next frame.
var _hover_at := []
var _hover_terrain := -1
var _hover_waits := false
## Whether the terrain's times are printed: for the benches and the shots, a line on the console costing a player a millisecond or more.
var _tells := not OS.get_cmdline_user_args().is_empty()
## The order markers under $Markers, by block (_refresh_markers).
var _markers := {}
## Those still to fit after a dig (_fit_some), whether to go through them all again, and what they were last all fitted to at once.
var _to_fit: Array = []
var _fit_again := false
var _fitted_cut := []
## The journal, bottom right (journal.gd).
var journal: Journal
var greetings: Greetings
## Items in 3D: a stone or a log per item (TerrierSim.item_pebbles), a crate per cell of rations, by how many; a multimesh per shape (_item_views); the
## stockpile's tiles (TerrierSim.stockpile_tiles), and what they were last built for: [items
## version, level cut, level].
var _pebbles: Array[MultiMeshInstance3D] = []
## The stones, crates and logs the level cut or the planning view hides from the player, for the eyes of the dwarf looked from alone.
var _eye_pebbles: Array[MultiMeshInstance3D] = []
var _eye_rations: Array[MultiMeshInstance3D] = []
var _eye_logs: Array[MultiMeshInstance3D] = []
## By cell, where the stones that lie loose on its floor are drawn (DwarfView.stones).
var _loose_stones := {}
## By cell, how its crate is drawn (DwarfView.crates).
var _crates := {}
## The cells whose middle a pile takes: stacked stones, logs, a crate (DwarfView.piles).
var _piles := {}
## By dwarf index, the pebble he holds while he carries a stone.
var _carried: Array[MeshInstance3D] = []
## Logs in 3D, as the pebbles, and by dwarf index the log he holds while he carries one.
var _logs: Array[MultiMeshInstance3D] = []
## Which logs are birch (birch_logs.gd), and the first of `_logs` that draws one: after the brown ones, as many.
var birch: BirchLogs
var _birch_from := 0
var _rations: Array[MultiMeshInstance3D] = []
## The loaf of a carried ration.
var _loaf: Mesh
var _carried_logs: Array[MeshInstance3D] = []
var _tiles: MultiMeshInstance3D
## The logs round it, by shape.
var _rails: Array[MultiMeshInstance3D] = []
## And by cell, the two ends of each, seen from above (DwarfView.rails).
var _rail_ends := {}
var _items_key := []
## The wind (set_wind), and the game time it has blown for.
var wind_strength := 1.0
var _wind_time := 0.0
## The view the sun's shadows were last fitted to, and how near and far it went (_fit_shadows).
var _shadows_view := []
var _shadows_fit := Vector2.ZERO
## Where the items lie, by the MultiMesh that draws them (_show_items), and the seconds till the lamps, which
## move, light them anew (_light_items).
var _item_feet := {}
## And their places, by the same.
var _item_places := {}
## How fast a dwarf turns to where he goes, per second.
const TURN_EASE := 16.0
## How far out of the picture a dwarf's limbs stop moving, in blocks (DwarfView.be_seen).
const OUT_OF_SIGHT := 4.0
var _relight_in := 0.0
## The level cut is there for the dwarf followed, who went under ground (_dive), and how long he has been under, or out again.
var _dived := false
var _dive_wait := 0.0
var _lit_by_night := false
var _dark: MultiMeshInstance3D  # under them (_ground_items)
## All the keys in the help (H, or a click on it), else only how to show them.
var help_full := false
## The bottom message is the level cut's "Level N" (set_level_cut), kept to the level shown.
var _level_toast := false
## By label, the [text, width] _fit last fitted it to.
var _fitted := {}
## The drag under way on the map (stockpile or dig tool): the pick where it started, with `at`
## its screen position and, for a dig tool, `area` (_check_area); empty when there is none.
var _drag := {}
## The ladder tool's preview in 3D: its boxes (_show_ladder_3d), their materials (LADDER_TINT,
## LADDER_STOP) and what they were built for.
var _ladder_preview: Node3D
var _ladder_materials: Array[ShaderMaterial] = []
var _ladder_key := []
## The ladder tool placed (ladder_click): `cell`, the map cell it was placed on (on the level then
## shown), and `check`, what a click would order (TerrierSim.check_ladder) with `key`, what it was
## asked for; empty when it is not placed.
var _ladder := {}
## The room tool's floor laid out (room_click): `from` and `to`, two corners on its level; while its drag
## goes on, they are the drag's. `check`, `key`: as the ladder's (_check_room). Its height, kept from one
## to the next.
var _room := {}
var _room_height := 2
## The access asked for ("stairs", "spiral", or "": a ladder where it needs one), kept too, and where (TerrierSim.check_room).
var _room_access := ""
var _room_at := ANYWHERE
var _room_check := {}
## Which of its ways out the view is at, where it comes out (`outlets`, _see_out), -1 for none; and what the view goes back to: `level` and `at`.
var _seen := -1
var _seen_from := {}
var _seen_at := Vector3i.ZERO
## The room already dug under the pointer (_dug_room_at).
var _dug_room := {}
## The stones to lay, before and once ordered.
var _stone_material: ShaderMaterial
## The spiral of the room laid out: orange, seen through the terrain, its steps in lighter and darker shades.
var _spiral_material: ShaderMaterial
var _marker_stone: BoxMesh
## Its preview in 3D: a box as high as the room and one per ladder block, seen through the ground, in the
## orders' orange, red when refused (_show_room), and what it was built for.
var _room_preview: Node3D
var _room_materials: Array[ShaderMaterial] = []
var _room_key := []
var _outline_materials := {}
var _far_materials := {}
## Where a way out of the room laid out gets somewhere, and where it does not (`_show_arrival`).
var _joined_material: ShaderMaterial
var _joined_arrow: StandardMaterial3D
var _astray_box: ShaderMaterial
var _cut_materials := {}
## The column the levels are stepped over (_hold_column).
var _held := {}
## Counts the orders given or cancelled and the stockpile changes made on the map
## (_orders_changed). Answers kept on what the orders are (_check_ladder) are kept for it with the
## sim's tick: while paused the tick stands still, the orders do not.
var _orders_stamp := 0
## The game's save (save_game.gd), and the button for a new game with the question it asks.
var saves: SaveGame
## The dwarves' looks (dwarf_looks.gd), and the panel that changes them.
var looks: DwarfLooks
var wardrobe: Wardrobe
var new_game: Button
## The level cut is shown to look only, with no tool in hand, until one is picked (`_tools_on`): the tool put down (0), or a level gone to
## from the whole world.
var looking := false
## The grips the room laid out is shaped by in the planning view, and the one under the pointer or held.
var grips: RoomGrips
var _over_grip := ""
## Beside the level line in the planning view, with no room laid out: puts the room tool down, as Esc (`_leave_room`).
var leave_room: Button
## The tool held and whether the world was cut when the room tool was picked; empty when it was not picked from another.
var _before_room := {}
## What was just put down, growing: [its MultiMesh, its place, how far on it is] (`_grow_landed`).
var _landed: Array = []
var _ask_new: ConfirmationDialog
## Asks before a room begun is cancelled, and what is done when it is (`_cancel_sure`).
var _ask_cancel: ConfirmationDialog
var _cancel_then := Callable()


func _ready() -> void:
	# --dwarves=N starts with N dwarves (3 by default); the scripted shots film one.
	var filming := Array(OS.get_cmdline_user_args()).any(func(a): return a.begins_with("--shots="))
	var dwarf_count := 1 if filming else 0
	var across := Vector2i.ZERO  # the sim's own
	if filming:  # two runs show the same thing
		seed(0)
		GameSpeed.follow_frames(get_tree())
	# The shots and the benches start without the mini-map and on the whole world.
	var benching := Array(OS.get_cmdline_user_args()).any(func(a): return a.begins_with("--bench"))
	# --bench-play is the exception: the game as it is played, but at noon and with none of the player's choices.
	var played := not (filming or benching) or "--bench-play" in OS.get_cmdline_user_args()
	minimap_on = played
	ghost_terrain = "--ghost-terrain" in OS.get_cmdline_user_args()
	set_lamplight(not "--no-lamps" in OS.get_cmdline_user_args())
	# Its own: the wardrobe and the portraits keep the day's.
	$WorldEnvironment.environment = $WorldEnvironment.environment.duplicate()
	daylight = Daylight.new($Sun, $WorldEnvironment.environment, world, _tree_props)
	add_child(daylight)
	# --hour=: held at that hour; the shots and the benches are at noon, but where they say.
	if filming or benching:
		daylight.held = Daylight.NOON
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--hour="):
			daylight.held = fposmod(arg.trim_prefix("--hour=").to_float(), 24.0)
	set_wind(0.0 if "--no-wind" in OS.get_cmdline_user_args() else 1.0)
	slice.tells = _tells
	_ghost_material = ShaderMaterial.new()
	_ghost_material.shader = preload("res://ghost.gdshader")
	if played:
		if _scripted():
			rig.set_angle(START_ANGLE)
		else:
			_start_view_3d()
		across = Vector2i.ONE * GAME_WORLD_SIDE
	# A calm lowland, in broad flats; the broken one of the first versions with --broken-land, and in the shots and benches (but --bench-play), made for it,
	# but with --calm-land.
	var calm := "--calm-land" in OS.get_cmdline_user_args() or played and not "--broken-land" in OS.get_cmdline_user_args()
	# --caverns: a world with hidden caverns, the colony knowing only what it has seen (none by
	# default: it knows the whole world). The shots run in the world they were made for, with
	# caverns (underground.gd turns them off itself).
	var caverns := filming or "--caverns" in OS.get_cmdline_user_args()
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--dwarves="):
			dwarf_count = arg.trim_prefix("--dwarves=").to_int()
			if dwarf_count < 1:
				printerr("--dwarves takes a number of dwarves, 1 or more")
				get_tree().quit(1)
				return
		# --world=N (N x N cells) or --world=XxZ (X east, Z south): another world size (128 x 128
		# in a normal game, 48 x 48 in the shots and benches but --bench-play); the levels stay as they are.
		elif arg.begins_with("--world="):
			var sides := arg.trim_prefix("--world=").split("x")
			if sides.size() > 2 or not Array(sides).all(func(s): return s.is_valid_int()):
				printerr("--world takes a size in cells: N or XxZ (--world=128, --world=128x96)")
				get_tree().quit(1)
				return
			var refused := TerrierSim.size_refused(sides[0].to_int(), sides[-1].to_int())
			if refused != "":
				printerr("--world: %s" % refused)
				get_tree().quit(1)
				return
			across = Vector2i(sides[0].to_int(), sides[-1].to_int())
	saves = SaveGame.new(_save_path())
	looks = DwarfLooks.new(saves.path)
	var resumed := saves.resume(sim)
	if not resumed.loaded:
		sim.new_game(get_tree().root.get_meta(SaveGame.NEW_SEED, sim.seed), across, dwarf_count, caverns, calm)
	get_tree().root.remove_meta(SaveGame.NEW_SEED)
	# The rock under the land, for a new game as for one saved before there was as much of it.
	var deeper: int = 0 if not played and not "--deep" in OS.get_cmdline_user_args() else sim.deepen(GAME_WORLD_LEVELS)
	var placed := sim.objects()
	for o in placed:
		var node := Props.tree(o.variant, o.height, _tree_room(o, placed)) if o.kind == "tree" else Props.boulder(o.variant)
		node.position = o.position
		$Props.add_child(node)
		if o.kind == "tree":
			node.set_meta("height", o.height)
			node.set_meta("variant", o.variant)
			var cell := Vector3i(o.position.floor())
			_tree_props[cell] = node
			var square := Vector2i(cell.x, cell.z) / TREE_SQUARE
			_tree_squares[square] = _tree_squares.get(square, []) + [[Vector2i(cell.x, cell.z), node]]
	birch = BirchLogs.new(saves.path, sim, deeper)
	saves.beside = birch.keep
	open_view()
	if resumed.loaded:
		rig.position.x = resumed.look.x + 0.5
		rig.position.z = resumed.look.z + 0.5

	add_child(_work_marks)
	_work_signs.hide()
	add_child(_work_signs)
	_marker_mesh = BoxMesh.new()
	_marker_mesh.size = Vector3.ONE * 1.03
	var m := StandardMaterial3D.new()
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.albedo_color = ORDER_COLOR
	m.next_pass = XRay.order_pass  # seen through terrain (xray.gd); a ramp order's wedge is not
	var box_material := _edged(preload("res://order_box.gdshader"), ORDER_FILL, ORDER_EDGE, _marker_mesh.size)
	box_material.set_shader_parameter("width", ORDER_EDGE_WIDTH)
	box_material.next_pass = m.next_pass
	_marker_mesh.material = box_material
	var glass: StandardMaterial3D = m.duplicate()
	glass.albedo_color.a = ORDER_SLOPE  # one tone, no edges: a little more than the boxes' fill
	_marker_wedge = DigFeel.wedge(_marker_mesh.size, glass)
	var paint: StandardMaterial3D = m.duplicate()
	paint.albedo_color.a = 0.95  # paint, not glass
	_fell_marker = _fell_mark(paint)
	_order_wedge_material = ShaderMaterial.new()
	_order_wedge_material.shader = preload("res://order_wedge.gdshader")
	_order_wedge_material.set_shader_parameter("tint", m.albedo_color)
	_ladder_ghost_material = _order_wedge_material.duplicate()
	_ladder_ghost_material.set_shader_parameter("tint", LADDER_GHOST_COLOR)
	_highlight_box = highlight.mesh
	_drag_box = BoxMesh.new()
	_drag_box.size = (_highlight_box as BoxMesh).size
	_drag_box.material = _edged(preload("res://drag_box.gdshader"), DRAG_FILL, DRAG_EDGE, _drag_box.size)
	_refused_box = BoxMesh.new()
	_refused_box.size = _drag_box.size
	_refused_box.material = _edged(preload("res://drag_box.gdshader"), REFUSED_FILL, REFUSED_COLOR, _drag_box.size)
	_refused_box.material.set_shader_parameter("width", REFUSED_WIDTH)
	var over_all := _seen_through(_drag_box.material.shader)  # the same, seen through the terrain
	for tint in [LADDER_TINT, LADDER_STOP]:
		_ladder_materials.append(_edged(over_all, Color(tint, 0.15), Color(tint, 0.95), _drag_box.size))
	_ladder_preview = Node3D.new()
	add_child(_ladder_preview)
	var behind := _edged(over_all, Color(DRAG_FILL, DRAG_FILL.a * 0.5), Color(DRAG_EDGE, 0.45), _drag_box.size)
	_drag_box.material.next_pass = behind  # what a wall before it hides, fainter
	_aim_box = BoxMesh.new()
	_aim_box.size = _drag_box.size
	_aim_box.material = _edged(preload("res://drag_box.gdshader"), OK_COLOR, OK_COLOR, _drag_box.size)
	_aim_box.material.next_pass = _edged(over_all, OK_COLOR, OK_COLOR, _drag_box.size)
	_aim_tag = PanelContainer.new()
	_aim_tag.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_aim_tag.hide()
	var plate := StyleBoxFlat.new()
	plate.bg_color = HUD_PANEL
	plate.set_corner_radius_all(4)
	plate.set_content_margin_all(5.0)
	_aim_tag.add_theme_stylebox_override("panel", plate)
	var said := Label.new()
	said.mouse_filter = Control.MOUSE_FILTER_IGNORE
	said.add_theme_font_size_override("font_size", 14)
	_aim_tag.add_child(said)
	$HUD.add_child(_aim_tag)
	var hollow := Shader.new()  # its far edges too
	hollow.code = over_all.code.replace("cull_back", "cull_disabled")
	for tint: Color in [LADDER_TINT, REFUSED_COLOR]:
		_room_materials.append(_edged(hollow, Color(tint, 0.035), Color(tint, 0.95), _drag_box.size))
	_spiral_material = ShaderMaterial.new()
	_spiral_material.shader = preload("res://spiral_ghost.gdshader")
	_spiral_material.set_shader_parameter("tint", LADDER_TINT)
	_stone_material = _edged(over_all, Color(STONE_TINT, 0.2), Color(STONE_TINT, 0.9), _drag_box.size)
	_arrival_material = _edged(over_all, Color(SectionView.NOTE, 0.22), SectionView.NOTE, _drag_box.size)
	_arrow_material = StandardMaterial3D.new()
	_arrow_material.albedo_color = SectionView.NOTE
	_arrow_material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_arrow_material.cull_mode = BaseMaterial3D.CULL_DISABLED
	_arrow_material.no_depth_test = true
	_arrow_material.render_priority = 3
	_joined_material = _edged(over_all, Color(RoomTags.TONES.good, 0.35), RoomTags.TONES.good, _drag_box.size)
	_joined_material.render_priority = 4  # over the spiral it is the end of
	_joined_arrow = _arrow_material.duplicate()
	_joined_arrow.albedo_color = Color.WHITE
	_joined_arrow.render_priority = 5
	_astray_box = _edged(over_all, Color(REFUSED_COLOR, 0.35), REFUSED_COLOR, _drag_box.size)
	_astray_box.render_priority = 4
	_astray_material = _arrow_material.duplicate()
	_astray_material.albedo_color = REFUSED_COLOR
	for tint: Color in [LADDER_TINT, REFUSED_COLOR]:
		_under_materials.append(_edged(hollow, Color(tint, 0.02), Color(tint, 0.3), _drag_box.size))
	_marker_stone = BoxMesh.new()
	_marker_stone.size = Vector3.ONE * 0.94
	var stone := _edged(preload("res://drag_box.gdshader"), Color(STONE_TINT, 0.28), ORDER_EDGE, _marker_stone.size)
	stone.set_shader_parameter("width", ORDER_EDGE_WIDTH)
	_marker_stone.material = stone
	_room_preview = Node3D.new()
	add_child(_room_preview)
	_room_outlines = Node3D.new()
	add_child(_room_outlines)
	for tone: String in RoomTags.TONES:
		# Work under way in the orders' orange: green was lost on the grass, and told nothing of what it was round.
		var tint: Color = ORDER_COLOR if tone == "good" else RoomTags.TONES[tone]
		var thin := _edged(hollow, Color(tint, 0.0), Color(tint, 0.8), _drag_box.size)
		thin.set_shader_parameter("width", 0.035)
		_outline_materials[tone] = thin
		var line := _edged(preload("res://drag_box.gdshader"), Color(tint, 0.0), Color(tint, 0.85), _drag_box.size)
		line.set_shader_parameter("width", 0.05)
		_cut_materials[tone] = line
		var site := ShaderMaterial.new()
		site.shader = preload("res://site_mark.gdshader")
		site.set_shader_parameter("tint", tint)
		site.set_shader_parameter("half_size", _drag_box.size / 2.0)
		var hidden: ShaderMaterial = site.duplicate()  # by a tree, a bank
		hidden.shader = _seen_through(site.shader)
		hidden.set_shader_parameter("through", 0.3)
		site.next_pass = hidden
		_far_materials[tone] = site
	_blocked_tile = PlaneMesh.new()
	_blocked_tile.size = Vector2.ONE * 0.96
	var red := StandardMaterial3D.new()
	red.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	red.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	red.albedo_color = REFUSED_COLOR
	red.render_priority = 1  # over the drag's box
	_blocked_tile.material = red
	_blocked_view = Node3D.new()
	add_child(_blocked_view)
	_pebbles = _item_views(Props.STONES)
	_logs = _item_views(Props.LOGS)
	_birch_from = _logs.size()
	_logs += _item_views(Props.LOGS, true, true)
	_rails = _item_views(Props.LOGS, false)
	_rations = _item_views(Props.CRATES)
	_eye_pebbles = _item_views(Props.STONES)
	_eye_rations = _item_views(Props.CRATES)
	_eye_logs = _item_views(Props.LOGS)
	for view in _eye_pebbles + _eye_rations + _eye_logs:
		view.layers = DwarfEye.SEEN
	var crust := Props.rock_material()
	XRay.apply(crust, XRay.stone_pass)
	_loaf = Props.item_shapes(Props.LOAF, crust)[0]
	add_dwarf_views()
	dwarf = dwarves[0]
	_build_wardrobe()
	_dark = MultiMeshInstance3D.new()
	_dark.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_dark.multimesh = MultiMesh.new()
	_dark.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_dark.multimesh.use_colors = true  # fainter in the sun (_ground_items)
	var disc := PlaneMesh.new()
	disc.size = Vector2.ONE
	var soft := GradientTexture2D.new()
	soft.gradient = Gradient.new()
	soft.gradient.set_color(0, Color(0, 0, 0, DARK))
	soft.gradient.set_color(1, Color(0, 0, 0, 0))
	soft.gradient.add_point(0.45, Color(0, 0, 0, 0.8 * DARK))
	soft.width = 64
	soft.height = 64
	soft.fill = GradientTexture2D.FILL_RADIAL
	soft.fill_from = Vector2(0.5, 0.5)
	soft.fill_to = Vector2(1.0, 0.5)
	var under := StandardMaterial3D.new()
	under.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	under.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	under.albedo_texture = soft
	under.vertex_color_use_as_albedo = true
	disc.material = under
	_dark.multimesh.mesh = disc
	add_child(_dark)
	_tiles = MultiMeshInstance3D.new()
	_tiles.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_tiles.multimesh = MultiMesh.new()
	_tiles.multimesh.transform_format = MultiMesh.TRANSFORM_3D
	_tiles.multimesh.use_colors = true  # what its floor is (_refresh_items)
	_tiles.multimesh.use_custom_data = true  # which sides are on the stockpile's edge
	var tile := PlaneMesh.new()
	tile.size = Vector2.ONE
	var tint := ShaderMaterial.new()
	tint.shader = preload("res://stockpile.gdshader")
	tint.render_priority = -1  # under the dwarves' rings, which it darkened
	tile.material = tint
	_tiles.multimesh.mesh = tile
	add_child(_tiles)
	_tools = sim.tool_info()
	tools = ToolBar.new(_tools, HUD_PANEL)
	tools.picked.connect(pick_tool)
	tools.looked.connect(look_only)
	$HUD.add_child(tools)
	_update_tool_hud()
	_build_map_legend()
	room_tags = RoomTags.new(sim)
	room_tags.on_screen = _on_screen
	planning = Planning.new(sim, world, rig, $Props)
	add_child(planning)
	plan_rooms = not (filming or benching) and _kept_view("plan_rooms", true) == true
	$HUD.add_child(planning.marks())
	$HUD.move_child(planning.marks(), 0)
	grips = RoomGrips.new(sim, rig)
	$HUD.add_child(grips)
	$HUD.move_child(grips, 1)  # under the panels
	stairs_tag = StairsTag.new()
	room_card = RoomCard.new()
	room_card.access_chosen.connect(_choose_access)
	room_card.surfaced.connect(_stairs_to_surface)
	room_card.ordered.connect(room_click)
	room_card.fitted.connect(_fit_room)
	room_card.dropped.connect(_drop_laid)
	room_card.called_off.connect(_call_off_room)
	room_ghost = RoomGhost.new()
	add_child(room_ghost)
	room_tags.opened.connect(open_ordered_room)
	room_tags.pointed_at.connect(_outline_rooms)
	$HUD.add_child(room_tags)
	$HUD.move_child(room_tags, 0)  # under the panels
	$HUD.add_child(stairs_tag)
	$HUD.move_child(stairs_tag, 1)
	$HUD.add_child(room_card)
	$HUD.move_child(room_card, grips.get_index() + 1)  # its buttons over the grips, under the panels
	minimap = MiniMap.new(slice, rig, camera, HUD_PANEL)
	minimap.picked.connect(look_at_cell)
	$HUD.add_child(minimap)
	section = SectionView.new(sim, HUD_PANEL)
	$HUD.add_child(section)
	section.pulled.connect(_pull_room)
	section.moved.connect(_put_room)
	section.entry_put.connect(_put_entry)
	section.way_added.connect(_add_way)
	section.way_put.connect(_put_way)
	section.way_dropped.connect(_drop_way)
	section.entry_dropped.connect(_drop_entry)
	section.raised.connect(_raise_way)
	section.access_chosen.connect(_choose_access)
	section.access_put.connect(func(at: Vector3i) -> void:
		_room_at = at
		_update_hover(get_viewport().get_mouse_position()))
	section.turned.connect(func(): _update_hover(get_viewport().get_mouse_position()))
	section.dropped.connect(_drop_laid)
	section.stepped.connect(func(by: int): _set_stairs(_room.levels + by, by))
	section.arrived.connect(func(level: int): _set_stairs(level - _room.from.y, 1 if level > _room.from.y else -1))
	section.swung.connect(_swing_stairs)
	section.ordered.connect(room_click)
	section.called_off.connect(_call_off_room)
	section.fitted.connect(_fit_room)
	section.way_seen.connect(_see_out)
	_build_pause_mark()
	journal = Journal.new()
	greetings = Greetings.new(sim)
	$HUD.add_child(journal)
	for line in resumed.lines:
		journal.tell(line)
	_build_new_game()
	leave_room = _hud_button("✕  Close   Esc")
	leave_room.visible = false
	leave_room.pressed.connect(_leave_room)
	RenderingServer.frame_pre_draw.connect(_fit_shadows)
	RenderingServer.frame_pre_draw.connect(_fit_plants)
	altitude = Altitude.new()
	$HUD.add_child(altitude)
	$HUD.move_child(altitude, 0)
	side = SideView.new(sim, HUD_PANEL)
	side.picked.connect(go_to_level)
	side.stepped.connect(step_level)
	$HUD.add_child(side)
	_build_sizers()
	eye = DwarfEye.new(func(i: int) -> String: return sim.dwarf_needs(i).name, world)
	eye.closed.connect(_show_eye)
	$HUD.add_child(eye)
	eye.camera.environment = daylight.eyes
	sky_clock = SkyClock.new()
	$HUD.add_child(sky_clock)
	speed_keys = SpeedKeys.new()
	speed_keys.picked.connect(pick_speed)
	$HUD.add_child(speed_keys)
	supplies = Supplies.new()
	$HUD.add_child(supplies)
	camera.cull_mask &= ~DwarfEye.SEEN
	$Sun.shadow_caster_mask &= ~DwarfEye.SEEN
	$Sun.layers = DwarfEye.BOTH
	for prop in $Props.get_children():
		_show_prop(prop, true)
	for label in [help, level_label, message]:
		label.add_theme_stylebox_override("normal", HudStyle.panel(Vector2(10.0, 4.0)) if label != level_label else StyleBoxEmpty.new())
	help.gui_input.connect(func(event: InputEvent):
		if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
			toggle_help())
	_build_level_panel()
	_apply_view()
	_refresh_markers()  # the orders of a resumed game

	perf = load("res://perf_overlay.gd").new()
	add_child(perf)
	for arg in OS.get_cmdline_user_args():
		if arg == "--bench" or arg == "--bench-matrix":
			var bench: Node = load("res://bench.gd").new()
			bench.matrix = arg == "--bench-matrix"
			add_child(bench)
		elif arg == "--bench-levels" or arg == "--bench-layout" or arg == "--bench-busy" or arg == "--bench-play":
			var bench: Node = load("res://bench.gd").new()
			bench.levels = arg == "--bench-levels"
			bench.layout = arg == "--bench-layout"
			bench.busy = arg == "--bench-busy"
			bench.play = arg == "--bench-play"
			add_child(bench)
		elif arg.begins_with("--shots="):
			var shots: Node = load("res://debug_shots.gd").new()
			shots.out_dir = arg.trim_prefix("--shots=")
			for other in OS.get_cmdline_user_args():
				if other.begins_with("--unknown-shots="):
					shots.unknown_dir = other.trim_prefix("--unknown-shots=")
			add_child(shots)


## Where the view opens: on the first dwarf, at the height of the level shown.
func open_view() -> void:
	var at := sim.dwarf_cell(0)
	rig.position = Vector3(at.x + 0.5, sim.view_level() + rig.FOLLOW_OFFSET.y, at.z + 0.5)


## `delta` is game time (game_speed.gd: 0 while paused); `real`, the player's time, for what
## belongs to him (the HUD's fades).
func _process(delta: float) -> void:
	var start := Time.get_ticks_usec()
	var frame_start := start
	var real := GameSpeed.real(delta)
	_hold_time()
	var events := sim.advance(delta)
	birch.follow(sim)
	_dive(delta)
	if rig.follow != null:
		var cell := sim.dwarf_cell(rig.follow.index)
		if _level_cut() and cell.y != sim.view_level() and not world.is_in_tall_room(Vector3(cell) + Vector3(0.5, 0.0, 0.5)):
			sim.set_view_level(cell.y)  # follow mode: the cut follows the dwarf
			_on_level_changed()
		# In the whole world the view stays over the ground he goes under: from below it, nothing is drawn.
		rig.lowest = -INF if view_2d or _level_cut() or planning.on else sim.surface_level(cell.x + 0.5, cell.z + 0.5)
	if not view_2d:
		_move_rim(real)
		_blow(delta)
		var looks_from := Vector2i(signi(int(camera.global_basis.z.x * 100.0)), signi(int(camera.global_basis.z.z * 100.0)))
		if looks_from != _marked_from:  # other walls show whole
			_marked_from = looks_from
			_fit_markers()
		world.size_badges(rig.camera.size)
		_update_ghost()
		_refresh_items()
		_grow_landed(delta)
		_roll_logs(delta)
		var rebuilt := world.sync_terrain()
		_work_marks.follow(sim, world, sim.view_level() if _level_cut() else -1)
		_mark_sites(real)
		if world.roofs() != _roofs:
			_roofs = world.roofs()
			XRay.set_roofs(_roofs)
			_apply_cut()  # the boulders' depth fade goes by them
		if planning.on:
			planning.pointed = _planned_room()
			var arrivals: Array = _arrivals(_check_room()) if _has_grips() else []
			grips.lowest = tools.get_global_rect().position.y
			grips.follow(_check_room() if _has_grips() else {}, _over_grip, arrivals, room_card.get_rect() if room_card.visible else Rect2())
			planning.joined = arrivals.filter(func(out): return out.leads).map(func(out): return out.at)
			var told := grips.places()
			_place_room_card(told)
			if room_card.visible:
				told.append(room_card.get_rect())
			if room_ghost.visible:
				var stood := Vector3(room_ghost.position)
				told.append(_box_on_screen(stood - Vector3(0.3, 0.0, 0.3), stood + Vector3(0.3, 1.0, 0.3)))
			planning.ordered = room_tags.rooms
			planning.aim = hover.block if _tool_is("room") and hover.get("hit", false) and get_viewport().gui_get_hovered_control() == null else null
			planning.follow(_check_room(), sim.view_level(), _room_height if _tool_is("room") else 1, told)
			planning.keep_clear(_check_room() if _seen < 0 and not _room.is_empty() else {}, section.get_global_rect() if section.visible else Rect2(),
				[level_panel, pause_mark].filter(func(c): return c.is_visible_in_tree()).map(func(c): return c.get_global_rect()))
		else:
			room_card.visible = false
			room_ghost.visible = false
		_fit_some()
		if rebuilt.chunks > 0 and _tells:
			print("terrain_rebuilt chunks=%d usec=%d" % [rebuilt.chunks, rebuilt.usec])
		if rebuilt.cut_usec >= 0:
			# Which walls show whole is known from here on: before, it was the last level's. After a dig on the same level, a few at a time.
			if _fitted_cut != [_level_cut(), sim.view_level()]:
				_fit_markers()
			else:
				_fit_again = true
			if _tells:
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
				if slice.visible:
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
	if wardrobe.visible and not _room.is_empty():  # what is laid out needs the room
		wardrobe.close()
	_show_eye()
	if not view_2d:
		# Dwarves sharing or crossing a cell are drawn aside, so they brush past (3D only).
		var offsets := sim.dwarf_offsets(PackedVector3Array(dwarves.map(func(d): return d.aside())))
		var sides := get_viewport().get_camera_3d().get_frustum()
		# The ground that is drawn whole, where some may be under it: not the one seen through to plan.
		var ground_to := 0 if planning.on or _eye_on or ghost_terrain else sim.view_level() if _level_cut() else sim.world_size().y
		for view in dwarves:
			view.stones = _loose_stones
			view.crates = _crates
			view.rails = _rail_ends
			view.piles = _piles
			view.crowd = dwarves
			var f := sim.dwarf_facing(view.index)
			view.turn_to(atan2(f.x, f.z), TURN_EASE, delta)
			view.follow_sim(offsets[view.index], delta)
			# Above the cut (on a higher level, or climbing onto one), a dwarf is cut away too.
			var shown: bool = planning.shows_dwarf(Vector3(view.position.x, view.real_y, view.position.z)) if planning.on \
				else not _level_cut() or world.cut_keeps(view.real_y) or world.is_in_tall_room(Vector3(view.position.x, view.real_y, view.position.z))
			view.show_to(shown, _eye_on, _eye_on and eye.index == view.index)
			# His shadow may be in sight before he is. In the whole world, what a cliff alone hides of him shows through it (xray.gd).
			view.be_seen(_eye_on or shown and sides.all(func(plane: Plane): return plane.distance_to(view.position) < OUT_OF_SIGHT)
				and not (ground_to > 0 and (_level_cut() or world.is_buried(view.position)) and sim.dwarf_buried(view.index, camera.global_basis.z, ground_to)))
			var carrying := sim.dwarf_carrying(view.index)
			_carried[view.index].visible = carrying == "stone" or carrying == "ration"
			var held: Mesh = _loaf if carrying == "ration" else _shape_for(_pebbles, view.index)
			if _carried[view.index].mesh != held:
				_carried[view.index].mesh = held
			_carried_logs[view.index].visible = carrying == "log"
			if carrying == "log" and _carried_logs[view.index].mesh != _log_for(view.index):
				_carried_logs[view.index].mesh = _log_for(view.index)
			for held_item: MeshInstance3D in view.carried:  # as dark as he is
				if held_item.material_overlay != view.overlay:
					held_item.material_overlay = view.overlay
		if _eye_on:
			eye.follow(dwarves[eye.index], real)
		greetings.advance(dwarves, delta)
		_light_hour()
		_shine(delta)
		start = Time.get_ticks_usec()
		_thin_crowns()
		crowns_usec = Time.get_ticks_usec() - start
	else:
		crowns_usec = 0
	start = Time.get_ticks_usec()
	_pull_grab(get_viewport().get_mouse_position())
	_rehover()
	_place_stairs_tag()
	room_tags.visible = view_2d or (_level_cut() and not looking) or planning.on
	_room_outlines.visible = room_tags.visible
	if room_tags.visible:
		var panels := [tools, minimap, section, room_card, journal, level_panel, colony, side, help, message, new_game, sky_clock, speed_keys, supplies, leave_room].filter(func(c): return c.visible)
		var held: Array = panels.map(func(c): return c.get_global_rect())
		if planning.on and not view_2d:
			held += planning.ruler
		if room_tags.follow(real, _drag.is_empty() and _ladder.is_empty(), held):
			_outline_rooms()
	hover_usec = Time.get_ticks_usec() - start
	# The hovered dwarf (on the map): what he does and why, under the level line; several on one
	# cell: each with his activity.
	var who := ""
	if hover.get("hit", false):
		who = sim.who_on(hover.block)
	var lines: Array[String] = []
	if view_2d:
		lines.append(_level_text())
	elif planning.on:
		lines.append_array(_level_depth())
		lines.append("Right drag: turn   Wheel: zoom   {X}: %s   {P}:\u00a0level\u00a0cut".format({"X": _key_label(KEY_X), "P": _key_label(KEY_P)})
			% ("show rooms above" if planning.lidded else "hide rooms above"))
	elif _level_cut():
		lines.append_array(_level_depth())
		# Always there, so what is under it does not jump as the pointer comes and goes.
		if not looking:
			var pointed := _hover_text()
			lines.append(pointed if not pointed.is_empty() else _tools[sim.tool()].name + ": point at a block")
	if not who.is_empty():
		lines.append(who)
	elif not hover.get("ladder_text", "").is_empty():
		lines.append(hover.ladder_text)
	elif rig.follow != null:  # the followed dwarf: what he does, and his needs
		var followed: Dictionary = sim.dwarf_needs(rig.follow.index)
		lines.append("%s: %s" % [followed.name, followed.text])
	if not _tools_on() and get_viewport().gui_get_hovered_control() == null:
		var at := dwarf_at(get_viewport().get_mouse_position())
		if at >= 0 and (rig.follow == null or rig.follow.index != at):
			var needs: Dictionary = sim.dwarf_needs(at)
			lines.append("%s: %s (click: his looks)" % [needs.name, needs.text])
		var torch := torch_at(get_viewport().get_mouse_position()) if at < 0 else NO_TORCH
		if torch != NO_TORCH:
			lines.append("Torch (click: %s)" % ("light it" if sim.wall_finish(torch) == "torch out" else "put it out"))
	level_label.visible = not lines.is_empty()
	if level_label.visible:
		level_label.text = "\n".join(lines)
	level_title.text = "Whole world" if not view_2d and not planning.on and not _level_cut() \
		else ("Planning · " if planning.on and not view_2d else "") + "Level %s" % sim.level_name(sim.view_level())
	# What is laid out, the map's legend, and in a low window his looks, need the room (planning, the side view says how deep it is).
	_dial_shown(not view_2d and not planning.on and not legend_on and not (wardrobe.visible and get_viewport().get_visible_rect().size.y < LOW_WINDOW))
	var whole := not planning.on and not _level_cut()
	dial.follow(real, 0 if whole else sim.view_level() - sim.level_zero())
	_layout_hud(real)
	var high := 0.0
	if _level_cut():
		high = Altitude.of_level(sim.view_level() - sim.level_zero())
	elif not view_2d and not planning.on and not modelled():
		high = Altitude.of_zoom(camera.size)
	altitude.follow(delta, real, camera, rig.position, high)
	if side.visible:
		side.follow(real, rig.position, rig.global_basis, minimap.map_camera.zoom.x * slice.cell_size(),
			sim.view_level() if _level_cut() or planning.on else -1, [sim.terrain_version(), _orders_stamp])
	_refused_flash = maxf(0.0, _refused_flash - real)
	_blocked_left = maxf(0.0, _blocked_left - real)
	message.modulate.a = maxf(0.0, message.modulate.a - real * 0.4)
	var unsaved := saves.tick(real, sim, _looked_at(), _orders_stamp)
	if not unsaved.is_empty():
		journal.tell(unsaved)
	process_usec = Time.get_ticks_usec() - frame_start


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed:
		# The tool keys, a digit or a letter per tool (`key`), by position, come first: on an
		# AZERTY layout the 6 key types "-". Zoom keys go by the character on the key, not its
		# position: "+" (or "=" on the same key), "-", and the keypad's; held keys repeat through
		# echo events. On AZERTY the key left of "=" (the "-" position) zooms out instead.
		var tool: int = _tools.find_custom(func(t): return tool_key(t) == event.physical_keycode)
		if tool >= 0:
			if not event.echo:
				pick_tool(tool)
			return
		if event.physical_keycode == KEY_0:
			if not event.echo:
				look_only()
			return
		var zoom := 0
		match event.keycode:
			KEY_PLUS, KEY_EQUAL, KEY_KP_ADD: zoom = 1
			KEY_MINUS, KEY_KP_SUBTRACT: zoom = -1
		if zoom == 0 and event.physical_keycode == KEY_MINUS:
			zoom = -1
		if zoom != 0:
			if view_2d:
				map_camera.zoom_step(zoom)
			else:
				rig.zoom_step(zoom)
			return
		match event.physical_keycode:
			KEY_SPACE when not event.echo:
				toggle_pause()
			KEY_COMMA when not event.echo:
				_next_speed(-1)
			KEY_PERIOD when not event.echo:
				_next_speed(1)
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
			KEY_F9 when not event.echo:
				set_lamplight(not lamplight)
				_say("Lamps on the hats: %s" % ("on (in the dark)" if lamplight else "off"), true)
			KEY_C when not event.echo and not view_2d:
				next_angle()
			KEY_V when not event.echo:
				if wardrobe.visible:
					wardrobe.close()
				elif not _room.is_empty():
					_say("Order what is laid out or drop it first, to see his looks", false)
				else:
					open_wardrobe(rig.follow.index if rig.follow != null else 0)
			KEY_N when wardrobe.visible:  # held, it goes on
				wardrobe.next_move(-1 if event.shift_pressed else 1)
			KEY_ESCAPE when wardrobe.visible:
				wardrobe.close()
			KEY_P when not event.echo and not view_2d:
				_toggle_planning()
			KEY_X when not event.echo and planning.on and not view_2d:
				planning.lidded = not planning.lidded
				_items_key = []
				_say("What is over this level: %s" % ("outlined" if planning.lidded else "shown"), true)
			KEY_X when not event.echo and not view_2d:
				set_low_walls(not world.low_walls())
			KEY_HOME when not event.echo and _room.has("levels"):
				_stairs_to_surface()
			KEY_R when not event.echo and _room.has("levels"):
				_swing_stairs()
			KEY_R when not event.echo and not _room.is_empty():
				section.turn()
			KEY_R when not event.echo:
				turn_ramp()
			KEY_O when not event.echo and not _room.is_empty():
				_see_out()
			KEY_ESCAPE when not event.echo and not _ladder.is_empty():
				cancel_drag("Ladder dropped")
			KEY_ENTER, KEY_KP_ENTER when not event.echo and not _room.is_empty():
				if _check_room().tall > 0:
					_fit_room()
				else:
					room_click()
			KEY_ESCAPE when not event.echo and _room_shown():
				_drop_laid()
			KEY_ESCAPE when not event.echo and not _drag.is_empty():
				cancel_drag()
			KEY_ESCAPE when not event.echo and (_tool_is("room") or planning.on) and _tools_on():
				_leave_room()
			KEY_PAGEUP, KEY_T:
				step_level(1)
			KEY_PAGEDOWN, KEY_G:
				step_level(-1)
			KEY_H when not event.echo:
				toggle_help()
			KEY_K when not event.echo:
				legend_on = not legend_on
				_layout_hud()
				_say("Legend: %s" % ("off" if not legend_on else "on" if map_legend.visible
					else "on, but no room for it here now"), true)
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT and planning.on and not view_2d:
		pass  # it turns the view (camera_rig.gd): Esc drops the room
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT:
		if event.pressed and not _ladder.is_empty():
			cancel_drag("Ladder dropped")
		elif event.pressed and _room_shown():
			_drop_laid()
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed and not view_2d and _tools_on():
			rig.follow = null  # the view stays where the order is being given
		if event.pressed and not _tools_on() and dwarf_at(event.position) >= 0:
			open_wardrobe(dwarf_at(event.position))
		elif event.pressed and not _tools_on() and torch_at(event.position) != NO_TORCH:
			switch_torch(torch_at(event.position))
		elif event.pressed and not _tools_on():
			_say("Pick a tool first (%s)" % ToolBar.key_range(_tools), false)
		elif event.pressed and _tools[sim.tool()].drag == "ladder":
			ladder_click(event.position)
		elif event.pressed and not _room.is_empty():
			_room_press(event.position)
		elif event.pressed and _tool_is("stairs"):
			stairs_click(event.position)
		elif event.pressed and not _tools[sim.tool()].drag.is_empty():
			start_drag(event.position)
		elif event.pressed:
			order_dig_at(event.position)
		elif not _grab.is_empty():
			_room_release(event.position)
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
		var gone_feel := _feel_of(gone)
		remove_child(gone_feel)
		gone_feel.queue_free()
		remove_child(gone)
		gone.queue_free()
	for index in range(dwarves.size(), sim.dwarf_count()):
		var view := DwarfView.new()
		view.sim = sim
		view.world = world
		view.index = index
		view.tint = TerrierSlice.dwarf_color(index)
		view.look = looks.of(sim.seed, index)
		add_child(view)
		dwarves.append(view)
		var carried := MeshInstance3D.new()
		carried.mesh = _shape_for(_pebbles, index)
		carried.visible = false
		_hang_carried(view, "stone", carried, CARRIED_AT)
		_carried.append(carried)
		view.load_node = carried
		var carried_log := MeshInstance3D.new()
		carried_log.mesh = _log_for(index)
		carried_log.rotation.x = PI / 2.0  # its axis along his facing
		carried_log.visible = false
		_hang_carried(view, "log", carried_log, CARRIED_LOG_AT)
		_carried_logs.append(carried_log)
		view.log_node = carried_log
		var eaten := MeshInstance3D.new()
		eaten.mesh = _loaf
		if view.hold_point("loaf") != null:
			view.hold_point("loaf").add_child(eaten)
		view.carried = [carried, carried_log, eaten]
		var effects := DigFeel.new()
		effects.sim = sim
		effects.dwarf = view
		effects.camera = camera
		effects.slice = slice
		effects.world = world
		effects.shakes_camera = index == 0
		add_child(effects)
		view.impact.connect(effects.on_impact)
		if index == 0:
			feel = effects


## The dig effects of the dwarf shown by `view` (add_dwarf_views gives each his own).
func _feel_of(view: DwarfView) -> DigFeel:
	for node in get_children():
		if node is DigFeel and node.dwarf == view:
			return node as DigFeel
	return null


## The one of `shapes` (an item's: _pebbles, _logs) dwarf `index` carries.
func _shape_for(shapes: Array[MultiMeshInstance3D], index: int) -> Mesh:
	return shapes[index % shapes.size()].multimesh.mesh


## The same of a log, birch or not.
func _log_for(index: int) -> Mesh:
	return _logs[index % _birch_from + (_birch_from if birch.carried.has(index) else 0)].multimesh.mesh


## The crates and logs that `under_cut` leaves out, for the eyes of the dwarf looked from: as `_refresh_items` lays them.
func _show_unseen(under_cut: Callable) -> void:
	var hidden := func(p: Vector3) -> bool: return not under_cut.call(p)
	var crates := _crates_of(Array(sim.item_pebbles("ration")).filter(hidden))
	var feet := crates.values().map(func(c: Array): return c[0])
	_show_items(_eye_rations, feet, feet.map(_crate_place),
		crates.values().map(func(c: Array): return mini(c[1], _eye_rations.size()) - 1))
	feet = Array(sim.item_pebbles("log")).filter(func(p: Vector3): return hidden.call(p) and not _falling.has(Vector3i(p.floor())))
	var many := {}
	var places := []
	for foot: Vector3 in feet:
		var cell := Vector3i(foot.floor())
		many[cell] = many.get(cell, -1) + 1
		places.append(_log_place(cell, foot.y, many[cell]))
	_show_items(_eye_logs, feet, places, feet.map(func(p: Vector3): return posmod(roundi(17.0 * p.x + 29.0 * p.z), _birch_from)))


## The crates the rations at `points` lie in, by cell: [the crate's foot, how many rations].
func _crates_of(points: Array) -> Dictionary:
	var crates := {}
	for p: Vector3 in points:
		var cell := Vector3i(p.floor())
		var crate: Array = crates.get_or_add(cell, [Vector3(cell.x + 0.5, p.y, cell.z + 0.5), 0])
		crate[1] += 1
	return crates


## Where the crate of the cell around `p` lies, its foot at that height: along a side of the cell, a little askew.
func _crate_place(p: Vector3) -> Transform3D:
	var askew := fposmod(3.1 * p.x + 5.3 * p.z, 1.0) - 0.5
	var side := PI / 2.0 * ((int(p.x) + int(p.z)) & 1)
	return Transform3D(Basis(Vector3.UP, side + 0.4 * askew), p)


## How the logs of a pile on `cell` are turned, along its x.
func _pile_turn(cell: Vector3i) -> Basis:
	var askew := fposmod(3.1 * cell.x + 5.3 * cell.z, 1.0) - 0.5
	return Basis(Vector3.UP, PI / 2.0 * ((cell.x + cell.z) & 1) + 0.3 * askew)


## Where the `nth` log of the pile on `cell` lies, its floor at `y`: on its side, along the pile's x; the logs side by side along its z.
func _log_place(cell: Vector3i, y: float, nth: int) -> Transform3D:
	var turn := _pile_turn(cell)
	var slot: Vector2 = LOG_PILE[nth % LOG_PILE.size()] * LOG_RADIUS
	return Transform3D(turn * Basis(Vector3.FORWARD, PI / 2.0), Vector3(cell.x + 0.5, y, cell.z + 0.5) + turn * Vector3(0, LOG_RADIUS + slot.y, slot.x))


## A multimesh for each shape of an item's model (Props.item_shapes), empty.
func _item_views(path: String, through := true, pale := false) -> Array[MultiMeshInstance3D]:
	var material := Props.rock_material()
	if through:  # seen through terrain, the carried ones too
		XRay.apply(material, XRay.stone_pass)
	var views: Array[MultiMeshInstance3D] = []
	for shape in Props.item_shapes(path, material, pale):
		var view := MultiMeshInstance3D.new()
		view.multimesh = MultiMesh.new()
		view.multimesh.transform_format = MultiMesh.TRANSFORM_3D
		view.multimesh.use_colors = true  # the depth fade (_refresh_items)
		view.multimesh.mesh = shape
		view.layers = DwarfEye.BOTH
		add_child(view)
		views.append(view)
	return views


## Shows the items lying at `feet`, each as one of `shapes` (its index in `picks`; none given: by
## where it lies), at its transform in `places`, darkened as the ground there, to a point (TerrierView.figure_fade_at).
func _show_items(shapes: Array[MultiMeshInstance3D], feet: Array, places: Array, picks := []) -> void:
	var put_down := _put_down() if shapes == _pebbles or shapes == _logs else []
	var by_shape := shapes.map(func(_shape): return [])
	for i in feet.size():
		var pick: int = roundi(17.0 * feet[i].x + 29.0 * feet[i].z) if picks.is_empty() else picks[i]
		by_shape[posmod(pick, shapes.size())].append(i)
	for k in shapes.size():
		var shown := shapes[k].multimesh
		var before: PackedVector3Array = _item_feet.get(shown, PackedVector3Array()) if not put_down.is_empty() else PackedVector3Array()
		shown.instance_count = by_shape[k].size()
		_item_feet[shown] = PackedVector3Array(by_shape[k].map(func(i): return feet[i]))
		_item_places[shown] = by_shape[k].map(func(i): return places[i])
		for n in by_shape[k].size():
			var i: int = by_shape[k][n]
			shown.set_instance_transform(n, places[i])
			if put_down.any(func(at: Vector3) -> bool: return at.distance_to(feet[i]) < PUT_NEAR) and not before.has(feet[i]):
				_landed.append([shown, places[i], 0.0])
		world.light_items(shown, _item_feet[shown])


## Where the dwarves are who had something in their hands the frame before and no longer have.
func _put_down() -> Array:
	return dwarves.filter(func(v): return v._gestures != null and not v._gestures.carries.is_empty() and sim.dwarf_carrying(v.index).is_empty()) \
		.map(func(v): return v.position)


## What was just put down grows from its size in his hands to its own, on its foot.
func _grow_landed(delta: float) -> void:
	for one: Array in _landed:
		one[2] += delta / PUT_GROWS
		var shown: MultiMesh = one[0]
		var place: Transform3D = one[1]
		var n: int = _item_places[shown].find(place)
		if n < 0:  # taken again
			one[2] = 1.0
			continue
		var size := lerpf(DwarfView.SIZE, 1.0, smoothstep(0.0, 1.0, one[2]))
		var foot := Vector3(place.origin.x, _item_feet[shown][n].y, place.origin.z)
		shown.set_instance_transform(n, Transform3D(place.basis * size, foot.lerp(place.origin, size)))
	_landed = _landed.filter(func(one: Array) -> bool: return one[2] < 1.0)


## Puts a carried item of `kind` in the dwarf's hands (DwarfView.hold_point, where his carry pose
## holds it), or at `fallback` on the placeholder dwarf, which has no hands.
func _hang_carried(view: DwarfView, kind: String, item: Node3D, fallback: Vector3) -> void:
	var hold := view.hold_point(kind)
	if hold == null:
		item.position = fallback
		hold = view
	hold.add_child(item)


## C: the 3D view's next angle (camera_rig.gd ANGLES), kept for the next game (VIEW_FILE).
func next_angle() -> void:
	rig.next_angle()
	_say("3D angle: %s" % ("from above" if rig.angle == -90.0 else "%d°" % roundi(-rig.angle)), true)
	_keep_view("camera_angle", roundi(-rig.angle))


## X: the shown level drawn low, walls and hills (TerrierView.set_low_walls), so it hides
## little of the floors behind, or full height; kept for the next game (VIEW_FILE).
func set_low_walls(on: bool) -> void:
	var cancelled := cancel_drag("")
	world.set_low_walls(on)
	_say(_noting_cancel("Walls and hills of the level: %s%s" % ["low" if on else "full height",
		"" if world.level_mode() else " (with the level cut, %s)" % _key_label(KEY_L)], cancelled), true)
	_level_toast = false
	_apply_cut()
	_keep_view("low_walls", on)


func _keep_view(what: String, value: Variant) -> void:
	if _scripted():
		return
	var kept := ConfigFile.new()
	kept.load(VIEW_FILE)
	kept.set_value("view", what, value)
	var error := kept.save(VIEW_FILE)
	if error != OK:
		push_warning("%s not saved: %s" % [VIEW_FILE, error_string(error)])


func _kept_view(what: String, otherwise: Variant) -> Variant:
	var kept := ConfigFile.new()
	kept.load(VIEW_FILE)
	return kept.get_value("view", what, otherwise)


## The 3D view at the start of a game: the angle and the walls last chosen (next_angle,
## set_low_walls), else START_ANGLE and full walls.
func _start_view_3d() -> void:
	var kept := ConfigFile.new()
	kept.load(VIEW_FILE)  # none yet: the defaults
	# Not the older "degrees" and "angle", chosen among other angles or in another layout.
	var degrees: Variant = kept.get_value("view", "camera_angle", roundi(-START_ANGLE))
	rig.set_angle(START_ANGLE)
	for angle in rig.ANGLES:
		if degrees is int and roundi(-angle) == degrees:
			rig.set_angle(angle)
	world.set_low_walls(kept.get_value("view", "low_walls", false) == true)


## The file this game is saved in: --save=<file>, else the player's one save. None for the shots, the
## benches and a game started on a world of its own (--world, --dwarves, --caverns, --calm-land, --broken-land):
## they leave his save alone.
func _save_path() -> String:
	var args := Array(OS.get_cmdline_user_args())
	for arg: String in args:
		if arg.begins_with("--save="):
			return arg.trim_prefix("--save=")
	var own := args.any(func(a): return a.begins_with("--world=") or a.begins_with("--dwarves=") \
		or a in ["--caverns", "--calm-land", "--broken-land"])
	return "" if own or _scripted() else SaveGame.FILE


## How wide the crown of the tree `o` may be (its radius, metres) not to go through those of the other trees of `placed`.
func _tree_room(o: Dictionary, placed: Array) -> float:
	var room := INF
	for other in placed:
		if other.kind == "tree" and other.position != o.position:
			var way := Vector2(other.position.x - o.position.x, other.position.z - o.position.z)
			if maxf(absf(way.x), absf(way.y)) < Props.CROWN_FAR:
				room = minf(room, way.length() / 2.0)
	return room


## The cell at the middle of the view, on the level shown.
func _looked_at() -> Vector3i:
	var at := Vector2(rig.position.x, rig.position.z)
	if view_2d:
		at = map_camera.position / slice.cell_size()
	return Vector3i(floori(at.x), sim.view_level(), floori(at.y))


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and saves != null:
		saves.save(sim, _looked_at(), _orders_stamp)


## The "New game" button (top left, beside the help: _layout_hud), only in a game that is saved.
func _build_new_game() -> void:
	new_game = _hud_button("New game")
	new_game.visible = saves.on()
	_ask_new = ConfirmationDialog.new()
	_ask_new.title = "New game"
	_ask_new.dialog_text = "Leave this colony and start another in a new world?\n" \
		+ "Its save is kept aside until the next new game."
	_ask_new.ok_button_text = "New game"
	_ask_new.cancel_button_text = "Keep playing"
	_ask_new.confirmed.connect(_start_new_game)
	add_child(_ask_new)
	_ask_cancel = ConfirmationDialog.new()
	_ask_cancel.cancel_button_text = "Keep digging"
	HudStyle.dress_dialog(_ask_new)
	HudStyle.dress_dialog(_ask_cancel)
	_ask_cancel.confirmed.connect(func(): _cancel_then.call())
	add_child(_ask_cancel)
	new_game.pressed.connect(func():
		cancel_drag()
		_ask_new.popup_centered()
		_ask_new.get_cancel_button().grab_focus())


## The level's panel, top left: its name large, a button up and one down, and `level_label` under them; then the dwarves' list.
func _build_level_panel() -> void:
	level_panel = PanelContainer.new()
	level_panel.add_theme_stylebox_override("panel", HudStyle.panel(Vector2(10.0, 5.0)))
	$HUD.add_child(level_panel)
	var column := VBoxContainer.new()
	column.add_theme_constant_override("separation", 1)
	level_panel.add_child(column)
	var beside := HBoxContainer.new()
	beside.add_theme_constant_override("separation", 12)
	column.add_child(beside)
	dial = Dial.new()
	beside.add_child(dial)
	var row := BoxContainer.new()
	row.vertical = true
	row.alignment = BoxContainer.ALIGNMENT_CENTER
	row.add_theme_constant_override("separation", 4)
	beside.add_child(row)
	level_title = Label.new()
	HudStyle.title(level_title, 25)
	row.add_child(level_title)
	for by in [1, -1]:
		var button := _hud_button("▲  Up   PgUp" if by > 0 else "▼  Down   PgDn")
		button.add_theme_font_size_override("font_size", 13)
		for state in ["normal", "hover", "pressed", "hover_pressed"]:
			button.add_theme_stylebox_override(state, HudStyle.key("normal" if state == "normal" else "hover", Vector2(8.0, 1.0)))
		button.pressed.connect(func(): step_level(by))
		button.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
		button.reparent(row)
	level_label.reparent(column)
	for label in [level_label, help]:
		label.add_theme_font_size_override("font_size", 14)
	for label in [level_label, help, message]:  # on their panel they need no outline
		label.add_theme_constant_override("outline_size", 0)
		label.add_theme_color_override("font_shadow_color", Color.TRANSPARENT)
	level_panel.custom_minimum_size.x = ColonyList.WIDTH + 12.0
	portraits = Portraits.new({"stone": _shape_for(_pebbles, 0), "log": _shape_for(_logs, 0), "ration": _loaf},
		func(i: int) -> Dictionary: return looks.of(sim.seed, i))
	add_child(portraits)
	colony = ColonyList.new(sim, portraits.of)
	colony.picked.connect(pick_dwarf)
	$HUD.add_child(colony)


## The mini-map and the side view are sized by their edges: as wide as each other, each as high as he pulls it; kept for the next game.
func _build_sizers() -> void:
	if not _scripted():
		for what: String in _sizes:
			var kept: Variant = _kept_view("panel_" + what, 0.0)
			_sizes[what] = clampf(kept, 0.0, 1.0) if kept is float else 0.0
		if _sizes.wide > 0.0:
			_sizes.wide = clampf(_sizes.wide, PANEL_WIDE.x, PANEL_WIDE.y)
	for panel: Control in [minimap, side]:
		var own := "map" if panel == minimap else "side"
		var sizer := PanelSizer.new(panel)
		$HUD.add_child(sizer)
		sizers.append(sizer)
		sizer.pressed.connect(func(): _pulled_from = Vector3(panel.size.x, minimap.size.y, side.size.y))
		sizer.pulled.connect(func(by: Vector2):
			var view := get_viewport().get_visible_rect().size
			if by.x != 0.0:
				_sizes.wide = clampf((_pulled_from.x + by.x) / view.x, PANEL_WIDE.x, PANEL_WIDE.y)
				if minimap.visible:  # an edge moves alone: as high as it was
					_sizes.map = _pulled_from.y / view.y
			if by.y != 0.0:
				var from := _pulled_from.y if panel == minimap else _pulled_from.z
				_sizes[own] = clampf((from + by.y) / view.y, 0.01, 1.0)
			_layout_hud())
		sizer.let_go.connect(func():
			if _sizes[own] > 0.0:  # as far as it went, not as the pointer did
				_sizes[own] = panel.size.y / get_viewport().get_visible_rect().size.y
			_keep_sizes())
		sizer.reset.connect(func():
			_sizes = {"wide": 0.0, "map": 0.0, "side": 0.0}
			_keep_sizes())


func _keep_sizes() -> void:
	for what: String in _sizes:
		_keep_view("panel_" + what, _sizes[what])


## The level's panel with its dial, or on one line without.
func _dial_shown(on: bool) -> void:
	if dial.visible == on:
		return
	dial.visible = on
	var row: BoxContainer = level_title.get_parent()
	row.vertical = on
	level_title.add_theme_font_size_override("font_size", 25 if on else 18)
	row.get_child(1).text = "▲  Up   PgUp" if on else "▲ PgUp"
	row.get_child(2).text = "▼  Down   PgDn" if on else "▼ PgDn"


## A button of the HUD, on its dark panel, that no key presses.
func _hud_button(text: String) -> Button:
	var button := Button.new()
	button.text = text
	button.focus_mode = Control.FOCUS_NONE  # Space pauses, it does not press it
	for state in ["normal", "hover", "pressed", "hover_pressed"]:
		var panel := HudStyle.panel(Vector2(10.0, 4.0))
		if state == "hover":
			panel.bg_color = HUD_PANEL.lightened(0.15)
		button.add_theme_stylebox_override(state, panel)
	button.add_theme_font_size_override("font_size", 14)
	$HUD.add_child(button)
	return button


func _build_wardrobe() -> void:
	wardrobe = Wardrobe.new(func(i: int) -> String: return sim.dwarf_needs(i).name,
		func(i: int) -> Dictionary: return DwarfLooks.roll(sim.seed, i),
		{"stone": _shape_for(_pebbles, 0), "log": _shape_for(_logs, 0), "ration": _loaf})
	wardrobe.changed.connect(func(i: int, look: Dictionary):
		dwarves[i].dress(look)
		portraits.redo(i)
		if not looks.change(sim.seed, i, look):
			_say("His looks could not be saved", false))
	wardrobe.asked.connect(open_wardrobe)
	wardrobe.closed.connect(_layout_hud)
	$HUD.add_child(wardrobe)


## The wardrobe on dwarf `index` (V, or a click on him in the whole world), the view following him.
func open_wardrobe(index: int) -> void:
	_go_to_dwarf(index)
	wardrobe.open(index, dwarves.size(), dwarves[index].look)
	_layout_hud()


## A click on him in the dwarves' list: the view goes to him and stays on him, what he sees shown; again, it leaves him.
func pick_dwarf(index: int) -> void:
	if rig.follow == dwarves[index]:
		rig.follow = null
		if eye.index >= 0:
			eye.close()
	else:
		cancel_drag()
		_go_to_dwarf(index)
	_layout_hud()


func _go_to_dwarf(index: int) -> void:
	if view_2d:
		set_view_2d(false)
	if not _level_cut() and not planning.on and world.is_buried(dwarves[index].global_position + Vector3.UP * 0.5):
		set_level_cut(true, true)  # under the whole world he is not seen
		_dived = true
	rig.follow = dwarves[index]
	eye.open(index)


## Shows the world to the dwarf whose eyes are open, or no more: not over the map nor the planning view.
func _show_eye() -> void:
	if eye.index >= dwarves.size():
		eye.index = -1
	var on := eye.index >= 0 and not view_2d and not planning.on and _room.is_empty()
	if on == _eye_on:
		return
	_eye_on = on
	world.set_eye(on)
	eye.show_now(on)
	if not on:  # all to the player, before the cut or the planning view hides its own
		for prop in $Props.get_children():
			_show_prop(prop, true)
	_apply_cut()
	_layout_hud()


## A tree or a boulder, whole for a dwarf's eyes though the level cut hides it from the player.
func _show_prop(prop: Node3D, on: bool) -> void:
	prop.visible = on or _eye_on
	for part in prop.find_children("*", "VisualInstance3D", true, false):
		part.layers = DwarfEye.BOTH if on else DwarfEye.SEEN


## The dwarf drawn at `at` on the screen in the whole world, -1 for none. Those under the ground
## do not count.
func dwarf_at(at: Vector2) -> int:
	var best := -1
	var nearest := 1.0
	for i in dwarves.size():
		var p: Vector3 = dwarves[i].global_position
		if world.is_buried(p + Vector3.UP * 0.5) or camera.is_position_behind(p):
			continue
		var feet := camera.unproject_position(p)
		var head := camera.unproject_position(p + Vector3.UP * DwarfView.HEIGHT)
		var tall := maxf(feet.distance_to(head), 24.0)
		var off := Geometry2D.get_closest_point_to_segment(at, feet, head).distance_to(at) / (tall * 0.45)
		if off < nearest:
			nearest = off
			best = i
	return best


## The wall whose torch is drawn at `at` on the screen, in the level cut; NO_TORCH for none. Those whose wall turns its back are not seen.
func torch_at(at: Vector2) -> Vector3i:
	var best := NO_TORCH
	if not _level_cut():
		return best
	var nearest := 1.0
	for torch: Dictionary in world.hung_torches():
		if torch.side.dot(camera.global_basis.z) <= 0.0 or camera.is_position_behind(torch.flame):
			continue
		var foot := camera.unproject_position(torch.flame + Vector3.DOWN * TORCH_TALL)
		var tip := camera.unproject_position(torch.flame + Vector3.UP * 0.2)
		var off := Geometry2D.get_closest_point_to_segment(at, foot, tip).distance_to(at) / maxf(foot.distance_to(tip) * 0.35, TORCH_CLICK)
		if off < nearest:
			nearest = off
			best = torch.wall
	return best


## Puts the torch on `wall` out, or lights it again.
func switch_torch(wall: Vector3i) -> void:
	if sim.light_torch(wall):
		_say("Torch put out" if sim.wall_finish(wall) == "torch out" else "Torch lit", true)


## A new game on another seed: this one saved and put aside, then the scene started afresh, so
## nothing of it is left in the views.
func _start_new_game() -> void:
	var error := saves.save(sim, _looked_at(), _orders_stamp)
	if error.is_empty():
		error = saves.set_aside()
	if not error.is_empty():
		_say("No new game: %s" % error, false)
		return
	saves.path = ""  # nothing more of this game is saved
	GameSpeed.pick(1.0)
	get_tree().root.set_meta(SaveGame.NEW_SEED, randi())
	get_tree().reload_current_scene()


## A run of the shots or the benches, which neither reads nor writes the player's choices.
func _scripted() -> bool:
	return Array(OS.get_cmdline_user_args()).any(
		func(a): return a.begins_with("--shots=") or a.begins_with("--bench"))


## The main screen: the map, full screen and alone, for the shots that read it, or the 3D view, the player's only one. Nothing in the simulation
## changes; the other view's camera is centred on the same spot, at the same level. The one TerrierSlice draws the map
## alone or the mini-map.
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
		if world.level_mode():  # the level may have changed on the map
			rig.glide_height(NAN)
			rig.position.y = sim.view_level() + rig.FOLLOW_OFFSET.y
	_apply_view()
	_fit_planning()


## The mini-map shown or not (the shots: a game always shows it).
func set_minimap(on: bool) -> void:
	minimap_on = on
	_apply_view()
	_layout_hud()


## A click on the mini-map: the 3D view goes to that point of the world (cells x, z).
func look_at_cell(at: Vector2) -> void:
	var size := sim.world_size()
	rig.follow = null
	rig.position = Vector3(clampf(at.x, 0.0, size.x), rig.heading().y, clampf(at.y, 0.0, size.z))


## Space: the game paused, or going on at the speed it paused at (game_speed.gd). Only game time
## stops: the view, the camera, the tools and the orders go on, and so does a drag under way. The
## pause mark shows at once.
func toggle_pause() -> void:
	if _laying:  # goes on when the room is ordered or dropped, also when the player had paused it before
		_time_held = true
		_refused_flash = REFUSED_FLASH
		_layout_hud()
		return
	GameSpeed.toggle_pause()
	_layout_hud()


## The keys beside the hour (speed_keys.gd): the game at `speed`, or paused at 0, where a second click has it go on, as Space. While a room
## is laid out it stays paused until the room is ordered or dropped, and goes on at that speed then.
func pick_speed(speed: float) -> void:
	if speed == 0.0:
		toggle_pause()
		return
	GameSpeed.pick(speed, _laying)
	if _laying:
		toggle_pause()  # tells what it waits for
	_layout_hud()


## `,` and `.`: slower or faster, by a step.
func _next_speed(by: int) -> void:
	var at := SpeedKeys.SPEEDS.find(GameSpeed.going())
	pick_speed(SpeedKeys.SPEEDS[clampi(at + by, 1, SpeedKeys.SPEEDS.size() - 1)])


## The game is paused while a room is laid out, from its first corner until it is ordered or dropped; it goes on then, unless the player had
## paused it before.
func _hold_time() -> void:
	var laying := _room_shown() or _ask_cancel.visible
	if laying == _laying:
		return
	_laying = laying
	if laying and not GameSpeed.paused():
		_time_held = true
		GameSpeed.toggle_pause()
	elif not laying and _time_held:
		_time_held = false
		GameSpeed.toggle_pause()
	_tell_pause()
	_layout_hud()


## What the game waits for, paused. A room ordered already is there whatever comes: it is closed.
func _tell_pause() -> void:
	_pause_key.text = "Space to resume" if not _time_held else "until you answer" if _ask_cancel.visible else CLOSED if _check_room().get("as_is", false) else HELD


func _exit_tree() -> void:
	if _time_held and GameSpeed.paused():  # a new game does not start paused by the last one's room
		GameSpeed.toggle_pause()


func _apply_view() -> void:
	tools.greyed = not _tools_on()
	tools.refresh()
	minimap.visible = minimap_on and not view_2d and not planning.on
	planning.marks().visible = planning.on and not view_2d
	minimap.view.render_target_update_mode = (SubViewport.UPDATE_ALWAYS if minimap.visible
		else SubViewport.UPDATE_DISABLED)
	var home: Node = self if view_2d else minimap.view
	if slice.get_parent() != home:
		slice.reparent(home, false)
	slice.visible = view_2d or minimap.visible
	# The 3D scene is not rendered nor its terrain rebuilt while the map alone is shown.
	get_viewport().disable_3d = view_2d
	map_camera.enabled = view_2d
	map_camera.process_mode = Node.PROCESS_MODE_INHERIT if view_2d else Node.PROCESS_MODE_DISABLED
	rig.process_mode = Node.PROCESS_MODE_DISABLED if view_2d else Node.PROCESS_MODE_INHERIT
	highlight.visible = false
	world.set_ramp_preview(false, Vector3i.ZERO, Vector3i.ZERO)
	slice.set_highlight(false, Vector2i.ZERO, Color(), Vector3i.ZERO)
	level_label.visible = view_2d or world.level_mode()
	_update_help()
	_apply_cut()


func toggle_help() -> void:
	help_full = not help_full
	_update_help()
	_layout_hud()


func _update_help() -> void:
	var labels := {"tool_keys": ToolBar.key_range(_tools)}
	for key in [KEY_W, KEY_A, KEY_S, KEY_D, KEY_Q, KEY_E, KEY_F, KEY_L, KEY_T, KEY_G, KEY_R, KEY_O, KEY_K, KEY_H, KEY_C, KEY_X, KEY_V, KEY_N, KEY_P]:
		labels[OS.get_keycode_string(key)] = _key_label(key)
	labels.slower = _key_label(KEY_COMMA)
	labels.faster = _key_label(KEY_PERIOD)
	speed_keys.name_keys(labels.slower, labels.faster)
	var text := HELP_ALL if help_full else HELP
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


## The label of the key at the position of `key` (named after US QWERTY) on the active layout.
func _key_label(key: Key) -> String:
	var label := DisplayServer.keyboard_get_label_from_physical(key)
	if label == KEY_NONE:
		label = key
	# A sign as it is printed on the key, not its name.
	return String.chr(label) if label > KEY_SPACE and label < KEY_ASCIITILDE else OS.get_keycode_string(label)


## The tools can be used in the view shown: the 3D view cut at the level (or the map alone). Not on the whole world, where no level is shown to point at.
func _tools_on() -> bool:
	return view_2d or (world.level_mode() and not looking) or planning.on


## The tool held lays out what is planned: rooms or stairs.
func _plans() -> bool:
	return _tool_is("room") or _tool_is("stairs")


## The planning view comes with these tools and goes with them: `set_planning` when that changed.
func _fit_planning() -> void:
	var wanted := plan_rooms and not view_2d and _plans() and _tools_on()
	if wanted != planning.on and not (view_2d and planning.on and _plans()):
		set_planning(wanted)
	elif planning.on and _sink_level():
		_on_level_changed()


## The planning view on, or back to the level cut, at the level shown.
func set_planning(wanted: bool) -> void:
	if wanted == planning.on:
		return
	if wanted:
		_show_model(false)
		if _level_toast:
			_say("", true)
			_level_toast = false
		_level_before = Vector2i(-1, -1)
		_sink_level()
		planning.open(sim.view_level(), _room_height)
	else:
		_close_planning()
		world.set_level_mode(true)
	room_tags.all_levels = wanted
	room_tags.refresh()
	_apply_view()
	_on_level_changed()


## On the ground no room can be: the level goes under it for the room tool, and back for the stairs, which start there. True when it changed.
func _sink_level() -> bool:
	var level: int = sim.view_level()
	if not _tool_is("room"):
		if _level_before.x < 0 or level != _level_before.y:
			return false
		sim.set_view_level(_level_before.x)
		_level_before = Vector2i(-1, -1)
		return true
	var ground: int = sim.column_tops(floori(rig.heading().x), floori(rig.heading().z)).x
	if ground <= UNDER or level <= ground - UNDER:
		return false
	_level_before = Vector2i(level, ground - UNDER)
	sim.set_view_level(ground - UNDER)
	return true


## The level it was opened at is shown again, unless another was chosen since, or a room ordered.
func _close_planning() -> void:
	if _level_before.x >= 0 and sim.view_level() == _level_before.y:
		sim.set_view_level(_level_before.x)
	_level_before = Vector2i(-1, -1)
	planning.close(sim.view_level())
	grips.follow({}, "")


## P: the room and the stairs tools with the planning view or in the level cut, kept for the next game.
func _toggle_planning() -> void:
	plan_rooms = not plan_rooms
	_keep_view("plan_rooms", plan_rooms)
	cancel_drag("")
	_fit_planning()
	_say("Planning view with the room and stairs tools: %s" % ("on" if plan_rooms else "off (%s)" % _key_label(KEY_P)), true)


## The room dug under the pointer in the planning view, whatever its level; empty for none, over the HUD and while one is laid out and changed.
func _planned_room() -> Dictionary:
	if view_2d or get_viewport().gui_get_hovered_control() != null or not _drag.is_empty() or not _grab.is_empty() \
			or not _room.is_empty() and not _check_room().get("as_is", false):
		return {}
	var sight: Array[Vector3] = rig.ray(get_viewport().get_mouse_position())
	return planning.room_along(sight[0], sight[1])


## A click on a room in the planning view opens it, its floor's level shown; false when there is none there.
func _open_planned(at: Vector2) -> bool:
	if not planning.on or view_2d:
		return false
	var sight: Array[Vector3] = rig.ray(at)
	var room := planning.room_along(sight[0], sight[1])
	if room.is_empty() or not _room.is_empty() and _check_room().get("low") == room.low:
		return false
	sim.set_view_level(room.low.y)
	_on_level_changed()
	return _open_dug_room(room)


## True when the 3D view is shown cut at the level.
func _level_cut() -> bool:
	return not view_2d and world.level_mode()


## The dwarf followed in the whole world goes under ground, where he is not seen: the view goes down with him, cut at his level, and
## is of the whole world again once he is out. Not for the time of a step under an edge (DIVE_AFTER, RISE_AFTER, seconds of the game).
func _dive(delta: float) -> void:
	if rig.follow == null:
		_dived = false
	if rig.follow == null or view_2d or planning.on or modelled() or not _room.is_empty() or _level_cut() and not _dived:
		_dive_wait = 0.0
		return
	var at: Vector3 = Vector3(rig.follow.position.x, rig.follow.real_y + 0.5, rig.follow.position.z)
	var goes: bool = world.is_outdoors(at) if _dived else world.is_buried(at)
	_dive_wait = _dive_wait + delta if goes else 0.0
	if _dive_wait > (RISE_AFTER if _dived else DIVE_AFTER):
		_dive_wait = 0.0
		var down := not _dived
		set_level_cut(down, down)
		_dived = down


## Level mode in 3D: the world cut at the shared level, or the whole world. The view glides to
## the level's height.
func set_level_cut(on: bool, look := false) -> void:
	var cancelled := cancel_drag("")
	if planning.on:
		_close_planning()
		room_tags.all_levels = false
		_apply_view()
	world.set_level_mode(on)
	_dived = false
	looking = on and look
	if on:
		_show_model(false)
	tools.greyed = not _tools_on()
	tools.refresh()
	level_label.visible = view_2d or on
	_say(_noting_cancel(_level_cut_toast() if on else "Whole world (0: what is dug under it)", cancelled), true)
	_level_toast = on
	_on_level_changed()


## The level cut's bottom message: the level it cuts at (set_level_cut; kept to the level shown
## while it shows, _on_level_changed).
func _level_cut_toast() -> String:
	return "Level %s (%s: whole world)" % [sim.level_name(sim.view_level()), "0" if looking else _key_label(KEY_L)]


## The ghost terrain on or off (F8; _update_ghost).
func set_ghost_terrain(on: bool) -> void:
	ghost_terrain = on
	_update_ghost()


## The wind's strength in the trees and the grass (wind.gdshaderinc): 1, or 0 for none (`--no-wind`).
func set_wind(strength: float) -> void:
	wind_strength = strength
	_blow(0.0)


## The sun's one shadow map over what is in view and no more: over the camera's whole depth, a tree had few of
## its pixels and an edge of shadow was a smear, and still was over all the world's height. The camera's far plane and the sun's own distance
## bound the map. It goes by FIT_STEP metres: at each
## change the shadows' edges move a little. One map (main.tscn), hardly blurred: at the sun's own blur its edges came out
## in dots, at none the slopes were striped.
## Done just before the frame is drawn, once the camera is where it is seen from: fitted earlier, a quick zoom out left the far land out.
func _fit_shadows() -> void:
	if view_2d:
		return
	var screen := get_viewport().get_visible_rect().size
	var view := [rig.camera.global_transform, rig.camera.size, screen, _level_cut(), sim.view_level(), modelled()]
	var seen := view + [sim.terrain_version()]
	if seen == _shadows_view:
		return
	var moved := view != _shadows_view.slice(0, view.size())
	_shadows_wait = not _shadows_wait and not moved
	if _shadows_wait:
		return
	_shadows_view = seen
	var half: Vector2 = Vector2(screen.aspect(), 1.0) * rig.camera.size / 2.0
	var depths: Vector2 = sim.view_depths(rig.camera.global_transform, half, rig.camera.position.z, _level_cut(), modelled())
	var fit := Vector2(floorf(depths.x / FIT_STEP), ceilf(depths.y / FIT_STEP)) * FIT_STEP
	if fit == _shadows_fit and not moved:
		return
	_shadows_fit = fit
	# Nothing in view, or, close up on a high level, all of it behind the camera: a view as deep as nothing showed nothing any more.
	if fit.y <= 0.0:
		$Sun.directional_shadow_max_distance = rig.fit_depth()
		return
	rig.camera.near = maxf(0.05, fit.x)
	rig.camera.far = fit.y
	$Sun.directional_shadow_max_distance = fit.y


## What grows too far to show is not drawn. Just before the frame is, as above: a quick zoom in would show the meadow bare for a frame.
func _fit_plants() -> void:
	if not view_2d:
		world.fit_plants(rig.camera, get_viewport().get_visible_rect().size.y)


## The wind goes on by `delta` seconds of game time: it holds still while paused.
func _blow(delta: float) -> void:
	_wind_time += delta
	RenderingServer.global_shader_parameter_set("wind", Vector2(_wind_time, wind_strength))


## The hour's light on what is shown (daylight.gd).
func _light_hour() -> void:
	var laid := modelled() or planning.on
	var meadow := sim.level_zero()
	daylight.follow(sim.hour(), _level_cut() or laid, CUT_SUN if _level_cut() else _whole_sun, MODEL_NIGHT if laid else null,
		not laid and (not _level_cut() or sim.view_level() >= meadow), meadow, world.roofs())
	altitude.sky = daylight.share
	daylight.eyes.fog_enabled = eye.visible and daylight.eyes.fog_density > 0.0005 and world.is_outdoors(eye.camera.global_position)
	if daylight.open != _faded_by:
		_faded_by = daylight.open
		for factor: Color in _fades:
			DwarfView.set_fade(_fades[factor], factor * daylight.open)


## The hats' lamps on or off (F9; _shine).
func set_lamplight(on: bool) -> void:
	lamplight = on
	world.set_lamplight(on)
	_relight_in = 0.0  # the items too, even paused
	if not on:
		for view in dwarves:
			view.lamp(false, INF)


## At night the dwarves light their lamps out of doors.
## The lamps of the dwarves on the shown level light what is dug there, as its torches do, near which
## they put them out (TerrierView.set_lamps), those nearest the view's middle first when there are more
## than it takes. The torches cast the dwarves' shadows (TerrierView.set_figures).
func _shine(delta: float) -> void:
	if not lamplight:
		_light_items(delta)
		return
	var lit := []
	var figures := []
	for view in dwarves:
		# On the level, or lower in a room seen from one of its upper levels.
		var over: float = view.real_y - sim.view_level()
		var on: bool
		if _level_cut():
			on = over < 0.7 and world.night() > view.dusk() and world.is_outdoors(view.position) or over < 0.7 and over > -0.7 - world.sunk_under(view.position) \
				and sim.surface_level(view.position.x, view.position.z) > sim.view_level() + 1  # under cover
		else:  # the whole world's shows no more than the open country
			on = world.night() > view.dusk() and not modelled() and not planning.on and world.is_outdoors(view.position)
		view.torch_lit = on and world.torch_lit(view.position, view.torch_lit)
		if on:
			figures.append(view)
		var at: Vector4 = view.lamp(on and not view.torch_lit, delta)
		if at.w > 0.0:
			var way: Vector3 = view.lamp_way
			lit.append([Vector2(at.x - rig.position.x, at.z - rig.position.z).length_squared(), at, Vector2(way.x, way.z).normalized()])
	var most: int = world.most_lamps()
	if lit.size() > most:
		lit.sort_custom(func(a, b): return a[0] < b[0])
		lit.resize(most)
	world.set_lamps(PackedVector4Array(lit.map(func(l): return l[1])), PackedVector2Array(lit.map(func(l): return l[2])), rig.position, _wind_time)
	figures.sort_custom(func(a, b): return a.position.distance_squared_to(rig.position) < b.position.distance_squared_to(rig.position))
	var points := PackedVector4Array()
	for view in figures:
		points.append_array(view.figure())
	world.set_figures(points)
	_light_items(delta)


## The items are lit anew every RELIGHT_EVERY, by the hour, and by the lamps when these are on.
func _light_items(delta: float) -> void:
	_relight_in -= delta
	if _relight_in <= 0.0 and (_level_cut() or world.night() > 0.0 or _lit_by_night):
		_lit_by_night = world.night() > 0.0
		_relight_in = RELIGHT_EVERY
		for shown: MultiMesh in _item_feet:
			if not _item_feet[shown].is_empty():
				world.light_items(shown, _item_feet[shown])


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
## (the look-at point; the dwarf's column in follow mode), as "7 below the surface".
## The view centre, so the number answers "how deep is what I look at"; it
## changes as the view pans over hills.
func _level_depth() -> Array[String]:
	var surface := sim.surface_level(rig.position.x, rig.position.z)
	var k := sim.view_level() - surface
	# On the meadow the level says how deep it is.
	if surface < 0 or k != 0 and surface == sim.level_zero():
		return []
	return ["at the surface" if k == 0 else "%d %s the surface" % [absi(k), "below" if k < 0 else "above"]]


## Lays the HUD out, every frame (the window may be resized). The mini-map top right; the help top left,
## wrapped clear of it, right of it the New game button, under it the level line and the F3 readout; the side view under the mini-map; while
## paused, the pause label on the level line's row at the window's centre and the gold edge; the tool bar
## bottom left (greyed over the whole world, its line above it); the message bottom centre; the journal
## bottom right, lifted above the tool bar (and the room of its tip or line) when beside it there is no
## room. The legend above the tool bar, left out while it would cover another part.
func _layout_hud(real := 0.0) -> void:
	var view := get_viewport().get_visible_rect().size
	var right := view.x  # where the mini-map starts
	var width := floorf(view.x * (_sizes.wide if _sizes.wide > 0.0 else MiniMap.WIDTH))
	if eye.visible:
		eye.fit(view.x)
	var over_eye := eye.size.y + 8.0 if eye.visible else 0.0  # what is over the bottom right corner goes up
	var low := view.y - LOW_ROW - JOURNAL_ROOM - over_eye
	if minimap.visible:
		var high := floorf(width * MiniMap.ASPECT)
		if _sizes.map > 0.0:  # the side view keeps its place under it
			high = clampf(floorf(view.y * _sizes.map), MAP_LEAST, maxf(low + over_eye - side.least_height() - 14.0, MAP_LEAST))
		minimap.size = Vector2(width, high)
		minimap.position = Vector2(view.x - width - 12.0, 8.0)
		right = minimap.position.x
	var under_map := minimap.get_rect().end.y + 6.0 if minimap.visible else 8.0
	if section.visible:
		section.position = Vector2(view.x - section.size.x - 12.0, under_map)
		under_map = section.get_rect().end.y + 6.0
		right = minf(right, section.position.x)
	if eye.visible:
		eye.position = view - eye.size - Vector2(12.0, LOW_ROW)
	var side_height := side.height_in(low - under_map, view.y * _sizes.side)
	side.visible = not view_2d and not section.visible and (minimap.visible or planning.on) and side_height > 0.0
	if side.visible:
		side.size = Vector2(width, side_height)
		side.position = Vector2(view.x - side.size.x - 12.0, under_map)
		right = minf(right, side.position.x)
	for sizer in sizers:
		sizer.follow()
	var column := right - help.position.x - 12.0
	new_game.reset_size()
	sky_clock.follow(sim.day(), sim.hour() if daylight.held < 0.0 else daylight.held)
	sky_clock.reset_size()
	speed_keys.follow(GameSpeed.speed, GameSpeed.going())
	speed_keys.reset_size()
	var beside_help := (new_game.size.x + 8.0 if new_game.visible else 0.0) + sky_clock.size.x + 8.0 + speed_keys.size.x + 8.0
	_fit(help, column - beside_help)
	new_game.position = Vector2(help.get_rect().end.x + 8.0, help.position.y)
	sky_clock.position = Vector2((new_game if new_game.visible else help).get_rect().end.x + 8.0, help.position.y)
	speed_keys.position = Vector2(sky_clock.get_rect().end.x + 8.0, help.position.y)
	supplies.visible = not help_full  # the whole help needs the room
	if supplies.visible:
		supplies.follow(sim, real)
		supplies.position = Vector2(speed_keys.get_rect().end.x + 8.0, help.position.y)
		supplies.fit(help.position.x + column - supplies.position.x)
	level_panel.position = Vector2(help.position.x, help.position.y + help.size.y + 4.0)
	pause_mark.visible = GameSpeed.paused()
	if _laying:
		_tell_pause()
	_pause_edge.visible = pause_mark.visible
	_pause_edge.size = view
	var level_column := column
	if pause_mark.visible:
		pause_mark.reset_size()
		pause_mark.position = Vector2(clampf(floorf((view.x - pause_mark.size.x) / 2.0), 12.0,
			right - 12.0 - pause_mark.size.x), level_panel.position.y)
		level_column = pause_mark.position.x - 12.0 - help.position.x
	_fit(level_label, level_column - 22.0)
	level_panel.reset_size()
	leave_room.visible = planning.on and not view_2d and not _room_shown()
	if leave_room.visible:
		leave_room.reset_size()
		var beside := level_panel.get_rect().end.x + 8.0
		leave_room.position = Vector2(beside, level_panel.position.y) if beside + leave_room.size.x <= help.position.x + level_column \
			else Vector2(help.position.x, level_panel.get_rect().end.y + 6.0)
	var under := level_panel.get_rect().end.y + 6.0
	if leave_room.visible and leave_room.position.y > level_panel.position.y:
		under = leave_room.get_rect().end.y + 6.0
	perf.place(Vector2(help.position.x, under), right - 12.0 - help.position.x)
	message.visible = not message.text.is_empty()
	_fit(message, view.x - 24.0)
	message.position = Vector2((view.x - message.size.x) / 2.0, view.y - 6.0 - message.size.y)
	tools.fit(view.x)
	tools.position = Vector2(12.0 + ToolBar.COG, view.y - LOW_ROW - tools.size.y)
	tools.place_popups(view.x)
	var bar := tools.reserved_rect()  # the bar, and above it the room of its tip or 3D line
	if tools.line.visible:
		bar = bar.merge(tools.line.get_global_rect())
	# The message keeps MESSAGE_ROOM clear of the bar: moved right of it where there is room, else it
	# stays centred.
	if message.visible and message.get_global_rect().grow(MESSAGE_ROOM).intersects(bar):
		var x := bar.end.x + MESSAGE_ROOM + 4.0
		if x + message.size.x <= view.x - 12.0:
			message.position.x = x
	if wardrobe != null and wardrobe.visible:
		wardrobe.place(under, bar.position.y - 8.0)
	# The dwarves, where nothing else is on the left: under the F3 readout.
	colony.visible = not view_2d and not planning.on and not section.visible and not legend_on and not help_full \
		and not (wardrobe != null and wardrobe.visible)
	var above := maxf(under, perf.rect().end.y + 6.0) if perf.visible else under
	colony.position = Vector2(help.position.x, above)
	colony.follow(real, bar.position.y - 8.0 - above, rig.follow.index if rig.follow != null else -1)
	journal.size = Vector2.ZERO
	journal.position = view - journal.size - Vector2(12.0, LOW_ROW + over_eye)
	if section.visible and journal.get_rect().intersects(section.get_rect()):  # a small window: its buttons stay clear
		journal.position.x = section.position.x - 12.0 - journal.size.x
	if side.visible and journal.get_rect().intersects(side.get_rect()):
		journal.position.x = side.position.x - 12.0 - journal.size.x
	if journal.position.x < bar.end.x + 12.0:
		journal.position.y = minf(journal.position.y, bar.position.y - 8.0 - journal.size.y)
		for high: Control in [section, side]:  # raised, it may have come beside them
			if high.visible and journal.get_rect().intersects(high.get_rect()):
				journal.position.x = high.position.x - 12.0 - journal.size.x
	journal.modulate.a = 0.0 if wardrobe != null and wardrobe.visible and journal.get_rect().intersects(wardrobe.get_rect()) else 1.0
	# Too long for the row under them (a room's, in a small window), it goes over the bar and the journal, in the map's part.
	var low_row := [tools.get_global_rect()] + ([journal.get_global_rect()] if journal.visible else [])
	if message.visible and low_row.any(func(r: Rect2): return r.intersects(message.get_global_rect())):
		_fit(message, right - 24.0)
		var top := minf(bar.position.y, journal.position.y if journal.visible else INF)
		message.position = Vector2(maxf((right - message.size.x) / 2.0, 12.0), top - 8.0 - message.size.y)
	map_legend.visible = legend_on
	map_legend.size = Vector2.ZERO
	map_legend.position = Vector2(help.position.x, bar.position.y - 4.0 - map_legend.size.y)
	var legend := map_legend.get_global_rect().grow(4.0)
	for other: Rect2 in [help.get_global_rect(), level_panel.get_global_rect(),
			wardrobe.get_global_rect() if wardrobe.visible else Rect2(), eye.get_global_rect() if eye.visible else Rect2(),
			room_card.get_global_rect() if room_card.visible else Rect2(), leave_room.get_global_rect() if leave_room.visible else Rect2(),
			journal.get_global_rect() if journal.visible else Rect2(), perf.rect(),
			side.get_global_rect() if side.visible else Rect2(),
			minimap.get_global_rect() if minimap.visible else Rect2(),
			section.get_global_rect() if section.visible else Rect2(),
			message.get_global_rect() if message.visible else Rect2(),
			new_game.get_global_rect() if new_game.visible else Rect2(), sky_clock.get_global_rect(), speed_keys.get_global_rect(),
			supplies.get_global_rect() if supplies.visible else Rect2(),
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


## A click on the side view: that level is shown, to look only from the whole world as step_level does, and the 3D view goes to `at`, a cell x, z
## with something dug there or ordered; (-1, -1) for none. What is laid out keeps its level: it is ordered or dropped first.
func go_to_level(level: int, at: Vector2i) -> void:
	if _room_shown() or _room.has("levels"):
		_say("Order what is laid out or drop it first, to go to another level", true)
		return
	if not _tools_on() and not looking:
		set_level_cut(true, true)
	if level != sim.view_level():
		step_level(level - sim.view_level())
	if at.x >= 0:
		look_at_cell(Vector2(at) + Vector2(0.5, 0.5))


## One level up or down, in both views. In 3D, the first press out of the whole world only turns
## the cut on, at the current level; a manual change stops follow mode (as panning does). The
## ladder tool placed takes its depth from it; a drag is dropped. While a room is laid out, its
## height goes up or down instead, while stairs are, how far they go, and the level stays.
func step_level(delta: int) -> void:
	if _room.has("levels"):
		_set_stairs(_room.levels + delta, delta)
		return
	if _room_shown():
		_set_room_height(_room_tall() + delta)
		return
	var held := {} if planning.on else _column_at(get_viewport().get_mouse_position())
	if not _tools_on() and not looking:
		set_level_cut(true, true)  # to look only: no tool comes with it
		_hold_column(held)
		return
	var cancelled := false if not _ladder.is_empty() else cancel_drag()
	if not view_2d and rig.follow != null:
		rig.follow = null
		_say(_noting_cancel("Follow dwarf: off (the level was changed)", cancelled), true)
	sim.set_view_level(sim.view_level() + delta)
	_on_level_changed()
	if not planning.on:
		_hold_column(held)


## The ground's column under the pointer in 3D: `{at, mouse}`, where in the world, and on the screen; empty over the HUD, off the ground and
## on the map, where a level is straight under the other. While neither the pointer nor the view moves it stays the one of
## the first step, whatever stands before it on the way.
func _column_at(mouse: Vector2) -> Dictionary:
	if view_2d or get_viewport().gui_get_hovered_control() != null:
		return {}
	if not _held.is_empty() and _held.mouse == mouse and _held.view == _heading():
		return _held
	var sight: Array[Vector3] = rig.ray(mouse)
	var from := sight[0]
	var along := sight[1]
	var under: Dictionary = world.pick_level(from, along) if world.level_mode() else world.pick(from, along)
	if not under.hit:
		return {}
	var block := Vector3(under.block)
	var top := minf(block.y + 1.0, world.cut_height())
	var at := from + along * ((top - from.y) / along.y)
	at.x = clampf(at.x, block.x + 0.15, block.x + 0.85)
	at.z = clampf(at.z, block.z + 0.15, block.z + 0.85)
	return {"at": at, "mouse": mouse}


## After a level step: the column `held` (_column_at) is still under the pointer.
func _hold_column(held: Dictionary) -> void:
	if held.is_empty():
		return
	var at: Vector3 = held.at
	var under: Dictionary = world.pick_level(Vector3(at.x, sim.world_size().y + 1.0, at.z), Vector3.DOWN)
	var top := minf(under.block.y + 1.0, world.cut_height()) if under.hit else float(sim.view_level())
	rig.hold(Vector3(at.x, top, at.z), held.mouse, sim.view_level() + rig.FOLLOW_OFFSET.y)
	_held = {"at": at, "mouse": held.mouse, "view": _heading()}
	_update_hover(held.mouse)


## The rim of the cut goes from the last level shown to this one as the view does (camera_rig.gd): stepping up, the walls grow out of
## where they ended; down, they sink. From farther than RIM_FAR, or from the whole world, it is there at once.
func _move_rim(real: float) -> void:
	if not world.level_mode():
		_rim = INF
		return
	var to: float = world.cut_height()
	if _rim == to:
		return
	_rim = lerpf(_rim, to, 1.0 - exp(-rig.GLIDE_RATE * real)) if absf(to - _rim) < RIM_FAR else to
	if absf(to - _rim) < 0.005:
		_rim = to
	world.set_rim(_rim - sim.view_level())


## The view as it is once it has glided where it goes.
func _heading() -> Array:
	return [rig.heading(), rig.global_basis, rig.ray(Vector2.ZERO)[0]]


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
## (TerrierView.fade_at), by an overlay that multiplies what is drawn (the
## terrain's fade multiplies its colour the same way).
func _apply_cut() -> void:
	var top: float = world.cut_height() if _level_cut() else INF
	XRay.set_floor(sim.view_level() if _level_cut() else -INF)
	var factors := range(1, 4).map(func(depth: int): return world.open_fade_color(depth))
	$Sun.shadow_opacity = CUT_SHADOW if _level_cut() else WHOLE_SHADOW
	Props.fade_trees(float(sim.view_level()) if _level_cut() else -INF, factors)
	_ghost_material.set_shader_parameter("level", float(sim.view_level()))
	for prop in $Props.get_children():
		if prop.has_meta("height"):
			var clip: float = world.tree_clip(Vector3i(prop.position.floor()), prop.get_meta("height"))
			if not planning.on:  # it hides those before its pit itself: shown until the next frame, they flashed
				_show_prop(prop, clip > prop.position.y)
			for part in prop.get_children():
				part.set_instance_shader_parameter("cut_y", minf(clip, 1e9))
			continue
		if not planning.on:
			_show_prop(prop, prop.position.y < top)
		var overlay := _fade_overlay(world.fade_at(prop.position))
		for part in prop.get_children():
			if part is GeometryInstance3D:
				part.material_overlay = overlay
	planning.forget_props()
	_fit_markers()


## Fits the orders' markers to the level cut.
func _fit_markers() -> void:
	_fitted_cut = [_level_cut(), sim.view_level()]
	_to_fit = []
	_fit_again = false
	for marker in $Markers.get_children():
		_fit_marker(marker)


## Fits FIT_AT_ONCE of the markers a frame, once the terrain changed on the shown level (`_fit_again`).
func _fit_some() -> void:
	if _to_fit.is_empty() and _fit_again:
		_fit_again = false
		_to_fit = _markers.values()
	for i in mini(FIT_AT_ONCE, _to_fit.size()):
		var marker = _to_fit.pop_back()
		if is_instance_valid(marker):
			_fit_marker(marker)


func _fit_marker(marker: MeshInstance3D) -> void:
	if marker.has_meta("wind"):
		_fit_wind(marker)
		return
	if marker.has_meta("carve"):
		marker.mesh = _wedge_for(marker.get_meta("block"), marker.get_meta("carve"), _order_wedge_material)
		_fit_wedge_box(marker)
	else:
		_fit_box(marker)
	if marker.has_node("Ghost"):
		_fit_ghost(marker.get_node("Ghost"), marker.get_meta("block"))


## An order's box: on its wall, for one to smooth that shows whole, else on its block, under the level cut.
func _fit_box(marker: MeshInstance3D) -> void:
	var block: Vector3i = marker.get_meta("block")
	if marker.get_meta("wall", false) and (marker.get_meta("smooth") or world.rests(block)) and _lay_on_wall(marker, block):
		if block.y == sim.view_level() and not marker.get_meta("smooth"):
			_wrap_block(marker, block)
		return
	# In rock over the shown level it would lie on that level's own block, as if ordered there.
	if _level_cut() and block.y > sim.view_level() and world.rests(block):
		marker.visible = false
		return
	marker.scale = Vector3.ONE
	marker.position = Vector3(block) + Vector3.ONE * 0.5
	_fit_under_cut(marker, block)


## Draws `marker`, laid on the side of the wall `block` of the shown level, back over all of the block: its cut top was a hole in the orange round it.
func _wrap_block(marker: MeshInstance3D, block: Vector3i) -> void:
	var laid := AABB(marker.position - marker.scale / 2.0, marker.scale)
	var low := Vector3(block)
	var high := low + Vector3.ONE
	low.y = world.drawn_height(low.y)
	high.y = minf(world.drawn_height(high.y), world.cut_height()) + CUT_MARGIN
	var all := laid.merge(AABB(low, high - low))
	marker.position = all.get_center()
	marker.scale = all.size / _marker_mesh.size


## The cells a ramp order clears, as drawn, for its wedge's shader (order_wedge.gdshader).
func _fit_wedge_box(marker: MeshInstance3D) -> void:
	var top := Vector3(marker.get_meta("block")) + Vector3(1, marker.get_meta("cleared"), 1)
	top.y = world.drawn_height(top.y)
	marker.set_instance_shader_parameter("box_max", top)


## The overlay darkening props by `factor` (linear; TerrierView.fade_at), one material each, kept;
## null for white.
func _fade_overlay(factor: Color) -> StandardMaterial3D:
	if not _fades.has(factor):
		_fades[factor] = DwarfView.fade_overlay()
		DwarfView.set_fade(_fades[factor], factor * daylight.open)
	return _fades[factor]


## The mesh of FELL_BAND and FELL_EDGE, its middle at the origin as a box's.
func _fell_mark(material: Material) -> ArrayMesh:
	var mark := SurfaceTool.new()
	mark.begin(Mesh.PRIMITIVE_TRIANGLES)
	var middle: float = FELL_BAND[1] / 2.0
	var band := CylinderMesh.new()
	band.height = FELL_BAND[1] - FELL_BAND[0]
	band.top_radius = FELL_BAND[2]
	band.bottom_radius = FELL_BAND[2]
	band.radial_segments = 10
	band.rings = 0
	band.cap_top = false
	band.cap_bottom = false
	mark.append_from(band, 0, Transform3D(Basis.IDENTITY, Vector3.UP * (FELL_BAND[1] - band.height / 2.0 - middle)))
	for turn in 4:
		var side := BoxMesh.new()
		side.size = Vector3(1.0 - FELL_EDGE, 0.02, FELL_EDGE)
		var at := Vector3(-FELL_EDGE / 2.0, 0.01 - middle, 0.5 - FELL_EDGE / 2.0)
		mark.append_from(side, 0, Transform3D(Basis.IDENTITY, at).rotated(Vector3.UP, turn * PI / 2.0))
	var mesh := mark.commit()
	mesh.surface_set_material(0, material)
	return mesh


## Squashes a box or wedge of the size of a block, over `block` (a fell order's: standing on
## its floor), so it ends just above the level cut; hides it when its block is cut away. An order to
## dig a block of the shown level is a slab on its cut top: a box hid what is dug behind it.
func _fit_under_cut(node: MeshInstance3D, block: Vector3i) -> void:
	var size: float = node.mesh.get_aabb().size.y
	var bottom := block.y + (0.0 if node.mesh == _fell_marker else 0.5 - size / 2.0)
	var top := bottom + size
	if _level_cut() and (node.mesh != _fell_marker or block.y != sim.view_level()):  # trees stand whole
		top = minf(top, world.cut_height() + CUT_MARGIN)
		if node.mesh == _marker_mesh and block.y == sim.view_level():
			bottom = top - CUT_MARGIN
	node.visible = top > bottom
	node.scale.y = maxf(top - bottom, 0.001) / size
	node.position.y = (top + bottom) / 2.0


## Lays `node`, a box of one block, on the side of the wall `block` that shows whole in 3D, before a tall room, over all of it up to `to`: clear of
## the stone's facets. Does nothing and returns false for a wall cut as any (TerrierView.wall_shown).
func _lay_on_wall(node: MeshInstance3D, block: Vector3i, to := block) -> bool:
	var shown: Vector3i = world.wall_shown(block, camera.global_basis.z)
	if shown.y < 1:
		return false
	const THICK := 0.27  # as far as a raw wall stands out (mesher.rs `ROUGH_ROCK`)
	var way := Vector3(shown.x, 0.0, shown.z)
	var low := Vector3(block.min(to))
	var high := Vector3(block.max(to)) + Vector3.ONE
	low.y = world.drawn_height(low.y)
	high.y = world.drawn_height(high.y)
	var size := (high - low) * (Vector3.ONE - way.abs()) + THICK * way.abs()
	node.visible = true
	node.scale = size
	node.position = (low + high) / 2.0 + way * ((high - low) * way.abs()).length() / 2.0 + way * THICK / 2.0
	return true


## A tool key or a click on the tool bar: that tool (the whole world is cut at the level first:
## _tools_on).
func pick_tool(index: int) -> void:
	if index in [tool_index("room"), tool_index("stairs")] and not _plans():
		_before_room = {"tool": sim.tool(), "cut": view_2d or world.level_mode(), "look": looking}
	if not _tools_on():
		set_level_cut(true)
	looking = false
	set_tool(index)


## 0 or a click on the eye of the tool bar: to look only. With a tool in hand (on the full-screen map and in the planning view too) it is put
## down, on the level shown, and PgUp / PgDn, the side view's clicks and its wheel go through the levels (`looking`); again, the whole
## world, as the game opens; there already, the colony as a model, and back. The tool stays picked for the next cut.
func look_only() -> void:
	if _tools_on():
		var level: int = sim.view_level()
		if view_2d:
			set_view_2d(false)
		# The planning view's level is kept, unless it went there by itself and nothing is dug on it: all is dark there.
		if _level_before.x >= 0 and level == _level_before.y \
				and not planning.rooms.any(func(r: Dictionary) -> bool: return r.low.y <= level and level <= r.high.y):
			level = _level_before.x
		_level_before = Vector2i(-1, -1)
		set_level_cut(true, true)
		if sim.view_level() != level:
			sim.set_view_level(level)
			_on_level_changed()
	elif looking:
		set_level_cut(false)
	else:
		_show_model(not modelled())
		_say("The colony under the ground (0: outdoors)" if modelled() else "Whole world (0: what is dug under it)", true)


## True when the 3D view is the model: what is dug or known under the ground, all at once, the land over it as glass.
func modelled() -> bool:
	return not view_2d and world.is_model()


func _show_model(on: bool) -> void:
	if on == world.is_model():
		return
	world.set_model(on)
	$Props.visible = not on


## The index of the tool `id` (tool.rs `Tool::id`) on the bar, for the shots and benches; fails
## loudly on an unknown id.
func tool_index(id: String) -> int:
	for i in _tools.size():
		if _tools[i].id == id:
			return i
	push_error("no tool '%s'" % id)
	return -1


## The physical key of a tool (its `key`: a digit or a letter).
static func tool_key(tool: Dictionary) -> Key:
	return OS.find_keycode_from_string(tool.key)


## Picks the tool by its index on the bar.
func set_tool(index: int) -> void:
	sim.set_tool(index)
	# No message naming the tool: the bar names the selected one. A drag under way is cancelled
	# ("Drag cancelled").
	cancel_drag()
	_fit_planning()
	_update_tool_hud()


## R: the stairs on the hovered block, not placed yet, turn to the next direction the sim accepts there.
func turn_ramp() -> void:
	if not _tool_is("stairs") or not hover.get("hit", false):
		return
	if not sim.turn_ramp():
		_say("No other way for these stairs", false)
		return
	_rehover()
	_say("Stairs up to the %s" % _compass(hover.order_rise), true)


## Gives the current tool's order on the block under a screen position (also used by
## debug_shots.gd).
func order_dig_at(screen_pos: Vector2) -> void:
	_update_hover(screen_pos)
	_order_hovered()


## Gives the current tool's order on the hovered block.
func _order_hovered() -> void:
	if not hover.hit:
		return
	var tool: Dictionary = _tools[sim.tool()]
	var wrong: bool = hover.get("wrong_tool", false)  # Dig on a floor, Dig down on a wall
	var on: int = hover.block.y if _digs_wall(hover) else sim.view_level()
	var error: String = hover.dig_error if wrong \
			else _as_from(on, func(): return sim.order(hover.order_block, hover.get("order_rise", Vector3i.ZERO)))
	if error.is_empty():
		_go_to(on)
		_tell("%s ordered%s" % [tool.name, sim.stone_note() if tool.id == "fill" else ""])
		_orders_changed()
	else:
		_refuse("Can't %s: %s" % [tool.verb, error])
		if tool.drag == "orders" and not wrong:
			_tell_blocked(sim.check_area(hover.block, hover.block).get("blocked", []))


## Whether `picked` (pick_at) is a block of a tall room's wall the Dig tool takes, on any of its levels.
func _digs_wall(picked: Dictionary) -> bool:
	return picked.get("wall", false) and _tool_is("dig")


## What `act` gives with the map's level at `level` for that time, nothing drawn of it.
func _as_from(level: int, act: Callable) -> Variant:
	var shown: int = sim.view_level()
	sim.set_view_level(level)
	var given: Variant = act.call()
	sim.set_view_level(shown)
	return given


## The view goes to `level`, where a block of a wall was just ordered dug: the way on from it is on that level.
func _go_to(level: int) -> void:
	if level != sim.view_level():
		step_level(level - sim.view_level())


## Keeps the blocks an order just given (or refused) left out in sight for BLOCKED_TIME, or until
## the shown level changes or another drag starts.
func _tell_blocked(blocked: Array) -> void:
	_blocked_told = blocked
	_blocked_left = BLOCKED_TIME
	_blocked_at = [_level_cut(), sim.view_level()]


## The stockpile and dig tools: a drag starts, on the block under a screen
## position (also used by debug_shots.gd).
func start_drag(screen_pos: Vector2) -> void:
	_update_hover(screen_pos)
	_drag = hover.duplicate() if hover.hit else {}
	_blocked_left = 0.0
	if hover.hit:
		_drag.at = screen_pos
		if _tools[sim.tool()].drag == "room":  # its floor is the level shown's, on a wall or on a floor
			_drag.top = _drag.block.y + 1.0  # but the pointer goes on along what it is on
			_drag.block.y = sim.view_level()
		elif _tool_is("fill"):  # along the floor, over its holes
			_drag.top = float(sim.view_level())


## Drops the drag under way, with no order: its previews go, the HUD's readout of it gives way to
## `why` ("" says nothing: the caller says what it did, _noting_cancel). The one place a drag is
## cancelled, called by whatever changes the frame its rectangle is laid in: the view, the level (PgUp/PgDn,
## T/G), the level cut (L), the tool (its key, or a click on the bar); and a drag released over the
## HUD (the mini-map too); and Esc. The ladder
## tool placed and the room laid out are dropped the same way (but by a level change, which sets its depth), and by Esc or
## a right click. Whether there was one.
func cancel_drag(why := "Drag cancelled") -> bool:
	if _drag.is_empty() and _ladder.is_empty() and _room.is_empty():
		return false
	_drag = {}
	_ladder = {}
	_room = {}
	_grab = {}
	_look_back()
	_rehover()
	if not why.is_empty():
		_say(why, false)
	return true


## `text` for the HUD, saying a drag was cancelled too (`cancelled`, from cancel_drag("")).
func _noting_cancel(text: String, cancelled: bool) -> String:
	return text + (" (drag cancelled)" if cancelled else "")


## The drag ends over a screen position (where it started when nothing is there). The stockpile
## tool lays out or takes out the rectangle between (TerrierSim.stockpile). A dig tool gives its
## order over it (TerrierSim.order_area), or, ending on the block it started on, the click's
## order there. The cancel tool cancels the orders the map shows over
## it, or in the cell of a click (TerrierSim.order_area: "Cancelled 16 orders").
## Released over the HUD (the tool bar, the help, the mini-map), it is dropped.
func end_drag(screen_pos: Vector2) -> void:
	if get_viewport().gui_get_hovered_control():
		cancel_drag("Nothing ordered: released over a panel")
		return
	_update_hover(screen_pos)
	var from: Vector3i = _drag.block
	var to := _drag_end()
	var at: Vector2 = _drag.at
	var on: int = mini(from.y, to.y) if _digs_wall(_drag) else sim.view_level()
	_drag = {}
	var kind: String = _tools[sim.tool()].drag
	if kind == "room":
		if to.x == from.x and to.z == from.z:
			if not _open_planned(screen_pos) and not _open_ordered_at(from) and not _open_dug_room(_dug_room_at(from)):
				_say("Drag over the room's floor, from corner to corner, or click a room ordered or dug", false)
		else:
			_room = {"from": from, "to": to}
			_forget_ways()
		_update_hover(screen_pos)
		return
	if kind == "orders" and to == from:
		if hover.hit:  # that block, wherever the view went since the press
			_order_hovered()
		else:
			order_dig_at(at)
		return
	if kind == "cancel":
		_cancel_sure(_as_from(on, func(): return sim.cancel_stops(from, to)), _give_area.bind(kind, from, to, on))
	else:
		_give_area(kind, from, to, on)
	_update_hover(screen_pos)


## Orders, cancels or lays out from `from` to `to`, with the map's level at `on`.
func _give_area(kind: String, from: Vector3i, to: Vector3i, on: int) -> void:
	var done: Dictionary
	match kind:
		"orders", "cancel": done = _as_from(on, func(): return sim.order_area(from, to))
		_: done = sim.stockpile(from, to)
	_tell_blocked(done.get("blocked", []))
	if not done.ok:
		_refuse(done.text)
	else:
		_go_to(on)
		_tell(done.text)
		_orders_changed()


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
			_refuse("Can't %s: %s" % [tool.verb, hover.dig_error])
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
		_refuse(done.text)
	_update_hover(screen_pos)


## The stairs tool's click (also used by the shots): its stairs are placed there, one level down from a floor or up in a wall as the hover shows them.
## They are laid out then as a room is (`_room`, with `levels` and `turn`): the level keys say how far they go, R turns them, a click on another
## cell moves them there, as far as they went; Enter or their button orders them, no click does.
func stairs_click(screen_pos: Vector2) -> void:
	if planning.on:
		var room := _planned_room()
		if not room.is_empty() and room.low.y != sim.view_level():
			sim.set_view_level(room.low.y)
			_on_level_changed()
	_update_hover(screen_pos)
	if not hover.hit:
		return
	var at := Vector3i(hover.block.x, sim.view_level(), hover.block.z)
	if not _room.has("levels") and _open_ordered_at(at):  # laid out already, they move: they are not left for others
		return
	var from: Dictionary = sim.stairs_from(hover.block)
	var was := _room
	# In the planning view, ground with nothing dug by: they come down to it from the surface.
	var down: Dictionary = sim.stairs_down_to(at) if planning.on and not was.has("levels") else {}
	if not down.is_empty():
		_level_before = Vector2i(-1, -1)
		from = down
		sim.set_view_level(down.cell.y)
		_on_level_changed()
	_room = {"from": from.cell, "to": from.cell, "levels": from.levels, "turn": from.turn, "first": signi(from.levels)}
	if was.has("levels"):
		if was.has("id"):
			_room.id = was.id
		if was.get("first", from.levels) == from.levels:  # not from a floor to a wall
			_room.levels = was.levels
			_room.turn = was.turn
	if was.get("surface", false):
		_stairs_to_surface()
	_update_hover(screen_pos)


## The stairs laid out go `levels` up, or down when under 0; `way`: what 0 becomes, there being none.
func _set_stairs(levels: int, way: int) -> void:
	_room.erase("surface")
	_room.levels = levels if levels != 0 else signi(way)
	_room.levels = _check_room().levels  # no further than the world
	_rehover()


## Home, or their card's button: the stairs laid out go up to the open air, from their cell or the nearest one of its level they can go up from. They
## still do when a click moves them, until they are told how far to go.
func _stairs_to_surface() -> void:
	var way: Dictionary = sim.stairs_to_surface(_room.from, _room.get("id", -1))
	if way.is_empty():
		_say("No stairs can reach the surface from near here", false)
		return
	_room.merge({"from": way.cell, "to": way.cell, "levels": way.levels, "turn": way.turn, "first": 1, "surface": true}, true)
	_rehover()


## R: the stairs laid out go to the next place there is for them round their cell.
func _swing_stairs() -> void:
	var was: Dictionary = _check_room()
	_room.turn = was.turn + 1
	var now := _check_room()
	_room.turn = now.turn
	if now.low == was.low and now.way == was.way:
		_say("No other way for these stairs", false)
	_rehover()


## Esc, or the button, with nothing laid out: the drag under way is dropped, else the room or the stairs tool is put down, for the tool and the view there were
## before it.
func _leave_room() -> void:
	if cancel_drag():
		return
	var before := _before_room
	var tool: String = _tools[sim.tool()].name
	_before_room = {}
	set_tool(before.get("tool", tool_index("dig")))
	if not view_2d and (not before.get("cut", true) or before.get("look", false)):
		set_level_cut(before.cut, before.look)
	_say("%s tool put down" % tool, true)


func _choose_access(kind: String) -> void:
	_room_access = kind
	_no_entry = false
	_room_at = ANYWHERE
	_room_up = 0
	_rehover()


func _drop_laid() -> void:
	var there := _check_room()
	if there.get("as_is", false):  # as it was ordered, or dug: nothing is given up
		cancel_drag("")
		return
	cancel_drag("Stairs dropped" if _room.has("levels") else "Room dropped")


## Where a point of the world is on the screen, in the view shown; nowhere when it is behind the camera, unless `behind`.
func _on_screen(at: Vector3, behind := false) -> Vector2:
	if view_2d:
		return get_viewport().canvas_transform * (Vector2(at.x, at.z) * slice.cell_size())
	return Vector2.INF if not behind and camera.is_position_behind(at) else camera.unproject_position(at)


## The card and the ghost dwarf of the room laid out in the planning view, clear of `told`, what is written there already.
func _place_room_card(told: Array[Rect2]) -> void:
	var room := _check_room() if _has_grips() else {}
	room_ghost.follow(room, -camera.global_basis.z)
	var frame := Rect2()
	if not room.is_empty():
		var ways: Array = room.way + room.entry
		for more: Dictionary in room.more:
			ways += more.way
		frame = _box_on_screen(Vector3(room.low), Vector3(room.high + Vector3i.ONE))
		for block: Vector3i in ways:
			frame = frame.merge(_box_on_screen(Vector3(block), Vector3(block + Vector3i.ONE)))
	var view := get_viewport().get_visible_rect().size
	var taken: Array = told.duplicate()
	for panel: Control in [section, minimap, journal, level_panel, pause_mark, help, altitude]:
		if panel.is_visible_in_tree():
			taken.append(panel.get_global_rect())
	var over: float = tools.get_global_rect().position.y - 8.0
	var dug: Array = [] if room.is_empty() else planning.rooms.map(func(one): return _box_on_screen(Vector3(one.low), Vector3(one.high + Vector3i.ONE)))
	room_card.follow(room, "none" if room.get("no_entry", false) and room.access.is_empty() else _room_access, frame, Rect2(8.0, 8.0, view.x - 16.0, over - 8.0), taken, dug, not _grab.is_empty(), camera.global_transform)


## What a box of the world takes on the screen.
func _box_on_screen(low: Vector3, high: Vector3) -> Rect2:
	var all := Rect2()
	for corner in 8:
		var at := _on_screen(low + (high - low) * Vector3(corner & 1, corner >> 1 & 1, corner >> 2))
		if at.is_finite():
			all = all.expand(at) if all.has_area() else Rect2(at, Vector2.ONE)
	return all


## The tag at the end of the stairs laid out, clear of the HUD; in the planning view their card says it (room_card.gd).
func _place_stairs_tag() -> void:
	var stairs := _check_room()
	if not stairs.has("stairs") or _has_grips():
		stairs_tag.follow({}, Vector2.INF, Rect2())
		return
	var up: bool = stairs.levels > 0
	var low := Vector3(stairs.low)
	var high := Vector3(stairs.high) + Vector3.ONE
	var end := _on_screen(Vector3((low.x + high.x) / 2.0, high.y if up else low.y, (low.z + high.z) / 2.0), true)
	var half := 0.0
	for corner in 4:  # clear of all of it
		var at := _on_screen(Vector3(low.x if corner % 2 == 0 else high.x, high.y if up else low.y, low.z if corner < 2 else high.z), true)
		end.y = minf(end.y, at.y) if up else maxf(end.y, at.y)
		half = maxf(half, absf(at.x - end.x))
	var view := get_viewport().get_visible_rect().size
	var right := section.position.x if section.visible else view.x
	var under := level_panel.get_rect().end.y
	stairs_tag.follow(stairs, end, Rect2(6.0, under + 6.0, right - 12.0, tools.get_rect().position.y - under - 40.0), half)


## The rooms in 3D, each in the colour of its tag, but the one laid out: on the level shown a line round it on the ground cut there, behind what
## stands before it (a whole box ran across the dwarves and what they dig); off it, their place on the ground only.
func _outline_rooms() -> void:
	var key := []
	if not view_2d:
		for room: Dictionary in room_tags.rooms:
			# On another level it is shown while its tag is pointed at only: all the time, it lay over what is there.
			if room.id != room_tags.editing and (room.away == 0 or room.id == room_tags.pointed):
				key.append([room.low, room.high, room.tone, room.away != 0, room_tags.mark_height(room), world.cut_height() if _level_cut() else INF])
	if key == _outlines_key:
		return
	_outlines_key = key
	for child in _room_outlines.get_children():
		child.queue_free()
	for one: Array in key:
		var low := Vector3(one[0])
		var high := Vector3(one[1]) + Vector3.ONE
		if one[3]:  # whole, through the ground, it seemed to stand on the meadow
			low.y = one[4]
			high.y = low.y + 0.04
		elif is_finite(one[5]):
			low = Vector3(low.x - 0.03, one[5] + 0.01, low.z - 0.03)
			high = Vector3(high.x + 0.03, one[5] + 0.05, high.z + 0.03)
		_room_box(low, high, (_far_materials if one[3] else _cut_materials if is_finite(one[5]) else _outline_materials)[one[2]], _room_outlines)


## Lays the room ordered `room` (TerrierSim.rooms_ordered) out as it is, to be changed, called off, or given a way in; the room tool is
## taken, and its floor's level shown.
func open_ordered_room(room: Dictionary) -> void:
	if not _tools_on():
		set_level_cut(true)
	cancel_drag("")
	var stairs: Dictionary = room.stairs
	var tool := "room" if stairs.is_empty() else "stairs"
	if not _tool_is(tool):
		set_tool(tool_index(tool))
	var level: int = room.low.y if stairs.is_empty() else stairs.cell.y
	if sim.view_level() != level:
		sim.set_view_level(level)
		_on_level_changed()
	if not stairs.is_empty():
		_room = {"from": stairs.cell, "to": stairs.cell, "levels": stairs.levels, "turn": 0, "id": room.id}
		_rehover()
		return
	_room = {"from": room.low, "to": Vector3i(room.high.x, room.low.y, room.high.z), "id": room.id}
	_room_at = room.at
	_room_access = room.access
	_room_up = room.up
	_room_entry = room.entry
	_no_entry = false
	_room_more = room.more
	_set_room_height(room.high.y - room.low.y + 1)


## The room ordered at `block`, or under the pointer; false when there is none.
func _open_ordered_at(block: Vector3i) -> bool:
	var id: int = sim.ordered_room_at(block)
	if id < 0 and hover.get("hit", false):
		id = sim.ordered_room_at(hover.block)
	if id < 0 or id == _room.get("id", -1):
		return false
	for room: Dictionary in sim.rooms_ordered():
		if room.id == id:
			open_ordered_room(room)
			return true
	return false


## Does `then`, which cancels orders; when rooms begun would be left unfinished by it (`rooms`: `{stairs, done, left}` each), only once the player says so.
func _cancel_sure(rooms: Array, then: Callable) -> void:
	if rooms.is_empty():
		then.call()
		return
	var stairs: bool = rooms.all(func(r): return r.stairs)
	var what := "staircase" if stairs else "room"
	var text := ""
	if rooms.size() == 1:
		var done: int = rooms[0].done
		text = "The dwarves have already begun this %s%s.\n" % [what, ": %d of %d blocks are done" % [done, done + rooms[0].left] if done > 0 else ""]
	else:
		what += "s"
		text = "The dwarves have already begun these %d %s.\n" % [rooms.size(), what]
	_ask_cancel.title = "Cancel the %s?" % what
	_ask_cancel.dialog_text = text + "If you cancel, what is dug stays and the rest will not be dug."
	_ask_cancel.ok_button_text = "Cancel the %s" % what
	_cancel_then = then
	_ask_cancel.popup_centered()
	_ask_cancel.get_cancel_button().grab_focus()  # Enter keeps it


## The section's button: the room laid out, ordered already, is cancelled.
func _call_off_room() -> void:
	var id: int = _check_room().ordered
	var begun := sim.rooms_ordered().filter(func(r): return r.id == id and r.begun)
	_cancel_sure(begun.map(func(r): return {"stairs": not r.stairs.is_empty(), "done": r.done, "left": r.left}), _call_off.bind(id))


func _call_off(id: int) -> void:
	var text: String = sim.cancel_room(id)
	_room = {}
	_look_back()
	_tell(text)
	_orders_changed()
	_rehover()


## The section's button, on a room too high for the ground it is in: it goes down, its floor's level with it, or is made lower.
func _fit_room() -> void:
	var fit := _check_room()
	if fit.is_empty() or fit.tall == 0:
		return
	if fit.has("stairs"):
		_set_stairs(fit.tall * signi(fit.levels), fit.levels)
		return
	var sunk: bool = _level_before.x >= 0 and sim.view_level() == _level_before.y
	_put_room(fit.low + Vector3i.DOWN * fit.down)
	if sunk:  # still not a level the player chose
		_level_before.y = sim.view_level()
	_set_room_height(fit.tall)


## The room laid out moved as it is, with the place chosen for its access, its lowest corner block at `low` or as near as the world goes; the
## level shown is its floor's.
func _put_room(low: Vector3i) -> void:
	var there := _check_room()
	if there.is_empty() or _room.get("dug", false):
		return
	if there.has("stairs"):  # `low`: their first cell
		var to := low.clamp(Vector3i.UP, sim.world_size() - Vector3i.ONE)
		var up: int = to.y - _room.from.y
		if to == _room.from:
			return
		_room.from = to
		_room.to = to
		if _seen >= 0:
			_seen_from.level += up
		elif up != 0:
			sim.set_view_level(sim.view_level() + up)
			_on_level_changed()
		_rehover()
		return
	var size: Vector3i = there.high - there.low
	low = low.clamp(Vector3i.UP, sim.world_size() - Vector3i.ONE - size)
	var by: Vector3i = low - Vector3i(there.low)
	if by == Vector3i.ZERO:
		return
	_room.from += by
	_room.to += by
	if _room_at != ANYWHERE:
		_room_at += by
	if _room_entry != ANYWHERE:
		_room_entry += by
	var ways: Array[Vector4i] = []
	for way in _room_more:
		ways.append(way + Vector4i(by.x, by.z, 0, 0))
	_room_more = ways
	if _seen >= 0:
		_seen_from.level = low.y
		_seen_from.at += Vector2(by.x, by.z)
	elif sim.view_level() != low.y:
		sim.set_view_level(low.y)
		_on_level_changed()
	_rehover()


## O, or the section's button: the view goes to where the room's next way out comes out, whatever is there, then back to the room.
func _see_out() -> void:
	var room := _check_room()
	if room.is_empty() or _room.is_empty() or not _grab.is_empty():
		return
	if _seen + 1 >= room.outlets.size():
		if _seen < 0:
			_refuse("Nothing is dug to get out of it: no way out to see")
			return
		_look_back()
	else:
		if _seen < 0:
			_seen_from = {"level": sim.view_level(), "at": Vector2(rig.heading().x, rig.heading().z)}
		_seen += 1
		_look_out(room.outlets[_seen].at)
	_rehover()


## The view goes to the cell `at` a way out comes out on, on its level.
func _look_out(at: Vector3i) -> void:
	_seen_at = at
	rig.follow = null
	if sim.view_level() != at.y:
		sim.set_view_level(at.y)
		_on_level_changed()
	rig.glide_over(Vector2(at.x + 0.5, at.z + 0.5))


## The view goes back where it was before it went to a way out.
func _look_back() -> void:
	if _seen < 0:
		return
	_seen = -1
	if sim.view_level() != _seen_from.level:
		sim.set_view_level(_seen_from.level)
		_on_level_changed()
	rig.glide_over(_seen_from.at)


## The view stays with the way out it is at when that is moved, but not under the hand that moves it: only its level then, once let go.
func _keep_seen(room: Dictionary) -> void:
	if _seen < 0 or not _grab.is_empty() or room.is_empty() or room.outlets.is_empty():
		return
	_seen = mini(_seen, room.outlets.size() - 1)
	var at: Vector3i = room.outlets[_seen].at
	if at == _seen_at:
		return
	var there := Vector2(rig.heading().x, rig.heading().z)
	_look_out(at)
	if there.distance_to(Vector2(at.x, at.z)) < 0.3 * camera.size:
		rig.glide_over(there)


## The way out seen in the view, `part` of the room (`outlets`), is wanted at the cell `to`: its foot goes to the wall nearest it, straight
## before it when it goes straight; `_grab.foot`, `_grab.at_foot`: where both were.
func _put_outlet(part: String, to: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty():
		return
	if room.has("stairs"):
		_put_room(_grab.low + to - _grab.foot)
		return
	var foot: Vector3i = _grab.at_foot + to - _grab.foot
	if room.access != "spiral" or part != "access":
		var was := _in_wall(Vector2i(_grab.foot.x, _grab.foot.z), room.low, room.high)
		var aside := was - Vector2i(_grab.at_foot.x, _grab.at_foot.z)
		var cell := _in_wall(Vector2i(to.x, to.z), room.low, room.high)
		if _out_of(cell, room) == _out_of(was, room):
			cell = _in_wall(cell - aside, room.low, room.high)
		foot = Vector3i(cell.x, room.low.y, cell.y)
	if part == "entry" or (part == "access" and room.access.is_empty()):
		_put_entry(foot)
	elif part.begins_with("way:"):
		_put_way(int(part.get_slice(":", 1)), foot)
	else:
		_put_access(foot)


## The way out of the room through the wall the cell `cell` (x, z) is in.
func _out_of(cell: Vector2i, room: Dictionary) -> Vector2i:
	return cell - cell.clamp(Vector2i(room.low.x, room.low.z), Vector2i(room.high.x, room.high.z))


## The grips of the room or the stairs laid out are shown: they are in the planning view, looked at themselves.
func _has_grips() -> bool:
	return planning.on and not view_2d and not _room.is_empty() and _seen < 0


## The grip held follows the pointer (room_grips.gd).
func _pull_grip(mouse: Vector2) -> void:
	var part: String = _grab.part.trim_prefix("grip:")
	if part in ["drop", "turn"] or part.begins_with("del:") or not _grab.moved and mouse.distance_to(_grab.at) <= TAP:
		return
	_grab.moved = true
	var low: Vector3i = _grab.low
	var high: Vector3i = _grab.high
	if part.begins_with("add_"):
		var count := _room_more.size()
		var to := _ground_at(mouse, low.y).floor()
		var cell := _in_wall(Vector2i(to), low, high)
		if _room_more.any(func(w): return w.x == cell.x and w.y == cell.y):  # over another: past it
			return
		_add_way(part == "add_stairs", Vector3i(int(to.x), low.y, int(to.y)))
		if _room_more.size() > count:  # its foot is under the pointer from here on
			var foot: Vector3i = _check_room().more[count].foot
			_grab = {"part": "way:%d" % count, "at": mouse, "y": float(low.y), "start": Vector2(foot.x + 0.5, foot.z + 0.5), "low": low, "foot": foot, "moved": true}
		else:
			_grab = {"part": "", "at": Vector2.INF}
		return
	var by := roundi(grips.pulled_to(part, mouse, _grab.stand) - _grab.start)
	var most := sim.world_size() - Vector3i.ONE
	match part:
		"x0": low.x = clampi(low.x - by, 0, high.x)
		"x1": high.x = clampi(high.x + by, low.x, most.x)
		"z0": low.z = clampi(low.z - by, 0, high.z)
		"z1": high.z = clampi(high.z + by, low.z, most.z)
		"high": high.y = maxi(high.y + by, low.y)
		"deep":
			_put_room(low + Vector3i.UP * by)
			return
		"end":
			if _grab.levels + by != _room.levels:
				_set_stairs(_grab.levels + by, -signi(_grab.levels))
			return
		_:
			_raise_way(int(part.get_slice(":", 1)), _grab.top + by)
			return
	var there := _check_room()
	if low != there.low or high != there.high:
		_pull_room(low, high)


## What of the room laid out is under the pointer in the view: `{part, y}`, "access" (its ladder or its stairs, seen through the
## room too), "grip:" and one of its grips, or "room", and how high in the world it was met; empty: nothing. "out:" and its part: where that comes out, when the view is there.
func _room_part(mouse: Vector2) -> Dictionary:
	var room := _check_room()
	if room.is_empty() or _room.is_empty() or get_viewport().gui_get_hovered_control() != null:
		return {}
	var grip: String = grips.part_at(mouse) if _has_grips() else ""
	if not grip.is_empty():
		return {"part": "grip:" + grip, "y": float(room.low.y)}
	var low := Vector3(room.low)
	var size := Vector3(room.high - room.low) + Vector3.ONE
	var steps: Array = [] if room.well else room.way + room.landings
	var entry: Array = [] if room.has("stairs") else room.entry
	for out: Dictionary in room.outlets if _seen >= 0 else []:
		if out.at.y != sim.view_level():
			continue
		var on_it := false
		if view_2d:
			on_it = _ground_at(mouse, out.at.y).floor() == Vector2(out.at.x, out.at.z)
		else:
			var ray: Array[Vector3] = rig.ray(mouse)
			on_it = AABB(Vector3(out.at) - Vector3(0.2, 0.0, 0.2), Vector3(1.4, 0.5, 1.4)).intersects_ray(ray[0], ray[1]) != null
		if on_it:
			return {"part": "out:%s" % out.part, "y": float(out.at.y)}
	if view_2d:
		var on := _ground_at(mouse, low.y).floor()
		for i: int in room.more.size():
			if room.more[i].way.any(func(b): return Vector2(b.x, b.z) == on):
				return {"part": "way:%d" % i, "y": low.y}
		if entry.any(func(b): return Vector2(b.x, b.z) == on):
			return {"part": "access" if room.goes_on else "entry", "y": low.y}
		if steps.any(func(b): return Vector2(b.x, b.z) == on):
			return {"part": "access", "y": low.y}
		if not room.dug and Rect2(low.x, low.z, size.x, size.z).has_point(on + Vector2(0.5, 0.5)):
			return {"part": "room", "y": low.y}
		return {}
	var sight: Array[Vector3] = rig.ray(mouse)
	var from := sight[0]
	var along := sight[1]
	var met: Variant = null
	var part := ""
	for i in range(-2, room.more.size()):
		for b: Vector3i in entry if i == -2 else steps if i < 0 else room.more[i].way:
			var at: Variant = AABB(Vector3(b), Vector3.ONE).intersects_ray(from, along)
			if at != null and (met == null or from.distance_squared_to(at) < from.distance_squared_to(met)):
				met = at
				part = "entry" if i == -2 else "access" if i < 0 else "way:%d" % i
	if part == "entry" and room.goes_on:  # one staircase: it is moved whole
		part = "access"
	if met != null:
		return {"part": part, "y": met.y}
	met = null if room.dug else AABB(low, size).intersects_ray(from, along)
	return {} if met == null else {"part": "room", "y": met.y}


## The point of the ground, x and z, under a screen position, at the height `y`.
func _ground_at(mouse: Vector2, y: float) -> Vector2:
	if view_2d:
		return slice.get_global_transform_with_canvas().affine_inverse() * mouse / slice.cell_size()
	var sight: Array[Vector3] = rig.ray(mouse)
	var from := sight[0]
	var along := sight[1]
	var at := from + along * ((y - from.y) / along.y)
	return Vector2(at.x, at.z)


## The mouse pressed while a room is laid out: it takes the room, or its access, under it. No order is given by it.
func _room_press(mouse: Vector2) -> void:
	var there := _check_room()
	_grab = _room_part(mouse)
	if _grab.is_empty():
		_grab = {"part": "", "at": mouse}
		return
	_grab.at = mouse
	_grab.start = _ground_at(mouse, _grab.y)
	_grab.low = there.get("start", there.low)
	if _grab.part.begins_with("grip:"):
		var grip: String = _grab.part.trim_prefix("grip:")
		_grab.high = there.high
		_grab.moved = false
		_grab.levels = there.get("levels", 0)
		if grip.begins_with("top:"):
			_grab.top = grips.top_of(int(grip.get_slice(":", 1))).y
		_grab.stand = grips.anchor(grip)
		_grab.start = grips.pulled_to(grip, mouse, _grab.stand)
		return
	if _grab.part.begins_with("out:"):
		var part: String = _grab.part.trim_prefix("out:")
		_grab.foot = there.outlets.filter(func(out): return out.part == part)[0].at
		_grab.at_foot = there.more[int(part.get_slice(":", 1))].foot if part.begins_with("way:") else there.entry[0] if part == "entry" or there.access == "" else there.foot
		_grab.moved = false
		return
	_grab.foot = there.more[int(_grab.part.get_slice(":", 1))].foot if _grab.part.begins_with("way:") else there.entry[0] if _grab.part == "entry" else there.foot
	_grab.moved = false


## What the mouse holds follows it, from cell to cell.
func _pull_grab(mouse: Vector2) -> void:
	var part: String = _grab.get("part", "")
	if _room.is_empty():
		_grab = {}
	var shape := Input.CURSOR_ARROW
	if not _room.is_empty():
		var over: String = part if not part.is_empty() else _room_part(mouse).get("part", "")
		shape = {"room": Input.CURSOR_MOVE, "access": Input.CURSOR_DRAG, "entry": Input.CURSOR_DRAG, "way": Input.CURSOR_DRAG, "out": Input.CURSOR_DRAG}.get(over.get_slice(":", 0), Input.CURSOR_ARROW)
		if over.begins_with("grip:"):
			shape = grips.cursor_of(over.trim_prefix("grip:"))
		_over_grip = over.trim_prefix("grip:") if over.begins_with("grip:") else ""
	if Input.get_current_cursor_shape() != shape and get_viewport().gui_get_hovered_control() == null:
		Input.set_default_cursor_shape(shape)
	if _grab.is_empty() or part.is_empty():
		return
	if part.begins_with("grip:"):
		_pull_grip(mouse)
		return
	var by := Vector2i((_ground_at(mouse, _grab.y) - _grab.start).round())
	if by == Vector2i.ZERO and not _grab.moved:
		return
	_grab.moved = true
	var step := Vector3i(by.x, 0, by.y)
	if part == "room":
		_put_room(_grab.low + step)
	elif part.begins_with("out:"):
		_put_outlet(part.trim_prefix("out:"), _grab.foot + step)
	elif part == "entry":
		_put_entry(_grab.foot + step)
	elif part.begins_with("way:"):
		_put_way(int(part.get_slice(":", 1)), _grab.foot + step)
	else:
		_put_access(_grab.foot + step)


func _room_release(mouse: Vector2) -> void:
	_pull_grab(mouse)
	var tapped: bool = not _grab.get("moved", false) and mouse.distance_to(_grab.get("at", mouse)) <= TAP
	var part: String = _grab.get("part", "")
	_grab = {}
	if part.begins_with("grip:"):
		if tapped and part.begins_with("grip:del:"):
			_drop_way(int(part.get_slice(":", 2)))
		elif tapped and part == "grip:drop":
			_drop_entry()
		elif tapped and part == "grip:turn":
			_swing_stairs()
		elif tapped and part.begins_with("grip:add_"):
			_add_way(part == "grip:add_stairs", Vector3i.DOWN)
		_update_hover(mouse)
		return
	if tapped and _seen < 0:
		_room_tap()
	else:
		_update_hover(mouse)


## Asks for the room's access nearest `cell`: in the wall there, or, for a spiral, its four cells from it on.
func _put_access(cell: Vector3i) -> void:
	var room := _check_room()
	var low: Vector3i = room.low
	var high: Vector3i = room.high
	var at := Vector2i(cell.x, cell.z)
	var least := Vector2i(low.x, low.z)
	var most := Vector2i(high.x, high.z)
	if room.access == "spiral":
		at = at.clamp(least, (most - Vector2i.ONE).max(least))
	else:
		at = _in_wall(at, low, high)
	_room_at = Vector3i(at.x, low.y, at.y)
	if _one_staircase(room):
		_room_entry = _room_at
	_rehover()


## Asks for the room's way in to start in the wall nearest `cell`; it goes where the nearest there is does.
func _put_entry(cell: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty():
		return
	var at := _in_wall(Vector2i(cell.x, cell.z), room.low, room.high)
	_room_entry = Vector3i(at.x, room.low.y, at.y)
	if _one_staircase(room):
		_room_at = _room_entry
	_rehover()


## Whether the stairs of the room and its way in are one: whichever part of them is held, all goes. A place left to the other half pulled it back.
func _one_staircase(room: Dictionary) -> bool:
	return _room_access == "stairs" and (room.goes_on or room.access.is_empty())


## The cell of a wall of the room from `low` to `high` nearest the cell `at` (x, z).
func _in_wall(at: Vector2i, low: Vector3i, high: Vector3i) -> Vector2i:
	var least := Vector2i(low.x, low.z)
	var most := Vector2i(high.x, high.z)
	var out := (at - at.clamp(least, most)).abs()
	if out == Vector2i.ZERO:  # inside: out through the nearest wall
		var ways := [[at.x - least.x, Vector2i(least.x - 1, at.y)], [most.x - at.x, Vector2i(most.x + 1, at.y)],
			[at.y - least.y, Vector2i(at.x, least.y - 1)], [most.y - at.y, Vector2i(at.x, most.y + 1)]]
		ways.sort_custom(func(a, b): return a[0] < b[0])
		return ways[0][1]
	if out.x >= out.y:
		return Vector2i(clampi(at.x, least.x - 1, most.x + 1), clampi(at.y, least.y, most.y))
	return Vector2i(clampi(at.x, least.x, most.x), clampi(at.y, least.y - 1, most.y + 1))


## The room's other ways out are now `ways`.
func _set_ways(ways: Array[Vector4i]) -> void:
	_room_more = ways
	_rehover()


## One more way out in the wall at `at`, or, under the world, at the first place of its walls where it can be, along the one at the back of the section
## first. It goes up to the open air when that is near, else as high as the room.
func _add_way(stairs: bool, at: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty() or room.well:
		return
	if not room.ok and not room.no_entry:  # no place in its walls would do
		_refuse(room.verdict)
		return
	if _room_more.size() >= MOST_WAYS:
		_refuse("%d ways out besides its own: no more" % MOST_WAYS)
		return
	var tall: int = room.high.y - room.low.y + 1
	# The ground may be higher over that wall: it stops where it comes out.
	var levels: int = tall + room.over + 6 if room.over <= 8 else tall
	if room.no_entry:  # it is to lead out
		levels = 40
	var cells: Array[Vector2i] = []
	if at.y >= 0:
		cells.append(_in_wall(Vector2i(at.x, at.z), room.low, room.high))
	else:
		for x in range(room.low.x, room.high.x + 1):
			cells.append_array([Vector2i(x, room.low.z - 1), Vector2i(x, room.high.z + 1)])
		for z in range(room.low.z, room.high.z + 1):
			cells.append_array([Vector2i(room.high.x + 1, z), Vector2i(room.low.x - 1, z)])
		var back: Vector3i = section.ahead()
		var middle := Vector2(room.low.x + room.high.x, room.low.z + room.high.z) / 2.0
		var others: Array = room.more.map(func(way): return way.foot)
		if not room.way.is_empty():
			others.append(room.foot)
		others.append_array(room.entry.slice(0, 1))
		# Clear of the others in the section, where one in front of another cannot be told from it, nor taken by its top.
		var off := func(cell: Vector2i) -> float:
			var hidden := func(o: Vector3i) -> bool: return absi((o.x - cell.x) * back.z - (o.z - cell.y) * back.x) < 2
			return _off_back(cell, middle, back) + (1000.0 if others.any(hidden) else 0.0)
		cells.sort_custom(func(a, b): return off.call(a) < off.call(b))
	var was := _room_more
	var ground := _room_floor()
	for cell in cells:
		if was.any(func(w): return w.x == cell.x and w.y == cell.y):
			continue
		var ways := was.duplicate()
		ways.append(Vector4i(cell.x, cell.y, int(stairs), levels))
		var there: Dictionary = {} if at.y >= 0 else sim.check_room(ground[0], ground[1], _room_tall(), _room_access, _room_at, _room.get("id", -1), _room_up, ways, _room_entry)
		if there.is_empty() or there.ok and (there.entry.is_empty() or not room.no_entry):
			_set_ways(ways)
			return
	_refuse("No place in its walls for %s" % ("more stairs" if stairs else "one more ladder"))


func _off_back(cell: Vector2i, middle: Vector2, back: Vector3i) -> float:
	var off := Vector2(cell) - middle
	return off.length() - 100.0 * signf(off.dot(Vector2(back.x, back.z)))


func _put_way(index: int, at: Vector3i) -> void:
	var room := _check_room()
	if room.is_empty() or index >= _room_more.size():
		return
	var cell := _in_wall(Vector2i(at.x, at.z), room.low, room.high)
	if _room_more.any(func(w): return w.x == cell.x and w.y == cell.y):
		return
	var ways := _room_more.duplicate()
	ways[index].x = cell.x
	ways[index].y = cell.y
	_set_ways(ways)


func _drop_way(index: int) -> void:
	var ways := _room_more.duplicate()
	if index < ways.size():
		ways.remove_at(index)
	_set_ways(ways)


## The room's way in is taken off, stairs of its own that go on in it with it.
func _drop_entry() -> void:
	_no_entry = true
	_room_entry = ANYWHERE
	if _room_access == "stairs":
		_room_access = ""
		_room_at = ANYWHERE
	_rehover()


## `room` (TerrierSim.check_room) without the way in it would be given: refused for that.
func _without_entry(room: Dictionary) -> void:
	var size: Vector3i = room.high - room.low + Vector3i.ONE
	room.no_entry = true
	room.ok = false
	room.mends = false
	room.goes_on = false
	room.entry = []
	room.entry_kind = ""
	room.outlets = room.outlets.filter(func(out): return out.part != "entry")
	room.verdict = "No way in: add a ladder or stairs"
	room.tone = "bad"
	room.text = "Room: %d × %d, %d high, no way in: add a ladder or stairs" % [size.x, size.z, size.y]


## The way out `index` goes up to the level `top`, or as near as it can; -1: the room's own.
func _raise_way(index: int, top: int) -> void:
	var room := _check_room()
	if room.is_empty():
		return
	if index < 0:
		_room_up = clampi(top - room.high.y, 2 if room.access == "spiral" else 0, 16)
		_set_ways(_room_more)
	elif index < _room_more.size():
		var ways := _room_more.duplicate()
		ways[index].w = clampi(top - room.low.y + 1, 1, 40)
		_set_ways(ways)


## A way out as TerrierSim.check_room gives it, where and as high as it is asked, when it cannot be there.
func _asked_way(way: Vector4i, low: Vector3i, high: Vector3i) -> Dictionary:
	var foot := Vector3i(way.x, low.y, way.y)
	var wall := Vector3i(signi(int(way.x > high.x) - int(way.x < low.x)), 0, signi(int(way.y > high.z) - int(way.y < low.z)))
	var blocks: Array[Vector3i] = []
	var rises: Array[Vector3i] = []
	for k in way.w:
		blocks.append(foot + Vector3i.UP * k + (wall * k if way.z == 1 else Vector3i.ZERO))
		if way.z == 1:
			rises.append(wall)
	return {"foot": foot, "wall": wall, "way": blocks, "rises": rises}


## The room already dug under the pointer (TerrierSim.room_at; empty: none), `block` being the hovered one on the level shown, asked
## again when it or the ground changes.
func _dug_room_at(block: Vector3i) -> Dictionary:
	if not hover.hit:
		return {}
	var key := [block, hover.block, sim.terrain_version()]
	if _dug_room.get("key", []) != key:
		var room: Dictionary = sim.room_at(block)
		if room.is_empty() and hover.block.y + 1 != block.y:  # its floor seen from higher up
			room = sim.room_at(hover.block + Vector3i.UP)
		_dug_room = {"key": key, "room": room}
	return _dug_room.room


## Lays the dug room `dug` out as it is, to be changed in its section; false when there is none.
func _open_dug_room(dug: Dictionary) -> bool:
	if dug.is_empty():
		return false
	_room = {"from": dug.low, "to": Vector3i(dug.high.x, dug.low.y, dug.high.z), "dug": true}
	_forget_ways()
	_room_access = dug.access
	_set_room_height(dug.high.y - dug.low.y + 1)
	return true


## The room laid out has no place chosen for its access nor its way in, and no other way out.
func _forget_ways() -> void:
	_room_at = ANYWHERE
	_room_up = 0
	_room_entry = ANYWHERE
	_no_entry = false
	_room_more = []


## A click in the view while a room is laid out orders nothing: stairs go to the cell clicked; while that is one ordered or dug, not changed yet, a click on another such
## takes that one.
func _room_tap() -> void:
	var there := _check_room()
	if there.has("stairs") and not there.as_is:
		var mouse: Vector2 = get_viewport().get_mouse_position()
		_update_hover(mouse)
		var on: Vector3i = hover.block if hover.get("hit", false) else there.low
		if on.x < there.low.x or on.x > there.high.x or on.z < there.low.z or on.z > there.high.z:
			stairs_click(mouse)
		return
	if there.is_empty() or not there.as_is or not hover.hit or _open_planned(get_viewport().get_mouse_position()):
		return
	var at := Vector3i(hover.block.x, sim.view_level(), hover.block.z)
	if _open_ordered_at(at):
		return
	var other := _dug_room_at(at)
	if not there.has("stairs") and not other.is_empty() and other.low != there.low:
		_open_dug_room(other)
	elif there.has("stairs") and (at.x < there.low.x or at.x > there.high.x or at.z < there.low.z or at.z > there.high.z):
		# Beside stairs ordered already, which stay as they are: others are laid out there.
		cancel_drag("")
		stairs_click(get_viewport().get_mouse_position())


## Enter, or the section's button: orders the room laid out (TerrierSim.order_room), or says why not; it stays laid out then,
## to be made lower, say.
func room_click() -> void:
	var there := _check_room()
	if there.is_empty() or there.as_is:
		return
	if there.get("no_entry", false):  # the sim would give it one
		_refuse(there.text)
		return
	var done: Dictionary = sim.order_stairs(_room.from, _room.levels, _room.turn, _room.get("id", -1)) if there.has("stairs") else sim.order_room(_room.from, _room.to, _room_tall(), _room_access, _room_at,
		_room.get("id", -1), _room_up, _room_more, _room_entry)
	if done.ok:
		_room = {}
		_level_before = Vector2i(-1, -1)
		_look_back()
		_tell(done.text)
		_orders_changed()
	else:
		_refuse(done.text)
	_rehover()


## True while a room is laid out, its drag under way or done.
func _room_shown() -> bool:
	return not _room.is_empty() or (not _drag.is_empty() and _tools[sim.tool()].drag == "room")


func _set_room_height(height: int) -> void:
	_room_height = height
	_room_height = _room_tall()
	_rehover()


## The rectangle of the floor laid out, its drag under way or done: from a corner to the other.
func _room_floor() -> Array[Vector3i]:
	var from: Vector3i = _room.get("from", _drag.get("block", Vector3i.ZERO))
	var to: Vector3i = _room.to if _room.has("to") else _drag_end()
	to.y = from.y
	return [from, to]


## How high it is: as last set, within what it can have.
func _room_tall() -> int:
	var ground := _room_floor()
	var allowed: Vector2i = sim.room_heights(ground[0], ground[1], _room_access)
	return clampi(_room_height, allowed.x, allowed.y)


## `hint` without what the card says in the planning view: its buttons name their keys.
func _beside_card(hint: String) -> String:
	if not _has_grips():
		return hint
	var rest := "   ".join(Array(hint.split("   ")).filter(func(part): return not part.begins_with("Enter:") and not part.begins_with("Esc:")))
	return rest.left(1).to_upper() + rest.substr(1)


## What to do next with the room laid out (`room`: _check_room).
func _room_hint(room: Dictionary) -> String:
	if room.has("stairs"):
		var act := "click: move them   Enter: %s   " % ("change them" if room.ordered >= 0 else "dig them" if room.laid.is_empty() else "build them") if room.ok else "Enter: go %d   " % room.tall if room.tall > 0 else ""
		return "PgUp / PgDn: how far   R: turn   %s" % ("Esc: close" if room.as_is else act + "Esc: drop them")
	var spiral := _room_access == "spiral"
	if _room.is_empty():
		return "2 × 2: a stairwell alone" if spiral and not room.well else "PgUp / PgDn: height"
	if room.as_is:
		return "%s, or choose another access" % ("pull its grips" if planning.on else "shape it in the section")
	if room.no_entry:
		return "Esc: drop it"
	if not room.ok:
		return "Enter: do it   Esc: drop it" if room.tall > 0 else "%sEsc: drop it" % ("" if room.dug else "drag it elsewhere   ")
	var order := "   %sEnter: %s   Esc: drop it" % ["" if room.dug else "drag: move it   ", "change it" if room.ordered >= 0 or room.dug else "dig it"]
	if not room.laid.is_empty():  # a long line already
		return order.strip_edges()
	if room.well:
		return "PgUp / PgDn: how far up" + order
	if spiral and room.ok:
		return "its stairs can be dragged" + order
	if not spiral and room.high.x - room.low.x == 1 and room.high.z - room.low.z == 1:
		return "Spiral, in the section: a stairwell alone" + order
	return "PgUp / PgDn: height" + order


## The room laid out, shaped in its section: its lowest and highest corner blocks.
func _pull_room(low: Vector3i, high: Vector3i) -> void:
	_room = {"from": low, "to": Vector3i(high.x, low.y, high.z), "id": _room.get("id", -1), "dug": _room.get("dug", false)}
	var ways: Array[Vector4i] = []
	for way in _room_more:  # each stays in its wall
		var at := _in_wall(Vector2i(way.x, way.y), low, high)
		if not ways.any(func(w): return w.x == at.x and w.y == at.y):
			ways.append(Vector4i(at.x, at.y, way.z, way.w))
	_room_more = ways
	_set_room_height(high.y - low.y + 1)


## What the room laid out would order (TerrierSim.check_room), asked again when it, the sim's tick or the
## orders change; empty when there is none.
func _check_room() -> Dictionary:
	if not _room_shown():
		_room_check = {}
		return {}
	if _room.has("levels"):
		var asked := [_room.from, _room.levels, _room.turn, _room.get("id", -1), sim.tick_count(), _orders_stamp]
		if _room_check.get("key", []) != asked:
			_room_check = sim.check_stairs(asked[0], asked[1], asked[2], asked[3])
			_room_check.key = asked
			_room_check.dug = false
		return _room_check
	var ground := _room_floor()
	var from := ground[0]
	var to := ground[1]
	var tall := _room_tall()
	var key := [from, to, tall, _room_access, _room_at, _room_up, _room_more, _room_entry, _no_entry, sim.tick_count(), _orders_stamp]
	if _room_check.get("key", []) != key:
		_room_check = sim.check_room(from, to, tall, _room_access, _room_at, _room.get("id", -1), _room_up, _room_more, _room_entry)
		if _room_check.more.is_empty() and not _room_more.is_empty():  # refused: shown where they were asked
			_room_check.more = _room_more.map(func(way): return _asked_way(way, _room_check.low, _room_check.high))
		_room_check.no_entry = false
		if _no_entry and _room_check.ok and not _room_check.entry.is_empty():
			_without_entry(_room_check)
		_room_check.key = key
		_room_check.dug = _room.get("dug", false)
	return _room_check


## The room laid out (`room`: _check_room; empty: none) in the section and, in 3D, as a box over all of
## it, drawn over the ground that hides it and past the level cut, a fine line at each level, and
## one over each block of its ladder, or each step of its stairs, or its spiral as it will stand, and each landing of it.
func _show_room(room: Dictionary) -> void:
	if not room.is_empty():
		room.seen = _seen
	section.show_room(room, floorf(get_viewport().get_visible_rect().size.x * SectionView.WIDTH),
		not _room.is_empty(), "none" if room.get("no_entry", false) and room.access.is_empty() else _room_access, [sim.terrain_version(), _orders_stamp])
	minimap.section_line = section.line
	var editing: int = -1 if room.is_empty() else room.ordered
	if editing != room_tags.editing:
		room_tags.editing = editing
		_outline_rooms()
	var key := [] if room.is_empty() or view_2d else [room.low, room.high, room.ok or room.as_is, room.access,
		room.foot, room.laid, room.entry, room.way, room.more, room.get("stop_low"), room.get("stop_high"), room.get("arrival"), room.outlets, _seen >= 0]
	if key == _room_key:
		return
	_room_key = key
	for child in _room_preview.get_children():
		child.queue_free()
	if key.is_empty():
		return
	if _seen >= 0:
		for out: Dictionary in room.outlets:
			_show_outlet(out)
	elif room.has("arrival"):  # where they lead to
		var to := Vector3(room.arrival)
		_room_box(to, to + Vector3(1.0, 0.12, 1.0), _arrival_material)
	else:
		for out: Dictionary in _arrivals(room):
			_show_arrival(out, room)
	var material := (_room_materials if _seen < 0 else _under_materials)[0 if room.ok or room.as_is else 1]
	var low := Vector3(room.low)
	var high := Vector3(room.high) + Vector3.ONE
	_room_box(low, high, material)
	for y in range(room.low.y + 1, room.high.y + 1) if _seen < 0 else []:
		var fine := material.duplicate() as ShaderMaterial
		fine.set_shader_parameter("fill", Color(0, 0, 0, 0))
		fine.set_shader_parameter("width", 0.02)
		_room_box(Vector3(low.x, y, low.z), Vector3(high.x, y + 0.001, high.z), fine)
	if room.access == "spiral":
		var spiral := MeshInstance3D.new()
		spiral.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		spiral.mesh = world.spiral_ghost(room.way.slice(0, room.rises.size()), room.rises, false, true, _spiral_material)
		_room_preview.add_child(spiral)
	else:
		_way_boxes(room.way, room.rises)
	for way: Dictionary in room.more:
		_way_boxes(way.way, way.rises)
	var entry_rises: Array = room.entry.map(func(_b): return room.entry_rise) if room.entry_kind == "stairs" else []
	_way_boxes(room.entry, entry_rises)  # its way in
	if _seen < 0:
		var stairs: bool = room.access == "stairs"
		if stairs and room.goes_on:  # one staircase, one thread
			var landing := [] if room.rises.size() == room.way.size() else [Vector3i.ZERO]
			_way_thread(room.way + room.entry, room.rises + landing + entry_rises)
		else:
			if stairs:
				_way_thread(room.way, room.rises)
			_way_thread(room.entry, entry_rises)
		for i: int in room.more.size():
			var leads: bool = not room.outlets.any(func(out): return out.part == "way:%d" % i and not out.leads)
			_way_thread(room.more[i].way, room.more[i].rises, leads)
	for block: Vector3i in room.laid:  # a stone each
		if not block in room.way or room.access == "spiral":
			_room_box(Vector3(block) + Vector3.ONE * 0.04, Vector3(block) + Vector3.ONE * 0.96, _stone_material)
	if room.has("stop_low"):
		_room_box(Vector3(room.stop_low) - Vector3.ONE * 0.03, Vector3(room.stop_high) + Vector3.ONE * 1.03, _ladder_materials[1])
	for landing: Vector3i in room.landings:
		var at := Vector3(landing)
		_room_box(at, at + Vector3(1.0, 0.06, 1.0), _ladder_materials[0])


## Where the ways out of the room laid out come out, as `outlets`, with its own ladder or spiral raised over its ceiling that stops in the ground.
func _arrivals(room: Dictionary) -> Array:
	if room.is_empty():
		return []
	if room.has("stairs"):  # their tag says the rest: they may well lead to what is not dug yet
		return room.outlets.filter(func(out): return out.leads)
	var all: Array = room.outlets.duplicate()
	var top: Variant = room.landings[-1] if room.access == "spiral" and not room.landings.is_empty() else room.way[-1] if room.access == "ladder" and not room.way.is_empty() else null
	var goes_on: bool = top != null and room.entry.any(func(b: Vector3i) -> bool: return (b - top).length_squared() <= 3)
	if top != null and top.y > room.high.y and not goes_on and not all.any(func(out): return out.part == "access"):
		all.append({"part": "access", "at": top, "towards": Vector3i.ZERO, "leads": false, "place": "stops in the ground at level %s" % sim.level_name(top.y)})
	return all


## Under the room laid out, looked at itself: green where a way out gets somewhere, with the hole a spiral comes up by; red where it stops in the ground.
func _show_arrival(out: Dictionary, room: Dictionary) -> void:
	var at := Vector3(out.at)
	var material := _joined_material if out.leads else _astray_box
	if not out.leads:
		_room_box(at, at + Vector3.ONE, material)
		return
	_room_box(at + Vector3(0.0, 0.02, 0.0), at + Vector3(1.0, 0.14, 1.0), material)
	if out.part == "access" and room.access == "spiral":
		var hole := Vector3(room.foot.x, at.y + 0.02, room.foot.z)
		_room_box(hole, hole + Vector3(2.0, 0.05, 2.0), material)
	_arrow_at(out, _joined_arrow)


## Where a way out comes out (`out`: one of `outlets`): the square one sets foot on, and an arrow the way one walks there.
func _show_outlet(out: Dictionary) -> void:
	var at := Vector3(out.at)
	if not out.leads:
		_room_box(at, at + Vector3.ONE, _ladder_materials[1])
		return
	_room_box(at + Vector3(0.0, 0.02, 0.0), at + Vector3(1.0, 0.14, 1.0), _arrival_material)
	_arrow_at(out, _arrow_material)


## An arrow on the square a way out comes out on, the way one walks there.
func _arrow_at(out: Dictionary, material: Material) -> void:
	if out.towards == Vector3i.ZERO:
		return
	var arrow := MeshInstance3D.new()
	arrow.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	arrow.mesh = _arrow()
	arrow.material_override = material
	arrow.position = Vector3(out.at) + Vector3(0.5, 0.2, 0.5)
	arrow.rotation.y = atan2(-out.towards.x, -out.towards.z)
	_room_preview.add_child(arrow)


## A flat arrow to -z, over the square it starts on and into the next.
func _arrow() -> ArrayMesh:
	if _arrow_mesh != null:
		return _arrow_mesh
	var points := PackedVector3Array()
	for at: Vector2 in [Vector2(-0.12, 0.35), Vector2(-0.12, -0.65), Vector2(0.12, -0.65), Vector2(-0.12, 0.35), Vector2(0.12, -0.65), Vector2(0.12, 0.35),
			Vector2(-0.36, -0.6), Vector2(0.0, -1.15), Vector2(0.36, -0.6)]:
		points.append(Vector3(at.x, 0.0, at.y))
	_arrow_mesh = _mesh_of(points)
	return _arrow_mesh


## A mesh of the triangles whose corners are `points`, three by three.
static func _mesh_of(points: PackedVector3Array) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## The way one walks up stairs, from their foot to where they come out, as one ribbon and an arrow: flights and landings read as one staircase.
## `rises`: the way each flight goes, zero for a landing, as for the blocks past its end. Red and with no arrow when it `leads` nowhere.
func _way_thread(way: Array, rises: Array, leads := true) -> void:
	if way.is_empty() or rises.is_empty():
		return
	var points: Array[Vector3] = []
	var last := Vector3.ZERO
	for i: int in way.size():
		var middle := Vector3(way[i]) + Vector3(0.5, 0.16, 0.5)
		var rise := Vector3(rises[i]) if i < rises.size() else Vector3.ZERO
		if rise == Vector3.ZERO:
			points.append(middle)
			continue
		points.append(middle - rise * 0.5)
		points.append(middle + rise * 0.5 + Vector3.UP)
		last = rise
	if leads:
		points.append(points[-1] + last * 0.7)
	var ribbon := PackedVector3Array()
	for i in points.size() - 1:
		var along := points[i + 1] - points[i]
		if along.length() < 0.01:
			continue
		var side := along.cross(Vector3.UP).normalized() * THREAD
		ribbon.append_array([points[i] - side, points[i + 1] - side, points[i + 1] + side, points[i] - side, points[i + 1] + side, points[i] + side])
	var tip := points[-1]
	var wide := last.cross(Vector3.UP) * THREAD * 3.5
	if leads:
		ribbon.append_array([tip - wide, tip + last * 0.5, tip + wide])
	var thread := MeshInstance3D.new()
	thread.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	thread.mesh = _mesh_of(ribbon)
	thread.material_override = _arrow_material if leads else _astray_material
	_room_preview.add_child(thread)


## The boxes of a ladder's levels, or of stairs: `rises`, the way each flight goes.
func _way_boxes(way: Array, rises: Array) -> void:
	for i: int in way.size():
		var at := Vector3(way[i])
		if i >= rises.size():
			_room_box(at, at + Vector3(1.0, 1.0 if rises.is_empty() else LANDING, 1.0), _ladder_materials[0])
			continue
		# A flight: four steps, on the rock left under them.
		var rise := Vector3(rises[i])
		var middle := at + Vector3(0.5, 0.0, 0.5)
		var across := Vector3(0.5, 0.0, 0.5) * (Vector3.ONE - rise.abs())
		for step in 4:
			var one := middle + rise * (step / 4.0 - 0.5) - across
			var other := middle + rise * ((step + 1) / 4.0 - 0.5) + across + Vector3.UP * (step + 0.5) / 4.0
			_room_box(one.min(other), one.max(other), _ladder_materials[0])


func _room_box(low: Vector3, high: Vector3, material: Material, parent := _room_preview) -> void:
	var box := MeshInstance3D.new()
	box.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	box.mesh = _drag_box
	box.material_override = material
	box.position = (low + high) / 2.0
	box.scale = (high - low) / _drag_box.size
	parent.add_child(box)


## Looking only, at any level, outdoors or at the model, nothing drawn to help with building lies over the scene: a small sign tells where work is
## going on.
func _mark_sites(delta: float) -> void:
	var only_looks := not _tools_on()
	if _work_signs.visible != only_looks:
		_work_signs.visible = only_looks
		$Markers.visible = not only_looks
		_work_marks.visible = not only_looks
	if only_looks:
		_work_signs.follow(sim, world, sim.view_level() if _level_cut() else -2 if modelled() else -1, _orders_stamp, camera, delta)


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
	if not hover.hit:
		return _drag.block
	var to: Vector3i = hover.block
	if not hover.get("wall", false):  # else on the wall of a tall room, any of its levels
		to.y = _drag.block.y
	return to


## What a dig tool's drag under way would order up to `to` (TerrierSim.check_area), asked again
## when its end, a block, the items (the stones to lay) or the orders change. Not at every tick, as _check_ladder: over a large area
## it takes milliseconds.
func _check_area(to: Vector3i) -> Dictionary:
	var key := [to, sim.terrain_version(), sim.items_version(), _orders_stamp]
	# While the hover waits, as it told it last: a very large one takes longer to count than a frame has.
	if _drag.get("key", []) != key and not (_hover_waits and _drag.get("key", [null])[0] == to):
		_drag.key = key
		var on: int = mini(_drag.block.y, to.y) if _digs_wall(_drag) else sim.view_level()
		_drag.area = _as_from(on, func(): return sim.check_area(_drag.block, to))
	return _drag.area


## What the view shown has under a screen position: `{hit, cell, block, kind, dig_error, ...}`, the
## same for a cell on the map (TerrierSlice.pick) and in the 3D view
## (TerrierView.pick_level). There a drag under way follows the pointer at the height its rectangle
## is drawn at, the top of the block it started on (cut by the level cut).
func pick_at(screen_pos: Vector2) -> Dictionary:
	if not view_2d:
		var sight: Array[Vector3] = rig.ray(screen_pos)
		var from := sight[0]
		var along := sight[1]
		if planning.on:  # the level's floor, whatever is before it
			var at := planning.floor_along(from, along)
			var room := planning.room_along(from, along) if _tool_is("stairs") else {}
			if not room.is_empty() and room.low.y == sim.view_level():  # its back wall: the floor before it
				at = at.clamp(Vector2(room.low.x + 0.5, room.low.z + 0.5), Vector2(room.high.x + 0.5, room.high.z + 0.5)) if at.is_finite() else at
			return slice.pick(at * slice.cell_size()) if at.is_finite() else {"hit": false}
		if _drag.is_empty():
			return world.pick_level(from, along)
		var top: float = _drag.get("top", _drag.block.y + 1.0)
		var on_wall: bool = _drag.get("wall", false)
		return world.pick_level_at(from, along, world.drawn_height(top) if on_wall else minf(top, world.cut_height()), _drag.block, on_wall)
	return slice.pick(slice.get_global_transform_with_canvas().affine_inverse() * screen_pos)


## Looks again at what is under the pointer.
func _rehover() -> void:
	_update_hover(get_viewport().get_mouse_position())


func _update_hover(screen_pos: Vector2) -> void:
	# The HUD text is UI: nothing is hovered (or dug, it stops the click) through it.
	var none: bool = not _tools_on() or get_viewport().gui_get_hovered_control() != null
	# The frame a block is dug has enough to do: what is under a still pointer is looked at the next one.
	_hover_waits = not _hover_waits and not none and hover.get("hit", false) \
		and [screen_pos, sim.view_level()] == _hover_at and sim.terrain_version() != _hover_terrain
	_hover_at = [screen_pos, sim.view_level()]
	_hover_terrain = sim.terrain_version()
	if not _hover_waits:
		hover = {"hit": false} if none else pick_at(screen_pos)
	var ok: bool = hover.get("dig_error", "").is_empty()
	var color := OK_COLOR if ok else NOPE_COLOR
	var rise: Vector3i = hover.get("order_rise", Vector3i.ZERO)
	if (rise != Vector3i.ZERO and not ok) or _refused_flash > 0.0:
		color = REFUSED_COLOR
	# A ramp that would not join the one beside it is told before the click.
	var note: String = hover.get("ramp_note", "") if ok and _refused_flash <= 0.0 else ""
	if not note.is_empty():
		_say(note, false)
	elif not _ramp_note.is_empty() and message.text == _ramp_note:
		_say("", true)
	_ramp_note = note
	# A drag shows its rectangle (TerrierSlice.set_area on the map, the mini-map too). The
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
	var blocked: Array = []
	if _blocked_left > 0.0 and _blocked_at == [_level_cut(), sim.view_level()]:
		blocked = _blocked_told
	if dragging and orders:
		var area := _check_area(to)
		blocked = area.get("blocked", [])
		_say(area.text + "   Esc: drop it", area.given > 0)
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
	_show_blocked(blocked)
	# The room tool's floor laid out: the section, on the map its rectangle, in 3D its box.
	var room := _check_room()
	_keep_seen(room)
	_show_room(room)
	if not room.is_empty():
		# The section says the rest of it, but for the stones it takes.
		var size := Vector3i(room.high) - Vector3i(room.low) + Vector3i.ONE
		var brief: bool = room.ok and room.laid.is_empty() and not room.as_is and not room.well
		if _seen >= 0 and (room.ok or room.as_is) and _seen < room.outlets.size():
			_say("Out: %s   drag it: move it   O: %s   Enter: order it   Esc: drop it" % [room.outlets[_seen].place,
				"the next one" if _seen + 1 < room.outlets.size() else "back"], true)
		elif room.has("stairs"):  # its tag says the rest
			_say(_beside_card(_room_hint(room)), room.ok or room.as_is)
		else:
			_say(_beside_card(_room_hint(room)) if _has_grips() else "%s   %s" % ["Room: %d × %d, %d high" % [size.x, size.z, size.y] if brief else room.text, _room_hint(room)],
				room.ok or room.as_is)
		dragging = true
		low = room.low
		high = room.high
		look = "orders" if room.ok or room.as_is else "nothing"
	if slice.visible:
		slice.set_ladder(not _ladder.is_empty(), _ladder.get("cell", Vector3i.ZERO), ladder)
		# The ladder under the cursor, all of it (TerrierSim.ladder_hover).
		slice.set_ladder_hover(hover.get("ladder_cells", [] as Array[Vector3i]))
		# The stairs tool previews the ramp it would carve as a wedge, rising the way it would.
		if _seen >= 0 and _seen < room.get("outlets", []).size():  # where the way out comes out
			var out: Dictionary = room.outlets[_seen]
			slice.set_highlight(true, Vector2i(out.at.x, out.at.z), SectionView.NOTE if out.leads else REFUSED_COLOR, Vector3i.ZERO)
		else:
			slice.set_highlight(hover.hit and not dragging, hover.get("cell", Vector2i.ZERO), color, rise)
		slice.set_area(dragging, Vector2i(low.x, low.z), Vector2i(high.x, high.z), look)
	_aim_tag.hide()
	if view_2d:
		return
	# The wall the smooth tool points at shows whole: it does not open on what is behind.
	var wall: int = world.wall_shown(hover.block, camera.global_basis.z).y if hover.hit and _tool_is("smooth") and hover.block.y == sim.view_level() else 0
	world.set_pointer(hover.hit and not planning.on, _pointed_ground(screen_pos) if hover.hit else Vector3.ZERO)
	if not room.is_empty():
		highlight.visible = false
		world.set_ramp_preview(false, Vector3i.ZERO, Vector3i.ZERO)
		return
	if dragging:
		_show_drag_3d(low, high, area_color, orders, look == "nothing" or cancel)
		return
	if planning.on:
		world.set_ramp_preview(false, Vector3i.ZERO, Vector3i.ZERO)
		_aim_planned(screen_pos)
		return
	# In 3D the stairs tool shows the ramp its order would carve as it will be: the terrain around the
	# block shows the world with the order done (TerrierView.set_ramp_preview: the block turned
	# into the ramp, the one above cleared when solid), and the hover wedge lies over that ramp.
	# Where the order is refused, the block in red.
	var preview: bool = hover.hit and rise != Vector3i.ZERO and ok and _refused_flash <= 0.0
	world.set_ramp_preview(preview, hover.get("order_block", Vector3i.ZERO), rise)
	highlight.visible = hover.hit
	if not hover.hit:
		return
	(_highlight_box.material as StandardMaterial3D).albedo_color = \
			Color(color, REFUSED_SLOPE) if color == REFUSED_COLOR else color
	if not preview:
		rise = hover.ramp
	if rise == Vector3i.ZERO:
		# The fill tool: where its stone goes, not what the pointer is on.
		var at: Vector3i = hover.order_block if ok and _tool_is("fill") else hover.block
		highlight.mesh = _refused_box if color == REFUSED_COLOR else _aim_box
		highlight.position = Vector3(at) + Vector3.ONE * 0.5
		highlight.scale = Vector3.ONE
		_fit_under_cut(highlight, at)
		_tint_aim(color, 0.3)
		var dug := _dug_room_at(Vector3i(at.x, sim.view_level(), at.z)) if _tool_is("room") else {}
		if not dug.is_empty():  # a click takes all of it
			_tint_aim(color, 0.06)
			var from := Vector3(dug.low)
			var end := Vector3(dug.high) + Vector3.ONE
			from.y = world.drawn_height(from.y)
			end.y = world.drawn_height(end.y)
			highlight.position = (from + end) / 2.0
			highlight.scale = (end - from) / _aim_box.size
			highlight.visible = true
		elif hover.depth > 0 and at == hover.block and not _tool_is("dig_down") and color != REFUSED_COLOR and highlight.visible:  # a floor: flat
			highlight.position.y += highlight.scale.y * _aim_box.size.y / 2.0
			highlight.scale.y = 0.04
		if wall > 1:  # all it would work
			_lay_on_wall(highlight, at, at + Vector3i.UP * (wall - 1))
		elif hover.get("wall", false):  # that block of it
			_lay_on_wall(highlight, at)
		_tell_aim(screen_pos, at, wall, dug)
	else:
		highlight.mesh = _wedge(hover.order_block if preview else hover.block, rise)
		highlight.position = Vector3.ZERO
		highlight.scale = Vector3.ONE
		_tell_aim(screen_pos, hover.block, 0, {})


## Under the pointer in the planning view, the stairs from the surface there (TerrierSim.stairs_down_to): `{to, from}`.
var _down_to := {}


## The planning view's hover: the cell of the storey a room would be drawn from, and what a click would open.
func _aim_planned(screen_pos: Vector2) -> void:
	highlight.visible = hover.hit
	if not hover.hit:
		return
	highlight.mesh = _aim_box
	highlight.position = Vector3(hover.block.x + 0.5, sim.view_level() + 0.02, hover.block.z + 0.5)
	highlight.scale = Vector3(1.0, 0.04, 1.0)
	_tint_aim(OK_COLOR, 0.3)
	var room := _planned_room()
	if _tool_is("stairs"):
		var level: int = sim.view_level() if room.is_empty() else room.low.y
		if level != sim.view_level():  # a click goes to its level: the floor of it pointed at
			var on := _ground_at(screen_pos, level).floor().clamp(Vector2(room.low.x, room.low.z), Vector2(room.high.x, room.high.z))
			highlight.position = Vector3(on.x + 0.5, level + 0.02, on.y + 0.5)
		var under := Vector3i(hover.block.x, level, hover.block.z)
		if room.is_empty() and _down_to.get("to") != under:
			_down_to = {"to": under, "from": sim.stairs_down_to(under)}
		if room.is_empty() and not _down_to.from.is_empty():
			_tag_aim(screen_pos, "Click: stairs from the surface down to level %s" % sim.level_name(level))
			return
		_tag_aim(screen_pos, "Click: stairs from %slevel %s" % ["" if room.is_empty() else "this room, ", sim.level_name(level)])
		return
	_tag_aim(screen_pos, "Level %s · drag a room's floor" % sim.level_name(sim.view_level()) if room.is_empty()
		else "Click: this room, level %s" % sim.level_name(room.low.y))


## The hover box in `color`, filled by `fill`.
func _tint_aim(color: Color, fill: float) -> void:
	var shader := _aim_box.material as ShaderMaterial
	var strong := 0.95 if color == OK_COLOR else 0.6
	shader.set_shader_parameter("fill", Color(color, fill * color.a / OK_COLOR.a))
	shader.set_shader_parameter("edge", Color(color, strong))
	var behind := shader.next_pass as ShaderMaterial
	behind.set_shader_parameter("fill", Color(color, 0.0))
	behind.set_shader_parameter("edge", Color(color, 0.45 * strong))


## Tells by the pointer what the hover box is on and on which level: the block `at`, `wall` levels of it when it is a tall room's to smooth,
## or the room `dug`. A floor has the level of who stands on it.
func _tell_aim(screen_pos: Vector2, at: Vector3i, wall: int, dug: Dictionary) -> void:
	var levels := Vector2i(at.y, at.y + maxi(wall, 1) - 1)
	var what: String = "%s block" % hover.kind.capitalize()
	if not dug.is_empty():
		levels = Vector2i(dug.low.y, dug.high.y)
		what = "This room"
	elif hover.get("ladder", false):
		what = "Ladder"
	elif hover.ramp != Vector3i.ZERO:
		what = "Stairs"
	elif hover.depth > 0 and at == hover.block and not _tool_is("dig_down"):
		levels = Vector2i.ONE * (at.y + 1)
		what = "Floor"
	_tag_aim(screen_pos, "%s · level%s" % [what, " " + sim.level_name(levels.x) if levels.x == levels.y else "s %s to %s" % [sim.level_name(levels.x), sim.level_name(levels.y)]])


## `text` by the pointer.
func _tag_aim(screen_pos: Vector2, text: String) -> void:
	(_aim_tag.get_child(0) as Label).text = text
	_aim_tag.show()
	_aim_tag.reset_size()
	var at := screen_pos + Vector2(20.0, 18.0)
	for panel: Control in [side, section, minimap]:  # beside a panel on the right, it is left of the pointer
		if panel.is_visible_in_tree() and panel.get_global_rect().intersects(Rect2(at, _aim_tag.size)):
			at.x = screen_pos.x - 12.0 - _aim_tag.size.x
			break
	_aim_tag.position = at.clamp(Vector2.ZERO, get_viewport().get_visible_rect().size - _aim_tag.size).round()


## The point of the ground under a screen position, at the height of the hovered block's top as drawn:
## the tile lines are sharper round it (TerrierView.set_pointer).
func _pointed_ground(screen_pos: Vector2) -> Vector3:
	var top: float = world.drawn_height(minf(hover.block.y + 1.0, world.cut_height()))
	var sight: Array[Vector3] = rig.ray(screen_pos)
	var at: Variant = Plane(Vector3.UP, top).intersects_ray(sight[0], sight[1])
	return at if at != null else Vector3(hover.block) + Vector3.ONE * 0.5


## A drag shown in 3D: the hover box over the rectangle from `from` to `to`, on the drag start's level.
## The stockpile's flattened on its floor, in `tint`; a dig tool's (`blocks`) over the blocks it
## orders, with the hover box's margin and cut like it, in its own look (_drag_box), grey-blue
## when it orders `nothing`.
func _show_drag_3d(from: Vector3i, to: Vector3i, tint: Color, blocks: bool, nothing: bool) -> void:
	if not _tool_is("fill") and not _drag.get("wall", false):  # its own level: over what the pointer is on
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
		# Along its wall it lies on it; out of the room, over the ground there.
		var side: Vector3i = world.wall_shown(_drag.block, camera.global_basis.z)
		var along: bool = (to.x - from.x) * side.x + (to.z - from.z) * side.z == 0
		var on_wall: bool = _drag.get("wall", false) and along and _lay_on_wall(highlight, from, to)
		var shader := box.material as ShaderMaterial
		var fill: Color = DRAG_NOTHING_FILL if nothing else DRAG_FILL
		var edge: Color = DRAG_NOTHING_EDGE if nothing else DRAG_EDGE
		shader.set_shader_parameter("fill", fill)
		shader.set_shader_parameter("edge", edge)
		var behind := shader.next_pass as ShaderMaterial
		behind.set_shader_parameter("fill", Color(fill, fill.a * 0.5))
		behind.set_shader_parameter("edge", Color(edge, 0.45))
		if on_wall:
			return
		var margin := box.size - Vector3.ONE
		highlight.scale.x = (high.x - low.x + margin.x) / box.size.x
		highlight.scale.z = (high.z - low.z + margin.z) / box.size.z
		if from.y <= sim.view_level():
			_fit_under_cut(highlight, from)


## The blocks an order leaves out because something stands on them (`blocked`, TerrierSim.check_area):
## red cells on the map (TerrierSlice.set_blocked), in 3D a red tile on each block's top as drawn, and
## the thing's icon over it, facing the camera and seen through what stands before it (the
## thing itself, which the level cut may hide). Rebuilt when they, the cut or the level change.
func _show_blocked(blocked: Array) -> void:
	var key := [blocked, _level_cut(), sim.view_level(), world.low_walls()]
	if key == _blocked_key:
		return
	_blocked_key = key
	slice.set_blocked(Array(blocked, TYPE_DICTIONARY, "", null))
	for child in _blocked_view.get_children():
		child.queue_free()
	for mark in blocked:
		var top: float = world.drawn_height(minf(mark.block.y + 1.0, world.cut_height()))
		var tile := MeshInstance3D.new()
		tile.mesh = _blocked_tile
		tile.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		tile.position = Vector3(mark.block.x + 0.5, top + 0.06, mark.block.z + 0.5)
		_blocked_view.add_child(tile)
		var icon := Sprite3D.new()
		icon.texture = BLOCKED_ICONS[mark.what]
		icon.pixel_size = BLOCKED_ICON / icon.texture.get_width()
		icon.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		icon.no_depth_test = true
		icon.render_priority = 2
		icon.position = tile.position
		_blocked_view.add_child(icon)


## The ladder tool's preview in 3D: a box over each block of `ladder` (TerrierSim.check_ladder;
## empty: none) in LADDER_TINT, and over the block it stops on in LADDER_STOP, cut by the level
## cut like the hover's but drawn over the terrain, so the blocks under the level's floor show.
## Rebuilt when the ladder, the cut or the level change.
func _show_ladder_3d(ladder: Dictionary) -> void:
	var key := [ladder.get("steps", []), ladder.get("stop"), _level_cut(), sim.view_level(), world.low_walls()]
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
	var key := [block, rise, _level_cut(), sim.view_level(), world.low_walls()]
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


func _tool_is(id: String) -> bool:
	return _tools[sim.tool()].id == id


## The compass name of a unit horizontal direction (x east, z south).
func _compass(d: Vector3i) -> String:
	return {Vector3i(1, 0, 0): "east", Vector3i(-1, 0, 0): "west", Vector3i(0, 0, 1): "south",
		Vector3i(0, 0, -1): "north"}[d]


func _level_text() -> String:
	var pointed := _hover_text()
	return "Level %s" % sim.level_name(sim.view_level()) + ("" if pointed.is_empty() else "      " + pointed)


## What the pointer is over and what the tool would do there; "" over nothing.
func _hover_text() -> String:
	if _room.has("levels"):  # it orders nothing on what it is over
		return "Stairs: %s" % _check_room().get("label", "")
	var text := ""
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
			0:
				var finish: String = sim.wall_finish(b)  # "", "smooth", "torch" or "torch out"
				if not finish.is_empty():
					what = "smooth " + what
				what += " on this level" if rise != Vector3i.ZERO or ladder else " wall on this level" if b.y == sim.view_level() \
					else " wall, %d up" % (b.y - sim.view_level())
				if finish == "torch":
					what += ", a torch on it"
				elif finish == "torch out":
					what += ", a torch on it, put out"
			1:
				if sim.is_smooth_floor(b):
					what = "smooth " + what
				what += ", its top" if ladder else " floor"  # a ladder block under an open cell is its top
			_:
				if ladder:
					what += ", its top at level %s" % sim.level_name(b.y + 1)
				elif rise != Vector3i.ZERO:
					what += " at level %s" % sim.level_name(b.y + 1)
				else:
					what += " floor at level %s" % sim.level_name(b.y + 1)
		# An order given from the level just above or below, which the map shows as an orange tint
		# of the cell (TerrierSlice.pick's off_order): named with its level.
		var off_order: String = hover.get("off_order", "")
		if not off_order.is_empty():
			what += ", " + off_order
		if _tool_is("fill"):
			if hover.get("dig_error", "").is_empty():
				what = "the hole's floor back" if hover.order_block.y < sim.view_level() else "a block here"
				what += sim.stone_note()
		# An order there that no dwarf can reach yet (a room drawn before its entrance) waits; one
		# given there would. The cancel tool hovers orders given.
		var tool: Dictionary = _tools[sim.tool()]
		if hover.get("waits", false):
			var given: bool = tool.drag == "cancel" or not hover.get("dig_error", "").is_empty()
			what += ", ordered, waiting: no way in yet" if given else ", no way in yet: the order would wait"
		var refused: String = hover.get("dig_error", "")
		if not refused.is_empty() and (ladder or hover.get("wrong_tool", false)):
			# So for a dig on the other one's blocks. A ladder takes no order ("a ladder passes there"): the line says so, as the click would,
			# not "Dig: ladder" as if the tool would dig it.
			text = "Can't %s: %s (%s, block %d, %s, %d)" % [tool.verb, refused, what, b.x, sim.level_name(b.y), b.z]
		else:
			text = "%s: %s" % [tool.name, what]
			if tool.id == "stairs" and not _room_shown():
				var at := Vector3i(b.x, sim.view_level(), b.z)
				var there: int = maxi(sim.ordered_room_at(at), sim.ordered_room_at(b))
				if there >= 0:
					text = "Ordered here: click to change it"
				elif refused.is_empty():
					text = "Stairs %s from %s: click, then PgUp / PgDn" % ["up" if sim.stairs_from(b).levels > 0 else "down", what]
				else:
					text = "Stairs from %s: not one level (%s); click, then PgUp / PgDn" % [what, refused]
			if tool.drag == "room" and not _room_shown():
				var dug := _dug_room_at(Vector3i(b.x, sim.view_level(), b.z))
				if maxi(sim.ordered_room_at(Vector3i(b.x, sim.view_level(), b.z)), sim.ordered_room_at(b)) >= 0:
					text = "Room ordered here: click to change it"
				elif not dug.is_empty():
					text = "Room, %s: click to change it" % dug.text
	return text


## One marker per block with an order: a box over a block to remove (a dig, or the block above a
## ramp order's target, cleared by it), a wedge over a ramp being dug; for a ramp order, the wedge
## of the ramp it will carve, over the real world (the terrain changes only when it is done), seen
## through the blocks the order clears (order_wedge.gdshader) and cut like the hover's (_wedge_for).
## Only those whose mark changed are replaced (TerrierSim.changed_marks): a thousand looked at for each block dug held the frame up.
func _refresh_markers() -> void:
	var marks: Dictionary = sim.changed_marks(_markers.is_empty())
	var touched := {}
	for block: Vector3i in marks.gone:
		if _markers.has(block):
			_markers[block].queue_free()
			_markers.erase(block)
		touched[block] = true
	for mark: Dictionary in marks.new:
		_markers[mark.block] = _new_marker(mark, mark.cleared)
		touched[mark.block] = true
	if touched.is_empty():
		return
	for block: Vector3i in touched.keys():
		for way: Vector3i in [Vector3i.LEFT, Vector3i.RIGHT, Vector3i.UP, Vector3i.DOWN, Vector3i.FORWARD, Vector3i.BACK]:
			touched[block + way] = true
	for block: Vector3i in touched:
		if _is_plain(block):
			_join_marker(_markers[block], block)
	_thin_key = []


## Whether `block` has a plain box for a marker, which joins those round it.
func _is_plain(block: Vector3i) -> bool:
	return _markers.has(block) and _markers[block].mesh == _marker_mesh


## The marker of `block` as one with the plain ones round it (order_box.gdshader).
func _join_marker(marker: MeshInstance3D, block: Vector3i) -> void:
	var up := Vector3.ZERO
	var down := Vector3.ZERO
	for axis in 3:
		var step := Vector3i.ZERO
		step[axis] = 1
		up[axis] = float(_is_plain(block + step))
		down[axis] = float(_is_plain(block - step))
	var key := [up, down]
	if not _marker_looks.has(key):
		var look: ShaderMaterial = _marker_mesh.material.duplicate()
		look.set_shader_parameter("joined_up", up)
		look.set_shader_parameter("joined_down", down)
		_marker_looks[key] = look
	if marker.material_override != _marker_looks[key]:
		marker.material_override = _marker_looks[key]


## `shader`, drawn over what stands before it too.
static func _seen_through(shader: Shader) -> Shader:
	assert(shader.code.contains("render_mode "), "no render_mode to change in %s" % shader.resource_path)
	var through := Shader.new()
	through.code = shader.code.replace("render_mode ", "render_mode depth_test_disabled, ")
	return through


## A box `size` big with a thin fill and strong edges (drag_box.gdshader).
func _edged(shader: Shader, fill: Color, edge: Color, size: Vector3) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = shader
	m.set_shader_parameter("fill", fill)
	m.set_shader_parameter("edge", edge)
	m.set_shader_parameter("half_size", size / 2.0)
	return m


func _new_marker(mark: Dictionary, cleared: int) -> MeshInstance3D:
	var marker := MeshInstance3D.new()
	var rise: Vector3i = mark.rise
	marker.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	marker.set_meta("block", mark.block)
	if mark.wind > 0:  # a quarter of a spiral, as it will stand
		marker.set_meta("wind", [rise, mark.wind == 2])
		marker.set_instance_shader_parameter("box_min", Vector3(mark.block))
		marker.set_instance_shader_parameter("box_max", Vector3(mark.block) + Vector3(1.0, 2.0, 1.0))
		_fit_wind(marker)
	elif mark.carve:
		marker.set_meta("carve", rise)
		marker.mesh = _wedge_for(mark.block, rise, _order_wedge_material)
		marker.set_instance_shader_parameter("box_min", Vector3(mark.block))
		marker.set_meta("cleared", cleared)
		_fit_wedge_box(marker)
	else:
		marker.mesh = _marker_stone if mark.lay else _marker_mesh if rise == Vector3i.ZERO else _marker_wedge
		if _tree_props.has(mark.block):  # a fell order: the tree's cell
			marker.mesh = _fell_marker
		marker.rotation.y = atan2(rise.z, -rise.x)
		marker.position = Vector3(mark.block) + Vector3.ONE * 0.5
		marker.set_meta("wall", mark.wall)
		marker.set_meta("smooth", mark.smooth)
		_fit_box(marker)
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


## The marker of an order for a quarter of a spiral (_new_marker), gone when the level cut takes its block away.
func _fit_wind(marker: MeshInstance3D) -> void:
	var wind: Array = marker.get_meta("wind")
	var block: Array[Vector3i] = [marker.get_meta("block")]
	var way: Array[Vector3i] = [wind[0]]
	marker.mesh = world.spiral_ghost(block, way, wind[1], false, _order_wedge_material)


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
## (DigFeel.thud); it lies there FELL_REST, its leaves come off (FELL_SHED), and its trunk goes
## as its logs show in its place (_refresh_items), which roll to their pile (_roll_logs).
func _fell_prop(at: Vector3i, hit: Dictionary) -> void:
	var prop: Node3D = _tree_props.get(at)
	if prop == null:
		push_error("no tree prop at %s to fell" % at)
		return
	_tree_props.erase(at)
	if Props.is_birch(prop.get_meta("variant")):
		birch.felled(at, sim)
	var column := Vector2i(at.x, at.z)
	_tree_squares[column / TREE_SQUARE].erase([column, prop])
	_thin_key = []
	_thin_dwarves.clear()
	for hiding: Dictionary in _thin_points.values():
		hiding.erase(prop)
	prop.set_meta("felled", true)
	var away := Vector3.BACK
	var effects: DigFeel = null
	if not hit.is_empty():
		var from: Vector3 = dwarves[hit.dwarf].position
		var flat := Vector3(prop.position.x - from.x, 0.0, prop.position.z - from.z)
		if flat.length() > 1e-3:
			away = flat.normalized()
		effects = _feel_of(dwarves[hit.dwarf])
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
	if side != Vector3.ZERO:
		fall.tween_method(Props.shed.bind(prop), 0.0, 1.0, FELL_SHED)
	fall.tween_callback(func():
		if side != Vector3.ZERO and not view_2d:
			_rolling[at] = [0.0, _trunk_logs(prop)]
		prop.queue_free()
		_falling.erase(at)
		_items_key = []
		if not view_2d:  # now: the trunk is gone before the next frame is drawn
			_refresh_items()
			_roll_logs(0.0))


## Where the logs of the felled `prop` lie at first: along its trunk, end to end.
func _trunk_logs(prop: Node3D) -> Array:
	var many := 3  # the sim's LOGS_PER_TREE
	var part := Props.trunk_length(prop.get_meta("variant"), prop.get_meta("height")) / many
	return range(many).map(func(i: int):
		return prop.transform * Transform3D(Basis(), Vector3.UP * part * (i + 0.5)))


## Moves the logs of the trees just felled from their trunk's place to their pile's, by `delta`
## seconds.
func _roll_logs(delta: float) -> void:
	for at: Vector3i in _rolling.keys():
		var clock: float = _rolling[at][0] + delta
		_rolling[at][0] = clock
		var from: Array = _rolling[at][1]
		var k := 0
		for shape in _logs:
			var shown := shape.multimesh
			for n in shown.instance_count:
				if Vector3i(_item_feet[shown][n].floor()) != at or k >= from.size():
					continue
				var t := smoothstep(0.0, 1.0, (clock - LOGS_APART * k) / LOGS_ROLL)
				var place: Transform3D = _item_places[shown][n]
				var start: Transform3D = from[k]
				if start.basis.y.dot(place.basis.y) < 0.0:  # a log has no head: turned the short way
					start.basis = start.basis * Basis(Vector3.RIGHT, PI)
				var now := start.interpolate_with(place, t)
				now.origin.y += LOGS_HOP * 4.0 * t * (1.0 - t)
				shown.set_instance_transform(n, now)
				k += 1
		if clock > LOGS_ROLL + LOGS_APART * from.size():
			_rolling.erase(at)
			_items_key = []  # their pile's shade, now that they lie there


## Thins the crowns between the camera and a dwarf, an item or an order in sight (CROWN_THIN), and draws
## the others whole; those hiding an item or an order are found when it comes in sight or the view
## turns, those hiding a dwarf when he moves or the view turns.
func _thin_crowns() -> void:
	var toward := camera.global_basis.z
	# From where the camera is, by metres: moved, it sees past other crowns.
	var seen := [toward.snapped(Vector3.ONE * 0.01), camera.global_position.snapped(Vector3.ONE * 2.0)]
	var key := [_items_key, seen, planning.on, modelled()]
	# `_hover_terrain` is the last frame's until the hover is looked at, after this.
	_thin_waits = not _thin_waits and key != _thin_key and seen == _thin_seen and sim.terrain_version() != _hover_terrain
	if key != _thin_key and not _thin_waits:
		_thin_key = key
		if key[1] != _thin_seen:
			_thin_seen = key[1]
			_thin_points = {}
		var points := {}
		_thin_static = {}
		for p: Vector3 in _still_points():
			if not world.is_out_of_sight(p):
				points[p] = _thin_points[p] if _thin_points.has(p) else _crowns_hiding([p])
				_thin_static.merge(points[p])
		_thin_points = points
	var thin := {}
	for view in dwarves:
		if not view.visible or world.is_out_of_sight(view.position):
			continue
		var at := view.position + Vector3.UP * DWARF_LOOK
		var kept: Array = _thin_dwarves.get(view, [])
		if kept.is_empty() or kept[0] != at or kept[1] != seen:
			kept = [at, seen, _crowns_hiding([at])]
			_thin_dwarves[view] = kept
		thin.merge(kept[2])
	thin.merge(_thin_static)
	for prop in _thinned.keys() + thin.keys():
		if is_instance_valid(prop) and _thinned.has(prop) != thin.has(prop):
			for part in prop.get_children().slice(1):  # its crown, over its trunk
				part.set_instance_shader_parameter("thin", CROWN_THIN if thin.has(prop) else 0.0)
	_thinned = thin


## Where a crown must not hide an item or an order: each stone and log, the middle of each crate
## of rations, each marker's. None in the planning view: a thousand of them, looked at each time the view turned, took most of the frame.
func _still_points() -> Array:
	if planning.on or modelled():  # what stands before the pit is left out whole (planning.gd), and the model has no trees
		return []
	var points := _strewn_stones(sim.stockpile_tiles()) + Array(sim.item_pebbles("log"))
	var crates := {}
	for p: Vector3 in sim.item_pebbles("ration"):
		crates[Vector3(floorf(p.x) + 0.5, p.y, floorf(p.z) + 0.5)] = true
	points = (points + crates.keys()).map(func(p: Vector3): return p + Vector3.UP * 0.1)
	for marker in _markers.values():
		points.append(Vector3(marker.get_meta("block")) + Vector3.ONE * 0.5)
	return points


## The standing trees whose crown hides one of `points` from the camera
## (_crown_hides), as keys: those in the squares of _tree_squares under each point's columns.
func _crowns_hiding(points: Array) -> Dictionary:
	var out := {}
	for p: Vector3 in points:
		var toward := (camera.global_position - p).normalized()
		var ahead := _crown_ahead(toward)
		var up_across := Vector3.UP - toward * toward.y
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


## CROWN_AHEAD from a camera looking along -`toward`: as far as a crown leans over the ground on
## screen, nothing from above.
func _crown_ahead(toward: Vector3) -> Vector2:
	return Vector2(toward.x, toward.z) / toward.y * CROWN_AHEAD * tan(deg_to_rad(-rig.PITCH))


## The first corner of the 9 x 9 columns whose trees' crowns can hide point `p` (they stand up
## towards the camera: `ahead`, CROWN_AHEAD along the view).
func _crown_columns(p: Vector3, ahead: Vector2) -> Vector2i:
	return Vector2i((Vector2(p.x, p.z) + ahead).floor()) - Vector2i(4, 4)


## Whether the crown of the tree `prop` hides `p` from a camera looking along -`toward`
## (`up_across`, the crown's axis across the view): the line from `p` to the camera meets its
## leaves. Only a crown near that line is looked at so closely (CROWN_REACH).
func _crown_hides(prop: Node3D, p: Vector3, toward: Vector3, up_across: Vector3) -> bool:
	var height: float = prop.get_meta("height")
	var low := CROWN_FROM * height
	var d: Vector3 = prop.position + Vector3.UP * low - p
	var across := d - toward * d.dot(toward)
	# The point of the axis nearest the view line through p, across the view.
	# From above the axis is a point on screen.
	var length := up_across.length_squared()
	var s := 0.0 if length < 1e-6 else clampf(-across.dot(up_across) / length, 0.0,
		maxf(height - 1.1 - low, 0.0))
	var along := (d + Vector3.UP * s).dot(toward)
	return along > 0.0 and (across + up_across * s).length() < CROWN_REACH \
		and Props.crown_meets(prop, p, toward)


## The pebbles, crates and logs of the items on the ground and the stockpile's tiles, rebuilt when the items, the
## stockpile or the level cut change (or a tree's fall ends); those above the cut are left out, and
## the logs of a tree still falling. Each pebble of a shape and turned its own way, by where it lies; the logs of
## a cell piled on its centre (LOG_PILE), the pile along a side of the cell, a little askew.
func _refresh_items() -> void:
	var walls_of: int = sim.terrain_version() if _tiles.multimesh.instance_count > 0 else -1  # the stockpile's
	var storey: Array = [planning.lidded, planning.storey.y] if planning.on else []
	var key := [sim.items_version(), birch.version, _level_cut(), modelled(), storey, sim.view_level(), world.low_walls(), _roofs, walls_of, _eye_on]
	if key == _items_key:
		return
	_items_key = key
	var cut := _level_cut()
	var under_cut := func(p: Vector3): return planning.shows(p) if planning.on else not cut or world.cut_keeps(p.y)
	var drawn := func(p: Vector3): return Vector3(p.x, world.drawn_height(p.y), p.z)
	# On its foot, `height` tall, turned its own way.
	var standing := func(p: Vector3, height: float, by: Vector2):
		var turn := Basis(Vector3.UP, fposmod(by.x * p.x + by.y * p.z, TAU))
		return Transform3D(turn, drawn.call(p) + Vector3(0, height / 2.0, 0))
	var tiles := sim.stockpile_tiles()
	var strewn := _strewn_stones(tiles)
	var feet := strewn.filter(under_cut)
	if planning.on:  # those that lie about hid the rooms' floors
		var kept := {}
		for at: Vector3 in tiles:
			kept[Vector3i(at.floor())] = true
		feet = feet.filter(func(p: Vector3): return kept.has(Vector3i(p.floor())))
	_show_items(_pebbles, feet, feet.map(standing.bind(Props.STONE_HEIGHT, Vector2(3.1, 5.3))))
	var unseen := []
	if _eye_on:
		var seen := {}
		for p: Vector3 in feet:
			seen[p] = true
		unseen = strewn.filter(func(p: Vector3): return not seen.has(p))
	_show_items(_eye_pebbles, unseen, unseen.map(standing.bind(Props.STONE_HEIGHT, Vector2(3.1, 5.3))))
	var stones := feet
	_loose_stones = {}
	for p: Vector3 in feet:
		var cell := Vector3i(p.floor())
		if p.y - cell.y < 0.05 and sim.ramp_at(cell) == Vector3i.ZERO:
			_loose_stones.get_or_add(cell, []).append(drawn.call(p))
	for at: Vector3 in tiles:
		_loose_stones.erase(Vector3i(at.floor()))
	_piles = {}
	for p: Vector3 in stones:
		if not _loose_stones.has(Vector3i(p.floor())):
			_piles[Vector3i(p.floor())] = true
	# The rations of a cell in one crate, as full as they are many, along a side of the cell, a
	# little askew.
	var crates := _crates_of(Array(sim.item_pebbles("ration")).filter(under_cut))
	feet = crates.values().map(func(c: Array): return c[0])
	var laid := feet.map(func(p: Vector3):
		return Transform3D(_crate_place(p).basis, drawn.call(p)))
	_crates = {}
	for i in feet.size():
		_crates[Vector3i(feet[i].floor())] = laid[i]
		_piles[Vector3i(feet[i].floor())] = true
	_show_items(_rations, feet, laid,
		crates.values().map(func(c: Array): return mini(c[1], _rations.size()) - 1))
	if _eye_on:
		_show_unseen(under_cut)
	else:
		for views in [_eye_rations, _eye_logs]:
			_show_items(views, [], [])
	feet = Array(sim.item_pebbles("log")).filter(func(p: Vector3):
		return under_cut.call(p) and not _falling.has(Vector3i(p.floor())))
	var places := []
	var piles := {}  # by cell: [logs so far, the pile's floor centre]
	for foot in feet:
		var cell := Vector3i(foot.floor())
		if not piles.has(cell):
			_piles[cell] = true
			piles[cell] = [0, Vector3(cell.x + 0.5, drawn.call(foot).y, cell.z + 0.5)]
		var pile: Array = piles[cell]
		places.append(_log_place(cell, pile[1].y, pile[0]))
		pile[0] += 1
	var picks := []
	var nth := {}
	for foot: Vector3 in feet:
		var cell := Vector3i(foot.floor())
		nth[cell] = nth.get(cell, -1) + 1
		var pale: bool = birch.pile(cell, piles[cell][0])[nth[cell]]
		picks.append(posmod(roundi(17.0 * foot.x + 29.0 * foot.z), _birch_from) + (_birch_from if pale else 0))
	_show_items(_logs, feet, places, picks)
	_ground_items(stones, crates.values().map(func(c: Array): return c[0]), piles.keys().filter(func(cell: Vector3i):
		return not _rolling.has(cell)).map(func(cell: Vector3i): return piles[cell][1]), drawn)
	var floors := []
	var walled := {}  # the sides of a cell a wall bounds: no log there, it lay half in the rock
	var walls := sim.stockpile_walls()
	for i in tiles.size():
		if under_cut.call(tiles[i]):
			floors.append(tiles[i])
			walled[tiles[i]] = walls[i]
	_tiles.multimesh.instance_count = floors.size()
	var held := {}
	var rails := []  # each: its floor's point, the way out
	_rail_ends = {}
	for at: Vector3 in floors:
		held[Vector3i(at.floor())] = true
	for i in floors.size():
		var cell := Vector3i(floors[i].floor())
		_tiles.multimesh.set_instance_color(i, TRODDEN_GRASS if sim.is_grass_floor(cell + Vector3i.DOWN) else TRODDEN_GROUND)
		var edge := []
		for way: Vector3i in [Vector3i.LEFT, Vector3i.RIGHT, Vector3i.FORWARD, Vector3i.BACK]:
			var ends: bool = not held.has(cell + way) and not walled[floors[i]] >> edge.size() & 1
			edge.append(1.0 if ends else 0.0)
			if ends:
				var middle: Vector3 = floors[i] + Vector3(way) * (0.5 - RAIL_IN)
				rails.append([middle, way])
				var half := Vector2(way.z, way.x) * 0.5
				_rail_ends.get_or_add(cell, []).append([Vector2(middle.x, middle.z) - half, Vector2(middle.x, middle.z) + half])
		_tiles.multimesh.set_instance_custom_data(i, Color(edge[0], edge[1], edge[2], edge[3]))
	var pick := func(rail: Array): return posmod(hash(rail[0]), _rails.size())
	_show_items(_rails, rails.map(func(rail: Array): return rail[0]), rails.map(func(rail: Array):
		var at: Vector3 = rail[0]
		var length := _rails[pick.call(rail)].multimesh.mesh.get_aabb().size.y
		var toss := fposmod(3.1 * at.x + 5.3 * at.z, 1.0)
		var along := Vector3.UP.cross(Vector3(rail[1])) * (1.0 if toss < 0.5 else -1.0)
		var turn := Basis(Vector3.UP, 0.05 * (toss - 0.5)) * Basis(Quaternion(Vector3.UP, along))
		var thick := RAIL_RADIUS / LOG_RADIUS * lerpf(0.9, 1.1, fposmod(7.0 * toss, 1.0))
		var shape := Basis.from_scale(Vector3(thick, RAIL_LENGTH / length, thick))
		return Transform3D(turn * shape, drawn.call(at) + Vector3(0, RAIL_UP, 0))), rails.map(pick))
	floors = floors.map(drawn)
	for i in floors.size():
		_tiles.multimesh.set_instance_transform(i, Transform3D(Basis(), floors[i] + Vector3(0, 0.012, 0)))


## The stones' feet (TerrierSim.item_pebbles), those that lie loose on a flat floor moved to a corner of their cell,
## a cell's together, by where it is: one alone right there, a pile with its narrow side out. `tiles`: the stockpile's (TerrierSim.stockpile_tiles),
## where they stay as they are.
func _strewn_stones(tiles: PackedVector3Array) -> Array:
	var stacked := {}
	for at: Vector3 in tiles:
		stacked[Vector3i(at.floor())] = true
	var all := Array(sim.item_pebbles("stone"))
	var many := {}
	for p: Vector3 in all:
		many[Vector3i(p.floor())] = many.get(Vector3i(p.floor()), 0) + 1
	return all.map(func(p: Vector3):
		var cell := Vector3i(p.floor())
		if stacked.has(cell) or sim.ramp_at(cell) != Vector3i.ZERO:
			return p
		var toss := hash(cell)
		var middle := Vector3(cell.x + 0.5, p.y, cell.z + 0.5)
		var turn := Basis(Vector3.UP, PI / 4.0 + PI / 2.0 * (toss & 3) + STREWN_ASIDE * ((toss >> 2 & 255) / 127.5 - 1.0))
		var in_pile := p - middle if many[cell] > 1 else Vector3.ZERO
		return middle + turn * (in_pile + Vector3(0, 0, lerpf(STREWN[0], STREWN[1], (toss >> 10 & 255) / 255.0))))


## The dark under what lies about, without which it seemed to float: a soft disc under each stone (at `stones`),
## crate and pile of logs, none on a ramp, which it would cut. `drawn`: where a point is drawn.
func _ground_items(stones: Array, crates: Array, piles: Array, drawn: Callable) -> void:
	var discs := []
	var shares := []
	for lot in [[stones, STONE_DARK], [crates, CRATE_DARK], [piles, PILE_DARK]]:
		for p: Vector3 in lot[0]:
			var covered: bool = sim.surface_level(p.x, p.z) > p.y + 1.0
			if covered and not _level_cut() and not modelled() or sim.ramp_at(Vector3i(p.floor())) != Vector3i.ZERO:
				continue
			shares.append(1.0 if covered else DARK_IN_SUN)
			discs.append(Transform3D(Basis.from_scale(Vector3(lot[1], 1.0, lot[1])), drawn.call(p) + Vector3(0, 0.008, 0)))
	_dark.multimesh.instance_count = discs.size()
	for i in discs.size():
		_dark.multimesh.set_instance_transform(i, discs[i])
		_dark.multimesh.set_instance_color(i, Color(1, 1, 1, shares[i]))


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
	var panel := HudStyle.panel(Vector2(8.0, 8.0))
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
		glyph.text = entry.glyph
		glyph.custom_minimum_size = Vector2(18, 18)
		glyph.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		glyph.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		glyph.add_theme_font_override("font", slice.wall_font() if entry.bold else slice.font)
		glyph.add_theme_font_size_override("font_size", 15)
		glyph.add_theme_color_override("font_color", entry.fg)
		var cell := StyleBoxFlat.new()
		cell.bg_color = entry.bg
		glyph.add_theme_stylebox_override("normal", cell)
		glyph.draw.connect(_frame_sample.bind(glyph))
		var label := Label.new()
		label.text = entry.name
		label.add_theme_font_size_override("font_size", 13)
		row.add_child(glyph)
		row.add_child(label)
		rows.add_child(row)
	$HUD.add_child(map_legend)


## A legend sample's light frame (LEGEND_FRAME), over its fill and sign.
func _frame_sample(glyph: Label) -> void:
	glyph.draw_rect(Rect2(Vector2(0.5, 0.5), glyph.size - Vector2.ONE), LEGEND_FRAME, false, 1.0)


## The pause's marks, a state of the game, not a warning, nothing to click: the label (pause_mark),
## "Paused" in the tool bar's gold and its key, on the HUD's dark panel as the help and the level
## line are (no border, no button look), no taller than the level line beside which it shows; and
## the edge (_pause_edge), a thin gold frame around the window (_layout_hud).
func _build_pause_mark() -> void:
	pause_mark = PanelContainer.new()
	pause_mark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var panel := HudStyle.panel(Vector2(12.0, 3.0))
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
	_pause_key = key
	key.text = "Space to resume"
	key.add_theme_font_size_override("font_size", 14)
	key.add_theme_color_override("font_color", Color(ToolBar.PALE, 0.75))
	for label in [word, key]:
		label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		label.mouse_filter = Control.MOUSE_FILTER_IGNORE
		row.add_child(label)
	pause_mark.visible = false
	$HUD.add_child(pause_mark)
	var edge := Panel.new()
	edge.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var frame := StyleBoxFlat.new()
	frame.draw_center = false
	frame.border_color = Color(ToolBar.GOLD, 0.85)
	frame.set_border_width_all(PAUSE_EDGE)
	edge.add_theme_stylebox_override("panel", frame)
	edge.visible = false
	$HUD.add_child(edge)
	_pause_edge = edge


## The tool bar lights the sim's tool.
func _update_tool_hud() -> void:
	tools.selected = sim.tool()
	tools.refresh()


## An order given or cancelled on the map, or the stockpile changed: the markers follow it now, and
## the answers kept on the orders are asked again (_orders_stamp), paused or not.
func _orders_changed() -> void:
	_orders_stamp += 1
	_refresh_markers()
	room_tags.refresh()
	_outline_rooms()


## An order given or cancelled: a line in the journal, the colony's events. The bottom message,
## the readout of the click or drag that gave it, goes: the journal says what came of it.
func _tell(text: String) -> void:
	journal.tell(text)
	_level_toast = false
	message.text = ""


## Says why what was asked is refused, and has the hover box show it for REFUSED_FLASH.
func _refuse(text: String) -> void:
	_say(text, false)
	_refused_flash = REFUSED_FLASH


## Transient feedback, bottom centre of the map: the click or key just pressed (a refusal, a
## setting), a drag's or the ladder's readout, a hint. Events of the colony go to the journal
## (_tell, _process).
func _say(text: String, good: bool) -> void:
	_level_toast = false
	message.text = text
	var tone := Color("e8f6d0") if good else Color("ff8a7a")
	if message.get_theme_color("font_color") != tone:  # setting it has the label work its look out again
		message.add_theme_color_override("font_color", tone)
	message.modulate.a = 1.0
