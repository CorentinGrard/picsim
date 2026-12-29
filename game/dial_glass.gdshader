shader_type spatial;
render_mode blend_add, shadows_disabled, depth_draw_never;
// Glass over an instrument: only what it reflects shows.

uniform float sky = 0.55;

void fragment() {
	ALBEDO = vec3(0.0);
	ROUGHNESS = 0.06;
	SPECULAR = 0.45;
	AO = sky * 0.6;
	AO_LIGHT_AFFECT = 0.0;
}
