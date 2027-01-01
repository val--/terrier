// A tree's parts (props.gd), or any tree mesh (tree.gdshader, tree_falling.gdshader): lit like
// the other props, whole through the level cut. Above `cut_y` (main.gd sets it on each part from TerrierView.tree_clip: the level's cut
// when the tree rises above it) it is greyed (above_cut.gdshaderinc), so a tree standing on the
// shown level or under it keeps its shape over the cut without reading as on the level.
// Under the shown level's floor it darkens by the depth fade as terrain does (main.gd sets the
// factors, white without a fade). A crown hiding something from the camera is thinned
// (`thin`, main.gd: that share of its pixels left out, in a fixed pattern; never its shadow).
// A falling tree (tree_falling.gdshader, tree_crowns.gd _fell_prop) receives no shadow: tipping, its
// tiers turn to the sun edge on and the upper ones' soft shadows fall on the lower ones as a
// dithered comb. It still casts its shadow.
#ifdef FALLING
render_mode cull_back, diffuse_burley, specular_schlick_ggx, shadows_disabled;
#else
render_mode cull_back, diffuse_burley, specular_schlick_ggx;
#endif

#include "res://above_cut.gdshaderinc"
#include "res://wind.gdshaderinc"
#include "res://clouds.gdshaderinc"
#include "res://eyes.gdshaderinc"

// The hour's light, where the sun's own is not it (daylight.gd).
global uniform vec3 open_light;

uniform vec3 albedo : source_color = vec3(1.0);
instance uniform float cut_y = 1e9;
instance uniform float thin = 0.0;
#ifdef FALLING
// How far a felled tree's crown has come apart, 0 whole to 1 gone (tree_crowns.gd _fell_prop): its facets
// come off one after the other, drop to the ground and shrink away. CUSTOM0 is the middle of a
// vertex's facet (props.gd _loose_leaves).
instance uniform float shed = 0.0;
// The share of the time one facet takes, and how far from the crown it drifts (metres).
const float SHED_ONE = 0.5;
const float SHED_DRIFT = 0.35;
#endif
// The crown's own shade of its model's green (props.gd TINT_LIGHT, TINT_WARM).
instance uniform vec3 tint = vec3(1.0);
// The shown level (its floor's height); far below every tree without the level cut.
uniform float level = -1e9;
// The depth fade's factors one, two and three levels under the floor (linear).
uniform vec3 fade1 = vec3(1.0);
uniform vec3 fade2 = vec3(1.0);
uniform vec3 fade3 = vec3(1.0);

// 1 on a trunk: its foot spreads into the ground, its bark in long plates (props.gd).
uniform float bark = 0.0;

varying float world_y;
varying vec3 shaded;  // by a cloud, the whole tree at once
varying vec3 own_at;  // in the model's space, before the wind

// How far the wind leans a tree BEND_AT metres up, more the higher; its leaves stir by FLUTTER too.
const float BEND = 0.08;
const float BEND_AT = 4.0;
const float FLUTTER = 0.01;
// How much slower than the grass a tree goes with the wind.
const float SLOW = 0.55;
// How much wider a trunk is where it meets the ground, not alike all round, and up to what height (metres).
const float FLARE = 0.55;
const float FLARE_TO = 0.3;
// Plates of bark round a trunk, how long (metres), and how far their tones are apart.
const float PLATES = 11.0;
const float PLATE = 0.42;
const float PLATE_TONE = 0.2;

float bark_hash(vec2 p) {
	return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

// The tone of the bark at `p`: plates lighter and darker than each other, dark in the joints, darker by the ground.
float bark_tone(vec3 p) {
	float turn = (atan(p.z, p.x) / TAU + 0.5) * PLATES + 0.35 * sin(p.y * 5.0);
	float strip = mod(floor(turn), PLATES);
	float along = p.y / PLATE + bark_hash(vec2(strip, 3.0));
	float plate = bark_hash(vec2(strip, floor(along)));
	float side = min(fract(turn), 1.0 - fract(turn));
	float end = min(fract(along), 1.0 - fract(along)) * 3.0;
	float joint = 1.0 - smoothstep(0.04, 0.16, min(side, end));
	return (1.0 + PLATE_TONE * (plate - 0.5) * 2.0) * (1.0 - 0.28 * joint) * mix(0.72, 1.0, smoothstep(0.0, 0.5, p.y));
}

void vertex() {
	if (bark > 0.5) {
		float low = 1.0 - smoothstep(0.0, FLARE_TO, VERTEX.y);
		float round_ = atan(VERTEX.z, VERTEX.x);
		VERTEX.xz *= 1.0 + FLARE * low * (0.6 + 0.4 * sin(round_ * 3.0 + 1.0));
	}
	own_at = VERTEX;
	vec3 at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_y = at.y;
	// The trunk and the crown alike, by the height over the foot, so they stay together.
	vec3 foot = MODEL_MATRIX[3].xyz;
	shaded = clouds(foot.xz);
	float up = max(at.y - foot.y, 0.0) / BEND_AT;
	vec3 moved = vec3(0.0);
	moved.xz = lean(foot.xz, wind.x * SLOW) * BEND * up * up;
	moved += wind.y * FLUTTER * smoothstep(0.35, 0.6, up) * sin(wind.x * SLOW * vec3(3.1, 2.6, 3.7) + at.zxy * vec3(1.5, 1.8, 1.6));
#ifdef FALLING
	vec3 own = CUSTOM0.xyz;
	float turn = bark_hash(own.xz + own.y);
	float gone = clamp((shed - turn * (1.0 - SHED_ONE)) / SHED_ONE, 0.0, 1.0);
	vec3 middle = (MODEL_MATRIX * vec4(own, 1.0)).xyz;
	vec3 to = middle + vec3(cos(turn * 40.0), 0.0, sin(turn * 40.0)) * SHED_DRIFT * gone;
	to.y = mix(middle.y, min(middle.y, foot.y + 0.03), gone * gone);
	moved = mix(moved, vec3(0.0), gone) + to + (at - middle) * (1.0 - gone * gone) - at;
#endif
	// Back to the part's own space (turned and scaled, not skewed).
	vec3 x = MODEL_MATRIX[0].xyz;
	vec3 y = MODEL_MATRIX[1].xyz;
	vec3 z = MODEL_MATRIX[2].xyz;
	VERTEX += vec3(dot(moved, x) / dot(x, x), dot(moved, y) / dot(y, y), dot(moved, z) / dot(z, z));
}

// For a dwarf's eyes (EYE), the tree as it is, neither thinned nor greyed for the main view.
void fragment() {
	bool eye = CAMERA_VISIBLE_LAYERS == EYE;
	if (!IN_SHADOW_PASS && !eye && thinned_out(FRAGCOORD.xy, thin)) {
		discard;
	}
	float d = clamp(level - world_y, 0.0, 3.0);
	vec3 fade = d < 1.0 ? mix(vec3(1.0), fade1, d)
			: d < 2.0 ? mix(fade1, fade2, d - 1.0)
			: mix(fade2, fade3, d - 2.0);
	// With the level cut on, a little greyer, as its floors are; above the cut a little darker.
	bool cut = level > -1e8 && !eye;
	vec3 own = albedo * tint;
	if (bark > 0.5) {
		own *= bark_tone(own_at);
	}
	ALBEDO = (cut ? greyed(own, 0.8, world_y > cut_y ? 0.95 : 1.05) : own) * (eye ? vec3(1.0) : fade) * open_light * shaded;
	SPECULAR = 0.5 * open_light.g;  // or the night was veiled in grey
	ROUGHNESS = 0.85;
}
