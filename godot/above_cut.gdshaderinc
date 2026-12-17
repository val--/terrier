// What the level cut leaves standing above it outdoors (tree.gdshader, ghost.gdshader).

// Its colour (linear) greyed, so it reads as not on the shown level: `keep` of its hue left (0:
// grey, 1: all), then scaled by `gain` (above 1 lighter, under 1 darker).
vec3 greyed(vec3 c, float keep, float gain) {
	return mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, keep) * gain;
}

// Whether the pixel at `frag` (FRAGCOORD.xy) is left out of something thinned by `share` (0: none,
// 1: all), in a fixed 4x4 pattern that spreads the pixels kept evenly.
bool thinned_out(vec2 frag, float share) {
	const float BAYER[16] = float[](0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);
	ivec2 px = ivec2(frag) % 4;
	return (BAYER[px.y * 4 + px.x] + 0.5) / 16.0 < share;
}
