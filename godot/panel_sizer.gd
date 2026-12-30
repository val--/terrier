extends Control
## The edges of a panel on the right of the window (the mini-map, the side view) that are pulled to size it: its left one, its bottom one,
## and both by the corner, marked with three gold strokes. They light under the pointer. It lies over the panel's edges only: the rest of it
## is the panel's.

## Pulled `by` pixels since the press: x wider, y taller, 0 along an edge that is not held.
signal pulled(by: Vector2)
signal pressed
signal let_go
## Double-clicked: back to its own size.
signal reset

const Plate := preload("res://plate.gd")
## How far an edge is held from, out of the panel and into it, and the corner along both.
const OUT := 5.0
const IN := 6.0
const CORNER := 22.0

var _panel: Control
## The edges held or pointed at: x the left, y the bottom.
var _on := Vector2.ZERO
var _from := Vector2.INF


func _init(panel: Control) -> void:
	_panel = panel
	tooltip_text = "Drag: resize   Double-click: back to normal"
	mouse_exited.connect(func():
		if _from == Vector2.INF:
			_light(Vector2.ZERO))


## Over the panel as it is now.
func follow() -> void:
	visible = _panel.is_visible_in_tree()
	if not visible:
		_from = Vector2.INF
		return
	var over := _panel.get_rect().grow_individual(OUT, 0.0, 0.0, OUT)
	if over != get_rect():
		position = over.position
		size = over.size
		queue_redraw()


## The edges at `at`.
func edges(at: Vector2) -> Vector2:
	var left := at.x < OUT + IN
	var bottom := at.y > size.y - OUT - IN
	if left and at.y > size.y - OUT - CORNER or bottom and at.x < OUT + CORNER:
		return Vector2.ONE
	return Vector2(float(left), float(bottom))


func _has_point(at: Vector2) -> bool:
	return Rect2(Vector2.ZERO, size).has_point(at) and edges(at) != Vector2.ZERO


func _light(on: Vector2) -> void:
	if on == _on:
		return
	_on = on
	mouse_default_cursor_shape = CURSOR_BDIAGSIZE if on == Vector2.ONE else CURSOR_HSIZE if on.x > 0.0 else CURSOR_VSIZE
	queue_redraw()


func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion:
		if _from == Vector2.INF:
			_light(edges(event.position))
		else:
			var by: Vector2 = event.global_position - _from
			pulled.emit(Vector2(-by.x, by.y) * _on)
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed:
			_light(edges(event.position))
			if event.double_click:
				_from = Vector2.INF
				reset.emit()
			else:
				_from = event.global_position
				pressed.emit()
		elif _from != Vector2.INF:
			_from = Vector2.INF
			let_go.emit()
	accept_event()  # nothing under it


func _draw() -> void:
	var at := Vector2(OUT, size.y - OUT)  # the panel's corner
	var color := Plate.LIGHT
	if _on.x > 0.0:
		draw_line(Vector2(at.x + 1.0, 9.0), at + Vector2(1.0, -9.0), color, 3.0)
	if _on.y > 0.0:
		draw_line(at + Vector2(9.0, -1.0), Vector2(size.x - 9.0, at.y - 1.0), color, 3.0)
	for i in 3:
		var far := 12.0 + 5.0 * i
		var ends := [at + Vector2(5.0, -far), at + Vector2(far, -5.0)]
		draw_line(ends[0], ends[1], Color(0, 0, 0, 0.7), 4.0, true)
		draw_line(ends[0], ends[1], color if _on == Vector2.ONE else Plate.GOLD, 1.8, true)
