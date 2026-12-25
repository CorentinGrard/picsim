shader_type canvas_item;
render_mode unshaded, blend_disabled;
// Follows the light through the simulated clouds, for each pixel of a picture smaller than the
// screen. cloud_layer.gdshader then puts the result in the scene.
//
// Written out: light from the sun, light from the sky, distance × opacity in km, light let through.

// Red: droplets; green: how much they vary inside a cell; blue: sunlight; alpha: light around.
uniform sampler3D before : filter_linear, repeat_enable;
uniform sampler3D after : filter_linear, repeat_enable;
// Blue: columns to the nearest cloud.
uniform sampler2D map : filter_nearest, repeat_enable;
uniform sampler3D billows : filter_linear_mipmap, repeat_enable;

uniform float part;
uniform vec4 moved;
uniform vec4 blocks;
uniform float cells = 256.0;
uniform float width = 40.0;
uniform vec3 eye;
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
/// Where the camera is on that map, and parts of the map for a metre.
uniform vec2 lens_place;
uniform float lens_metre;
uniform vec2 lens_heights;

const float EARTH = 6371000.0;
const float FAR = 60000.0;
const float LENS_FAR = 90000.0;
const int STEPS = 160;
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

vec4 state(sampler3D from, vec3 at, vec2 shift, vec2 block) {
	float level = (at.z - block.x) / block.y;
	if (level <= 0.0 || level >= 1.0) {
		return vec4(0.0, 0.0, 1.0, 1.0);
	}
	float edge = 0.5 / float(textureSize(from, 0).z);
	return textureLod(from, vec3((at.xy + shift) / cells, clamp(level, edge, 1.0 - edge)), 0.0);
}

vec4 cloud(vec3 at) {
	return mix(state(before, at, moved.xy, blocks.xy), state(after, at, moved.zw, blocks.zw), part);
}

/// Mean and variation of the droplets in a cell, kg/m³.
vec2 mixture(vec4 c) {
	return vec2(c.r * (range.x + range.y) - range.x, c.g * range.z);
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

/// Light, distance and transparency of the clouds that stand in the waves. They are smooth: no eddies.
vec4 lens_clouds(vec3 ray, float once, float jitter) {
	vec2 way = between(ray.z, lens_heights.x, lens_heights.y, LENS_FAR);
	vec2 light = vec2(0.0);
	float through = 1.0;
	float far = 0.0;
	float t = way.x;
	float level = length(ray.xy);
	for (int i = 0; i < LENS_STEPS && t < way.y && through > 0.01; i++) {
		float height = eye.z + ray.z * t + level * level * t * t / (2.0 * EARTH);
		vec2 uv = lens_place + vec2(ray.x, -ray.y) * t * lens_metre;
		if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) {
			break;
		}
		vec3 c = textureLod(lens_map, uv, 0.0).xyz;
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
		far += share * t;
		through -= share;
		t += ahead;
	}
	return vec4(light, far / 1000.0, through);
}

void fragment() {
	vec2 screen = (UV * 2.0 - 1.0) * vec2(1.0, -1.0) * lens;
	vec3 ray = normalize(turn * vec3(screen, -1.0));
	float bottom = min(blocks.x, blocks.z);
	float top = max(blocks.x + blocks.y, blocks.z + blocks.w);
	// The part of the ray between the lowest and the highest cumulus.
	vec2 way = cumulus ? between(ray.z, bottom, top, FAR) : vec2(0.0);
	float t = way.x;
	float end = way.y;

	float pixel = 2.0 * lens.y * SCREEN_PIXEL_SIZE.y;
	float towards = dot(ray, sun);
	// Light bounced once goes mostly forwards (Henyey and Greenstein 1941): bright edges near the sun.
	float once = 0.25 * (1.0 - forward * forward) / pow(1.0 + forward * forward - 2.0 * forward * towards, 1.5);
	// Different for each pixel, so that steps don't show as rings.
	float jitter = fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
	float sideways = width / max(max(abs(ray.x), abs(ray.y)), 1e-4);
	vec2 light = vec2(0.0);
	float through = 1.0;
	float far = 0.0;
	t += jitter * stride * max(12.0, t * 0.004);
	// Length of the last step through clear air, and how far from a cloud it began.
	float last = 0.0;
	float clear = 0.0;
	vec3 to_sun = vec3(sun.xy / width, sun.z);
	// Cloud between here and the sun, how much the surface faces it, and what was left of the ray when both were
	// last worked out. More than 1 asks for it again.
	float depth = 0.0;
	float faces = 1.0;
	float lit = 2.0;
	for (int i = 0; i < STEPS && t < end && through > 0.01; i++) {
		vec3 at = vec3(eye.xy + ray.xy * t / width, eye.z + ray.z * t + (1.0 - ray.z * ray.z) * t * t / (2.0 * EARTH));
		float free = textureLod(map, at.xy / cells, 0.0).b * 255.0;
		if (free > 2.5) {
			t += (free - 2.0) * sideways;
			last = 0.0;
			continue;
		}
		float fine = stride * max(12.0, t * 0.004);
		vec4 c = state(after, at, moved.zw, blocks.zw);
		vec2 m = mixture(c);
		if (m.x + m.y <= CLEAR) {
			// The two moments are a few seconds apart: one is enough to know that no cloud is near.
			last = 3.0 * fine;
			clear = m.x + m.y;
			t += last;
			continue;
		}
		c = mix(state(before, at, moved.xy, blocks.xy), c, part);
		m = mixture(c);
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
				vec2 mixed = j == 0 ? m : mixture(cloud(there));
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
		far += share * t;
		through -= share;
		t += pace;
	}
	vec4 low_ones = vec4(light, far / 1000.0, through);
	if (lenses) {
		vec4 high_ones = lens_clouds(ray, once, jitter);
		// The nearest hides the other.
		bool above = high_ones.z * (1.0 - low_ones.a) < low_ones.z * (1.0 - high_ones.a);
		vec4 front = above ? high_ones : low_ones;
		vec4 behind = above ? low_ones : high_ones;
		low_ones = vec4(front.rgb + front.a * behind.rgb, front.a * behind.a);
	}
	COLOR = low_ones;
}
