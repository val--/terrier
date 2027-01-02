// A queued dig's sides, seen through the rock round it (XRay.sides_pass): with its top alone (order_box.gdshader) it read as a slab to take off
// the ground, not as a whole block. Only where something hides them, and never over a dwarf or a stone (the stencil, as xray.gdshader);
// hidden with their block under the shown level's floor or the ground, by the same rule as the silhouettes.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_inverted, cull_back, shadows_disabled, fog_disabled;
stencil_mode read, compare_greater, 1;

#include "res://order_box.gdshaderinc"
#include "res://eyes.gdshaderinc"

uniform float floor_y = -1e6;
uniform sampler2D roofs : filter_nearest, hint_default_black;
const float BURIED = 0.6;

// Whether there are sides to show: those of a block to dig, in sight.
varying flat float shows;

void vertex() {
	TAKE_BOX
	vec3 at = MODEL_MATRIX[3].xyz;
	ivec2 column = ivec2(floor(at.xz));
	bool inside = all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)));
	bool buried = floor_y < -1e5 && inside && texelFetch(roofs, column, 0).r * 255.0 - at.y > BURIED;
	shows = INSTANCE_CUSTOM.b > 0.5 && !buried && at.y >= floor_y - 0.25 ? 1.0 : 0.0;
}

void fragment() {
	float line = edge_here(fwidth(local * scale));
	if (CAMERA_VISIBLE_LAYERS == EYE || shows < 0.5 || line < 0.0 || abs(way.y) > 0.5) {
		discard;
	}
	// One side darker than the other, as of a solid.
	float shade = abs(way.x) > 0.5 ? 0.8 : 0.5;
	ALBEDO = line > 0.0 ? edge.rgb : fill.rgb * shade;
	ALPHA = max(fill.a, edge.a * line);
}
