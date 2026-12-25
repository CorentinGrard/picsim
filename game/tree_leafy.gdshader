shader_type spatial;
render_mode specular_disabled, cull_disabled, fog_disabled;

#include "res://tree.gdshaderinc"

uniform sampler2D leaves : filter_linear_mipmap, repeat_disable;

varying flat vec3 colour;
varying vec3 outwards;

void vertex() {
	float size = size_now(MODEL_MATRIX, CAMERA_POSITION_WORLD, COLOR.a, true);
	outwards = normalize((MODELVIEW_MATRIX * vec4(stretched_normal(MODEL_MATRIX, NORMAL), 0.0)).xyz);
	colour = leaf_colour(COLOR);
	column = cloud_column(MODEL_MATRIX[3].xyz);
	Veil veil = look_through_haze(MODEL_MATRIX[3].xyz - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
	VERTEX *= size;
}

void fragment() {
	// UV2: bark or leaves, then how deep in the shade of the crown.
	bool bark = UV2.x > 0.5;
	vec4 clump = texture(leaves, UV);
	ALBEDO = bark ? vec3(0.10, 0.08, 0.06) : colour * UV2.y * clump.r * 1.9;
	ALBEDO *= left;
	EMISSION = added;
	// Both sides of a leaf are lit like the crown around it.
	NORMAL = outwards;
	ALPHA = bark ? 1.0 : clump.a;
	ALPHA_SCISSOR_THRESHOLD = 0.4;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
