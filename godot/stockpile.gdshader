// A stockpile's floor (main.gd `_tiles`), one square a cell: a faint wash that leaves the grass or the floor in
// sight, and a line painted round the whole of it. `INSTANCE_CUSTOM`: whether each side of the cell is on that
// round, towards -x, +x, -z and +z. Unshaded: its cell's light is in its colour (main.gd `_refresh_items`).
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, shadows_disabled;

uniform vec4 tint : source_color;
const float LINE = 0.075;  // how wide, and how far in from the cell's edge
const float INSET = 0.04;
const float LINE_ALPHA = 0.9;
varying flat vec4 on_edge;
varying flat vec3 light;

void vertex() {
	on_edge = INSTANCE_CUSTOM;
	light = pow(COLOR.rgb, vec3(2.2));
}

void fragment() {
	vec4 off = vec4(UV.x, 1.0 - UV.x, UV.y, 1.0 - UV.y);  // from each side
	vec4 far = mix(vec4(1.0), off, step(0.5, on_edge));
	float near = min(min(far.x, far.y), min(far.z, far.w));
	float aa = max(fwidth(UV.x), fwidth(UV.y));
	float line = smoothstep(INSET - aa, INSET + aa, near) * (1.0 - smoothstep(INSET + LINE - aa, INSET + LINE + aa, near));
	ALBEDO = mix(tint.rgb, vec3(1.0), 0.35 * line) * light;
	ALPHA = mix(tint.a * smoothstep(INSET - aa, INSET + aa, near), LINE_ALPHA, line);
}
