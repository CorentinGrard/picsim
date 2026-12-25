shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, fog_disabled, shadows_disabled;
// Draws each thread of wind as a ribbon that faces the eye. See threads.rs for what the textures hold.

uniform sampler2D heads : filter_nearest, repeat_disable;
uniform sampler2D trails : filter_nearest, repeat_disable;
uniform int latest;
uniform float age;
/// Width of a thread, for each metre between it and the eye.
uniform float line = 0.0012;

const float EARTH = 6371000.0;
/// Air that rises or sinks this fast, in m/s, has the full colour.
const float STRONG = 3.0;
/// Threads this close, in metres, would only be in the way.
const vec2 NEAR = vec2(15.0, 60.0);
const vec2 FAR = vec2(2000.0, 3000.0);

varying float shown;
varying vec3 tint;
varying float across;

vec4 made(int thread, int back) {
	int points = textureSize(trails, 0).x;
	return texelFetch(trails, ivec2((latest - back + points) % points, thread), 0);
}

/// A point of the thread, counted from its moving end, then how fast the air rises there.
vec4 point(int thread, int i) {
	int last = textureSize(trails, 0).x;
	if (i <= 0) {
		return texelFetch(heads, ivec2(0, thread), 0);
	}
	if (i >= last) {
		// The end follows as smoothly as the start goes on.
		return mix(made(thread, last - 1), made(thread, last - 2), age);
	}
	return made(thread, i - 1);
}

void vertex() {
	int i = int(VERTEX.x);
	int last = textureSize(trails, 0).x;
	vec4 here = point(INSTANCE_ID, i);
	vec3 along = point(INSTANCE_ID, max(i - 1, 0)).xyz - point(INSTANCE_ID, min(i + 1, last)).xyz;
	// The earth is round.
	here.y -= dot(here.xz, here.xz) / (2.0 * EARTH);
	vec3 eye = (inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz;
	vec3 away = here.xyz - eye;
	float far = length(away);
	vec3 side = cross(along, away);
	float wide = length(side);
	side = wide > 1e-4 ? side / wide : vec3(0.0);

	float back = clamp((float(i) - 1.0 + age) / (float(last) - 1.0), 0.0, 1.0);
	// Pointed at both ends, and widest near the moving one.
	float body = smoothstep(0.0, 0.10, back + 0.01) * pow(1.0 - back, 0.7);
	VERTEX = here.xyz + side * VERTEX.y * line * far * (0.35 + 0.75 * body);
	across = float(VERTEX_ID % 2) * 2.0 - 1.0;

	float climb = here.w / STRONG;
	vec3 calm = vec3(0.92, 0.97, 1.0);
	tint = climb > 0.0 ? mix(calm, vec3(1.0, 0.16, 0.03), smoothstep(0.08, 1.0, climb))
			: mix(calm, vec3(0.05, 0.25, 1.0), smoothstep(0.08, 1.0, -climb));
	float strength = 0.42 + 0.58 * min(abs(climb), 1.0);
	shown = texelFetch(heads, ivec2(1, INSTANCE_ID), 0).x * body * strength
			* smoothstep(NEAR.x, NEAR.y, far) * (1.0 - smoothstep(FAR.x, FAR.y, far));
}

void fragment() {
	ALBEDO = tint;
	ALPHA = shown * (1.0 - across * across * 0.6);
}
