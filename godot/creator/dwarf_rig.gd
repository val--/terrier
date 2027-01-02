extends Node3D
## One dwarf in the character creator: a base body from the catalogue (catalogue.gd) with pieces
## put on it, recoloured per zone (tint.gdshader), posed on any frame of any clip. The node's
## origin is at the feet; the dwarf faces +Z, as in the game (dwarf_view.gd).
##
## - Rigid pieces hang on a BoneAttachment3D of their bone. Their GLB is in metres, Y up, facing
##   +Z, origin at that bone's joint at bind pose; the sidecar's offset is applied on top.
## - Skinned pieces: their skinned meshes move onto the base's Skeleton3D (`skeleton` path and a
##   Skin bound by bone name), so the base's clips drive them like the body. They must be fitted
##   to that skeleton's rest: a bone missing or a joint more than REST_TOLERANCE away is an error.
## - A base with a `face` rig gets a face layer (face_layer.gd) over its clips: expressions,
##   blinks and talk.
## - A base with `regions` can stop drawing body regions (`set_covered`): the parts under pieces
##   that cover them, so the body does not poke through. A piece with `regions` (hair: hair_top,
##   hair_sides...) stops drawing its own the same way, under the headwear covering them.

const TINT := preload("res://creator/tint.gdshader")
const FaceLayer := preload("res://creator/face_layer.gd")
const Joined := preload("res://creator/joined.gd")
const Catalogue := preload("res://creator/catalogue.gd")
## Model units (Tripo's GLB is about 1 unit tall): rest joints of a skinned piece's skeleton must
## be this close to the base's.
const REST_TOLERANCE := 1e-3
const CHANNEL_INDEX := {"r": 0, "g": 1, "b": 2}

## Set before `build` by the game, whose dwarves play the clips (shared by every rig) as loops.
var in_game := false
var base: Dictionary
## The base's clip facts (dwarf_clips.json format): height_m, climb root paths, ground speeds.
var clips: Dictionary
var height := 1.0
var model: Node3D
var skeleton: Skeleton3D
var player: AnimationPlayer
var feet: SkeletonModifier3D
## The face layer (face_layer.gd), null on a base without a face rig.
var face: FaceLayer
## Problems met while building or putting pieces on (also pushed as warnings).
var errors := PackedStringArray()

var _dig_tool: Node3D
## Skeleton space -> this node's space.
var _skel_to_rig := Transform3D.IDENTITY
## Slot -> nodes added for its piece.
var _slot_nodes := {}
var _piece_middle := {}  # slot -> its middle in its own axes (`piece_at`)
## Slot -> the id of the piece worn there.
var _worn := {}
## Owner ("base" or a slot) -> zone id -> [[ShaderMaterial, channel letter]].
var _zones := {}
## Mean colour cache: "<texture path>|<mask path>|<channel>" -> Color.
static var _means := {}
## The base body's tint materials (they draw its regions).
var _base_materials: Array[ShaderMaterial] = []
## Slot -> {materials: [ShaderMaterial], ids: {region name: id}} for worn pieces with regions.
var _piece_regions := {}


## Loads the base `b` (a catalogue base). False, with `errors`, if it cannot be used.
func build(b: Dictionary) -> bool:
	base = b
	var c: Variant = JSON.parse_string(FileAccess.get_file_as_string(b.clips))
	if not c is Dictionary or not c.has("height_m"):
		return _fail("%s: clips file %s has no height_m" % [b.path, b.clips])
	clips = c
	height = c.height_m
	model = (load(b.model) as PackedScene).instantiate()
	var skels := model.find_children("*", "Skeleton3D", true, false)
	if skels.size() != 1:
		return _fail("%s: expected one Skeleton3D, found %d" % [b.model, skels.size()])
	skeleton = skels[0]
	player = model.find_children("*", "AnimationPlayer", true, false).front()
	if player == null:
		return _fail("%s: no AnimationPlayer" % b.model)
	var bodies := skeleton.find_children("*", "MeshInstance3D", true, false).filter(
		func(m): return m.skin != null)
	if bodies.is_empty():
		return _fail("%s: no skinned mesh" % b.model)
	var rest := AABB()
	for i in bodies.size():
		rest = bodies[i].get_aabb() if i == 0 else rest.merge(bodies[i].get_aabb())
	var s := height / rest.size.y
	model.scale = Vector3.ONE * s
	model.position.y = -rest.position.y * s
	model.rotation.y = Catalogue.FACINGS[b.facing]
	add_child(model)
	_skel_to_rig = Transform3D.IDENTITY
	var n: Node = skeleton
	while n != self:
		_skel_to_rig = (n as Node3D).transform * _skel_to_rig
		n = n.get_parent()
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	for anim in player.get_animation_list():
		if not in_game:
			player.get_animation(anim).loop_mode = Animation.LOOP_NONE  # posed by seek, time wrapped outside
	if b.dig_tool != "":
		_dig_tool = model.find_child(b.dig_tool, true, false)
		if _dig_tool == null:
			return _fail("%s: dig_tool %s not found in %s" % [b.path, b.dig_tool, b.model])
		_dig_tool.visible = false
	for bone in b.hands:
		if skeleton.find_bone(bone) < 0:
			return _fail("%s: hand bone %s not in the skeleton" % [b.path, bone])
	feet = FootPlacement.new()
	feet.ground = func(_x: float, _z: float, _near: float) -> float: return 0.0
	skeleton.add_child(feet)
	if b.face != "":
		var data: Variant = JSON.parse_string(FileAccess.get_file_as_string(b.face))
		face = FaceLayer.new()
		face.name = "Face"
		skeleton.add_child(face)  # after the feet: modifiers run in child order
		if not data is Dictionary or not face.setup(skeleton, data):
			errors.append_array(face.errors if not face.errors.is_empty() else PackedStringArray(["%s: face %s does not parse" % [b.path, b.face]]))
			face.queue_free()
			face = null
	var mask: Texture2D = load(b.mask) if b.mask != "" else null
	_zones["base"] = {}
	for mi in bodies:
		for i in (mi as MeshInstance3D).get_surface_override_material_count():
			_base_materials.append(_tint_surface("base", mi, i, b.colours, mask))
	if not b.regions.is_empty():
		var pick := Vector3.ZERO
		pick[CHANNEL_INDEX[b.regions.channel]] = 1.0
		for m in _base_materials:
			m.set_shader_parameter("region_map", load(b.regions.map))
			m.set_shader_parameter("region_pick", pick)
	return errors.is_empty()


## Stops drawing the regions named in `names`, on the body (region names of base.json) and on
## every worn piece with regions (its own region names); [] draws everything. Names a base or a
## piece does not have are ignored: one without regions draws all.
func set_covered(names: Array) -> void:
	for m in _base_materials:
		m.set_shader_parameter("hidden_regions", _bits(base.regions.get("ids", {}), names))
	for slot in _piece_regions:
		var bits := _bits(_piece_regions[slot].ids, names)
		for m in _piece_regions[slot].materials:
			m.set_shader_parameter("hidden_regions", bits)


func _bits(ids: Dictionary, names: Array) -> int:
	var bits := 0
	for name in names:
		var id: int = ids.get(name, 0)
		if id > 0:
			bits |= 1 << id
	return bits


## The region bits `slot`'s piece is drawn without (set_covered), for checks; 0 without regions.
func covered_bits_of(slot: String) -> int:
	if not _piece_regions.has(slot):
		return 0
	return _piece_regions[slot].materials[0].get_shader_parameter("hidden_regions")


## A worn piece's region ids (name -> id), {} without regions.
func region_ids_of(slot: String) -> Dictionary:
	return _piece_regions.get(slot, {}).get("ids", {})


## The region bits the body is drawn without (set_covered), for checks.
func covered_bits() -> int:
	var v: Variant = _base_materials[0].get_shader_parameter("hidden_regions") if not _base_materials.is_empty() else null
	return v if v != null else 0


## Clip names in the base's AnimationPlayer, the game's order first.
func clip_names() -> Array:
	var order := ["idle", "walk", "run", "dig", "climb_up", "climb_down", "ramp_up", "ramp_down"]
	var names := Array(player.get_animation_list()).filter(func(a): return a != "RESET")
	names.sort_custom(func(a, b):
		var ia := order.find(a)
		var ib := order.find(b)
		if ia < 0 and ib < 0:
			return a < b
		return ia >= 0 and (ib < 0 or ia < ib))
	return names


func clip_length(clip: String) -> float:
	return player.get_animation(clip).length


## Shows frame `time` (seconds) of `clip`, now.
func pose(clip: String, time: float) -> void:
	if player.assigned_animation != clip:
		player.play(clip)
	player.seek(clampf(time, 0.0, clip_length(clip)), true)
	if _dig_tool != null:
		_dig_tool.visible = clip == "dig"


## World positions of the base's hand points (`hands` in base.json).
func hand_points() -> Array:
	var out := []
	for bone in base.hands:
		out.append(skeleton.global_transform * skeleton.get_bone_global_pose(skeleton.find_bone(bone)).origin)
	return out


## Puts piece `p` (a catalogue piece; {} for none) in `slot`. False, with `errors`, if the piece
## does not fit this base's skeleton (it is then left off).
func equip(slot: String, p: Dictionary) -> bool:
	for node in _slot_nodes.get(slot, []):
		skeleton.remove_child(node)  # gone at once, for whoever looks at the meshes next
		node.queue_free()
	_slot_nodes.erase(slot)
	_piece_middle.erase(slot)
	_worn.erase(slot)
	_zones.erase(slot)
	_piece_regions.erase(slot)
	if p.is_empty():
		return true
	var before := errors.size()
	var nodes := _add_rigid(p) if p.mode == "rigid" else _add_skinned(p)
	if errors.size() > before:
		for node in nodes:
			skeleton.remove_child(node)
			node.queue_free()
		_zones.erase(slot)
		_piece_regions.erase(slot)
		return false
	_slot_nodes[slot] = nodes
	_worn[slot] = p.id
	return true


## The id of the piece worn in `slot`, "" for none.
func worn(slot: String) -> String:
	return _worn.get(slot, "")


## Where the middle of the rigid piece in `slot` is, in the world; null without one.
func piece_at(slot: String) -> Variant:
	var nodes: Array = _slot_nodes.get(slot, [])
	if nodes.is_empty() or not nodes[0] is BoneAttachment3D:
		return null
	var piece: Node3D = nodes[0].get_child(0)
	if not _piece_middle.has(slot):
		var mesh: MeshInstance3D = piece.find_children("*", "MeshInstance3D", true, false)[0]
		_piece_middle[slot] = piece.global_transform.affine_inverse() * mesh.global_transform * mesh.get_aabb().get_center()
	return piece.global_transform * (_piece_middle[slot] as Vector3)


## How the bone that holds the rigid piece in `slot` is turned from how it stands at rest, in the world, as it is drawn: gestures.gd
## bends the bones over the clip, which `bone_turn` does not see. Null without one.
func piece_turn(slot: String) -> Variant:
	var nodes: Array = _slot_nodes.get(slot, [])
	if nodes.is_empty() or not nodes[0] is BoneAttachment3D:
		return null
	var holder: BoneAttachment3D = nodes[0]
	return _turned(holder.transform.basis, skeleton.find_bone(holder.bone_name))


## The same of any bone, as the clip has it.
func bone_turn(bone_name: String) -> Basis:
	var bone := skeleton.find_bone(bone_name)
	return _turned(skeleton.get_bone_global_pose(bone).basis, bone)


func _turned(pose: Basis, bone: int) -> Basis:
	var to: Basis = skeleton.global_basis.orthonormalized()
	return to * (pose.orthonormalized() * skeleton.get_bone_global_rest(bone).basis.orthonormalized().inverse()) * to.inverse()


func set_slot_visible(slot: String, on: bool) -> void:
	for node in _slot_nodes.get(slot, []):
		node.visible = on


## A copy of the rigid piece in `slot`, laid upright as worn at bind pose, its middle over the origin and
## its lowest point on it, in this node's axes and scale; null without one.
func laid_down(slot: String) -> Node3D:
	var nodes: Array = _slot_nodes.get(slot, [])
	if nodes.is_empty() or not nodes[0] is BoneAttachment3D:
		return null
	var att: BoneAttachment3D = nodes[0]
	var inst: Node3D = att.get_child(0)
	var copy: Node3D = inst.duplicate()
	copy.transform = _skel_to_rig * skeleton.get_bone_global_rest(skeleton.find_bone(att.bone_name)) * inst.transform
	var box := AABB()
	for mesh: MeshInstance3D in copy.find_children("*", "MeshInstance3D", true, false):
		var at := mesh.transform
		var n: Node = mesh
		while n != copy:
			n = n.get_parent()
			at = (n as Node3D).transform * at
		var part := at * mesh.get_aabb()
		box = part if not box.has_volume() else box.merge(part)
	copy.position -= Vector3(box.get_center().x, box.position.y, box.get_center().z)
	return copy


## Sets zone `zone` of `owner` ("base" or a slot) to colour `c`, or back to the original if null.
func set_colour(owner: String, zone: String, c: Variant) -> void:
	for entry in _zones.get(owner, {}).get(zone, []):
		var m: ShaderMaterial = entry[0]
		var ch: String = entry[1]
		if entry.size() > 2:
			_set_part_colour(m, entry[2], c)
			continue
		var on: Vector3 = m.get_shader_parameter("zone_on")
		on[CHANNEL_INDEX[ch]] = 0.0 if c == null else 1.0
		m.set_shader_parameter("zone_on", on)
		if c != null:
			m.set_shader_parameter("colour_" + ch, c)


## The same of part `part` of a joined piece (`_tint_joined`).
func _set_part_colour(m: ShaderMaterial, part: int, c: Variant) -> void:
	var look: PackedVector2Array = m.get_shader_parameter("part_look")
	look[part].x = 0.0 if c == null else 1.0
	m.set_shader_parameter("part_look", look)
	if c != null:
		var colours: PackedColorArray = m.get_shader_parameter("part_colour")
		colours[part] = c
		m.set_shader_parameter("part_colour", colours)


func _add_rigid(p: Dictionary) -> Array:
	var bi := skeleton.find_bone(p.bone)
	if bi < 0:
		_error("%s: bone %s is not in base %s" % [p.path, p.bone, base.id])
		return []
	var inst: Node3D = (load(p.model) as PackedScene).instantiate()
	var att := BoneAttachment3D.new()
	att.name = "Slot_" + p.slot
	att.bone_name = p.bone
	skeleton.add_child(att)
	# Rigid space: metres, this node's axes, origin at the joint at bind pose; then the offset.
	var rest := skeleton.get_bone_global_rest(bi)
	var offset: Transform3D = p.base_offsets.get(base.id, p.offset)
	var placed := Transform3D(Basis(), _skel_to_rig * rest.origin) * offset
	inst.transform = rest.affine_inverse() * _skel_to_rig.affine_inverse() * placed
	att.add_child(inst)
	_tint_piece(p, inst)
	return [att]


func _add_skinned(p: Dictionary) -> Array:
	var scene: Node = (load(p.model) as PackedScene).instantiate()
	var skels := scene.find_children("*", "Skeleton3D", true, false)
	var meshes := scene.find_children("*", "MeshInstance3D", true, false).filter(func(m): return m.skin != null)
	if skels.size() != 1 or meshes.is_empty():
		_error("%s: a skinned piece needs one skeleton and a skinned mesh (found %d, %d)" % [p.model, skels.size(), meshes.size()])
		scene.free()
		return []
	var src: Skeleton3D = skels[0]
	var out := []
	for mi: MeshInstance3D in meshes:
		var skin := Skin.new()
		for i in mi.skin.get_bind_count():
			var bone := mi.skin.get_bind_name(i)
			if bone == "":
				bone = src.get_bone_name(mi.skin.get_bind_bone(i))
			var bi := skeleton.find_bone(bone)
			if bi < 0:
				_error("%s: bone %s is not in base %s" % [p.model, bone, base.id])
				continue
			var off := src.get_bone_global_rest(src.find_bone(bone)).origin.distance_to(skeleton.get_bone_global_rest(bi).origin)
			if off > REST_TOLERANCE:
				_error("%s: joint %s is %.4f units off base %s's rest: fitted to another skeleton" % [p.model, bone, off, base.id])
			skin.add_named_bind(bone, mi.skin.get_bind_pose(i))
		var rel := Transform3D.IDENTITY
		var n: Node = mi
		while n != src:
			rel = (n as Node3D).transform * rel
			n = n.get_parent()
		mi.get_parent().remove_child(mi)
		mi.owner = null
		mi.name = "Slot_%s_%s" % [p.slot, mi.name]
		mi.skin = _shared_skin(skin)
		skeleton.add_child(mi)
		mi.transform = rel
		mi.skeleton = NodePath("..")
		out.append(mi)
	scene.free()
	for mi in out:
		_tint_piece(p, mi)
	return out


## The skin of a mesh he already wears when it binds the same bones in the same way, else `skin`: Godot works out every bone again for each skin
## of a skeleton, every frame.
func _shared_skin(skin: Skin) -> Skin:
	for worn in skeleton.find_children("*", "MeshInstance3D", false, false):
		var other: Skin = worn.skin
		if other != null and other.get_bind_count() == skin.get_bind_count() and range(skin.get_bind_count()).all(func(i: int) -> bool:
				return other.get_bind_name(i) == skin.get_bind_name(i) and other.get_bind_pose(i).is_equal_approx(skin.get_bind_pose(i))):
			return other
	return skin


## How much of its texture's own hues a hat keeps under its colour (tint.gdshader): its paint is even.
const PAINT_HUE := 0.15


## Turns every surface of a piece's meshes into tint.gdshader materials, by zone.
func _tint_piece(p: Dictionary, root: Node) -> void:
	if not _zones.has(p.slot):
		_zones[p.slot] = {}
	var mask: Texture2D = load(p.mask) if p.mask != "" else null
	var meshes := root.find_children("*", "MeshInstance3D", true, false)
	if root is MeshInstance3D:
		meshes.append(root)
	var used := {}
	var materials := []
	for mi: MeshInstance3D in meshes:
		var joined: ArrayMesh = Joined.of(mi) if mask == null and p.get("regions", {}).is_empty() else null
		if joined != null:
			_tint_joined(p, mi, joined, used)
			continue
		for i in mi.get_surface_override_material_count():
			var zones: Array = p.colours
			if mask == null:
				var name := _material_name(mi, i)
				zones = zones.filter(func(z): return z.material == "" or z.material == name)
			for z in zones:
				used[z.id] = true
			materials.append(_tint_surface(p.slot, mi, i, zones, mask))
	var regions: Dictionary = p.get("regions", {})
	if not regions.is_empty() and not materials.is_empty():
		var pick := Vector3.ZERO
		pick[CHANNEL_INDEX[regions.channel]] = 1.0
		for m in materials:
			m.set_shader_parameter("region_map", load(regions.map))
			m.set_shader_parameter("region_pick", pick)
		# Skinned pieces come here once per mesh: gather them all.
		if not _piece_regions.has(p.slot):
			_piece_regions[p.slot] = {"materials": [], "ids": regions.ids}
		_piece_regions[p.slot].materials.append_array(materials)
	for z in p.colours:
		if not used.has(z.id):
			_error("%s: colour zone %s matches no surface (material %s)" % [p.path, z.id, z.material])


## Gives `mi` its mesh `joined` (joined.gd) and one tint material for all its parts; `used` gets the zones they take.
func _tint_joined(p: Dictionary, mi: MeshInstance3D, joined: ArrayMesh, used: Dictionary) -> void:
	var m := ShaderMaterial.new()
	m.shader = TINT
	var plain := PackedColorArray()
	var look := PackedVector2Array()
	plain.resize(Joined.MOST)
	look.resize(Joined.MOST)
	for i in mi.mesh.get_surface_count():
		var src: BaseMaterial3D = mi.get_active_material(i)
		plain[i] = src.albedo_color
		look[i] = Vector2(0.0, src.roughness)
		for z in p.colours:
			if z.material == "" or z.material == src.resource_name:
				used[z.id] = true
				_zones[p.slot].get_or_add(z.id, []).append([m, "r", i])
	m.set_shader_parameter("parts", true)
	m.set_shader_parameter("part_color", plain)
	m.set_shader_parameter("part_colour", plain.duplicate())
	m.set_shader_parameter("part_look", look)
	mi.mesh = joined
	mi.set_surface_override_material(0, m)


## Replaces surface `i` of `mi` with a tint material for `zones` (with a mask: by channel; without,
## the one zone covering the surface, on channel r); returns it.
func _tint_surface(owner: String, mi: MeshInstance3D, i: int, zones: Array, mask: Texture2D) -> ShaderMaterial:
	var src := mi.get_active_material(i)
	var m := ShaderMaterial.new()
	m.shader = TINT
	var tex: Texture2D = null
	var albedo := Color.WHITE
	if src is BaseMaterial3D:
		tex = src.albedo_texture
		albedo = src.albedo_color
		m.set_shader_parameter("roughness", src.roughness)
	if tex != null:
		m.set_shader_parameter("albedo_tex", tex)
	m.set_shader_parameter("albedo_color", albedo)
	m.set_shader_parameter("use_mask", mask != null)
	if mask != null:
		m.set_shader_parameter("zone_mask", mask)
	m.set_shader_parameter("own_hue", PAINT_HUE if owner == "headwear" else 1.0)
	m.set_shader_parameter("zone_on", Vector3.ZERO)
	var skin := Vector3.ZERO
	for z in zones:
		var ch: String = z.channel if mask != null else "r"
		if z.shared == "skin":
			skin[CHANNEL_INDEX[ch]] = 1.0
		var ref := albedo
		if tex != null:
			ref = _mean_colour(tex, mask, ch) * albedo
		m.set_shader_parameter("ref_" + ch, ref)
		if not _zones[owner].has(z.id):
			_zones[owner][z.id] = []
		_zones[owner][z.id].append([m, ch])
	m.set_shader_parameter("skin", skin)
	mi.set_surface_override_material(i, m)
	return m


## The zone references worked out so far ("<texture>|<mask>|<channel>" -> sRGB colour).
func reference_colours() -> Dictionary:
	return _means.duplicate()


func _material_name(mi: MeshInstance3D, i: int) -> String:
	var m := mi.get_active_material(i)
	return m.resource_name if m != null else ""


## The texture's mean colour, weighted by the mask's channel (or over the whole texture), on a
## 128 px copy: the zone's reference for keeping the shading. Averaged in linear light, as the
## shader works, so the zone's average texel gets the chosen colour; returned in sRGB, as the
## shader's colour uniforms take it.
func _mean_colour(tex: Texture2D, mask: Texture2D, ch: String) -> Color:
	var key := "%s|%s|%s" % [tex.resource_path, mask.resource_path if mask else "", ch]
	if _means.has(key):
		return _means[key]
	var img := _small(tex)
	var mimg := _small(mask) if mask != null else null
	var sum := Color(0, 0, 0)
	var wsum := 0.0
	for y in img.get_height():
		for x in img.get_width():
			var w: float = 1.0 if mimg == null else mimg.get_pixel(x, y)[CHANNEL_INDEX[ch]]
			sum += img.get_pixel(x, y).srgb_to_linear() * w
			wsum += w
	var mean := Color(sum.r / wsum, sum.g / wsum, sum.b / wsum).linear_to_srgb() if wsum > 0.0 else Color.WHITE
	_means[key] = mean
	return mean


func _small(tex: Texture2D) -> Image:
	var img := tex.get_image()
	if img.is_compressed():
		img.decompress()
	img.convert(Image.FORMAT_RGB8)
	img.resize(128, 128, Image.INTERPOLATE_BILINEAR)
	return img


func _error(message: String) -> void:
	errors.append(message)
	push_warning("creator: " + message)


func _fail(message: String) -> bool:
	_error(message)
	return false
