extends Control
## The level gauge of the 3D level cut (cut styles A and B), under the level line, on an opaque
## dark panel: the world's height as a column, one notch per level and a number every NUMBER_EVERY
## levels on its left, sky above the surface at the view centre and ground below it; on its right
## a pointer to the shown level ("level N") and one to the surface level ("surface"). Close
## together the two labels are pushed apart in their order (the higher one above); on the same
## level they become one ("level N = surface"), so they never overlap or swap. main.gd sets the
## three values; it redraws only when one changes.

const PX_PER_LEVEL := 8.0
const BAR_WIDTH := 14.0
const PAD := 8.0
## The numbers' column, left of the bar.
const NUMBERS_WIDTH := 20.0
const NUMBER_EVERY := 5
## Labels closer than this (in pixels, between their middles) are pushed apart.
const LABEL_GAP := 15.0
const FONT_SIZE := 13
const PANEL := Color(0.08, 0.1, 0.13)
const SKY := Color(0.55, 0.72, 0.9, 0.75)
const GROUND := Color(0.42, 0.32, 0.23, 0.95)
const NOTCH := Color(0, 0, 0, 0.3)
const SURFACE := Color(0.62, 0.86, 0.45)
const MARKER := Color(1, 1, 1)
const NUMBER := Color(0.85, 0.87, 0.9)
const OUTLINE := Color(0.13, 0.17, 0.22, 0.85)

var _levels := 1
var _surface := 0
var _level := 0


func show_levels(levels: int, surface: int, level: int) -> void:
	if levels == _levels and surface == _surface and level == _level:
		return
	_levels = maxi(1, levels)
	_surface = surface
	_level = level
	custom_minimum_size = Vector2(_bar_x() + BAR_WIDTH + 140.0, _levels * PX_PER_LEVEL + 2.0 * PAD + 8.0)
	size = custom_minimum_size
	queue_redraw()


func _bar_x() -> float:
	return PAD + NUMBERS_WIDTH + 4.0


## Top of level `l`'s band, in local pixels (level 0 at the bottom).
func _y(l: float) -> float:
	return PAD + 4.0 + (_levels - l) * PX_PER_LEVEL


## The middle of level `l`'s band.
func _mid(l: int) -> float:
	return _y(l + 0.5)


func _draw() -> void:
	# Shapes first (rectangles, the axis-aligned lines as thin ones), then all the text: few state
	# changes, so few 2D draw calls.
	var font := get_theme_default_font()
	var panel := StyleBoxFlat.new()
	panel.bg_color = PANEL
	panel.set_corner_radius_all(6)
	draw_style_box(panel, Rect2(Vector2.ZERO, size))
	var x := _bar_x()
	var top := _y(_levels)
	var bottom := _y(0)
	var has_surface := _surface >= 0
	var ground_top := _y(clampi(_surface, 0, _levels)) if has_surface else top
	draw_rect(Rect2(x, top, BAR_WIDTH, ground_top - top), SKY)
	draw_rect(Rect2(x, ground_top, BAR_WIDTH, bottom - ground_top), GROUND)
	for l in range(1, _levels):
		draw_rect(Rect2(x, _y(l), BAR_WIDTH, 1.0), NOTCH)
	for l in range(0, _levels, NUMBER_EVERY):
		draw_rect(Rect2(x - 3, _mid(l), 3.0, 1.0), NUMBER)
	draw_rect(Rect2(x, top, BAR_WIDTH, bottom - top), OUTLINE, false, 1.0)
	if has_surface:
		draw_rect(Rect2(x - 2, ground_top - 1.0, BAR_WIDTH + 4, 2.0), SURFACE)
	# The shown level: a band over its notch.
	draw_rect(Rect2(x - 2, _y(_level + 1), BAR_WIDTH + 4, PX_PER_LEVEL), MARKER)
	draw_rect(Rect2(x - 2, _y(_level + 1), BAR_WIDTH + 4, PX_PER_LEVEL), OUTLINE, false, 1.0)

	var labels := [{at = _mid(_level), text = "level %d" % _level, color = MARKER}]
	if has_surface and _surface == _level:
		labels[0].text = "level %d = surface" % _level
	elif has_surface and _surface < _levels:
		labels.append({at = _mid(_surface), text = "surface", color = SURFACE})
	if labels.size() == 2:
		labels.sort_custom(func(a, b): return a.at < b.at)  # the higher one first
		var gap: float = labels[1].at - labels[0].at
		if gap < LABEL_GAP:
			var middle: float = (labels[0].at + labels[1].at) / 2.0
			labels[0].y = middle - LABEL_GAP / 2.0
			labels[1].y = middle + LABEL_GAP / 2.0
	var lx := x + BAR_WIDTH + 14.0
	for label in labels:
		# A pointer from the band to the label.
		draw_line(Vector2(x + BAR_WIDTH + 2, label.at), Vector2(lx - 3, label.get("y", label.at)),
			label.color, 1.5)
	for l in range(0, _levels, NUMBER_EVERY):
		draw_string(font, Vector2(PAD, _mid(l) + 4.5), str(l), HORIZONTAL_ALIGNMENT_RIGHT,
			NUMBERS_WIDTH, FONT_SIZE - 2, NUMBER)
	for label in labels:
		var y: float = label.get("y", label.at)
		draw_string(font, Vector2(lx, y + 4.5), label.text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, label.color)
