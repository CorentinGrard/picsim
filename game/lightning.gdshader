shader_type spatial;
render_mode unshaded, blend_add, cull_disabled, depth_draw_never, skip_vertex_transform, shadows_disabled;
// Channels of lightning: ribbons that face whoever looks, never thinner than a line on the screen.

/// How bright it is now.
uniform float bright = 1.0;
/// How far one sees in the haze, metres.
uniform float visibility = 50000.0;

/// Half the width of the glow around a channel, metres. The channel itself is only centimetres wide.
const float GLOW = 8.0;

varying float light;

void vertex() {
	VERTEX = (MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz;
	vec3 along = mat3(MODELVIEW_MATRIX) * NORMAL;
	float far = length(VERTEX);
	float pixel = 2.0 * far / (PROJECTION_MATRIX[1][1] * VIEWPORT_SIZE.y);
	vec3 aside = cross(VERTEX / far, along);
	VERTEX += aside / max(length(aside), 0.05) * UV.x * max(GLOW, 2.5 * pixel);
	light = COLOR.a * exp(-3.9 * far / visibility);
}

void fragment() {
	float away = abs(UV.x);
	float shape = exp(-away * away * 60.0) + 0.04 * (1.0 - away) * (1.0 - away);
	ALBEDO = vec3(0.86, 0.89, 1.0) * 16.0 * bright * light * shape;
}
