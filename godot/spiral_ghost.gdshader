// The spiral staircase of a room laid out (room_view.gd _show_room, TerrierView.spiral_ghost): in one tint, its treads lighter than their
// sides, over all that hides it. Its own near faces hide its far ones, by their depth brought in front of everything's.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_always, cull_back, shadows_disabled, fog_disabled;

uniform vec4 tint : source_color = vec4(1.0, 0.5, 0.05, 1.0);

void fragment() {
	// The nearest thousandth of the depth, in order.
	DEPTH = 0.999 + 0.001 * FRAGCOORD.z;
	ALBEDO = tint.rgb * mix(0.35, 1.15, clamp(COLOR.r, 0.0, 1.0));
	ALPHA = 0.88;
}
