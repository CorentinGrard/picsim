// What the ground has in common close to the camera (ground_close.gdshader) and further away (ground.gdshader).
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// How far things cast shadows, metres.
global uniform float shadows_to;

varying vec2 column;
varying vec3 left;
varying vec3 added;
// How much of the sun the image shows as missing already: the shadows of the day it was taken.
varying float shaded;

float shaded_already(vec2 uv, vec3 photo, float away) {
	if (away > shadows_to) {
		return 0.0;
	}
	// Compared with what is around, some 5 to 30 m wide.
	float around = dot(textureLod(image, uv, 5.0).rgb, vec3(1.0));
	return 1.0 - smoothstep(0.35, 0.8, dot(photo, vec3(1.0)) / max(around, 0.01));
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * mix(ATTENUATION, 1.0, shaded) * LIGHT_COLOR * sunlight(column) / PI;
}
