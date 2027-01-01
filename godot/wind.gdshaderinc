// The wind in the trees (tree.gdshaderinc) and in what grows on the meadow (view3d/shaders.rs `stands`): a light
// breeze whose gusts cross the country one after the other. `wind`: the game's time (it holds still while
// paused) and the wind's strength, 0 for none (main.gd set_wind).
global uniform vec2 wind;

const vec2 WIND_WAY = vec2(0.93, 0.37);

// How the wind leans what stands at `at` (x, z), 1 long at the most: along its way, with a little across.
// `time`: wind.x, or slower for what is heavy.
vec2 lean(vec2 at, float time) {
	float along = dot(at, WIND_WAY);
	float across = dot(at, vec2(-WIND_WAY.y, WIND_WAY.x));
	float gust = 0.5 + 0.5 * sin(along * 0.32 - time * 1.15 + 0.9 * sin(across * 0.21 + time * 0.13));
	float sway = sin(time * 2.3 - along * 0.9 + across * 0.7);
	return wind.y * (WIND_WAY * (0.15 + 0.6 * gust * gust + 0.25 * sway * (0.3 + 0.7 * gust))
			+ vec2(-WIND_WAY.y, WIND_WAY.x) * 0.12 * sin(time * 1.7 + across * 1.3));
}
