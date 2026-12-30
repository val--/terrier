extends StyleBox
## A plate of the HUD: hammered iron, its corners cut, a gold edge that catches the light top left. `lit`, it glows as iron out of the
## forge (the tool in hand). Drawn, not a picture: sharp at any size, and nothing to import.

const LIGHT := Color("f2d48c")
const GOLD := Color("c8963f")
const SHADE := Color("7d5420")
const DARK := Color("0f1013")
## How much lighter than `bg_color` its top is.
const SHEEN := 0.1
const EMBER := Color("ffb347")
const EMBER_EDGE := Color("b9340f")
const GLOW := Color(1.0, 0.45, 0.1, 0.55)
const GLOW_WIDE := 11.0
const GRAIN := 192

static var _grain: ImageTexture

var bg_color := Color("24272d")
## The corners' cut, pixels.
var cut := 9.0
## The gold edge's width; none at 0.
var edge := 2.0
## A second, thin gold line inside, for the large ones.
var trim := false
var lit := false
## The colour its edge has instead of gold, and its iron a little of: what it says, or does. None when clear.
var tone := Color.TRANSPARENT
## How much of it the iron takes.
var tinge := 0.16
var dim := false
## How much higher than its control it is drawn.
var expand_top := 0.0
## How much wider on every side.
var expand := 0.0


## The hammer's marks: soft bumps, lit from top left. White where the iron is flat.
static func grain() -> Texture2D:
	if _grain == null:
		var noise := FastNoiseLite.new()
		noise.seed = 3
		noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
		noise.frequency = 0.06
		noise.fractal_octaves = 2
		var high := noise.get_seamless_image(GRAIN, GRAIN).get_data()
		var shaded := PackedByteArray()
		shaded.resize(GRAIN * GRAIN)
		for y in GRAIN:
			for x in GRAIN:
				var slope := high[y * GRAIN + x] - high[(y + 2) % GRAIN * GRAIN + (x + 2) % GRAIN]
				shaded[y * GRAIN + x] = clampi(218 + int(slope * 0.7), 185, 250)
		_grain = ImageTexture.create_from_image(Image.create_from_data(GRAIN, GRAIN, false, Image.FORMAT_L8, shaded))
	return _grain


## The outline of `rect` with its corners cut by `by`, from the top left's lower point, clockwise.
static func outline(rect: Rect2, by: float) -> PackedVector2Array:
	by = maxf(minf(by, minf(rect.size.x, rect.size.y) / 2.0), 0.0)
	var a := rect.position
	var b := rect.end
	return PackedVector2Array([Vector2(a.x, a.y + by), Vector2(a.x + by, a.y), Vector2(b.x - by, a.y), Vector2(b.x, a.y + by),
		Vector2(b.x, b.y - by), Vector2(b.x - by, b.y), Vector2(a.x + by, b.y), Vector2(a.x, b.y - by)])


func _draw(to: RID, rect: Rect2) -> void:
	rect = rect.grow(expand).grow_side(SIDE_TOP, expand_top)
	if lit:
		_draw_glow(to, rect)
	elif bg_color.a >= 1.0 and not dim:  # its shadow
		var under := Rect2(rect.position + Vector2(0.0, 2.0), rect.size).grow(1.0)
		RenderingServer.canvas_item_add_polygon(to, outline(under, cut + 1.0), PackedColorArray([Color(0, 0, 0, 0.35)]))
	var body := outline(rect.grow(-edge / 2.0), cut - edge * 0.4)
	var iron := bg_color if tone.a <= 0.0 else bg_color.lerp(tone, tinge)
	if lit:
		_draw_ember(to, rect, body)
	else:
		var colors := PackedColorArray()
		var uvs := PackedVector2Array()
		for p in body:
			var down := (p.y - rect.position.y) / maxf(rect.size.y, 1.0)
			var c := iron.lightened(SHEEN * (1.0 - down)).darkened(0.12 * down) * 1.12
			colors.append(Color(c.r, c.g, c.b, bg_color.a))
			uvs.append(p / GRAIN)
		RenderingServer.canvas_item_set_default_texture_repeat(to, RenderingServer.CANVAS_ITEM_TEXTURE_REPEAT_ENABLED)
		RenderingServer.canvas_item_add_polygon(to, body, colors, uvs, grain().get_rid())
	if edge <= 0.0:
		return
	_line(to, outline(rect.grow(-edge - 0.5), cut - edge * 0.5), Color(DARK, 0.8), Color(DARK, 0.8), 1.5)
	var from := LIGHT if not dim else LIGHT.darkened(0.45)
	var down_to := SHADE if not dim else SHADE.darkened(0.35)
	if tone.a > 0.0 and not lit:
		_line(to, body, tone.lightened(0.25), tone.darkened(0.35), edge)
	else:
		_line(to, body, Color("ffe9a8") if lit else from, down_to, edge)
	if trim:
		_line(to, outline(rect.grow(-6.5), cut - 3.0), Color(GOLD, 0.6), Color(SHADE, 0.6), 1.0)


## The closed line round `points`, `from` top left to `down_to` bottom right.
static func _line(to: RID, points: PackedVector2Array, from: Color, down_to: Color, wide: float) -> void:
	var colors := PackedColorArray()
	var mid := from.lerp(down_to, 0.5) if from == down_to else GOLD.lerp(from.lerp(down_to, 0.5), 0.5)
	for c in [from, from, mid, mid, down_to, down_to, mid, mid]:
		colors.append(c)
	var closed := points.duplicate()
	closed.append(points[0])
	colors.append(colors[0])
	RenderingServer.canvas_item_add_polyline(to, closed, colors, wide, true)


func _draw_ember(to: RID, rect: Rect2, body: PackedVector2Array) -> void:
	var points := body.duplicate()
	points.append(rect.get_center() - Vector2(0.0, rect.size.y * 0.08))
	var colors := PackedColorArray()
	for i in 8:
		colors.append(EMBER_EDGE)
	colors.append(EMBER)
	var fan := PackedInt32Array()
	for i in 8:
		fan.append_array([i, (i + 1) % 8, 8])
	RenderingServer.canvas_item_add_triangle_array(to, fan, points, colors)


## Its light on what is round it.
func _draw_glow(to: RID, rect: Rect2) -> void:
	var points := outline(rect, cut)
	points.append_array(outline(rect.grow(GLOW_WIDE), cut + GLOW_WIDE * 0.7))
	var colors := PackedColorArray()
	for i in 16:
		colors.append(GLOW if i < 8 else Color(GLOW, 0.0))
	var ring := PackedInt32Array()
	for i in 8:
		var next := (i + 1) % 8
		ring.append_array([i, next, 8 + i, next, 8 + next, 8 + i])
	RenderingServer.canvas_item_add_triangle_array(to, ring, points, colors)


## A cog on the canvas `on`, brass, its hole through or closed by a rivet.
static func draw_cog(on: CanvasItem, at: Vector2, radius: float, teeth := 12, turned := 0.0, riveted := true) -> void:
	var rim := PackedVector2Array()
	var colors := PackedColorArray()
	for i in teeth:
		for part: Vector2 in [Vector2(-0.3, 0.82), Vector2(-0.19, 1.0), Vector2(0.19, 1.0), Vector2(0.3, 0.82)]:
			var way := Vector2.from_angle(turned + TAU * (i + part.x) / teeth)
			rim.append(at + way * part.y * radius)
			colors.append(LIGHT.lerp(SHADE, clampf(0.5 + way.dot(Vector2(0.5, 0.85)) * 0.55, 0.0, 1.0)))
	var shadow := PackedVector2Array()
	for p in rim:
		shadow.append(p + Vector2(0.0, 2.0))
	on.draw_colored_polygon(shadow, Color(0, 0, 0, 0.4))
	on.draw_polygon(rim, colors)
	var closed := rim.duplicate()
	closed.append(rim[0])
	on.draw_polyline(closed, Color("3b260c"), 1.2, true)
	on.draw_circle(at, radius * 0.52, Color("3b260c"), true, -1.0, true)
	on.draw_circle(at, radius * 0.46, Color("1c1e23"), true, -1.0, true)
	if riveted:
		draw_rivet(on, at, radius * 0.24)


static func draw_rivet(on: CanvasItem, at: Vector2, radius: float) -> void:
	on.draw_circle(at + Vector2(0.0, 1.0), radius + 0.8, Color(0, 0, 0, 0.5), true, -1.0, true)
	on.draw_circle(at, radius, GOLD, true, -1.0, true)
	on.draw_circle(at - Vector2.ONE * radius * 0.25, radius * 0.5, LIGHT, true, -1.0, true)
