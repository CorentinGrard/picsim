shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, depth_test_disabled, fog_disabled, shadows_disabled, blend_premul_alpha;
// Puts the clouds drawn by clouds.gdshader in front of the sky and of what is behind them.
//
// There is one picture of the clouds, even for the two eyes of a headset: seen from 6 cm apart, clouds look the
// same. So each pixel looks for its own direction in the picture.

#include "res://haze.gdshaderinc"
#include "res://fog.gdshaderinc"
#include "res://cloud_distance.gdshaderinc"

uniform sampler2D scene_depth : hint_depth_texture, repeat_disable, filter_nearest;
uniform sampler2D clouds : repeat_disable, filter_linear;
/// Sunlight at sea level and at heights each `SHINE_STEP` above the last.
uniform vec3 sunshine[6];
const float SHINE_STEP = 2500.0;
/// Part of it that fog gets below other clouds.
uniform float fog_lit = 1.0;
uniform vec3 skylight = vec3(0.4);
/// Right, up and back of the camera for which the clouds were drawn, and half the size of its view at one metre.
uniform mat3 axes = mat3(1.0);
uniform vec2 lens = vec2(1.0);
/// Light stopped per metre where the camera is.
uniform float mist = 0.0;
/// Whether there is anything in that picture.
uniform bool clouded = true;

/// From so far away on, metres, clouds melt into the sky behind them instead of getting the haze in front of them: over
/// hundreds of kilometres of a round earth, look_through_haze is too simple to give the colour of that sky.
const vec2 MELTS = vec2(40000.0, 160000.0);

/// Sunlight on what is so far on the way of a `ray`.
vec3 shine(vec3 ray, float far) {
	float at = clamp(fog_height(far, dot(ray, haze_up.xyz)) / SHINE_STEP, 0.0, 4.999);
	int below = int(at);
	return mix(sunshine[below], sunshine[below + 1], at - float(below));
}

/// Sunlit clouds are brighter than a screen. This keeps the shape of their brightest parts.
vec3 softened(vec3 light) {
	const float FULL = 0.75;
	float most = max(max(light.r, light.g), max(light.b, 1e-6));
	return most < FULL ? light : light / most * (1.0 - (1.0 - FULL) * exp((FULL - most) / (1.0 - FULL)));
}

/// What is behind it seen through some fog: `behind` holds light and the part that is let through.
vec4 fogged(vec4 behind, vec3 ray, float from, float to) {
	Fog fog = through_fog(ray, from, to, sunshine[0] * fog_lit, skylight);
	float hidden = 1.0 - fog.left;
	if (hidden < 0.002) {
		return behind;
	}
	Veil veil = look_through_haze(ray * fog.far);
	vec3 light = softened((fog.light * veil.left + veil.added * hidden) / hidden) * hidden;
	return vec4(light + behind.rgb * fog.left, behind.a * fog.left);
}

void vertex() {
	// Covers the screen, whatever the camera does.
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	// Mixes each pixel with its neighbours: the rays start at uneven distances, which would show as dots.
	vec4 end = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, 0.0, 1.0);
	vec3 towards = mat3(INV_VIEW_MATRIX) * (end.xyz / end.w);
	vec3 straight = normalize(towards);
	vec3 ray = towards * axes;
	vec2 at = vec2(0.5) + 0.5 * vec2(ray.x, -ray.y) / (-ray.z * lens);
	vec2 off = 0.5 / vec2(textureSize(clouds, 0));
	float depth = texture(scene_depth, SCREEN_UV).r;
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, depth, 1.0);
	// The sky has no depth: clouds may be further than the furthest thing that can be drawn.
	float seen = depth > 0.0 && behind.w > 0.0 ? length(behind.xyz) / behind.w : 1e9;
	vec4 c = 0.25 * (texture(clouds, at + off) + texture(clouds, at - off)
			+ texture(clouds, at + vec2(off.x, -off.y)) + texture(clouds, at - vec2(off.x, -off.y)));
	float hidden = clouded ? 1.0 - c.a : 0.0;
	if (hidden < 0.002) {
		vec4 all = fogged(vec4(0.0, 0.0, 0.0, 1.0), straight, 0.0, seen);
		if (all.a > 0.998) {
			discard;
		}
		ALBEDO = all.rgb;
		ALPHA = 1.0 - all.a;
	} else {
		float far = cloud_distance(c.b / hidden);
		// In front of the cloud there is only the mist the camera is in, if any.
		float share = seen < far ? min((1.0 - exp(-mist * seen)) / hidden, 1.0) : 1.0;
		vec3 colour = shine(straight, far) * c.r + skylight * c.g;
		Veil veil = look_through_haze(straight * far);
		vec3 hazy = softened((colour * veil.left + veil.added * hidden) / hidden) * hidden;
		float melts = smoothstep(MELTS.x, MELTS.y, far);
		if (melts > 0.0) {
			float shows = max(dot(veil.left, vec3(0.2, 0.6, 0.2)), 0.001);
			// The air stops blue light sooner than red, but all colours of the sky behind are let through alike: the rest
			// is made up for by light of the air.
			vec3 air = veil.added / max(vec3(1.0) - veil.left, vec3(0.001));
			vec3 melted = max(colour * veil.left + (vec3(shows) - veil.left) * air * hidden, vec3(0.0));
			melted = softened(melted / (hidden * shows)) * hidden * shows;
			hazy = mix(hazy, melted, melts);
			hidden *= mix(1.0, shows, melts);
		}
		colour = hazy;
		// Fog behind the clouds, them, and fog in front of them.
		vec4 all = vec4(0.0, 0.0, 0.0, 1.0);
		if (seen > far) {
			all = fogged(all, straight, far, seen);
		}
		all = vec4(all.rgb * (1.0 - hidden * share) + colour * share, all.a * (1.0 - hidden * share));
		all = fogged(all, straight, 0.0, min(far, seen));
		ALBEDO = all.rgb;
		ALPHA = 1.0 - all.a;
	}
}
