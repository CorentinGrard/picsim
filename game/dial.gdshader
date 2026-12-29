shader_type spatial;
// The face of an instrument, from the picture that holds them all.

uniform sampler2D picture : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform vec2 from;
uniform vec2 size;
// How much of the light of the sky reaches it.
uniform float sky = 0.55;
uniform bool is_round = true;

void fragment() {
	vec3 colour = texture(picture, from + UV * size).rgb;
	// Its rim shades it, more so at the top.
	float edge = is_round ? smoothstep(1.02, 0.78, length((UV - 0.5) * vec2(2.0) + vec2(0.0, 0.05))) : 1.0;
	ALBEDO = colour * mix(0.45, 1.0, edge);
	// Eyes adapt to the shade of the board better than a screen does.
	EMISSION = colour * 0.30 * mix(0.6, 1.0, edge);
	ROUGHNESS = 0.75;
	AO = sky;
	AO_LIGHT_AFFECT = 0.0;
}
