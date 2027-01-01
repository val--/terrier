shader_type spatial;
// The ghost terrain (main.gd _update_ghost, a trial): with the level cut on outdoors, the terrain
// above the cut drawn as a second pass of the chunk meshes (TerrierView.set_ghost), greyed and
// thinned (above_cut.gdshaderinc), so the caps and what stands in front of them stay in sight
// through it: a dwarf or an order it hides shows on it as a see-through silhouette (xray.gd). It
// casts no shadow and receives none; picking ignores it (TerrierView.pick stops at the cut).
render_mode cull_back, diffuse_burley, specular_schlick_ggx, shadows_disabled;

#include "res://above_cut.gdshaderinc"

// The shown level: only the blocks above it are drawn (UV.x is a vertex's block level, as in
// view3d/shaders.rs CUT_SHADER).
uniform float level = 0.0;
// The share of its pixels left out.
uniform float thin = 0.6;

void vertex() {
	if (UV.x < level + 0.5) {
		VERTEX = vec3(0.0);
	}
	if (!OUTPUT_IS_SRGB) {
		COLOR.rgb = mix(pow((COLOR.rgb + vec3(0.055)) * (1.0 / (1.0 + 0.055)), vec3(2.4)),
				COLOR.rgb * (1.0 / 12.92), lessThan(COLOR.rgb, vec3(0.04045)));
	}
}

void fragment() {
	if (IN_SHADOW_PASS || thinned_out(FRAGCOORD.xy, thin)) {
		discard;
	}
	ALBEDO = greyed(COLOR.rgb, 0.25, 1.25);  // a quarter of its hue left, a little lighter
	ROUGHNESS = 0.95;
}
