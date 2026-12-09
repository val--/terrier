shader_type spatial;
// The struck block's reaction, on a box just over it (dig_feel.gd sets the uniforms): cracks that
// spread as hits land, a slight darkening, and a flash on each hit. Unshaded, alpha blended, no
// depth write, no shadow: one small transparent draw, only while a block is being dug.
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

// Hits landed / hits needed, 0 to 1.
uniform float damage = 0.0;
// 0 to 1: how far the colour goes to flash_color.
uniform float flash = 0.0;
// Per block, so each block cracks its own way.
uniform vec3 seed = vec3(0.0);
// Crack cells per metre, crack width in metres (never under about 1.5 px on screen), and how
// much damage darkens the whole block.
uniform float cells = 3.0;
uniform float crack_width = 0.03;
uniform float darken = 0.2;
uniform vec4 crack_color : source_color = vec4(0.16, 0.12, 0.1, 0.9);
uniform vec4 flash_color : source_color = vec4(1.0, 0.97, 0.88, 1.0);

varying vec3 local_pos;

void vertex() {
	local_pos = VERTEX;
}

vec3 hash3(vec3 p) {
	p = vec3(dot(p, vec3(127.1, 311.7, 74.7)), dot(p, vec3(269.5, 183.3, 246.1)),
		dot(p, vec3(113.5, 271.9, 124.6)));
	return fract(sin(p) * 43758.5453);
}

void fragment() {
	// 3D cellular pattern in the block's own space: the cell borders are the cracks, and they
	// run on across the box's edges.
	vec3 p = local_pos * cells + seed;
	vec3 base = floor(p);
	float f1 = 8.0;
	float f2 = 8.0;
	vec3 c1 = base;
	vec3 c2 = base;
	for (int z = -1; z <= 1; z++) {
		for (int y = -1; y <= 1; y++) {
			for (int x = -1; x <= 1; x++) {
				vec3 c = base + vec3(float(x), float(y), float(z));
				float d = length(c + hash3(c) - p);
				if (d < f1) {
					f2 = f1;
					c2 = c1;
					f1 = d;
					c1 = c;
				} else if (d < f2) {
					f2 = d;
					c2 = c;
				}
			}
		}
	}
	float edge = (f2 - f1) / cells;
	// A border shows once either cell beside it has cracked; more cells crack as damage grows.
	float cracked = step(min(hash3(c1 + 7.0).x, hash3(c2 + 7.0).x), damage * 0.7);
	float w = max(crack_width, fwidth(edge) * 1.5);
	float crack = (1.0 - smoothstep(w * 0.5, w, edge)) * cracked;
	float a = max(crack * crack_color.a, darken * damage);
	ALBEDO = mix(crack_color.rgb, flash_color.rgb, flash);
	ALPHA = mix(a, flash_color.a, flash);
}
