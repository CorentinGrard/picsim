shader_type spatial;
render_mode specular_disabled, fog_disabled;

// The ground as photographed. Close to the camera, ground_close.gdshader adds what is too small for the image: it has to
// give the same as this one at the end of its reach.
#include "res://ground.gdshaderinc"

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
}

void fragment() {
	vec3 photo = texture(image, UV).rgb;
	shaded = shaded_already(UV, photo, length(VERTEX));
	ALBEDO = photo * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
