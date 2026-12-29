shader_type spatial;
render_mode unshaded, cull_front, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha;
// The canopy, seen from the seat: what is behind the pilot, the pilot's own shirt and the far side of the sky come back from it,
// weakly, and fine scratches from years of cleaning light up around the sun.
#include "res://around.gdshaderinc"

const float STRAIGHT = 0.075;
/// Lower edge of the canopy: its height at its front end, at its rear end, and where these are along the hull, metres.
uniform vec4 sill = vec4(0.1, 0.1, -2.0, 0.0);
/// Where the eyes are, and light sent back by what is around the seat, for each of three parts: shirt, lining, light seats.
uniform vec3 eyes = vec3(0.0, 0.4, -1.0);
uniform vec3 shirt : source_color = vec3(0.75, 0.77, 0.80);
uniform vec3 lining : source_color = vec3(0.30, 0.30, 0.31);
/// How worn the canopy is, from 0 to 1.
uniform float worn = 0.5;

varying vec3 place;
varying vec3 at_world;

void vertex() {
	place = VERTEX;
	at_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

vec4 chance(vec2 cell) {
	vec4 p = fract(cell.xyxy * vec4(0.1031, 0.1030, 0.0973, 0.1099));
	p += dot(p, p.wzxy + 33.33);
	return fract((p.xxyz + p.yzzw) * p.zywx);
}

/// Light on fine lines in the glass, that only shows where they run across the way to the sun.
float scratches(vec2 at, vec2 to_sun, float wide) {
	vec2 p = at / wide;
	vec2 cell = floor(p);
	vec4 r = chance(cell);
	float turn = r.x * 3.14159;
	vec2 along = vec2(cos(turn), sin(turn));
	vec2 away = p - cell - 0.5 - 0.4 * (r.yz - 0.5);
	// A little round, as a cloth moves.
	float off = dot(away, vec2(-along.y, along.x)) + (r.w - 0.5) * 0.5 * dot(away, along) * dot(away, along);
	float pixel = max(fwidth(p.x) + fwidth(p.y), 0.004);
	float there = smoothstep(pixel, 0.0, abs(off)) * smoothstep(0.5, 0.3, length(p - cell - 0.5));
	float across = 1.0 - abs(dot(along, to_sun));
	return there * smoothstep(0.80, 1.0, across) * min(0.012 / pixel, 1.0);
}

void fragment() {
	mat3 turned = mat3(MODEL_MATRIX);
	vec3 ray = normalize(at_world - CAMERA_POSITION_WORLD);
	vec3 facing = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	facing = dot(facing, ray) > 0.0 ? -facing : facing;
	float back = mirrors(-dot(ray, facing), STRAIGHT);
	vec3 bounced = reflect(ray, facing);
	// The same in the glider's own directions.
	vec3 inside = bounced * turned;
	float along_sill = clamp((place.z - sill.z) / max(sill.w - sill.z, 0.01), 0.0, 1.0);
	float edge = mix(sill.x, sill.y, along_sill);
	vec3 seen = world_seen(at_world, bounced, 0.0);
	float falls = (edge - place.y) / min(inside.y, -0.001);
	vec3 hit = place + inside * falls;
	float within = inside.y < 0.0 ? smoothstep(0.02, -0.02, hit.z - sill.w) * smoothstep(-0.02, 0.02, hit.z - sill.z) : 0.0;
	if (within > 0.0) {
		vec3 light = glider_around * 0.55 + glider_sunlight * 0.5 * max(dot(haze_to_sun, turned * vec3(0.0, 1.0, 0.0)), 0.0);
		vec2 from_body = (hit.xz - vec2(eyes.x, eyes.z + 0.02)) / vec2(0.21, 0.24);
		vec2 from_legs = (hit.xz - vec2(eyes.x, eyes.z - 0.52)) / vec2(0.24, 0.42);
		vec3 what = lining * 0.35;
		what = mix(what, shirt * vec3(0.22, 0.25, 0.34), 0.7 * smoothstep(1.2, 0.7, length(from_legs)));
		what = mix(what, shirt, smoothstep(1.15, 0.75, length(from_body)));
		seen = mix(seen, what * light, within);
	}
	vec3 shown = seen * back * 1.4;
	// Towards the sun, all that is on the glass lights up.
	float near_sun = dot(ray, haze_to_sun);
	if (near_sun > 0.55) {
		vec2 at = vec2(place.z, atan(place.x, max(place.y - edge, 0.02)) * 0.34);
		vec3 aside = (haze_to_sun - ray * near_sun) * turned;
		vec2 to_sun = normalize(vec2(aside.z, aside.x) + vec2(1e-4));
		float glow = pow(max((near_sun - 0.55) / 0.45, 0.0), 6.0);
		float lines = scratches(at, to_sun, 0.011) + 0.8 * scratches(at + 3.7, to_sun, 0.019) + 0.7 * scratches(at * vec2(1.1, 0.93) + 9.1, to_sun, 0.034);
		shown += glider_sunlight * worn * (0.05 * glow + 0.45 * lines * glow + 0.05 * pow(max(near_sun, 0.0), 200.0));
	}
	ALBEDO = shown;
	ALPHA = clamp(back + 0.015, 0.0, 1.0);
}
