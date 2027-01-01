// The shadows of clouds that cross the open country with the wind, on the ground (view3d/shaders.rs `SHARED`) and on the trees (tree.gdshaderinc): soft, and
// a little blue, as the sky is all that lights them. After wind.gdshaderinc.

// How much of the light the middle of one takes (daylight.gd HOURS: most about noon).
global uniform float cloud_shade;

float speck(ivec2 p) {
	uint h = uint(p.x) * 0x9e3779b1u + uint(p.y) * 0x85ebca77u;
	h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
	h = (h ^ (h >> 12u)) * 0x297a2d39u;
	return float((h ^ (h >> 15u)) & 4095u) / 4095.0;
}

float drift(vec2 at) {
	ivec2 i = ivec2(floor(at));
	vec2 t = smoothstep(vec2(0.0), vec2(1.0), fract(at));
	return mix(mix(speck(i), speck(i + ivec2(1, 0)), t.x),
			mix(speck(i + ivec2(0, 1)), speck(i + ivec2(1, 1)), t.x), t.y);
}

// The light left at `at`.
vec3 clouds(vec2 at) {
	vec2 from = at - WIND_WAY * wind.x * 0.7;
	float cover = 0.75 * drift(from / 15.0 + 7.0) + 0.25 * drift(from / 5.5 + 31.0);
	return vec3(1.0) - vec3(1.12, 1.0, 0.72) * cloud_shade * smoothstep(0.48, 0.70, cover);
}
