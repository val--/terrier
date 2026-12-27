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
#include "res://wind.gdshaderinc"

uniform vec3 albedo : source_color = vec3(1.0);
instance uniform float cut_y = 1e9;
instance uniform float thin = 0.0;
// The crown's own shade of its model's green (props.gd TINT_LIGHT, TINT_WARM).
instance uniform vec3 tint = vec3(1.0);
// The shown level (its floor's height); far below every tree without the level cut.
uniform float level = -1e9;
// The depth fade's factors one, two and three levels under the floor (linear).
uniform vec3 fade1 = vec3(1.0);
uniform vec3 fade2 = vec3(1.0);
uniform vec3 fade3 = vec3(1.0);

varying float world_y;

// How far the wind leans a tree BEND_AT metres up, more the higher; its leaves stir by FLUTTER too.
const float BEND = 0.24;
const float BEND_AT = 4.0;
const float FLUTTER = 0.03;

void vertex() {
	vec3 at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_y = at.y;
	// The trunk and the crown alike, by the height over the foot, so they stay together.
	vec3 foot = MODEL_MATRIX[3].xyz;
	float up = max(at.y - foot.y, 0.0) / BEND_AT;
	vec3 moved = vec3(0.0);
	moved.xz = lean(foot.xz) * BEND * up * up;
	moved += wind.y * FLUTTER * smoothstep(0.35, 0.6, up) * sin(wind.x * vec3(3.1, 2.6, 3.7) + at.zxy * vec3(1.5, 1.8, 1.6));
	// Back to the part's own space (turned and scaled, not skewed).
	vec3 x = MODEL_MATRIX[0].xyz;
	vec3 y = MODEL_MATRIX[1].xyz;
	vec3 z = MODEL_MATRIX[2].xyz;
	VERTEX += vec3(dot(moved, x) / dot(x, x), dot(moved, y) / dot(y, y), dot(moved, z) / dot(z, z));
}

void fragment() {
	if (!IN_SHADOW_PASS && thinned_out(FRAGCOORD.xy, thin)) {
		discard;
	}
	float d = clamp(level - world_y, 0.0, 3.0);
	vec3 fade = d < 1.0 ? mix(vec3(1.0), fade1, d)
			: d < 2.0 ? mix(fade1, fade2, d - 1.0)
			: mix(fade2, fade3, d - 2.0);
	// With the level cut on, a little greyer, as its floors are; above the cut a little darker.
	bool cut = level > -1e8;
	vec3 own = albedo * tint;
	ALBEDO = (cut ? greyed(own, 0.8, world_y > cut_y ? 0.95 : 1.05) : own) * fade;
	ROUGHNESS = 0.85;
}
