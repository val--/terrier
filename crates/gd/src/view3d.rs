//! The 3D view: one mesh per 16³ chunk, rebuilt only for chunks the sim changed, and ray
//! picking. Reads the world from the shared `TerrierSim`; does nothing while not synced.
//!
//! Level mode (the level cutaway) shows the world up to the shared view level only, cut
//! `mesher::CUT_HEIGHT` into it, as the 2D map shows it. A level change rebuilds nothing but one
//! small mesh: the chunk meshes switch to a shader that drops the faces of blocks above the level
//! (each vertex carries its block's level) and cuts the level's own blocks at the cut height,
//! and cap meshes close the cut blocks with a dark top (`mesher::build_caps`), one per tile of
//! columns (`tiles`), rebuilt only when a change can show in it (all of them on a level change).
//! Whole-world mode (the default) is `WHOLE_SHADER`: the blocks as they are, the meadow shaded to
//! show its relief (`meadow_style.rs`).
//! The cut's look (`cut_style.rs`): the caps' colour and contour, the floor grid and depth fade of
//! the cut shader, and the depth marks written over narrow deep openings
//! (`mesher::deep_openings`, one `Label3D` each).
//!
//! The ramp tools' hover preview (`set_ramp_preview`): the chunks around the hovered block and
//! the caps are meshed from a copy of the world with the order done (`sim::world_after`), so the
//! future ramp stands in the space it will occupy, with the walls the order would bare around it,
//! cut by the level like any ramp; main.gd lays a translucent yellow wedge over it (`ramp_wedge`,
//! as over its queued ramp orders). Queued orders do not change the terrain: it shows the world as
//! it is (main.gd marks them).

use std::collections::{BTreeSet, HashMap};
use std::time::Instant;

use godot::classes::base_material_3d::BillboardMode;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::image::Format;
use godot::classes::label_3d::DrawFlags;
use godot::classes::mesh::{ArrayType, PrimitiveType};
use godot::classes::{
    ArrayMesh, Camera3D, Font, INode3D, Image, ImageTexture, ImageTexture3D, Label3D, Material,
    Mesh, MeshInstance3D, MultiMesh, Node3D, QuadMesh, Shader, ShaderMaterial,
};
use godot::prelude::*;
use terrier_sim::sim::world_after;
use terrier_sim::world::CHUNK_SIZE;
use terrier_sim::{BlockKind, ChunkPos, Dir, Known, OrderKind, Pos, Sim, Wind, World, in_sight};

use crate::backrest::backrest;
use crate::bridge::TerrierSim;
use crate::cut_style;
use crate::daylight::Daylight;
use crate::eyes;
use crate::grass;
use crate::hills::{Ground, Hills};
use crate::mesher::{self, CUT_HEIGHT, TreeClip};
use crate::model_cells::ModelCells;
use crate::palette::{block_color, linear, wall_color};
use crate::pit::Pit;
use crate::slice;
use crate::tall;
use crate::tiles::TileStamps;
use crate::torch_room;
use crate::walls::Cut;
use crate::wild::{self, Wild};
use crate::{dict, meadow_style, pick_cell, pick_dict, to_pos, to_v3i};

/// The chunk material in the whole world: sRGB vertex colours, roughness 0.95, and the meadow's
/// shades (`meadow_style`): its grass deeper, drifting between two greens, lighter the higher it
/// lies, darker on the slopes, with faint tile lines on every flat top.
const WHOLE_SHADER: &str = r#"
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
const EYE_SHADE: &str = r#"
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
const EYE_ROOFS: &str = r#"uniform sampler2D roofs : filter_nearest, hint_default_black;

// 1 where a block at least lies over the height `y` in the column at `at`.
float under(vec2 at, float y) {
	ivec2 column = ivec2(floor(at));
	bool on_map = all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)));
	return on_map && y < texelFetch(roofs, column, 0).r * 255.0 - 0.99 ? 1.0 : 0.0;
}

void fragment() {"#;
/// The layer of what a dwarf sees, and he alone where nothing else is said (`main.gd` `EYE`).
const EYE_LAYER: u32 = 1 << 18;

/// The chunk material in level mode: the whole world's vertex colours and roughness, plus the cut, its floor grid and depth fade
/// (`cut_style::GRID`, `cut_style::depth_factor`). `UV.x` is the
/// vertex's block level, `UV.y` 1 on a ramp's faces (`mesher::MeshData::ramps`).
const CUT_SHADER: &str = r#"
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
	float keep = 1.0;
	// A room seen from one of its upper levels is as bright as from its floor (`tall::sunk`).
	float depth = clamp(level + lag - world_pos.y - texelFetch(sunk, clamp(ivec2(floor(world_pos.xz - inward(looks))), ivec2(0), textureSize(sunk, 0) - 1), 0).r * 255.0, 0.0, 3.0);
	// Upright, the side of a block shows from the column before it; else its own.
	ivec2 column = ivec2(floor(world_pos.xz + (abs(face.y) < 0.9 && UV.y < 0.5 ? face.xz * 0.01 : vec2(0.0))));
	bool open = false;
	bool covered = false;
	if (all(greaterThanEqual(column, ivec2(0))) && all(lessThan(column, textureSize(roofs, 0)))) {
		vec2 roof = texelFetch(roofs, column, 0).rg * 255.0;
		// The turf over the edge of what is dug is still the meadow's (`mesher::OVERGROWN`).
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
const MODEL_ONLY: &str = r#"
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
const MODEL_SHADE: &str = r#"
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
const GLASS_SHADER: &str = r#"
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

// Which faces are a smooth wall's sides (`mesher::SMOOTH`), and which a torch's flame (`mesher::FLAME`).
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
	return lines + pointer.z * pointer_grid * (1.0 - smoothstep(pointer_reach.x, pointer_reach.y, distance(at, pointer.xy)));
}

float drawn(float y) {
	float over = max(y - level, 0.0);
	return min(y, level) + min(over, 1.0) * share + max(over - 1.0, 0.0);
}

"#;

/// The caps' material: as the chunks' whole-world one, but receiving no shadow (see
/// `TerrierView::cap_material`), with tile lines on the caps (`cut_style::CAP_GRID`; not on the
/// contour, alpha 0, nor on the ramps' sides drawn with them).
const CAP_SHADER: &str = r#"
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

/// Ramp orders shown done, as (target, rise): the hover preview's, if any.
type Carves = Vec<(Pos, Dir)>;

/// What the caps show in level mode: (level, carves). Each tile shows it as the world was at its
/// stamp (`TerrierSim::tile_stamps`).
type ShownCut = (i32, Carves);

/// What the terrain's shaders add for the tufts and what else is wild: they write the stencil, so no see-through
/// silhouette is drawn over them (`xray.gd`, `keep_clear`): a dwarf's boots behind a blade of grass were
/// bright splinters in his colour.
const WILD_STENCIL: &str = "stencil_mode write, compare_always, 1;\n";

/// A material of the terrain, and its twin for what grows on it (`WILD_STENCIL`): the same parameters.
struct Paint {
    ground: Gd<ShaderMaterial>,
    wild: Gd<ShaderMaterial>,
    /// Of the whole world's: as a dwarf sees it (`EYE_SHADE`).
    eye: Option<Gd<ShaderMaterial>>,
}

/// The caps of a level left (`TerrierView::turn_cut`): per tile its mesh, its cap count and its
/// stamp, as built.
struct KeptCut {
    level: i32,
    hills: Hills,
    tiles: Vec<(Option<Gd<Mesh>>, i64, u64)>,
}

/// How many levels left keep their caps: a few steps up and back down. One takes 1 to 1.6 MB on a
/// 128 world, so some 6 MB at most.
const KEPT_CUTS: usize = 4;
/// The stamp of a tile that shows no world there was (`KeptCut`): never one of `TileStamps`.
const NEVER: u64 = 0;

impl Paint {
    fn set_shader_parameter(&mut self, name: &str, value: &Variant) {
        self.ground.set_shader_parameter(name, value);
        self.wild.set_shader_parameter(name, value);
        if let Some(eye) = &mut self.eye {
            eye.set_shader_parameter(name, value);
        }
    }
}

#[derive(GodotClass)]
#[class(base=Node3D)]
pub struct TerrierView {
    #[export]
    sim: OnEditor<Gd<TerrierSim>>,
    chunk_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    /// The chunks' tufts of grass and what else is wild (`grass::build_tufts`), where they have some.
    tuft_nodes: HashMap<ChunkPos, Gd<MeshInstance3D>>,
    /// The same ground and tufts, never cut, for a dwarf's eyes alone (`set_eye`).
    eye_nodes: Option<HashMap<(ChunkPos, bool), Gd<MeshInstance3D>>>,
    /// What `tuft_nodes` show (`grass::growth`).
    growth: HashMap<ChunkPos, Vec<(Pos, Option<Wild>)>>,
    /// The columns whose tufts do not show, and as a texture (`update_mown`).
    mown: BTreeSet<(i32, i32)>,
    /// What `mown` was found from: the world version, and the cells over the blocks ordered, stored and lying.
    mown_of: (u64, Vec<Pos>),
    mown_map: Option<Gd<ImageTexture>>,
    /// The blocks that stop the lamps' light on a level, a texel a column, and what it was made for:
    /// (world version, level) (`update_solid`).
    solid_map: Option<Gd<ImageTexture>>,
    solid_of: Option<(u64, i32)>,
    /// The same for `daylight`.
    day_of: Option<(u64, i32)>,
    day_waits: bool,
    /// The torches that burn on that level: their walls and the sides they hang on; and all that hang there.
    torches: Vec<(Pos, Dir)>,
    hung: Vec<(Pos, Dir)>,
    /// How far each cell of the level is from a burning torch of its room (`torch_room::steps`).
    from_torch: Vec<u8>,
    /// The lamps and torches that shine now, and the way each points (`set_lamps`), for `lamplight_at`.
    shining: Vec<(Vector4, Vector2)>,
    /// The lamps and the torches shine (`set_lamplight`).
    lamplight: bool,
    whole_material: Paint,
    cut_material: Paint,
    /// The caps' material (`CAP_SHADER`), receiving no shadow. Nothing above the cut is left to
    /// cast one; the caps' own (they cast onto the floor) banded them across the screen
    /// at a shadow split.
    cap_material: Gd<ShaderMaterial>,
    /// The caps, one mesh per tile, with each one's cap count and stamp as built.
    cap_tiles: Vec<(Gd<MeshInstance3D>, i64, u64)>,
    /// The caps of the levels shown before, the last left last.
    kept_cuts: Vec<KeptCut>,
    /// The depth badges over deep hollows (`mesher::deep_openings`), kept for reuse; the unused
    /// ones hidden.
    depth_marks: Vec<Badge>,
    /// The ladders' signs (`mesher::ladder_marks`), kept and hidden the same way, and what they show.
    ladder_badges: Vec<Badge>,
    ladder_marks: Vec<mesher::LadderMark>,
    /// `BADGE_SHADER`, which all the badges share.
    badge_shader: Gd<Shader>,
    level_mode: bool,
    /// The whole world as a model of what is dug (`set_model`): its material, and which cells are of it, as of a version of the world.
    model: bool,
    model_material: Gd<ShaderMaterial>,
    glass_material: Gd<ShaderMaterial>,
    model_map: Option<Gd<ImageTexture3D>>,
    model_of: Option<u64>,
    model_cells: ModelCells,
    /// `model_map`'s images, one per row of the world.
    model_layers: Array<Gd<Image>>,
    /// The box round what is dug of it.
    model_box: Aabb,
    /// The planning view's hole in the land (`set_pit`).
    pit: Pit,
    /// The shown level drawn low (`walls::Cut`).
    low_walls: bool,
    /// What the caps show: `None` the whole world, else the cut.
    shown_cut: Option<ShownCut>,
    /// What of the level shown is a hill's top, as the caps were built.
    hills: Hills,
    ground: Ground,
    /// The ramp preview asked for (`set_ramp_preview`): the block a ramp order would carve and
    /// the direction the ramp would rise towards.
    preview: Option<(Pos, Dir)>,
    /// The carves the chunk meshes show, with the world version they were made for, and the
    /// chunks meshed for them (to mesh again when they go).
    shown_carves: (Carves, u64),
    preview_chunks: Vec<ChunkPos>,
    /// The ground's top over each column (`slice::roof`) and 1 where nobody dug it lower, row by row,
    /// and as a texture (`roofs`).
    roofs: Vec<u8>,
    roof_map: Option<Gd<ImageTexture>>,
    /// `set_sky`: what the light of what is under the sky and under cover is made of, and how light the sky is.
    outdoors: [f32; 3],
    night: f32,
    /// The day's light under ground, and the shown level's as a texture (`day`), as of `day_of`.
    daylight: Daylight,
    day_map: Option<Gd<ImageTexture>>,
    /// The shown level's tall rooms (`tall::heights`), as of `solid_of`, and as a texture (`rooms`).
    tall: tall::Tall,
    /// The rooms being dug then (`Sim::rooms_at_work`).
    works: Vec<(Pos, Pos)>,
    tall_map: Option<Gd<ImageTexture>>,
    columns: tall::Columns,
    sunk_map: Option<Gd<ImageTexture>>,
    /// How many levels its highest shows, from the shown one: 1 without any.
    highest: i32,
    /// The ghost terrain shows (`set_ghost`).
    ghost: bool,
    /// The highest level the chunks were last shown for (`show_chunks`).
    chunks_to: Option<i32>,
    /// The chunks so far that nothing of what grows there shows (`fit_plants`).
    bare: BTreeSet<ChunkPos>,
    /// What closes its spirals at its ceiling (`mesher::build_lids`).
    lids: Option<Gd<MeshInstance3D>>,
    base: Base<Node3D>,
}

#[godot_api]
impl INode3D for TerrierView {
    fn init(base: Base<Node3D>) -> Self {
        let shaded = |code: &str| {
            let mut shader = Shader::new_gd();
            let code = code.replace("void vertex()", &format!("{SHARED}void vertex()"));
            let code = [
                ("LAMPS", cut_style::LAMPS.to_string()),
                ("TURF", format!("{:?}", mesher::TURF)),
                ("EARTH", {
                    let [r, g, b] = wall_color(BlockKind::Grass).map(linear);
                    format!("vec3({r:?}, {g:?}, {b:?})")
                }),
                (
                    "GREEN",
                    format!("{:?}", linear(block_color(BlockKind::Grass, false)[1])),
                ),
                ("FIGURES", cut_style::FIGURES.to_string()),
                ("POINTS", cut_style::FIGURE_POINTS.to_string()),
                ("SHADOW_FROM", format!("{:?}", cut_style::SHADOW_FROM)),
                ("SHADE", format!("{:?}", cut_style::SHADOW)),
            ]
            .iter()
            .fold(code, |code, (name, value)| code.replace(name, value));
            shader.set_code(&code);
            let mut material = ShaderMaterial::new_gd();
            material.set_shader(&shader);
            material
        };
        let paint = |code: &str| Paint {
            ground: shaded(code),
            wild: shaded(&code.replacen("render_mode", &format!("{WILD_STENCIL}render_mode"), 1)),
            eye: None,
        };
        let mut whole_material = paint(WHOLE_SHADER);
        whole_material.eye = Some(shaded(
            &WHOLE_SHADER
                .replace("void fragment() {", EYE_ROOFS)
                .replace("\tSPECULAR = 0.5 * (1.0 - gone);", EYE_SHADE)
                // The tile lines help the player place his orders.
                .replace("1.0 - grid * (", "1.0 - 0.0 * ("),
        ));
        let mut model_material = shaded(
            &WHOLE_SHADER
                .replace("void fragment() {", MODEL_ONLY)
                .replace("\tALBEDO = albedo * (1.0 - gone);", MODEL_SHADE)
                .replacen(
                    "render_mode",
                    "stencil_mode write, compare_always, 2;\nrender_mode",
                    1,
                ),
        );
        let mut glass_material = ShaderMaterial::new_gd();
        let mut glass = Shader::new_gd();
        glass.set_code(GLASS_SHADER);
        glass_material.set_shader(&glass);
        model_material.set_next_pass(&glass_material);
        let ([r, g, b], hue) = meadow_style::MEADOW;
        let [cool, warm] = meadow_style::TINTS.map(Vector3::from_array);
        for (name, value) in [
            ("meadow", Vector4::new(r, g, b, hue).to_variant()),
            (
                "slope",
                Vector3::from_array(meadow_style::SLOPE).to_variant(),
            ),
            ("rise", meadow_style::RISE.to_variant()),
            (
                "rise_reach",
                Vector2::from_array(meadow_style::RISE_REACH).to_variant(),
            ),
            ("lee", Vector3::from_array(meadow_style::LEE).to_variant()),
            (
                "to_sun",
                Vector3::from_array(meadow_style::TO_SUN).to_variant(),
            ),
            ("grid", meadow_style::GRID.to_variant()),
            ("tint_cool", cool.to_variant()),
            ("tint_warm", warm.to_variant()),
            (
                "patches",
                Vector2::from_array(meadow_style::TINT_PATCHES).to_variant(),
            ),
        ] {
            whole_material.set_shader_parameter(name, &value);
            model_material.set_shader_parameter(name, &value);
        }
        let mut cap_material = shaded(CAP_SHADER);
        cap_material.set_shader_parameter("grid", &cut_style::CAP_GRID.to_variant());
        cap_material.set_shader_parameter("grain", &cut_style::CAP_GRAIN.to_variant());
        cap_material.set_shader_parameter("turf_grid", &cut_style::GRID.to_variant());
        cap_material.set_shader_parameter(
            "hollow",
            &Vector3::from_array(cut_style::HOLLOW).to_variant(),
        );
        cap_material.set_shader_parameter(
            "hollow_reach",
            &Vector2::from_array(cut_style::HOLLOW_REACH).to_variant(),
        );
        let mut cut_material = paint(CUT_SHADER);
        for (name, ([r, g, b], hue)) in [("meadow", cut_style::MEADOW), ("hill", cut_style::HILL)] {
            cut_material.set_shader_parameter(name, &Vector4::new(r, g, b, hue).to_variant());
        }
        for (name, value) in [
            ("steps", cut_style::DEPTH_STEPS),
            ("open_steps", cut_style::OPEN_STEPS),
            ("open_cool", cut_style::OPEN_COOL),
            ("cool", cut_style::DEPTH_COOL),
        ] {
            cut_material.set_shader_parameter(name, &Vector3::from_array(value).to_variant());
        }
        for (name, value) in [
            (
                "lamp_color",
                Vector3::from_array(cut_style::LAMP).to_variant(),
            ),
            ("lamp_reach", cut_style::LAMP_REACH.to_variant()),
            ("lamp_behind", cut_style::LAMP_BEHIND.to_variant()),
            (
                "to_sun",
                Vector3::from_array(meadow_style::TO_SUN).to_variant(),
            ),
        ] {
            cut_material.set_shader_parameter(name, &value);
            whole_material.set_shader_parameter(name, &value);
        }
        cut_material.set_shader_parameter("grid", &cut_style::GRID.to_variant());
        cut_material.set_shader_parameter("meadow_grid", &cut_style::MEADOW_GRID.to_variant());
        for material in [
            &mut cut_material.ground,
            &mut cut_material.wild,
            &mut cap_material,
        ] {
            let [cool, warm] = cut_style::TINTS.map(Vector3::from_array);
            let [near, far] = cut_style::POINTER_REACH;
            let [broad, small] = cut_style::TINT_PATCHES;
            for (name, value) in [
                ("tint_cool", cool.to_variant()),
                ("tint_warm", warm.to_variant()),
                ("patches", Vector2::new(broad, small).to_variant()),
                ("pointer_reach", Vector2::new(near, far).to_variant()),
                ("pointer_grid", cut_style::POINTER_GRID.to_variant()),
            ] {
                material.set_shader_parameter(name, &value);
            }
        }
        let mut badge_shader = Shader::new_gd();
        badge_shader.set_code(BADGE_SHADER);
        Self {
            sim: OnEditor::default(),
            chunk_nodes: HashMap::new(),
            tuft_nodes: HashMap::new(),
            eye_nodes: None,
            growth: HashMap::new(),
            mown: BTreeSet::new(),
            mown_of: (0, Vec::new()),
            mown_map: None,
            solid_map: None,
            solid_of: None,
            day_of: None,
            day_waits: false,
            torches: Vec::new(),
            hung: Vec::new(),
            from_torch: Vec::new(),
            shining: Vec::new(),
            lamplight: true,
            whole_material,
            cut_material,
            cap_material,
            cap_tiles: Vec::new(),
            kept_cuts: Vec::new(),
            depth_marks: Vec::new(),
            ladder_badges: Vec::new(),
            ladder_marks: Vec::new(),
            badge_shader,
            level_mode: false,
            model: false,
            model_material,
            glass_material,
            model_map: None,
            model_of: None,
            model_cells: ModelCells::default(),
            model_layers: Array::new(),
            model_box: Aabb::default(),
            pit: Pit::default(),
            low_walls: false,
            shown_cut: None,
            hills: Hills::default(),
            ground: Ground::default(),
            preview: None,
            shown_carves: (Vec::new(), 0),
            preview_chunks: Vec::new(),
            roofs: Vec::new(),
            roof_map: None,
            outdoors: [1.0; 3],
            night: 0.0,
            daylight: Daylight::default(),
            day_map: None,
            tall: tall::Tall::default(),
            works: Vec::new(),
            tall_map: None,
            columns: tall::Columns::default(),
            sunk_map: None,
            highest: 1,
            ghost: false,
            chunks_to: None,
            bare: BTreeSet::new(),
            lids: None,
            base,
        }
    }
}

#[godot_api]
impl TerrierView {
    /// Whether what is wild on `block` shows: open grass no order nor stockpile has cleared, off the ways up and down.
    fn grows_wild(&self, block: Pos) -> bool {
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        world.in_bounds(block)
            && !self.mown.contains(&(block.x, block.z))
            && grass::is_open_grass(world, block)
            && !wild::on_a_way(world, block)
    }

    /// Rebuilds the meshes of every chunk changed since the last call (all of them the first
    /// time), then brings the cutaway up to date (the shared level and level mode). Returns
    /// `{chunks, usec, cut_usec, caps}`: `cut_usec` is the cutaway's update, -1 when it had
    /// nothing to do, `caps` its cap count. Call each frame while the 3D view is shown; changes
    /// made while it is hidden wait here until then.
    #[func]
    fn sync_terrain(&mut self) -> VarDictionary {
        let start = Instant::now();
        let mut sim = self.sim.clone();
        let mut bridge = sim.bind_mut();
        let mut chunks = bridge.take_changed_chunks();
        self.update_roofs(bridge.sim().world(), bridge.grounds(), &chunks);
        let version = bridge.world_version();
        self.update_mown(bridge.sim(), version);
        if self.level_mode {
            let level = bridge.view_level();
            // The light under ground waits for the frame after a chunk is meshed: with it, digging a block took too long to go unseen.
            let same = self.day_of.is_some_and(|(_, of)| of == level);
            self.day_waits = !self.day_waits && same && !chunks.is_empty();
            if !self.day_waits {
                let stamps = bridge.tile_stamps();
                self.update_daylight(
                    bridge.sim().world(),
                    bridge.grounds(),
                    stamps,
                    version,
                    level,
                );
            }
            self.update_tall(bridge.sim(), bridge.tile_stamps(), version, level);
            self.update_solid(bridge.sim().world(), version, level);
        }
        if self.model && self.model_of != Some(version) {
            let stamps = bridge.tile_stamps();
            self.update_model(bridge.sim(), bridge.grounds(), stamps, version);
        }
        let carves: Carves = self.preview.into_iter().collect();
        let wanted_cut = (self.level_mode).then(|| (bridge.view_level(), carves.clone()));
        let carves_changed = (&carves, version) != (&self.shown_carves.0, self.shown_carves.1);
        let turned = self.turn_cut(bridge.tile_stamps(), &wanted_cut);
        let mut cut_tiles = self.stale_cut_tiles(bridge.tile_stamps(), &wanted_cut, turned);
        // The world as the chunks and caps show it: with the carves done. Copied only when
        // something is to be meshed.
        let needed = !chunks.is_empty() || carves_changed || !cut_tiles.is_empty();
        // A ramp up and a ramp down rising the same way carve the same blocks.
        let after = (needed && !carves.is_empty()).then(|| {
            let orders: Vec<(Pos, OrderKind)> = (carves.iter())
                .map(|&(p, rise)| {
                    let open = bridge.sim().world().is_air(p);
                    let laid = OrderKind::Build(rise);
                    (p, if open { laid } else { OrderKind::RampUp(rise) })
                })
                .collect();
            world_after(bridge.sim().world(), &orders).0
        });
        let world = after.as_ref().unwrap_or(bridge.sim().world());
        if let (false, Some((level, _))) = (cut_tiles.is_empty(), &wanted_cut) {
            // Digging may leave a hill of the country, or the other way: seen in tiles nothing else changed in.
            let stamps = bridge.tile_stamps();
            let hills = match &after {
                Some(carved) => Hills::of(carved, *level), // the stamps are not this world's
                None => (self.ground).hills(world, *level, stamps),
            };
            let turned: BTreeSet<usize> = (hills.changed(&self.hills))
                .flat_map(|(x, z)| stamps.near(x, z))
                .chain(cut_tiles)
                .collect();
            cut_tiles = turned.into_iter().collect();
            self.hills = hills;
        }
        if carves_changed {
            chunks.extend(self.preview_chunks.drain(..));
            let cells: Vec<Pos> = carves.iter().flat_map(|&(p, _)| [p, p.up()]).collect();
            self.preview_chunks = chunks_around(world, &cells);
            chunks.extend(self.preview_chunks.iter().copied());
            self.shown_carves = (carves, version);
        }
        let override_material = self.override_material();
        let (width, grounds) = (world.size().x, bridge.grounds());
        let undug = |x: i32, z: i32| {
            slice::roof(world, x, z).unwrap_or(0) >= grounds[(z * width + x) as usize]
        };
        for &chunk in &chunks {
            let data = mesher::build_chunk_over(world, chunk, &undug);
            let mesh = to_array_mesh(&data, &self.whole_material.ground.clone().upcast());
            let mut node = match self.chunk_nodes.get(&chunk) {
                Some(node) => node.clone(),
                None => {
                    let mut node = MeshInstance3D::new_alloc();
                    node.set_name(&format!("chunk_{}_{}_{}", chunk.x, chunk.y, chunk.z));
                    node.set_material_override(override_material.as_ref());
                    self.base_mut().add_child(&node);
                    self.chunk_nodes.insert(chunk, node.clone());
                    node
                }
            };
            node.set_mesh(mesh.as_ref());
            self.show_tufts(chunk, grass::growth(world, chunk));
            self.show_to_eye(chunk);
        }
        let usec = start.elapsed().as_micros() as i64;
        let (mut cut_usec, mut caps) = (-1, 0);
        if !cut_tiles.is_empty() || turned {
            let start = Instant::now();
            let stamps = bridge.tile_stamps();
            caps = self.show_cut(world, bridge.sim().known(), stamps, wanted_cut, &cut_tiles);
            cut_usec = start.elapsed().as_micros() as i64;
        }
        if !chunks.is_empty() || self.chunks_to != self.highest_drawn() {
            self.show_chunks();
        }
        dict(&[
            ("chunks", (chunks.len() as i64).to_variant()),
            ("usec", usec.to_variant()),
            ("cut_usec", cut_usec.to_variant()),
            ("caps", caps.to_variant()),
        ])
    }

    /// The ramp tools' hover preview: with `on`, the chunks around `block` and the caps show the
    /// world as a ramp order there would leave it, the ramp rising towards `rise` (a unit
    /// horizontal Vector3i) and the block above cleared when solid; off, the world as it is.
    /// Applied at the next `sync_terrain`. Nothing shows where the order could not be done.
    #[func]
    fn set_ramp_preview(&mut self, on: bool, block: Vector3i, rise: Vector3i) {
        let dir = flat_dir(rise);
        self.preview = match dir {
            Some(d) if on => Some((to_pos(block), d)),
            _ => None,
        };
    }

    /// The height of the ground over each column, a texel each, in levels (red), and whether nobody
    /// dug it lower (green, 0 or 1), for the see-through pass (xray.gd) and the cut's depth fade. The same texture from one `sync_terrain` to the next, but for a world of
    /// another size.
    #[func]
    fn roofs(&self) -> Option<Gd<ImageTexture>> {
        self.roof_map.clone()
    }

    /// Whether ground covers something at `at`, in the whole world: hidden, it does not show through
    /// (xray.gdshader, the same rule). False in level mode, which has its own rule, and in the model, which shows it.
    #[func]
    fn is_buried(&self, at: Vector3) -> bool {
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        let bridge = self.sim.bind();
        !self.level_mode
            && !self.model
            && (slice::roof(bridge.sim().world(), x, z)).is_some_and(|top| slice::buried(top, at.y))
    }

    /// Whether something at `at` (a dwarf's feet, an item, the middle of an ordered block) is out of
    /// sight, so that no crown in front of it gives way: buried in the whole world (`is_buried`), in
    /// level mode above the cut or under the shown floor (`slice::cut_hides`).
    #[func]
    fn is_out_of_sight(&self, at: Vector3) -> bool {
        if !self.level_mode {
            return self.is_buried(at);
        }
        let cell = Pos::new(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        let bridge = self.sim.bind();
        slice::cut_hides(bridge.sim().world(), bridge.view_level(), cell)
    }

    /// Where the pointer is on the ground, in level mode: the tile lines are sharper round it
    /// (`cut_style::POINTER_GRID`). With `on` false, nowhere.
    #[func]
    fn set_pointer(&mut self, on: bool, at: Vector3) {
        let pointer = Vector3::new(at.x, at.z, f32::from(u8::from(on))).to_variant();
        self.cut_material.set_shader_parameter("pointer", &pointer);
        self.cap_material.set_shader_parameter("pointer", &pointer);
    }

    /// The hats' lamps in level mode, or the even light of before: with `on`, what is dug under cover
    /// keeps `cut_style::GLOOM` of the day's light, and `set_lamps`'s shine there.
    #[func]
    fn set_lamplight(&mut self, on: bool) {
        self.lamplight = on;
        let gloom = if on { cut_style::GLOOM } else { [1.0; 3] };
        self.cut_material
            .set_shader_parameter("gloom", &Vector3::from_array(gloom).to_variant());
        let cool = if on { cut_style::DAY_COOL } else { [1.0; 3] };
        self.cut_material
            .set_shader_parameter("day_cool", &Vector3::from_array(cool).to_variant());
        let lee = if on { cut_style::GLOOM_LEE } else { 1.0 };
        self.cut_material
            .set_shader_parameter("gloom_lee", &lee.to_variant());
        if !on {
            self.set_lamps(
                PackedVector4Array::new(),
                PackedVector2Array::new(),
                Vector3::ZERO,
                0.0,
            );
        }
    }

    /// The light of the hour (daylight.gd): `outdoors`, what to multiply the engine's light by for what lies under the sky (linear, per
    /// channel); `share`, how much of noon's that is lit by already; `night`, how dark the sky is, 0 to 1; `mist`, what the world ends in; `to_sun`, the way to the sun
    /// or the moon; `dew`, how much of it the grass has.
    #[func]
    fn set_sky(
        &mut self,
        outdoors: Vector3,
        share: Vector3,
        night: f32,
        mist: Color,
        to_sun: Vector3,
        dew: f32,
    ) {
        self.outdoors = outdoors.to_array();
        self.night = night;
        let values = [
            ("sky_share", share.to_variant()),
            ("outdoors", outdoors.to_variant()),
            ("to_sun", to_sun.to_variant()),
            ("mist", mist.to_variant()),
            ("night", self.night.to_variant()),
            ("dew", dew.to_variant()),
        ];
        for (name, value) in values {
            self.whole_material.set_shader_parameter(name, &value);
            self.cut_material.set_shader_parameter(name, &value);
        }
        // Half way to the day's: what is shown there is laid out by hand.
        let of = |power: f32| Vector3::from_array(outdoors.to_array().map(|c| c.powf(power)));
        (self.cap_material).set_shader_parameter("outdoors", &outdoors.to_variant());
        (self.cap_material).set_shader_parameter("mass_light", &of(0.3).to_variant());
        (self.model_material).set_shader_parameter("outdoors", &of(0.3).to_variant());
    }

    /// How dark the sky is, 0 by day to 1 at night.
    #[func]
    fn night(&self) -> f32 {
        self.night
    }

    /// Whether nothing is over what stands at `at`.
    #[func]
    fn is_outdoors(&self, at: Vector3) -> bool {
        let width = self.roof_map.as_ref().map_or(0, |map| map.get_width());
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        x >= 0
            && z >= 0
            && x < width
            && (self.roofs.get(2 * (z * width + x) as usize))
                .is_some_and(|&roof| at.y > f32::from(roof) - 0.3)
    }

    /// Whether a bush grows in `cell`, as drawn.
    #[func]
    fn bush_at(&self, cell: Vector3i) -> bool {
        let block = Pos::new(cell.x, cell.y - 1, cell.z);
        self.grows_wild(block) && wild::wild(block) == Some(wild::Wild::Bush)
    }

    /// Where a dwarf standing in `cell` can rest a foot on a wild stone or stump (`wild::footrest`), as drawn: the
    /// point under his sole; `Vector3.INF` for none.
    #[func]
    fn footrest(&self, cell: Vector3i) -> Vector3 {
        let block = Pos::new(cell.x, cell.y - 1, cell.z);
        if !self.grows_wild(block) {
            return Vector3::INF;
        }
        wild::footrest(block).map_or(Vector3::INF, |[x, high, z]| {
            let floor = self.drawn_height(cell.y as f32);
            Vector3::new(cell.x as f32 + x, floor + high, cell.z as f32 + z)
        })
    }

    /// How far from the middle of `cell` a dwarf standing there finds something to lean his back on towards `way` (a
    /// horizontal unit vector), a wall or a tree, as drawn; -1 for nothing (`backrest`).
    #[func]
    fn backrest(&self, cell: Vector3i, way: Vector3i) -> f32 {
        let bridge = self.sim.bind();
        flat_dir(way)
            .and_then(|d| backrest(bridge.sim(), to_pos(cell), d))
            .unwrap_or(-1.0)
    }

    /// Whether the tufts of grass and what else is wild (`grass.rs`, `wild.rs`) show, for the shots.
    #[func]
    fn set_wild(&mut self, on: bool) {
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("grown", &on.to_variant());
        }
    }

    /// How much the matter of rock and earth shows (`SHARED`'s `matter`), 0 to 1, for the shots.
    #[func]
    fn set_matter(&mut self, share: f32) {
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("relief", &share.to_variant());
        }
        (self.model_material).set_shader_parameter("relief", &share.to_variant());
    }

    /// The lamps lit on the shown level: where each is and its strength (0 to 1, `w`), and the way it
    /// points (x, z). The level's torches shine after them, those nearest `focus` first, all around: no
    /// way they point, but how far their flame leans, under 0.1. They dance with `time`, the game's in seconds. The first
    /// `cut_style::LAMPS` of all shine.
    #[func]
    fn set_lamps(
        &mut self,
        mut at: PackedVector4Array,
        mut pointing: PackedVector2Array,
        focus: Vector3,
        time: f64,
    ) {
        let mut torches = match self.lamplight {
            true if self.level_mode => self.torch_flames(),
            _ => Vec::new(),
        };
        let far = |t: &Vector3| (t.x - focus.x).powi(2) + (t.z - focus.z).powi(2);
        torches.sort_by(|a, b| far(a).total_cmp(&far(b)));
        torches.truncate(cut_style::LAMPS.saturating_sub(at.len()));
        for t in torches {
            let (strength, lean) = cut_style::dance(t.x, t.z, time);
            at.push(Vector4::new(t.x, t.y, t.z, cut_style::TORCH * strength));
            pointing.push(Vector2::new(lean[0], lean[1]));
        }
        let count = at.len().min(pointing.len()).min(cut_style::LAMPS);
        self.shining.clear();
        (self.shining).extend(
            at.as_slice()
                .iter()
                .copied()
                .zip(pointing.as_slice().iter().copied()),
        );
        if count > 0 {
            for material in [&mut self.whole_material, &mut self.cut_material] {
                material.set_shader_parameter("lamps", &at.to_variant());
                material.set_shader_parameter("beams", &pointing.to_variant());
            }
        }
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("lamp_count", &(count as i32).to_variant());
        }
    }

    /// The dwarves the torches cast the shadows of (`cut_style::FIGURE_POINTS` points each, in the world:
    /// waist, head, hands, feet, the ends of two bars he holds, `w` their half thickness), the first `cut_style::FIGURES` of them.
    #[func]
    fn set_figures(&mut self, points: PackedVector4Array) {
        let count = (points.len() / cut_style::FIGURE_POINTS).min(cut_style::FIGURES);
        if count > 0 {
            (self.cut_material).set_shader_parameter("figures", &points.to_variant());
        }
        (self.cut_material).set_shader_parameter("figure_count", &(count as i32).to_variant());
    }

    /// Whether a torch of the shown level lights the cell `at` is in (`cut_style::TORCH_LIT`), or the day
    /// (`cut_style::DAY_LIT`), or whether he is in a room with torches (`torch_room`): a dwarf needs no lamp there. `already`: it was so for him just before.
    #[func]
    fn torch_lit(&self, at: Vector3, already: bool) -> bool {
        let Some((_, level)) = self.solid_of else {
            return false;
        };
        let reach = cut_style::TORCH_LIT[usize::from(already)];
        if self.day_at(at) * (1.0 - self.night) > cut_style::DAY_LIT[usize::from(already)] {
            return true;
        }
        let cell = |x: f32, z: f32| Pos::new(x.floor() as i32, level, z.floor() as i32);
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        let here = cell(at.x, at.z);
        let far = (world.in_bounds(here))
            .then(|| {
                self.from_torch
                    .get((here.z * world.size().x + here.x) as usize)
            })
            .flatten();
        if far.is_some_and(|&far| far <= torch_room::ROOM_LIT[usize::from(already)])
            && !self.is_outdoors(at)
        {
            return true;
        }
        self.torches.iter().any(|&(p, side)| {
            let front = Pos::new(p.x, level, p.z);
            let front = side.step(front, 0);
            let (dx, dz) = (front.x as f32 + 0.5 - at.x, front.z as f32 + 0.5 - at.z);
            dx * dx + dz * dz < reach * reach && in_sight(world, cell(at.x, at.z), front)
        })
    }

    /// The torches that hang on the shown level, burning or not: `{wall, side, flame}`, the wall's block, the way out of it and where the
    /// flame is drawn.
    #[func]
    fn hung_torches(&self) -> Array<VarDictionary> {
        (self.hung.iter().zip(self.flames_of(&self.hung)))
            .map(|(&(p, side), flame)| {
                let (dx, dz) = side.delta();
                dict(&[
                    ("wall", Vector3i::new(p.x, p.y, p.z).to_variant()),
                    ("side", Vector3::new(dx as f32, 0.0, dz as f32).to_variant()),
                    ("flame", flame.to_variant()),
                ])
            })
            .collect()
    }

    /// How many torches burn on the shown level, for the shots.
    #[func]
    fn torch_count(&self) -> i32 {
        self.torches.len() as i32
    }

    #[func]
    fn most_lamps(&self) -> i32 {
        cut_style::LAMPS as i32
    }

    /// Level mode: whether a block of the shown level lies right over the cell `at` is in.
    #[func]
    fn is_under_cut(&self, at: Vector3) -> bool {
        let over = Pos::new(
            at.x.floor() as i32,
            at.y.floor() as i32 + 1,
            at.z.floor() as i32,
        );
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        self.level_mode
            && over.y == bridge.view_level()
            && world.in_bounds(over)
            && world.get(over).is_solid()
    }

    /// Level mode: whether `at` is in a tall room whose floor is the shown level, which shows whole
    /// (`tall::heights`): who climbs its ladder or stands high in it does too.
    #[func]
    fn is_in_tall_room(&self, at: Vector3) -> bool {
        let width = self.tall_map.as_ref().map_or(0, |map| map.get_width());
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        if !self.level_mode || x < 0 || z < 0 || x >= width {
            return false;
        }
        let high = self.tall.heights.get((z * width + x) as usize).copied();
        let over = at.y - self.sim.bind().view_level() as f32;
        over >= 0.0 && over < f32::from(high.unwrap_or(0)) - 0.05
    }

    /// Level mode: the world cut at the shared level (`TerrierSim.view_level`), or the whole
    /// world. Applied at the next `sync_terrain`.
    #[func]
    fn set_level_mode(&mut self, on: bool) {
        self.level_mode = on;
    }

    /// The ground for a dwarf's eyes (dwarf_eye.gd): the whole of it, ceilings and all, on a layer of its own (`EYE_LAYER`), however the main
    /// view is cut. It is kept while `on`.
    #[func]
    fn set_eye(&mut self, on: bool) {
        if on == self.eye_nodes.is_some() {
            return;
        }
        if let Some(nodes) = self.eye_nodes.take() {
            for mut node in nodes.into_values() {
                node.queue_free();
            }
            return;
        }
        self.eye_nodes = Some(HashMap::new());
        let mut chunks: Vec<ChunkPos> = self.chunk_nodes.keys().copied().collect();
        chunks.sort_unstable(); // drawn in the same order in every run
        for chunk in chunks {
            self.show_to_eye(chunk);
        }
    }

    /// Where the eyes of a dwarf whose feet are at `feet` may be, nearest to `at`: out of the rock (`eyes::clear`).
    #[func]
    fn clear_eyes(&self, at: Vector3, feet: Vector3) -> Vector3 {
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        let body = Pos::new(
            feet.x.floor() as i32,
            (feet.y + 0.5).floor() as i32,
            feet.z.floor() as i32,
        );
        Vector3::from_array(eyes::clear(|p| world.is_full(p), at.to_array(), body))
    }

    /// The whole world as it is, or as a model: what the colony knows underground, seen through the ground, which is left as glass. Applied at
    /// the next `sync_terrain`; the level mode comes first.
    #[func]
    fn set_model(&mut self, on: bool) {
        self.model = on;
        let material = self.override_material();
        for node in self.chunk_nodes.values_mut() {
            node.set_material_override(material.as_ref());
        }
        self.show_chunks();
    }

    /// Hides what grows where `camera`, in a view `height` pixels high, sees it too small (`wild::is_too_small`): the shaders folded it
    /// all, blade after blade, but the ghost terrain's. Call it right before each frame is drawn, the camera in its place.
    #[func]
    fn fit_plants(&mut self, camera: Gd<Camera3D>, height: f32) {
        let eye = camera.get_camera_transform();
        let back = eye.basis.col_c().to_array();
        let scale = 0.5 * camera.get_camera_projection().cols[1].y.abs() * height;
        let bare: BTreeSet<ChunkPos> = (self.tuft_nodes.keys().copied())
            .filter(|&chunk| {
                let low = World::chunk_origin(chunk);
                let low = [low.x, low.y, low.z].map(|a| a as f32);
                wild::is_too_small(low, eye.origin.to_array(), back, scale)
            })
            .collect();
        if bare != self.bare {
            self.bare = bare;
            self.show_chunks();
        }
    }

    /// The model with the land as it is round it, not of glass, and open over a pit (`set_pit`): the planning view (planning.gd).
    #[func]
    fn set_planning(&mut self, on: bool) {
        self.model_material
            .set_shader_parameter("planned", &on.to_variant());
        if on {
            self.model_material.set_next_pass(Gd::null_arg());
        } else {
            self.model_material.set_next_pass(&self.glass_material);
        }
        self.set_model(on);
    }

    /// The planning view's pit over the columns from `low` to `high` (excluded), its bottom at `low`: the ground is not drawn where one looks
    /// into it, nor what is dug from the height `lid` up. Returns how high the ground goes there.
    #[func]
    fn set_pit(&mut self, low: Vector3, high: Vector3, lid: f32) -> f32 {
        let top = {
            let bridge = self.sim.bind();
            let world = bridge.sim().world();
            (low.z as i32..high.z as i32)
                .flat_map(|z| (low.x as i32..high.x as i32).map(move |x| (x, z)))
                .filter_map(|(x, z)| world.surface_level(x, z))
                .max()
                .unwrap_or(0) as f32
        };
        self.pit = Pit {
            low,
            high: Vector3 { y: top, ..high },
        };
        for (name, value) in [
            ("pit_low", self.pit.low.to_variant()),
            ("pit_high", self.pit.high.to_variant()),
            ("lid", lid.to_variant()),
        ] {
            self.model_material.set_shader_parameter(name, &value);
        }
        top
    }

    /// Which of the things standing on the land, their feet at `feet`, `tall` metres each, stand before the pit seen from `eye`.
    #[func]
    fn before_pit(
        &self,
        eye: Vector3,
        feet: PackedVector3Array,
        tall: PackedFloat32Array,
    ) -> PackedByteArray {
        (feet.as_slice().iter().zip(tall.as_slice()))
            .map(|(&foot, &tall)| u8::from(self.pit.hidden_by(eye, foot, tall)))
            .collect()
    }

    /// The box round what is dug under the ground and known, as of the last `sync_terrain` with the model on; empty for nothing.
    #[func]
    fn dug_box(&self) -> Aabb {
        self.model_box
    }

    /// Has the model told what is dug anew at the next `sync_terrain`, for the shots to time it.
    #[func]
    fn forget_model(&mut self) {
        self.model_of = None;
    }

    /// Whether `set_model` is on.
    #[func]
    fn is_model(&self) -> bool {
        self.model
    }

    /// Fits the badges to a view `height` blocks high (`Badge::FULL_FROM`), each frame.
    #[func]
    fn size_badges(&mut self, height: f32) {
        let scale = Vector3::ONE * (height / Badge::FULL_FROM).clamp(Badge::LEAST, 1.0);
        for badge in self.depth_marks.iter_mut().chain(&mut self.ladder_badges) {
            if badge.node.get_scale() != scale {
                badge.node.set_scale(scale);
            }
        }
    }

    /// The ladders' signs the cut shows (`mesher::ladder_marks`), for the shots: each `{cell,
    /// at, sign}`, `at` the middle of its badge. Up to date after `sync_terrain`.
    #[func]
    fn ladder_signs(&self) -> Array<VarDictionary> {
        (self.ladder_marks.iter().zip(&self.ladder_badges))
            .map(|(m, badge)| {
                dict(&[
                    ("cell", Vector2i::new(m.cell.0, m.cell.1).to_variant()),
                    ("at", badge.node.get_position().to_variant()),
                    ("sign", m.sign.to_string().to_variant()),
                ])
            })
            .collect()
    }

    #[func]
    fn level_mode(&self) -> bool {
        self.level_mode
    }

    /// The depth fade's factor `depth` whole levels under the shown level's floor, under the open sky
    /// (`cut_style::open_factor`; white at the floor and above), as a linear colour to multiply by: the
    /// trees', which stand nowhere else.
    #[func]
    fn open_fade_color(&self, depth: i32) -> Color {
        let [r, g, b] = cut_style::open_factor(depth as f32);
        Color::from_rgb(r, g, b)
    }

    /// `fade_at` for a dwarf or an item, by the light of the lamps and torches under cover
    /// (`cut_style::figure_light`); it never gets as dark as the ground (`cut_style::FIGURE_MIN`).
    #[func]
    fn figure_fade_at(&self, at: Vector3) -> Color {
        let c = self.fade_at(at);
        let day = match self.level_mode && self.lamplight {
            true => self.day_at(at),
            false => 1.0,
        };
        let near = self.lamplight_at(at).unwrap_or(0.0);
        let lamps = cut_style::figure_light(near);
        // In the open, the hour's light, or that of the lamps at night.
        let open = self.outdoors.map(|sky| {
            let sky = sky.max(cut_style::FIGURE_NIGHT.min(sky * 2.0));
            sky + (1.0 - sky).max(0.0) * near * self.night
        });
        let own = [c.r, c.g, c.b];
        let [r, g, b] = std::array::from_fn(|i| {
            let covered = lamps[i] * (1.0 - day);
            let whole = covered + day;
            // Never as dark as the ground, but for the night.
            let kept = (own[i] * whole).max(cut_style::FIGURE_MIN) / whole;
            let light = kept * (covered + day * open[i]);
            light.min(1.0)
        });
        Color::from_rgb(r, g, b)
    }

    /// Colours the items of `shown`, whose feet are at `feet`, by `figure_fade_at`: the lamps move.
    #[func]
    fn light_items(&self, mut shown: Gd<MultiMesh>, feet: PackedVector3Array) {
        for (i, &at) in feet.as_slice().iter().enumerate() {
            let color = self.figure_fade_at(at).linear_to_srgb();
            shown.set_instance_color(i as i32, color);
        }
    }

    /// How much of the day's light reaches what stands at `at`, 0 to 1 (`daylight.rs`).
    fn day_at(&self, at: Vector3) -> f32 {
        let bridge = self.sim.bind();
        // A foot may be a little in the ground.
        let y = (at.y + 0.3).floor() as i32;
        self.daylight.between(bridge.sim().world(), at.x, y, at.z)
    }

    /// How lit by the lamps and torches what stands at `at` is, 0 to 1, as the cut shader's `lamplight` has
    /// it for the ground; `None` in the open by day, or with the lamps off.
    fn lamplight_at(&self, at: Vector3) -> Option<f32> {
        if !self.lamplight || !self.level_mode && self.night == 0.0 {
            return None;
        }
        // The whole world's lamps are those of the open country, where nothing much stands in their way.
        let level = match self.level_mode {
            true => Some(self.solid_of?.1),
            false => None,
        };
        let width = self.roof_map.as_ref()?.get_width();
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        if x < 0 || z < 0 || x >= width {
            return None;
        }
        let roof = *self.roofs.get(2 * (z * width + x) as usize)?;
        if at.y > f32::from(roof) - 0.3 && self.night == 0.0 {
            return None;
        }
        let bridge = self.sim.bind();
        let world = bridge.sim().world();
        let sum: f32 = (self.shining.iter())
            .map(|&(lamp, beam)| {
                let (dx, dz) = (lamp.x - at.x, lamp.z - at.z);
                let far = dx.hypot(dz);
                if far >= cut_style::LAMP_REACH {
                    return 0.0;
                }
                let near = 1.0 - (far / cut_style::LAMP_REACH).powi(2);
                let ahead = match beam.length() < 0.1 {
                    true => 1.0,
                    false => {
                        let along = -(dx * beam.x + dz * beam.y) / far.max(0.6);
                        let t = ((along + 0.1) / 0.9).clamp(0.0, 1.0);
                        cut_style::LAMP_BEHIND
                            + (1.0 - cut_style::LAMP_BEHIND) * t * t * (3.0 - 2.0 * t)
                    }
                };
                let shine = 0.8 * lamp.w * near * near * ahead;
                let seen = |level: i32| {
                    let from = Pos::new(lamp.x.floor() as i32, level, lamp.z.floor() as i32);
                    in_sight(world, Pos::new(x, level, z), from)
                };
                match shine > 0.01 && level.is_none_or(seen) {
                    true => shine,
                    false => 0.0,
                }
            })
            .sum();
        Some(1.0 - (-1.6 * sum).exp())
    }

    /// How many levels under the shown one the floor of the room `at` is in is, seen from one of its upper levels
    /// (`tall::sunk`): the room is lit as from its floor. 0 elsewhere.
    #[func]
    fn sunk_under(&self, at: Vector3) -> i32 {
        let at = Pos::new(at.x.floor() as i32, 0, at.z.floor() as i32);
        self.tall.sunk_at(self.sim.bind().sim().world().size(), at)
    }

    /// The depth fade's factor, the same way, for what stands at `at` (its real height, whatever it is
    /// drawn at): that of the ground there, as the cut shader has it. White in the whole world.
    #[func]
    fn fade_at(&self, at: Vector3) -> Color {
        if !self.level_mode {
            return Color::WHITE;
        }
        let mut depth = self.sim.bind().view_level() as f32 - at.y;
        let width = self.roof_map.as_ref().map_or(0, |map| map.get_width());
        let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
        let inside = x >= 0 && z >= 0 && x < width;
        if inside {
            depth -= self.sunk_under(at) as f32;
        }
        let column =
            (inside.then(|| 2 * (z * width + x) as usize)).and_then(|i| self.roofs.get(i..i + 2));
        // A foot may be a little in the ground.
        let open = column.is_some_and(|c| c[1] == 1 && at.y > f32::from(c[0]) - 0.3);
        let [r, g, b] = if open {
            cut_style::open_factor(depth)
        } else {
            cut_style::depth_factor(depth)
        };
        Color::from_rgb(r, g, b)
    }

    /// Draws the shown level's walls and hills this high, in blocks, for a level step to be seen as a move (main.gd `_move_rim`): from 0,
    /// where the last level's stood, up to the cut's own, or down to it. Picking goes by the cut's own.
    #[func]
    fn set_rim(&mut self, height: f32) {
        let share = height.max(0.0).to_variant();
        self.cut_material.set_shader_parameter("share", &share);
        self.cap_material.set_shader_parameter("share", &share);
        let lag = height - self.cut(0).share();
        (self.cut_material).set_shader_parameter("lag", &lag.to_variant());
    }

    /// The shown level drawn low in level mode, walls, hills and slopes alike, or at its full height
    /// (`walls::Cut`). At once: nothing is meshed again.
    #[func]
    fn set_low_walls(&mut self, on: bool) {
        self.low_walls = on;
        self.set_rim(self.cut(0).share());
        if let Some(cut) = self.shown() {
            self.lift_badges(cut.level);
        }
    }

    #[func]
    fn low_walls(&self) -> bool {
        self.low_walls
    }

    /// Where something at height `y` of the world is drawn: lower on a low level (`walls::Cut::drawn`),
    /// the same outside level mode.
    #[func]
    fn drawn_height(&self, y: f32) -> f32 {
        self.shown().map_or(y, |cut| cut.drawn(y))
    }

    /// Whether what is at height `y` of the world, not as drawn, is under the cut (`walls::Cut::keeps`); all is in the whole world.
    #[func]
    fn cut_keeps(&self, y: f32) -> bool {
        self.shown().is_none_or(|cut| cut.keeps(y))
    }

    /// `drawn_height` undone.
    #[func]
    fn real_height(&self, y: f32) -> f32 {
        self.shown().map_or(y, |cut| cut.real(y))
    }

    /// Whether `block`, cut, shows the turf of a hill's top, not the mass (`mesher::is_turf`), for the
    /// shots.
    #[func]
    fn is_turf(&self, block: Vector3i) -> bool {
        let p = to_pos(block);
        self.shown().is_some_and(|cut| cut.level == p.y) && self.hills.top(p.x, p.z)
    }

    /// Height of the cut in level mode as it is drawn, in world units; the world's height otherwise.
    #[func]
    fn cut_height(&self) -> f32 {
        match self.shown() {
            Some(cut) => cut.top(),
            None => self.sim.bind().sim().world().size().y as f32,
        }
    }

    /// How the level cut draws a tree standing on `base`, `height` levels tall
    /// (`mesher::tree_clip`): -INF when it is hidden, INF when it is whole, else the height
    /// above which it is greyed (the cut's).
    #[func]
    fn tree_clip(&self, base: Vector3i, height: i32) -> f32 {
        let level = self.level_mode.then(|| self.sim.bind().view_level());
        match mesher::tree_clip(base.y, height, level) {
            TreeClip::Hidden => f32::NEG_INFINITY,
            TreeClip::Whole => f32::INFINITY,
            TreeClip::GreyedAbove(y) => y,
        }
    }

    /// The ghost terrain (main.gd `_update_ghost`): `material` drawn over the chunks as a second
    /// pass in level mode (the cut material's next pass), or none.
    #[func]
    fn set_ghost(&mut self, material: Option<Gd<Material>>) {
        self.cut_material.ground.set_next_pass(material.as_ref());
        self.cut_material.wild.set_next_pass(material.as_ref());
        self.ghost = material.is_some();
        self.show_chunks();
    }

    /// The wedge main.gd lays over the ramp on `block` rising towards `rise` (a unit horizontal
    /// Vector3i), or over the ramp an order there carves: `mesher::ramp_wedge`, every face moved
    /// out by `margin`, in `material`. In level mode it follows the ramps' cut rule: a ramp of
    /// the shown level is whole (it leads up out of the level), one above it is cut `cut_margin`
    /// over the level cut (its slope below the cut, flat at the cut above it; empty when the cut
    /// is under the block). An empty mesh for another `rise`.
    #[func]
    fn ramp_wedge(
        &self,
        block: Vector3i,
        rise: Vector3i,
        margin: f32,
        cut_margin: f32,
        material: Gd<Material>,
    ) -> Gd<ArrayMesh> {
        let mut mesh = ArrayMesh::new_gd();
        let Some(d) = flat_dir(rise) else {
            return mesh;
        };
        let mut top = block.y as f32 + 1.0 + margin;
        let cut = self.shown();
        if let Some(cut) = cut.filter(|cut| block.y != cut.level) {
            top = top.min(cut.top() + cut_margin);
        }
        let p = to_pos(block);
        let (mut positions, normals) = mesher::ramp_wedge(p, d, margin, top);
        if let Some(cut) = cut.filter(|cut| block.y == cut.level) {
            for p in &mut positions {
                p[1] = cut.drawn(p[1]);
            }
        }
        if positions.is_empty() {
            return mesh;
        }
        let v3 = |v: Vec<[f32; 3]>| {
            PackedVector3Array::from(
                v.into_iter()
                    .map(|p| Vector3::new(p[0], p[1], p[2]))
                    .collect::<Vec<_>>(),
            )
        };
        let mut arrays = VarArray::new();
        arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
        arrays.set(
            ArrayType::VERTEX.ord() as usize,
            &v3(positions).to_variant(),
        );
        arrays.set(ArrayType::NORMAL.ord() as usize, &v3(normals).to_variant());
        mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
        mesh.surface_set_material(0, &material);
        mesh
    }

    /// A queued ladder order's ghost (main.gd `_refresh_markers`): the ladder it carves in `block`
    /// against `wall` (a unit vector), its level's rails and rungs as they will stand once dug
    /// (`mesher::ladder_level`), in `material` (the ramp orders' wedge material: seen through the
    /// block it is carved in, not through the terrain in front). Empty in level mode when the block
    /// is above the shown level (cut away), or for another `wall`.
    #[func]
    fn ladder_ghost(
        &self,
        block: Vector3i,
        wall: Vector3i,
        material: Gd<Material>,
    ) -> Gd<ArrayMesh> {
        let wall = flat_dir(wall);
        let above = self.level_mode && block.y > self.sim.bind().view_level();
        match wall.filter(|_| !above) {
            Some(d) => {
                let data = mesher::ladder_level(to_pos(block), d);
                to_array_mesh(&data, &material).unwrap_or_else(ArrayMesh::new_gd)
            }
            None => ArrayMesh::new_gd(),
        }
    }

    /// A spiral staircase of these `blocks` from the lowest, each left towards its one of `ways` (unit vectors), the first the upper half of its level
    /// if `high`, as it will stand (`mesher::spiral`), in `material`: with its post's end when `whole`, for the room tool's preview; an
    /// order's ghost otherwise, empty in level mode over the shown level.
    #[func]
    fn spiral_ghost(
        &self,
        blocks: Array<Vector3i>,
        ways: Array<Vector3i>,
        high: bool,
        whole: bool,
        material: Gd<Material>,
    ) -> Gd<ArrayMesh> {
        let level = self.sim.bind().view_level();
        let shown = |y: i32| whole || !self.level_mode || y <= level;
        let treads = (blocks.iter_shared().zip(ways.iter_shared()).enumerate())
            .filter_map(|(i, (b, way))| {
                let way = flat_dir(way)?;
                let high = high != (i % 2 == 1);
                Some((to_pos(b), Wind { way, high }))
            })
            .filter(|(p, _)| shown(p.y));
        to_array_mesh(&mesher::spiral(treads, whole), &material).unwrap_or_else(ArrayMesh::new_gd)
    }

    /// First block under a ray (in level mode, the first one not cut away), with what the current
    /// tool would do there: `{hit, block: Vector3i, normal: Vector3i, kind, ramp, order_rise,
    /// dig_error, waits}`. `ramp`: the direction the block rises towards if it is a ramp, as a
    /// unit Vector3i, zero for a cube. `order_rise`: for the ramp tools, the direction the ramp the
    /// order carves would rise towards (proposed by `TerrierSim::tool_order`, turned by R), zero
    /// otherwise. `dig_error`: empty if the order can be given (also when no dwarf can reach it
    /// yet: it waits). `waits`: the order would wait for a way in (no dwarf can reach it yet), or one given there
    /// does (`TerrierSim::order_waits`).
    /// Cheap enough to call every frame:
    /// the checks are cached until the world, the orders or a dwarf's cell change. Picks the
    /// world as it is, not the preview.
    #[func]
    fn pick(&mut self, origin: Vector3, direction: Vector3) -> VarDictionary {
        let dir = direction.normalized();
        let cut = self.shown();
        let mut bridge = self.sim.bind_mut();
        let (o, d) = (origin.to_array(), dir.to_array());
        let world = bridge.sim().world();
        let hit = match cut {
            Some(cut) => cut.raycast(world, o, d),
            None => world.raycast_below(o, d, 1000.0, world.size().y as f32),
        };
        let Some(hit) = hit else {
            return dict(&[("hit", false.to_variant())]);
        };
        pick_dict(
            &mut bridge,
            hit.block,
            &[("normal", to_v3i(hit.normal).to_variant())],
        )
    }

    /// In level mode, what the current tool points at along a ray, as `TerrierSlice.pick` gives it
    /// for the cell of the map: the shown level's cell `slice::pointed_column` finds, or, felling,
    /// the one of the tree the ray meets (`slice::pointed_tree`). `{hit: false}` outside level mode.
    #[func]
    fn pick_level(&mut self, origin: Vector3, direction: Vector3) -> VarDictionary {
        let cut = self.shown();
        let tall = std::mem::take(&mut self.tall);
        if let Some(wall) = self.picked_wall(&tall, origin, direction) {
            self.tall = tall;
            return wall;
        }
        let picked = self.pick_column(origin, direction, |bridge, o, d| {
            let (cut, world) = (cut?, bridge.sim().world());
            // The smooth tool works the wall whose side it points at, not the floor at its foot.
            if bridge.smooths() {
                let side = || {
                    let hit = cut.raycast(world, o, d)?;
                    let wall =
                        hit.normal.y == 0 && hit.block.y == cut.level && world.is_full(hit.block);
                    wall.then_some((hit.block.x, hit.block.z))
                };
                let wall = (tall.pointed_wall(world, cut, o, d))
                    .filter(|p| p.y >= cut.level)
                    .filter(|p| world.is_full(Pos { y: cut.level, ..*p }))
                    .map(|p| (p.x, p.z));
                if let Some(wall) = wall.or_else(side) {
                    return Some(wall);
                }
            }
            let tree = (bridge.fells())
                .then(|| slice::pointed_tree(world, cut, o, d))
                .flatten();
            match tree {
                Some(base) => Some((base.x, base.z)),
                None => (bridge.fills())
                    .then(|| slice::pointed_hole(world, cut, o, d))
                    .flatten()
                    // What rises over the level hides what is behind: not that, but the wall, or the floor at its foot.
                    .or_else(|| {
                        let wall =
                            (tall.pointed_wall(world, cut, o, d)).filter(|p| p.y > cut.level)?;
                        let (_, (dx, dz)) =
                            tall.wall_height(world, cut.level, (wall.x, wall.z), d.map(|way| -way));
                        Some(if bridge.goes_in_walls() {
                            (wall.x, wall.z)
                        } else {
                            (wall.x + dx, wall.z + dz)
                        })
                    })
                    .or_else(|| slice::pointed_column(world, bridge.sim().known(), cut, o, d)),
            }
        });
        self.tall = tall;
        picked
    }

    /// Whether `block` stands on rock down to the shown level: a wall's block does, one left at a room's ceiling hangs over it.
    #[func]
    fn rests(&self, block: Vector3i) -> bool {
        let bridge = self.sim.bind();
        (bridge.view_level()..=block.y)
            .all(|y| (bridge.sim().world()).is_full(Pos::new(block.x, y, block.z)))
    }

    /// Level mode: `(dx, levels, dz)` for the wall `block`, on any level of the room before it, how many levels of that wall show and the way to the
    /// tall room before it (`tall::Tall`), in the direction `toward` the camera; `levels` 0 when it is cut as any.
    #[func]
    fn wall_shown(&self, block: Vector3i, toward: Vector3) -> Vector3i {
        let bridge = self.sim.bind();
        let (world, level) = (bridge.sim().world(), bridge.view_level());
        let p = to_pos(block);
        if !self.level_mode || !world.is_full(p) {
            return Vector3i::ZERO;
        }
        let (high, (dx, dz)) = self
            .tall
            .wall_height(world, level, (p.x, p.z), toward.to_array());
        let under = self.tall.sunk_at(world.size(), p.offset(dx, 0, dz));
        let shows = p.y >= level - under && p.y < level + high;
        Vector3i::new(dx, if shows { high } else { 0 }, dz)
    }

    /// `pick_level` for a drag under way: the cell where the ray crosses `height`, the one its
    /// rectangle is drawn at, so the rectangle's corner stays under the pointer over walls and
    /// lower ground. Begun on the wall of a tall room, at `from`: the block pointed at while it is of that same wall.
    #[func]
    fn pick_level_at(
        &mut self,
        origin: Vector3,
        direction: Vector3,
        height: f32,
        from: Vector3i,
        on_wall: bool,
    ) -> VarDictionary {
        if on_wall {
            let tall = std::mem::take(&mut self.tall);
            let wall = self.picked_wall(&tall, origin, direction);
            self.tall = tall;
            let same = |d: &VarDictionary| {
                let at: Vector3i = d.at("block").to();
                at.x == from.x || at.z == from.z
            };
            if let Some(wall) = wall.filter(same) {
                return wall;
            }
        }
        self.pick_column(origin, direction, |bridge, o, d| {
            slice::column_at_height(bridge.sim().world(), height, o, d)
        })
    }
}

impl TerrierView {
    /// Digging or cancelling, the block of a tall room's wall the ray points at, on any of its levels: as `pick_level`, `wall` true.
    fn picked_wall(
        &mut self,
        tall: &tall::Tall,
        origin: Vector3,
        direction: Vector3,
    ) -> Option<VarDictionary> {
        let cut = self.shown()?;
        let mut bridge = self.sim.bind_mut();
        if !bridge.takes_walls() {
            return None;
        }
        let (o, d) = (origin.to_array(), direction.normalized().to_array());
        let block = tall.pointed_wall(bridge.sim().world(), cut, o, d)?;
        let cell = Vector2i::new(block.x, block.z);
        // Under the shown level it is a wall still, not a floor: told as from its own level.
        let shown = bridge.view_level();
        bridge.set_view_level(shown.min(block.y));
        let picked = pick_dict(
            &mut bridge,
            block,
            &[
                ("cell", cell.to_variant()),
                ("depth", 0.to_variant()),
                ("wall", true.to_variant()),
            ],
        );
        bridge.set_view_level(shown);
        Some(picked)
    }

    /// Brings `roofs` up to date over the columns of `chunks`, changed since the last call (all of
    /// them for a world of another size).
    fn update_roofs(&mut self, world: &World, grounds: &[i32], chunks: &BTreeSet<ChunkPos>) {
        let size = world.size();
        let columns = (size.x * size.z) as usize;
        let mut stale: BTreeSet<(i32, i32)> = chunks.iter().map(|c| (c.x, c.z)).collect();
        let same_size = (self.roof_map.as_ref())
            .is_some_and(|map| (map.get_width(), map.get_height()) == (size.x, size.z));
        if !same_size {
            self.roofs = vec![0; 2 * columns];
            let n = |v: i32| (v + CHUNK_SIZE - 1) / CHUNK_SIZE;
            stale = (0..n(size.z))
                .flat_map(|z| (0..n(size.x)).map(move |x| (x, z)))
                .collect();
        }
        let mut changed = !same_size;
        for (cx, cz) in stale {
            for z in cz * CHUNK_SIZE..((cz + 1) * CHUNK_SIZE).min(size.z) {
                for x in cx * CHUNK_SIZE..((cx + 1) * CHUNK_SIZE).min(size.x) {
                    let (i, top) = (
                        (z * size.x + x) as usize,
                        slice::roof(world, x, z).unwrap_or(0),
                    );
                    let column = [top.clamp(0, 255) as u8, u8::from(top >= grounds[i])];
                    let kept = &mut self.roofs[2 * i..2 * i + 2];
                    changed |= *kept != column;
                    kept.copy_from_slice(&column);
                }
            }
        }
        if !changed {
            return;
        }
        // The median: a plateau on one side of the map does not darken the plain.
        let mut heights: Vec<u8> = self.roofs.iter().step_by(2).copied().collect();
        let half = heights.len() / 2;
        let middle = f32::from(*heights.select_nth_unstable(half).1);
        self.whole_material
            .set_shader_parameter("middle", &middle.to_variant());
        self.cap_material
            .set_shader_parameter("middle", &middle.to_variant());
        let bytes = PackedByteArray::from(self.roofs.as_slice());
        if !put_map(&mut self.roof_map, size, Format::RG8, &bytes) {
            return;
        }
        self.cut_material
            .set_shader_parameter("roofs", &self.roof_map.to_variant());
        (self.glass_material).set_shader_parameter("roofs", &self.roof_map.to_variant());
        if let Some(eye) = &mut self.whole_material.eye {
            eye.set_shader_parameter("roofs", &self.roof_map.to_variant());
        }
        (self.model_material).set_shader_parameter("roofs", &self.roof_map.to_variant());
    }

    /// Tells the model's shader its cells: open, known, and under a roof or lower than the ground nobody dug. Only the tiles where something changed
    /// are looked through (`ModelCells`).
    fn update_model(&mut self, sim: &Sim, grounds: &[i32], stamps: &TileStamps, version: u64) {
        let size = sim.world().size();
        let layer = |cells: &ModelCells, z: i32| {
            let bytes = PackedByteArray::from(cells.layer(z));
            Image::create_from_data(size.x, size.y, false, Format::R8, &bytes)
        };
        let forgotten = self.model_of.is_none();
        self.model_of = Some(version);
        let rows = (self.model_cells).sync(sim.world(), sim.known(), grounds, stamps, forgotten);
        if rows.is_empty() {
            return;
        }
        if self.model_layers.len() != size.z as usize {
            self.model_layers = (0..size.z)
                .filter_map(|z| layer(&self.model_cells, z))
                .collect();
        } else {
            for z in rows {
                if let Some(image) = layer(&self.model_cells, z) {
                    self.model_layers.set(z as usize, &image);
                }
            }
        }
        let fits = |map: &Gd<ImageTexture3D>| {
            (map.get_width(), map.get_height(), map.get_depth()) == (size.x, size.y, size.z)
        };
        match &mut self.model_map {
            Some(map) if fits(map) => map.update(&self.model_layers),
            map => {
                let mut new = ImageTexture3D::new_gd();
                new.create(
                    Format::R8,
                    size.x,
                    size.y,
                    size.z,
                    false,
                    &self.model_layers,
                );
                self.model_material
                    .set_shader_parameter("inside", &new.to_variant());
                *map = Some(new);
            }
        }
        let top = self.model_cells.top();
        self.model_material
            .set_shader_parameter("top_cell", &(top as f32).to_variant());
        self.model_box = self
            .model_cells
            .dug()
            .map_or(Aabb::default(), |(low, high)| {
                let of = |p: Pos| Vector3::new(p.x as f32, p.y as f32, p.z as f32);
                Aabb::new(of(low), of(high) - of(low) + Vector3::ONE)
            });
    }

    /// Shows `growth` in `chunk`, its node made with the first ones. Nothing is meshed when it is what
    /// already grows there: most digs touch no grass, and its mesh costs more than the ground's.
    fn show_tufts(&mut self, chunk: ChunkPos, growth: Vec<(Pos, Option<Wild>)>) {
        if self.growth.get(&chunk) == Some(&growth) {
            return;
        }
        let tufts = grass::build_tufts(&growth);
        self.growth.insert(chunk, growth);
        let mesh = to_array_mesh(&tufts, &self.whole_material.wild.clone().upcast());
        if let Some(node) = self.tuft_nodes.get_mut(&chunk) {
            node.set_mesh(mesh.as_ref());
        } else if mesh.is_some() {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name(&format!("tufts_{}_{}_{}", chunk.x, chunk.y, chunk.z));
            node.set_mesh(mesh.as_ref());
            node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
            node.set_material_override(self.wild_override().as_ref());
            node.set_visible(!self.model);
            self.base_mut().add_child(&node);
            self.tuft_nodes.insert(chunk, node);
        }
    }

    /// The highest level the cut draws anything of (`CUT_SHADER`'s `level` and `tallest`); none when all may be drawn: in the
    /// whole world, and with the ghost terrain, which is what is over the cut.
    fn highest_drawn(&self) -> Option<i32> {
        let (level, _) = self.shown_cut.as_ref()?;
        (self.level_mode && !self.ghost).then(|| mesher::highest_drawn(*level, self.highest))
    }

    /// Hides the chunks, and their tufts, that are wholly over the cut: their vertices went through two passes to draw nothing.
    fn show_chunks(&mut self) {
        let highest = self.highest_drawn();
        self.chunks_to = highest;
        let over = |chunk: &ChunkPos| highest.is_some_and(|top| mesher::is_over_cut(*chunk, top));
        for (chunk, node) in &mut self.chunk_nodes {
            node.set_visible(!over(chunk));
        }
        for (chunk, node) in &mut self.tuft_nodes {
            let small = self.bare.contains(chunk) && !self.ghost; // the ghost shows them from any distance
            node.set_visible(!over(chunk) && !self.model && !small);
        }
    }

    /// Gives the eye the ground and the tufts `chunk` has now (`set_eye`).
    fn show_to_eye(&mut self, chunk: ChunkPos) {
        let Some(mut nodes) = self.eye_nodes.take() else {
            return;
        };
        for tufts in [false, true] {
            let shown = if tufts {
                &self.tuft_nodes
            } else {
                &self.chunk_nodes
            };
            let mesh = shown.get(&chunk).and_then(|node| node.get_mesh());
            if let Some(node) = nodes.get_mut(&(chunk, tufts)) {
                node.set_mesh(mesh.as_ref());
            } else if mesh.is_some() {
                let mut node = MeshInstance3D::new_alloc();
                node.set_mesh(mesh.as_ref());
                node.set_layer_mask(EYE_LAYER);
                node.set_cast_shadows_setting(ShadowCastingSetting::OFF);
                node.set_material_override(self.whole_material.eye.as_ref());
                self.base_mut().add_child(&node);
                nodes.insert((chunk, tufts), node);
            }
        }
        self.eye_nodes = Some(nodes);
    }

    /// Brings `mown` up to date: the columns with something ordered, stored or lying on the ground's
    /// top. Its cells must read plainly, without blades through them.
    fn update_mown(&mut self, sim: &Sim, version: u64) {
        let world = sim.world();
        let cells = || {
            (sim.designated_blocks().map(Pos::up))
                .chain(sim.stockpile().map(|(cell, _)| cell))
                .chain(sim.items_on_ground().map(|(cell, _, _)| cell))
        };
        let size = world.size();
        let same_size = (self.mown_map.as_ref())
            .is_some_and(|map| (map.get_width(), map.get_height()) == (size.x, size.z));
        let (of, from) = &self.mown_of;
        if same_size && *of == version && cells().eq(from.iter().copied()) {
            return;
        }
        self.mown_of = (version, cells().collect());
        let on_top = |x: i32, z: i32, y: i32| slice::roof(world, x, z).is_some_and(|top| y >= top);
        let mown: BTreeSet<(i32, i32)> = (self.mown_of.1.iter())
            .filter(|p| on_top(p.x, p.z, p.y))
            .map(|p| (p.x, p.z))
            .collect();
        if same_size && mown == self.mown {
            return;
        }
        let mut bytes = vec![0; (size.x * size.z) as usize];
        for &(x, z) in &mown {
            bytes[(z * size.x + x) as usize] = 255;
        }
        self.mown = mown;
        let bytes = PackedByteArray::from(bytes);
        if !put_map(&mut self.mown_map, size, Format::R8, &bytes) {
            return;
        }
        for material in [&mut self.whole_material, &mut self.cut_material] {
            material.set_shader_parameter("mown", &self.mown_map.to_variant());
        }
        (self.model_material).set_shader_parameter("mown", &self.mown_map.to_variant());
    }

    /// Brings `daylight` up to date, and what the shader is shown of it: `level`'s.
    fn update_daylight(
        &mut self,
        world: &World,
        grounds: &[i32],
        stamps: &TileStamps,
        version: u64,
        level: i32,
    ) {
        if self.day_of == Some((version, level)) {
            return;
        }
        let shown = self.day_of.is_some_and(|(_, of)| of == level);
        let changed = self.daylight.sync(world, grounds, stamps);
        self.day_of = Some((version, level));
        if shown && !changed {
            return;
        }
        let size = world.size();
        let bytes = PackedByteArray::from(self.daylight.level(level));
        if !put_map(&mut self.day_map, size, Format::R8, &bytes) {
            return;
        }
        self.cut_material
            .set_shader_parameter("day", &self.day_map.to_variant());
    }

    /// Brings `tall` up to date, and what the shaders are shown of it: before `update_solid`, whose
    /// `solid_of` tells for what both were last made.
    fn update_tall(&mut self, sim: &Sim, stamps: &TileStamps, version: u64, level: i32) {
        let works = sim.rooms_at_work();
        if self.works != works {
            self.works = works;
            self.solid_of = None;
        }
        if self.solid_of == Some((version, level)) {
            return;
        }
        let (world, known) = (sim.world(), sim.known());
        self.tall = (self.columns).heights(world, known, level, &self.works, stamps);
        let has_stairs = self.tall.has_stairs().to_variant();
        (self.cut_material).set_shader_parameter("has_stairs", &has_stairs);
        (self.cap_material).set_shader_parameter("has_stairs", &has_stairs);
        let size = world.size();
        let bytes: Vec<u8> = (self.tall.heights.iter().enumerate())
            .flat_map(|(i, &high)| {
                let p = Pos::new(i as i32 % size.x, level, i as i32 / size.x);
                // Its own stairs are seen through their door: the wall beside them opened on them, notched, its foot's contour bare.
                let open = world.in_bounds(p)
                    && known.contains(p)
                    && !world.is_full(p)
                    && !(world.is_step(p) && self.tall.stairs[i] == tall::STAIRS);
                let on = |yes: bool| 255 * u8::from(yes);
                [high, on(world.is_ladder(p)), on(open), self.tall.stairs[i]]
            })
            .collect();
        let bytes = PackedByteArray::from(bytes);
        if !put_map(&mut self.tall_map, size, Format::RGBA8, &bytes) {
            return;
        }
        let sunk = PackedByteArray::from(self.tall.sunk.as_slice());
        put_map(&mut self.sunk_map, size, Format::R8, &sunk);
        self.cut_material
            .set_shader_parameter("sunk", &self.sunk_map.to_variant());
        let highest = self.tall.heights.iter().copied().max().unwrap_or(0).max(1);
        self.highest = i32::from(highest);
        let tallest = (level as f32 + f32::from(highest)).to_variant();
        self.cut_material
            .set_shader_parameter("rooms", &self.tall_map.to_variant());
        self.cut_material.set_shader_parameter("tallest", &tallest);
        self.cap_material
            .set_shader_parameter("rooms", &self.tall_map.to_variant());
        let lids = mesher::build_lids(world, level, &self.tall);
        let material: Gd<Material> = self.cap_material.clone().upcast();
        let mesh = to_array_mesh(&lids, &material);
        if mesh.is_some() && self.lids.is_none() {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name("spiral_lids");
            self.base_mut().add_child(&node);
            self.lids = Some(node);
        }
        if let Some(node) = &mut self.lids {
            node.set_mesh(mesh.as_ref());
        }
    }

    /// Brings `solid` up to date: the full blocks of `level` (a ramp or a ladder lets light by), and
    /// `torches`.
    fn update_solid(&mut self, world: &World, version: u64, level: i32) {
        let size = world.size();
        let same_size = (self.solid_map.as_ref())
            .is_some_and(|map| (map.get_width(), map.get_height()) == (size.x, size.z));
        if same_size && self.solid_of == Some((version, level)) {
            return;
        }
        self.solid_of = Some((version, level));
        // Those of the level, and of the rooms whose floor is lower, down to it (`tall::sunk`).
        let down = i32::from(self.tall.sunk.iter().copied().max().unwrap_or(0));
        self.hung = (level - down..=level)
            .flat_map(|y| (0..size.z).map(move |z| (y, z)))
            .flat_map(|(y, z)| (0..size.x).map(move |x| Pos::new(x, y, z)))
            .filter_map(|p| Some((p, world.block(p).torch()?)))
            .filter(|&(p, side)| {
                p.y == level || level - p.y <= self.tall.sunk_at(size, side.step(p, 0))
            })
            .collect();
        self.torches = (self.hung.iter().copied())
            .filter(|&(p, _)| world.block(p).hung_torch().is_some_and(|t| t.lit))
            .collect();
        let bytes: Vec<u8> = (0..size.z)
            .flat_map(|z| (0..size.x).map(move |x| Pos::new(x, level, z)))
            .map(|p| {
                // The stairs of a tall room stand in its light, and so does their door (`update_tall`).
                let stairs = self.tall.stairs.get((p.z * size.x + p.x) as usize);
                let stands = stairs.is_none_or(|&s| s == 0);
                255 * u8::from(stands && world.in_bounds(p) && world.is_full(p))
            })
            .collect();
        let fronts: Vec<(i32, i32)> = (self.torches.iter())
            .map(|&(p, side)| side.step(p, 0))
            .map(|front| (front.x, front.z))
            .collect();
        let full = |x: i32, z: i32| bytes[(z * size.x + x) as usize] > 0;
        self.from_torch = torch_room::steps(size.x, size.z, full, &fronts);
        let bytes = PackedByteArray::from(bytes);
        if !put_map(&mut self.solid_map, size, Format::R8, &bytes) {
            return;
        }
        self.cut_material
            .set_shader_parameter("solid", &self.solid_map.to_variant());
    }

    /// Where the flames of the shown level's torches are drawn, in level mode.
    fn torch_flames(&self) -> Vec<Vector3> {
        self.flames_of(&self.torches)
    }

    /// The same of the torches `of`, burning or not.
    fn flames_of(&self, of: &[(Pos, Dir)]) -> Vec<Vector3> {
        let Some(cut) = self.shown() else {
            return Vec::new();
        };
        let [out, up] = mesher::FLAME_AT;
        (of.iter())
            .map(|&(p, side)| {
                let (dx, dz) = side.delta();
                let from = |c: i32, d: i32| c as f32 + 0.5 + d as f32 * (0.5 + out);
                let y = cut.drawn(p.y as f32 + up);
                Vector3::new(from(p.x, dx), y, from(p.z, dz))
            })
            .collect()
    }

    /// How `level` is drawn in level mode.
    fn cut(&self, level: i32) -> Cut {
        Cut {
            level,
            low: self.low_walls,
        }
    }

    /// How the shown level is drawn, in level mode.
    fn shown(&self) -> Option<Cut> {
        (self.level_mode).then(|| self.cut(self.sim.bind().view_level()))
    }

    /// Puts the badges just over the cut at `level`, as it is drawn.
    fn lift_badges(&mut self, level: i32) {
        let y = self.cut(level).top() + 0.05;
        for badge in self.depth_marks.iter_mut().chain(&mut self.ladder_badges) {
            let mut at = badge.node.get_position();
            at.y = y;
            badge.node.set_position(at);
        }
    }

    fn pick_column(
        &mut self,
        origin: Vector3,
        direction: Vector3,
        column: impl Fn(&TerrierSim, [f32; 3], [f32; 3]) -> Option<(i32, i32)>,
    ) -> VarDictionary {
        let dir = direction.normalized();
        let mut bridge = self.sim.bind_mut();
        let (o, d) = (origin.to_array(), dir.to_array());
        match column(&bridge, o, d) {
            Some((x, z)) => pick_cell(&mut bridge, Vector2i::new(x, z)),
            None => dict(&[("hit", false.to_variant())]),
        }
    }

    fn override_material(&self) -> Option<Gd<ShaderMaterial>> {
        let model = self.model.then(|| self.model_material.clone());
        (self.level_mode.then(|| self.cut_material.ground.clone())).or(model)
    }

    /// The same for the tufts and what else is wild.
    fn wild_override(&self) -> Option<Gd<ShaderMaterial>> {
        self.level_mode.then(|| self.cut_material.wild.clone())
    }

    /// Before `wanted` shows another level, or none: keeps the caps of the level left, and puts back
    /// those kept of the one to show. True when there were some: their tiles where something changed
    /// since are told by their stamps, as those of a level that stays.
    fn turn_cut(&mut self, stamps: &TileStamps, wanted: &Option<ShownCut>) -> bool {
        if self.cap_tiles.len() != stamps.stamps().len() {
            self.kept_cuts.clear(); // another world, or no cut yet
            return false;
        }
        let wanted = wanted.as_ref().map(|(level, _)| *level);
        if self.shown_cut.as_ref().map(|(level, _)| *level) == wanted {
            return false;
        }
        let kept = (self.kept_cuts.iter())
            .position(|kept| Some(kept.level) == wanted)
            .map(|i| self.kept_cuts.remove(i));
        if let Some((level, carves)) = &self.shown_cut {
            let mut tiles: Vec<_> = (self.cap_tiles.iter())
                .map(|(node, caps, stamp)| (node.get_mesh(), *caps, *stamp))
                .collect();
            for i in (carves.iter()).flat_map(|(p, _)| stamps.near(p.x, p.z)) {
                tiles[i].2 = NEVER; // they show the ramp previewed
            }
            if self.kept_cuts.len() == KEPT_CUTS {
                self.kept_cuts.remove(0);
            }
            self.kept_cuts.push(KeptCut {
                level: *level,
                hills: self.hills.clone(),
                tiles,
            });
        }
        let Some(kept) = kept else {
            return false;
        };
        self.hills = kept.hills;
        for (tile, (mesh, caps, stamp)) in self.cap_tiles.iter_mut().zip(kept.tiles) {
            tile.0.set_mesh(mesh.as_ref());
            tile.0.set_visible(true);
            (tile.1, tile.2) = (caps, stamp);
        }
        true
    }

    /// The tiles of the cut to build again for `wanted` (see `shown_cut`): those whose stamp moved
    /// since they were built and those around the carves shown or to show, or all of them for
    /// another level or world, but one whose caps were put back (`turned`, `turn_cut`); any, to hide
    /// them, when the cut goes. None when the cut shown is up to date.
    fn stale_cut_tiles(
        &self,
        stamps: &TileStamps,
        wanted: &Option<ShownCut>,
        turned: bool,
    ) -> Vec<usize> {
        let all = || (0..stamps.stamps().len()).collect();
        let shown = match (wanted, &self.shown_cut) {
            (Some((level, _)), _) if turned => &(*level, Vec::new()),
            (Some(_), Some(shown)) => shown,
            (None, None) => return Vec::new(),
            _ => return all(),
        };
        let Some(w) = wanted else { return all() };
        if w.0 != shown.0 || self.cap_tiles.len() != stamps.stamps().len() {
            return all();
        }
        let mut stale: BTreeSet<usize> = (self.cap_tiles.iter().zip(stamps.stamps()))
            .enumerate()
            .filter(|(_, ((_, _, built), stamp))| built != *stamp)
            .map(|(i, _)| i)
            .collect();
        if w.1 != shown.1 {
            for &(p, _) in w.1.iter().chain(&shown.1) {
                stale.extend(stamps.near(p.x, p.z));
            }
        }
        stale.into_iter().collect()
    }

    /// Shows `cut` (see `shown_cut`) of `world`, building the caps of its `tiles` again (all of
    /// them when it changes level); returns the number of caps.
    fn show_cut(
        &mut self,
        world: &World,
        known: &Known,
        stamps: &TileStamps,
        cut: Option<ShownCut>,
        tiles: &[usize],
    ) -> i64 {
        if cut.is_some() != self.shown_cut.is_some() {
            let (ground, wild) = (self.override_material(), self.wild_override());
            for node in self.chunk_nodes.values_mut() {
                node.set_material_override(ground.as_ref());
            }
            for node in self.tuft_nodes.values_mut() {
                node.set_material_override(wild.as_ref());
            }
        }
        self.shown_cut = cut.clone();
        if let Some(lids) = &mut self.lids {
            lids.set_visible(cut.is_some());
        }
        let Some((level, _)) = cut else {
            for (node, _, _) in &mut self.cap_tiles {
                node.set_visible(false);
            }
            self.show_depth_marks(&[]);
            self.show_ladder_marks(Vec::new());
            return 0;
        };
        let at = (level as f32).to_variant();
        self.cut_material.set_shader_parameter("level", &at);
        self.cap_material.set_shader_parameter("level", &at);
        let cut_y = level as f32 + CUT_HEIGHT;
        self.cut_material
            .set_shader_parameter("cut_y", &cut_y.to_variant());
        let count = stamps.stamps().len();
        while self.cap_tiles.len() < count {
            let mut node = MeshInstance3D::new_alloc();
            node.set_name(&format!("level_caps_{}", self.cap_tiles.len()));
            self.base_mut().add_child(&node);
            self.cap_tiles.push((node, 0, 0));
        }
        for (mut node, _, _) in self.cap_tiles.drain(count..) {
            node.queue_free();
        }
        let material: Gd<Material> = self.cap_material.clone().upcast();
        let open = |x, z| slice::open_above(world, known, level, x, z);
        for &i in tiles {
            let area = stamps.area(i);
            let mut data = mesher::build_caps(world, level, area, &self.hills);
            // Every item is a quad; caps have alpha 1 or `TURF_ALPHA`, the contour 0.
            let caps = (data.indices.iter().step_by(6))
                .filter(|&&i| data.colors[i as usize][3] > 0.5)
                .count() as i64;
            data.append(mesher::build_fringes(world, level, area, &self.hills));
            data.append(mesher::build_ramp_walls(world, level, area));
            data.append(mesher::build_ladder_exits(world, level, area));
            data.append(mesher::build_open_above(world, level, area, open));
            let (node, built_caps, built) = &mut self.cap_tiles[i];
            node.set_mesh(to_array_mesh(&data, &material).as_ref());
            node.set_visible(true);
            (*built_caps, *built) = (caps, stamps.stamps()[i]);
        }
        self.show_depth_marks(&mesher::deep_openings(world, level));
        self.show_ladder_marks(mesher::ladder_marks(world, level));
        self.lift_badges(level);
        self.cap_tiles.iter().map(|&(_, caps, _)| caps).sum()
    }

    /// Puts a depth badge ("↓3": three levels down) on each hollow, just over the cut at `level`:
    /// white text on a dark backing, drawn over everything; hides the badges left over.
    fn show_depth_marks(&mut self, openings: &[mesher::DeepOpening]) {
        while self.depth_marks.len() < openings.len() {
            let badge = Badge::new(
                &self.badge_shader,
                &format!("depth_badge_{}", self.depth_marks.len()),
                Color::from_rgba(0.08, 0.1, 0.13, 0.88),
                Color::WHITE,
            );
            self.base_mut().add_child(&badge.node);
            self.depth_marks.push(badge);
        }
        for (i, badge) in self.depth_marks.iter_mut().enumerate() {
            let Some(o) = openings.get(i) else {
                badge.node.set_visible(false);
                continue;
            };
            let at = Vector3::new(o.x, 0.0, o.z); // its height: `lift_badges`
            badge.show(at, &format!("\u{2193}{}", o.depth));
        }
    }

    /// Puts its sign beside each ladder the cut at `level` shows, in the map's colours, drawn over
    /// everything (a crown too) as the depth badges are; hides the badges left over.
    fn show_ladder_marks(&mut self, marks: Vec<mesher::LadderMark>) {
        let color = |c: [u8; 3]| Color::from_rgba8(c[0], c[1], c[2], 255);
        while self.ladder_badges.len() < marks.len() {
            let mut badge = Badge::new(
                &self.badge_shader,
                &format!("ladder_badge_{}", self.ladder_badges.len()),
                color(slice::LADDER_BG),
                color(slice::LADDER_FG),
            );
            // The map's font, for the same signs.
            if let Ok(font) = try_load::<Font>("res://fonts/DejaVuSansMono.ttf") {
                badge.label.set_font(&font);
            }
            self.base_mut().add_child(&badge.node);
            self.ladder_badges.push(badge);
        }
        for (i, badge) in self.ladder_badges.iter_mut().enumerate() {
            let Some(m) = marks.get(i) else {
                badge.node.set_visible(false);
                continue;
            };
            let at = Vector3::new(m.x, 0.0, m.z); // its height: `lift_badges`
            badge.show(at, &m.sign.to_string());
        }
        self.ladder_marks = marks;
    }
}

/// A badge's backing: a billboard quad with round corners and a thin edge in the label's colour, at the
/// node's scale.
const BADGE_SHADER: &str = r#"
shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_disabled, shadows_disabled, fog_disabled;
uniform vec4 back : source_color;
uniform vec4 line : source_color;
uniform vec2 size = vec2(1.0);
const float ROUND = 0.13;
const float LINE = 0.035;
varying vec2 at;

void vertex() {
	at = VERTEX.xy;
	float s = length(MODEL_MATRIX[0].xyz);
	MODELVIEW_MATRIX = VIEW_MATRIX * mat4(INV_VIEW_MATRIX[0] * s, INV_VIEW_MATRIX[1] * s,
			INV_VIEW_MATRIX[2] * s, MODEL_MATRIX[3]);
}

void fragment() {
	vec2 q = abs(at) - size / 2.0 + ROUND;
	float out_by = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - ROUND;
	float px = fwidth(at.x);
	ALBEDO = mix(back.rgb, line.rgb, 0.6 * smoothstep(-LINE - px, -LINE, out_by));
	ALPHA = back.a * (1.0 - smoothstep(-px, 0.0, out_by));
}
"#;

/// A badge, a hollow's depth or a ladder's sign: a label over a backing, both billboards drawn over everything
/// (the label after the backing), casting no shadow.
struct Badge {
    node: Gd<Node3D>,
    label: Gd<Label3D>,
    backing: Gd<QuadMesh>,
    material: Gd<ShaderMaterial>,
}

impl Badge {
    /// The view's height (blocks) from which a badge is its full size; nearer, it keeps its size on
    /// screen, down to `LEAST` of it (full size next to a dwarf, it hid him).
    const FULL_FROM: f32 = 22.0;
    const LEAST: f32 = 0.42;

    /// World units per pixel of the label's font; its size in pixels.
    const PIXEL: f32 = 0.01;
    const FONT_SIZE: i32 = 60;

    fn new(shader: &Gd<Shader>, name: &str, back: Color, text: Color) -> Badge {
        let mut node = Node3D::new_alloc();
        node.set_name(name);
        let mut backing_material = ShaderMaterial::new_gd();
        backing_material.set_shader(shader);
        backing_material.set_shader_parameter("back", &back.to_variant());
        backing_material.set_shader_parameter("line", &text.to_variant());
        backing_material.set_render_priority(9);
        let mut backing = QuadMesh::new_gd();
        backing.set_material(&backing_material);
        let mut quad = MeshInstance3D::new_alloc();
        quad.set_mesh(&backing);
        quad.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        node.add_child(&quad);
        let mut label = Label3D::new_alloc();
        label.set_billboard_mode(BillboardMode::ENABLED);
        label.set_draw_flag(DrawFlags::DISABLE_DEPTH_TEST, true);
        label.set_draw_flag(DrawFlags::SHADED, false);
        label.set_cast_shadows_setting(ShadowCastingSetting::OFF);
        label.set_render_priority(11);
        label.set_outline_render_priority(10);
        label.set_font_size(Self::FONT_SIZE);
        label.set_outline_size(0);
        label.set_pixel_size(Self::PIXEL);
        label.set_modulate(text);
        node.add_child(&label);
        Badge {
            node,
            label,
            backing,
            material: backing_material,
        }
    }

    fn show(&mut self, at: Vector3, text: &str) {
        self.label.set_text(text);
        // About a digit's width per character, plus a margin.
        let em = Self::FONT_SIZE as f32 * Self::PIXEL;
        let chars = text.chars().count() as f32;
        let size = Vector2::new(em * (0.55 * chars + 0.5), em * 1.15);
        self.backing.set_size(size);
        self.material
            .set_shader_parameter("size", &size.to_variant());
        self.node.set_position(at);
        self.node.set_visible(true);
    }
}

/// The direction `v` points in along the ground, its height aside, when it is a unit vector there.
fn flat_dir(v: Vector3i) -> Option<Dir> {
    Dir::ALL.into_iter().find(|d| d.delta() == (v.x, v.z))
}

/// The chunks whose meshes change when `cells` change: theirs and their neighbours' (faces and
/// ambient occlusion), as the sim reports changed chunks.
fn chunks_around(world: &World, cells: &[Pos]) -> Vec<ChunkPos> {
    let mut chunks = Vec::new();
    for &c in cells {
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let p = c.offset(dx, dy, dz);
                    if world.in_bounds(p) && !chunks.contains(&World::chunk_of(p)) {
                        chunks.push(World::chunk_of(p));
                    }
                }
            }
        }
    }
    chunks
}

/// Shows `bytes`, a texel a column of a world of `size`, in `map`: updated when it has that size, else made again. False,
/// `map` left as it was, when they make no image.
fn put_map(
    map: &mut Option<Gd<ImageTexture>>,
    size: Pos,
    format: Format,
    bytes: &PackedByteArray,
) -> bool {
    let Some(image) = Image::create_from_data(size.x, size.z, false, format, bytes) else {
        return false;
    };
    match map {
        Some(map) if (map.get_width(), map.get_height()) == (size.x, size.z) => map.update(&image),
        map => *map = ImageTexture::create_from_image(&image),
    }
    true
}

fn to_array_mesh(data: &mesher::MeshData, material: &Gd<Material>) -> Option<Gd<ArrayMesh>> {
    if data.indices.is_empty() {
        return None;
    }
    let v3 = |v: &[[f32; 3]]| {
        PackedVector3Array::from(
            v.iter()
                .map(|p| Vector3::new(p[0], p[1], p[2]))
                .collect::<Vec<_>>(),
        )
    };
    let colors = PackedColorArray::from(
        data.colors
            .iter()
            .map(|c| Color::from_rgba(c[0], c[1], c[2], c[3]))
            .collect::<Vec<_>>(),
    );
    let levels = PackedVector2Array::from(
        data.levels
            .iter()
            .zip(&data.ramps)
            .map(|(&l, &r)| Vector2::new(l, r))
            .collect::<Vec<_>>(),
    );
    let mut arrays = VarArray::new();
    arrays.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    arrays.set(
        ArrayType::VERTEX.ord() as usize,
        &v3(&data.positions).to_variant(),
    );
    arrays.set(
        ArrayType::NORMAL.ord() as usize,
        &v3(&data.normals).to_variant(),
    );
    arrays.set(ArrayType::COLOR.ord() as usize, &colors.to_variant());
    arrays.set(ArrayType::TEX_UV.ord() as usize, &levels.to_variant());
    arrays.set(
        ArrayType::INDEX.ord() as usize,
        &PackedInt32Array::from(data.indices.as_slice()).to_variant(),
    );
    let mut mesh = ArrayMesh::new_gd();
    mesh.add_surface_from_arrays(PrimitiveType::TRIANGLES, &arrays);
    mesh.surface_set_material(0, material);
    Some(mesh)
}
