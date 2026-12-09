// Probe only (dwarf variants study): the dwarf's baked Tripo texture recoloured per region.
// `regions` (tools/blender/probe_regions.py) holds a soft mask per region: R beard and hair,
// G tunic, B skin. A region's new colour keeps the texture's shading: the target colour is
// scaled by the texel's luminance over the region's mean luminance.
shader_type spatial;

uniform sampler2D albedo_tex : source_color, filter_linear_mipmap, repeat_disable;
uniform sampler2D regions : filter_linear_mipmap, repeat_disable;
uniform vec3 beard_ref : source_color = vec3(0.669, 0.271, 0.125);
uniform vec3 tunic_ref : source_color = vec3(0.5, 0.134, 0.156);
uniform vec3 skin_ref : source_color = vec3(0.753, 0.525, 0.427);
uniform vec3 beard_color : source_color = vec3(0.669, 0.271, 0.125);
uniform vec3 tunic_color : source_color = vec3(0.5, 0.134, 0.156);
uniform vec3 skin_color : source_color = vec3(0.753, 0.525, 0.427);
uniform float strength = 1.0;

float lum(vec3 c) {
	return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

vec3 recolor(vec3 c, vec3 ref, vec3 target, float m) {
	vec3 shaded = min(target * (lum(c) / max(lum(ref), 1e-4)), vec3(1.0));
	return mix(c, shaded, clamp(m * strength, 0.0, 1.0));
}

void fragment() {
	vec3 c = texture(albedo_tex, UV).rgb;
	vec3 m = texture(regions, UV).rgb;
	c = recolor(c, beard_ref, beard_color, m.r);
	c = recolor(c, tunic_ref, tunic_color, m.g);
	c = recolor(c, skin_ref, skin_color, m.b);
	ALBEDO = c;
	ROUGHNESS = 0.9;
	METALLIC = 0.0;
}
