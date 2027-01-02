// A queued order's marker (order_markers.gd _marker_mesh): a box per block, as drag_box.gdshader, but the orders side by side read as one: a strong
// edge round all of them, a fine line between two, and nothing on the sides where they meet.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

#include "res://box_edge.gdshaderinc"

uniform vec4 fill : source_color = vec4(1.0, 0.36, 0.0, 0.1);
uniform vec4 edge : source_color = vec4(1.0, 0.36, 0.0, 0.95);
uniform float width = 0.06;
// The line between two, and how much of the edge's alpha it has.
uniform float fine = 0.02;
uniform float faint = 0.4;
uniform vec3 half_size = vec3(0.5);
// 1 where the next block, up each axis and down it, is ordered too: a bit per axis, in the instance's own data (order_boxes.gd).
varying flat vec3 joined_up;
varying flat vec3 joined_down;

varying vec3 local;
varying vec3 scale;
varying vec3 way;

void vertex() {
	local = VERTEX;
	way = NORMAL;
	ivec3 axes = ivec3(0, 1, 2);
	joined_up = vec3((ivec3(int(INSTANCE_CUSTOM.r + 0.5)) >> axes) & ivec3(1));
	joined_down = vec3((ivec3(int(INSTANCE_CUSTOM.g + 0.5)) >> axes) & ivec3(1));
	scale = scale_of(MODEL_MATRIX);
}

void fragment() {
	vec3 to = (half_size - abs(local)) * scale;
	vec3 px = fwidth(local * scale);
	float pixel = max(px.x, max(px.y, px.z));
	float outer = 1e3;
	float inner = 1e3;
	for (int i = 0; i < 3; i++) {
		if (abs(way[i]) > 0.5) {
			if (i != 1 && (way[i] > 0.0 ? joined_up[i] : joined_down[i]) > 0.5) {
				discard;
			}
		} else if ((local[i] > 0.0 ? joined_up[i] : joined_down[i]) > 0.5) {
			inner = min(inner, to[i]);
		} else {
			outer = min(outer, to[i]);
		}
	}
	ALBEDO = edge.rgb;
	if (outer < max(width, pixel)) {
		ALPHA = edge.a;
	} else if (inner < max(fine, 0.5 * pixel)) {
		ALPHA = max(fill.a, edge.a * faint);
	} else {
		ALBEDO = fill.rgb;
		ALPHA = fill.a;
	}
}
