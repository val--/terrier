extends RefCounted
## The character creator's parts catalogue, read from files only (README "Character creator"):
##
## - res://models/catalogue.json: slots, shared colours (skin, hair) and curated palettes;
## - res://models/bases/<id>/base.json: a base body (its GLB and clips can live anywhere);
## - res://models/parts/<slot>/<id>.json: a piece, next to its <id>.glb.
##
## New bases and pieces show up by being dropped in: nothing here names one. Every sidecar is
## checked when read; a broken one is left out and its problem is listed in `errors`.
## Also holds the rules on what can be worn together (`equip`, `hidden_slots`), on plain data,
## so presets and the UI share them.

const FORMAT := 1
const CATALOGUE_PATH := "res://models/catalogue.json"
const BASES_DIR := "res://models/bases"
const PARTS_DIR := "res://models/parts"
const CHANNELS := ["r", "g", "b"]
const MODES := ["rigid", "skinned"]
const FACINGS := {"+X": -PI / 2, "-X": PI / 2, "+Z": 0.0, "-Z": PI}
## Region ids are stored as id x 25 in an 8-bit channel: 1 to 10 (0 is no surface).
const REGION_ID_MAX := 10

## [{id, label, note}]: the left panel's sections in order (identity, then equipment); the base
## body is chosen in the first.
var sections: Array = []
## [{id, label, section}] in display order.
var slots: Array = []
var slot_ids: Array = []
## [{id, label, palette, follows, note}]: colours the whole dwarf shares (skin, hair, beard). A
## colour with `follows` (another shared colour's id) takes that one's value unless chosen apart;
## `note` says what it colours (a tooltip).
var shared: Array = []
## Region names a piece may carry in its own region map (hair_top...), which other pieces cover.
var piece_regions: Array = []
## Palette name -> [{name, colour: Color}].
var palettes := {}
## The base the creator starts on and resets to (catalogue.json `default_base`); "" if the
## catalogue names none that loaded (an error), then the first base listed.
var default_base := ""
## Base dicts, the default base first, then by name: {id, name, note, placeholder, model, clips, facing, hands, dig_tool,
## mask, face, colours, regions, path}. `regions`: {} or {map, channel, ids: {name: id}}. `face`: the
## face rig's JSON ("" without one; README "Face rig").
var bases: Array = []
## Slot id -> piece dicts, by name: {id, slot, name, placeholder, mode, model, bone, offset,
## colours, hides, conflicts, bases, covers, regions, path}. `regions` as a base's.
var parts := {}
var errors := PackedStringArray()


func load_all() -> void:
	errors.clear()
	var cat: Variant = _read_json(CATALOGUE_PATH)
	if not cat is Dictionary or cat.get("format") != FORMAT:
		_error(CATALOGUE_PATH, "missing, not JSON, or not format %d" % FORMAT)
		return
	for s in cat.get("sections", []):
		sections.append({"id": str(s.id), "label": str(s.get("label", s.id)), "note": str(s.get("note", ""))})
	var section_ids := sections.map(func(x): return x.id)
	# The preset format stores a look under these two ids (README "Presets").
	if section_ids != ["identity", "equipment"]:
		_error(CATALOGUE_PATH, "sections: must be identity then equipment (the preset format's), got %s" % [section_ids])
	for s in cat.get("slots", []):
		if not str(s.get("section", "")) in section_ids:
			_error(CATALOGUE_PATH, "slot %s: section must be one of %s" % [s.get("id"), section_ids])
			continue
		slots.append({"id": str(s.id), "label": str(s.get("label", s.id)), "section": str(s.section)})
		slot_ids.append(str(s.id))
		parts[str(s.id)] = []
	for r in cat.get("piece_regions", []):
		piece_regions.append(str(r))
	for name in cat.get("palettes", {}):
		var entries := []
		for e in cat.palettes[name]:
			if not Color.html_is_valid(str(e.get("colour", ""))):
				_error(CATALOGUE_PATH, "palette %s: bad colour %s" % [name, e.get("colour")])
				continue
			entries.append({"name": str(e.get("name", e.colour)), "colour": Color.html(e.colour)})
		palettes[name] = entries
	for s in cat.get("shared_colours", []):
		if not palettes.has(s.get("palette", "")):
			_error(CATALOGUE_PATH, "shared colour %s: unknown palette %s" % [s.get("id"), s.get("palette")])
			continue
		shared.append({"id": str(s.id), "label": str(s.get("label", s.id)), "palette": str(s.palette),
			"follows": str(s.get("follows", "")), "note": str(s.get("note", ""))})
	for s in shared:
		var lead := shared.filter(func(x): return x.id == s.follows)
		if s.follows != "" and (lead.is_empty() or lead[0].follows != ""):
			_error(CATALOGUE_PATH, "shared colour %s: follows %s, which is not a shared colour that follows none" % [s.id, s.follows])
			s.follows = ""

	for id in _dirs(BASES_DIR):
		var path := BASES_DIR.path_join(id).path_join("base.json")
		var b := _read_base(id, path)
		if not b.is_empty():
			bases.append(b)
	bases.sort_custom(func(a, b): return a.name.naturalnocasecmp_to(b.name) < 0)
	var wanted := str(cat.get("default_base", ""))
	if wanted == "":
		_error(CATALOGUE_PATH, "default_base: name the base the creator starts on")
	elif base(wanted).is_empty():
		_error(CATALOGUE_PATH, "default_base: no base %s in %s (or it did not load)" % [wanted, BASES_DIR])
	else:
		default_base = wanted
		var b := base(wanted)
		bases.erase(b)
		bases.push_front(b)
	if default_base == "" and not bases.is_empty():
		default_base = bases[0].id

	load_parts(PARTS_DIR)


## Reads the pieces under `root` (<root>/<slot>/<id>.json) into `parts`; returns them. The
## creator reads PARTS_DIR; its --shots also reads a test-only folder (creator/tests/skinned).
func load_parts(root: String) -> Array:
	var added := []
	for slot in _dirs(root):
		if not slot in slot_ids:
			_error(root.path_join(slot), "folder is not a slot of %s" % CATALOGUE_PATH)
			continue
		var dir := root.path_join(slot)
		for file in DirAccess.get_files_at(dir):
			if file.get_extension() != "json":
				continue
			var p := _read_part(slot, file.get_basename(), dir.path_join(file))
			if not p.is_empty():
				parts[slot].append(p)
				added.append(p)
		(parts[slot] as Array).sort_custom(func(a, b): return a.name.naturalnocasecmp_to(b.name) < 0)
	return added


## The slots of section `id`, in display order.
func slots_in(section: String) -> Array:
	return slots.filter(func(s): return s.section == section)


func section_of(slot: String) -> String:
	for s in slots:
		if s.id == slot:
			return s.section
	return ""


func shared_colour(id: String) -> Dictionary:
	for s in shared:
		if s.id == id:
			return s
	return {}


func base(id: String) -> Dictionary:
	for b in bases:
		if b.id == id:
			return b
	return {}


func part(slot: String, id: String) -> Dictionary:
	for p in parts.get(slot, []):
		if p.id == id:
			return p
	return {}


## The pieces of `slot` that fit the base `base_id`.
func pieces_for(slot: String, base_id: String) -> Array:
	return (parts.get(slot, []) as Array).filter(func(p): return p.bases.is_empty() or base_id in p.bases)


func palette(name: String) -> Array:
	return palettes.get(name, [])


# --- Wearing rules (plain data: a preset's "parts" dictionary) -----------------------------------


## Puts piece `id` (or nothing, "") in `slot` of `worn` (slot -> {id, colours}), taking off what
## it conflicts with either way round. Returns the slots emptied that way.
func equip(worn: Dictionary, slot: String, id: String) -> Array:
	var removed := []
	worn.erase(slot)
	if id == "":
		return removed
	var p := part(slot, id)
	assert(not p.is_empty(), "creator: no piece %s/%s" % [slot, id])
	for other in worn.keys():
		var q := part(other, worn[other].id)
		if other in p.conflicts or slot in q.get("conflicts", []):
			worn.erase(other)
			removed.append(other)
	worn[slot] = {"id": id, "colours": {}}
	return removed


## Slots whose piece is worn but hidden by another one (a hood hides the hair): slot -> the
## hiding piece's name.
func hidden_slots(worn: Dictionary) -> Dictionary:
	var out := {}
	for slot in worn:
		for h in part(slot, worn[slot].id).get("hides", []):
			if worn.has(h):
				out[h] = part(slot, worn[slot].id).name
	return out


## Body regions of the base not drawn under the pieces shown (`covers`): region names, each once.
## A piece hidden by another covers nothing, so the body shows under the piece hiding it.
func covered_regions(worn: Dictionary) -> Array:
	var hidden := hidden_slots(worn)
	var out := []
	for slot in worn:
		if hidden.has(slot):
			continue
		for r in part(slot, worn[slot].id).get("covers", []):
			if not r in out:
				out.append(r)
	return out


# --- Reading and checking sidecars ---------------------------------------------------------------


func _read_base(id: String, path: String) -> Dictionary:
	var d: Variant = _read_json(path)
	if not _check_format(d, path):
		return {}
	var b := {
		"id": id, "path": path, "name": str(d.get("name", id)), "note": str(d.get("note", "")),
		"placeholder": bool(d.get("placeholder", false)),
		"model": _resolve(path, d.get("model", "")), "clips": _resolve(path, d.get("clips", "")),
		"facing": str(d.get("facing", "")), "hands": Array(d.get("hands", [])),
		"dig_tool": str(d.get("dig_tool", "")), "mask": _resolve(path, d.get("mask", "")),
		"face": _resolve(path, d.get("face", "")),
	}
	var ok := true
	if b.face != "" and not FileAccess.file_exists(b.face):
		ok = _error(path, "face %s not found" % b.face)
	for key in ["model", "clips"]:
		if b[key] == "" or not ResourceLoader.exists(b[key]) and not FileAccess.file_exists(b[key]):
			ok = _error(path, "%s %s not found" % [key, b[key]])
	if not FACINGS.has(b.facing):
		ok = _error(path, "facing must be one of %s" % [FACINGS.keys()])
	if b.mask != "" and not ResourceLoader.exists(b.mask):
		ok = _error(path, "mask %s not found" % b.mask)
	var zones: Variant = _read_zones(d, path, b.mask != "")
	if zones == null:
		return {}
	b.colours = zones
	var regions: Variant = _read_regions(d.get("regions", {}), path)
	if regions == null:
		return {}
	b.regions = regions
	return b if ok else {}


## A base's body regions, for hiding its surface under the pieces covering it: {} without, else
## {map, channel, ids: {name: id}}; null (with errors) if broken. The map holds id x 25 per texel.
func _read_regions(r: Variant, path: String) -> Variant:
	if r is Dictionary and r.is_empty():
		return {}
	if not r is Dictionary or not r.get("ids") is Dictionary:
		_error(path, "regions: an object with map, channel and ids")
		return null
	var out := {"map": _resolve(path, str(r.get("map", ""))), "channel": str(r.get("channel", "")), "ids": {}}
	var ok := true
	if not ResourceLoader.exists(out.map):
		ok = _error(path, "regions: map %s not found" % out.map)
	if not out.channel in CHANNELS:
		ok = _error(path, "regions: channel must be r, g or b")
	var used := {}
	for name in r.ids:
		var id: Variant = r.ids[name]
		if not (id is float or id is int) or id != floorf(id) or id < 1 or id > REGION_ID_MAX or used.has(int(id)):
			ok = _error(path, "regions: %s must have its own whole id from 1 to %d" % [name, REGION_ID_MAX])
			continue
		used[int(id)] = true
		out.ids[str(name)] = int(id)
	return out if ok else null


func _read_part(slot: String, id: String, path: String) -> Dictionary:
	var d: Variant = _read_json(path)
	if not _check_format(d, path):
		return {}
	var p := {
		"id": id, "path": path, "slot": slot, "name": str(d.get("name", id)),
		"placeholder": bool(d.get("placeholder", false)), "mode": str(d.get("mode", "")),
		"model": _resolve(path, d.get("model", id + ".glb")), "bone": str(d.get("bone", "")),
		"mask": _resolve(path, d.get("mask", "")),
		"hides": Array(d.get("hides", [])), "conflicts": Array(d.get("conflicts", [])),
		"bases": Array(d.get("bases", [])), "covers": Array(d.get("covers", [])),
	}
	var ok := true
	if d.get("slot") != slot:
		ok = _error(path, "slot is %s but the file is in parts/%s/" % [d.get("slot"), slot])
	if not p.mode in MODES:
		ok = _error(path, "mode must be one of %s" % [MODES])
	if p.mode == "rigid" and p.bone == "":
		ok = _error(path, "a rigid piece needs a bone")
	if p.mode == "skinned" and p.bases.is_empty():
		ok = _error(path, "a skinned piece is fitted to a skeleton's rest: list its bases")
	if not ResourceLoader.exists(p.model):
		ok = _error(path, "model %s not found (run godot --headless --path godot --import after adding it)" % p.model)
	if p.mask != "" and not ResourceLoader.exists(p.mask):
		ok = _error(path, "mask %s not found" % p.mask)
	for key in ["hides", "conflicts"]:
		for s in p[key]:
			if not s in slot_ids or s == slot:
				ok = _error(path, "%s: %s is not another slot" % [key, s])
	for b in p.bases:
		if base(b).is_empty():
			ok = _error(path, "bases: no base %s in %s" % [b, BASES_DIR])
	# `covers` names piece regions (catalogue `piece_regions`), or body regions of every base it
	# fits that has regions (the others ignore them).
	for b in bases:
		if b.regions.is_empty() or not (p.bases.is_empty() or b.id in p.bases):
			continue
		for r in p.covers:
			if not r in piece_regions and not b.regions.ids.has(r):
				ok = _error(path, "covers: %s is neither a piece region (%s) nor a region of base %s (%s)" % [
					r, ", ".join(piece_regions), b.id, ", ".join(b.regions.ids.keys())])
	var regions: Variant = _read_regions(d.get("regions", {}), path)
	if regions == null:
		return {}
	for r in regions.get("ids", {}):
		if not r in piece_regions:
			ok = _error(path, "regions: %s is not one of the catalogue's piece_regions (%s)" % [r, ", ".join(piece_regions)])
	p.regions = regions
	p.offset = _read_offset(d.get("offset", {}), path)
	p.base_offsets = {}
	for b in d.get("base_offsets", {}):
		p.base_offsets[b] = _read_offset(d.base_offsets[b], path)
	var zones: Variant = _read_zones(d, path, p.mask != "")
	if zones == null or not ok:
		return {}
	p.colours = zones
	return p


## Colour zones: [{id, label, channel, material, shared, palette, default: Color or null}].
func _read_zones(d: Dictionary, path: String, has_mask: bool) -> Variant:
	var out := []
	var ids := {}
	var ok := true
	for z in d.get("colours", []):
		var zone := {
			"id": str(z.get("id", "")), "label": str(z.get("label", z.get("id", ""))),
			"channel": str(z.get("channel", "")), "material": str(z.get("material", "")),
			"shared": str(z.get("shared", "")), "palette": str(z.get("palette", "")), "default": null,
		}
		if zone.id == "" or ids.has(zone.id):
			ok = _error(path, "colour zone without an id, or twice the same id")
		ids[zone.id] = true
		if zone.shared != "":
			var s := shared.filter(func(x): return x.id == zone.shared)
			if s.is_empty():
				ok = _error(path, "zone %s: no shared colour %s" % [zone.id, zone.shared])
			else:
				zone.palette = s[0].palette
		if not palettes.has(zone.palette):
			ok = _error(path, "zone %s: unknown palette %s" % [zone.id, zone.palette])
		if has_mask != (zone.channel != ""):
			ok = _error(path, "zone %s: with a mask every zone needs a channel (r, g or b), without one none" % zone.id)
		if zone.channel != "" and not zone.channel in CHANNELS:
			ok = _error(path, "zone %s: channel must be r, g or b" % zone.id)
		if z.has("default"):
			if Color.html_is_valid(str(z.default)):
				zone.default = Color.html(z.default)
			else:
				ok = _error(path, "zone %s: bad default colour %s" % [zone.id, z.default])
		out.append(zone)
	if not has_mask and out.size() > 1 and out.any(func(z): return z.material == ""):
		ok = _error(path, "without a mask, several zones each need a material name")
	return out if ok else null


func _read_offset(o: Dictionary, path: String) -> Transform3D:
	var pos: Array = o.get("position", [0, 0, 0])
	var rot: Array = o.get("rotation_deg", [0, 0, 0])
	var s: float = o.get("scale", 1.0)
	if pos.size() != 3 or rot.size() != 3:
		_error(path, "offset: position and rotation_deg take 3 numbers")
		return Transform3D.IDENTITY
	var basis := Basis.from_euler(Vector3(deg_to_rad(rot[0]), deg_to_rad(rot[1]), deg_to_rad(rot[2]))).scaled(Vector3.ONE * s)
	return Transform3D(basis, Vector3(pos[0], pos[1], pos[2]))


func _check_format(d: Variant, path: String) -> bool:
	if not d is Dictionary:
		return _error(path, "not a JSON object")
	if d.get("format") != FORMAT:
		return _error(path, "format must be %d" % FORMAT)
	return true


## A path in a sidecar: res://... as is, else relative to the sidecar's folder.
func _resolve(sidecar: String, p: String) -> String:
	if p == "" or p.begins_with("res://"):
		return p
	return sidecar.get_base_dir().path_join(p)


func _dirs(path: String) -> PackedStringArray:
	if not DirAccess.dir_exists_absolute(path):
		return PackedStringArray()
	return DirAccess.get_directories_at(path)


func _read_json(path: String) -> Variant:
	if not FileAccess.file_exists(path):
		return null
	return JSON.parse_string(FileAccess.get_file_as_string(path))


## Records a problem; returns false so callers can write `ok = _error(...)`.
func _error(path: String, message: String) -> bool:
	errors.append("%s: %s" % [path, message])
	push_warning("creator catalogue: %s: %s" % [path, message])
	return false
