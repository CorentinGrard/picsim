// Light of the clear sky in any direction, from the picture that `crates/soaring-core/src/sky.rs` makes of it.
//
// The picture is only 32 x 256: the glow around the sun, which needs more, is added here.

/// From the light of the picture to that of the screen.
global uniform vec3 haze_light;
/// What clouds above the haze leave to it: of the light straight from the sun, of all light, and what they turn aside.
global uniform vec3 haze_shaded;

const float SKY_ROWS = 128.0;
const float SKY_COLUMNS = 32.0;
/// How high above the horizon, in radians, about a third of the light still comes from air below the clouds. Estimated.
const float SKY_LOW = 0.06;

vec3 sky_light(sampler2D of, vec3 ray) {
	vec3 up = haze_up.xyz;
	float towards = dot(ray, haze_to_sun);
	float dip = sqrt(2.0 * max(haze_up.w, 1.0) / HAZE_EARTH);
	float over = asin(clamp(dot(ray, up), -1.0, 1.0)) + dip;
	float side = over < 0.0 ? -1.0 : 1.0;
	float row = 0.5 + 0.5 * side * sqrt(min(abs(over) / (PI / 2.0 + side * dip), 1.0));
	vec3 flat_ray = ray - up * dot(ray, up);
	vec3 flat_sun = haze_to_sun - up * dot(haze_to_sun, up);
	float round = acos(clamp(dot(flat_ray, flat_sun) / max(length(flat_ray) * length(flat_sun), 1e-5), -1.0, 1.0)) / PI;
	vec2 at = vec2((round * (SKY_COLUMNS - 1.0) + 0.5) / SKY_COLUMNS, clamp(row, 0.5 / SKY_ROWS, 1.0 - 0.5 / SKY_ROWS) * 0.5);
	vec3 most = textureLod(of, at, 0.0).rgb;
	vec3 haze = textureLod(of, at + vec2(0.0, 0.5), 0.0).rgb;
	// Near the horizon, one looks through air that lies below these clouds, higher up mostly through what is above them.
	most *= mix(1.0, haze_shaded.y + haze_shaded.z, exp(-max(over, 0.0) / SKY_LOW));
	return haze_shown((most + haze * (haze_shaded.x * haze_phases(towards).y + haze_shaded.z)) * haze_light);
}
