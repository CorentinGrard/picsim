shader_type sky;
// The sky, from the picture that `crates/soaring-core/src/sky.rs` makes of it, and the sun.
//
// The picture is only 32 x 256: the glow around the sun, which needs more, is added here.

#include "res://haze.gdshaderinc"

uniform sampler2D picture : filter_linear, repeat_disable;
/// From the light of `picture` to that of the screen.
global uniform vec3 haze_light;
/// What clouds above the haze leave to it: of the light straight from the sun, of all light, and what they turn aside.
global uniform vec3 haze_shaded;
/// Changed when reflections of the sky must be drawn again.
uniform float version = 0.0;

const float ROWS = 128.0;
const float COLUMNS = 32.0;
/// How high above the horizon, in radians, about a third of the light still comes from air below the clouds. Estimated.
const float LOW = 0.06;

void sky() {
	vec3 up = haze_up.xyz;
	float towards = dot(EYEDIR, haze_to_sun);
	float dip = sqrt(2.0 * max(haze_up.w, 1.0) / HAZE_EARTH);
	float over = asin(clamp(dot(EYEDIR, up), -1.0, 1.0)) + dip;
	float side = over < 0.0 ? -1.0 : 1.0;
	float row = 0.5 + 0.5 * side * sqrt(min(abs(over) / (PI / 2.0 + side * dip), 1.0));
	vec3 flat_ray = EYEDIR - up * dot(EYEDIR, up);
	vec3 flat_sun = haze_to_sun - up * dot(haze_to_sun, up);
	float round = acos(clamp(dot(flat_ray, flat_sun) / max(length(flat_ray) * length(flat_sun), 1e-5), -1.0, 1.0)) / PI;
	vec2 at = vec2((round * (COLUMNS - 1.0) + 0.5) / COLUMNS, clamp(row, 0.5 / ROWS, 1.0 - 0.5 / ROWS) * 0.5);
	vec3 most = texture(picture, at).rgb;
	vec3 haze = texture(picture, at + vec2(0.0, 0.5)).rgb;
	// Near the horizon, one looks through air that lies below these clouds, higher up mostly through what is above them.
	most *= mix(1.0, haze_shaded.y + haze_shaded.z, exp(-max(over, 0.0) / LOW));
	COLOR = haze_shown((most + haze * (haze_shaded.x * haze_phases(towards).y + haze_shaded.z)) * haze_light);
	if (!AT_CUBEMAP_PASS && over > 0.0) {
		// The sun, half a degree wide.
		float apart = acos(min(towards, 1.0));
		// The clouds are drawn over it: they must not weaken it twice.
		vec3 sunlight = haze_up.w > haze_particles.a ? haze_sunlight_above : haze_sunlight;
		COLOR += sunlight / max(haze_shaded.x, 0.01) * 30.0 * (1.0 - smoothstep(0.0042, 0.0052, apart));
	}
}
