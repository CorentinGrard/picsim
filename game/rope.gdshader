shader_type spatial;
render_mode cull_disabled, shadows_disabled, specular_disabled;
// A cable as a ribbon that faces the eye. It never gets thinner than a line on the screen, but fades instead.

#include "res://fog_map.gdshaderinc"

uniform vec3 points[24];
uniform int count = 0;
uniform vec3 colour : source_color = vec3(0.09, 0.10, 0.11);
/// Metres.
uniform float thick = 0.006;
/// Width of a line on the screen, for each metre between it and the eye.
uniform float line = 0.0010;

varying float part;

void vertex() {
	int i = min(int(VERTEX.x), count - 1);
	vec3 here = points[i];
	vec3 along = points[min(i + 1, count - 1)] - points[max(i - 1, 0)];
	vec3 away = here - CAMERA_POSITION_WORLD;
	float least = line * length(away);
	float wide = max(thick, least);
	vec3 side = cross(along, away);
	side = length(side) > 1e-6 ? normalize(side) : vec3(0.0);
	part = clamp(thick / least * 3.0, 0.25, 1.0) * fog_left(here, length(away));
	// The points are already in the world.
	VERTEX = (inverse(MODEL_MATRIX) * vec4(here + side * VERTEX.y * wide * 0.5, 1.0)).xyz;
	NORMAL = normalize(cross(side, along) + vec3(0.0, 1e-4, 0.0));
}

void fragment() {
	ALBEDO = colour;
	ROUGHNESS = 1.0;
	ALPHA = part;
}
