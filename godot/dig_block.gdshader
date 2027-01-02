shader_type spatial;
// The struck block as it crumbles, on a box round it (dig_feel.gd sets the uniforms): bites out of it, one more a hit, that a ray
// finds inside the box and paints as the broken rock at their back, cracks round them, and a flash on each hit. The ground's mesh is left
// alone. One small draw with no depth write, only while a block is being dug.
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

const int BITES = 8;
// How far a raw wall stands out of the block at most (mesher.rs ROUGH_ROCK): the box goes that far.
const float ROUGH = 0.25;
// How far into the block the bites have gone by the last hit.
const float SINKS = 0.2;
// The broken rock beside the wall's own face: no paler, and darker the deeper. Paler, it read as stones stuck on the block, one more a hit.
const vec3 BROKEN = vec3(0.56, 0.53, 0.49);
const float DEEPEST = 0.2;
#include "res://eyes.gdshaderinc"

// Hits landed / hits needed, 0 to 1, as shown: it catches up with each hit.
uniform float damage = 0.0;
// 0 to 1: how far the colour goes to flash_color.
uniform float flash = 0.0;
// Per block, so each block breaks its own way.
uniform vec3 seed = vec3(0.0);
// The struck side, outward, and where on it the first hit landed, from the block's middle.
uniform vec3 side = vec3(1.0, 0.0, 0.0);
uniform vec3 struck = vec3(0.5, 0.0, 0.0);
// A ramp has cracks alone: its box is a wedge.
uniform bool bitten = true;
// The rock's colour, and the light there.
uniform vec3 rock : source_color = vec3(0.5);
uniform vec3 light = vec3(1.0);
uniform vec4 crack_color : source_color = vec4(0.12, 0.09, 0.08, 0.85);
uniform vec4 flash_color : source_color = vec4(1.0, 0.97, 0.88, 1.0);

varying vec3 local_pos;
varying vec3 world_at;

void vertex() {
	local_pos = VERTEX;
	world_at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

vec3 hash3(vec3 p) {
	p = vec3(dot(p, vec3(127.1, 311.7, 74.7)), dot(p, vec3(269.5, 183.3, 246.1)),
		dot(p, vec3(113.5, 271.9, 124.6)));
	return fract(sin(p) * 43758.5453);
}

// The bite `i`: its middle, on the struck side, and how big it is by now.
vec4 bite(int i) {
	float n = float(i);
	vec3 along = abs(side.y) > 0.5 ? vec3(1.0, 0.0, 0.0) : vec3(-side.z, 0.0, side.x);
	vec3 up = cross(side, along);
	vec3 h = hash3(seed + vec3(n * 1.7, n, 3.0));
	// Round the first one, spread evenly, some over the edges.
	float turn = n * 2.4 + h.x * 0.9;
	float off = i == 0 ? 0.0 : 0.26 + 0.24 * h.y;
	vec3 at = struck + (along * cos(turn) + up * sin(turn)) * off;
	at = clamp(at, vec3(-0.5), vec3(0.5));
	float grown = clamp(damage * float(BITES + 1) - n, 0.0, 1.0) * (1.0 + 0.45 * damage);
	// They sink in as it goes: the whole front of the block is eaten away.
	return vec4(at + side * (0.04 - SINKS * damage), (i == 0 ? 0.24 : 0.19 + 0.09 * h.z) * grown);
}

// The six ways across a dodecahedron: a bite is one, its sides at uneven distances, so that it breaks along flat facets.
const vec3 WAYS[6] = {vec3(0.0, 0.526, 0.851), vec3(0.0, -0.526, 0.851), vec3(0.526, 0.851, 0.0),
	vec3(-0.526, 0.851, 0.0), vec3(0.851, 0.0, 0.526), vec3(0.851, 0.0, -0.526)};

// How far from `to`, off the middle of the bite `n` of size `r`, its side is along `dir`, and which way that looks (`wall`); 0 out of it.
float to_wall(vec3 to, vec3 dir, float r, float n, out vec3 wall) {
	float c = cos(n * 1.3 + seed.x);
	float s = sin(n * 1.3 + seed.x);
	mat3 turn = mat3(vec3(c, 0.0, -s), vec3(0.0, 1.0, 0.0), vec3(s, 0.0, c));
	vec3 t = turn * to;
	vec3 d = turn * dir;
	float way = 9.0;
	wall = vec3(0.0);
	for (int i = 0; i < 6; i++) {
		vec2 off = r * (0.72 + 0.5 * hash3(vec3(n, float(i), seed.y)).xy);
		float at = dot(t, WAYS[i]);
		float go = dot(d, WAYS[i]);
		if (at > off.x || -at > off.y) {
			return 0.0;
		}
		float hit = go > 0.0 ? (off.x - at) / max(go, 1e-5) : (off.y + at) / max(-go, 1e-5);
		if (hit < way) {
			way = hit;
			wall = WAYS[i] * sign(go);
		}
	}
	wall = wall * turn;
	return way;
}

// Where the lines between facets run: the two nearest of points strewn about `p`, and the nearest itself.
vec3 facet(vec3 p, out float edge) {
	vec3 base = floor(p);
	float f1 = 8.0;
	float f2 = 8.0;
	vec3 near = base;
	for (int i = 0; i < 27; i++) {
		vec3 c = base + vec3(float(i % 3 - 1), float(i / 3 % 3 - 1), float(i / 9 - 1));
		float d = length(c + hash3(c) - p);
		if (d < f1) {
			f2 = f1;
			f1 = d;
			near = c;
		} else if (d < f2) {
			f2 = d;
		}
	}
	edge = f2 - f1;
	return near;
}

void fragment() {
	bool ortho = PROJECTION_MATRIX[3][3] == 1.0;
	vec3 look = ortho ? -INV_VIEW_MATRIX[2].xyz : normalize(world_at - CAMERA_POSITION_WORLD);
	// The model only moves, turns and scales the box: its own axes are the world's here.
	vec3 dir = normalize(look / vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz), length(MODEL_MATRIX[2].xyz)));
	vec3 flat_dir = mix(dir, sign(dir + 1e-6) * 1e-4, lessThan(abs(dir), vec3(1e-4)));
	vec3 one = (-0.501 * sign(flat_dir) - local_pos) / flat_dir;
	vec3 p = bitten ? local_pos + flat_dir * max(max(one.x, max(one.y, one.z)), 0.0) : local_pos;
	bool on = !bitten || all(lessThan(abs(p), vec3(0.504)));
	vec3 color = crack_color.rgb;
	float a = 0.0;
	if (on) {
		// Out of one bite after another, to the rock at the back of them.
		bool inside = false;
		float rim = 1.0;
		vec3 q = p;
		vec3 back = side;
		vec4 bites[BITES];
		if (bitten && damage > 0.0) {
			for (int i = 0; i < BITES; i++) {
				bites[i] = bite(i);
			}
			for (int step = 0; step < 4; step++) {
				bool out_ = true;
				for (int i = 0; i < BITES; i++) {
					if (bites[i].w < 0.02) {
						continue;
					}
					vec3 to = q - bites[i].xyz;
					if (step == 0) {
						rim = min(rim, length(to) - bites[i].w);
					}
					if (dot(to, to) > bites[i].w * bites[i].w * 1.7) {
						continue;
					}
					vec3 wall;
					float way = to_wall(to, dir, bites[i].w, float(i), wall);
					if (way > 1e-4) {
						q += dir * (way + 2e-4);
						back = -wall;
						inside = true;
						out_ = false;
					}
				}
				if (out_) {
					break;
				}
			}
		}
		float edge;
		if (inside) {
			vec3 cell = facet(q * 3.5 + seed, edge);
			vec3 h = hash3(cell + 3.0);
			vec3 n = normalize(back + (h - 0.5) * 0.45);
			// By how far in from the block's face, not along the look: aslant, the near edge of a hole was as dark as its bottom.
			float deep = clamp((0.5 - dot(q, side)) * 2.0, 0.0, 1.0);
			// Lit from where one looks, as the lamp on his hat does, and a little from over it.
			float shade = 0.26 + 0.6 * max(dot(n, -dir), 0.0) + 0.3 * n.y;
			shade = max(shade, 0.08) * mix(1.0, DEEPEST, sqrt(deep)) * mix(0.9, 1.1, h.y);
			// A thin lip of fresh rock where it broke.
			float lip = 1.0 - smoothstep(0.0, 0.02, length(q - p));
			color = rock * BROKEN * (shade + 0.3 * lip);
			a = 1.0;
		} else {
			facet(p * 3.4 + seed, edge);
			float cracks = 1.0 - smoothstep(0.02, 0.02 + max(0.022, fwidth(edge) * 1.5), edge);
			// They run a little ahead of the bites.
			float reach = 0.16 + 0.3 * damage;
			float shown = bitten ? 1.0 - smoothstep(reach * 0.5, reach, rim) : step(hash3(floor(p * 2.0) + seed).x, damage);
			a = cracks * shown * crack_color.a * step(0.001, damage);
			color = crack_color.rgb;
		}
	}
	bool eye = CAMERA_VISIBLE_LAYERS == EYE;
	// Before his eyes his lamp lights it, as the ground there (view3d/shaders.rs EYE_SHADE).
	float far = length(world_at - CAMERA_POSITION_WORLD);
	vec3 lit = eye ? (vec3(0.045, 0.05, 0.064) + vec3(0.66, 0.60, 0.51) / (1.0 + far * far / 14.0)) : light;
	float flashes = (eye ? 0.45 : 1.0) * flash * (on ? 1.0 : 0.0);
	ALBEDO = mix(color * lit, flash_color.rgb * lit, flashes);
	ALPHA = mix(a, flash_color.a, flashes);
}
