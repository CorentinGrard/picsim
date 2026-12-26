shader_type spatial;
render_mode specular_disabled, fog_disabled;

#include "res://fog_map.gdshaderinc"

varying float far;
varying float left;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	far = distance(world, CAMERA_POSITION_WORLD);
	left = fog_left(world, far);
}

void fragment() {
	// Lines are one pixel wide at any distance, so they fade instead of getting thinner. They are lit from above.
	ALBEDO = vec3(0.09, 0.10, 0.11);
	NORMAL = normalize((VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz);
	ALPHA = clamp(120.0 / far, 0.0, 0.9) * (1.0 - smoothstep(1000.0, 1800.0, far)) * left;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
