shader_type spatial;
render_mode cull_disabled;
// Everything inside a cockpit. How much of the sky reaches each point, straight and off the other surfaces, is its colour
// (see `Forms`). That is what makes corners dark. The sun is not in it: it comes with its shadows.
#include "res://around.gdshaderinc"

uniform vec3 colour : source_color = vec3(0.5);
uniform float rough = 0.6;
uniform float metal = 0.0;
// Tiny bumps: leather, cloth or paint, repeated every `grain_wide` metres.
uniform sampler2D grain : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float grain_wide = 0.05;
uniform float grain_deep = 0.0;
/// How far wear and dust change the colour from place to place.
uniform float worn = 0.06;

varying vec3 place;
varying vec3 facing;
varying vec3 at_world;

float uneven(vec3 p) {
	// Slow waves that never repeat within a cockpit.
	return sin(p.x * 31.0 + 1.7 * sin(p.z * 17.0)) * sin(p.y * 37.0 + 1.3 * sin(p.x * 23.0)) * sin(p.z * 29.0 + 1.9 * sin(p.y * 19.0));
}

void vertex() {
	place = VERTEX;
	facing = NORMAL;
	at_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	// Never quite dark: eyes get used to the shade better than a screen shows.
	float l = mix(0.10, 1.0, COLOR.r * COLOR.r);
	ALBEDO = colour * (1.0 + worn * (uneven(place) + 0.6 * uneven(place * 4.3)));
	ROUGHNESS = rough;
	METALLIC = metal;
	SPECULAR = 0.4;
	if (grain_deep > 0.0) {
		// From the side that each place faces most.
		vec3 n = abs(facing);
		bool side = n.x > n.y && n.x > n.z;
		bool top = !side && n.y > n.z;
		vec2 at = side ? place.zy : top ? place.xz : place.xy;
		vec3 a = side ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
		vec3 b = top ? vec3(0.0, 0.0, 1.0) : vec3(0.0, 1.0, 0.0);
		vec2 bump = (texture(grain, at / grain_wide).xy * 2.0 - 1.0) * grain_deep;
		vec3 push = (MODEL_NORMAL_MATRIX * (a * bump.x + b * bump.y));
		NORMAL = normalize(NORMAL + (VIEW_MATRIX * vec4(push, 0.0)).xyz * (FRONT_FACING ? 1.0 : -1.0));
	}
	vec3 outwards = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 upwards = studio ? vec3(0.0, 1.0, 0.0) : haze_up.xyz;
	// Most of it came in from above, whatever this place faces.
	IRRADIANCE = vec4(light_around(normalize(outwards * 0.5 + upwards)) * l, 1.0);
	vec3 ray = reflect(from_eye(VIEW, INV_VIEW_MATRIX), outwards);
	vec3 mirrored = rough < 0.35 ? world_seen(at_world, ray, rough) : light_around(ray);
	RADIANCE = vec4(mirrored * l * mix(1.0, l, 0.5), 1.0);
	if (CAMERA_VISIBLE_LAYERS == SEAT_MIRROR) {
		IRRADIANCE = vec4(vec3(l), 1.0);
		RADIANCE = vec4(0.0, 0.0, 0.0, 1.0);
	}
}
