shader_type sky;
// The sky, see sky_light.gdshaderinc, and the sun.

#include "res://haze.gdshaderinc"
#include "res://sky_light.gdshaderinc"

uniform sampler2D picture : filter_linear, repeat_disable;
/// Changed when reflections of the sky must be drawn again.
uniform float version = 0.0;

void sky() {
	COLOR = sky_light(picture, EYEDIR);
	float over = asin(clamp(dot(EYEDIR, haze_up.xyz), -1.0, 1.0)) + sqrt(2.0 * max(haze_up.w, 1.0) / HAZE_EARTH);
	if (!AT_CUBEMAP_PASS && over > 0.0) {
		// The sun, half a degree wide.
		float apart = acos(min(dot(EYEDIR, haze_to_sun), 1.0));
		// The clouds are drawn over it: they must not weaken it twice.
		vec3 sunlight = haze_up.w > haze_particles.a ? haze_sunlight_above : haze_sunlight;
		COLOR += sunlight / max(haze_shaded.x, 0.01) * 30.0 * (1.0 - smoothstep(0.0042, 0.0052, apart));
	}
}
