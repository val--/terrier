shader_type spatial;
// A tree's parts (props.gd): lit like the other props, cut by the level like terrain (main.gd
// sets `cut_y` on each part from TerrierView.tree_clip). Nothing above the cut is drawn; through
// the opening the cut leaves, a part shows its cut face, flat in the cut's plane: where the view
// ray crosses that plane inside the part (`ball`, `dims`: the part's shape), its back faces are
// drawn there in `cap`, lit as a flat top (pale wood in the trunk, dark leaves in the crown), so
// what lies inside a part under the cut (the trunk in the crown) stays hidden under the cap. The
// trunk's cap lies `lift` over the crown's, so it shows as a ring of wood in the crown's.
// Under the shown level's floor it darkens by the depth fade as terrain does (main.gd sets the
// factors, white without a fade). A crown hiding something from the camera is thinned
// (`thin`, main.gd: that share of its pixels left out, in a fixed pattern; never its shadow).
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;

uniform vec3 albedo : source_color = vec3(1.0);
uniform vec3 cap : source_color = vec3(1.0);
// The part's mesh: a sphere (`ball`: radius, height) or a cylinder or cone (bottom radius,
// height, top radius), centred on its origin.
uniform bool ball = false;
uniform vec3 dims = vec3(1.0);
uniform float lift = 0.0;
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

bool inside(vec3 p) {
	if (ball) {
		vec3 s = p / vec3(dims.x, dims.y * 0.5, dims.x);
		return dot(s, s) <= 1.0;
	}
	float t = p.y / dims.y + 0.5;
	return t >= 0.0 && t <= 1.0 && length(p.xz) <= mix(dims.x, dims.z, t);
}

void fragment() {
	// Uncut, a part's back faces never show: dropped before any work.
	if (world_y > cut_y || (!FRONT_FACING && cut_y > 1e8)) {
		discard;
	}
	const float BAYER[16] = float[](0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
	ivec2 px = ivec2(FRAGCOORD.xy) % 4;
	if (!IN_SHADOW_PASS && (BAYER[px.y * 4 + px.x] + 0.5) / 16.0 < thin) {
		discard;
	}
	vec3 color = albedo;
	float y = world_y;
	DEPTH = FRAGCOORD.z;
	if (!FRONT_FACING && !IN_SHADOW_PASS) {
		// Where this pixel's view ray crosses the cut's plane (view space).
		y = cut_y + lift;
		vec3 n = (VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz;
		vec3 o = (VIEW_MATRIX * vec4(0.0, y, 0.0, 1.0)).xyz;
		vec3 ray = PROJECTION_MATRIX[3][3] > 0.5 ? vec3(0.0, 0.0, -1.0) : normalize(VERTEX);
		vec3 q = VERTEX + ray * dot(o - VERTEX, n) / dot(ray, n);
		if (!inside((inverse(MODEL_MATRIX) * INV_VIEW_MATRIX * vec4(q, 1.0)).xyz)) {
			discard;
		}
		vec4 clip = PROJECTION_MATRIX * vec4(q, 1.0);
		DEPTH = clip.z / clip.w;
		color = cap;
		NORMAL = n;
		LIGHT_VERTEX = q;  // lit and shadowed there, not deep in the part
	}
	float d = clamp(level - y, 0.0, 3.0);
	vec3 fade = d < 1.0 ? mix(vec3(1.0), fade1, d)
			: d < 2.0 ? mix(fade1, fade2, d - 1.0)
			: mix(fade2, fade3, d - 2.0);
	ALBEDO = color * fade;
	ROUGHNESS = 0.85;
}
