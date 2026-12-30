// The mist of the early morning (daylight.gd): thin sheets one over the other that drift with the wind, over the meadow and what is lower, thinner where
// the ground rises through them.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://wind.gdshaderinc"

uniform sampler2D roofs : filter_linear, repeat_disable, hint_default_black;
uniform vec3 color : source_color = vec3(1.0);
uniform float thick = 0.0;
// How thick this one is, and where in the noise it is.
instance uniform vec2 sheet = vec2(0.3, 0.0);

varying vec3 at;

float toss(vec2 p) {
	uvec2 i = uvec2(ivec2(p) + 4096);
	uint n = i.x * 1597334677u ^ i.y * 3812015801u;
	n = (n ^ (n >> 15u)) * 2246822519u;
	n = (n ^ (n >> 13u)) * 3266489917u;
	return float((n ^ (n >> 16u)) & 0xffffu) / 65535.0;
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = p - i;
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(toss(i), toss(i + vec2(1.0, 0.0)), f.x), mix(toss(i + vec2(0.0, 1.0)), toss(i + vec2(1.0, 1.0)), f.x), f.y);
}

void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 wide = vec2(textureSize(roofs, 0));
	float over = at.y - texture(roofs, at.xz / wide).r * 255.0;
	vec2 p = at.xz - WIND_WAY * wind.x * 0.28 + sheet.y;
	float puffs = 0.55 * noise(p / 11.0) + 0.30 * noise(p / 4.6 + 9.0) + 0.15 * noise(p / 1.9 + 31.0 + wind.x * 0.03);
	float bank = smoothstep(0.38, 0.68, puffs);
	vec2 rim = min(at.xz, wide - at.xz);
	float soft = smoothstep(0.0, 0.5, over) * smoothstep(3.2, 2.2, over) * smoothstep(0.0, 3.0, min(rim.x, rim.y));
	ALBEDO = color;
	ALPHA = sheet.x * thick * soft * (0.03 + 0.97 * bank);
}
