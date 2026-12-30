// What the ground has in common close to the camera (ground_close.gdshader) and further away (ground.gdshader).
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"
#include "res://vine_leaves.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// How far the edges of roads and water are, see `Grid` in ways.rs. Red: paved roads, green: others, blue: water. The rest: vines.
uniform sampler2D edges : filter_linear, repeat_disable, hint_default_black;
// How wide the tile is, metres, if it has any of these.
uniform float wide = 0.0;
// How wide the tile is, metres, if the finest image of its middle comes from a satellite, or else 0. Nothing smaller than
// 10 m is on such an image: `structure` stands in for it, made by tools/ground.py, and repeats so many times on the tile.
uniform float coarse = 0.0;
uniform sampler2D structure : filter_linear_mipmap_anisotropic, repeat_enable;
uniform float repeats = 1.0;
// The strips for aircraft on such images: where their middle is and which way they go, then half their length and width,
// metres, and whether they are paved.
const int MOST_STRIPS = 8;
uniform int strips = 0;
uniform float strips_wide = 1.0;
uniform vec4 strip_places[MOST_STRIPS];
uniform vec4 strip_sizes[MOST_STRIPS];
// How far the ground has more than the image, metres, if it has: see `Terrain::show_ground`. Vines stand only then.
global uniform float ground_to;
// How far things cast shadows, metres.
global uniform float shadows_to;

varying vec4 column;
varying vec3 left;
varying vec3 added;
// How much of the sun the image shows as missing already: the shadows of the day it was taken.
varying float shaded;
// How much of it is water.
varying float wet;

// Points along one side of `edges`, and how many steps between them the ends of its scale are away.
const float POINTS = 257.0;
const float REACH = 4.0;
// How uneven the slopes of waves are: the mean of their squares. Cox and Munk (1954) measured 0.003 + 0.00512 for each
// metre per second of wind.
global uniform float water_slopes;
/// Seconds that have passed for the ripples on it.
global uniform float water_time;
/// See sky.gdshader. Red: the part of the light straight from the sun that clouds leave.
global uniform vec3 haze_shaded;

/// Metres to the edges of paved roads, of other roads and of water, negative inside. Then how much is vines.
vec4 edges_at(vec2 uv) {
	vec4 read = texture(edges, (uv * (POINTS - 1.0) + 0.5) / POINTS);
	return vec4((128.0 / 255.0 - read.rgb) * 255.0 / 127.0 * REACH * wide / (POINTS - 1.0), read.a);
}

/// The image shows vineyards from straight above, with the soil between their rows. The lower one looks at them, the more
/// their leaves hide it. `steep` is the sine of that angle, and `away` how far they are, metres.
vec3 among_vines(vec3 ground, vec3 photo, float there, float steep, float away) {
	// Rows are some 2.2 m apart and their leaves reach up to 1.5 m, here with gaps in them. One sees them from any side,
	// also along them, so this is the mean of all.
	float hidden = 1.0 - exp(-0.46 * sqrt(1.0 - min(steep * steep, 1.0)) / max(steep, 0.01));
	// Closer, each one stands there.
	hidden *= ground_to > 0.0 ? smoothstep(VINES_SINK, 1.0, away / VINES_TO) : 1.0;
	// Leaves also shade each other.
	return mix(ground, vine_leaves(photo) * 0.66, hidden * there);
}

/// Where to look at the image. Close to an edge that is sharper than the image, this is a little further inside or
/// outside of it, so that colours do not melt into each other. Not for tracks: they have no sharp edges, and are not
/// known as exactly. `pixel` is the size of one of the screen, metres.
vec2 beside_edges(vec2 uv, vec3 found, float pixel) {
	// How far the image is blurred, and how far it is off here and there.
	float blur = 1.25 * wide / float(textureSize(image, 0).x);
	vec3 far = abs(found);
	float nearest = min(far.r, far.b);
	if (nearest >= blur || pixel >= blur) {
		return uv;
	}
	vec3 which = nearest == far.r ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 0.0, 1.0);
	float here = dot(found, which);
	float step_on = 1.0 / (POINTS - 1.0);
	vec2 away = vec2(dot(edges_at(uv + vec2(step_on, 0.0)).rgb, which), dot(edges_at(uv + vec2(0.0, step_on)).rgb, which)) - here;
	// Over about a pixel, from one side to the other.
	float to = blur * clamp(2.0 * here / pixel, -1.0, 1.0);
	return uv + away / max(length(away), 0.001) * (to - here) / wide;
}

/// Where to look at a satellite image, so that its edges are ragged like those of real plants and not soft.
vec2 ragged(vec2 uv, float pixel) {
	const float POINT = 224.0 / 1024.0;
	vec2 by = textureLod(structure, uv * repeats, max(3.0, log2(pixel / POINT))).rg - 0.5;
	return uv + by * 130.0 / coarse;
}

/// Bushes, tufts and furrows, by what the survey says of the ground.
vec3 structured(vec3 ground, vec4 cover, vec2 uv, vec2 dx, vec2 dy) {
	vec3 near = textureGrad(structure, uv * repeats, dx * repeats, dy * repeats).rgb * 2.0 - 1.0;
	// Once more, larger and turned: it hides how the first one repeats.
	vec3 far = textureGrad(structure, uv.yx * repeats * 0.5, dx.yx * repeats * 0.5, dy.yx * repeats * 0.5).rgb * 2.0 - 1.0;
	// The survey counts salt and bare rock as wild too, but they are pale.
	float bare = smoothstep(0.5, 0.75, ground.r + ground.g + ground.b);
	vec3 kinds = vec3(cover.r, cover.g, (cover.b + cover.a) * (1.0 - 0.95 * bare));
	float by = dot(near, kinds) + 0.6 * dot(far, kinds);
	// What is darker are leaves.
	vec3 leaves = dot(ground, vec3(1.0 / 3.0)) * vec3(1.0, 1.1, 0.68);
	return mix(ground, leaves, clamp(-1.4 * by, 0.0, 0.8)) * (1.0 + by);
}

/// How much of a pixel a band has, which may be thinner.
float band(float from_middle, float half_wide, float pixel) {
	return clamp(0.5 + (half_wide - abs(from_middle)) / pixel, 0.0, 1.0) * min(1.0, 2.0 * half_wide / pixel);
}

/// Draws the strips for aircraft. Returns how much of the pixel is one, how much is paved, and how green it is.
/// The white marks are those of ICAO's Annex 14: flat ones of 1 by 3 m beside unpaved strips, painted ones on others.
/// How far apart the flat ones are, and the colours, are estimated.
vec3 on_strips(inout vec3 ground, vec2 uv, vec2 dx, vec2 dy) {
	const vec3 WHITE = vec3(0.62);
	vec3 found = vec3(0.0);
	for (int i = 0; i < strips; i++) {
		vec4 place = strip_places[i];
		vec3 size = strip_sizes[i].xyz;
		// Metres along and across it.
		mat2 turn = mat2(vec2(place.z, -place.w), vec2(place.w, place.z)) * strips_wide;
		vec2 at = turn * (uv - place.xy);
		vec2 pixel = max(abs(turn * dx) + abs(turn * dy), 0.001);
		vec2 beyond = abs(at) - size.xy;
		if (any(greaterThan(beyond, pixel + 4.0))) {
			continue;
		}
		// The image is right about the colour in its middle.
		vec3 own = textureLod(image, place.xy + place.zw * at.x / strips_wide, 0.0).rgb;
		float light = dot(own, vec3(1.0 / 3.0));
		float green = smoothstep(-0.02, 0.10, (own.g - 0.5 * (own.r + own.b)) / max(light, 0.01));
		float paved = size.z;
		if (coarse > 0.0) {
			vec2 by = textureLod(structure, uv * repeats, max(2.0, log2(max(pixel.x, pixel.y) * 4.6))).rg - 0.5;
			beyond += by * 25.0 * (1.0 - paved);
		}
		vec2 inside = clamp(0.5 - beyond / pixel, 0.0, 1.0);
		float part = inside.x * inside.y;
		// Metres from its nearer end, and from its side.
		vec2 from = size.xy - abs(at);
		// What was scraped off lies beside it, and more grows there.
		ground *= 1.0 - 0.35 * (1.0 - paved) * inside.x * (1.0 - inside.y) * band(beyond.y - 1.2, 1.2, pixel.y);
		float mown = 1.0 + 0.05 * clamp(sin(at.y * PI / 4.0) * 4.0, -1.0, 1.0) * clamp(2.0 - pixel.y / 2.0, 0.0, 1.0);
		vec3 colour = mix(own * 1.22 + 0.015, own * 1.08 * mown, green);
		colour = mix(colour, vec3(mix(0.10, light, 0.25)), paved);
		// Flat marks each 60 m along the sides, and three at each corner across the ends.
		float few = smoothstep(40.0, 15.0, pixel.x);
		float marks = band(from.y - 0.7, 0.5, pixel.y) * band(mod(from.x - 1.5 + 30.0, 60.0) - 30.0, 1.5, pixel.x) * few;
		marks += band(from.x - 0.7, 0.5, pixel.x) * band(mod(from.y, 6.0) - 1.5, 1.5, pixel.y) * step(from.y, 17.0);
		// Painted: a broken line in the middle, bars at both ends, and lines along the sides of wide ones.
		float painted = band(at.y, 0.25, pixel.y) * clamp(0.5 + (15.0 - abs(mod(from.x - 70.0, 50.0) - 25.0)) / pixel.x, 0.0, 1.0) * step(60.0, from.x);
		painted += clamp(0.5 + (15.0 - abs(from.x - 21.0)) / pixel.x, 0.0, 1.0) * mix(0.5, band(mod(abs(at.y), 3.6) - 1.8, 0.9, pixel.y), smoothstep(3.6, 1.2, pixel.y)) * step(3.0, from.y) * step(0.9, abs(at.y));
		painted += band(from.y - 0.6, 0.45, pixel.y) * step(14.0, size.y);
		colour = mix(colour, WHITE, clamp(mix(marks, painted, paved), 0.0, 1.0));
		ground = mix(ground, colour, part);
		found = mix(found, vec3(1.0, paved, green), part);
	}
	return found;
}

/// The light of the sky that water sends to the eye, and what is left of its own. `up` is square to the water, and
/// `towards` the way to the eye, both in the world.
vec4 mirrored(vec3 up, vec3 towards) {
	// Far away, one sees the sides of waves that lean towards the eye.
	float steep = max(dot(up, towards), 0.0);
	float seen = sqrt(steep * steep + water_slopes);
	float mirror = 0.02 + 0.98 * pow(1.0 - min(seen, 1.0), 5.0);
	vec3 ray = reflect(-towards, up);
	float climb = dot(ray, up);
	ray = normalize(ray + up * (sqrt(climb * climb + water_slopes) - climb));
	// All the air above, as the haze has it. Below clouds, it is grey.
	vec3 sky = look_through_haze(ray * 1e5).added;
	sky = mix(vec3(dot(sky, vec3(1.0 / 3.0))), sky, haze_shaded.x);
	return vec4(sky * mirror, 1.0 - mirror);
}

float shaded_already(vec2 uv, vec3 photo, float away) {
	if (away > shadows_to) {
		return 0.0;
	}
	// Compared with what is around, some 5 to 30 m wide.
	float around = dot(textureLod(image, uv, 5.0).rgb, vec3(1.0));
	return 1.0 - smoothstep(0.35, 0.8, dot(photo, vec3(1.0)) / max(around, 0.01));
}

void light() {
	if (wet > 0.0) {
		// The sun on the waves that happen to turn it to the eye.
		vec3 between = normalize(LIGHT + VIEW);
		float steep = max(dot(NORMAL, between), 0.01);
		float slope = (1.0 - steep * steep) / (steep * steep);
		float many = exp(-slope / water_slopes) / (PI * water_slopes * pow(steep, 4.0));
		float mirror = 0.02 + 0.98 * pow(1.0 - max(dot(VIEW, between), 0.0), 5.0);
		float seen = sqrt(pow(max(dot(NORMAL, VIEW), 0.0), 2.0) + water_slopes);
		float sun_up = step(0.0, dot(NORMAL, LIGHT));
		SPECULAR_LIGHT += wet * haze_shown(mirror * many / (4.0 * seen) * sun_up * ATTENUATION * LIGHT_COLOR * sunlight(column) * left);
	}
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * mix(ATTENUATION, 1.0, shaded) * LIGHT_COLOR * sunlight(column) / PI;
}
