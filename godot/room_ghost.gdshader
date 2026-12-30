shader_type spatial;
render_mode unshaded, cull_back, shadows_disabled, fog_disabled;
// The ghost dwarf (room_ghost.gd): pale, his shape told by how each face looks at the camera. Drawn over the ground that is still in his room, as its box
// is: his depth is squeezed right before the camera, so he hides himself as he should.

uniform vec3 pale : source_color = vec3(0.98, 0.93, 0.8);
uniform vec3 dark : source_color = vec3(0.36, 0.3, 0.26);

void vertex() {
	vec4 clip = PROJECTION_MATRIX * MODELVIEW_MATRIX * vec4(VERTEX, 1.0);
	clip.z = mix(clip.w, clip.z, 0.02);
	POSITION = clip;
}

void fragment() {
	float lit = dot(normalize(NORMAL), normalize(vec3(0.3, 0.75, 0.6)));
	ALBEDO = mix(dark, pale, smoothstep(-0.35, 0.8, lit));
}
