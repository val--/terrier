extends PanelContainer
## What a dwarf sees, in a frame at the bottom right: opened by a click on him (main.gd `open_wardrobe`), it stays on him until its ✕.
## It shows the world as it is, whole: the ground is never cut (TerrierView.set_eye), so the ceilings show, and no order, sign, ring or other
## help of the main view does. Only what is on the layer SEEN is drawn: a new thing of the world must be put on it, a new help needs nothing.

signal closed

const UiKit := preload("res://creator/ui_kit.gd")
const Plate := preload("res://plate.gd")
const HudStyle := preload("res://hud_style.gd")
## The layer of what he sees (view3d.rs EYE_LAYER, xray.gdshader and tree.gdshaderinc EYE). The main camera leaves it out: what is on this one
## alone is for him only, what is on the first one alone for the player only.
const SEEN := 1 << 18
const BOTH := 1 | SEEN
const FOV := 78.0
## How fast his place and his look are followed, a second: his head nods as he walks and strikes, the picture must not.
const MOVE_EASE := 9.0
const TURN_EASE := 5.0
## Farther than this from where he was, it goes there at once.
const JUMP := 2.5
## How fast his eyelids go, a second, and how dark it is behind them.
const BLINK := 1.6
const DARK := Color(0.015, 0.012, 0.02)
## The seconds between two drawings: each is the whole world a second time. The lids over it move at every frame.
const INTERVAL := 1.0 / 30.0
## From the bone of his head up to his eyes, and ahead to them: his shoulders, where his arms are cut (dwarf_arms.gd), stay behind.
const EYES_UP := 0.1
const EYES_AHEAD := 0.03
## With something in his arms he looks this much lower, in radians: it is in his picture, and the way before him still is.
const LOAD_LOOK := 0.3
## Striking a block over him he keeps his eyes on it, this much up, in radians, and they are this much further on, in metres: out of his sleeves.
const OVER_LOOK := 0.6
const PAST_ARMS := 0.08

## The dwarf, -1 for none.
var index := -1
var camera: Camera3D
## The ground, which his eyes stay out of.
var world: TerrierView
var _names: Callable
var _title: Label
var _view: SubViewport
var _frame: SubViewportContainer
## His eyes from his feet, eased: he walks on without leaving them behind.
var _at := Vector3.INF
var _way := Vector3.BACK
## His eyelids, 0 open to 1 shut: asleep he sees nothing. (Later, maybe, what he dreams of.)
var lids := 0.0
## The seconds left before it is drawn again.
var _wait := 0.0
var _dark: Control


func _init(names: Callable, ground: TerrierView) -> void:
	world = ground
	_names = names
	visible = false
	theme = HudStyle.theme()
	var plate := HudStyle.panel(Vector2(10.0, 7.0))
	plate.cut = 13.0
	plate.trim = true
	add_theme_stylebox_override("panel", plate)
	var cog := Control.new()  # behind its corner
	cog.show_behind_parent = true
	cog.mouse_filter = Control.MOUSE_FILTER_IGNORE
	cog.draw.connect(func(): Plate.draw_cog(cog, Vector2(-4.0, -2.0), 21.0, 13))
	add_child(cog)
	var column := VBoxContainer.new()
	add_child(column)
	var head := HBoxContainer.new()
	column.add_child(head)
	_title = Label.new()
	HudStyle.title(_title, 18)
	_title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(_title)
	head.add_child(UiKit.button("✕", close, "Close"))
	_frame = SubViewportContainer.new()
	_frame.stretch = true
	_frame.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var seen := MarginContainer.new()  # the lids over the picture
	column.add_child(seen)
	seen.add_child(_frame)
	_view = SubViewport.new()
	_view.msaa_3d = Viewport.MSAA_2X
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_view.size_changed.connect(_draw_anew)
	_frame.add_child(_view)
	_dark = Control.new()
	_dark.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_dark.draw.connect(_draw_lids)
	seen.add_child(_dark)
	camera = Camera3D.new()
	camera.fov = FOV
	camera.near = 0.03
	camera.far = 160.0
	camera.cull_mask = SEEN
	_view.add_child(camera)


func open(who: int) -> void:
	index = who
	_title.text = "What %s sees" % _names.call(who)
	_at = Vector3.INF
	_wait = 0.0


func close() -> void:
	index = -1
	closed.emit()


## Shown or not: not over the map nor the planning view. `follow` has it drawn, the same frame.
func show_now(on: bool) -> void:
	visible = on
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_at = Vector3.INF
	_wait = 0.0


## Its view, for the times of its drawing (perf_overlay.gd, bench.gd).
func view_rid() -> RID:
	return _view.get_viewport_rid()


## The size of its picture, in pixels.
func view_size() -> Vector2i:
	return _view.size


## Its picture has another size, and nothing in it yet: it is drawn this very frame, or the next when already past. And at the next step of
## `_wait` once more: nothing to see.
func _draw_anew() -> void:
	_wait = 0.0
	if visible and lids < 1.0:
		_view.render_target_update_mode = SubViewport.UPDATE_ONCE


## Whether it is drawn this frame.
func drawing() -> bool:
	return visible and _view.render_target_update_mode != SubViewport.UPDATE_DISABLED


## Its size in a window `room` wide.
func fit(room: float) -> void:
	var wide := clampf(floorf(room * 0.27), 260.0, 520.0)
	_frame.custom_minimum_size = Vector2(wide, floorf(wide * 0.6))
	reset_size()


## Behind the eyes of `dwarf`, `real` seconds later.
func follow(dwarf: Node3D, real: float) -> void:
	var shut: bool = dwarf.eyes_shut()
	var to := move_toward(lids, float(shut), BLINK * real) if _at != Vector3.INF else float(shut)
	if to != lids:
		lids = to
		_dark.queue_redraw()
	# Behind shut eyes nothing is drawn.
	_wait -= real
	var due := lids < 1.0 and _wait <= 0.0
	_view.render_target_update_mode = SubViewport.UPDATE_ONCE if due else SubViewport.UPDATE_DISABLED
	if due:
		_wait = maxf(_wait + INTERVAL, 0.0)  # late by a part of a frame, the next one comes sooner
	var pose: Array = dwarf.eyes()
	var feet := Vector3(dwarf.position.x, dwarf.real_y, dwarf.position.z)
	var way: Vector3 = pose[1]
	var over: float = dwarf.strikes_over()
	if over > 0.0:
		var ahead: Vector3 = dwarf.body.global_basis.z.normalized()
		way = way.lerp(ahead.rotated(ahead.cross(Vector3.UP).normalized(), OVER_LOOK), over).normalized()
	var at := world.clear_eyes(pose[0] + Vector3.UP * EYES_UP + way * (EYES_AHEAD + PAST_ARMS * over), feet) - feet
	var aside := way.cross(Vector3.UP)
	if dwarf.loaded() and aside.length() > 0.2:
		way = way.rotated(aside.normalized(), -LOAD_LOOK)
	if _at == Vector3.INF or _at.distance_to(at) > JUMP:
		_at = at
		_way = way
	_at = _at.lerp(at, 1.0 - exp(-MOVE_EASE * real))
	var eased := _way.lerp(way, 1.0 - exp(-TURN_EASE * real))
	if eased.length() < 0.2:  # he turned right round
		eased = _way.rotated(Vector3.UP, 0.3)
	_way = eased.normalized()
	_at = world.clear_eyes(feet + _at, feet) - feet  # it eased round a corner
	camera.global_position = feet + _at
	camera.look_at(feet + _at + _way, Vector3.UP if absf(_way.y) < 0.95 else dwarf.body.global_basis.z)


## Two lids, bent as an eye's are, that meet a little under the middle; shut, a word so the dark is not taken for a fault.
func _draw_lids() -> void:
	if lids <= 0.0:
		return
	var size := _dark.size
	if lids >= 1.0:
		_dark.draw_rect(Rect2(Vector2.ZERO, size), DARK)
		var font := _dark.get_theme_font("font", "Label")
		_dark.draw_string(font, Vector2(0.0, size.y / 2.0 + 5.0), "Asleep", HORIZONTAL_ALIGNMENT_CENTER, size.x, 15, Color(0.6, 0.62, 0.7, 0.8))
		return
	var meet := size.y * 0.55
	var shut := smoothstep(0.0, 1.0, lids)
	for upper in [true, false]:
		var edge := 0.0 if upper else size.y
		var lid := PackedVector2Array([Vector2(size.x, edge), Vector2(0.0, edge)])
		for i in 25:
			var along := i / 24.0
			var bend := (1.0 - shut) * size.y * 0.35 * (1.0 - 4.0 * (along - 0.5) * (along - 0.5))
			var y := lerpf(edge, meet, shut) + (-bend if upper else bend)
			lid.append(Vector2(along * size.x, clampf(y, 0.0, size.y)))
		_dark.draw_colored_polygon(lid, DARK)
