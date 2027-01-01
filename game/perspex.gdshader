shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha;
// The canopy, seen from outside: clear, but it reflects the sky, the horizon and the sun, the more the flatter one looks at it.
#include "res://around.gdshaderinc"

/// Colour that is left of the light which goes through once. Most canopies are clear, some a little blue or green.
uniform vec3 tint : source_color = vec3(0.93, 0.955, 0.965);
/// Two sides of 3 mm of acrylic glass, whose refractive index is 1.49.
const float STRAIGHT = 0.075;
/// The sky is many times brighter than a cockpit, more than a screen can show: this makes up for a part of it. By eye.
const float BRIGHTER = 1.7;
/// Dust and wax on the glass, that light up in the sun. After photographs of clean gliders: the cockpit stays dark behind the glass.
const float DUSTY = 0.010;

varying vec3 at_world;

void vertex() {
	at_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec3 facing = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 ray = from_eye(VIEW, INV_VIEW_MATRIX);
	// Which side one sees is asked of the round shape, not of each flat piece, or its outline would have bright teeth.
	float towards = -dot(ray, FRONT_FACING ? facing : -facing);
	facing = dot(facing, ray) > 0.0 ? -facing : facing;
	float cosine = max(abs(towards), 0.05);
	float back = mirrors(cosine, STRAIGHT);
	vec3 bounced = reflect(ray, facing);
	vec3 shown = world_seen(at_world, bounced, 0.0) * back * BRIGHTER;
	// The far side only shows what comes back from its inner face: less light.
	vec3 sun = studio ? STUDIO_SUN : haze_to_sun;
	vec3 light = studio ? vec3(1.3) : glider_sunlight;
	float near_sun = max(dot(bounced, sun), 0.0);
	// The sun itself, much brighter than a screen, then its glow on the polished and slightly scratched surface.
	shown += light * back * (60.0 * smoothstep(0.99985, 0.99997, near_sun) + 5.0 * pow(near_sun, 2500.0) + 0.35 * pow(near_sun, 90.0));
	shown += (light * max(dot(facing, sun), 0.0) + (studio ? vec3(0.5) : glider_around)) * DUSTY / max(cosine, 0.25);
	shown *= mix(0.45, 1.0, smoothstep(-0.12, 0.12, towards));
	// Longer ways through the glass take more light.
	float thick = 1.0 / sqrt(max(1.0 - (1.0 - cosine * cosine) / (1.49 * 1.49), 0.1));
	vec3 left = pow(tint, vec3(thick)) * (1.0 - back);
	ALBEDO = shown;
	ALPHA = 1.0 - dot(left, vec3(0.3333));
}
