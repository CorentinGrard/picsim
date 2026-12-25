shader_type spatial;
render_mode specular_disabled, fog_disabled;

#include "res://tree.gdshaderinc"

uniform sampler2D grain : filter_linear_mipmap, repeat_enable;

varying vec3 inside;
varying float number;
varying flat vec3 colour;

void vertex() {
	number = fract(COLOR.a);
	int outline = int(COLOR.a);
	float size = size_now(MODEL_MATRIX, CAMERA_POSITION_WORLD, number, false);
	if (size > 0.0) {
		VERTEX = shaped(VERTEX, outline);
		float turned = number * 40.0;
		// No two crowns alike.
		float bump = 1.0 + 0.16 * sin(3.0 * atan(VERTEX.z, VERTEX.x) + turned) + 0.1 * sin(9.0 * VERTEX.y + turned * 1.7);
		inside = VERTEX;
		NORMAL = stretched_normal(MODEL_MATRIX, shaped_normal(NORMAL, outline));
		colour = leaf_colour(COLOR.rgb, number);
		column = cloud_column(MODEL_MATRIX[3].xyz);
		Veil veil = look_through_haze(MODEL_MATRIX[3].xyz - CAMERA_POSITION_WORLD);
		left = veil.left;
		added = veil.added;
		COLOR.r = mix(0.35, 1.0, smoothstep(0.05, 0.85, VERTEX.y));
		VERTEX *= vec3(bump, 1.0, bump) * size;
	} else {
		// Too far, or drawn with leaves. There are so many that working them out takes longer than drawing the others.
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	// Leaves seen from above and from the side, so that they stretch nowhere.
	vec3 p = inside - vec3(0.0, 0.55, 0.0);
	vec2 side = vec2(atan(p.z, p.x) * 0.32, p.y * 0.9);
	float over = smoothstep(0.25, 0.4, p.y);
	float leaves = mix(texture(grain, side + number * 7.0).r, texture(grain, p.xz * 0.36 + number * 5.0).r, over);
	// A ragged edge.
	if (leaves * 0.8 > dot(NORMAL, VIEW) + 0.35) {
		discard;
	}
	ALBEDO = colour * COLOR.r * mix(0.25, 1.9, leaves) * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
