// A tree's parts (props.gd), or any tree mesh (tree.gdshader, tree_falling.gdshader): lit like
// the other props, whole through the level cut. Above `cut_y` (main.gd sets it on each part from TerrierView.tree_clip: the level's cut
// when the tree rises above it) it is greyed (above_cut.gdshaderinc), so a tree standing on the
// shown level or under it keeps its shape over the cut without reading as on the level.
// Under the shown level's floor it darkens by the depth fade as terrain does (main.gd sets the
// factors, white without a fade). A crown hiding something from the camera is thinned
// (`thin`, main.gd: that share of its pixels left out, in a fixed pattern; never its shadow).
// A falling tree (tree_falling.gdshader, main.gd _fell_prop) receives no shadow: tipping, its
// tiers turn to the sun edge on and the upper ones' soft shadows fall on the lower ones as a
// dithered comb. It still casts its shadow.
#ifdef FALLING
render_mode cull_back, diffuse_burley, specular_schlick_ggx, shadows_disabled;
#else
render_mode cull_back, diffuse_burley, specular_schlick_ggx;
#endif

#include "res://above_cut.gdshaderinc"

uniform vec3 albedo : source_color = vec3(1.0);
instance uniform float cut_y = 1e9;
instance uniform float thin = 0.0;
// The shown level (its floor's height); far below every tree without the level cut.
uniform float level = -1e9;
// The depth fade's factors one, two and three levels under the floor (linear).
uniform vec3 fade1 = vec3(1.0);
uniform vec3 fade2 = vec3(1.0);
uniform vec3 fade3 = vec3(1.0);

varying float world_y;

void vertex() {
	world_y = (MODEL_MATRIX * vec4(VERTEX, 1.0)).y;
}

void fragment() {
	if (!IN_SHADOW_PASS && thinned_out(FRAGCOORD.xy, thin)) {
		discard;
	}
	float d = clamp(level - world_y, 0.0, 3.0);
	vec3 fade = d < 1.0 ? mix(vec3(1.0), fade1, d)
			: d < 2.0 ? mix(fade1, fade2, d - 1.0)
			: mix(fade2, fade3, d - 2.0);
	// Above the cut a little over half its hue left and a little darker: still a tree, quieter
	// than the ones on the level, apart from the grey cliffs and the ghost terrain.
	ALBEDO = (world_y > cut_y ? greyed(albedo, 0.55, 0.85) : albedo) * fade;
	ROUGHNESS = 0.85;
}
