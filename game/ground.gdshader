shader_type spatial;
render_mode specular_disabled, fog_disabled;

#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// What is too small for the image, made by tools/ground.py. One layer for each kind of ground, in the order below.
uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
// Without the slower filter, where it would not show.
uniform sampler2DArray far_colours : source_color, filter_linear_mipmap, repeat_enable;
uniform sampler2DArray slopes : filter_linear_mipmap, repeat_enable;
// How many patches of about 28 m the tile is wide. A picture must fit a whole number of times in a patch.
uniform float patches = 1.0;
// How far to draw what the image is too coarse for, metres.
global uniform float ground_to;

// How often the pictures repeat in a patch, and once more, larger.
const float OFTEN = 11.0;
const float SELDOM = 2.0;
// Grass, dry grass, soil, stones, dead leaves and asphalt: how rough they are.
const float ROUGH[] = {0.9, 1.0, 0.9, 1.0, 0.8, 0.3};
// The colour that means neither brighter nor darker.
const float USUAL = 0.214;

varying vec2 column;
varying vec3 left;
varying vec3 added;
varying vec3 east;
varying vec3 south;
// How much of the sun the image shows as missing already: the shadows of the day it was taken.
varying float shaded;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
	east = (MODELVIEW_MATRIX * vec4(1.0, 0.0, 0.0, 0.0)).xyz;
	south = (MODELVIEW_MATRIX * vec4(0.0, 0.0, 1.0, 0.0)).xyz;
}

/// Which two kinds there is most of, and how much of each, from the survey and from the image, which knows more about
/// small places.
vec4 most(vec4 cover, vec3 photo) {
	float light = photo.r + photo.g + photo.b;
	float green = smoothstep(-0.02, 0.10, (2.0 * photo.g - photo.r - photo.b) / max(light, 0.01));
	float pale = smoothstep(0.5, 1.1, light);
	float dry = 1.0 - green;
	float shares[6] = {
		cover.r * mix(0.25, 1.0, green) + cover.g * green * 0.8 + cover.b * green * 0.6 + cover.a * green * 0.4,
		cover.r * dry * 0.75 + cover.b * dry * mix(0.8, 0.3, pale),
		cover.g * mix(1.0, 0.2, green),
		cover.b * dry * mix(0.2, 0.7, pale) + cover.b * green * 0.1,
		cover.a * mix(1.0, 0.6, green),
		1.0 - dot(cover, vec4(1.0))
	};
	vec4 found = vec4(0.0);
	for (int i = 0; i < 6; i++) {
		if (shares[i] > found.y) {
			found = vec4(float(i), shares[i], found.xy);
		} else if (shares[i] > found.w) {
			found.zw = vec2(float(i), shares[i]);
		}
	}
	return found;
}

void fragment() {
	vec2 at = UV * patches;
	float shown = 1.0 - smoothstep(0.4, 1.0, length(VERTEX) / max(ground_to, 0.01));
	vec3 photo;
	if (shown > 0.0) {
		// Rough edges instead of soft ones between the pixels of the image.
		vec2 rough = texture(slopes, vec3(at * 7.0, 1.0)).xy - 0.5;
		photo = texture(image, UV + rough * shown * 3.0 / vec2(textureSize(image, 0))).rgb;
		vec4 kinds = most(COLOR, photo);
		vec3 first = texture(slopes, vec3(at * OFTEN, kinds.x)).rgb;
		vec3 second = texture(slopes, vec3(at * OFTEN, kinds.z)).rgb;
		// What sticks out hides what does not.
		vec2 shares = kinds.yw * kinds.yw * (vec2(first.b, second.b) + 0.15);
		float share = shares.y / max(shares.x + shares.y, 0.001);
		float roughness = mix(ROUGH[int(kinds.x)], ROUGH[int(kinds.z)], share);
		vec3 detail = mix(texture(colours, vec3(at * OFTEN, kinds.x)).rgb, texture(colours, vec3(at * OFTEN, kinds.z)).rgb, share) / USUAL;
		// Once more, larger, turned and blurred: it shows further, and hides how the first one repeats.
		detail *= mix(vec3(1.0), texture(far_colours, vec3(at.yx * SELDOM, kinds.x), 2.5).rgb / USUAL, 0.5);
		ALBEDO = photo * mix(vec3(1.0), detail, shown * roughness);
		vec2 slope = (mix(first.rg, second.rg, share) * 2.0 - 1.0) * shown * roughness;
		NORMAL = normalize(NORMAL + east * slope.x - south * slope.y);
	} else {
		photo = texture(image, UV).rgb;
		ALBEDO = photo;
	}
	// Compared with what is around, some 5 to 30 m wide.
	float around = dot(textureLod(image, UV, 5.0).rgb, vec3(1.0));
	shaded = 1.0 - smoothstep(0.35, 0.8, dot(photo, vec3(1.0)) / max(around, 0.01));
	ALBEDO *= left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * mix(ATTENUATION, 1.0, shaded) * LIGHT_COLOR * sunlight(column) / PI;
}
