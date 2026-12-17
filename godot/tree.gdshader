shader_type spatial;
// A tree's parts (props.gd): lit like the other props, cut by the level like terrain (main.gd
// sets `cut_y` on each part from TerrierView.tree_clip). Nothing above the cut is drawn; through
// the opening the cut leaves, the inside of a part shows as its cut face: its back faces drawn in
// `cap`, lit as a flat top (pale wood in the trunk, dark leaves in the crown). Under the shown
// level's floor it darkens by the depth fade as terrain does (main.gd sets the factors, white
// without a fade).
render_mode cull_disabled, diffuse_burley, specular_schlick_ggx;

uniform vec3 albedo : source_color = vec3(1.0);
uniform vec3 cap : source_color = vec3(1.0);
instance uniform float cut_y = 1e9;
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
	if (world_y > cut_y) {
		discard;
	}
	vec3 color = albedo;
	if (!FRONT_FACING) {
		color = cap;
		NORMAL = normalize((VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
	}
	float d = clamp(level - world_y, 0.0, 3.0);
	vec3 fade = d < 1.0 ? mix(vec3(1.0), fade1, d)
			: d < 2.0 ? mix(fade1, fade2, d - 1.0)
			: mix(fade2, fade3, d - 2.0);
	ALBEDO = color * fade;
	ROUGHNESS = 0.85;
}
