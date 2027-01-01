// A stockpile's floor (ground_items.gd `_tiles`), one square a cell: the ground trodden by the haulers, darkened by the
// light's own colour, so it is as lit as the floor it lies on, by day or by a torch. `COLOR`: what is left of the
// floor's; `INSTANCE_CUSTOM`: whether each side of the cell is on the stockpile's edge, towards -x, +x, -z and +z:
// there logs lie, and the ground is whole outside them.
shader_type spatial;
render_mode unshaded, blend_mul, depth_draw_never, shadows_disabled;

const float INSET = 0.07;  // ground_items.gd `RAIL_IN`
varying flat vec4 on_edge;
varying flat vec3 trodden;
varying vec2 at;

float speck(vec2 p) {
	uvec2 u = uvec2(ivec2(p));
	uint h = u.x * 0x9e3779b1u + u.y * 0x85ebca77u;
	h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
	h = (h ^ (h >> 12u)) * 0x297a2d39u;
	return float((h ^ (h >> 15u)) & 0xffffu) / 65535.0;
}

float drift(vec2 p) {
	vec2 i = floor(p);
	vec2 t = smoothstep(vec2(0.0), vec2(1.0), fract(p));
	return mix(mix(speck(i), speck(i + vec2(1.0, 0.0)), t.x), mix(speck(i + vec2(0.0, 1.0)), speck(i + vec2(1.0)), t.x), t.y);
}

void vertex() {
	on_edge = INSTANCE_CUSTOM;
	trodden = pow(COLOR.rgb, vec3(2.2));
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	vec4 off = vec4(UV.x, 1.0 - UV.x, UV.y, 1.0 - UV.y);  // from each side
	vec4 far = mix(vec4(1.0), off, step(0.5, on_edge));
	float near = min(min(far.x, far.y), min(far.z, far.w));
	float aa = max(fwidth(UV.x), fwidth(UV.y));
	float worn = 0.78 + 0.22 * smoothstep(0.3, 0.6, 0.6 * drift(at * 1.7) + 0.4 * drift(at * 4.3 + 9.0));
	// The dark at the logs' foot.
	float foot = 1.0 - 0.3 * (1.0 - smoothstep(INSET, INSET + 0.12, near));
	ALBEDO = mix(vec3(1.0), mix(vec3(1.0), trodden, worn) * foot, smoothstep(INSET - aa, INSET + aa, near));
}
