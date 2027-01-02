// The block a dwarf digs, or goes to dig (work_marks.gd): its edges, over all that hides it, so it reads whatever level is shown, and a light fill the
// dwarf shows through. `beat`: 0 to 1 and back.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_disabled, cull_back, shadows_disabled, fog_disabled;

#include "res://box_edge.gdshaderinc"

uniform float edge_width = 0.045;
uniform vec3 tint : source_color = vec3(1.0);
uniform float beat = 1.0;
// 1 for one he is only on his way to: it comes and goes altogether.
instance uniform float taken = 0.0;

varying vec3 local;
varying vec3 scale;

void vertex() {
	local = VERTEX;
	scale = scale_of(MODEL_MATRIX);
}

void fragment() {
	// As drag_box.gdshader, for a box of one.
	float to_edge = edge_by((0.5 - abs(local)) * scale);
	vec3 px = fwidth(local * scale);
	bool edge = to_edge < max(edge_width, 1.5 * max(px.x, max(px.y, px.z)));
	ALBEDO = tint;
	ALPHA = taken > 0.5 ? (edge ? beat : 0.34 * beat) : edge ? 0.7 + 0.3 * beat : 0.08 + 0.22 * beat;
}
