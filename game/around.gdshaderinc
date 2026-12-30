// What a shiny surface of the glider sees around it: the sky, the clouds of the simulated air, the haze and the ground.
// Without this, paint and glass look like plastic: one knows them by the horizon that they reflect.
#include "res://haze.gdshaderinc"
#include "res://sky_light.gdshaderinc"

global uniform sampler2D sky_picture : filter_linear, repeat_disable;
/// Light of the sun on a surface of the glider that faces it, behind all clouds, and light from everywhere around.
global uniform vec3 glider_sunlight;
global uniform vec3 glider_around;
/// Light that the ground sends up, and how far it is below, metres.
global uniform vec4 glider_ground;
/// How far above the glider the lower side of the cumulus is, metres. 0 without any.
global uniform float glider_ceiling;

global uniform sampler2D cloud_map : filter_linear, repeat_enable;
global uniform vec4 cloud_moved;
global uniform vec2 cloud_origin;
global uniform vec3 cloud_east;
global uniform vec3 cloud_north;
global uniform float cloud_part;
global uniform float cloud_on;

/// The only layer that the camera of seat_mirror.gd sees: its picture has no light in it.
const uint SEAT_MIRROR = 1024u;

/// For the pictures of gliders on the pages, which have no sky of their own: a bright one without a cloud.
uniform bool studio = false;
const vec3 STUDIO_SUN = vec3(0.43, 0.74, 0.51);

vec3 studio_seen(float climb, float blurred) {
	vec3 sky = mix(vec3(0.86, 0.90, 0.95), vec3(0.30, 0.46, 0.72), smoothstep(0.0, 0.8, climb));
	vec3 land = mix(vec3(0.42, 0.44, 0.44), vec3(0.17, 0.18, 0.15), smoothstep(0.0, 0.3, -climb));
	return mix(land, sky, smoothstep(-0.02 - blurred, 0.02 + blurred, climb));
}

/// The way from the eye to what it sees, in the world. In a headset, `CAMERA_POSITION_WORLD` is the middle between both eyes, so
/// with it, anything mirrored would seem to be painted on the surface.
vec3 from_eye(vec3 view, mat4 inverse_view) {
	return -normalize(mat3(inverse_view) * view);
}

/// From a place of the world along a ray. `blurred`: how much, from 0 to 1.
vec3 world_seen(vec3 place_seen_from, vec3 ray, float blurred) {
	float climb = dot(ray, haze_up.xyz);
	if (studio) {
		return studio_seen(ray.y, blurred);
	}
	float dip = sqrt(2.0 * max(haze_up.w, 1.0) / HAZE_EARTH);
	float soft = 0.003 + 0.7 * blurred;
	float open = smoothstep(-soft, soft, climb + dip);
	vec3 seen = vec3(0.0);
	if (open > 0.0) {
		// Blurred, the sky just above the horizon is mixed with what is higher.
		vec3 there = normalize(ray + haze_up.xyz * max(0.6 * blurred - climb, 0.0));
		seen = sky_light(sky_picture, there);
		if (cloud_on > 0.0 && glider_ceiling > 50.0 && climb > 0.01) {
			// Where this ray meets the clouds, as if they were a sheet.
			float far = glider_ceiling / climb;
			vec3 at = place_seen_from + ray * far;
			vec2 on_map = cloud_origin + vec2(dot(at, cloud_east), dot(at, cloud_north));
			float blur = 5.0 * blurred;
			float through = mix(textureLod(cloud_map, on_map + cloud_moved.xy, blur).r, textureLod(cloud_map, on_map + cloud_moved.zw, blur).g, cloud_part);
			// Undersides are grey, the sides that one sees further away are white.
			vec3 lit = glider_around * 0.95 + glider_sunlight * mix(0.42, 0.12, smoothstep(0.1, 0.7, climb));
			float cover = (1.0 - through) * cloud_on * exp(-far / 35000.0);
			seen = mix(seen, lit, clamp(1.15 * cover, 0.0, 0.96));
		}
	}
	if (open < 1.0) {
		float far = min(max(glider_ground.w, 1.0) / max(-climb, 0.004), 120000.0);
		Veil veil = look_through_haze(ray * far);
		seen = mix(glider_ground.rgb * veil.left + veil.added, seen, open);
	}
	return seen;
}

/// Light that a dull surface gets from all of this together, without the sun itself.
vec3 light_around(vec3 facing) {
	if (studio) {
		return mix(vec3(0.25, 0.26, 0.26), vec3(0.47, 0.53, 0.63), 0.5 + 0.5 * facing.y);
	}
	vec3 sky = glider_around * vec3(1.08, 1.12, 1.20);
	// The haze below sends light up too: from high above, the ground is paler and bluer.
	Veil veil = look_through_haze(-haze_up.xyz * 1.6 * max(glider_ground.w, 1.0));
	vec3 below = glider_ground.rgb * veil.left + veil.added;
	// Eyes hardly notice such a tint on something white.
	below = mix(below, vec3(dot(below, vec3(0.3, 0.55, 0.15))), 0.45);
	return mix(below, sky, 0.5 + 0.5 * dot(facing, haze_up.xyz));
}

/// How much of the light a clear or painted surface sends back, for light that arrives at this cosine.
float mirrors(float cosine, float straight_on) {
	float m = clamp(1.0 - cosine, 0.0, 1.0);
	return straight_on + (1.0 - straight_on) * m * m * m * m * m;
}
