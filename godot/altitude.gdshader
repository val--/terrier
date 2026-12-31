// How high one looks from (altitude.gd): thin clouds drifting between the camera and the land, a haze at the foot of the screen and on its
// sides, nothing in the middle. The clouds are held to the world, a little nearer than the ground, so they slide by as the view moves.
shader_type canvas_item;
render_mode unshaded;

uniform float strength : hint_range(0.0, 1.0) = 0.0;
// Where the middle of the screen is in the world (x, z), and how far its right and top edges are from there.
uniform vec2 middle;
uniform vec2 to_right;
uniform vec2 to_top;
uniform float clock = 0.0;
// The hour's light (daylight.gd).
uniform vec3 sky = vec3(1.0);

const vec3 HAZE = vec3(0.93, 0.96, 1.0);
// The thin and the thick of a cloud: it stands out on the pale sky as on the grass.
const vec3 THIN = vec3(0.70, 0.79, 0.89);
const vec3 THICK = vec3(1.0);
// Metres a puff of cloud is across, and the wind, in metres a second.
const float PUFF = 24.0;
const vec2 WIND = vec2(1.6, 0.5);
const float NEARER = 1.35;
const mat2 TURNED = mat2(vec2(0.8, 0.6), vec2(-0.6, 0.8));

// In whole numbers: with fractions, the two sides of a square's edge could be rounded apart, and a cloud ended on a straight line.
float hash(ivec2 p) {
	uint n = uint(p.x) * 1597334677u ^ uint(p.y) * 3812015801u;
	n = (n ^ (n >> 15u)) * 2246822519u;
	n = (n ^ (n >> 13u)) * 3266489917u;
	return float((n ^ (n >> 16u)) & 0xffffu) / 65535.0;
}

float noise(vec2 p) {
	vec2 corner = floor(p);
	vec2 f = p - corner;
	f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
	ivec2 i = ivec2(corner);
	return mix(mix(hash(i), hash(i + ivec2(1, 0)), f.x), mix(hash(i + ivec2(0, 1)), hash(i + ivec2(1, 1)), f.x), f.y);
}

void fragment() {
	vec2 at = UV * 2.0 - 1.0;
	// Clear in the middle, all of it at the edges.
	float aside = smoothstep(0.42, 0.98, length(at * vec2(0.95, 1.0)));
	float foot = smoothstep(0.35, 1.05, at.y);
	if (aside > 0.0 || foot > 0.0) {
		vec2 world = middle * NEARER + to_right * at.x - to_top * at.y + WIND * clock;
		vec2 p = world / PUFF;
		// Pushed about, and each finer layer turned, so that no cloud follows the squares it is made on.
		p += (vec2(noise(p * 0.9 + 11.0), noise(p * 0.9 + 47.0)) - 0.5) * 0.5;
		float puffs = 0.46 * noise(TURNED * p) + 0.27 * noise(TURNED * TURNED * p * 2.1 + 7.3) + 0.17 * noise(p * 4.3 + 1.9)
			+ 0.10 * noise(TURNED * p * 8.9 + 4.1);
		float clouds = smoothstep(0.44, 0.60, puffs);
		float haze = max(foot * 0.55, aside * 0.22) * (0.65 + 0.5 * puffs);
		float cover = clouds * aside * 0.85;
		vec3 cloud = mix(THIN, THICK, smoothstep(0.47, 0.62, puffs));
		float all = cover + haze * (1.0 - cover);
		COLOR = vec4(mix(HAZE, cloud, cover / max(all, 0.001)) * sky, all * strength);
	} else {  // nothing shows there: no noise is worked out
		COLOR = vec4(0.0);
	}
}
