extends PanelContainer
## The hour, at the top left: the sun or the moon on its way over a small sky of the hour's colour, and what moment of the day it is. The
## tooltip has the hour itself.

const HudStyle := preload("res://hud_style.gd")
const Daylight := preload("res://daylight.gd")
const Plate := preload("res://plate.gd")
const SUN := Color("ffd75a")
const MOON := Color("e6ecff")
## The moments, by the hour each starts at.
const MOMENTS := [[0.0, "Night"], [5.0, "Dawn"], [8.0, "Morning"], [11.5, "Noon"], [13.5, "Afternoon"], [18.0, "Evening"], [20.6, "Night"]]
const WINDOW := Vector2(44.0, 20.0)

var _hour := 12.0
var _told := []
var _name := Label.new()
var _sky := Control.new()


func _init() -> void:
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(6.0, 3.0)))
	mouse_filter = Control.MOUSE_FILTER_STOP
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 7)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(row)
	_sky.custom_minimum_size = WINDOW
	_sky.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_sky.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_sky.draw.connect(_draw_sky)
	row.add_child(_sky)
	_name.add_theme_font_size_override("font_size", 14)
	_name.add_theme_color_override("font_color", HudStyle.PALE)
	_name.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(_name)


static func moment(hour: float) -> String:
	var found := ""
	for one: Array in MOMENTS:
		if hour >= one[0]:
			found = one[1]
	return found


func follow(day: int, hour: float) -> void:
	var minutes := int(hour * 60.0)
	var told := [day, minutes / 2]  # the sun moves by less than a pixel in between
	if told == _told:
		return
	_told = told
	_hour = hour
	_name.text = "Day %d · %s" % [day, moment(hour)]
	tooltip_text = "Day %d, %02d:%02d. Nights are dark: the dwarves light their lamps." % [day, minutes / 60, minutes / 10 % 6 * 10]
	_sky.queue_redraw()


func _draw_sky() -> void:
	var now := Daylight.at(_hour)
	var sky: Color = now[5]
	_sky.draw_rect(Rect2(Vector2.ZERO, WINDOW), sky.lerp(Color("5c9bd6"), 0.55 if _hour > 8.0 and _hour < 17.5 else 0.15))
	var by_day := _hour > Daylight.RISE and _hour < Daylight.SET
	var night := 24.0 - Daylight.SET + Daylight.RISE
	var gone := (_hour - Daylight.RISE) / (Daylight.SET - Daylight.RISE) if by_day else fposmod(_hour - Daylight.SET, 24.0) / night
	var at := Vector2(lerpf(5.0, WINDOW.x - 5.0, gone), WINDOW.y - 3.0 - 10.0 * sin(gone * PI))
	if by_day:
		_sky.draw_circle(at, 6.5, Color(SUN, 0.35), true, -1.0, true)
		_sky.draw_circle(at, 4.5, SUN, true, -1.0, true)
	else:
		for star: Vector2 in [Vector2(6, 5), Vector2(15, 11), Vector2(24, 4), Vector2(33, 9), Vector2(39, 4)]:
			if star.distance_to(at) > 7.0:
				_sky.draw_circle(star, 0.8, Color(MOON, 0.8), true, -1.0, true)
		_sky.draw_circle(at, 4.5, MOON, true, -1.0, true)
		_sky.draw_circle(at + Vector2(2.2, -1.2), 3.7, sky, true, -1.0, true)
	_sky.draw_rect(Rect2(0.0, WINDOW.y - 3.0, WINDOW.x, 3.0), Color("2c3a22").lerp(Color("4f7a35"), clampf(now[5].v, 0.0, 1.0)))
	_sky.draw_rect(Rect2(Vector2.ZERO, WINDOW), Plate.GOLD, false, 1.5)
