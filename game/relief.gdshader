shader_type canvas_item;
// Draws a map from heights: a colour for each height, and slopes lit from the north-west, as on printed maps.

/// Metres above the sea.
uniform sampler2D heights : filter_nearest, repeat_disable;
/// Part of the map that is shown: its corner, and its size.
uniform vec2 from = vec2(0.0);
uniform vec2 wide = vec2(1.0);
/// Width of a point of the map on the ground, metres.
uniform float metres = 40.0;
uniform vec4 stops[5] : source_color;
uniform float levels[5];
uniform vec4 sea : source_color;
uniform vec2 room = vec2(100.0);
uniform vec4 corners = vec4(0.0);
varying vec2 at;

/// Slopes look so many times steeper than they are.
const float STEEPER = 2.2;
/// Towards the light: east, south, up. It stands in the north-west, 42° high.
const vec3 SUN = vec3(-0.5255, -0.5255, 0.6691);

void vertex() {
	at = VERTEX;
}

float height(ivec2 p) {
	return texelFetch(heights, clamp(p, ivec2(0), textureSize(heights, 0) - 1), 0).r;
}

/// How much light falls on a point.
float lit(ivec2 p) {
	vec2 slope = vec2(height(p + ivec2(1, 0)) - height(p - ivec2(1, 0)), height(p + ivec2(0, 1)) - height(p - ivec2(0, 1))) / (2.0 * metres);
	return clamp(dot(normalize(vec3(-STEEPER * slope, 1.0)), SUN), 0.0, 1.0);
}

vec3 tint(float h) {
	vec3 colour = stops[0].rgb;
	for (int i = 1; i < 5; i++) {
		colour = mix(colour, stops[i].rgb, clamp((h - levels[i - 1]) / (levels[i] - levels[i - 1]), 0.0, 1.0));
	}
	return colour;
}

void fragment() {
	vec2 p = (from + UV * wide) * vec2(textureSize(heights, 0)) - 0.5;
	ivec2 i = ivec2(floor(p));
	vec2 f = fract(p);
	vec4 around = vec4(height(i), height(i + ivec2(1, 0)), height(i + ivec2(0, 1)), height(i + ivec2(1, 1)));
	float h = mix(mix(around.x, around.y, f.x), mix(around.z, around.w, f.x), f.y);
	float lit = mix(mix(lit(i), lit(i + ivec2(1, 0)), f.x), mix(lit(i + ivec2(0, 1)), lit(i + ivec2(1, 1)), f.x), f.y);
	vec3 land = tint(h) * mix(0.62, 1.28, lit);
	vec4 wet = 1.0 - step(0.6, around);
	COLOR.rgb = mix(land, sea.rgb, smoothstep(0.4, 0.6, mix(mix(wet.x, wet.y, f.x), mix(wet.z, wet.w, f.x), f.y)));
	vec2 middle = at - room * 0.5;
	float corner = middle.x < 0.0 ? (middle.y < 0.0 ? corners.x : corners.w) : (middle.y < 0.0 ? corners.y : corners.z);
	vec2 past = abs(middle) - room * 0.5 + corner;
	float outside = length(max(past, 0.0)) + min(max(past.x, past.y), 0.0) - corner;
	COLOR.a = clamp(0.5 - outside / max(fwidth(at.x), 0.001), 0.0, 1.0);
}
