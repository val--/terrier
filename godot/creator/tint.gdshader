// Character creator: recolours a base or a piece per colour zone (docs/creator.md "Character creator"),
// generalised from a first probe's. A zone is a channel of `zone_mask` (r, g,
// b), or with no mask the whole surface (channel r). A recoloured texel keeps the texture's
// shading and its own colour variation: each channel of the target is scaled by that channel of
// the texel over the zone's reference (its mean colour, in linear light), so the zone's average texel gets the target and a
// texel warmer or redder than the average (cheeks, lips, knuckles) stays as much warmer or redder.
// How far a texel's colour may stray from the reference's, relative to its brightness, is
// bounded (CHROMA_MIN, CHROMA_MAX), so a speck of another colour in a zone does not blow up; a
// painted thing (a hard hat) keeps little of it (`own_hue`), or its paint looked stained. A
// luminance-only transfer (the former one) gave every texel the target's exact chroma: the skin
// lost the texture's warmth and read grey under the game's sky light. On a flat material the
// reference is the material's colour, so the result is the target. No channel is pushed past HIGHLIGHT_TOP:
// once the brightest channel passes HIGHLIGHT_KNEE, it eases towards that without reaching it
// (`highlight`), every channel keeping its share, so a light target keeps its hue and its
// highlights instead of clipping to white, in the sun too (pale skins and buckles burnt out). Double-sided: pieces cut from a body are open shells.
//
// On a base with body regions (base.json `regions`), the regions whose bit is set in
// `hidden_regions` are not drawn (the parts under pieces covering them). The region map holds
// id x 25 per texel and is read unfiltered, so ids never blend. 0, the default and the value on
// bases without regions, draws everything.
shader_type spatial;
render_mode cull_disabled;
// In the game, no see-through silhouette covers what is drawn here (godot/xray.gd).
stencil_mode write, compare_always, 1;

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
// How much of the texture's own hues the tint keeps.
uniform float own_hue = 1.0;
uniform sampler2D region_map : filter_nearest, hint_default_black;
// The channel of `region_map` holding the ids (1 in r, g or b).
uniform vec3 region_pick = vec3(1.0, 0.0, 0.0);
// Bit `id` set: region `id` is not drawn.
uniform int hidden_regions = 0;
// A piece of plain-coloured surfaces joined (joined.gd): `albedo_color`, `colour_r`, and whether it takes that and its roughness, of each,
// UV.x saying which.
const int PARTS = 16;
uniform bool parts = false;
uniform vec4 part_color[PARTS] : source_color;
uniform vec4 part_colour[PARTS] : source_color;
uniform vec2 part_look[PARTS];

// Where the highlight roll-off starts: the value of the target's brightest channel, scaled.
const float HIGHLIGHT_KNEE = 0.58;  // of the top
// What it eases towards.
const float HIGHLIGHT_TOP = 0.78;
// The channels of `zone_mask` that are skin: it burnt out in the sun, a bald pate first, so it eases towards a
// lower luminance instead, whatever its hue: a darker skin stays darker than a lighter one.
uniform vec3 skin = vec3(0.0);
const float SKIN_TOP = 0.34;
// How far away from the eye a normal may point (the cosine): at an outline it does a little, all in order.
const float AWAY = -0.15;
// Bounds of a texel's chroma relative to the reference (per channel, brightness divided out).
const float CHROMA_MIN = 0.5;
const float CHROMA_MAX = 2.0;

float lum(vec3 c) {
	return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// `p` passed through as is up to HIGHLIGHT_KNEE, then easing towards `top` without reaching it
// (same value and slope at the knee).
float highlight(float p, float top) {
	float knee = HIGHLIGHT_KNEE * top;
	if (p <= knee) {
		return p;
	}
	float room = top - knee;
	return knee + room * (1.0 - exp(-(p - knee) / room));
}

vec3 recolour(vec3 c, vec3 ref, vec3 target, float m, float is_skin) {
	float s = lum(c) / max(lum(ref), 1e-4);
	// The texel's own chroma against the reference's: 1 where it has the reference's hue.
	vec3 chroma = clamp(c / max(ref, vec3(1e-4)) / max(s, 1e-4), CHROMA_MIN, CHROMA_MAX);
	vec3 shaded = target * mix(vec3(1.0), chroma, own_hue) * s;
	float peak = is_skin > 0.5 ? lum(shaded) : max(shaded.r, max(shaded.g, shaded.b));
	shaded *= highlight(peak, is_skin > 0.5 ? SKIN_TOP : HIGHLIGHT_TOP) / max(peak, 1e-4);
	return mix(c, shaded, clamp(m, 0.0, 1.0));
}

void fragment() {
	if (hidden_regions != 0) {
		int region = int(round(dot(texture(region_map, UV).rgb, region_pick) * 255.0 / 25.0));
		if (((hidden_regions >> region) & 1) != 0) {
			discard;
		}
	}
	// A crumpled fold (a sleeve's, at a bent shoulder) can show a face whose normal, smoothed with its neighbours', points
	// away from the eye: a dark spot on the cloth. It is lit from this side.
	if (dot(NORMAL, VIEW) < AWAY) {
		NORMAL = reflect(NORMAL, VIEW);
	}
	METALLIC = 0.0;
	if (parts) {
		int part = clamp(int(round(UV.x)), 0, PARTS - 1);
		vec3 plain = part_color[part].rgb;
		ALBEDO = recolour(plain, plain, part_colour[part].rgb, part_look[part].x, 0.0);
		ROUGHNESS = part_look[part].y;
	} else {
		vec3 c = texture(albedo_tex, UV).rgb * albedo_color.rgb;
		vec3 m = use_mask ? texture(zone_mask, UV).rgb : vec3(1.0, 0.0, 0.0);
		m *= zone_on;
		c = recolour(c, ref_r, colour_r, m.r, skin.r);
		c = recolour(c, ref_g, colour_g, m.g, skin.g);
		c = recolour(c, ref_b, colour_b, m.b, skin.b);
		ALBEDO = c;
		ROUGHNESS = roughness;
	}
}
