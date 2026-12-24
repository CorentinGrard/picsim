shader_type spatial;
render_mode specular_disabled;

#include "res://cloud_shade.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;

varying vec2 column;

void vertex() {
	column = cloud_column((MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz);
}

void fragment() {
	ALBEDO = texture(image, UV).rgb;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
