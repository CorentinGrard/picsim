shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;
// The path of a flight as a ribbon that faces the eye: red where it climbed, blue where it sank.
// NORMAL holds the way the glider went, UV.x the time in seconds, UV.y the side.

/// Time that is shown.
uniform float now = 0.0;
/// Width, for each metre between it and the eye.
uniform float line = 0.0018;

varying float across;
varying float shown;

void vertex() {
	vec3 eye = (inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz;
	vec3 away = VERTEX - eye;
	float far = length(away);
	vec3 side = cross(NORMAL, away);
	side = length(side) > 1e-4 ? normalize(side) : vec3(0.0);
	across = UV.y;
	// What is still to come is fainter, and the last seconds would be in the way of the glider.
	float behind = now - UV.x;
	shown = (behind < 0.0 ? 0.22 : 0.85) * smoothstep(1.0, 4.0, abs(behind)) * smoothstep(5.0, 40.0, far) * (1.0 - smoothstep(20000.0, 60000.0, far));
	VERTEX += side * UV.y * line * far;
}

void fragment() {
	ALBEDO = COLOR.rgb;
	ALPHA = shown * (1.0 - across * across * 0.5);
}
