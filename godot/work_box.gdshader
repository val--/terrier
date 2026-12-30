// The block a dwarf works on, or has taken (work_marks.gd): its edges in his colour, over all that hides it, so it reads
// whatever level is shown. `strong`: 0 taken, the corners of its top only, still; up to 1 worked on, beating, all its edges, hardly filled: the
// dwarf shows through it.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_disabled, cull_back, shadows_disabled, fog_disabled;

uniform float edge_width = 0.05;
instance uniform vec3 tint : source_color = vec3(1.0);
instance uniform float strong = 0.0;

const float CORNER = 0.22;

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
	float line = max(edge_width * (1.0 + strong), 1.5 * max(px.x, max(px.y, px.z)));
	bool edge = to_edge < line;
	if (strong < 0.01 && (local.y < 0.0 || max(d.x, max(d.y, d.z)) > CORNER)) {
		discard;
	}
	ALBEDO = edge ? mix(tint, vec3(1.0), 0.45 * strong) : tint;
	ALPHA = edge ? 0.75 + 0.25 * strong : 0.10 * strong;
}
