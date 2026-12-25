shader_type spatial;
// Loose fibres around the yaw string, as a thin sleeve. They hide its edge, which is never sharp on real wool.

render_mode specular_disabled, diffuse_lambert_wrap, depth_draw_never;

#include "res://yarn.gdshaderinc"

void vertex() {
	vec3 along;
	vec3 middle = curve(UV.y, along);
	vec3 side = normalize(cross(vec3(0.0, 1.0, 0.0), along) + vec3(1e-6, 0.0, 0.0));
	vec3 up = cross(along, side);
	float a = TAU * UV.x;
	float frayed = smoothstep(1.0 - FRAYED, 1.0, UV.y);
	NORMAL = cos(a) * side + sin(a) * up;
	VERTEX = middle + NORMAL * radius * (1.75 + 0.5 * frayed + 0.15 * sin(UV.y * 90.0 + 2.0 * a));
}

// Thin lines around whole values of `x`, that become an even veil when they are too small to see.
float hairs(float x) {
	float soft = fwidth(x);
	return mix(1.0 - smoothstep(0.05, 0.05 + max(soft, 0.12), abs(fract(x) - 0.5)), 0.2, smoothstep(0.2, 0.6, soft));
}

void fragment() {
	float bent = 1.3 * sin(UV.y * 57.0) + 0.8 * sin(UV.y * 131.0 + TAU * UV.x);
	float some = hairs(5.0 * UV.x + 46.0 * UV.y + bent) + hairs(4.0 * UV.x - 61.0 * UV.y - bent);
	ALBEDO = colour * 1.1 + vec3(0.03);
	ROUGHNESS = 1.0;
	BACKLIGHT = colour * 0.6;
	// Hardly any at the edge of the sleeve, where the line of sight barely crosses it.
	ALPHA = clamp(some, 0.0, 1.0) * 0.75 * pow(clamp(dot(normalize(NORMAL), VIEW), 0.0, 1.0), 0.8);
}
