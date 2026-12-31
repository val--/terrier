extends Node
## The dwarves' faces, for the HUD's list: each drawn once, in the clothes he has, by a little stage of its own (portrait.gd), one after
## the other, then kept as a picture; nothing is drawn after. `of` gives his face, null until it is.

const Portrait := preload("res://portrait.gd")
const PIXELS := 128
## Frames drawn before the picture is taken: his bones and his clothes take one to follow.
const FRAMES := 3

var _items: Dictionary
## `look_of(index) -> Dictionary`.
var _look_of: Callable
var _faces := {}
var _asked: Array[int] = []
## The one whose face is being drawn, in what he wore when it began; -1 for none.
var _drawing := -1
var _view: SubViewport
var _portrait: Portrait


func _init(items: Dictionary, look_of: Callable) -> void:
	_items = items
	_look_of = look_of


## The face of dwarf `index`, null while it is not drawn: it will be.
func of(index: int) -> Texture2D:
	if not _faces.has(index) and not _asked.has(index) and index != _drawing:
		_asked.append(index)
	return _faces.get(index)


## His looks changed: his face is drawn again, the old one shown until then. Once more when it was being drawn.
func redo(index: int) -> void:
	if (_faces.has(index) or index == _drawing) and not _asked.has(index):
		_asked.append(index)


func _process(_delta: float) -> void:
	if _drawing < 0 and not _asked.is_empty() and DisplayServer.get_name() != "headless":
		_drawing = _asked.pop_front()
		await _draw_face(_drawing)
		_drawing = -1


func _draw_face(index: int) -> void:
	if _view == null:
		_build()
	_portrait.process_mode = Node.PROCESS_MODE_INHERIT
	_portrait.dress(_look_of.call(index))
	_portrait.advance(0.1)
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	for i in FRAMES:
		await RenderingServer.frame_post_draw
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_portrait.process_mode = Node.PROCESS_MODE_DISABLED
	var image := _view.get_texture().get_image()
	if image != null:
		image.generate_mipmaps()
		_faces[index] = ImageTexture.create_from_image(image)


func _build() -> void:
	_view = SubViewport.new()
	_view.size = Vector2i(PIXELS, PIXELS)
	_view.own_world_3d = true
	_view.msaa_3d = Viewport.MSAA_4X
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	add_child(_view)
	var sky := WorldEnvironment.new()
	sky.environment = preload("res://environment.tres").duplicate()
	sky.environment.background_mode = Environment.BG_COLOR
	sky.environment.background_color = Color(0.23, 0.2, 0.18)
	sky.environment.fog_enabled = false
	sky.environment.ambient_light_sky_contribution = 0.25
	sky.environment.ambient_light_energy = 0.9
	_view.add_child(sky)
	var sun: DirectionalLight3D = preload("res://sun.tscn").instantiate()
	sun.rotation_degrees = Vector3(-30, 30, 0)
	sun.shadow_enabled = false  # so small, his hat's shadow would only hide his eyes
	_view.add_child(sun)
	_portrait = Portrait.new(_items)
	_view.add_child(_portrait)
	var camera := Camera3D.new()
	camera.fov = 26.0
	_view.add_child(camera)
	var head: Skeleton3D = _portrait.rig.skeleton
	var at := head.global_transform * head.get_bone_global_pose(head.find_bone("Head")).origin + Vector3(0.0, 0.07, 0.0)
	camera.look_at_from_position(at + Vector3(0.0, 0.06, 1.25), at)
