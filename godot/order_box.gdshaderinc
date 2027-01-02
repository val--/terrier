// What is drawn of a queued order's box, for order_box.gdshader and order_block.gdshader: its edges, as one with the orders beside it.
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

// The axes whose bit is set in `bits`.
vec3 axes_of(float bits) {
	return vec3((ivec3(int(bits + 0.5)) >> ivec3(0, 1, 2)) & ivec3(1));
}

// For vertex(), which alone may set them.
#define TAKE_BOX local = VERTEX; way = NORMAL; joined_up = axes_of(INSTANCE_CUSTOM.r); joined_down = axes_of(INSTANCE_CUSTOM.g); scale = scale_of(MODEL_MATRIX);

// How strong the edge is here: 1 on one round all of them, `faint` on a line between two, 0 off both, under 0 on a side where two meet.
// `px`: fwidth(local * scale).
float edge_here(vec3 px) {
	vec3 to = (half_size - abs(local)) * scale;
	float pixel = max(px.x, max(px.y, px.z));
	float outer = 1e3;
	float inner = 1e3;
	for (int i = 0; i < 3; i++) {
		if (abs(way[i]) > 0.5) {
			if (i != 1 && (way[i] > 0.0 ? joined_up[i] : joined_down[i]) > 0.5) {
				return -1.0;
			}
		} else if ((local[i] > 0.0 ? joined_up[i] : joined_down[i]) > 0.5) {
			inner = min(inner, to[i]);
		} else {
			outer = min(outer, to[i]);
		}
	}
	return outer < max(width, pixel) ? 1.0 : inner < max(fine, 0.5 * pixel) ? faint : 0.0;
}
