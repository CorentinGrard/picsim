shader_type spatial;
// The people in the gliders: skin, hair and cloth. See person.gd.
#include "res://around.gdshaderinc"

uniform sampler2D picture : source_color, filter_linear_mipmap_anisotropic, repeat_enable, hint_default_white;
uniform sampler2D bumps : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float bumpy = 0.0;
uniform vec3 colour : source_color = vec3(1.0);
uniform float rough = 0.8;
uniform float metal = 0.0;
/// Fine threads, repeated so many times for each unit of the picture, and how deep they are.
uniform float threads = 0.0;
uniform float threads_deep = 0.0;
/// 1 for a bob, whose picture starts at the edge of its brim and has a unit of 0.1 m: stitches, seams and soft folds.
uniform float sewn = 0.0;
/// 1 for skin, through which light passes a little.
uniform float skin = 0.0;
/// Less than this part of the picture is not there: hair.
uniform float cuts = 0.0;
/// How much light of the sky comes from each side, inside a box of the glider: see `Daylight.field`. From the place of the person.
uniform sampler3D field : filter_linear, repeat_disable;
uniform vec3 field_from = vec3(0.0);
uniform vec3 field_size = vec3(0.0);

varying vec3 at_world;
varying vec3 place;

void vertex() {
	place = VERTEX;
	at_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec4 seen = texture(picture, UV);
	if (seen.a < cuts) {
		discard;
	}
	ALBEDO = seen.rgb * colour;
	ROUGHNESS = rough;
	METALLIC = metal;
	SPECULAR = 0.35 + 0.1 * skin;
	if (bumpy > 0.0) {
		NORMAL_MAP = texture(bumps, UV).xyz;
		NORMAL_MAP_DEPTH = bumpy;
	}
	if (threads > 0.0) {
		vec2 t = UV * threads;
		float fine = 1.0 - smoothstep(0.15, 0.6, max(fwidth(t.x), fwidth(t.y)));
		float weave = sin(t.x * TAU) * sin(t.y * TAU);
		ALBEDO *= 1.0 + threads_deep * fine * weave;
	}
	if (sewn > 0.0) {
		// Upside down in the file.
		float far = abs(1.0 - UV.y);
		float width = max(fwidth(UV.y), 0.001);
		// Rows of stitches around the brim, 7 mm apart, and a seam where the crown begins.
		float beside = abs(fract(far / 0.07) - 0.5) * 0.07;
		float row = (1.0 - smoothstep(0.004, 0.004 + width, abs(0.035 - beside))) * step(0.03, far) * (1.0 - step(0.45, far));
		float stitch = 0.6 + 0.4 * smoothstep(-0.2, 0.2, sin(UV.x * 220.0));
		float seam = 1.0 - smoothstep(0.006, 0.010 + width, abs(far - 0.50));
		ALBEDO *= 1.0 - (0.22 * row * stitch + 0.35 * seam) * (1.0 - smoothstep(0.02, 0.05, width));
		// Cotton that was often folded in a bag.
		vec3 p = place * 55.0;
		vec3 folds = vec3(sin(p.y * 1.3 + 2.1 * sin(p.z)), sin(p.z * 1.1 + 1.7 * sin(p.x + 1.0)), sin(p.x * 1.2 + 1.9 * sin(p.y + 2.0)));
		NORMAL = normalize(NORMAL + 0.085 * (VIEW_MATRIX * MODEL_MATRIX * vec4(folds, 0.0)).xyz);
	}
	vec3 outwards = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 own = normalize(transpose(mat3(MODEL_MATRIX)) * outwards);
	float open = 1.0;
	if (field_size.x > 0.0) {
		// The skeleton looks the other way than the glider.
		// In front of the skin: the body itself is dark inside.
		vec3 facing = vec3(-own.x, own.y, -own.z);
		vec4 light = texture(field, (vec3(-place.x, place.y, -place.z) + facing * 0.09 - field_from) / field_size);
		open = clamp(dot(light.xyz, vec3(-own.x, own.y, -own.z)) + light.w, 0.03, 1.1);
	}
	vec3 upwards = studio ? vec3(0.0, 1.0, 0.0) : haze_up.xyz;
	IRRADIANCE = vec4(light_around(normalize(outwards * 0.5 + upwards)) * open, 1.0);
	vec3 ray = from_eye(VIEW, INV_VIEW_MATRIX);
	RADIANCE = vec4(light_around(reflect(ray, outwards)) * open, 1.0);
	if (CAMERA_VISIBLE_LAYERS == SEAT_MIRROR) {
		IRRADIANCE = vec4(vec3(open), 1.0);
		RADIANCE = vec4(0.0, 0.0, 0.0, 1.0);
	}
}

void light() {
	float facing = dot(NORMAL, LIGHT);
	// Light goes on below the skin, red the furthest.
	vec3 further = vec3(0.32, 0.12, 0.07) * skin;
	vec3 lit = max((vec3(facing) + further) / (1.0 + further), 0.0);
	DIFFUSE_LIGHT += lit * ATTENUATION * LIGHT_COLOR / PI;
	if (facing > 0.0) {
		vec3 between = normalize(LIGHT + VIEW);
		float a = max(ROUGHNESS * ROUGHNESS, 0.01);
		float nh = max(dot(NORMAL, between), 0.0);
		float d = nh * nh * (a * a - 1.0) + 1.0;
		float spread = a * a / (PI * d * d);
		float back = mirrors(max(dot(VIEW, between), 0.0), 0.04);
		SPECULAR_LIGHT += spread * back * 0.25 / max(0.3, dot(NORMAL, VIEW)) * facing * ATTENUATION * LIGHT_COLOR / PI;
	}
}
