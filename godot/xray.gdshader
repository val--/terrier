// The see-through pass (xray.gd): what terrain hides of a dwarf (and his ground ring), a stone or
// an order marker's top, drawn over that terrain as a flat hatched silhouette. A second pass on the object's material, after
// every opaque object: it draws only where the object is behind what is already drawn (inverted
// depth test), and only where the stencil is still clear, so never over a dwarf or a stone that
// shows (their own pass writes the stencil, xray.gd) nor twice on one pixel (it writes it too).
// The fragment is first moved `margin` towards the camera, so what lies less than that in front
// (a foot sunk in the floor) does not count as hiding it. In level mode, objects under the shown level's floor (`floor_y`) stay
// hidden, as everything under the floor does; in the whole world, those the ground covers (`roofs`): a
// digger levels down, drawn over the grass, read as standing on it.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_inverted, cull_back, shadows_disabled, fog_disabled;
stencil_mode read, write, compare_greater, 1;

uniform vec4 tint : source_color = vec4(1.0, 0.94, 0.66, 0.8);
// The object's own colour, when it has one (a dwarf's, set on his meshes): replaces tint's.
instance uniform vec4 own_tint : source_color = vec4(0.0);
// 0 to 1: how far the silhouette fades from hatched to a faint flat fill (QUIET of tint's alpha).
// A dwarf on a ladder (dwarf_view.gd): in a one-cell shaft the ladder, the rim and the cut's floor
// hide bits of him all the time, and the hatching there is noise.
instance uniform float quiet = 0.0;
const float QUIET = 0.2;
// The height it goes by for being under the floor or the ground, when it is not its own origin's: a dwarf's
// feet, for all that he wears and holds (a pickaxe swung over his head reached the level above).
instance uniform float feet = 1e6;
uniform float margin = 0.12;
uniform float floor_y = -1e6;
// The height of the ground over each column, in levels, a texel each (TerrierView.roofs), and how far
// under it something is covered (slice.rs `buried`).
uniform sampler2D roofs : filter_nearest, hint_default_black;
const float BURIED = 0.6;
// Only the faces looking up (an order marker: its sides lie in the blocks around its own).
uniform bool tops_only = false;
// Only the light ring of a dwarf's ground marker (dwarf_marker.gdshader, same radii), on its quad.
uniform bool ring = false;

varying vec3 world_pos;
varying float origin_y;
varying flat float buried;
varying float up;

// A dwarf's eyes (dwarf_eye.gd SEEN) do not see through the ground.
const uint EYE = 262144u;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	origin_y = min(MODEL_MATRIX[3].y, feet);
	ivec2 column = ivec2(floor(MODEL_MATRIX[3].xz));
	bool inside = all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)));
	buried = floor_y < -1e5 && inside
			&& texelFetch(roofs, column, 0).r * 255.0 - origin_y > BURIED ? 1.0 : 0.0;
	up = normalize(mat3(MODEL_MATRIX) * NORMAL).y;
}

void fragment() {
	if (CAMERA_VISIBLE_LAYERS == EYE || buried > 0.5 || origin_y < floor_y - 0.25 || (tops_only && up < 0.9)) {
		discard;
	}
	vec3 toward = normalize(CAMERA_POSITION_WORLD - world_pos);
	vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * vec4(world_pos + toward * margin, 1.0);
	DEPTH = clip.z / clip.w;
	// Shaded by how much the surface faces the camera, so the figure keeps its shape; diagonal
	// stripes 3 px apart say "behind the wall".
	float facing = clamp(dot(NORMAL, VIEW), 0.0, 1.0);
	float stripe = step(0.5, fract((FRAGCOORD.x + FRAGCOORD.y) / 6.0));
	float alpha = tint.a * mix(0.55, 1.0, stripe);
	if (quiet > 0.0) {
		alpha = mix(alpha, tint.a * QUIET, quiet);
	}
	if (ring) {
		float r = length(UV - 0.5) * 2.0;
		float aa = fwidth(r) * 1.5;
		alpha *= smoothstep(0.56 - aa, 0.6 + aa, r) * (1.0 - smoothstep(0.8 - aa, 0.84 + aa, r));
		facing = 1.0;
		if (alpha < 0.02) {
			discard; // the stencil stays clear off the ring
		}
	}
	ALBEDO = (own_tint.a > 0.0 ? own_tint.rgb : tint.rgb) * mix(0.55, 1.0, facing);
	ALPHA = alpha;
}
