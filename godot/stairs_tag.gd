extends Control
## The tag at the end of the stairs laid out with the stairs tool, in both views: how far they go, "Down 8 levels: 12 → 4", and under it what that
## takes, or why it cannot be. main.gd says where, each frame (follow).

const FONT_SIZE := 17
const SMALL := 13
const PAD := Vector2(11.0, 7.0)
const ARROW := 9.0
## Between it and the end of the stairs, in pixels.
const OFF := 16.0
const PALE := Color("f4f1ea")
const TONES := preload("res://room_tags.gd").TONES

var _stairs := {}
var _panel := StyleBoxFlat.new()
var _over := true


func _init(panel_color: Color) -> void:
	mouse_filter = MOUSE_FILTER_IGNORE
	visible = false
	_panel.bg_color = Color(panel_color, 0.95)
	_panel.set_corner_radius_all(6)
	_panel.set_border_width_all(2)


## The stairs `room` (TerrierSim.check_stairs; empty or a room: none), their end at `at` on the screen and `half` as wide as they are; the tag stays in `inside`, beside them
## when their end is out of it.
func follow(room: Dictionary, at: Vector2, inside: Rect2, half := 0.0) -> void:
	visible = room.get("stairs", false) and at.is_finite()
	if not visible:
		_stairs = {}
		return
	if _stairs.get("label") != room.label or _stairs.get("takes") != room.takes or _stairs.get("tone") != room.tone:
		_stairs = room
		var font := get_theme_font("font", "Label")
		var wide := maxf(ARROW * 2.0 + 8.0 + font.get_string_size(room.label, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x,
			font.get_string_size(room.takes, HORIZONTAL_ALIGNMENT_LEFT, -1, SMALL).x)
		size = (Vector2(wide, FONT_SIZE + SMALL + 9.0) + 2.0 * PAD).ceil()
		queue_redraw()
	_over = room.levels > 0
	var to := at + Vector2(-size.x / 2.0, -size.y - OFF if _over else OFF)
	if to.y < inside.position.y or to.y + size.y > inside.end.y:
		to.x = at.x + half + OFF if at.x + half + OFF + size.x < inside.end.x else at.x - half - OFF - size.x
	position = to.clamp(inside.position, (inside.end - size).max(inside.position)).round()


func _draw() -> void:
	if _stairs.is_empty():
		return
	var tone: Color = TONES[_stairs.tone]
	var font := get_theme_font("font", "Label")
	_panel.border_color = tone
	draw_style_box(_panel, Rect2(Vector2.ZERO, size))
	var line := PAD.y + FONT_SIZE
	var middle := Vector2(PAD.x + ARROW, line - FONT_SIZE * 0.36)
	var up := -1.0 if _stairs.levels > 0 else 1.0
	draw_colored_polygon(PackedVector2Array([middle + Vector2(0.0, up * ARROW * 0.75), middle + Vector2(ARROW, -up * ARROW * 0.65),
		middle + Vector2(-ARROW, -up * ARROW * 0.65)]), tone)
	draw_string(font, Vector2(PAD.x + ARROW * 2.0 + 8.0, line), _stairs.label, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE, PALE)
	draw_string(font, Vector2(PAD.x, size.y - PAD.y - 3.0), _stairs.takes, HORIZONTAL_ALIGNMENT_LEFT, -1, SMALL, tone.lightened(0.35))
