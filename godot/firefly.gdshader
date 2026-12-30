// The fireflies of the night (daylight.gd): each wanders over its patch of open ground and lights up now and then. By day there are none.
shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled, fog_disabled;

#include "res://wind.gdshaderinc"

uniform sampler2D roofs : filter_nearest, hint_default_black;
// The height of the meadow, about which they live, and how many of them fly.
uniform float ground = 0.0;
uniform float share = 0.0;
const vec3 GLOW = vec3(0.75, 1.0, 0.32);

varying float lit;

void vertex() {
	vec3 home = MODEL_MATRIX[3].xyz;
	float own = fract(sin(dot(home.xz, vec2(12.9898, 78.233))) * 43758.5453);
	float t = wind.x * 0.35 + own * 90.0;
	vec3 at = home + vec3(sin(t) + 0.5 * sin(t * 2.3 + 1.0), 0.0, cos(t * 0.8) + 0.5 * sin(t * 1.9 + own * 7.0)) * 1.3;
	float roof = texelFetch(roofs, clamp(ivec2(floor(at.xz)), ivec2(0), textureSize(roofs, 0) - 1), 0).r * 255.0;
	at.y = ground + 0.55 + 0.3 * sin(t * 1.7);
	lit = own < share && abs(roof - ground) < 0.5 ? smoothstep(0.1, 0.9, sin(wind.x * 1.1 + own * 60.0)) : 0.0;
	// Towards the camera, and never under two pixels wide.
	vec3 from = (VIEW_MATRIX * vec4(at, 1.0)).xyz;
	vec4 way = PROJECTION_MATRIX * vec4(from + vec3(VERTEX.xy, 0.0), 1.0);
	POSITION = lit > 0.0 ? way : vec4(2.0, 2.0, 2.0, 1.0);
}

void fragment() {
	float far = length(UV - 0.5) * 2.0;
	float core = smoothstep(0.28, 0.12, far);
	ALBEDO = GLOW * (core + 0.35 * pow(max(1.0 - far, 0.0), 2.0)) * lit;
}
