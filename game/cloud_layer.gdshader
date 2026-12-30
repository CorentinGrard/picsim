shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, depth_test_disabled, fog_disabled, shadows_disabled, blend_premul_alpha;
// Puts the clouds drawn by clouds.gdshader in front of the sky and of what is behind them.
//
// There is one picture of the clouds, even for the two eyes of a headset: seen from 6 cm apart, clouds look the
// same. So each pixel looks for its own direction in the picture.

#include "res://haze.gdshaderinc"
#include "res://fog.gdshaderinc"
#include "res://cloud_shade.gdshaderinc"
#include "res://cloud_distance.gdshaderinc"

uniform sampler2D scene_depth : hint_depth_texture, repeat_disable, filter_nearest;
uniform sampler2D clouds : repeat_disable, filter_linear;
/// Fog and low cloud, see low_clouds.gdshader.
uniform sampler2D low_clouds : repeat_disable, filter_linear;
/// Sunlight at sea level and at heights each `SHINE_STEP` above the last.
uniform vec3 sunshine[6];
const float SHINE_STEP = 2500.0;
/// Under a grey sky, eyes adapt: fog and clouds look brighter by this much.
uniform float fog_adapts = 1.0;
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

/// Where something stands in fog, each point of the screen follows its own light, with longer steps than the picture.
const float COARSER = 2.0;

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

/// Whether something stands in fog or cloud at a point so far on the way of a `ray`: the picture does not know about it.
bool stands_in_fog(vec3 ray, float far) {
	if (fog_heights.z <= 0.0 || far > 1e8) {
		return false;
	}
	float height = fog_height(far, dot(ray, haze_up.xyz));
	vec4 bank = textureLod(fog_map, fog_eye.xy + vec2(dot(ray, fog_east), dot(ray, fog_north)) * fog_eye.z * far, 0.0);
	return bank.b > 1e-6 && height > bank.r - FOG_WAVES && height < bank.g + FOG_WAVES;
}

/// What the picture of fog and low cloud shows there.
Fog pictured_fog(vec2 at) {
	if (fog_heights.z <= 0.0) {
		return Fog(vec2(0.0), 1.0, 0.0);
	}
	vec4 c = textureLod(low_clouds, at, 0.0);
	return Fog(c.rg, c.a, cloud_distance(c.b / max(1.0 - c.a, 1e-4)));
}

/// A part of it. All the parts, one behind the other, let through what the whole does.
Fog some_fog(Fog fog, float part) {
	float left = pow(max(fog.left, 1e-4), part);
	return Fog(fog.light * (1.0 - left) / max(1.0 - fog.left, 1e-4), left, fog.far);
}

/// Sunlight on fog so far on the way of a `ray` from the `eye`, below storms and layers of cloud.
vec3 fog_shine(vec3 eye, vec3 ray, float far) {
	vec3 place = eye + ray * far;
	// Storms have a map of the light at sea level: where does this light get there?
	vec3 down = haze_to_sun * max(fog_height(far, dot(ray, haze_up.xyz)), 0.0) / max(dot(haze_to_sun, haze_up.xyz), 0.1);
	return shine(ray, far) * layer_all(place) * storm_light(place - down);
}

/// What is behind it seen through some fog from the `eye`: `behind` holds light and the part that is let through.
vec4 fogged(vec4 behind, vec3 eye, vec3 ray, Fog fog) {
	float hidden = 1.0 - fog.left;
	if (hidden < 0.002) {
		return behind;
	}
	Veil veil = look_through_haze(ray * fog.far);
	vec3 lit = (fog_shine(eye, ray, fog.far) * fog.light.x + skylight * fog.light.y) * fog_adapts;
	vec3 light = softened((lit * veil.left + veil.added * hidden) / hidden) * hidden;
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
	Fog low = pictured_fog(at);
	// If there is none, or if it already hides everything, it does not matter what stands in it.
	bool in_fog = low.left < 0.998 && (low.left > 0.02 || low.far > 0.5 * seen) && stands_in_fog(straight, seen);
	if (!in_fog) {
		// All of it is before or behind.
		low = some_fog(low, 1.0 - smoothstep(0.97, 1.03, low.far / seen));
	}
	if (hidden < 0.002) {
		if (in_fog) {
			low = through_fog(straight, 0.0, seen, COARSER);
		}
		vec4 all = fogged(vec4(0.0, 0.0, 0.0, 1.0), CAMERA_POSITION_WORLD, straight, low);
		if (all.a > 0.998) {
			discard;
		}
		ALBEDO = all.rgb;
		ALPHA = 1.0 - all.a;
	} else {
		float far = cloud_distance(c.b / hidden);
		// In front of the cloud there is only the mist the camera is in, if any.
		float share = mix(min((1.0 - exp(-mist * seen)) / hidden, 1.0), 1.0, cloud_before(seen, far));
		// Below a sheet of low cloud, less light gets there, but eyes are used to that.
		vec3 lights = fog_lights(CAMERA_POSITION_WORLD + straight * far);
		float sunny = c.r * lights.x + c.g * lights.y * max(dot(haze_to_sun, haze_up.xyz), 0.0);
		vec3 colour = (shine(straight, far) * sunny + skylight * c.g * lights.z) * fog_adapts;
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
		// On a flat way, a sheet is spread over a long part of it.
		float spread = clamp(0.01 / max(abs(dot(straight, haze_up.xyz)), 0.01), 0.05, 0.5);
		float further = smoothstep(1.0 - spread, 1.0 + spread, low.far / far);
		if (seen > far) {
			all = fogged(all, CAMERA_POSITION_WORLD, straight, in_fog ? through_fog(straight, far, seen, COARSER) : some_fog(low, further));
		}
		all = vec4(all.rgb * (1.0 - hidden * share) + colour * share, all.a * (1.0 - hidden * share));
		all = fogged(all, CAMERA_POSITION_WORLD, straight, in_fog ? through_fog(straight, 0.0, min(far, seen), COARSER) : some_fog(low, seen > far ? 1.0 - further : 1.0));
		ALBEDO = all.rgb;
		ALPHA = 1.0 - all.a;
	}
}
