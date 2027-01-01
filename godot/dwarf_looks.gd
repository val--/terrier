extends RefCounted
## Each dwarf's looks in the game (docs/dwarves.md "Dwarf looks"): his skin, hair, beard, clothes and their
## colours, pieces of the character creator's catalogue on its modular base. A dwarf has the looks
## his game's seed and his number give him (`roll`), always the same, until the player changes them
## in the wardrobe (wardrobe.gd); changed looks are kept beside the save (`<save>.looks.json`, by
## seed), not in it: the simulation knows nothing of them.
##
## A look, plain data (JSON): {shared: {skin, hair, beard: hex}, base_colours: {zone: hex},
## parts: {slot: {id, colours: {zone: hex}}}, wide: his width over the model's}.

const Catalogue := preload("res://creator/catalogue.gd")
const DwarfRig := preload("res://creator/dwarf_rig.gd")
## Slots a dwarf of the game never goes without.
const ALWAYS := ["eyebrows", "outfit"]
## The slots his looks are made of, as the wardrobe lists them: his face, then his clothes, one
## outfit from the neck to the feet (without it he is in his underwear) and a hat.
const FACE := ["hair", "beard", "moustache", "eyebrows"]
const CLOTHES := ["outfit", "headwear"]
## The hat that comes with an outfit: the miner's hard hat.
const HAT := "helmet_b"
## Beards so big that a hand at his mouth or chin is lost in them (gestures.gd `bushy`).
const BUSHY := ["beard_b"]
## Every dwarf is born in the miner's outfit; the others are in the wardrobe.
const OUTFIT := "miner"
## The sober colours it comes in, that go together (names of the "workwear" palette): trousers,
## shirt, hard hat.
const WORKWEAR := [
	["Denim", "Linen", "Ochre"],
	["Slate", "Rust", "Stone"],
	["Khaki", "Faded blue", "Linen"],
	["Slate", "Olive", "Ochre"],
	["Denim", "Stone", "Rust"],
	["Olive", "Linen", "Denim"],
	["Slate", "Faded blue", "Ochre"],
	["Khaki", "Rust", "Stone"],
]
## How often a new dwarf wears something in the others.
const ODDS := {"hair": 0.85, "beard": 0.9, "moustache": 0.8, "headwear": 1.0}
## How much slimmer or stouter than the model a dwarf is.
const WIDE := [0.93, 1.09]
## He is born with leathers darker than this (luminance): shoes as light as skin look like bare feet.
const DARK := 0.4

static var _catalogue: Catalogue

## The save the changed looks are kept beside; empty: nowhere.
var path := ""
## Changed looks: seed (text) -> dwarf number (text) -> look.
var _changed := {}


static func catalogue() -> Catalogue:
	if _catalogue == null:
		_catalogue = Catalogue.new()
		_catalogue.load_all()
	return _catalogue


## The base every dwarf of the game has; {} when it did not load (the placeholder shapes then).
static func base() -> Dictionary:
	return catalogue().base(catalogue().default_base)


func _init(save_path: String) -> void:
	path = save_path + ".looks.json" if not save_path.is_empty() else ""
	if path.is_empty() or not FileAccess.file_exists(path):
		return
	var kept: Variant = JSON.parse_string(FileAccess.get_file_as_string(path))
	if kept is Dictionary:
		_changed = kept
	else:
		push_warning("looks: %s cannot be read, left alone" % path)
		path = ""


## Dwarf `index`'s looks in the game of `game_seed`; a copy.
func of(game_seed: int, index: int) -> Dictionary:
	var kept: Variant = _changed.get(str(game_seed), {}).get(str(index))
	return kept.duplicate(true) if kept is Dictionary else roll(game_seed, index)


## Keeps `look` for dwarf `index`. False when it could not be written.
func change(game_seed: int, index: int, look: Dictionary) -> bool:
	(_changed.get_or_add(str(game_seed), {}) as Dictionary)[str(index)] = look.duplicate(true)
	if path.is_empty():
		return true
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	return file.store_string(JSON.stringify(_changed, "\t"))


## The looks dwarf `index` is born with in the game of `game_seed`. The dwarves of a game go
## round the beards and the colours of WORKWEAR, so no two neighbours look alike.
static func roll(game_seed: int, index: int) -> Dictionary:
	var game := RandomNumberGenerator.new()
	game.seed = hash([game_seed, "dwarves"])
	var rng := RandomNumberGenerator.new()
	rng.seed = hash([game_seed, index])
	var cat := catalogue()
	var turns := {"beard": game.randi() % 60}
	var worn_colours: Array = WORKWEAR[(game.randi() % WORKWEAR.size() + index) % WORKWEAR.size()]
	var dyed := {"cloth": worn_colours[0], "shirt": worn_colours[1], "shell": worn_colours[2]}
	var look := {"shared": {}, "base_colours": {}, "parts": {}, "wide": snappedf(rng.randf_range(WIDE[0], WIDE[1]), 0.01)}
	for s in cat.shared:
		if s.follows == "":
			look.shared[s.id] = _hex(_any(cat.palette(s.palette), rng))
	for z in base().get("colours", []):
		if z.shared == "":
			look.base_colours[z.id] = _hex(_any(cat.palette(z.palette), rng))
	for slot: String in FACE + CLOTHES:
		var worn: bool = slot in ALWAYS or rng.randf() < ODDS.get(slot, 0.0)
		var pieces := offered(slot)
		var pick: Dictionary = {} if pieces.is_empty() else \
			pieces[(turns[slot] + index) % pieces.size()] if turns.has(slot) else _any(pieces, rng)
		if slot == "moustache" and look.parts.has("beard"):
			continue  # the beards have their own
		if slot in CLOTHES:
			pick = cat.part(slot, OUTFIT if slot == "outfit" else HAT)
		if not worn or pick.is_empty():
			continue
		cat.equip(look.parts, slot, pick.id)
		for z in pick.colours:
			if z.shared != "":
				continue
			# His cloths go together; leather and metal keep the piece's colour as often as not.
			if z.palette == "workwear":
				look.parts[slot].colours[z.id] = _hex(cat.palette("workwear").filter(func(c): return c.name == dyed[z.id])[0])
			elif z.palette in ["leather", "metal"] and rng.randf() < 0.5:
				var dyes := cat.palette(z.palette)
				if z.palette == "leather":
					dyes = dyes.filter(func(c): return Color.html(_hex(c)).get_luminance() < DARK)
				look.parts[slot].colours[z.id] = _hex(_any(dyes, rng))
	return look


## The pieces of `slot` a dwarf of the game can wear: those of the base, no placeholder.
static func offered(slot: String) -> Array:
	return catalogue().pieces_for(slot, catalogue().default_base).filter(func(p): return not p.placeholder)


## Puts piece `id` ("" for none) in `slot` of `look`. An outfit comes with its hat, and goes with it.
static func wear(look: Dictionary, slot: String, id: String) -> void:
	var had: bool = look.parts.has(slot)
	catalogue().equip(look.parts, slot, id)
	if slot == "outfit" and had != (id != ""):
		catalogue().equip(look.parts, "headwear", HAT if id != "" else "")


## Puts `look` on `rig` (dwarf_rig.gd, built on `base`): its pieces, dropping those that are gone
## from the catalogue, and every colour.
static func dress(rig: DwarfRig, look: Dictionary) -> void:
	var cat := catalogue()
	var worn := {}
	for slot in look.parts:
		if not cat.part(slot, look.parts[slot].id).is_empty():
			worn[slot] = look.parts[slot]
	for slot in cat.slot_ids:
		var piece: Dictionary = cat.part(slot, worn[slot].id) if worn.has(slot) else {}
		if rig.worn(slot) != piece.get("id", ""):
			rig.equip(slot, piece)
	_show(rig, worn)
	for z in rig.base.colours:
		rig.set_colour("base", z.id, _colour(z, look, look.base_colours))
	for slot in worn:
		for z in cat.part(slot, worn[slot].id).colours:
			rig.set_colour(slot, z.id, _colour(z, look, worn[slot].colours))
	rig.scale = Vector3(look.get("wide", 1.0), 1.0, look.get("wide", 1.0))


static func bushy(look: Dictionary) -> bool:
	return look.get("parts", {}).get("beard", {}).get("id", "") in BUSHY


## Takes off, or puts back on (`off` false), the hat of `look` on `rig`, dressed in it: his hair shows whole.
static func doff(rig: DwarfRig, look: Dictionary, off: bool) -> void:
	var worn := {}
	for slot in look.parts:
		if rig.worn(slot) != "" and not (off and slot == "headwear"):
			worn[slot] = look.parts[slot]
	_show(rig, worn)
	rig.set_slot_visible("headwear", worn.has("headwear"))


## Draws the pieces `worn` less those another hides, and the body less what they cover.
static func _show(rig: DwarfRig, worn: Dictionary) -> void:
	var hidden := catalogue().hidden_slots(worn)
	for slot in worn:
		rig.set_slot_visible(slot, not hidden.has(slot))
	rig.set_covered(catalogue().covered_regions(worn))


## Zone `z`'s colour in `look`: the shared one, or the one chosen, or the piece's own (null: the
## texture's).
static func _colour(z: Dictionary, look: Dictionary, chosen: Dictionary) -> Variant:
	var hex: Variant = chosen.get(z.id)
	if z.shared != "":
		hex = look.shared.get(z.shared, look.shared.get(catalogue().shared_colour(z.shared).follows))
	return Color.html(hex) if hex != null else z.default


static func _any(from: Array, rng: RandomNumberGenerator) -> Variant:
	return from[rng.randi_range(0, from.size() - 1)]


static func _hex(entry: Dictionary) -> String:
	return "#" + (entry.colour as Color).to_html(false)
