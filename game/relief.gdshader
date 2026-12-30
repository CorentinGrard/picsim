shader_type canvas_item;
// Draws a map from heights: a colour for each height, and slopes lit from the north-west, as on printed maps.

/// Metres above the sea. Where it has coarser levels, one is taken that is as fine as the picture.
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
/// The map has holes, where the height is `NOWHERE`, and ends at its edge. Nothing is drawn there.
uniform bool has_holes = false;
/// Of such a map, how much of each square is hidden under one colour, from 0 to 1. At 1, nothing is drawn there.
uniform sampler2D paler : filter_nearest, repeat_disable;
uniform vec4 elsewhere : source_color;
varying vec2 at;

/// Slopes look so many times steeper than they are.
const float STEEPER = 2.2;
const float NOWHERE = -9000.0;
/// Towards the light: east, south, up. It stands in the north-west, 42° high.
const vec3 SUN = vec3(-0.5255, -0.5255, 0.6691);

void vertex() {
	at = VERTEX;
}

float height(ivec2 p, int level) {
	return texelFetch(heights, clamp(p, ivec2(0), textureSize(heights, level) - 1), level).r;
}

/// The same, or `other` in a hole.
float height_or(ivec2 p, int level, float other) {
	float h = height(p, level);
	return h < NOWHERE ? other : h;
}

/// How much light falls on a point.
float lit(ivec2 p, int level) {
	float h = height(p, level);
	vec2 slope = vec2(height_or(p + ivec2(1, 0), level, h) - height_or(p - ivec2(1, 0), level, h), height_or(p + ivec2(0, 1), level, h) - height_or(p - ivec2(0, 1), level, h)) / (2.0 * metres * float(1 << level));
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
	vec2 part = from + UV * wide;
	float points = fwidth(part.x) * float(textureSize(heights, 0).x);
	int level = clamp(int(floor(log2(max(points, 1.0)) + 0.5)), 0, textureQueryLevels(heights) - 1);
	vec2 p = part * vec2(textureSize(heights, level)) - 0.5;
	ivec2 i = ivec2(floor(p));
	vec2 f = fract(p);
	// The one that this point lies in.
	float here = height(ivec2(floor(p + 0.5)), level);
	vec4 around = vec4(height_or(i, level, here), height_or(i + ivec2(1, 0), level, here), height_or(i + ivec2(0, 1), level, here), height_or(i + ivec2(1, 1), level, here));
	float h = mix(mix(around.x, around.y, f.x), mix(around.z, around.w, f.x), f.y);
	float lit = mix(mix(lit(i, level), lit(i + ivec2(1, 0), level), f.x), mix(lit(i + ivec2(0, 1), level), lit(i + ivec2(1, 1), level), f.x), f.y);
	vec3 land = tint(h) * mix(0.62, 1.28, lit);
	vec4 wet = 1.0 - step(0.6, around);
	COLOR.rgb = mix(land, sea.rgb, smoothstep(0.4, 0.6, mix(mix(wet.x, wet.y, f.x), mix(wet.z, wet.w, f.x), f.y)));
	vec2 middle = at - room * 0.5;
	float corner = middle.x < 0.0 ? (middle.y < 0.0 ? corners.x : corners.w) : (middle.y < 0.0 ? corners.y : corners.z);
	vec2 past = abs(middle) - room * 0.5 + corner;
	float outside = length(max(past, 0.0)) + min(max(past.x, past.y), 0.0) - corner;
	COLOR.a = clamp(0.5 - outside / max(fwidth(at.x), 0.001), 0.0, 1.0);
	if (has_holes) {
		float pale = texture(paler, part).r;
		COLOR.rgb = mix(COLOR.rgb, elsewhere.rgb, pale);
		if (here < NOWHERE || pale > 0.99 || part != clamp(part, vec2(0.0), vec2(1.0))) {
			COLOR.a = 0.0;
		}
	}
}
