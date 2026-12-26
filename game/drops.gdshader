shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled;
// Drops of rain on the canopy, which the wind drives backwards, and frost. Seen from inside only.

/// How much of the glass has drops, and how much has frost, from 0 to 1.
uniform float wet = 0.0;
uniform float frost = 0.0;
/// How far the wind has driven large drops, metres.
uniform float driven = 0.0;
/// Seconds, for small drops that come and go.
uniform float time = 0.0;
/// Light from the sky and from the ground.
uniform vec3 above = vec3(0.7, 0.75, 0.8);
uniform vec3 below = vec3(0.25, 0.26, 0.24);

/// Widths of the places that hold one small or one running drop, metres.
const float SMALL = 0.0065;
const vec2 RUNNING = vec2(0.017, 0.15);

/// Along the hull and around it, metres.
varying vec2 at;

vec4 chances(vec2 cell) {
	vec4 p = fract(cell.xyxy * vec4(0.1031, 0.1030, 0.0973, 0.1099));
	p += dot(p, p.wzxy + 33.33);
	return fract((p.xxyz + p.yzzw) * p.zywx);
}

float smooth_noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = p - i;
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(chances(i).x, chances(i + vec2(1.0, 0.0)).x, f.x),
			mix(chances(i + vec2(0.0, 1.0)).x, chances(i + vec2(1.0, 1.0)).x, f.x), f.y);
}

/// How high a drop of some radius stands at a place, from 0 to 1, and which way its surface leans.
vec3 drop(vec2 away, float radius) {
	vec2 d = away / radius;
	float r = dot(d, d);
	return r < 1.0 ? vec3(d, sqrt(1.0 - r)) : vec3(0.0);
}

void vertex() {
	// The canopy is about a third of a metre in radius.
	at = vec2(VERTEX.z, atan(NORMAL.x, max(NORMAL.y, 0.02)) * 0.34);
}

void fragment() {
	vec3 found = vec3(0.0);
	float pixel = max(fwidth(at.x), fwidth(at.y));
	if (wet > 0.01) {
		// Small ones stay where they fell, until others join them.
		for (int layer = 0; layer < 2; layer++) {
			vec2 p = at / (SMALL * (1.0 + 0.7 * float(layer))) + 17.3 * float(layer);
			vec2 cell = floor(p);
			vec4 r = chances(cell);
			float age = fract(time * (0.05 + 0.08 * r.w) + r.z);
			float turn = floor(time * (0.05 + 0.08 * r.w) + r.z);
			vec4 other = chances(cell + 7.7 * turn);
			float radius = (0.09 + 0.24 * other.z * other.z) * smoothstep(0.0, 0.03, age) * step(other.w, wet * (0.75 - 0.35 * age));
			vec3 one = radius > 0.0 ? drop(p - cell - 0.5 - (other.xy - 0.5) * (1.0 - 2.0 * radius), radius) : vec3(0.0);
			found = one.z > found.z ? one : found;
		}
		// Large ones run backwards along crooked ways, and leave a trail of small ones.
		vec2 p = vec2(at.y + 0.002 * sin(at.x * 70.0) + 0.0012 * sin(at.x * 190.0), at.x) / RUNNING;
		float lane = floor(p.x);
		vec4 own = chances(vec2(lane, 3.0));
		p.y = p.y - driven * (0.6 + 0.8 * own.x) / RUNNING.y + own.y * 13.0;
		vec2 cell = vec2(lane, floor(p.y));
		vec4 r = chances(cell);
		if (r.w < 0.4 * wet) {
			vec2 away = (vec2(fract(p.x), fract(p.y)) - vec2(0.3 + 0.4 * r.x, 0.88)) * RUNNING;
			vec3 head = drop(away * vec2(1.0, 0.6), 0.0011 + 0.0013 * r.y);
			found = head.z > found.z ? head : found;
			// The film behind it, thinner the older it is.
			float along = clamp(-away.y / (0.85 * RUNNING.y), 0.0, 1.0);
			float wide = 0.0007 * (1.0 - along) + 0.0002;
			vec3 film = away.y < 0.0 ? drop(vec2(away.x, 0.0), wide) * vec3(1.0, 0.0, 0.55 * (1.0 - along)) : vec3(0.0);
			found = film.z > found.z ? film : found;
		}
	}
	// A drop is a strong lens: it shows the view upside down, and is dark around its edge.
	vec3 normal = normalize(NORMAL);
	vec3 up = (VIEW_MATRIX * vec4(0.0, 1.0, 0.0, 0.0)).xyz;
	vec3 back = (MODEL_MATRIX * vec4(0.0, 0.0, 1.0, 0.0)).xyz;
	vec3 along = normalize((VIEW_MATRIX * vec4(back, 0.0)).xyz);
	vec3 around = normalize(cross(along, normal));
	float leans = dot(along * found.x + around * found.y, up);
	vec3 light = mix(above, below, smoothstep(-0.45, 0.45, leans));
	float edge = smoothstep(0.0, 0.55, found.z);
	light *= mix(0.3, 1.0, edge);
	// The middle of a drop shows about the colours behind it, a small spot of it the sun or the brightest sky.
	light += above * 0.9 * smoothstep(0.32, 0.12, length(found.xy - vec2(-0.35, 0.3))) * step(0.001, found.z);
	float shown = step(0.001, found.z) * (mix(0.42, 0.16, edge) + 0.25 * abs(leans)) * smoothstep(0.004, 0.0015, pixel);
	if (frost > 0.0) {
		// From the front, with needles.
		float grown = smooth_noise(at * vec2(14.0, 11.0)) * 0.45 + smooth_noise(at * vec2(90.0, 70.0)) * 0.3 + smooth_noise(at * vec2(900.0, 1300.0)) * 0.25;
		float cover = 0.8 * smoothstep(0.95 - frost, 1.45 - frost, grown);
		light = mix(light, mix(below, above, 0.75), cover);
		shown = max(shown, cover);
	}
	if (shown < 0.004) {
		discard;
	}
	ALBEDO = light;
	ALPHA = shown;
}
