shader_type spatial;
render_mode specular_disabled, cull_disabled, fog_disabled;

// Rows of vines close to the camera, on the places where the aerial image shows them. See vines.rs, and tools/vines.py
// for the picture.
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"
#include "res://vine_leaves.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap, repeat_disable;
// How much brighter or darker than usual each leaf is, 0.5 being as usual, and where there are any.
uniform sampler2D leaves : filter_linear_mipmap_anisotropic, repeat_enable;

varying flat vec3 colour;
varying flat vec3 left;
varying flat vec3 added;
varying vec4 column;

void vertex() {
	// INSTANCE_CUSTOM: where it stands on the image, a number of its own from 0 to 1, and its height.
	vec3 photo = textureLod(image, INSTANCE_CUSTOM.xy, 1.0).rgb;
	float own = INSTANCE_CUSTOM.z;
	colour = vine_leaves(photo) * mix(0.88, 1.12, own);
	vec3 foot = MODEL_MATRIX[3].xyz;
	vec3 off = foot - CAMERA_POSITION_WORLD;
	float away = length(off) / VINES_TO;
	// They sink one by one, not all at the same distance.
	VERTEX.y *= 1.0 - smoothstep(VINES_SINK + 0.2 * own, VINES_SINK + 0.15 + 0.2 * own, away);
	column = cloud_column(foot);
	Veil veil = look_through_haze(off);
	left = veil.left;
	added = veil.added;
}

void fragment() {
	vec4 leaf = texture(leaves, UV);
	ALPHA = leaf.a;
	ALPHA_SCISSOR_THRESHOLD = 0.45;
	ALBEDO = colour * leaf.rgb * 2.0 * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
	if (!FRONT_FACING) {
		NORMAL = -NORMAL;
	}
}

void light() {
	// Leaves let some light through, and turn every way.
	float lit = mix(clamp(dot(NORMAL, LIGHT), 0.0, 1.0), 0.45, 0.5);
	DIFFUSE_LIGHT += lit * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
