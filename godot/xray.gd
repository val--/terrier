extends RefCounted
## See-through (docs/orders.md "Level cut"): what terrain hides of a dwarf (and his ground ring), a stone
## or an order marker's top shows over it as a flat hatched silhouette (xray.gdshader), so the
## walls can stand full height.
## Each kind has one pass material, drawn after its own material (`next_pass`); a dwarf's or a
## stone's own material also writes the stencil, so no silhouette covers a dwarf or a stone that
## shows. One extra draw per object drawn (the stones are one multimesh: one in all).

const SHADER := preload("res://xray.gdshader")
## Silhouette colours: a dwarf in his own (dwarf_view.gd sets it on his meshes, `own_tint`), this
## light yellow without one; the stones a pale grey, very faint (a dug hall leaves dozens), the orders their markers' orange (alpha: the
## strong stripes; the others are a bit over half as strong).
const DWARF := Color(1.0, 0.92, 0.6, 0.85)
const STONE := Color(0.82, 0.84, 0.88, 0.2)
const ORDER := Color(1.0, 0.5, 0.05, 0.6)
## How far in front of a silhouette the terrain must be to hide it (see xray.gdshader), in
## blocks: past a foot sunk in a slope.
const MARGIN := 0.12

static var dwarf_pass := _pass(DWARF)
## The light ring of the dwarf's ground marker (dwarf_view.gd), in his colour.
static var ring_pass := _pass(DWARF, "ring")
static var stone_pass := _pass(STONE)
## An order marker's top only: its sides lie in the blocks around the ordered one.
static var order_pass := _pass(ORDER, "tops_only")

## The sides of a block to dig (order_block.gdshader), after its top: main.gd gives it the markers' look.
static var sides_pass := _sides()
## An order's box: its top, then its sides.
static var box_pass := _box()


static func _sides() -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = preload("res://order_block.gdshader")
	m.render_priority = 1  # after the tops of all of them, which it leaves clear
	return m


static func _box() -> ShaderMaterial:
	var m := _pass(ORDER, "tops_only")
	m.next_pass = sides_pass
	return m


## `only`: "", or the name of the shader's flag that keeps only a part.
static func _pass(tint: Color, only := "") -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = SHADER
	m.set_shader_parameter("tint", tint)
	m.set_shader_parameter("margin", MARGIN)
	if not only.is_empty():
		m.set_shader_parameter(only, true)
	# Before the other translucent things (the markers, the hover and drag boxes): they draw over
	# the silhouettes.
	m.render_priority = -1
	return m


## `material` (an opaque one) shows through terrain as `see_through`, and no silhouette covers
## what it draws.
static func apply(material: BaseMaterial3D, see_through: ShaderMaterial) -> void:
	keep_clear(material)
	material.next_pass = see_through


## No silhouette covers what `material` draws: a chip that flew before a dwarf showed him through it, a bright
## patch on his own boot.
static func keep_clear(material: BaseMaterial3D) -> void:
	material.stencil_mode = BaseMaterial3D.STENCIL_MODE_CUSTOM
	material.stencil_flags = BaseMaterial3D.STENCIL_FLAG_WRITE
	material.stencil_compare = BaseMaterial3D.STENCIL_COMPARE_ALWAYS
	material.stencil_reference = 1


## The ground's height over each column (TerrierView.roofs): in the whole world, what it covers stays
## hidden; what a tree, a slope or a cliff in front hides shows.
static func set_roofs(roofs: Texture2D) -> void:
	for m in [dwarf_pass, ring_pass, stone_pass, order_pass, box_pass, sides_pass]:
		m.set_shader_parameter("roofs", roofs)


## In level mode, what stands under the shown level's floor (`y`) stays hidden, as everything
## under the floor does. -INF: the whole world (set_roofs).
static func set_floor(y: float) -> void:
	for m in [dwarf_pass, ring_pass, stone_pass, order_pass, box_pass, sides_pass]:
		m.set_shader_parameter("floor_y", maxf(y, -1e6))
