// Character creator: recolours a base or a piece per colour zone (README "Character creator"),
// generalised from godot/probes/variant_body.gdshader. A zone is a channel of `zone_mask` (r, g,
// b), or with no mask the whole surface (channel r). A recoloured texel keeps the texture's
// shading: the target colour is scaled by the texel's luminance over the zone's reference
// (its mean colour). On a flat material the reference is the material's colour, so the result is
// the target. Double-sided: pieces cut from a body are open shells.
shader_type spatial;
render_mode cull_disabled;

uniform sampler2D albedo_tex : source_color, filter_linear_mipmap, hint_default_white;
uniform vec4 albedo_color : source_color = vec4(1.0);
uniform sampler2D zone_mask : filter_linear_mipmap, hint_default_white;
uniform bool use_mask = false;
uniform vec3 ref_r : source_color = vec3(1.0);
uniform vec3 ref_g : source_color = vec3(1.0);
uniform vec3 ref_b : source_color = vec3(1.0);
uniform vec3 colour_r : source_color = vec3(1.0);
uniform vec3 colour_g : source_color = vec3(1.0);
uniform vec3 colour_b : source_color = vec3(1.0);
// Per channel, 1.0 to recolour, 0.0 to keep the original.
uniform vec3 zone_on = vec3(0.0);
uniform float roughness = 0.9;

float lum(vec3 c) {
	return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

vec3 recolour(vec3 c, vec3 ref, vec3 target, float m) {
	vec3 shaded = min(target * (lum(c) / max(lum(ref), 1e-4)), vec3(1.0));
	return mix(c, shaded, clamp(m, 0.0, 1.0));
}

void fragment() {
	vec3 c = texture(albedo_tex, UV).rgb * albedo_color.rgb;
	vec3 m = use_mask ? texture(zone_mask, UV).rgb : vec3(1.0, 0.0, 0.0);
	m *= zone_on;
	c = recolour(c, ref_r, colour_r, m.r);
	c = recolour(c, ref_g, colour_g, m.g);
	c = recolour(c, ref_b, colour_b, m.b);
	ALBEDO = c;
	ROUGHNESS = roughness;
	METALLIC = 0.0;
}
