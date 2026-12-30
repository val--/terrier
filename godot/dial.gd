extends Control
## The depth's gauge, by the level's name: a brass dial, its needle on the level shown. The arc goes from the
## hills round to the deep: green down to the meadow, ochre for its earth, grey under. It has the levels one digs first, and more of them only
## when the one shown is further: so few that each has its mark.

const Plate := preload("res://plate.gd")
const HudStyle := preload("res://hud_style.gd")
const SIZE := 116.0
## The arc, from the highest level to the lowest, radians clockwise from the right.
const FROM := deg_to_rad(-220.0)
const TO := deg_to_rad(40.0)
const GRASS := Color("6b9444")
const EARTH := Color("b97a3a")
const ROCK := Color("6d7683")
const EARTH_LEVELS := 5
const FACE := Color("f3e5bf")
const INK := Color("2a1a0a")
const RED := Color("b3260e")
## The levels it has at least, from the meadow's.
const HIGH := 2
const LOW := -8
const NUMBER_SIZE := 14
const EASE := 9.0

var _high := HIGH
var _low := LOW
## The level shown, from the meadow's, and where the needle is, eased towards it.
var _level := 0
var _at := NAN


func _init() -> void:
	custom_minimum_size = Vector2(SIZE, SIZE)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	size_flags_vertical = Control.SIZE_SHRINK_CENTER


## Points at `level`, counted from the meadow's, `real` seconds later.
func follow(real: float, level: int) -> void:
	var before := _at if level == _level else NAN
	_level = level
	_high = maxi(HIGH, level)
	_low = mini(LOW, level)
	_at = float(level) if is_nan(_at) or absf(_at - level) < 0.01 else lerpf(_at, level, 1.0 - exp(-EASE * real))
	if _at != before:
		queue_redraw()


## The way to a level on the dial.
func way(level: float) -> float:
	return lerpf(FROM, TO, clampf((_high - level) / float(_high - _low), 0.0, 1.0))


func _draw() -> void:
	var mid := size / 2.0
	var r := minf(size.x, size.y) / 2.0 - 1.0
	draw_circle(mid + Vector2(0, 2), r, Color(0, 0, 0, 0.4), true, -1.0, true)
	for i in 5:  # the brass ring, lit from the top left
		var t := i / 4.0
		draw_circle(mid + Vector2.ONE * (1.0 - t) * 0.6 - Vector2.ONE * t * 1.0, r - t * 3.0, Plate.SHADE.lerp(Plate.LIGHT, t), true, -1.0, true)
	draw_circle(mid, r * 0.86, Plate.GOLD, true, -1.0, true)
	for i in 10:
		Plate.draw_rivet(self, mid + Vector2.from_angle(TAU * (i + 0.5) / 10.0) * r * 0.915, 1.7)
	draw_circle(mid, r * 0.83, Color("3a240c"), true, -1.0, true)
	draw_circle(mid, r * 0.79, FACE, true, -1.0, true)
	var band := r * 0.7
	draw_arc(mid, band, FROM, way(-0.5), 32, GRASS, r * 0.12, true)
	draw_arc(mid, band, way(-0.5), way(-EARTH_LEVELS - 0.5), 24, EARTH, r * 0.12, true)
	draw_arc(mid, band, way(-EARTH_LEVELS - 0.5), TO, 48, ROCK, r * 0.12, true)
	var span := _high - _low
	var every := 2 if span <= 12 else 5 if span <= 26 else 10
	var font := HudStyle.title_font()
	for to in range(_low, _high + 1):
		var on := Vector2.from_angle(way(to))
		if to % every == 0:
			draw_line(mid + on * r * 0.77, mid + on * r * 0.62, INK, 2.0, true)
			var told := ("+%d" % to) if to > 0 else str(to).replace("-", "−")
			var wide := font.get_string_size(told, HORIZONTAL_ALIGNMENT_LEFT, -1, NUMBER_SIZE)
			draw_string(font, mid + on * r * 0.47 + Vector2(-wide.x / 2.0, 5.0), told, HORIZONTAL_ALIGNMENT_LEFT, -1, NUMBER_SIZE, RED if to == _level else INK)
		elif every == 2:
			draw_line(mid + on * r * 0.77, mid + on * r * 0.66, INK, 1.2, true)
	var needle := Vector2.from_angle(way(_at if not is_nan(_at) else float(_level)))
	var side := needle.orthogonal() * r * 0.075
	draw_colored_polygon([mid + needle * r * 0.33, mid + side, mid - needle * r * 0.15, mid - side], RED)
	Plate.draw_rivet(self, mid, r * 0.09)
