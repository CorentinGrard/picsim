shader_type spatial;
// The yaw string: two threads of wool twisted together, along the points that the simulation gives (see yarn.rs).

render_mode specular_disabled, diffuse_lambert_wrap;

#include "res://yarn.gdshaderinc"

void vertex() {
	vec3 along;
	vec3 middle = curve(UV.y, along);
	vec3 side = normalize(cross(vec3(0.0, 1.0, 0.0), along) + vec3(1e-6, 0.0, 0.0));
	vec3 up = cross(along, side);
	float frayed = smoothstep(1.0 - FRAYED, 1.0, UV.y);
	// The twist comes undone towards the end.
	float loose = max(UV.y - 1.0 + FRAYED, 0.0);
	float turn = TAU * TWISTS * (UV.y - loose) + PI * UV2.x;
	vec3 out_to = cos(turn) * side + sin(turn) * up;
	float a = TAU * UV.x;
	vec3 normal = cos(a) * out_to + sin(a) * cross(along, out_to);
	// Wool is never quite even.
	float uneven = 1.0 + 0.10 * sin(UV.y * 71.0 + 2.0 * UV2.x) + 0.06 * sin(UV.y * 173.0);
	float thick = 0.54 * radius * uneven * (1.0 - 0.55 * frayed);
	VERTEX = middle + out_to * radius * (0.46 + 0.6 * frayed) + normal * thick;
	NORMAL = normal;
}

void fragment() {
	// Fibres that run slantwise along each thread, until they are too small to see.
	float fibres = 9.0 * UV.x + 120.0 * UV.y;
	float shown = 1.0 - smoothstep(0.25, 0.6, fwidth(fibres));
	float fibre = mix(0.5, abs(fract(fibres) - 0.5) * 2.0, shown);
	ALBEDO = colour * mix(0.75, 1.1, fibre);
	ROUGHNESS = 1.0;
	// A little light comes through.
	BACKLIGHT = colour * 0.3;
}
