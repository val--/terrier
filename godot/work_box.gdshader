// The block a dwarf digs (work_marks.gd): its edges, over all that hides it, so it reads whatever level is shown, and a light fill the
// dwarf shows through. `beat`: 0 to 1 and back.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_disabled, cull_back, shadows_disabled, fog_disabled;

uniform float edge_width = 0.045;
uniform vec3 tint : source_color = vec3(1.0);
uniform float beat = 1.0;

varying vec3 local;
varying vec3 scale;

void vertex() {
	local = VERTEX;
	scale = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
}

void fragment() {
	// As drag_box.gdshader, for a box of one.
	vec3 d = (0.5 - abs(local)) * scale;
	float to_edge = d.x + d.y + d.z - min(d.x, min(d.y, d.z)) - max(d.x, max(d.y, d.z));
	vec3 px = fwidth(local * scale);
	bool edge = to_edge < max(edge_width, 1.5 * max(px.x, max(px.y, px.z)));
	ALBEDO = tint;
	ALPHA = edge ? 0.7 + 0.3 * beat : 0.08 + 0.22 * beat;
}
