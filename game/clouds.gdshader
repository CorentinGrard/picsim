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

// Camera's right, up and back, as east, north and up.
uniform mat3 turn;
// Half the picture's width and height at one metre.
uniform vec2 lens = vec2(1.0);
uniform vec3 sun = vec3(0.0, 0.0, 1.0);

const float EARTH = 6371000.0;
const float FAR = 60000.0;
const int STEPS = 160;
/// Part of the light that keeps going once it has bounced often enough to come from everywhere.
const float BOUNCED = 0.80;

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

/// Droplets, kg/m³, with the eddies that the simulation is too coarse to show.
float droplets(vec4 c, vec3 at, float lod, float near) {
	float mean = c.r * (range.x + range.y) - range.x;
	float spread = c.g * range.z;
	if (mean + spread <= 0.0) {
		return -1.0;
	}
	vec3 p = vec3(at.xy * width, at.z) / eddy_width + eddies;
	float eddy = textureLod(billows, p, lod).r * 2.0 - 1.0;
	if (near > 0.0) {
		eddy += near * 0.45 * (textureLod(billows, p.yzx * 7.3, lod + 2.87).r * 2.0 - 1.0);
	}
	return mean + spread * 1.6 * eddy;
}

float passes(float depth) {
	return 2.0 / (2.0 + (1.0 - forward) * depth);
}

void fragment() {
	vec2 screen = (UV * 2.0 - 1.0) * vec2(1.0, -1.0) * lens;
	vec3 ray = normalize(turn * vec3(screen, -1.0));
	float bottom = min(blocks.x, blocks.z);
	float top = max(blocks.x + blocks.y, blocks.z + blocks.w);

	// The part of the ray between the lowest and the highest cloud, stopping at the sea.
	vec2 low = crossings(ray.z, bottom);
	vec2 high = crossings(ray.z, top);
	vec2 sea = crossings(ray.z, 0.0);
	float t = 0.0;
	float end = FAR;
	if (eye.z < bottom) {
		t = low.y;
		end = high.y;
	} else if (eye.z < top) {
		end = low.x > 0.0 ? low.x : high.y;
	} else {
		t = high.x > 0.0 ? high.x : FAR;
		end = low.x > 0.0 ? low.x : high.y;
	}
	if (sea.x > 0.0) {
		end = min(end, sea.x);
	}
	end = min(end, FAR);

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
	t += jitter * max(12.0, t * 0.004);
	for (int i = 0; i < STEPS && t < end && through > 0.01; i++) {
		vec3 at = vec3(eye.xy + ray.xy * t / width, eye.z + ray.z * t + (1.0 - ray.z * ray.z) * t * t / (2.0 * EARTH));
		float free = textureLod(map, at.xy / cells, 0.0).b * 255.0;
		if (free > 2.5) {
			t += (free - 2.0) * sideways;
			continue;
		}
		float fine = max(12.0, t * 0.004);
		vec4 c = cloud(at);
		float lod = log2(max(t * pixel / (eddy_width / 128.0), 1.0));
		float near = clamp(1.5 - t / 1200.0, 0.0, 1.0);
		float drops = droplets(c, at, lod, near);
		if (drops <= 0.0) {
			// Clear air: go faster where nothing is near.
			t += c.r * (range.x + range.y) - range.x + c.g * range.z <= 0.0 ? 2.0 * fine : fine;
			continue;
		}
		float dense = drops * extinction;
		float stopped = 1.0 - exp(-dense * fine);
		// The simulation gives the shade of whole cells; this adds that of the bump in front.
		vec3 ahead = at + vec3(sun.xy / width, sun.z) * 14.0;
		float bump = max(droplets(c, ahead, lod, 0.0), 0.0) * extinction * 22.0;
		float depth = (2.0 / max(c.b, 0.004) - 2.0) / (1.0 - forward) + bump;
		// Thin wisps let light out before it has bounced many times.
		float bounced = BOUNCED * passes(depth) * (1.0 - exp(-dense * 45.0));
		vec2 source = vec2(bounced + once * exp(-depth), c.a);
		// Clouds melt into the haze before the last one, not at a line.
		float fade = 1.0 - smoothstep(0.6 * FAR, FAR, t);
		float share = through * stopped * fade;
		light += share * source;
		far += share * t;
		through -= share;
		t += fine;
	}
	COLOR = vec4(light, far / 1000.0, through);
}
