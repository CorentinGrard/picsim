// What the ground has in common close to the camera (ground_close.gdshader) and further away (ground.gdshader).
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"
#include "res://vine_leaves.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// How far the edges of roads and water are, see `Grid` in ways.rs. Red: paved roads, green: others, blue: water. The rest: vines.
uniform sampler2D edges : filter_linear, repeat_disable, hint_default_black;
// How wide the tile is, metres, if it has any of these.
uniform float wide = 0.0;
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
