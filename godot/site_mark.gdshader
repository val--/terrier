// The place of a room ordered on another level, on the ground shown (main.gd _outline_rooms): a dashed line with a dark rim round it,
// so it reads on grass as on rock. Flat: only the top of its box is drawn.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

uniform vec3 tint : source_color = vec3(1.0, 0.5, 0.1);
// What hides it lets this much of it through.
uniform float through = 1.0;
uniform vec3 half_size = vec3(0.5);

const float LINE_WIDE = 0.09;
const float RIM_WIDE = 0.05;

varying vec3 local;
varying vec3 scale;
varying vec3 way;

void vertex() {
	local = VERTEX;
	way = NORMAL;
	scale = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz));
}

void fragment() {
	if (way.y < 0.5) {
		discard;
	}
	vec2 in_by = (half_size.xz - abs(local.xz)) * scale.xz;
	vec2 at = (local.xz + half_size.xz) * scale.xz;
	float px = max(fwidth(at.x), fwidth(at.y));
	float line = max(LINE_WIDE, 1.6 * px);
	float rim = max(RIM_WIDE, px);
	float to_edge = min(in_by.x, in_by.y);
	float along = in_by.x < in_by.y ? at.y : at.x;
	// A dash and a gap a cell, a dash in every corner.
	float dash = abs(fract(along) - 0.5);
	ALBEDO = tint;
	if (to_edge < line + 2.0 * rim && dash > 0.2 - rim) {
		bool inner = to_edge > rim && to_edge < line + rim && dash > 0.2;
		ALBEDO = inner ? tint : vec3(0.10, 0.05, 0.02);
		ALPHA = (inner ? 1.0 : 0.65) * through;
	} else {
		ALPHA = 0.06 * through;
	}
}
