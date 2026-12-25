shader_type spatial;
render_mode specular_disabled, cull_disabled, fog_disabled;

#include "res://tree.gdshaderinc"

uniform sampler2D leaves : filter_linear_mipmap, repeat_disable;
uniform sampler2D needles : filter_linear_mipmap, repeat_disable;

varying flat vec3 colour;
varying flat int outline;
varying vec3 outwards;

void vertex() {
	float number = fract(COLOR.a);
	outline = int(COLOR.a);
	float size = size_now(MODEL_MATRIX, CAMERA_POSITION_WORLD, number, true);
	if (size > 0.0) {
		// UV2.x: bark, which stands straight whatever the outline.
		if (UV2.x < 0.5) {
			VERTEX = shaped(VERTEX, outline);
			NORMAL = shaped_normal(NORMAL, outline);
		}
		outwards = normalize((MODELVIEW_MATRIX * vec4(stretched_normal(MODEL_MATRIX, NORMAL), 0.0)).xyz);
		colour = leaf_colour(COLOR.rgb, number);
		column = cloud_column(MODEL_MATRIX[3].xyz);
		Veil veil = look_through_haze(MODEL_MATRIX[3].xyz - CAMERA_POSITION_WORLD);
		left = veil.left;
		added = veil.added;
		VERTEX *= size;
	} else {
		// Too far for leaves: see tree_simple.gdshader.
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	// UV2: bark or leaves, then how deep in the shade of the crown.
	bool bark = UV2.x > 0.5;
	vec4 clump = outline == CUSHION || outline == CONE ? texture(needles, UV) : texture(leaves, UV);
	ALBEDO = bark ? vec3(0.055, 0.047, 0.04) : colour * UV2.y * clump.r * 1.9;
	ALBEDO *= left;
	EMISSION = added;
	// Both sides of a leaf are lit like the crown around it.
	NORMAL = outwards;
	ALPHA = bark ? 1.0 : clump.a;
	ALPHA_SCISSOR_THRESHOLD = 0.4;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
