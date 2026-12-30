shader_type spatial;
render_mode unshaded, cull_front, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha;
// The canopy, seen from the seat: what is behind the pilot, the pilot's own shirt and the far side of the sky come back from it,
// weakly, and fine scratches from years of cleaning light up around the sun.
#include "res://around.gdshaderinc"

const float STRAIGHT = 0.075;
/// What is in the cockpit from straight above, without light, as seat_mirror.gd takes it: how wide that is, how high most of it is,
/// and where it begins and ends aft, metres.
uniform sampler2D seat : source_color, filter_linear, repeat_disable;
uniform vec4 seat_at = vec4(0.96, 0.0, -2.0, 0.0);
/// Behind its front edge, where there is something in all of its width.
uniform float front = -1.84;
/// The pilot's own head is not in that picture: where the eyes are, and its colours.
uniform vec3 eyes = vec3(0.0, 0.4, -1.0);
uniform vec3 bob : source_color = vec3(0.8, 0.8, 0.7);
uniform vec3 face : source_color = vec3(0.7, 0.5, 0.4);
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

/// How much of a ray from this place meets something as round as an egg, half as large as `half_size` says.
float meets(vec3 ray, vec3 middle, vec3 half_size) {
	vec3 from = (place - middle) / half_size;
	vec3 along = ray / half_size;
	float far = max(-dot(from, along) / dot(along, along), 0.0);
	return smoothstep(1.0, 0.92, length(from + along * far));
}

void fragment() {
	mat3 turned = mat3(MODEL_MATRIX);
	// From the middle between both eyes, on purpose: this hollow mirror is so near that each eye would see another picture in it, too
	// far apart to become one. So it lies on the glass for both.
	vec3 ray = normalize(at_world - CAMERA_POSITION_WORLD);
	vec3 facing = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	facing = dot(facing, ray) > 0.0 ? -facing : facing;
	float back = mirrors(-dot(ray, facing), STRAIGHT);
	vec3 bounced = reflect(ray, facing);
	vec3 seen = world_seen(at_world, bounced, 0.0);
	// The same in the glider's own directions.
	vec3 inside = bounced * turned;
	float sun_above = max(dot(haze_to_sun, turned * vec3(0.0, 1.0, 0.0)), 0.0);
	vec3 light = glider_around * 0.75 + glider_sunlight * 0.8 * sun_above;
	if (inside.y < 0.0) {
		// Where this ray meets all that, as if it were flat.
		vec3 hit = place + inside * (max(place.y - seat_at.y, 0.0) / max(-inside.y, 0.001));
		// The front edge shows once, low in front. The outlines of the gliders are too coarse for what else would come back from it.
		hit.z = max(hit.z, mix(seat_at.z, front, smoothstep(0.08, 0.28, place.z - seat_at.z)));
		vec2 at = vec2(hit.x / seat_at.x + 0.5, (hit.z - seat_at.z) / (seat_at.w - seat_at.z));
		if (at.x > 0.0 && at.x < 1.0 && at.y > 0.0 && at.y < 1.0) {
			vec4 there = textureLod(seat, at, 0.0);
			// Its colour is already multiplied by how much is there.
			seen = mix(seen, there.rgb / max(there.a, 0.01) * light, there.a);
		}
	}
	// The head is much nearer to the glass than all the rest.
	seen = mix(seen, face * light * 0.35, meets(inside, eyes + vec3(0.0, -0.035, 0.080), vec3(0.075, 0.115, 0.095)));
	float hat = max(meets(inside, eyes + vec3(0.0, 0.045, 0.085), vec3(0.160, 0.030, 0.180)), meets(inside, eyes + vec3(0.0, 0.085, 0.085), vec3(0.100, 0.085, 0.120)));
	seen = mix(seen, bob * light * (inside.y < 0.0 ? 1.0 : 0.35), hat);
	vec3 shown = seen * back * 1.1;
	// Towards the sun, all that is on the glass lights up.
	float near_sun = dot(ray, haze_to_sun);
	if (near_sun > 0.55) {
		vec2 at = vec2(place.z, atan(place.x, max(place.y - seat_at.y, 0.02)) * 0.34);
		vec3 aside = (haze_to_sun - ray * near_sun) * turned;
		vec2 to_sun = normalize(vec2(aside.z, aside.x) + vec2(1e-4));
		float glow = pow(max((near_sun - 0.55) / 0.45, 0.0), 6.0);
		float lines = scratches(at, to_sun, 0.011) + 0.8 * scratches(at + 3.7, to_sun, 0.019) + 0.7 * scratches(at * vec2(1.1, 0.93) + 9.1, to_sun, 0.034);
		shown += glider_sunlight * worn * (0.05 * glow + 0.45 * lines * glow + 0.05 * pow(max(near_sun, 0.0), 200.0));
	}
	ALBEDO = shown;
	ALPHA = clamp(back + 0.015, 0.0, 1.0);
}
