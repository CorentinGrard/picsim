shader_type spatial;
render_mode specular_disabled, fog_disabled;

#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;

varying vec2 column;
varying vec3 left;
varying vec3 added;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
}

void fragment() {
	ALBEDO = texture(image, UV).rgb;
	ALBEDO *= left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
