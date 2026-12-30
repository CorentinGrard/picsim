shader_type canvas_item;
render_mode unshaded, blend_disabled;
// Follows the light through the simulated clouds, for each pixel of a picture smaller than the
// screen. cloud_layer.gdshader then puts the result in the scene.
//
// Written out: light from the sun, light from the sky, nearness × opacity (see cloud_distance.gdshaderinc), light let
// through.

#include "res://cloud_bend.gdshaderinc"
#include "res://cloud_distance.gdshaderinc"

// Red: droplets; green: how much they vary inside a cell; blue: sunlight; alpha: light around.
uniform sampler3D before : filter_linear, repeat_enable;
uniform sampler3D after : filter_linear, repeat_enable;
// Blue: columns to the nearest cloud.
uniform sampler3D billows : filter_linear_mipmap, repeat_enable;

uniform float part;
uniform vec4 moved;
uniform vec4 blocks;
/// How many levels of both textures are in use.
uniform vec2 filled = vec2(1.0);
uniform float cells = 256.0;
uniform float width = 40.0;
uniform vec3 eye;
/// Which of the squares that all show the same clouds the eye is on.
uniform vec2 square;
/// Where the eye is on the map of the country, and the part of that map that a square takes: 0 if there is none. Then how
/// much lower and higher clouds are elsewhere, metres.
uniform vec3 country_eye;
uniform vec2 country_heights;
uniform vec3 eddies;
uniform float eddy_width = 512.0;
uniform vec3 range;
uniform float extinction = 187.5;
uniform float forward = 0.85;

/// How carefully clouds are drawn, see sky_view.gd: places where the light towards the sun is looked at, and
/// length of the steps.
uniform int light_steps = 2;
uniform float stride = 1.0;

// Camera's right, up and back, as east, north and up.
uniform mat3 turn;
// Half the picture's width and height at one metre.
uniform vec2 lens = vec2(1.0);
uniform vec3 sun = vec3(0.0, 0.0, 1.0);

/// Whether there are cumulus, and clouds in the crests of mountain waves.
uniform bool cumulus = true;
uniform bool lenses = false;
// Smooth clouds: height of the middle, half thickness (negative outside), droplets in the middle, kg/m³.
uniform sampler2D lens_map : filter_linear, repeat_disable;
/// The same a few minutes later, and how far they are on the way there.
uniform sampler2D lens_next : filter_linear, repeat_disable;
uniform float lens_part = 0.0;
/// Where the camera is on that map, and parts of the map for a metre.
uniform vec2 lens_place;
uniform float lens_metre;
uniform vec2 lens_heights;
/// The layers far above the thermals, from the lowest to the highest, see layers.rs. In the picture, every number is as
/// common as any other. Red: which places get clouds of ice first; green: the same for those of droplets; blue: puffs;
/// alpha: fibres.
uniform bool sheets = false;
uniform sampler2D sheet_picture : filter_linear_mipmap_anisotropic, repeat_enable;
/// Height, metres, how many times the thickest parts stop light, 0 without any, and where the eye is on the picture.
uniform vec4 sheet_skies[4];
uniform vec4 sheet_axes[4];
/// The eye divides a layer in two: at which heights the part above it and the part below it are drawn, metres, and how much
/// of the layer each is. Then how much light each layer stops around the eye, 1/m, and the part of the sunlight there.
uniform vec4 sheet_parts[4];
uniform vec4 sheet_mist;
uniform float sheet_light_here = 1.0;
/// Part of the sunlight that those above leave to each.
uniform vec4 sheet_light;
/// How much of the sky each covers over the country, where the eye is on that map, and parts of it for a metre.
uniform sampler2D sheet_covers : filter_linear, repeat_disable;
uniform vec3 sheet_covers_place;
/// The light that comes through all of them, as in cloud_shade.gdshaderinc: where the eye is on that map, and parts of it for
/// a metre, then how many metres eastwards and northwards the light of a place one metre lower came by, and the height of
/// the lowest.
uniform sampler2D sheet_shade : filter_linear, repeat_disable;
uniform vec3 sheet_shade_place;
uniform vec3 sheet_lean;
uniform float sheet_shade_part = 0.0;
uniform float sheet_usual = 1.0;

/// Showers and storms of the country, at two times, see storm.rs. In the blocks, red and green: light stopped by cloud and
/// by what falls; blue: sunlight; alpha: light around. In the maps, green: columns to the nearest cloud.
uniform bool storms = false;
uniform sampler3D storm_block_before : filter_linear, repeat_disable;
uniform sampler3D storm_block_after : filter_linear, repeat_disable;
uniform sampler2D storm_map_before : filter_nearest, repeat_disable;
uniform sampler2D storm_map_after : filter_nearest, repeat_disable;
uniform float storm_time = 1.0;
uniform float storm_grown = 1.0;
/// Where the camera is on both, and parts of them for a metre. Then the lowest and highest cloud, and the top of the block.
uniform vec4 storm_place;
uniform float storm_metre;
uniform vec3 storm_heights;
/// Width of a cell of the blocks, metres, where the camera is among the shapes of storms, which go with them, in cells, and
/// the waves that bend them, see `BENDS` in storms.rs.
uniform float storm_cell = 2000.0;
uniform vec2 storm_shapes;
uniform vec4 storm_bends[6];
/// Lightning: metres from the camera eastwards and northwards, height above the sea, and how bright.
uniform vec4 storm_flashes[4];

/// Heights of the land around, and the highest of them, metres. Then where the eye is on that map, eastwards and southwards,
/// and the parts of it that a metre crosses in both directions.
uniform sampler2D land_map : filter_linear, repeat_disable;
uniform float land_top = -1000.0;
uniform vec4 land_place;

const float EARTH = 6371000.0;
const float FAR = 60000.0;
/// How far storms are drawn, metres, and in how many steps at most.
const float STORM_FAR = 160000.0;
const int STORM_STEPS = 110;
/// Light stopped per metre by the most that the blocks hold, see `MOST` in storms.rs.
const vec2 STORM_MOST = vec2(0.5, 0.02);
/// After so many cells, their shapes repeat, and waves move them by so many cells at most: see storms.rs.
const float STORM_REPEATS = 512.0;
const float STORM_BENT = 0.5;
/// How often the picture of the bumps of their clouds goes round in a cell: every 9,100, 3,100 and 900 m. The bumps are up
/// to half as large. Whole and even numbers for all the cells after which they repeat.
const vec3 TOWERS = vec3(112.0, 330.0, 1138.0) / STORM_REPEATS;
/// Above this height, metres, storms are made of ice, smooth and drawn out.
const vec2 ANVIL = vec2(8500.0, 11000.0);
/// Light that comes back from rain, compared with that from a cloud that stops as much. Estimated from how light turns
/// aside in both: cosines of 0.85 in droplets and about 0.95 in drops.
const float RAIN_SHOWS = 0.35;
const float LENS_FAR = 90000.0;
/// Enough for every ray to arrive: with 160, those that stay level with the clouds never reached the ones at the horizon.
const int STEPS = 320;
/// Length of a step through the edge of a cumulus, metres, and for each metre of distance.
const vec2 STEP = vec2(12.0, 0.006);
const int LENS_STEPS = 72;
/// Part of the light that keeps going once it has bounced often enough to come from everywhere.
const float BOUNCED = 0.88;
/// Light on a surface that hardly faces the sun, compared with one that does. Its light spreads over more of it.
/// Estimated: a dull white surface would get none, but light also travels sideways inside a cloud.
const float TILTED = 0.38;
/// How much smaller the finest eddies are, compared with those of `billows`.
const float FINER = 7.3;
/// Droplets that are missing where no cloud is near, kg/m³.
const float CLEAR = -2.5e-4;
/// Distance over which the light towards the sun is followed through the eddies, metres. Further, the simulated
/// cells are enough.
const float SHADED = 70.0;
/// Light at the bottom of the creases between bumps, which see less of the sky, and on top of the bumps. By eye.
const vec2 OPEN = vec2(0.5, 1.08);
/// Variation of droplets inside a cell that makes half of that difference, kg/m³. By eye.
const float BUMPY = 1.5e-4;
/// Droplets that copies far away may lack, kg/m³. By eye: enough to lose small clouds and shrink the others.
const float THINNED = 3.0e-4;
/// Those that are lacking where the country has no cumulus: more than any holds, kg/m³.
const float BARE = 4.0e-3;
/// Length of the legs of a ray for which that is worked out, in squares. It is then up to 50 m wrong between their ends.
const float LEG = 0.25;
/// The first layer made of ice, and the least cover that shows, as in layers.rs.
const int SHEETS_OF_ICE = 2;
const float SHEETS_LEAST = 0.03;
/// After so many pictures, everything comes back: `TURNS` in layers.rs.
const float SHEETS_TURNS = 5.0;
/// Part of the light turned aside that leaves its way for good: `STRAIGHT` in layers.rs.
const float STRAIGHT = 0.6;
/// How bright the ring 22° around the sun is that ice makes, compared with light sent evenly everywhere. Estimated: few
/// clouds have the crystals for a bright one.
const float RING = 0.5;
/// How thick puffs are compared with how far they are from each other: seen from the side, they hide the gaps between
/// them. Estimated.
const float PUFFS_THICK = 0.06;
/// Metres of a layer in one pixel from which single puffs begin to be lost, and from which only their average shows.
const vec2 PUFFS_LOST = vec2(150.0, 900.0);
/// Fibres are averaged over so many pixels each way.
const float FIBRES_WIDER = 2.0;
/// A layer hardly higher or lower than the eye is seen from its edge. It has none, being flat, and would show as dashes.
const vec2 SHEETS_EDGE = vec2(0.008, 0.04);
/// How far towards the sun the next bump is looked for that shades a puff, metres.
const float PUFFS_SHADED = 160.0;
/// The mist around an eye inside a layer of droplets reaches so far, and inside one of ice, metres. Further away, the
/// layer is as its picture shows. Estimated from the size of puffs and of fibres.
const vec2 SHEETS_MIST = vec2(1000.0, 5000.0);
/// The round earth hides them further than this, even seen from the height where gliders fly, metres.
const float SHEETS_FAR = 800000.0;
/// Metres that land climbs for each metre at most, as one looks for it: steeper walls are small. Then the shortest steps,
/// metres, and for each metre of distance.
const float LAND_STEEP = 1.7;
const vec2 LAND_STEP = vec2(60.0, 0.008);
const int LAND_STEPS = 128;
/// There is no land on the way of a ray.
const float NOWHERE = 1e9;

// Distances at which a ray goes up and down through a height above the round earth; negative if never.
vec2 crossings(float climb, float height) {
	float a = (1.0 - climb * climb) / (2.0 * EARTH) + 1e-12;
	float c = eye.z - height;
	float inside = climb * climb - 4.0 * a * c;
	if (inside < 0.0) {
		return vec2(-1.0);
	}
	float root = sqrt(inside);
	// This form keeps its digits when the earth looks flat.
	float q = climb >= 0.0 ? -0.5 * (climb + root) : -0.5 * (climb - root);
	float one = q / a;
	float two = abs(q) > 1e-12 ? c / q : -1.0;
	return vec2(min(one, two), max(one, two));
}

vec4 state(sampler3D from, vec3 at, vec2 shift, vec2 block, float levels) {
	float level = (at.z - block.x) / block.y;
	if (level <= 0.0 || level >= 1.0) {
		return vec4(0.0, 0.0, 1.0, 1.0);
	}
	float edge = 0.5 / levels;
	return textureLod(from, vec3((at.xy + shift) / cells, clamp(level, edge, 1.0 - edge) * levels / float(textureSize(from, 0).z)), 0.0);
}

/// How far one can go from here before a cloud may be near, in cells: see `clearance` and `packed` in clouds.rs. Less than 0
/// where one is. The two moments are a few seconds apart: one is enough to know that no cloud is near.
float clearance(vec3 at) {
	ivec2 side = textureSize(after, 0).xy / 2;
	ivec2 column = min(ivec2(fract((at.xy + moved.zw) / cells) * vec2(side)), side - 1);
	float height = (at.z - blocks.z) / blocks.w * filled.y;
	int level = int(clamp(height, 0.0, filled.y - 1.0)) / 2;
	ivec2 part_of_slice = ivec2(level / 4 % 2, level / 8 % 2);
	vec4 four = texelFetch(after, ivec3(column + part_of_slice * side, int(filled.y) + level / 16), 0);
	float far = dot(four, vec4(equal(ivec4(level % 4), ivec4(0, 1, 2, 3)))) * 255.0;
	// Cells reach half a cell into those beside them.
	return max(2.0 * far - 2.0, max(-height, height - filled.y)) - 0.5;
}

vec4 cloud(vec3 at) {
	return mix(state(before, at, moved.xy, blocks.xy, filled.x), state(after, at, moved.zw, blocks.zw, filled.y), part);
}

/// Mean and variation of the droplets in a cell, kg/m³, where so many are lacking.
vec2 mixture(vec4 c, float lacking) {
	return vec2(c.r * (range.x + range.y) - range.x - lacking, c.g * range.z);
}

/// Droplets, kg/m³, with the eddies that the simulation is too coarse to show. Negative outside clouds.
float droplets(vec2 m, vec3 at, float lod, bool finest) {
	if (m.x + m.y <= 0.0) {
		return m.x + m.y;
	}
	vec3 p = vec3(at.xy * width, at.z) / eddy_width + eddies;
	float eddy = textureLod(billows, p, lod).r * 2.0 - 1.0;
	// The finest ones only matter where they can move the surface.
	if (finest && abs(m.x + m.y * 1.6 * eddy) < 0.8 * m.y) {
		eddy += 0.45 * (textureLod(billows, p.yzx * FINER, lod + log2(FINER)).r * 2.0 - 1.0);
	}
	return m.x + m.y * min(1.6 * eddy, 1.0);
}

float passes(float depth) {
	return 2.0 / (2.0 + (1.0 - forward) * depth);
}

/// The part of a ray between two heights above the sea, as distances. Empty if the second is smaller.
vec2 between(float climb, float bottom, float top, float furthest) {
	vec2 low = crossings(climb, bottom);
	vec2 high = crossings(climb, top);
	vec2 sea = crossings(climb, 0.0);
	float from = 0.0;
	float to = furthest;
	if (eye.z < bottom) {
		from = low.y;
		to = high.y;
	} else if (eye.z < top) {
		to = low.x > 0.0 ? low.x : high.y;
	} else {
		from = high.x > 0.0 ? high.x : furthest;
		to = low.x > 0.0 ? low.x : high.y;
	}
	if (sea.x > 0.0) {
		to = min(to, sea.x);
	}
	return vec2(from, min(to, furthest));
}

/// How far a ray goes before it meets the land, metres, or `NOWHERE`.
float land_on_way(vec3 ray) {
	float t = 0.0;
	if (eye.z > land_top) {
		t = crossings(ray.z, land_top).x;
		if (t <= 0.0) {
			return NOWHERE;
		}
	}
	float level = length(ray.xy);
	vec2 last = vec2(0.0, -1.0);
	for (int i = 0; i < LAND_STEPS; i++) {
		float height = eye.z + ray.z * t + level * level * t * t / (2.0 * EARTH);
		float climbs = ray.z + level * level * t / EARTH;
		vec2 at = land_place.xy + vec2(ray.x, -ray.y) * t * land_place.zw;
		if ((height > land_top + 1.0 && climbs >= 0.0) || any(lessThan(at, vec2(0.0))) || any(greaterThan(at, vec2(1.0)))) {
			break;
		}
		float over = height - textureLod(land_map, at, 0.0).r;
		// The map is coarse: the eye may begin below what it shows of the slope beside it.
		if (over <= 0.0 && last.y > 0.0) {
			return mix(last.x, t, last.y / (last.y - over));
		}
		last = vec2(t, over);
		t += max(over / max(LAND_STEEP * level - climbs, 0.05), LAND_STEP.x + LAND_STEP.y * t);
	}
	return NOWHERE;
}

/// Light, distance and transparency of the clouds that stand in the waves. They are smooth: no eddies.
vec4 lens_clouds(vec3 ray, float once, float jitter) {
	vec2 way = between(ray.z, lens_heights.x, lens_heights.y, LENS_FAR);
	vec2 light = vec2(0.0);
	float through = 1.0;
	float near = 0.0;
	float t = way.x;
	float level = length(ray.xy);
	for (int i = 0; i < LENS_STEPS && t < way.y && through > 0.01; i++) {
		float height = eye.z + ray.z * t + level * level * t * t / (2.0 * EARTH);
		vec2 uv = lens_place + vec2(ray.x, -ray.y) * t * lens_metre;
		if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
			break;
		}
		vec3 c = textureLod(lens_map, uv, 0.0).xyz;
		if (lens_part > 0.0) {
			c = mix(c, textureLod(lens_next, uv, 0.0).xyz, lens_part);
		}
		float off = abs(height - c.x);
		// Its surface slopes by less than a fifth, so this never jumps over it.
		float away = (off - c.y) / (0.22 * level + abs(ray.z));
		float fine = 25.0 + 0.003 * t;
		if (away > 0.0) {
			t += max(away, fine) * (i == 0 ? 0.6 + 0.4 * jitter : 1.0);
			continue;
		}
		float out_there = off / max(c.y, 1.0);
		// Thickest in the middle, and thin at the rim.
		float dense = c.z * (1.0 - out_there * out_there) * smoothstep(0.0, 60.0, c.y) * extinction;
		float ahead = min(fine * 1.6, max((c.y - off) * 0.4, fine));
		float stopped = 1.0 - exp(-dense * ahead);
		float above = clamp(0.5 + 0.5 * (height - c.x) / max(c.y, 1.0), 0.0, 1.0);
		float depth = c.z * extinction * (1.0 - above) * c.y * 1.3 / max(sun.z, 0.12);
		float bounced = BOUNCED * passes(depth) * (1.0 - exp(-c.z * extinction * c.y));
		vec2 source = vec2(bounced + once * exp(-depth), mix(0.55, 1.0, above));
		float share = through * stopped * (1.0 - smoothstep(0.6 * LENS_FAR, LENS_FAR, t));
		light += share * source;
		near += share * cloud_nearness(t);
		through -= share;
		t += ahead;
	}
	return vec4(light, near, through);
}

/// By how many cells storms are bent at a point of their shapes, cells, and a height, metres. `bend` in storms.rs does the
/// same.
vec2 storm_bend(vec2 shapes, float height) {
	vec2 bend = vec2(0.0);
	for (int i = 0; i < 3; i++) {
		vec4 east = storm_bends[i];
		vec4 north = storm_bends[i + 3];
		vec2 turns = vec2(dot(east.xy, shapes), dot(north.xy, shapes)) / STORM_REPEATS;
		bend += vec2(east.w, north.w) * sin(TAU * turns + vec2(east.z, north.z) * height);
	}
	return bend;
}

vec4 storm_state(vec2 metres, float height) {
	float level = clamp(height / storm_heights.z, 0.5 / 48.0, 1.0 - 0.5 / 48.0);
	vec2 bent = metres + storm_cell * storm_bend(storm_shapes + metres / storm_cell, height);
	vec4 here = storm_place + bent.xyxy * storm_metre;
	vec4 c = mix(textureLod(storm_block_before, vec3(here.xy, level), 0.0), textureLod(storm_block_after, vec3(here.zw, level), 0.0), storm_time);
	// They fade towards the sides of the country.
	vec2 side = smoothstep(vec2(0.0), vec2(0.04), here.zw) * smoothstep(vec2(0.0), vec2(0.04), vec2(1.0) - here.zw);
	c.rg *= side.x * side.y * storm_grown;
	return c;
}

/// Bumps at a point of their shapes, cells, from 0 to 1.
float storm_bumps(vec3 at, float lod) {
	return 0.5 * textureLod(billows, at * TOWERS.x, max(lod - 4.1, 0.0)).r
			+ 0.32 * textureLod(billows, at.yzx * TOWERS.y, max(lod - 2.6, 0.0)).r
			+ 0.18 * textureLod(billows, at.zxy * TOWERS.z, max(lod - 0.8, 0.0)).r;
}

/// How much cloud there is with the bumps that the country is too coarse to show, in the numbers of the blocks, negative
/// outside, and how far out the bumps are there, 0.5 in the middle. `at`: a point of their shapes, cells, also upwards.
vec2 storm_cloud(float cloud, vec3 at, float lod) {
	if (cloud <= 0.004) {
		return vec2(-0.01, 0.5);
	}
	// Ice has shapes of its own, wide and flat. One turns into the other: shapes that slowly get wider with the height
	// would be sheared more, the further they are from where one counts from.
	float ice = smoothstep(ANVIL.x, ANVIL.y, at.z * storm_cell);
	float bumps = ice < 1.0 ? storm_bumps(at, lod) : 0.0;
	if (ice > 0.0) {
		bumps = mix(bumps, storm_bumps(at * vec3(0.5, 0.5, 1.5), lod), ice);
	}
	return vec2(cloud + (1.35 * (bumps - 0.5) - 0.06) * mix(1.0, 0.45, ice) * min(3.0 * cloud, 1.0), bumps);
}

/// Light stopped per metre by so much of it. Droplets make a sharp surface, ice a soft one.
float storm_dense(float cloud, float height) {
	return mix(0.12 * smoothstep(0.0, 0.2, cloud), STORM_MOST.x * cloud * cloud, smoothstep(ANVIL.x, ANVIL.y, height)) * step(0.0, cloud);
}

/// Light, distance and transparency of showers and storms, with the clouds `among` them, drawn before: rain may fall in
/// front of these, and storms take their sunlight. `hides` is how much is hidden before the `land`: by those, then by all.
vec4 storm_clouds(vec3 ray, float once, float jitter, float pixel, vec4 among, float land, inout float hides) {
	float others = hides;
	hides = 0.0;
	float where = 1e9;
	if (among.a < 0.999) {
		where = cloud_distance(among.z / (1.0 - among.a));
		vec4 there = storm_state(ray.xy * where, eye.z + ray.z * where);
		// The light in the blocks starts from a clear sky.
		among.xy *= mix(vec2(1.0), vec2(there.b, mix(0.55, 1.0, there.a)), smoothstep(0.0, 0.05, 1.0 - there.b) * storm_grown);
	}
	vec2 way = between(ray.z, storm_heights.x, storm_heights.y, STORM_FAR);
	vec2 light = vec2(0.0);
	float through = 1.0;
	float near = 0.0;
	float level = max(length(ray.xy), 1e-4);
	vec3 to_sun = vec3(sun.xy, sun.z);
	float t = way.x;
	float last = 0.0;
	float clear = 0.0;
	float depth = 0.0;
	float lit = 2.0;
	bool first = true;
	for (int i = 0; i < STORM_STEPS && t < way.y && through > 0.01; i++) {
		if (t > where) {
			light += through * among.xy;
			near += through * among.z;
			hides += through * others;
			others = 0.0;
			through *= among.a;
			where = 1e9;
			among = vec4(0.0, 0.0, 0.0, 1.0);
			continue;
		}
		vec3 at = vec3(ray.xy * t, eye.z + ray.z * t + level * level * t * t / (2.0 * EARTH));
		vec4 here = storm_place + at.xyxy * storm_metre;
		if (any(lessThan(here.zw, vec2(-0.03))) || any(greaterThan(here.zw, vec2(1.03)))) {
			break;
		}
		float free = 255.0 * min(textureLod(storm_map_before, here.xy, 0.0).g, textureLod(storm_map_after, here.zw, 0.0).g);
		if (free > 1.5) {
			t += (free - 1.0 - STORM_BENT) * storm_cell / level;
			last = 0.0;
			continue;
		}
		float fine = stride * clamp(t * 0.008, 45.0, 600.0);
		if (first) {
			t += jitter * fine;
			first = false;
			continue;
		}
		vec4 c = storm_state(at.xy, at.z);
		vec3 place = vec3(storm_shapes, 0.0) + at / storm_cell;
		float lod = log2(max(t * pixel * 128.0 / 900.0, 1.0));
		vec2 bumpy = storm_cloud(c.r, place, lod);
		float cloud = bumpy.x;
		// Curtains of rain, drawn out by their fall.
		float falls = c.g * c.g;
		if (falls > 1e-4) {
			falls *= 0.35 + 1.3 * textureLod(billows, vec3(place.xy * 446.0 / STORM_REPEATS, at.z / 16000.0), max(lod - 2.0, 0.0)).r;
		}
		if (cloud <= 0.0 && falls <= 1e-4) {
			last = c.r > 0.004 ? 2.0 * fine : 4.0 * fine;
			clear = cloud;
			t += last;
			continue;
		}
		if (last > 0.0 && cloud > 0.0 && falls < 0.05) {
			// Back to the surface, which was somewhere in the last step.
			t -= last * cloud / max(cloud - clear, 1e-3);
			last = 0.0;
			lit = 2.0;
			t += 1.0;
			continue;
		}
		last = 0.0;
		float solid = storm_dense(cloud, at.z);
		float dense = solid + STORM_MOST.y * falls;
		// At its surface a cloud is thin: a long step would end deep inside it, each pixel elsewhere, which shows as grain.
		// Ice and rain are soft.
		float longest = cloud > 0.0 ? mix(1.5, 4.0, smoothstep(ANVIL.x, ANVIL.y, at.z)) : 5.0;
		float pace = clamp(0.4 / dense, 0.35 * fine, longest * fine);
		float stopped = 1.0 - exp(-dense * pace);
		if (through < 0.75 * lit) {
			lit = through > 0.35 ? through : 0.0;
			depth = 0.0;
			// Bumps cast shadows on each other; further, the blocks know the light.
			float from = 0.0;
			for (int j = 0; j < light_steps + 1 && cloud > 0.0; j++) {
				float to = 80.0 * float((j + 1) * (j + 1));
				vec3 there = to_sun * 0.5 * (from + to);
				depth += storm_dense(storm_cloud(c.r, place + there / storm_cell, lod).x, at.z) * (to - from);
				from = to;
			}
			vec3 out_there = at + to_sun * 1700.0;
			float shade = storm_state(out_there.xy, out_there.z).b;
			depth = 0.5 * depth + (2.0 / max(shade, 0.004) - 2.0) / (1.0 - forward);
		}
		float bounced = BOUNCED * passes(depth) * mix(TILTED, 1.0, exp(-0.02 * depth));
		float open = mix(1.0, mix(OPEN.x, OPEN.y, smoothstep(0.3, 0.65, bumpy.y)), solid / dense);
		vec2 source = vec2(bounced * mix(1.0, open, 0.5) + once * exp(-depth), c.a * open);
		// Drops send much less light back than droplets do: they turn it aside less.
		source.x *= mix(RAIN_SHOWS, 1.0, solid / dense);
		// Lightning lights them from inside.
		float flash = 0.0;
		for (int j = 0; j < 4; j++) {
			vec3 away = at - storm_flashes[j].xyz;
			flash += storm_flashes[j].w / (1.0 + dot(away, away) / (1800.0 * 1800.0));
		}
		source.y += flash;
		float share = through * stopped * (1.0 - smoothstep(0.7 * STORM_FAR, STORM_FAR, t));
		light += share * source;
		near += share * cloud_nearness(t);
		hides += t < land ? share : 0.0;
		through -= share;
		t += pace;
	}
	hides += through * others;
	return vec4(light + through * among.xy, near + through * among.z, through * among.a);
}

/// One in front of the other: the nearest hides the other.
vec4 together(vec4 a, vec4 b) {
	bool first = a.z * (1.0 - b.a) > b.z * (1.0 - a.a);
	vec4 front = first ? a : b;
	vec4 behind = first ? b : a;
	return vec4(front.rgb + front.a * behind.rgb, front.a * behind.a);
}

/// How much `a` and `b` together hide before the `land`, if `a` alone `hides` so much. All of `b` is at one distance.
float hidden_before(vec4 a, float hides, vec4 b, float land) {
	float other = 1.0 - b.a;
	if (other < 1e-4) {
		return hides;
	}
	bool first = a.z * other > b.z * (1.0 - a.a);
	other = cloud_distance(b.z / other) < land ? other : 0.0;
	return first ? hides + a.a * other : other + b.a * hides;
}

/// The picture that sheets are drawn from, made so many `times` smaller. `pixels` says how far on it the next pixels of the
/// screen are, to the right and down: seen from the side, much further one way than the other, which a single level of
/// detail would show as rows of teeth. The times are whole numbers, so that it still goes round.
vec4 shapes(vec2 at, mat2 pixels, vec2 times) {
	return textureGrad(sheet_picture, at * times, pixels[0] * times, pixels[1] * times);
}

/// Part of the sunlight that the layers leave to what is below them, so many metres from the eye.
float below_sheets(vec3 metres) {
	vec2 at = sheet_shade_place.xy + (metres.xy - sheet_lean.xy * metres.z) * sheet_shade_place.z;
	vec4 there = textureLod(sheet_shade, at, 0.0);
	float left = mix(mix(there.r, there.b, sheet_shade_part), sheet_usual, smoothstep(0.4, 0.5, distance(at, vec2(0.5))));
	return mix(left, 1.0, smoothstep(-300.0, 300.0, eye.z + metres.z - sheet_lean.z));
}

/// Where to look for a place, and how much of the sky is covered there: see `strewn` in layers.rs.
vec3 strewn(vec2 at, float cover) {
	vec4 there = textureLod(sheet_picture, at / SHEETS_TURNS, 3.5) - 0.5;
	return vec3(at + 0.6 * there.rg, cover + there.a * min(cover, 1.0 - cover));
}

/// How much there is of a field of puffs at a place of the picture, from 0 to 1.
float puffs_field(float seen, float cover) {
	return smoothstep(0.0, 0.5, seen - mix(0.66, -0.3, cover));
}

/// What the parts of a puff together must be more than, for a cloud to be there.
float puffs_least(float field, float cover) {
	return 1.0 - field * mix(0.8, 1.3, cover * cover);
}

/// How dense clouds of droplets are at a place of the picture, from 0 to 1, `cover` being that of the sky: some shows on as
/// much of it, within 8 %. `puffs` and `fibres` in layers.rs do the same: change both.
float puffs(vec2 at, mat2 pixels, float cover) {
	vec4 seen = shapes(at, pixels, vec2(1.0));
	float field = puffs_field(seen.g, cover);
	if (field <= 0.0) {
		return 0.0;
	}
	// Neither in straight rows nor all of the same size.
	vec2 there = at + 0.02 * (seen.rg - 0.5);
	float round_ones = mix(shapes(there, pixels, vec2(7.0)).b, shapes(there, pixels, vec2(4.0)).b, smoothstep(0.35, 0.65, seen.r));
	vec4 rough = shapes(there, pixels, vec2(23.0));
	float puff = 0.44 * round_ones + 0.26 * shapes(there.yx, mat2(pixels[0].yx, pixels[1].yx), vec2(9.0)).g + 0.17 * rough.r + 0.13 * rough.g;
	float dense = clamp((puff - puffs_least(field, cover)) / 0.75, 0.0, 1.0);
	return dense * dense * (3.0 - 2.0 * dense);
}

/// How much of the view a field of puffs hides that is too far to tell them apart, seen so steeply. The parts of a puff are
/// each as often low as high, so that their sum is 0.5 on average and seldom further from it than 0.32.
float puffs_afar(vec2 at, mat2 pixels, float cover, float steep) {
	float least = puffs_least(puffs_field(shapes(at, 3.0 * pixels, vec2(1.0)).g, cover), cover);
	float some = smoothstep(-0.32, 0.32, 0.42 - least);
	return 1.0 - pow(1.0 - some, 1.0 + PUFFS_THICK / steep);
}

/// How far fibres are pushed aside: they bend where the wind changes on their way down. Smoothly, and never so much that
/// they fold over, which would look like the grain of wood.
float pushed(vec2 at) {
	return 0.12 * (textureLod(sheet_picture, at, 3.5).g - 0.5) + 0.03 * (textureLod(sheet_picture, at * vec2(3.0, 2.0), 3.5).g - 0.5);
}

/// The same for clouds of ice: fibres of falling ice, drawn out by the wind.
float fibres(vec2 at, mat2 pixels, float cover) {
	// A slanted line as thin as one point of this picture would look like beads once it is enlarged.
	pixels *= FIBRES_WIDER;
	vec4 seen = shapes(at, pixels, vec2(1.0));
	float aside = pushed(at);
	vec2 there = at + vec2(0.0, aside);
	pixels[0].y += pushed(at + pixels[0]) - aside;
	pixels[1].y += pushed(at + pixels[1]) - aside;
	float wide = shapes(there, pixels, vec2(2.0, 4.0)).a;
	float thin = shapes(there, pixels, vec2(4.0, 15.0)).a;
	float fibre = 0.6 * wide + 0.4 * thin;
	float veiled = smoothstep(0.0, 0.8, seen.r + 0.25 * (fibre - 0.5) - mix(0.75, -0.35, cover));
	// Some places are smooth veils, others mostly gaps between fibres.
	float smooth_part = smoothstep(0.35, 0.9, veiled + 0.6 * (textureLod(sheet_picture, at * vec2(3.0, 2.0), 3.5).g - 0.5));
	return veiled * mix(smoothstep(0.3, 0.95, fibre), 0.45 + 0.4 * fibre, smooth_part);
}

/// One of the layers: so thin, compared with how far they are, that they are drawn flat.
/// `next_rays` are those of the next pixels, less this one.
vec4 sheet(int which, vec3 ray, float once, vec3 next_rays[2]) {
	vec4 sky = sheet_skies[which];
	vec4 clear_air = vec4(0.0, 0.0, 0.0, 1.0);
	if (sky.y <= 0.0) {
		return clear_air;
	}
	// The part below the eye, or the one above it if the ray doesn't meet that.
	vec4 parts = sheet_parts[which];
	float down = parts.w > 0.0 ? crossings(ray.z, parts.y).x : -1.0;
	bool sinks = down > 0.0;
	float t = sinks ? down : crossings(ray.z, parts.x).y;
	float amount = sinks ? parts.w : parts.z;
	vec2 sea = crossings(ray.z, 0.0);
	if (amount <= 0.0 || t <= 0.0 || t > SHEETS_FAR || (sea.x > 0.0 && sea.x < t)) {
		return clear_air;
	}
	vec4 axes = sheet_axes[which];
	vec2 metres = ray.xy * t;
	float cover = textureLod(sheet_covers, sheet_covers_place.xy + metres * sheet_covers_place.z, 0.0)[which];
	if (cover < SHEETS_LEAST) {
		return clear_air;
	}
	vec2 at = sky.zw + vec2(dot(axes.xy, metres), dot(axes.zw, metres));
	// How steeply the ray goes through it.
	float slope = ray.z + t / EARTH;
	float steep = max(abs(slope), 0.04);
	mat2 pixels;
	for (int i = 0; i < 2; i++) {
		vec2 further = t * (next_rays[i].xy - ray.xy * next_rays[i].z / (slope < 0.0 ? -steep : steep));
		pixels[i] = vec2(dot(axes.xy, further), dot(axes.zw, further));
	}
	bool ice = which >= SHEETS_OF_ICE;
	vec3 there = strewn(at, cover);
	float dense = ice ? fibres(there.xy, pixels, there.z) : puffs(there.xy, pixels, there.z);
	float depth = sky.y * amount * dense;
	// Much of the light that thin clouds turn aside hardly leaves its way.
	float hidden = 1.0 - exp(-min(STRAIGHT * depth / steep, 40.0));
	// Of puffs: how much one is shaded by the next one, compared with a flat cloud.
	float next = dense;
	if (!ice) {
		float lost = smoothstep(PUFFS_LOST.x, PUFFS_LOST.y, t * max(length(next_rays[0]), length(next_rays[1])) / max(abs(slope), 0.005));
		if (lost < 1.0 && hidden > 0.0) {
			vec2 on = metres + sun.xy / max(length(sun.xy), 0.01) * min(1.0, 2.0 * length(sun.xy)) * PUFFS_SHADED;
			next = puffs(there.xy + vec2(dot(axes.xy, on - metres), dot(axes.zw, on - metres)), pixels, there.z);
		}
		if (lost > 0.0) {
			hidden = mix(hidden, puffs_afar(there.xy, pixels, there.z, max(abs(slope), 0.01)), lost);
			dense = mix(dense, 0.35, lost);
			next = mix(next, 0.4, lost);
			depth = sky.y * amount * dense;
		}
	}
	float within = smoothstep(0.0, 0.02, min(parts.z, parts.w));
	hidden *= (1.0 - smoothstep(0.9 * SHEETS_FAR, SHEETS_FAR, t)) * mix(smoothstep(SHEETS_EDGE.x, SHEETS_EDGE.y, abs(slope)), 1.0, within);
	// Seen from the side of the sun or from the other one.
	bool lit_side = sinks == (sun.z > 0.0);
	float lit = lit_side ? sky.y * (max(next - dense, 0.0) + (1.0 - amount) * dense / max(abs(sun.z), 0.15)) : mix(depth, sky.y * amount * next, 0.5) / max(sun.z, 0.15);
	float bounced = BOUNCED * passes(lit);
	if (lit_side) {
		bounced *= mix(TILTED, 1.0, smoothstep(-0.3, 0.3, dense - next));
	}
	if (ice) {
		// Sharp on the side of the sun, soft on the other.
		float away = degrees(acos(clamp(dot(ray, sun), -1.0, 1.0)));
		once += RING * smoothstep(21.0, 22.0, away) * exp(-max(away - 22.0, 0.0) / 2.0);
	}
	vec4 far = vec4(hidden * sheet_light[which] * (bounced * 0.9 + once * exp(-lit)), hidden * mix(1.0, 0.75, 1.0 - exp(-lit)), hidden * cloud_nearness(t), 1.0 - hidden);
	// The mist around the eye, equally bright on all sides.
	float mist = STRAIGHT * sheet_mist[which];
	float left = exp(-mist * min(t, ice ? SHEETS_MIST.y : SHEETS_MIST.x));
	vec3 near = vec3(BOUNCED * 0.9 * sheet_light_here, 0.75, cloud_nearness(min(t, 1.0 / max(mist, 1e-6))));
	return vec4((1.0 - left) * near + left * far.rgb, left * far.a);
}

void fragment() {
	vec2 screen = (UV * 2.0 - 1.0) * vec2(1.0, -1.0) * lens;
	vec3 ray = normalize(turn * vec3(screen, -1.0));
	vec3 next_right = dFdx(ray);
	vec3 next_down = dFdy(ray);
	float bottom = min(blocks.x, blocks.z) + country_heights.x;
	float top = max(blocks.x + blocks.y, blocks.z + blocks.w) + country_heights.y;
	// The part of the ray between the lowest and the highest cumulus.
	vec2 way = cumulus ? between(ray.z, bottom, top, FAR) : vec2(0.0);
	float t = way.x;
	float end = way.y;

	// Where land reaches the clouds, how much of them is before it.
	float lowest = min(cumulus ? bottom : 1e9, min(lenses ? lens_heights.x : 1e9, storms ? storm_heights.x : 1e9));
	float land = land_top > lowest ? land_on_way(ray) : NOWHERE;
	float before_land = 0.0;

	float pixel = 2.0 * lens.y * SCREEN_PIXEL_SIZE.y;
	float towards = dot(ray, sun);
	// Light bounced once goes mostly forwards (Henyey and Greenstein 1941): bright edges near the sun.
	float once = 0.25 * (1.0 - forward * forward) / pow(1.0 + forward * forward - 2.0 * forward * towards, 1.5);
	// Different for each pixel, so that steps don't show as rings.
	float jitter = fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
	float sideways = width / max(max(abs(ray.x), abs(ray.y)), 1e-4);
	vec2 light = vec2(0.0);
	float through = 1.0;
	float near = 0.0;
	t += jitter * stride * max(STEP.x, t * STEP.y);
	// Length of the last step through clear air, and how far from a cloud it began.
	float last = 0.0;
	float clear = 0.0;
	vec3 to_sun = vec3(sun.xy / width, sun.z);
	// Cloud between here and the sun, how much the surface faces it, and what was left of the ray when both were
	// last worked out. More than 1 asks for it again.
	float depth = 0.0;
	float faces = 1.0;
	float lit = 2.0;
	// How far one looks sideways along the ray, in squares for each metre.
	float squares = length(ray.xy) / (width * cells);
	// How the clouds are moved changes slowly: it is worked out at both ends of a leg only.
	vec2 heading = ray.xy / max(length(ray.xy), 1e-6);
	float leg = -1.0;
	vec3 leg_from = vec3(0.0);
	vec3 leg_to = vec3(0.0);
	// What part of the clouds the country lacks there, and how much higher they are.
	vec2 there_from = vec2(0.0);
	vec2 there_to = vec2(0.0);
	// Metres along the ray to cross one column, and where that is no longer true.
	float crossing = sideways;
	float leg_end = squares > 0.0 ? BEND_FROM / squares : end;
	// The height of a level, metres, and how much clouds rise or sink for each metre along the ray.
	float thick_level = blocks.w / filled.y;
	float slope = 0.0;
	for (int i = 0; i < STEPS && t < end && through > 0.01; i++) {
		vec3 at = vec3(eye.xy + ray.xy * t / width, eye.z + ray.z * t + (1.0 - ray.z * ray.z) * t * t / (2.0 * EARTH));
		float lacking = 0.0;
		float out_there = (t * squares - BEND_FROM) / LEG;
		if (out_there > 0.0) {
			if (floor(out_there) != leg) {
				bool next = floor(out_there) == leg + 1.0 && leg >= 0.0;
				leg = floor(out_there);
				vec2 begin = eye.xy / cells + square;
				float ends = BEND_FROM + LEG * leg;
				leg_from = next ? leg_to : bend(begin + heading * ends, ends);
				leg_to = bend(begin + heading * (ends + LEG), ends + LEG);
				if (country_eye.z > 0.0) {
					vec2 way_there = heading * country_eye.z;
					there_from = next ? there_to : elsewhere(country_eye.xy + way_there * ends, ends);
					there_to = elsewhere(country_eye.xy + way_there * (ends + LEG), ends + LEG);
				}
				vec2 speed = abs(heading + (leg_to.xy - leg_from.xy) / LEG);
				crossing = 1.0 / (squares * cells * max(max(speed.x, speed.y), 1e-3));
				leg_end = (ends + LEG) / squares;
				slope = abs(there_to.y - there_from.y) * squares / LEG;
			}
			vec3 bent = mix(leg_from, leg_to, fract(out_there));
			at.xy += bent.xy * cells;
			vec2 there = mix(there_from, there_to, fract(out_there));
			lacking = THINNED * bent.z + BARE * there.x;
			at.z -= there.y;
			if (min(there_from.x, there_to.x) > 0.9) {
				// Nothing there: on to the next leg.
				t = max(leg_end, t + width);
				last = 0.0;
				continue;
			}
		}
		float fine = stride * max(STEP.x, t * STEP.y);
		float steep = abs(ray.z + (1.0 - ray.z * ray.z) * t / EARTH) + slope;
		float jump = clearance(at) * min(crossing, thick_level / max(steep, 1e-4));
		// Far away, usual steps are longer.
		if (jump > 3.0 * fine) {
			// Never far into the next leg, where clouds are moved in another way.
			t = min(t + jump, max(leg_end, t) + width);
			last = 0.0;
			continue;
		}
		vec4 c = state(after, at, moved.zw, blocks.zw, filled.y);
		vec2 m = mixture(c, lacking);
		if (m.x + m.y <= CLEAR) {
			// The two moments are a few seconds apart: one is enough to know that no cloud is near.
			last = 3.0 * fine;
			clear = m.x + m.y;
			t += last;
			continue;
		}
		c = mix(state(before, at, moved.xy, blocks.xy, filled.x), c, part);
		m = mixture(c, lacking);
		float lod = log2(max(t * pixel / (eddy_width / 128.0), 1.0));
		bool finest = t * pixel < 4.0;
		float drops = droplets(m, at, lod, finest);
		if (drops <= 0.0) {
			// Clear air: go faster where nothing is near.
			last = m.x + m.y <= 0.0 ? 2.0 * fine : 1.25 * fine;
			clear = drops;
			t += last;
			continue;
		}
		if (last > 0.0) {
			// Back to the surface, which was somewhere in the last step.
			t -= last * drops / (drops - clear);
			last = 0.0;
			lit = 2.0;
			t += 1.0;
			continue;
		}
		float dense = drops * extinction;
		// Short steps where a cloud is thick, because all that shows is its surface.
		float pace = clamp(0.5 / dense, 0.3 * fine, fine);
		float stopped = 1.0 - exp(-dense * pace);
		// Behind the surface little light comes back: what was found just before is close enough.
		if (through < 0.7 * lit) {
			lit = through > 0.35 ? through : 0.0;
			depth = 0.0;
			float from = 0.0;
			// Far away, bumps are smaller than a pixel.
			int looks = t < 9000.0 ? light_steps : 0;
			for (int j = 0; j < looks; j++) {
				float part_way = float(j + 1) / float(looks);
				float to = SHADED * part_way * part_way;
				vec3 there = at + to_sun * 0.5 * (from + to);
				vec2 mixed = j == 0 ? m : mixture(cloud(there), lacking);
				depth += max(droplets(mixed, there, lod, finest && j < 2), 0.0) * (to - from);
				from = to;
			}
			if (looks == 0) {
				depth = max(droplets(m, at + to_sun * 14.0, lod, false), 0.0) * 22.0;
			}
			// The simulation gives the shade of whole cells: enough for what is further.
			float shade = looks == 0 ? c.b : cloud(at + to_sun * SHADED).b;
			depth *= extinction;
			// Just below a surface that faces the sun, light has come through little cloud.
			faces = mix(TILTED, 1.0, exp(-0.3 * depth));
			depth += (2.0 / max(shade, 0.004) - 2.0) / (1.0 - forward);
		}
		float open = mix(OPEN.x, OPEN.y, smoothstep(-0.7, 0.7, (drops - m.x) / max(m.y, 1e-6)));
		// Where air hardly mixes, as below a cloud, there are no bumps to speak of.
		open = mix(1.0, open, m.y / (m.y + BUMPY));
		// Thin wisps let light out before it has bounced many times.
		float thick = (max(m.x, 0.0) + 0.5 * m.y) * extinction * 60.0;
		float bounced = BOUNCED * passes(depth) * faces * (1.0 - exp(-thick)) * mix(1.0, open, 0.35);
		vec2 source = vec2(bounced + once * exp(-depth), c.a * open);
		// Clouds melt into the haze before the last one, not at a line.
		float fade = 1.0 - smoothstep(0.6 * FAR, FAR, t);
		float share = through * stopped * fade;
		light += share * source;
		near += share * cloud_nearness(t);
		before_land += t < land ? share : 0.0;
		through -= share;
		t += pace;
	}
	vec4 low_ones = vec4(light, near, through);
	if (lenses) {
		vec4 high_ones = lens_clouds(ray, once, jitter);
		before_land = hidden_before(low_ones, before_land, high_ones, land);
		low_ones = together(low_ones, high_ones);
	}
	if (storms) {
		low_ones = storm_clouds(ray, once, jitter, pixel, low_ones, land, before_land);
	}
	if (sheets) {
		if (low_ones.a < 0.999) {
			float far = cloud_distance(low_ones.z / (1.0 - low_ones.a));
			low_ones.x *= below_sheets(ray * far + vec3(0.0, 0.0, dot(ray.xy, ray.xy) * far * far / (2.0 * EARTH)));
		}
		vec3 next_rays[2] = vec3[2](next_right, next_down);
		vec4 all = sheet(0, ray, once, next_rays);
		for (int i = 1; i < 4; i++) {
			all = together(all, sheet(i, ray, once, next_rays));
		}
		before_land = hidden_before(low_ones, before_land, all, land);
		low_ones = together(low_ones, all);
	}
	float hidden = 1.0 - low_ones.a;
	if (land < NOWHERE && hidden > 0.002) {
		// cloud_layer.gdshader knows better where the land is, but not how much of a cloud is before it. All the light of the
		// ray stays in: the points beside this one see past the edge of the land.
		float part_before = clamp(before_land / hidden, 0.0, 1.0);
		low_ones.z = hidden * cloud_nearness(cloud_with_before(part_before, land, cloud_distance(low_ones.z / hidden)));
	}
	COLOR = low_ones;
}
