extends RefCounted
## The one look of the HUD's panels, over the 3D view: dark, rounded, with a thin pale edge.

const BACK := Color(0.08, 0.1, 0.13)
const PALE := Color("f4f1ea")
const MUTED := Color(0.66, 0.69, 0.74)
const EDGE := Color(0.96, 0.95, 0.92, 0.2)
const RADIUS := 8


static func panel(margin := Vector2(10.0, 5.0), alpha := 1.0) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(BACK, alpha)
	box.border_color = EDGE
	box.set_border_width_all(1)
	box.set_corner_radius_all(RADIUS)
	box.content_margin_left = margin.x
	box.content_margin_right = margin.x
	box.content_margin_top = margin.y
	box.content_margin_bottom = margin.y
	return box
