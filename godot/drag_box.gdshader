// A dig tool's drag in 3D (main.gd _show_drag_3d): a box mesh scaled over the rectangle's blocks.
// Other boxes of main.gd's too (_edged): a room or a ladder laid out, a stone to lay (_marker_stone). A block to dig or smooth: order_box.gdshader.
// A thin fill lets the blocks it selects show through; a band `width` world units wide along each
// of the box's edges stays strong, so the rectangle still reads, whatever its size (the band is
// measured after the node's scale). Unshaded, no depth write.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

#include "res://box_edge.gdshaderinc"

uniform vec4 fill : source_color = vec4(1.0, 0.36, 0.0, 0.1);
uniform vec4 edge : source_color = vec4(1.0, 0.36, 0.0, 0.95);
uniform float width = 0.06;
// Half the mesh's size, before the node's scale.
uniform vec3 half_size = vec3(0.5);

varying vec3 local;
varying vec3 scale;

void vertex() {
	local = VERTEX;
	scale = scale_of(MODEL_MATRIX);
}

void fragment() {
	float to_edge = edge_by((half_size - abs(local)) * scale);
	// Never under a pixel wide, so an edge does not break up from afar.
	vec3 px = fwidth(local * scale);
	vec4 c = to_edge < max(width, max(px.x, max(px.y, px.z))) ? edge : fill;
	ALBEDO = c.rgb;
	ALPHA = c.a;
}
