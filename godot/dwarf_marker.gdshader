// Ground marker under the dwarf (dwarf_view.gd): a soft shadow disc with a light ring and a thin
// dark rim, so it reads on bright grass and on grey rock. Unshaded, no depth write, no shadow.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

uniform vec4 ring_color : source_color = vec4(1.0, 0.94, 0.66, 0.9);
uniform vec4 rim_color : source_color = vec4(0.16, 0.11, 0.06, 0.45);
uniform vec4 shade_color : source_color = vec4(0.12, 0.09, 0.05, 0.3);

void fragment() {
	float r = length(UV - 0.5) * 2.0; // 0 at the centre, 1 at the quad's edge
	float aa = fwidth(r) * 1.5;
	float ring = smoothstep(0.66 - aa, 0.7 + aa, r) * (1.0 - smoothstep(0.8 - aa, 0.84 + aa, r));
	float rim = smoothstep(0.82 - aa, 0.86, r) * (1.0 - smoothstep(0.9, 0.94 + aa, r));
	float shade = 1.0 - smoothstep(0.2, 0.7, r);
	vec4 c = vec4(shade_color.rgb, shade_color.a * shade);
	c = mix(c, rim_color, rim);
	c = mix(c, ring_color, ring);
	ALBEDO = c.rgb;
	ALPHA = c.a;
}
