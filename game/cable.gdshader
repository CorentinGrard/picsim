shader_type spatial;
render_mode unshaded;

varying float far;

void vertex() {
	far = distance((MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz, CAMERA_POSITION_WORLD);
}

void fragment() {
	// Lines are one pixel wide at any distance, so they fade instead of getting thinner.
	ALBEDO = vec3(0.09, 0.10, 0.11);
	ALPHA = clamp(120.0 / far, 0.0, 0.9) * (1.0 - smoothstep(1000.0, 1800.0, far));
}
