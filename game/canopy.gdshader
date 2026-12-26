shader_type spatial;
render_mode specular_disabled, fog_disabled;

// Closed woods from afar, see canopy.rs: one surface over the crowns, in the colours of the aerial image. Closer than
// `woods_from`, each tree is drawn instead.
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"
#include "res://leaves.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// Where the tile is on that image, and its size there.
uniform vec3 image_part = vec3(0.0, 0.0, 1.0);
// Heights of the crowns above the ground, in quarters of a metre out of 255.
uniform sampler2D crowns : filter_linear_mipmap, repeat_disable;
uniform sampler2D grain : filter_linear_mipmap, repeat_enable;
// Of the tile, metres.
uniform float wide = 441.0;
uniform float woods_from;
uniform float trees_to;

const float POINTS = 257.0;

varying vec4 column;
varying vec3 left;
varying vec3 added;
varying vec3 east;
varying vec3 south;
varying float height;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// Far away it sinks into the image of the ground, which has the same colours.
	float sunk = smoothstep(0.8, 1.0, distance(world, CAMERA_POSITION_WORLD) / trees_to);
	VERTEX.y -= sunk * (UV2.x + 1.0);
	height = UV2.x;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
	east = (MODELVIEW_MATRIX * vec4(1.0, 0.0, 0.0, 0.0)).xyz;
	south = (MODELVIEW_MATRIX * vec4(0.0, 0.0, 1.0, 0.0)).xyz;
}

float crown(vec2 uv) {
	return texture(crowns, (uv * (POINTS - 1.0) + 0.5) / POINTS).r * 63.75;
}

void fragment() {
	float leaves = texture(grain, UV * wide / 9.0).r;
	float away = length(VERTEX);
	if (away < woods_from * (0.8 + 0.2 * leaves)) {
		discard;
	}
	// Which way the leaves face, from the crowns around.
	float step_uv = 1.0 / (POINTS - 1.0);
	vec2 rise = vec2(crown(UV + vec2(step_uv, 0.0)) - crown(UV - vec2(step_uv, 0.0)),
			crown(UV + vec2(0.0, step_uv)) - crown(UV - vec2(0.0, step_uv))) / (2.0 * step_uv * wide);
	// The sides of a wood have the colour of the crowns above them, not that of the ground at their foot.
	float side = smoothstep(0.8, 2.5, length(rise));
	vec2 inside = UV + rise / max(length(rise), 0.01) * side * 4.0 / wide;
	vec3 photo = without_ground(texture(image, image_part.xy + clamp(inside, 0.0, 1.0) * image_part.z).rgb);
	// Uneven at the edge, and darker under the crowns.
	float up = crown(UV) / max(crown(inside), 0.5);
	if (up < 0.15 + 0.35 * leaves) {
		discard;
	}
	photo *= mix(1.0, smoothstep(-0.2, 0.9, up), side);
	// Shade makes leaves bluer on the image than they are. The trees close by are corrected in the same way.
	photo *= vec3(1.08, 1.05, 0.9);
	rise *= 0.6;
	NORMAL = normalize(NORMAL - rise.x * normalize(east) - rise.y * normalize(south));
	// Leaves too small for the image.
	float fine = 1.0 - smoothstep(0.3, 1.5, fwidth(UV.x) * wide);
	ALBEDO = photo * mix(1.0, 0.45 + 1.1 * leaves, 0.7 * fine) * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	// The image has the shade of that day already.
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT) * 0.8 + 0.2, 0.0, 1.0) * LIGHT_COLOR * sunlight(column) / PI;
}
