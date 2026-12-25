shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, depth_test_disabled, fog_disabled, shadows_disabled, blend_premul_alpha;
// Puts the clouds drawn by clouds.gdshader in front of the sky and of what is behind them.
//
// There is one picture of the clouds, even for the two eyes of a headset: seen from 6 cm apart, clouds look the
// same. So each pixel looks for its own direction in the picture.

#include "res://haze.gdshaderinc"

uniform sampler2D scene_depth : hint_depth_texture, repeat_disable, filter_nearest;
uniform sampler2D clouds : repeat_disable, filter_linear;
uniform vec3 sunshine = vec3(1.0);
uniform vec3 skylight = vec3(0.4);
/// Right, up and back of the camera for which the clouds were drawn, and half the size of its view at one metre.
uniform mat3 axes = mat3(1.0);
uniform vec2 lens = vec2(1.0);
/// Light stopped per metre where the camera is.
uniform float here = 0.0;

/// Sunlit clouds are brighter than a screen. This keeps the shape of their brightest parts.
vec3 softened(vec3 light) {
	const float FULL = 0.75;
	float most = max(max(light.r, light.g), max(light.b, 1e-6));
	return most < FULL ? light : light / most * (1.0 - (1.0 - FULL) * exp((FULL - most) / (1.0 - FULL)));
}

void vertex() {
	// Covers the screen, whatever the camera does.
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	// Mixes each pixel with its neighbours: the rays start at uneven distances, which would show as dots.
	vec4 end = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, 0.0, 1.0);
	vec3 towards = mat3(INV_VIEW_MATRIX) * (end.xyz / end.w);
	vec3 ray = towards * axes;
	vec2 at = vec2(0.5) + 0.5 * vec2(ray.x, -ray.y) / (-ray.z * lens);
	vec2 off = 0.5 / vec2(textureSize(clouds, 0));
	vec4 c = 0.25 * (texture(clouds, at + off) + texture(clouds, at - off)
			+ texture(clouds, at + vec2(off.x, -off.y)) + texture(clouds, at - vec2(off.x, -off.y)));
	float hidden = 1.0 - c.a;
	if (hidden < 0.002) {
		discard;
	}
	float far = c.b / hidden * 1000.0;
	float depth = texture(scene_depth, SCREEN_UV).r;
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, depth, 1.0);
	// The sky has no depth: clouds may be further than the furthest thing that can be drawn.
	float seen = depth > 0.0 && behind.w > 0.0 ? length(behind.xyz) / behind.w : 1e9;
	// In front of the cloud there is only the mist the camera is in, if any.
	float share = seen < far ? min((1.0 - exp(-here * seen)) / hidden, 1.0) : 1.0;
	vec3 colour = sunshine * c.r + skylight * c.g;
	Veil veil = look_through_haze(normalize(towards) * far);
	colour = softened((colour * veil.left + veil.added * hidden) / hidden) * hidden;
	ALBEDO = colour * share;
	ALPHA = hidden * share;
}
