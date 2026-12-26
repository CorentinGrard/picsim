shader_type spatial;
render_mode specular_disabled, fog_disabled;

#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

varying vec4 column;
varying vec3 left;
varying vec3 added;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
}

float between(float low, float high, float x) {
	float soft = max(fwidth(x), 1e-4);
	return smoothstep(low - soft, low + soft, x) * (1.0 - smoothstep(high - soft, high + soft, x));
}

void fragment() {
	// COLOR.a says what it is: see `Material` in models.rs. UV is in metres on walls.
	ALBEDO = COLOR.rgb;
	if (COLOR.a > 0.15 && COLOR.a < 0.35) {
		// A window every 3 metres on each floor, with shutters. The survey does not show where they are.
		vec2 cell = vec2(fract(UV.x / 3.0) * 3.0, fract(UV.y / 2.8) * 2.8);
		float above = step(0.0, UV.y);
		float seen = 1.0 - smoothstep(0.4, 1.2, fwidth(UV.x));
		float row = between(1.0, 2.2, cell.y) * above * seen;
		ALBEDO = mix(ALBEDO, vec3(0.20, 0.27, 0.27), row * between(0.55, 2.45, cell.x));
		ALBEDO = mix(ALBEDO, vec3(0.03, 0.04, 0.05), row * between(1.0, 2.0, cell.x));
	} else if (COLOR.a > 0.35 && COLOR.a < 0.6) {
		// Sheet metal.
		ALBEDO *= 0.92 + 0.08 * sin(UV.x * 20.0) * (1.0 - smoothstep(0.05, 0.2, fwidth(UV.x)));
	}
	ALBEDO *= left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
