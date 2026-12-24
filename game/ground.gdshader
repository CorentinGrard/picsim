shader_type spatial;

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;

void fragment() {
	ALBEDO = texture(image, UV).rgb;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
