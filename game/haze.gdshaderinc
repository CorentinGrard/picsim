// The air between the eye and what is behind it. `crates/soaring-core/src/sky.rs` explains it and does the same.

/// The vertical where the camera is, and its height above sea level.
global uniform vec4 haze_up;
global uniform vec3 haze_to_sun;
/// Light that molecules and particles stop for each metre at sea level, and the top of the particles.
global uniform vec3 haze_molecules;
global uniform vec4 haze_particles;
/// Sunlight in the haze, and light that has bounced in it, as they show on the screen. Then both in the air above it.
global uniform vec3 haze_sunlight;
global uniform vec3 haze_around;
global uniform vec3 haze_sunlight_above;
global uniform vec3 haze_around_above;

const float HAZE_EARTH = 6371000.0;
const float HAZE_THINS = 8000.0;
const float HAZE_LEFT = 0.15;
const float HAZE_SCATTERED = 0.93;
const float HAZE_FORWARDS = 0.76;

/// See `phases`.
vec2 haze_phases(float towards) {
	float g = HAZE_FORWARDS;
	float even = 1.0 + towards * towards;
	return even * vec2(3.0 / 16.0, 3.0 / 8.0 * (1.0 - g * g) / ((2.0 + g * g) * pow(1.0 + g * g - 2.0 * g * towards, 1.5)));
}

/// Metres of haze between its top and a height above.
float haze_above(float z) {
	float over = z - haze_particles.a;
	return HAZE_LEFT * 2500.0 * (1.0 - exp(-over / 2500.0)) + (1.0 - HAZE_LEFT) * 120.0 * (1.0 - exp(-over / 120.0));
}

/// Close to the sun, haze is many times brighter than a screen. This keeps its colour, and shows less and less of the
/// light above `FULL`, without ever reaching white. The sky and the haze must do it alike to melt together.
vec3 haze_shown(vec3 light) {
	const float FULL = 0.4;
	float most = max(max(light.r, light.g), max(light.b, 1e-6));
	float shown = most < FULL ? most : 1.0 - (1.0 - FULL) * exp((FULL - most) / (1.0 - FULL));
	return light * shown / most;
}

/// Light that is left of what is behind it, and light that it adds in front.
struct Veil {
	vec3 left;
	vec3 added;
};

/// What so many metres of air do that is all below the top of the haze, or all above it: `metres` as at sea level, of
/// molecules and of particles. The light is not on the screen yet: see `haze_shown`.
Veil some_air(vec2 metres, vec2 phases, vec3 sunlight, vec3 around) {
	vec3 molecules = haze_molecules * metres.x;
	vec3 particles = haze_particles.rgb * metres.y;
	vec3 stopped = max(molecules + particles, vec3(1e-7));
	vec3 left = exp(-stopped);
	particles *= HAZE_SCATTERED;
	vec3 sent = sunlight * (molecules * phases.x + particles * phases.y) + around * (molecules + particles);
	return Veil(left, sent * (1.0 - left) / stopped);
}

/// The air in front of what is `away` from the eye. That below the top of the haze and that above are worked out one after
/// the other: from above the haze, blue air covers grey air, and not the other way round.
Veil look_through_haze(vec3 away) {
	float far = max(length(away), 0.01);
	float here = haze_up.w;
	float climb = dot(away, haze_up.xyz);
	// The ground curves away.
	climb += (far * far - climb * climb) / (2.0 * HAZE_EARTH);
	// Never quite level, where this would divide by zero.
	climb = abs(climb) < 5.0 ? 5.0 : climb;
	float there = here + climb;
	float top = haze_particles.a;
	vec2 low = min(vec2(here, there), top);
	vec2 high = max(vec2(here, there), top);
	vec4 thin = HAZE_THINS * exp(-vec4(low, high) / HAZE_THINS);
	float longer = far / climb;
	vec2 below = max(vec2(thin.x - thin.y, low.y - low.x) * longer, vec2(0.0));
	vec2 above = max(vec2(thin.z - thin.w, haze_above(high.y) - haze_above(high.x)) * longer, vec2(0.0));
	vec2 phases = haze_phases(dot(away, haze_to_sun) / far);
	Veil lower = some_air(below, phases, haze_sunlight, haze_around);
	Veil upper = some_air(above, phases, haze_sunlight_above, haze_around_above);
	vec3 added = here > top ? upper.added + upper.left * lower.added : lower.added + lower.left * upper.added;
	return Veil(lower.left * upper.left, haze_shown(added));
}
