// What the wind carries over the meadow (daylight.gd): the pollen of the afternoon, that floats and glints, and in the evening leaves that
// come off a tree now and then, turning as they fall.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://wind.gdshaderinc"

uniform sampler2D roofs : filter_nearest, hint_default_black;
uniform bool leaf = false;
// How many of them there are, 0 to 1, and the hour's light.
uniform float share = 0.0;
uniform vec3 light = vec3(1.0);
// Seconds a leaf is in the air, and it comes off once in REST of them; how far it goes, metres.
const float FALL = 7.0;
const float REST = 4.0;
const float FAR = 5.0;

varying float seen;
varying flat float kind;

void vertex() {
	vec3 home = MODEL_MATRIX[3].xyz;
	float own = fract(sin(dot(home.xz + float(INSTANCE_ID) * 0.137, vec2(12.9898, 78.233))) * 43758.5453);
	float own2 = fract(own * 57.31);
	kind = own2;
	vec3 at = home;
	vec2 corner = VERTEX.xy;
	seen = own2 < share ? 1.0 : 0.0;
	if (leaf) {
		float turn = wind.x / FALL + own * REST;
		float gone = fract(turn);
		seen *= step(mod(floor(turn), REST), 0.5) * smoothstep(0.0, 0.06, gone) * smoothstep(1.0, 0.9, gone) * wind.y;
		float sway = sin(gone * 17.0 + own * 40.0);
		at.xz += WIND_WAY * FAR * gone * (0.6 + 0.8 * own) + vec2(-WIND_WAY.y, WIND_WAY.x) * 0.3 * sway;
		at.y += -(home.y - INSTANCE_CUSTOM.x) * gone + 0.12 * sway * (1.0 - gone);
		// It turns over as it falls: seen on edge it is thin.
		float spin = gone * 14.0 + own * 9.0;
		corner.y *= 0.25 + 0.75 * abs(cos(spin));
		corner = mat2(vec2(cos(spin * 0.6), sin(spin * 0.6)), vec2(-sin(spin * 0.6), cos(spin * 0.6))) * corner;
	} else {
		float t = wind.x * 0.22 + own * 90.0;
		// Along with the wind, over and over the same few metres, out of sight at both ends.
		float gone = fract(wind.x * 0.045 + own);
		at.xz += WIND_WAY * (gone - 0.5) * 6.0 * wind.y + vec2(sin(t), cos(t * 0.8)) * 0.5;
		at.y += 0.35 + 1.5 * own2 / max(share, 0.01) + 0.25 * sin(t * 1.7);
		seen *= smoothstep(0.0, 0.15, gone) * smoothstep(1.0, 0.85, gone) * (0.35 + 0.65 * smoothstep(0.0, 1.0, sin(wind.x * 0.8 + own * 60.0)));
	}
	float roof = texelFetch(roofs, clamp(ivec2(floor(at.xz)), ivec2(0), textureSize(roofs, 0) - 1), 0).r * 255.0;
	seen *= smoothstep(-0.02, 0.05, at.y - roof);
	vec3 from = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	vec4 way = PROJECTION_MATRIX * vec4(from + vec3(corner, 0.0), 1.0);
	POSITION = seen > 0.01 ? way : vec4(2.0, 2.0, 2.0, 1.0);
}

void fragment() {
	vec2 p = UV * 2.0 - 1.0;
	if (leaf) {
		// Pointed at both ends.
		float side = abs(p.y) - 0.55 * (1.0 - p.x * p.x);
		ALPHA = seen * smoothstep(0.08, -0.08, side);
		ALBEDO = mix(vec3(0.50, 0.17, 0.03), vec3(0.62, 0.40, 0.05), kind * 3.0 - floor(kind * 3.0)) * light;
	} else {
		ALPHA = seen * smoothstep(1.0, 0.1, length(p)) * 0.75;
		ALBEDO = vec3(1.0, 0.88, 0.55) * light;
	}
}
