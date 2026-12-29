shader_type spatial;
// Everything inside a detailed cockpit. How much of the sky reaches each place was worked out beforehand, with what other
// surfaces send back (tools/models): that is what makes corners dark, for the cost of one picture. The sun is not in it.

uniform vec3 colour : source_color = vec3(0.5);
uniform float rough = 0.6;
uniform float metal = 0.0;
uniform float shine = 0.4;
// Square root of the light, compared with that under the open sky.
// Without smaller copies, in which its pieces would run into each other.
uniform sampler2D light : hint_default_white, filter_linear, repeat_disable;
// The same everywhere on this piece, for those that are not in that picture.
uniform float everywhere = 1.0;
// Tiny bumps: leather, cloth or paint, repeated every `grain_wide` metres.
uniform sampler2D grain : hint_normal, filter_linear_mipmap_anisotropic, repeat_enable;
uniform float grain_wide = 0.05;
uniform float grain_deep = 0.0;

varying vec3 place;
varying vec3 facing;

void vertex() {
	place = VERTEX;
	facing = NORMAL;
}

void fragment() {
	float l = texture(light, UV).r;
	// Never quite dark: eyes get used to the shade better than a screen shows.
	l = mix(0.07, 1.0, l * l) * everywhere;
	ALBEDO = colour;
	ROUGHNESS = rough;
	METALLIC = metal;
	SPECULAR = shine;
	AO = l;
	AO_LIGHT_AFFECT = 0.0;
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
}
