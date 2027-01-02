// A queued order's marker (order_markers.gd _marker_mesh): a box per block, as drag_box.gdshader, but the orders side by side read as one: a strong
// edge round all of them, a fine line between two, and nothing on the sides where they meet.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;
// The sides of the blocks behind it are not drawn over it (order_block.gdshader).
stencil_mode write, compare_always, 1;

#include "res://order_box.gdshaderinc"

void vertex() {
	TAKE_BOX
}

void fragment() {
	float line = edge_here(fwidth(local * scale));
	if (line < 0.0) {
		discard;
	}
	ALBEDO = line > 0.0 ? edge.rgb : fill.rgb;
	ALPHA = max(fill.a, edge.a * line);
}
