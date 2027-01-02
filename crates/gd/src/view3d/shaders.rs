//! The texts of the ground's shaders: the whole world's, a dwarf's eyes', the level cut's, the planning view's, the caps', and what they share.

/// The chunk material in the whole world: sRGB vertex colours, roughness 0.95, and the meadow's
/// shades (`meadow_style`): its grass deeper, drifting between two greens, lighter the higher it
/// lies, darker on the slopes, with faint tile lines on every flat top.
pub(super) const WHOLE_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;

// Not cut: `drawn` leaves every height as it is.
uniform float level = 1e6;
uniform float share = 1.0;
// The grass's gain and the share of its hue left; its slopes' gain, over it.
uniform vec4 meadow = vec4(1.0);
uniform vec3 slope = vec3(1.0);
// The land's middle height (`TerrierView::update_roofs`), how much lighter a level over it is, and
// how far down and up that goes (levels).
uniform float middle = 0.0;
uniform float rise = 0.0;
uniform vec2 rise_reach = vec2(1.0);
// `meadow_style::LEE`, `TO_SUN`.
uniform vec3 lee = vec3(1.0);
uniform vec3 to_sun = vec3(0.0, 1.0, 0.0);
uniform float grid = 0.0;
// The sky's light now, a share of noon's (`TerrierView::set_sky`).
uniform vec3 sky_share = vec3(1.0);
uniform vec3 outdoors = vec3(1.0);
// The dwarves' lamps at night (`TerrierView::set_lamps`), as in the cut.
uniform vec4 lamps[LAMPS];
uniform vec2 beams[LAMPS];
uniform int lamp_count = 0;
uniform vec3 lamp_color = vec3(1.0);
uniform float lamp_reach = 1.0;
uniform float lamp_behind = 1.0;

// Their light on open ground, where nothing much stands in its way.
float lantern(vec3 at, vec3 normal) {
	float sum = 0.0;
	for (int i = 0; i < lamp_count; i++) {
		vec3 to = lamps[i].xyz - at;
		float far = length(to);
		if (far < lamp_reach) {
			float near = 1.0 - far * far / (lamp_reach * lamp_reach);
			float ahead = dot(-to.xz, beams[i]) / max(length(to.xz), 0.6);
			sum += lamps[i].w * near * near * (0.3 + 0.7 * max(dot(normal, to) / max(far, 1e-3), 0.0))
					* mix(lamp_behind, 1.0, smoothstep(-0.1, 0.8, ahead));
		}
	}
	return 1.0 - exp(-1.6 * sum);
}

varying vec3 face;
varying vec3 world_pos;

void vertex() {
	if (UV.y > 2.5) {
		VERTEX = stands(VERTEX, UV.y, abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y / away(PROJECTION_MATRIX, (VIEW_MATRIX * MODEL_MATRIX * vec4(rooted(VERTEX.xz, UV.x), 1.0)).z))
				? blown(VERTEX, UV.y, UV.x + 1.0) : vec3(0.0);
	}
	if (flame(UV.y)) {
		VERTEX = flicker(VERTEX, UV.x);
	}
	face = NORMAL;
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	if (!OUTPUT_IS_SRGB) {
		COLOR.rgb = mix(pow((COLOR.rgb + vec3(0.055)) * (1.0 / (1.0 + 0.055)), vec3(2.4)),
				COLOR.rgb * (1.0 / 12.92), lessThan(COLOR.rgb, vec3(0.04045)));
	}
}

void fragment() {
	vec2 px = abs(fract(world_pos.xz + 0.5) - 0.5) / max(fwidth(world_pos.xz), vec2(1e-5));
	vec3 albedo = COLOR.rgb;
	vec3 width = fwidth(world_pos);
	bool turf = COLOR.a < 0.75 && !bare(UV.y, world_pos, face, max(width.x, max(width.y, width.z)), albedo);
	if (turf) {  // grass (`mesher::GRASS_ALPHA`)
		float grey = dot(albedo, vec3(0.2126, 0.7152, 0.0722));
		albedo = mix(vec3(grey), albedo, meadow.a) * meadow.rgb * ground_tint(world_pos.xz)
				* (UV.y < 1.5 ? lawn(world_pos, face, max(width.x, max(width.y, width.z))) : 1.0);
		albedo *= mix(slope, vec3(1.0), smoothstep(0.62, 0.97, face.y));
		albedo *= 1.0 + rise * clamp(world_pos.y - middle, -rise_reach.x, rise_reach.y);
	}
	if (!turf && UV.y < 1.5) {  // no grass, no ladder
		vec3 normal = normalize(face);
		albedo *= COLOR.b > COLOR.r && !smoothed(UV.y) ? mountain(world_pos, normal, COLOR.a) : clouds(world_pos.xz);
		albedo *= smoothed(UV.y) ? dressed(world_pos, width, COLOR.b > COLOR.r, normal)
				: wound(UV.y) ? vec3(1.0) : matter(world_pos, width, COLOR.b > COLOR.r, normal);
		float turned = smoothstep(0.1, -0.25, dot(face, to_sun));
		albedo *= mix(vec3(1.0), lee, turned);
		if (outer(world_pos, face)) {  // the world's own shaded sides: a wall of ink from behind
			albedo *= mix(vec3(1.0), vec3(1.75, 1.62, 1.45), turned);
		}
		NORMAL = normalize((VIEW_MATRIX * vec4(normal, 0.0)).xyz);
	}
	if (face.y > 0.9 && UV.y < 2.5) {
		albedo *= 1.0 - grid * (1.0 - clamp(min(px.x, px.y) - 0.5, 0.0, 1.0));
	}
	vec3 by_lamps = vec3(0.0);
	if (night > 0.0 && lamp_count > 0) {
		by_lamps = albedo * lamp_color * lantern(world_pos, normalize(face)) * night;
	}
	albedo *= outdoors;
	float gone = misty(world_pos, face, 5.0);
	ALBEDO = albedo * (1.0 - gone);
	EMISSION = mist * gone + (flame(UV.y) ? COLOR.rgb * FLAME_SHINE : vec3(0.0)) + by_lamps;
	if (turf) {
		EMISSION += dewdrops(world_pos, width);
	}
	if (UV.y > 5.5) {  // a stone or a stump in a tree's shade was a dark hole in the grass
		EMISSION += albedo * vec3(0.17, 0.15, 0.11) * sky_share;
	}
	SPECULAR = 0.5 * (1.0 - gone);
	SPECULAR *= outdoors.g;
	ROUGHNESS = 0.95;
}
"#;

/// Through a dwarf's eyes (`TerrierView::set_eye`), at the end of the whole world's shader: under a roof the sun does not shine, whatever level
/// the main view is cut at. It is dim there, and a lantern where he stands lights what is near him.
pub(super) const EYE_SHADE: &str = r#"
	SPECULAR = 0.5 * (1.0 - gone);
	vec3 before = world_pos + 0.3 * side_of(UV.y, face);
	float dark = under(before.xz, world_pos.y);
	if (dark > 0.5) {
		float round_ = 0.0;
		for (int i = 0; i < 8; i++) {
			round_ += under(before.xz + vec2(cos(float(i) * 0.785), sin(float(i) * 0.785)) * (0.7 + 0.5 * float(i & 1)), world_pos.y);
		}
		dark = 0.35 + 0.65 * round_ / 8.0;
		vec3 to = CAMERA_POSITION_WORLD - world_pos;
		float far = length(to);
		float shine = (0.45 + 0.55 * max(dot(normalize(face), to / max(far, 0.01)), 0.0)) / (1.0 + far * far / 14.0);
		EMISSION -= by_lamps * dark;  // others', through the rock
		EMISSION += ALBEDO / max(outdoors, vec3(1e-3)) * dark * (vec3(0.045, 0.05, 0.064) + vec3(0.60, 0.55, 0.47) * shine);
		ALBEDO *= 1.0 - dark;
		SPECULAR *= 1.0 - dark;
	}
"#;

pub(super) const EYE_ROOFS: &str = r#"uniform sampler2D roofs : filter_nearest, hint_default_black;

// 1 where a block at least lies over the height `y` in the column at `at`.
float under(vec2 at, float y) {
	ivec2 column = ivec2(floor(at));
	bool on_map = all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)));
	return on_map && y < texelFetch(roofs, column, 0).r * 255.0 - 0.99 ? 1.0 : 0.0;
}

void fragment() {"#;

/// The chunk material in level mode: the whole world's vertex colours and roughness, plus the cut, its floor grid and depth fade
/// (`cut_style::GRID`, `cut_style::depth_factor`). `UV.x` is the
/// vertex's block level, `UV.y` 1 on a ramp's faces (`mesher::MeshData::ramps`).
pub(super) const CUT_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx;

// Blocks above `level` are dropped whole: their faces collapse to a point, so they cost no
// fragments and cast no shadow. The faces left are cut at the height `cut_y`, but for those of
// the level's own ramps: their low end is on the level's floor, they lead up out of it, so they
// stay whole (the caps add their sides that cut blocks hid, `mesher::build_caps`).
uniform float level = 0.0;
uniform float cut_y = 0.4;
// The share of its height the shown level is drawn at (`walls::Cut`); its ladders stand whole.
uniform float share = 1.0;
// How far the rim still is over where it goes (`TerrierView::set_rim`): the floors darken as it moves.
uniform float lag = 0.0;
// The grass under the shown level (its gain, and the share of its hue left), and the level's own.
uniform vec4 meadow = vec4(1.0);
uniform vec4 hill = vec4(1.0);
// Tile lines on the floors (the tops of the blocks one level down and lower): how much they
// darken.
uniform float grid = 0.0;
uniform float meadow_grid = 0.0;
// The blocks' edges on the walls, with a tool that digs: how much they show, 0 with the others, and their gain.
uniform float wall_grid = 0.0;
uniform float block_edge = 1.0;
// Under the level's floor, the depth fade (`cut_style::depth_factor`, which sets `steps` and
// `cool`): by steps, so one, two and three or more levels down read apart (the tops of blocks are
// whole levels down, walls go from step to step). Each step keeps that much of the perceived
// brightness (sRGB), cooled with depth. Every factor is at most 1 and the specular reflection
// fades as much (the sky's reflection would otherwise lift the dark floors to a pale haze): the
// fade only ever darkens.
uniform vec3 steps = vec3(1.0);
uniform vec3 cool = vec3(1.0);
// The ground under the open sky, where nobody dug, keeps `open_steps` instead (`cut_style::open_factor`),
// and most of its hue: only what is dug or covered goes dark. `roofs`: `TerrierView::roofs`.
uniform vec3 open_steps = vec3(1.0);
uniform vec3 open_cool = vec3(1.0);
uniform sampler2D roofs : filter_nearest, hint_default_black;
// The lamps on the dwarves' hats and the torches (`TerrierView::set_lamps`): where each is and how strong; the way it
// points (x, z). They shine on what has ground over it, which keeps `gloom` of the day's light, and the
// shown level's blocks (`solid`) stop them.
uniform vec4 lamps[LAMPS];
uniform vec2 beams[LAMPS];
uniform int lamp_count = 0;
// The dwarves that may stand in a torch's light (`TerrierView::set_figures`), POINTS each: his waist, his
// head, his two hands, his two feet, then two bars of what he holds, `w` how thick, 0 for none.
uniform vec4 figures[FIGURES * POINTS];
uniform int figure_count = 0;
uniform vec3 lamp_color = vec3(1.0);
uniform float lamp_reach = 1.0;
uniform float lamp_behind = 1.0;
uniform vec3 gloom = vec3(1.0);
// The hour's light under the open sky, of the engine's, which stays that of noon (`TerrierView::set_sky`).
uniform vec3 outdoors = vec3(1.0);
uniform float gloom_lee = 1.0;
uniform vec3 to_sun = vec3(0.0, 1.0, 0.0);
uniform sampler2D solid : filter_nearest, hint_default_black;
// How much of the day's light reaches the shown level's cells (`daylight.rs`), and its colour where little does.
uniform sampler2D day : filter_nearest, hint_default_white;
uniform vec3 day_cool = vec3(1.0);

// From cell to cell; the full blocks, which have none, do not count.
float daylight(vec2 at) {
	vec2 corner = floor(at - 0.5);
	vec2 along = at - 0.5 - corner;
	float sum = 0.0;
	float all = 0.0;
	for (int i = 0; i < 4; i++) {
		ivec2 off = ivec2(i & 1, i >> 1);
		ivec2 cell = ivec2(corner) + off;
		if (any(lessThan(cell, ivec2(0))) || any(greaterThanEqual(cell, textureSize(day, 0)))) {
			continue;
		}
		vec2 part = mix(1.0 - along, along, vec2(off));
		float share_ = part.x * part.y * (1.0 - texelFetch(solid, cell, 0).r);
		sum += share_ * texelFetch(day, cell, 0).r;
		all += share_;
	}
	return all > 0.001 ? sum / all : 1.0;
}

// Whether no block of the shown level stands between two points of it (x, z), cell after cell.
bool in_sight(vec2 from, vec2 to) {
	ivec2 cell = ivec2(floor(from));
	ivec2 last = ivec2(floor(to));
	vec2 way = to - from;
	ivec2 dir = ivec2(sign(way));
	vec2 each = 1.0 / max(abs(way), vec2(1e-5));
	vec2 next = (vec2(cell) + max(sign(way), vec2(0.0)) - from) * sign(way) * each;
	for (int i = 0; i < 14 && cell != last; i++) {
		if (next.x < next.y) {
			cell.x += dir.x;
			next.x += each.x;
		} else {
			cell.y += dir.y;
			next.y += each.y;
		}
		if (texelFetch(solid, cell, 0).r > 0.5) {
			return false;
		}
	}
	return true;
}

// The share of a lamp at `to`, GLOWS wide on each side, seen from `from`: the light ends softly past a corner,
// the softer the farther from it. Its two ends first: nearly everywhere they agree.
const float GLOWS = 0.14;

float seen(vec2 from, vec2 to) {
	vec2 way = to - from;
	vec2 across = vec2(-way.y, way.x) / max(length(way), 1e-3) * GLOWS;
	bool one = in_sight(from, to - across);
	bool other = in_sight(from, to + across);
	if (one == other) {
		return one ? 1.0 : 0.0;
	}
	float sum = 0.5;
	for (int k = -3; k <= 3; k++) {
		sum += in_sight(from, to + across * float(k) * 0.25) ? 1.0 : 0.0;
	}
	return smoothstep(0.0, 1.0, sum / 8.0);
}

// How far `p` is from the line `a` to `b`.
float from_line(vec2 p, vec2 a, vec2 b) {
	vec2 way = b - a;
	return length(p - a - way * clamp(dot(p - a, way) / max(dot(way, way), 1e-5), 0.0, 1.0));
}

// The share of the light of the torch at `from` that the dwarves let through to `at`. Each is drawn on an
// upright board through him, facing the torch: his trunk, head, hat and limbs, as they are now, DWARF of their
// model's size (dwarf_view.gd `SIZE`). The farther
// behind him, the softer the edge: a flame is no point.
const float DWARF = 0.75;
float past_figures(vec3 at, vec3 from) {
	float light = 1.0;
	for (int f = 0; f < figure_count; f++) {
		int k = f * POINTS;
		vec3 waist = figures[k].xyz;
		vec2 way = waist.xz - from.xz;
		float far = max(length(way), 0.05);
		way /= far;
		vec2 ray = at.xz - from.xz;
		float ahead = dot(ray, way);
		if (ahead < far + 0.02) {
			continue;
		}
		vec2 across = vec2(-way.y, way.x);
		float s = far / ahead;
		vec2 p = vec2(dot(ray, across) * s, mix(from.y, at.y, s));
		if (abs(p.x) > 0.7 || p.y > waist.y + 1.1) {
			continue;
		}
		vec2 board[POINTS];
		for (int i = 0; i < POINTS; i++) {
			board[i] = vec2(dot(figures[k + i].xz - from.xz, across), figures[k + i].y);
		}
		vec2 chest = mix(board[0], board[1], 0.55);
		float d = from_line(p, board[0], chest) - 0.17 * DWARF;
		d = min(d, from_line(p, chest, board[1]) - 0.10 * DWARF);
		d = min(d, length(p - board[1] - vec2(0.0, 0.10) * DWARF) - 0.17 * DWARF);
		d = min(d, from_line(p, board[1] + vec2(-0.17, 0.16) * DWARF, board[1] + vec2(0.17, 0.16) * DWARF) - 0.035 * DWARF);
		d = min(d, min(from_line(p, chest, board[2]), from_line(p, chest, board[3])) - 0.055 * DWARF);
		d = min(d, min(from_line(p, board[0], board[4]), from_line(p, board[0], board[5])) - 0.075 * DWARF);
		for (int i = 6; i < POINTS; i += 2) {
			float thick = figures[k + i].w;
			d = thick > 0.0 ? min(d, from_line(p, board[i], board[i + 1]) - thick) : d;
		}
		float soft = 0.015 + 0.10 * (1.0 - s);
		light *= smoothstep(-soft, soft, d);
	}
	return light;
}

// `face`: the way the wall faces, `normal`: its facet.
float lamplight(vec3 at, vec3 face_way, vec3 normal) {
	float sum = 0.0;
	for (int i = 0; i < lamp_count; i++) {
		vec3 to = lamps[i].xyz - at;
		float far = length(to);
		if (far >= lamp_reach) {
			continue;
		}
		float near = 1.0 - far * far / (lamp_reach * lamp_reach);
		// A torch has no way it points: it shines all around.
		bool torch = dot(beams[i], beams[i]) < 0.01;
		float ahead = torch ? 1.0 : dot(-to.xz, beams[i]) / max(length(to.xz), 0.6);
		float shine = lamps[i].w * near * near * (0.3 + 0.7 * max(dot(normal, to) / max(far, 1e-3), 0.0))
				* mix(lamp_behind, 1.0, smoothstep(-0.1, 0.8, ahead));
		shine *= shine > 0.004 ? seen(at.xz + face_way.xz * 0.02, lamps[i].xz) : 0.0;
		if (shine > 0.004) {
			if (torch) {  // its flame dances, and the shadows with it (`beams`)
				vec3 flame_at = vec3(lamps[i].x + beams[i].x, level + SHADOW_FROM, lamps[i].z + beams[i].y);
				shine *= mix(1.0, past_figures(at, flame_at), SHADE);
			}
			sum += shine;
		}
		sum += torch ? 0.55 * lamps[i].w * exp(-7.0 * far * far) : 0.0;  // the wall it hangs on glows
	}
	return 1.0 - exp(-1.6 * sum);  // a crowd's lamps do not blind
}

varying vec3 face;
varying vec3 world_pos;
varying float floor_top;
varying float whole;
varying float shown;
varying float tall;
varying float upper;
varying float capped;
varying vec3 looks;

void vertex() {
	// The uneven floor over a block of the shown level (`mesher::SHELTERED_ALPHA`) lies under its cap, a hair in
	// places: it showed through as white scratches. Only a spiral's landing shows it, and has no cap.
	capped = COLOR.a > 0.85 && COLOR.a < 0.95 && abs(UV.x - level) < 0.5 ? 1.0 : 0.0;
	// Of what is over the level, the shader drops all but the tall rooms' walls (`raised`); it casts no shadow.
	upper = UV.x > level + 0.5 ? 1.0 : 0.0;
	if (UV.x > level + 0.5 && (UV.x > tallest - 0.5 || IN_SHADOW_PASS) || capped > 0.5 && IN_SHADOW_PASS) {
		VERTEX = vec3(0.0);
	}
	bool tuft = UV.y > 2.5;
	if (tuft) {
		if (UV.x > level - 0.5 || !stands(VERTEX, UV.y, abs(PROJECTION_MATRIX[1][1]) * VIEWPORT_SIZE.y / away(PROJECTION_MATRIX, (VIEW_MATRIX * MODEL_MATRIX * vec4(rooted(VERTEX.xz, UV.x), 1.0)).z))) {  // on the floors only
			VERTEX = vec3(0.0);
		} else {
			VERTEX = blown(VERTEX, UV.y, UV.x + 1.0);
		}
	}
	if (flame(UV.y) && UV.x < max(level + 0.5, tallest - 0.5)) {
		VERTEX = (upper > 0.5 || drawn(level + 1.0) > level + 0.9) && turned_away(VERTEX.xz, normalize(CAMERA_POSITION_WORLD - vec3(floor(VERTEX.x) + 0.5, UV.x + 0.5, floor(VERTEX.z) + 0.5))) ? vec3(0.0) : flicker(VERTEX, UV.x);
	}
	tall = VERTEX.y;
	face = NORMAL;
	looks = side_of(UV.y, NORMAL);
	if (abs(UV.x - level) < 0.5 && (UV.y < 1.5 || (UV.y > 2.1 && UV.y < 2.5))) {  // a ladder stands whole
		VERTEX.y = drawn(VERTEX.y);
	}
	if (upper > 0.5) {
		VERTEX.y -= 1.0 - share;
	}
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	floor_top = (UV.x < level - 0.5 && NORMAL.y > 0.9 && !tuft) ? 1.0 : 0.0;
	shown = abs(UV.x - level) < 0.5 ? 1.0 : 0.0;
	whole = (UV.y > 0.5 && abs(UV.x - level) < 0.5) ? 1.0 : 0.0;
	if (!OUTPUT_IS_SRGB) {
		COLOR.rgb = mix(pow((COLOR.rgb + vec3(0.055)) * (1.0 / (1.0 + 0.055)), vec3(2.4)),
				COLOR.rgb * (1.0 / 12.92), lessThan(COLOR.rgb, vec3(0.04045)));
	}
}

// The dressed stone's contour and the raw rock's, on the top edge of a raised wall.
const vec3 EDGE = vec3(0.85, 0.91, 1.0);
const vec3 RAW_EDGE = vec3(0.30, 0.28, 0.27);
const float CUT_LINE = 0.045;
const vec3 CUT_RIM = vec3(0.42, 0.29, 0.18);

// From a side, past its facets (`mesher::ROUGH_ROCK`), towards the block it is of.
vec2 inward(vec3 way) {
	return abs(way.y) > 0.8 ? vec2(0.0) : -0.3 * (abs(way.x) > abs(way.z) ? vec2(sign(way.x), 0.0) : vec2(0.0, sign(way.z)));
}

// The door up the stairs of a tall room.
bool is_door(vec2 at) {
	float what = room(at).a;
	return what > 0.25 && what < 0.75;
}

// Over the shown level, only the walls of its tall rooms show (`tall.rs`), up to their ceiling: how high the room before
// this one goes, 0 where nothing is to be drawn. Those that turn their back to the camera, on its side,
// are culled. They stay whole, but before a ladder, which shows from foot to top:
// opened on what lies behind, or under the pointer, they looked holed, and the holes moved with the view.
float raised(vec3 at, vec3 way, float kind, vec3 toward) {
	vec2 front = at.xz;
	if (wound(kind)) {
		return room(front).r * 255.0;
	}
	if (kind < 1.5) {  // no ladder nor torch, which stand in the room
		vec4 own = room(at.xz + inward(way));
		if (own.a > 0.75) {  // its stairs
			return own.r * 255.0;
		}
		front -= inward(way);
		bool door = is_door(front);
		if (abs(way.y) > 0.8 && !(door && way.y > 0.0 && at.y > level + own.r * 255.0 - 1.4)) {
			return 0.0;
		}
		// Their door, from the room only: the stairs are on its side towards the camera.
		if (door && room(front + vec2(sign(toward.x), 0.0)).a < 0.75 && room(front + vec2(0.0, sign(toward.z))).a < 0.75) {
			return 0.0;
		}
	}
	float high = room(front).r * 255.0;
	if (high < 1.5 || toward.y < 0.05) {
		return 0.0;
	}
	vec2 away = -toward.xz / toward.y;
	float over = at.y - level;
	// From behind the wall's facets: those that stand out into the room took its own floor for another's.
	vec2 behind = at.xz + inward(way);
	if (kind < 1.5) {
		if (room(behind).r * 255.0 > 1.5) {  // a block left at its ceiling, cut away with it: its sides stood in the air
			return 0.0;
		}
		// A ladder in the wall shows from foot to top, and who climbs it.
		for (float h = 0.0; h < over; h += 0.3) {
			vec4 shaft = room(behind + away * (over - h));
			if (shaft.g > 0.5 && h < shaft.r * 255.0) {
				return 0.0;
			}
		}
	}
	return high;
}

void fragment() {
	// Half a pixel of leeway on a side (none on a flat top): along its cut edge or its top the height is that
	// of a pixel's centre just past it, and dropping those let the background through as light dots.
	float leeway = 0.5 * fwidth(tall);
	float high = upper > 0.5 ? raised(world_pos, looks, UV.y, normalize(CAMERA_POSITION_WORLD - world_pos)) : 0.0;
	vec2 near = fwidth(world_pos.xz) + 0.002;
	bool stairs = has_stairs && shown > 0.5 && (room(world_pos.xz + inward(looks)).a > 0.75
			|| abs(face.y) > 0.8 && max(max(room(world_pos.xz + vec2(near.x, 0.0)).a, room(world_pos.xz - vec2(near.x, 0.0)).a),
					max(room(world_pos.xz + vec2(0.0, near.y)).a, room(world_pos.xz - vec2(0.0, near.y)).a)) > 0.75);
	if (capped > 0.5 && !by_landing(world_pos.xz, near)) {
		discard;
	}
	if (upper > 0.5 ? tall > level + high + leeway : tall > cut_y + leeway && whole < 0.5 && !stairs) {
		discard;
	}
	vec3 albedo = COLOR.rgb;
	vec3 width = fwidth(world_pos);
	bool turf = COLOR.a < 0.75 && !bare(UV.y, vec3(world_pos.x, tall, world_pos.z), face, max(width.x, max(width.y, width.z)), albedo);
	if (turf) {  // grass (`mesher::GRASS_ALPHA`)
		float grey = dot(albedo, vec3(0.2126, 0.7152, 0.0722));
		vec4 grass = shown > 0.5 ? hill : meadow;
		albedo = mix(vec3(grey), albedo, grass.a) * grass.rgb * ground_tint(world_pos.xz)
				* (UV.y < 1.5 ? lawn(world_pos, face, max(width.x, max(width.y, width.z))) : 1.0);
	}
	// Derivatives outside the branches (they are undefined in non-uniform control flow).
	vec2 px = abs(fract(world_pos.xz + 0.5) - 0.5) / max(fwidth(world_pos.xz), vec2(1e-5));
	if (floor_top > 0.5) {
		albedo *= 1.0 - tile_lines(turf ? meadow_grid : grid, world_pos.xz) * (1.0 - clamp(min(px.x, px.y) - 0.5, 0.0, 1.0));
	}
	vec3 normal = normalize(face);
	if (!turf && UV.y < 1.5) {  // no ladder
		vec3 at = vec3(world_pos.x, tall, world_pos.z);
		albedo *= smoothed(UV.y) ? dressed(at, width, COLOR.b > COLOR.r, normal) : wound(UV.y) ? vec3(1.0) : matter(at, width, COLOR.b > COLOR.r, normal);
		NORMAL = normalize((VIEW_MATRIX * vec4(normal, 0.0)).xyz);
	}
	// By the height it has, not the one it is drawn at: low walls have theirs too.
	vec2 on_wall = vec2(abs(face.x) > abs(face.z) ? world_pos.z : world_pos.x, tall);
	vec2 wall_px = abs(fract(on_wall + 0.5) - 0.5) / max(fwidth(on_wall), vec2(1e-5));
	if (wall_grid > 0.0 && !turf && UV.y < 1.5 && abs(face.y) < 0.6) {
		float line = 1.0 - clamp(min(wall_px.x, wall_px.y) - 0.5, 0.0, 1.0);
		albedo *= mix(1.0, block_edge, wall_grid * line);
	}
	float keep = 1.0;
	// A room seen from one of its upper levels is as bright as from its floor (`tall::sunk`).
	float depth = clamp(level + lag - world_pos.y - texelFetch(sunk, clamp(ivec2(floor(world_pos.xz - inward(looks))), ivec2(0), textureSize(sunk, 0) - 1), 0).r * 255.0, 0.0, 3.0);
	// Upright, the side of a block shows from the column before it; else its own.
	ivec2 column = ivec2(floor(world_pos.xz + (abs(face.y) < 0.9 && UV.y < 0.5 ? face.xz * 0.01 : vec2(0.0))));
	bool open = false;
	bool covered = false;
	if (all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)))) {
		vec2 roof = texelFetch(roofs, column, 0).rg * 255.0;
		// The turf over the edge of what is dug is still the meadow's (`mesher::borders::OVERGROWN`).
		open = (roof.g > 0.5 || abs(UV.y - 0.35) < 0.03) && world_pos.y > roof.r - 0.01;
		covered = world_pos.y < roof.r - 0.01;
	}
	if (open && !turf && UV.y < 1.5) {
		albedo *= COLOR.b > COLOR.r && !smoothed(UV.y) ? mountain(vec3(world_pos.x, tall, world_pos.z), normalize(face), COLOR.a) : clouds(world_pos.xz);
	}
	if (outer(world_pos, face)) {  // it fades into the mist, not into the dark
		depth = 0.0;
		covered = false;
	}
	bool dim = covered;
	float lit = 1.0;
	if (!open && !outer(world_pos, face)) {
		lit = daylight(world_pos.xz + (abs(face.y) < 0.9 && UV.y < 0.5 ? face.xz * 0.02 : vec2(0.0))) * pow(0.82, depth);
		dim = covered || lit < 0.98;
	}
	if (upper > 0.5 && UV.y < 1.5 && tall > level + high - 0.08 && face.y < 0.8) {
		albedo = smoothed(UV.y) ? EDGE : RAW_EDGE;
	}
	if (upper > 0.5 && UV.y < 1.5 && is_door(world_pos.xz - inward(looks))) {
		albedo *= 0.35;  // the way out is dark
	}
	if ((dim || night > 0.0) && lamp_count > 0) {
		EMISSION = albedo * lamp_color * lamplight(world_pos, normalize(face), normal) * (dim ? 1.0 : night);
	}
	if (depth > 0.0) {
		vec3 kept = open ? open_steps : steps;
		float b = depth < 1.0 ? mix(1.0, kept.x, depth)
				: depth < 2.0 ? mix(kept.x, kept.y, depth - 1.0)
				: mix(kept.y, kept.z, depth - 2.0);
		keep = pow(b, 2.2);
		albedo *= keep * (open ? mix(vec3(1.0), open_cool, min(depth, 1.0)) : mix(vec3(1.0), cool, depth / 3.0));
	}
	if (dim) {
		EMISSION *= keep;
		vec3 dark = gloom * mix(1.0, gloom_lee, smoothstep(0.1, -0.25, dot(face, to_sun)));
		albedo *= mix(dark, mix(day_cool, vec3(1.0), lit) * outdoors, lit);
		keep *= mix(gloom.g, outdoors.g, lit);
	} else {
		EMISSION *= keep;
		albedo *= outdoors;
		keep *= outdoors.g;
		if (turf) {
			EMISSION += dewdrops(world_pos, width);
		}
	}
	float gone = misty(world_pos, face, clamp(level, 1.0, 5.0));
	ALBEDO = albedo * (1.0 - gone);
	EMISSION = mix(EMISSION, mist, gone);
	if (flame(UV.y)) {
		EMISSION = COLOR.rgb * FLAME_SHINE * mix(1.0, keep, 0.6);
	}
	if (upper > 0.5 && UV.y < 0.4 && abs(looks.y) < 0.5 && tall < level + 1.0 + max(CUT_LINE, 1.5 * width.y)) {
		// How high the ground round the room is cut, on the walls that rise over it: it goes on from the contour of the others,
		// in the dark too.
		ALBEDO = vec3(0.0);
		EMISSION = CUT_RIM;
	}
	ROUGHNESS = 0.95;
	SPECULAR = 0.5 * keep * (1.0 - gone);
}
"#;

/// The colony as a model (`TerrierView::set_model`): what is dug or known underground alone, by the shader of the whole world, which has this
/// of its own. A side is drawn when the cell before it is one of `inside` (`model_cells`); nothing hides them but one another.
pub(super) const MODEL_ONLY: &str = r#"
uniform sampler3D inside : filter_nearest, hint_default_black;
// The highest of them; what is left of the light a level under it, and at the least.
uniform float top_cell = 0.0;
// The planning view (`set_planning`): the land as it is, open over the pit from `pit_low` to `pit_high`; what is dug from the height `lid` up is left out.
uniform bool planned = false;
uniform sampler2D roofs : filter_nearest, hint_default_black;
uniform vec3 pit_low = vec3(0.0);
uniform vec3 pit_high = vec3(0.0);
uniform float lid = 1e6;
const float DEEPER = 0.93;
const float DEEPEST = 0.5;
const float PLANNED = 0.86;
// The line that ends a floor before the camera, and a wall at its top: its colour, its width and the least of it in pixels.
const vec3 EDGE = vec3(0.62, 0.78, 0.95);
const vec2 EDGE_WIDTH = vec2(0.05, 1.5);
// Planning, the land round the pit is only there to tell where one is: nearly grey and dark, a line where the pit opens in it.
const float LAND_HUE = 0.22;
const vec3 LAND = vec3(0.40, 0.44, 0.50);
const vec2 PIT_LINE = vec2(0.10, 2.0);

vec3 sideways(vec3 way) {
	vec3 by = abs(way);
	return by.y >= max(by.x, by.z) ? vec3(0.0, sign(way.y), 0.0) : by.x > by.z ? vec3(sign(way.x), 0.0, 0.0) : vec3(0.0, 0.0, sign(way.z));
}

float cell_at(sampler3D cells, vec3 at) {
	ivec3 cell = ivec3(floor(at));
	if (any(lessThan(cell, ivec3(0))) || any(greaterThanEqual(cell, textureSize(cells, 0)))) {
		return 0.0;
	}
	return texelFetch(cells, cell, 0).r;
}

// Whether the line of sight goes on into the pit past `at` (`Pit::seen_past`).
bool sees_pit(vec3 at, vec3 eye) {
	vec3 along = at - eye;
	along = mix(along, vec3(1e-5), lessThan(abs(along), vec3(1e-5)));
	vec3 one = (pit_low - eye) / along;
	vec3 other = (pit_high - eye) / along;
	vec3 near = min(one, other);
	vec3 far = max(one, other);
	return min(far.x, min(far.y, far.z)) > max(max(near.x, max(near.y, near.z)), 1.0) + 1e-4;
}

void fragment() {
	bool stands_in = UV.y > 1.5 || wound(UV.y);
	bool land = false;
	if (planned && stands_in && world_pos.y >= lid) {
		discard;
	}
	if (planned && !stands_in) {
		vec3 before = world_pos + 0.5 * sideways(side_of(UV.y, face));
		ivec2 column = ivec2(floor(before.xz));
		bool on_map = all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)));
		bool in_open = !on_map || before.y >= texelFetch(roofs, column, 0).r * 255.0 - 1.01;
		land = !IN_SHADOW_PASS && in_open && !sees_pit(world_pos, CAMERA_POSITION_WORLD);
		if (!land && before.y >= lid) {
			discard;
		}
	}
	if (!land && cell_at(inside, world_pos + (stands_in ? vec3(0.0, 0.01, 0.0) : 0.5 * sideways(side_of(UV.y, face)))) < 0.5) {
		discard;
	}
	float edge = 0.0;
	if (!stands_in) {
		vec3 way = sideways(side_of(UV.y, face));
		vec3 cell = floor(world_pos + 0.5 * way) + 0.5;
		vec3 off = world_pos - cell;
		vec3 back = CAMERA_POSITION_WORLD - world_pos;
		vec3 wide = max(vec3(EDGE_WIDTH.x), EDGE_WIDTH.y * fwidth(world_pos));
		if (way.y > 0.5) {
			vec3 to_x = vec3(sign(back.x), 0.0, 0.0);
			vec3 to_z = vec3(0.0, 0.0, sign(back.z));
			edge = max(step(0.5 - wide.x, off.x * to_x.x) * step(cell_at(inside, cell + to_x), 0.5),
					step(0.5 - wide.z, off.z * to_z.z) * step(cell_at(inside, cell + to_z), 0.5));
		} else if (way.y > -0.5) {
			edge = step(0.5 - wide.y, off.y) * step(cell_at(inside, cell + vec3(0.0, 1.0, 0.0)), 0.5);
		}
	}
"#;

/// At its end.
pub(super) const MODEL_SHADE: &str = r#"
	if (!land) {
		albedo *= max(planned ? PLANNED : DEEPEST, pow(DEEPER, max(0.0, top_cell - floor(world_pos.y + 0.01))));
		albedo = mix(albedo, EDGE, edge);
	} else {
		albedo = mix(vec3(dot(albedo, vec3(0.30, 0.55, 0.15))), albedo, LAND_HUE) * LAND;
		vec2 off = max(pit_low.xz - world_pos.xz, world_pos.xz - pit_high.xz);
		float by = abs(max(off.x, off.y));
		float wide = max(PIT_LINE.x, PIT_LINE.y * fwidth(by));
		albedo = mix(albedo, EDGE, 0.8 * (1.0 - smoothstep(0.6 * wide, wide, by)));
	}
	ALBEDO = albedo * (1.0 - gone);"#;

/// Over the model, the lie of the land as glass: its next pass.
pub(super) const GLASS_SHADER: &str = r#"
shader_type spatial;
stencil_mode read, compare_equal, 0;
render_mode cull_back, unshaded, blend_mix, depth_draw_never, shadows_disabled, fog_disabled;

uniform sampler2D roofs : filter_nearest, hint_default_black;
const vec4 FLAT_GLASS = vec4(0.45, 0.6, 0.8, 0.04);
const vec4 SIDE_GLASS = vec4(0.55, 0.75, 1.0, 0.09);

varying vec3 face;
varying vec3 world_pos;

void vertex() {
	if (UV.y > 1.5) {
		VERTEX = vec3(0.0);
	}
	face = NORMAL;
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec3 front = world_pos + 0.5 * face;
	ivec2 column = ivec2(floor(front.xz));
	bool on = all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)));
	if (on && front.y < texelFetch(roofs, column, 0).r * 255.0 - 0.01) {
		discard;
	}
	vec4 glass = mix(SIDE_GLASS, FLAT_GLASS, smoothstep(0.5, 0.95, face.y));
	ALBEDO = pow(glass.rgb, vec3(2.2));
	ALPHA = on ? glass.a : glass.a * 0.35;
}
"#;

/// For the three shaders of the ground. `drawn`: `walls::Cut::drawn`.
/// Then the ground's own: its patches of hue (`cut_style::TINTS`), and how much its tile lines darken it,
/// more round the pointer (`cut_style::POINTER_GRID`, `TerrierView::set_pointer`).
pub const SHARED: &str = r#"#include "res://wind.gdshaderinc"
#include "res://clouds.gdshaderinc"
uniform vec3 tint_cool = vec3(1.0);
uniform vec3 tint_warm = vec3(1.0);
uniform vec2 patches = vec2(1.0);
// The earth on a block's side and the green of the turf over it (linear; `bare`).
const vec3 earth = EARTH;
const float turf_green = GREEN;
// Where the pointer is on the ground (x, z), and 1 when it is on some.
uniform vec3 pointer = vec3(0.0);
uniform vec2 pointer_reach = vec2(1.0, 2.0);
uniform float pointer_grid = 0.0;
// With a tool that digs (`cut_style::BLOCK_GRID`, `TerrierView::set_block_lines`), else 0.
uniform float block_grid = 0.0;
// The shown level's tall rooms (`tall.rs`), a texel a column: how high (0: none); green, a
// ladder; blue, open at the level and known; alpha, 1 for the rock its stairs are cut in, 0.9 a spiral's landing, half for their door. The level
// over the highest of them.
uniform sampler2D rooms : filter_nearest, hint_default_black;
// Whether one of them has stairs or a landing: most levels have none, and every pixel of their caps and floors looked for some.
uniform bool has_stairs = false;
uniform sampler2D sunk : filter_nearest, hint_default_black;
uniform float tallest = 0.0;
// How dark the sky is, 0 by day to 1 at night, and how much dew the grass has (`TerrierView::set_sky`).
uniform float night = 0.0;
uniform float dew = 0.0;

vec4 room(vec2 at) {
	ivec2 cell = ivec2(floor(at));
	if (any(lessThan(cell, ivec2(0))) || any(greaterThanEqual(cell, textureSize(rooms, 0)))) {
		return vec4(0.0);
	}
	return texelFetch(rooms, cell, 0);
}

// A spiral's landing right over the shown level (`tall::LANDING`).
bool is_landing(vec2 at) {
	return abs(room(at).a - 0.9) < 0.04;
}

// `is_landing` within `leeway` of `at`, a pixel on the very edge of a block may be counted in the next one, and stayed as a dot.
bool by_landing(vec2 at, vec2 leeway) {
	return has_stairs && (is_landing(at) || is_landing(at + vec2(leeway.x, 0.0)) || is_landing(at - vec2(leeway.x, 0.0))
			|| is_landing(at + vec2(0.0, leeway.y)) || is_landing(at - vec2(0.0, leeway.y)));
}

// The morning's dew: drops here and there in the grass that catch the sun one after the other, seen from near only.
vec3 dewdrops(vec3 at, vec3 width) {
	float pixel = max(width.x, width.z);
	if (dew <= 0.0 || pixel > 0.03) {
		return vec3(0.0);
	}
	vec2 p = at.xz * 9.0;
	ivec2 cell = ivec2(floor(p));
	float own = speck(cell);
	if (own < 0.86) {
		return vec3(0.0);
	}
	vec2 lies = 0.25 + 0.5 * vec2(speck(cell + ivec2(91, 7)), speck(cell + ivec2(13, 57)));
	float drop = 1.0 - smoothstep(0.5, 1.0, length(fract(p) - lies) / max(0.13, 7.0 * pixel));
	float shine = pow(0.5 + 0.5 * sin(wind.x * (0.7 + own) + own * 700.0), 6.0);
	return vec3(1.0, 0.93, 0.82) * drop * shine * dew * smoothstep(0.03, 0.015, pixel);
}

vec3 toss(ivec3 p) {
	uvec3 h = uvec3(p) * uvec3(0x9e3779b1u, 0x85ebca77u, 0xc2b2ae3du);
	uint k = h.x ^ h.y ^ h.z;
	k = (k ^ (k >> 15u)) * 0x2c1b3c6du;
	k = (k ^ (k >> 12u)) * 0x297a2d39u;
	k ^= k >> 15u;
	return vec3(uvec3(k & 1023u, (k >> 10u) & 1023u, (k >> 20u) & 1023u)) / 1023.0;
}

vec3 ground_tint(vec2 at) {
	float warm = 0.65 * drift(at / patches.x) + 0.35 * drift(at / patches.y + 40.0);
	return mix(tint_cool, tint_warm, smoothstep(0.25, 0.75, warm)) * clouds(at);
}

// The mountain's rock under the sky, or it was one grey: its hue drifts in broad patches, its beds are a
// little lighter or darker, moss grows here and there on its flats, but on
// none dug under it (`mesher::SHELTERED_ALPHA`), and the clouds pass over it.
vec3 mountain(vec3 at, vec3 way, float alpha) {
	float warm = 0.6 * drift(at.xz / 9.0 + 3.0) + 0.4 * drift(at.xz / 3.7 + 17.0);
	vec3 gain = mix(vec3(0.90, 0.96, 1.04), vec3(1.07, 1.0, 0.89), smoothstep(0.3, 0.7, warm));
	float bed = at.y * 0.45 + 1.6 * drift(at.xz / 8.0 + 50.0);
	gain *= 0.93 + 0.12 * smoothstep(0.3, 0.7, abs(fract(bed) - 0.5) * 2.0);
	float moss = smoothstep(0.54, 0.64, 0.55 * drift(at.xz / 4.3 + 71.0) + 0.3 * drift(at.xz * 0.9 + 5.0) + 0.15 * drift(at.xz * 4.0));
	moss *= step(0.95, alpha);
	float flat_ = smoothstep(0.6, 0.8, way.y);
	gain *= 1.0 - 0.13 * flat_;  // the sun whitened them
	return gain * mix(vec3(1.0), vec3(0.52, 0.74, 0.30), 0.8 * moss * flat_) * clouds(at.xz);
}

// The turf over the side of a grass block (`mesher::FRINGE`) hangs in blades of uneven length: under them,
// earth, in their shade at first. True where the earth shows; then `color` is its own, as lit as the turf was.
bool bare(float kind, vec3 at, vec3 way, float pixel, inout vec3 color) {
	if (kind < 0.42 || kind > 0.48) {
		return false;
	}
	float along = (abs(way.x) > 0.5 ? at.z : at.x) * 9.0;
	int row = abs(way.x) > 0.5 ? 1 : 2;
	float under = ceil(at.y - 0.001) - at.y;
	float reach = 0.0;
	for (int k = -1; k <= 1; k++) {  // the blades that may hang here
		int blade = int(floor(along)) + k;
		vec3 t = toss(ivec3(blade, row, int(floor(dot(at, abs(way)) + 0.5))));
		float off = abs(along - float(blade) - 0.2 - 0.6 * t.x);
		reach = max(reach, 0.05 + (TURF - 0.05) * (0.45 + 0.55 * t.y) * (1.0 - off / (0.55 + 0.5 * t.z)));
	}
	reach = mix(reach, 0.55 * TURF, smoothstep(0.02, 0.06, pixel));  // from afar, a plain edge
	if (under < reach) {
		return false;
	}
	color = earth * color.g / turf_green * mix(0.72, 1.0, smoothstep(0.0, 0.07, under - reach));
	return true;
}

// The tufts of grass (`grass::TUFT`) and what else is wild (`wild::WILD`): not where `mown` is set
// (`TerrierView::update_mown`), nor from so far that a block is under `TUFT_PIXELS` (`WILD_PIXELS`, `wild::PIXELS`): they were
// a grain on the ground. `scale`: two blocks' pixels.
uniform sampler2D mown : filter_nearest, hint_default_black;
uniform bool grown = true;
const float TUFT_PIXELS = 14.0;
const float WILD_PIXELS = 9.0;

// The world's outer sides sink into the sky's colour (environment.tres' background) towards their
// foot, so the world does not end on a sharp edge: `misty`, how far gone at `at`, from the height `top` down.
uniform vec3 mist : source_color = vec3(0.74, 0.86, 0.91);

bool outer(vec3 at, vec3 way) {
	vec2 size = vec2(textureSize(mown, 0));
	return (way.x < -0.9 && at.x < 0.01) || (way.x > 0.9 && at.x > size.x - 0.01)
			|| (way.z < -0.9 && at.z < 0.01) || (way.z > 0.9 && at.z > size.y - 0.01);
}

float misty(vec3 at, vec3 way, float top) {
	return outer(at, way) ? smoothstep(0.0, top, top - at.y) : 0.0;
}

// What a length is divided by on the screen at the depth `z` of the view: nothing in the sun's own.
float away(mat4 lens, float z) {
	return lens[3][3] > 0.5 ? 1.0 : max(-z, 0.1);
}

// Where the cell of what grows at `at`, on the block `ground`, is seen from: the same for all its corners, or half of
// a blade went and the rest was drawn out across the world.
vec3 rooted(vec2 at, float ground) {
	return vec3(floor(at.x) + 0.5, ground + 1.0, floor(at.y) + 0.5);
}

bool stands(vec3 at, float kind, float scale) {
	return grown && 0.5 * scale >= (kind > 3.5 ? WILD_PIXELS : TUFT_PIXELS) && texelFetch(mown, ivec2(floor(at.xz)), 0).r < 0.5;
}

// Those that bend, moved by the wind: `at` leant by its height over its ground, blades and stems (`TUFT`,
// `WILD`) more than bushes (`wild::BUSH`), stones and stumps (`wild::STILL`) not at all.
vec3 blown(vec3 at, float kind, float ground) {
	float up = at.y - ground;
	float soft = kind < 4.5 ? 0.6 : kind < 5.5 ? 0.2 : 0.0;
	at.xz += lean(at.xz, wind.x) * soft * up;
	return at;
}

// The matter of the ground (`matter`), 0 to 1 (`TerrierView::set_matter`).
uniform float relief = 1.0;

// The irregular stone `at` lies in, of those one to a cell: its own toss, and how far its edge is (`gap`,
// in cells) and its middle (`off`).
vec3 stone(vec2 at, int side, out float gap, out vec2 off) {
	ivec2 cell = ivec2(floor(at));
	vec2 in_cell = fract(at);
	float first = 9.0;
	float second = 9.0;
	vec3 own = vec3(0.5);
	for (int y = -1; y <= 1; y++) {
		for (int x = -1; x <= 1; x++) {
			vec3 t = toss(ivec3(cell + ivec2(x, y), side));
			vec2 to = vec2(float(x), float(y)) + 0.12 + 0.76 * t.xy - in_cell;
			float d = dot(to, to);
			if (d < first) {
				second = first;
				first = d;
				own = t.yzx;
				off = to;
			} else {
				second = min(second, d);
			}
		}
	}
	gap = sqrt(second) - sqrt(first);
	return own;
}

// What rock and earth are made of, by where a face is (`p`), in facets as the trees and the stones: rock
// lies in beds of blocks with cracks between them, earth in layers with pebbles; on the floors much
// fainter, as things lie there. Gives the colour's gain and turns `normal`. `width`: a pixel's, in blocks; from
// afar there is none, it would be a grain.
vec3 matter(vec3 p, vec3 width, bool rock, inout vec3 normal) {
	float pixel = max(max(width.x, width.y), width.z);
	float much = relief * (1.0 - smoothstep(0.02, 0.07, pixel));
	if (much <= 0.0) {
		return vec3(1.0);
	}
	bool wall = abs(normal.y) < 0.65;
	bool along_x = !wall || abs(normal.z) > abs(normal.x);  // a raw wall's facets lean (`mesher::add_rough`)
	vec3 across = wall ? (along_x ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0)) : vec3(0.0, 1.0, 0.0);
	vec3 u = wall && !along_x ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
	vec3 v = wall ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
	vec2 at = vec2(dot(p, u), dot(p, v));
	// Each plane has its own stones, no two walls alike.
	int side = int(floor(dot(p, across) + 0.5)) * 2 + (along_x ? 1 : 0);
	float strength = wall ? 1.0 : 0.4;
	float wave = drift(at * vec2(0.9, 0.5) + float(side) * 3.7) - 0.5;
	vec3 gain = vec3(1.0);
	vec2 tilt = vec2(0.0);
	float gap;
	vec2 off;
	if (rock) {
		vec2 size = wall ? vec2(0.75, 1.55) : vec2(1.05);
		vec3 own = stone((at + vec2(0.0, wall ? 0.5 * wave : 0.0)) * size, side, gap, off);
		float edge = max(0.045, 1.5 * pixel * size.y);
		// The cracks come and go, or the rock was a mason's wall.
		float crack = (1.0 - smoothstep(0.2 * edge, edge, gap)) * smoothstep(0.25, 0.6, drift(at * 1.3 + float(side) * 5.1));
		tilt = (own.xy - 0.5) * 0.34;
		gain *= 1.0 + strength * ((own.z - 0.5) * 0.17 - 0.40 * crack);
		gain *= mix(vec3(1.0), vec3(1.05, 1.0, 0.94), strength * (own.x - 0.5) * 1.2);
		if (wall) {  // the beds: broad bands, a little up and down
			float bed = at.y * 0.8 + 0.7 * wave;
			float tone = mix(toss(ivec3(int(floor(bed)), 3, 5)).x, toss(ivec3(int(floor(bed)) + 1, 3, 5)).x,
					smoothstep(0.8, 1.0, fract(bed)));
			gain *= 1.0 + 0.20 * (tone - 0.5);
		}
	} else {
		if (wall) {  // the layers, uneven, one running into the next
			float bed = at.y * 2.6 + 2.6 * wave;
			float tone = mix(toss(ivec3(int(floor(bed)), 7, 3)).x, toss(ivec3(int(floor(bed)) + 1, 7, 3)).x,
					smoothstep(0.35, 1.0, fract(bed)));
			gain *= 1.0 + 0.30 * (tone - 0.5);
		}
		gain *= 1.0 + 0.16 * (drift(at * 3.1 + 9.0) - 0.5);
		vec3 own = stone(at * 2.9, side + 512, gap, off);
		float round_ = 0.12 + 0.20 * own.y * own.y;
		float pebble = own.x > 0.6 ? 1.0 - smoothstep(round_ - max(0.05, 2.9 * pixel), round_, length(off * vec2(0.8, 1.15))) : 0.0;
		gain *= mix(vec3(1.0), vec3(0.95, 1.6, 2.7) * (0.75 + 0.45 * own.z), pebble * (wall ? 0.75 : 0.5));
		tilt = -off * 2.2 * pebble;
	}
	normal = normalize(normal + much * strength * (u * tilt.x + v * tilt.y));
	return mix(vec3(1.0), gain, much);
}

// The cut mass (`CAP_SHADER`), the ground sawn through at `at`: rock in broken blocks, cracked here and there,
// earth in clods with pebbles, both drifting lighter and darker in broad patches. Never much lighter than its own
// colour: what is dug must stand out of it. From afar only the patches are left.
vec3 mass(vec2 at, float pixel, bool rock) {
	float near = 1.0 - smoothstep(0.03, 0.09, pixel);
	float broad = 0.6 * drift(at / 5.3 + 11.0) + 0.4 * drift(at / 1.9 + 23.0);
	vec3 gain = vec3(0.98 + 0.34 * (broad - 0.5));
	if (near <= 0.0) {
		return gain;
	}
	float gap;
	vec2 off;
	if (rock) {
		vec3 own = stone(at * vec2(0.62, 0.78) + 0.35 * drift(at * 0.8), 901, gap, off);
		float edge = max(0.05, 1.2 * pixel);
		float crack = (1.0 - smoothstep(0.25 * edge, edge, gap)) * smoothstep(0.3, 0.55, drift(at * 0.7 + 13.0));
		gain *= 1.0 + near * (0.34 * (own.z - 0.5) - 0.42 * crack);
		return gain * mix(vec3(1.0), vec3(1.07, 1.0, 0.92), near * (own.x - 0.5));
	}
	gain *= 1.0 + near * 0.34 * (drift(at * 2.7 + 9.0) - 0.5);
	vec3 own = stone(at * 1.7, 903, gap, off);
	float round_ = 0.10 + 0.17 * own.y * own.y;
	float pebble = own.x > 0.62 ? 1.0 - smoothstep(round_ - max(0.05, 1.7 * pixel), round_, length(off * vec2(0.8, 1.15))) : 0.0;
	return gain * mix(vec3(1.0), vec3(1.15, 1.5, 1.9) * (0.7 + 0.5 * own.z), near * 0.7 * pebble);
}

// The turf of a hill's top in the level cut: tufts, each its own green, in patches that run together.
float sward(vec2 at, float pixel) {
	float near = 1.0 - smoothstep(0.02, 0.07, pixel);
	float broad = 1.0 + 0.30 * (drift(at * 0.9 + 31.0) - 0.5);
	if (near <= 0.0) {
		return broad;
	}
	float gap;
	vec2 off;
	vec3 own = stone(at * vec2(7.0, 5.6), 905, gap, off);
	float tuft = 0.17 * (own.z - 0.5) - 0.10 * smoothstep(0.25, 0.75, length(off));
	return broad + near * (tuft + 0.03 + 0.16 * (drift(at * 2.3 + 7.0) - 0.5));
}

// The same on the meadow and its slopes, fainter: it is most of what is seen, under the dwarves and the orders.
float lawn(vec3 at, vec3 way, float pixel) {
	return way.y > 0.5 ? mix(1.0, sward(at.xz, pixel), 0.6) : 1.0;
}

// Whether a face is of a spiral staircase (`mesher::WIND`).
bool wound(float kind) {
	return kind > 0.55 && kind < 0.65;
}

// The way the side a face is of looks: its own, but for a raw wall's facet (`mesher::rough_side`).
vec3 side_of(float kind, vec3 normal) {
	if (kind < 0.01 || kind > 0.09) {
		return normal;
	}
	float to = kind < 0.03 || kind > 0.05 && kind < 0.07 ? 1.0 : -1.0;
	return kind < 0.05 ? vec3(to, 0.0, 0.0) : vec3(0.0, 0.0, to);
}

// Which faces are a smooth wall's sides (`mesher::SMOOTH`), and which a torch's flame (`mesher::props::FLAME`).
bool smoothed(float kind) {
	return kind > 0.1 && kind < 0.4;
}

bool flame(float kind) {
	return kind > 2.3 && kind < 2.5;
}

const float FLAME_SHINE = 1.5;

// A flame's point `at`, licking up from its foot over the floor of `ground`: it sways, more towards its tip,
// and its tip leaps, each torch at its own time (`wind.x`, the game's: it holds still while paused).
vec3 flicker(vec3 at, float ground) {
	float up = max(at.y - ground - 0.68, 0.0) / 0.28;
	float t = wind.x * 6.0 + 17.0 * speck(ivec2(floor(at.xz)));
	at.xz += 0.035 * up * up * vec2(sin(t * 1.3 - up * 2.5) + 0.5 * sin(t * 2.9), cos(t * 1.1 - up * 2.0));
	at.y -= 0.07 * up * (0.5 + 0.35 * sin(t * 1.9) + 0.15 * sin(t * 4.7 + at.x * 40.0));
	return at;
}

// Whether the flame at `at` hangs on a wall with its back to the camera, which looks from `toward`: only its
// tip came over the wall's top, an orange speck off the room. Seen from higher up,
// or over low walls, the whole torch shows.
bool turned_away(vec2 at, vec3 toward) {
	vec2 to_wall = fract(at) - 0.5;
	to_wall = abs(to_wall.x) > abs(to_wall.y) ? vec2(sign(to_wall.x), 0.0) : vec2(0.0, sign(to_wall.y));
	return toward.y < 0.8 && dot(to_wall, toward.xz) > 0.0;
}

// How near `x` is to a line at 0, 1, 2..: 1 on it, 0 from `half_width` off.
float seam(float x, float half_width, float pixel) {
	float off = abs(fract(x + 0.5) - 0.5);
	return 1.0 - smoothstep(half_width, half_width + max(pixel, 0.004), off);
}

// The gain that lines earth (`palette::block_color`) with stone, a little warmer than rock's own.
const vec3 LINING = vec3(0.70, 1.48, 3.5);

// A floor a dwarf worked smooth: slabs of two sizes, each its own shade, the same on earth, lined as its walls are.
vec3 paved(vec3 p, float pixel, bool rock) {
	ivec2 block = ivec2(floor(p.xz));
	vec2 in_block = fract(p.xz);
	vec3 own = toss(ivec3(block, 611));
	// One slab in three is cut in two, one way or the other.
	vec2 cuts = own.x < 0.17 ? vec2(2.0, 1.0) : own.x < 0.34 ? vec2(1.0, 2.0) : vec2(1.0);
	vec2 at = in_block * cuts;
	vec2 off = min(fract(at), 1.0 - fract(at)) / cuts;
	float edge = min(off.x, off.y);
	vec3 slab = toss(ivec3(block * 2 + ivec2(floor(at)), 612));
	float line = 1.0 - smoothstep(0.012, 0.012 + max(pixel, 0.004), edge);
	float rim = 1.0 - smoothstep(0.02, 0.07, edge);
	return (rock ? vec3(1.0) : LINING) * vec3(1.10 + 0.11 * (slab.x - 0.5)) * mix(vec3(1.0), vec3(1.03, 1.0, 0.96), slab.y) * (1.0 + 0.05 * rim) * (1.0 - 0.45 * line);
}

// A wall a dwarf worked smooth, as `matter`: dressed in two even courses of blocks between a plinth and a frieze. Earth is lined
// with the same: plastered between timber posts, one level of a room in earth and the next in rock were two buildings.
vec3 dressed(vec3 p, vec3 width, bool rock, inout vec3 normal) {
	float pixel = max(max(width.x, width.y), width.z);
	float much = 1.0 - smoothstep(0.04, 0.14, pixel);
	if (normal.y > 0.65) {
		return mix(rock ? vec3(1.06) : 1.06 * LINING, paved(p, pixel, rock), much);
	}
	bool along_x = abs(normal.x) < 0.5;
	vec3 u = along_x ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 0.0, 1.0);
	float a = dot(p, u);
	float h = fract(p.y);
	int side = int(floor(dot(p, abs(normal)) + 0.5)) * 2 + (along_x ? 1 : 0);
	vec3 gain;
	float tilt = 0.0;  // up
	const float FOOT = 0.16;
	const float HEAD = 0.86;
	float line = max(1.0 - smoothstep(0.010, 0.010 + pixel, abs(h - FOOT)), 1.0 - smoothstep(0.010, 0.010 + pixel, abs(h - HEAD)));
	if (h < FOOT) {
		gain = vec3(0.90);
		tilt = 0.25 * smoothstep(FOOT - 0.05, FOOT, h);
	} else if (h > HEAD) {
		gain = vec3(1.22);
		tilt = -0.25 * (1.0 - smoothstep(HEAD, HEAD + 0.05, h));
	} else {
		float row = (h - FOOT) / (HEAD - FOOT) * 2.0;
		float along = a + 0.5 * floor(row);
		vec3 own = toss(ivec3(int(floor(along)), int(floor(p.y)) * 2 + int(floor(row)), side + 256));
		gain = vec3(1.12 + 0.09 * (own.x - 0.5));
		line = max(line, max(seam(along, 0.010, pixel), 1.0 - smoothstep(0.010, 0.010 + pixel, 0.35 * abs(row - 1.0))));
	}
	gain *= 1.0 - 0.42 * line;
	if (!rock) {
		gain *= LINING;
	}
	normal = normalize(normal + much * vec3(0.0, tilt, 0.0));
	return mix(rock ? vec3(1.08) : 1.08 * LINING, gain, much);
}

float tile_lines(float lines, vec2 at) {
	return lines + max(block_grid, pointer.z * pointer_grid * (1.0 - smoothstep(pointer_reach.x, pointer_reach.y, distance(at, pointer.xy))));
}

float drawn(float y) {
	float over = max(y - level, 0.0);
	return min(y, level) + min(over, 1.0) * share + max(over - 1.0, 0.0);
}

"#;

/// The caps' material: as the chunks' whole-world one, but receiving no shadow (see
/// `TerrierView::cap_material`), with tile lines on the caps (`cut_style::CAP_GRID`; not on the
/// contour, alpha 0, nor on the ramps' sides drawn with them).
pub(super) const CAP_SHADER: &str = r#"
shader_type spatial;
render_mode cull_back, diffuse_burley, specular_schlick_ggx, shadows_disabled;

uniform float grid = 0.0;
uniform float turf_grid = 0.0;
// How much of the mass's grain is drawn (`cut_style::CAP_GRAIN`).
uniform float grain = 1.0;
// The land's middle height (`TerrierView::update_roofs`), and `cut_style::HOLLOW` below it.
uniform float middle = 0.0;
uniform vec3 hollow = vec3(1.0);
uniform vec2 hollow_reach = vec2(0.0, 1.0);
uniform float level = 0.0;
uniform float share = 1.0;
// The sky's light on the hills' tops cut through; the rock's, which no light is on, keeps `mass_light` for the night to be told by.
uniform vec3 outdoors = vec3(1.0);
uniform vec3 mass_light = vec3(1.0);

varying vec3 world_pos;
varying float cap;
varying float turf;

void vertex() {
	if (UV.y < 1.5) {  // not a ladder's (`mesher::MeshData::ramps`)
		VERTEX.y = drawn(VERTEX.y);
	} else if (room(VERTEX.xz).r * 255.0 > 1.5) {  // drawn whole with its room (`raised`)
		VERTEX = vec3(0.0);
	}
	world_pos = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// A hill's top has alpha 0.75 (`cut_style::TURF_ALPHA`), the other caps 1, the rest 0.
	turf = NORMAL.y > 0.9 && COLOR.a > 0.5 && COLOR.a < 0.9 ? 1.0 : 0.0;
	cap = (NORMAL.y > 0.9 && COLOR.a > 0.5) ? (COLOR.a > 0.9 ? grid : turf_grid) : 0.0;
	if (!OUTPUT_IS_SRGB) {
		COLOR.rgb = mix(pow((COLOR.rgb + vec3(0.055)) * (1.0 / (1.0 + 0.055)), vec3(2.4)),
				COLOR.rgb * (1.0 / 12.92), lessThan(COLOR.rgb, vec3(0.04045)));
	}
}

// Whether a cell of a tall room's stairs lies within `reach` of `at`, and one open at the level.
bvec2 beside(vec2 at, float reach) {
	bvec2 found = bvec2(false);
	for (int i = 0; i < 4; i++) {
		vec4 cell = room(at + reach * (i < 2 ? vec2(float(2 * i - 1), 0.0) : vec2(0.0, float(2 * i - 5))));
		found.x = found.x || cell.a > 0.95;
		found.y = found.y || cell.b > 0.5;
	}
	return found;
}

void fragment() {
	vec2 leeway = fwidth(world_pos.xz) + 0.002;
	if (by_landing(world_pos.xz, leeway)) {
		discard;
	}
	// The steps of a tall room stand whole over the cut: the end of a contour along their foot stuck out from behind the wall.
	if (has_stairs && COLOR.a < 0.25 && beside(world_pos.xz, 0.1).x && !beside(world_pos.xz, 0.1).y) {
		discard;
	}
	vec2 px = abs(fract(world_pos.xz + 0.5) - 0.5) / max(fwidth(world_pos.xz), vec2(1e-5));
	float line = 1.0 - clamp(min(px.x, px.y) - 0.5, 0.0, 1.0);
	vec3 albedo = COLOR.rgb * (turf > 0.5 ? ground_tint(world_pos.xz) : vec3(1.0));
	vec2 width = fwidth(world_pos.xz);
	float pixel = max(width.x, width.y);
	if (turf > 0.5) {
		albedo *= sward(world_pos.xz, pixel) * mix(vec3(1.0), hollow, smoothstep(hollow_reach.x, hollow_reach.y, middle - level));
	} else if (cap > 0.0) {
		albedo *= mix(vec3(1.0), mass(world_pos.xz, pixel, COLOR.b > COLOR.r), grain);
	}
	ALBEDO = albedo * (1.0 - line * (cap > 0.0 ? tile_lines(cap, world_pos.xz) : 0.0)) * (turf > 0.5 ? outdoors : mass_light);
	ROUGHNESS = 0.95;
}
"#;
