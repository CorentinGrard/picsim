shader_type spatial;
render_mode specular_disabled, fog_disabled;

// Buildings, see houses.rs. Roofs have the colours of the aerial image, and close up the tiles that are too small for it.
// The image doesn't show walls: their windows, doors and shutters are invented.
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

// The roofs of the tile, see paint.rs.
uniform sampler2D roofs : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform sampler2D grain : filter_linear_mipmap, repeat_enable;

// As `Material` in models.rs.
const int TILES = 0;
const int SLATE = 1;
const int SHEET = 2;
const int GRAVEL = 3;
const int RENDER = 4;
const int STONE = 5;
const int BRICK = 6;
const int BOARDS = 7;
const int CONCRETE = 8;
const int CLADDING = 9;
const int GLASS = 10;

// IGN makes its images brighter and paler than what they show. Estimated: old tiles send back a quarter of the light.
const float IMAGE_LIGHT = 0.78;

// Shutters and doors: grey, blue, green, brown, white and dark red.
const vec3 PAINTS[8] = {vec3(0.30, 0.33, 0.33), vec3(0.12, 0.22, 0.32), vec3(0.10, 0.19, 0.12), vec3(0.15, 0.08, 0.045),
		vec3(0.62, 0.61, 0.57), vec3(0.20, 0.05, 0.04), vec3(0.24, 0.32, 0.30), vec3(0.22, 0.13, 0.07)};

varying vec4 column;
varying vec3 left;
varying vec3 added;
// In metres, from the middle of the tile, and which way it faces there.
varying vec3 place;
varying flat vec3 facing;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
	place = VERTEX;
	facing = NORMAL;
}

float dice(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

// 1 between two lengths, with edges as soft as a pixel is large.
float within(float low, float high, float x, float pixel) {
	return clamp((x - low) / pixel + 0.5, 0.0, 1.0) * clamp((high - x) / pixel + 0.5, 0.0, 1.0);
}

float box(vec2 half_size, vec2 p, float pixel) {
	return within(-half_size.x, half_size.x, p.x, pixel) * within(-half_size.y, half_size.y, p.y, pixel);
}

// How much of something of this size shows.
float shows(float size, float pixel) {
	return 1.0 - smoothstep(0.25, 0.7, pixel / size);
}

// What to multiply the colour of a roof with, 1 on average. `m` is in metres along it and up.
float roofing(int what, vec2 m, float pixel) {
	if (what == TILES) {
		// Round tiles in columns, each a little over the one below.
		float col = floor(m.x / 0.21);
		float across = fract(m.x / 0.21);
		float up = m.y / 0.34 + dice(vec2(col, 3.0)) * 0.3;
		float round_top = sin(across * PI);
		float shape = 0.60 + 0.62 * round_top;
		shape *= 1.0 - 0.22 * smoothstep(0.86, 1.0, fract(up));
		float own = 0.83 + 0.36 * dice(vec2(col, floor(up)));
		return mix(1.0, shape * own, shows(0.21, pixel));
	}
	if (what == SLATE) {
		float row = floor(m.y / 0.16);
		float along = m.x / 0.24 + 0.5 * mod(row, 2.0);
		float edge = 1.0 - 0.35 * smoothstep(0.88, 1.0, fract(m.y / 0.16)) - 0.2 * smoothstep(0.93, 1.0, fract(along));
		return mix(1.0, edge * (0.88 + 0.34 * dice(vec2(floor(along), row))), shows(0.16, pixel));
	}
	if (what == SHEET) {
		float rib = fract(m.x / 0.33);
		return mix(1.0, 0.97 + 0.22 * smoothstep(0.0, 0.08, rib) * (1.0 - smoothstep(0.14, 0.22, rib)) - 0.12 * smoothstep(0.22, 0.26, rib) * (1.0 - smoothstep(0.26, 0.4, rib)), shows(0.33, pixel));
	}
	return 0.86 + 0.28 * texture(grain, m / 2.3).r;
}

vec3 surface(int what, vec3 colour, vec2 m, float pixel) {
	// Weather: large stains, and streaks down from the roof.
	float stains = texture(grain, m / 11.0).r - 0.5;
	float streaks = texture(grain, vec2(m.x / 1.7, m.y / 23.0)).r - 0.5;
	colour *= 1.0 + 0.16 * stains + 0.10 * streaks;
	if (what == STONE) {
		// Rough stones in rows that are not quite level.
		m.y += 0.10 * texture(grain, m / 6.0).r;
		float row = floor(m.y / 0.24);
		vec2 stone = vec2(m.x / (0.30 + 0.25 * dice(vec2(row, 7.0))) + dice(vec2(row, 1.0)) * 9.0, m.y / 0.24);
		vec2 at = fract(stone);
		float joint = smoothstep(0.0, 0.10, at.x) * smoothstep(1.0, 0.90, at.x) * smoothstep(0.0, 0.14, at.y) * smoothstep(1.0, 0.86, at.y);
		float own = 0.82 + 0.34 * dice(floor(stone));
		colour *= mix(1.0, mix(1.12, own, joint) * (0.85 + 0.3 * texture(grain, m / 1.3).r), shows(0.3, pixel));
	} else if (what == BRICK) {
		float row = floor(m.y / 0.075);
		vec2 brick = vec2(m.x / 0.23 + 0.5 * mod(row, 2.0), m.y / 0.075);
		vec2 at = fract(brick);
		float joint = smoothstep(0.0, 0.05, at.x) * smoothstep(0.0, 0.14, at.y);
		vec3 close = mix(vec3(0.42, 0.39, 0.35), colour * (0.8 + 0.4 * dice(floor(brick))), joint);
		colour = mix(colour, close, shows(0.075, pixel));
	} else if (what == BOARDS) {
		float board = m.x / 0.17;
		colour *= mix(1.0, (0.8 + 0.4 * dice(vec2(floor(board), 5.0))) * (1.0 - 0.5 * smoothstep(0.92, 1.0, fract(board))), shows(0.17, pixel));
	} else if (what == CLADDING) {
		colour *= mix(1.0, 0.90 + 0.18 * smoothstep(0.3, 0.45, abs(fract(m.x / 0.27) - 0.5)), shows(0.27, pixel));
	} else if (what == RENDER || what == CONCRETE) {
		colour *= mix(1.0, 0.95 + 0.10 * texture(grain, m / 0.7).r, shows(0.1, pixel));
	}
	return colour;
}

vec3 pane(float own, vec2 p, vec2 half_size, float pixel) {
	// Dark rooms, a little of the sky, and curtains in some.
	vec3 glass = mix(vec3(0.02, 0.025, 0.03), vec3(0.11, 0.14, 0.17), 0.25 + 0.5 * own + 0.35 * p.y / half_size.y);
	return mix(glass, vec3(0.42, 0.40, 0.36), 0.7 * step(0.72, own) * within(0.45 * half_size.x, 9.0, abs(p.x), pixel));
}

// A house: a window or a door in the middle of each bay. `p` is in metres from there, and from the floor.
vec3 openings(vec3 colour, vec2 bay, vec2 p, vec2 cell, float house, float pixel) {
	vec4 own = vec4(dice(bay), dice(bay + 17.0), dice(bay + 41.0), dice(bay + 73.0));
	vec3 paint = PAINTS[int(dice(vec2(house, 11.0)) * 7.99)];
	vec3 frame = dice(vec2(house, 23.0)) < 0.65 ? vec3(0.68, 0.67, 0.63) : vec3(0.20, 0.12, 0.07);
	bool ground_floor = bay.y < 0.5;
	if (own.x > 0.86 || cell.x < 1.9) {
		return colour;
	}
	if (ground_floor && own.y < 0.30) {
		// A door, or that of a garage.
		bool wide = own.y > 0.18 && cell.x > 2.9;
		vec2 half_size = vec2(wide ? 1.15 : 0.47, 1.05);
		vec2 q = p - vec2(0.0, half_size.y);
		colour = mix(colour, colour * 1.18, box(half_size + 0.13, q, pixel));
		vec3 leaf = (wide ? mix(paint, vec3(0.55), 0.4) : paint) * (0.82 + 0.18 * step(0.12, fract(wide ? p.y / 0.5 : p.x / 0.31)));
		return mix(colour, leaf, box(half_size, q, pixel));
	}
	float tall = min(cell.y - 1.35, ground_floor ? 1.25 : 1.35);
	vec2 half_size = vec2(0.40 + 0.18 * dice(vec2(house, 31.0)), 0.5 * tall);
	vec2 q = p - vec2(0.0, 0.92 + half_size.y);
	// Around it, and the sill.
	colour = mix(colour, colour * 1.15, box(half_size + 0.12, q, pixel));
	colour = mix(colour, vec3(0.50, 0.48, 0.44), box(vec2(half_size.x + 0.14, 0.05), q + vec2(0.0, half_size.y + 0.05), pixel));
	float slats = mix(1.0, 0.80 + 0.32 * step(0.3, fract(p.y / 0.075)), shows(0.075, pixel));
	bool shutters = dice(vec2(house, 47.0)) < 0.8;
	if (shutters && own.z < 0.22) {
		float gap = 1.0 - 0.6 * within(-0.015, 0.015, q.x, pixel);
		return mix(colour, paint * slats * gap, box(half_size, q, pixel));
	}
	float open = box(half_size, q, pixel);
	vec3 inner = pane(own.w, q, half_size, pixel);
	float bars = max(within(-0.035, 0.035, q.x, pixel), 1.0 - box(half_size - 0.055, q, pixel));
	inner = mix(inner, frame, bars);
	// The wall above keeps the sun off.
	inner *= 1.0 - 0.55 * smoothstep(half_size.y - 0.28, half_size.y, q.y);
	colour = mix(colour, inner, open);
	if (shutters && cell.x > 4.0 * half_size.x + 0.15) {
		float leaf = within(half_size.x + 0.02, 2.0 * half_size.x, abs(q.x), pixel) * within(-half_size.y, half_size.y, q.y, pixel);
		colour = mix(colour, paint * slats, leaf);
	}
	return colour;
}

// Churches have tall windows with round tops, halls a band of windows below the roof and a gate here and there.
vec3 large_openings(int what, vec3 colour, vec2 bay, vec2 p, vec2 cell, float pixel) {
	float own = dice(bay + 5.0);
	if (what == STONE) {
		float half_width = 0.55;
		float top = 0.78 * cell.y;
		float roundness = length(vec2(p.x, max(p.y - top, 0.0)));
		float open = within(-1.0, half_width, roundness, pixel) * within(0.38 * cell.y, 99.0, p.y, pixel);
		float around = within(-1.0, half_width + 0.2, roundness, pixel) * within(0.38 * cell.y - 0.2, 99.0, p.y, pixel);
		colour = mix(colour, colour * 1.2, around);
		return mix(colour, vec3(0.025, 0.028, 0.035), open);
	}
	if (bay.y < 0.5 && own < 0.22) {
		vec2 half_size = vec2(min(1.9, 0.4 * cell.x), min(1.9, 0.42 * cell.y));
		vec3 gate = vec3(0.33, 0.35, 0.36) * (0.85 + 0.2 * step(0.1, fract(p.y / 0.45)));
		return mix(colour, gate, box(half_size, p - vec2(0.0, half_size.y), pixel));
	}
	if (own < 0.7) {
		vec2 half_size = vec2(0.36 * cell.x, 0.45);
		vec2 q = p - vec2(0.0, cell.y - 1.35);
		vec3 inner = mix(vec3(0.05, 0.06, 0.07), vec3(0.45), max(1.0 - box(half_size - 0.05, q, pixel), within(-0.04, 0.04, fract(q.x / 1.1) - 0.5, pixel)));
		return mix(colour, inner, box(half_size, q, pixel));
	}
	return colour;
}

void fragment() {
	int what = int(COLOR.a * 16.0);
	vec3 colour = COLOR.rgb;
	if (what <= GRAVEL) {
		if (UV2.x > 0.0) {
			colour = texture(roofs, UV2).rgb;
			colour = mix(vec3(dot(colour, vec3(0.3, 0.6, 0.1))), colour, 1.15) * IMAGE_LIGHT;
		}
		float pixel = max(length(dFdx(UV)), length(dFdy(UV)));
		colour *= roofing(what, UV, pixel);
	} else if (what < GLASS) {
		vec3 out_of = normalize(facing);
		vec2 m = vec2(dot(place.xz, normalize(vec2(-out_of.z, out_of.x) + vec2(1e-6, 0.0))), place.y);
		float pixel = max(max(length(dFdx(m)), length(dFdy(m))), 1e-4);
		colour = surface(what, colour, m, pixel);
		if (UV2.x > 0.0 && UV.y > 0.0) {
			vec2 bay = floor(UV);
			vec2 p = (fract(UV) - vec2(0.5, 0.0)) * UV2;
			// Rain splashes on the foot of walls.
			colour *= mix(0.80, 1.0, smoothstep(0.0, 0.7, UV.y * UV2.y));
			vec3 open = UV2.y > 4.3 ? large_openings(what, colour, bay, p, UV2, pixel) : openings(colour, bay, p, UV2, floor(UV.x / 32.0), pixel);
			colour = mix(colour * 0.86, open, shows(1.6, pixel));
		}
	} else if (what == GLASS) {
		vec2 m = abs(facing.y) > 0.3 ? place.xz : vec2(place.x + place.z, place.y);
		float pixel = max(max(length(dFdx(m)), length(dFdy(m))), 1e-4);
		float bars = 1.0 - (1.0 - within(-0.03, 0.03, fract(m.x / 0.8) - 0.5, pixel)) * (1.0 - within(-0.02, 0.02, fract(m.y / 1.6) - 0.5, pixel));
		colour = mix(colour * 0.75, vec3(0.72), 0.7 * bars);
	}
	ALBEDO = colour * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
