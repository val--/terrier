extends Control
## The level gauge of the 3D level cut, under the level line, on an opaque dark panel: the world's
## height as a narrow column, one notch per level, sky above the surface at the view centre and ground
## below it, a green line between them. A white band is the shown level, with its number on its left;
## the scale's numbers, every NUMBER_EVERY levels, are fainter and leave it room. The level line above
## says the rest in words. main.gd sets the three values; it redraws only when one changes.

const PX_PER_LEVEL := 8.0
const BAR_WIDTH := 14.0
const PAD := 8.0
## The numbers' column, left of the bar.
const NUMBERS_WIDTH := 26.0
const NUMBER_EVERY := 5
## The scale's numbers this close to the shown level's (in pixels, between their middles) are left out.
const LABEL_GAP := 13.0
const FONT_SIZE := 13
const PANEL := Color(0.08, 0.1, 0.13)
const SKY := Color(0.55, 0.72, 0.9, 0.75)
const GROUND := Color(0.42, 0.32, 0.23, 0.95)
const NOTCH := Color(0, 0, 0, 0.3)
const SURFACE := Color(0.62, 0.86, 0.45)
const MARKER := Color(1, 1, 1)
const NUMBER := Color(0.62, 0.65, 0.7)
const OUTLINE := Color(0.13, 0.17, 0.22, 0.85)

var _levels := 1
var _surface := 0
var _level := 0
## The level named 0, the meadow's.
var _zero := 0


func show_levels(levels: int, surface: int, level: int, zero: int) -> void:
	if levels == _levels and surface == _surface and level == _level and zero == _zero:
		return
	_levels = maxi(1, levels)
	_surface = surface
	_level = level
	_zero = zero
	custom_minimum_size = Vector2(_bar_x() + BAR_WIDTH + PAD, _levels * PX_PER_LEVEL + 2.0 * PAD + 8.0)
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
	for l in range(posmod(_zero, NUMBER_EVERY), _levels, NUMBER_EVERY):
		draw_rect(Rect2(x - 3, _mid(l), 3.0, 1.0), NUMBER)
	draw_rect(Rect2(x, top, BAR_WIDTH, bottom - top), OUTLINE, false, 1.0)
	if has_surface:
		draw_rect(Rect2(x - 2, ground_top - 1.0, BAR_WIDTH + 4, 2.0), SURFACE)
	# The shown level: a band over its notch.
	draw_rect(Rect2(x - 2, _y(_level + 1), BAR_WIDTH + 4, PX_PER_LEVEL), MARKER)
	draw_rect(Rect2(x - 2, _y(_level + 1), BAR_WIDTH + 4, PX_PER_LEVEL), OUTLINE, false, 1.0)

	for l in range(posmod(_zero, NUMBER_EVERY), _levels, NUMBER_EVERY):
		if absf(_mid(l) - _mid(_level)) >= LABEL_GAP:
			_number(font, l, FONT_SIZE - 2, NUMBER)
	_number(font, _level, FONT_SIZE, MARKER)


## Level `l`'s number, left of its band.
func _number(font: Font, l: int, font_size: int, color: Color) -> void:
	draw_string(font, Vector2(PAD, _mid(l) + 4.5), ("+%d" if l > _zero else "−%d" if l < _zero else "%d") % absi(l - _zero), HORIZONTAL_ALIGNMENT_RIGHT, NUMBERS_WIDTH, font_size, color)
