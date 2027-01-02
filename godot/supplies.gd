extends PanelContainer
## What the colony has, at the end of the top row: the food, in days it lasts (`TerrierSim.supplies`), the logs and the stones, all it has on the
## ground, stacked or carried. The food turns amber, then red, as it runs out. In a narrow window the food alone stays (`fit`).

const HudStyle := preload("res://hud_style.gd")
## Counted again this often (s).
const EVERY := 0.5
const ICON := 20.0
## Fewer days than this and the food is told in amber, less than one in red.
const LOW_DAYS := 2.0
const AMBER := Color("ffc13b")
const RED := Color("ff7a5c")
const LOAF := """<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
<path d="M3 14Q3 7 12 7T21 14Q21 18 18 18H6Q3 18 3 14z" fill="#d99a4e" stroke="#5a3514" stroke-width="1.4"/>
<path d="M8 9.5l2 4M12 9l2 4M16 9.8l1.6 3.4" stroke="#f7dca6" stroke-width="1.8" stroke-linecap="round"/></svg>"""
const LOG := """<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
<path d="M7 8H20Q22 12 20 16H7z" fill="#8a5a33" stroke="#3f2712" stroke-width="1.3"/>
<ellipse cx="6.5" cy="12" rx="3.4" ry="4.4" fill="#e0b77d" stroke="#3f2712" stroke-width="1.3"/>
<ellipse cx="6.5" cy="12" rx="1.4" ry="2" fill="none" stroke="#a87642"/></svg>"""
const STONE := """<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
<path d="M3 17L6 9 12 5.5 19 8.5 21.5 16 17 19.5H6z" fill="#9aa3ad" stroke="#2f353c" stroke-width="1.4"/>
<path d="M6 9l6 3 7-3.5M12 12l-1 7" stroke="#5f6972" stroke-width="1.2" fill="none"/></svg>"""

## By kind, its part of the row: the icon and the text, one tooltip for both.
var parts := {}
var _shown := {}
var _left := 0.0


func _init() -> void:
	add_theme_stylebox_override("panel", HudStyle.panel(Vector2(8.0, 3.0)))
	mouse_filter = Control.MOUSE_FILTER_STOP
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(row)
	for one: Array in [["ration", LOAF], ["log", LOG], ["stone", STONE]]:
		var image := Image.new()
		image.load_svg_from_string(one[1], 2.0)
		image.generate_mipmaps()
		var icon := TextureRect.new()
		icon.texture = ImageTexture.create_from_image(image)
		icon.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.custom_minimum_size = Vector2.ONE * ICON
		icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var text := Label.new()
		text.add_theme_font_size_override("font_size", 14)
		text.add_theme_color_override("font_color", HudStyle.PALE)
		text.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var part := HBoxContainer.new()
		part.add_theme_constant_override("separation", 5)
		part.mouse_filter = Control.MOUSE_FILTER_PASS
		part.add_child(icon)
		part.add_child(text)
		row.add_child(part)
		parts[one[0]] = part


## What the food's label says of `rations` that last `days`.
static func food_text(rations: int, days: float) -> String:
	if rations == 0:
		return "no food left"
	return "%d · %s" % [rations, "under a day" if days < 1.0 else "1 day" if days < 2.0 else "%d days" % int(days)]


func follow(sim: TerrierSim, real: float) -> void:
	_left -= real
	if _left > 0.0 and not _shown.is_empty():
		return
	_left = EVERY
	var now := sim.supplies()
	if now == _shown:
		return
	_shown = now
	var food: Label = parts.ration.get_child(1)
	food.text = food_text(now.ration, now.days)
	food.add_theme_color_override("font_color", RED if now.days < 1.0 else AMBER if now.days < LOW_DAYS else HudStyle.PALE)
	parts.ration.tooltip_text = "Food: %d rations for %d dwarves. With no other work, they pick berries until there are %d." % [now.ration, now.eaters, now.stored]
	for kind: String in ["log", "stone"]:
		parts[kind].get_child(1).text = str(now[kind])
		parts[kind].tooltip_text = "%ss: %d, lying about, in the stockpile and carried" % [kind.capitalize(), now[kind]]


## All of it in `width` pixels, else the food alone. With the needs off (the shots) there is no food to tell.
func fit(width: float) -> void:
	parts.ration.visible = _shown.get("eats", true)
	for whole in [true, false]:
		parts.log.visible = whole or not parts.ration.visible
		parts.stone.visible = parts.log.visible
		reset_size()
		if size.x <= width:
			return
