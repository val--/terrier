// A queued ramp order's marker (main.gd _refresh_markers): the wedge of the ramp to come
// (TerrierView.ramp_wedge), over the real world, where the block it is carved from still stands.
// Plain depth testing would hide it inside that block, and drawing it on top of everything would
// show it through the terrain in front. So each fragment is depth-tested where its view ray
// enters the cells the order clears (`box_min` to `box_max`: the target, and the block above when
// the order clears it): those cells' own faces no longer hide it, anything in front of them still
// does. The camera is orthographic, so every view ray runs along the camera's axis. Unshaded, no
// depth write.
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_back, shadows_disabled, fog_disabled;

uniform vec4 tint : source_color = vec4(1.0, 0.5, 0.05, 0.6);
instance uniform vec3 box_min;
instance uniform vec3 box_max;

varying vec3 world_pos;

void vertex() {
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	// Back along the view ray, towards the camera, to where it enters the box.
	vec3 d = normalize(INV_VIEW_MATRIX[2].xyz);
	d += vec3(1e-6) * (step(vec3(0.0), d) * 2.0 - 1.0); // no zero component to divide by
	vec3 t0 = (box_min - world_pos) / d;
	vec3 t1 = (box_max - world_pos) / d;
	vec3 far_t = max(t0, t1);
	float t = max(min(min(far_t.x, far_t.y), far_t.z), 0.0);
	// A little past the box's face, so its own face does not win the depth test.
	vec3 entry = world_pos + d * (t + 0.02);
	vec4 clip = PROJECTION_MATRIX * VIEW_MATRIX * vec4(entry, 1.0);
	DEPTH = clip.z / clip.w;
	ALBEDO = tint.rgb;
	ALPHA = tint.a;
}
