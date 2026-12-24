shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, depth_test_disabled, fog_disabled, shadows_disabled, blend_premul_alpha;
// Puts the clouds drawn by clouds.gdshader in front of the sky and of what is behind them.

uniform sampler2D scene_depth : hint_depth_texture, repeat_disable, filter_nearest;
uniform sampler2D clouds : repeat_disable, filter_linear;
uniform vec3 sunshine = vec3(1.0);
uniform vec3 skylight = vec3(0.4);
uniform vec3 haze = vec3(0.6);
uniform float haze_density = 0.000015;
/// Light stopped per metre where the camera is.
uniform float here = 0.0;

void vertex() {
	// Covers the screen, whatever the camera does.
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
}

void fragment() {
	// Mixes each pixel with its neighbours: the rays start at uneven distances, which would show as dots.
	vec2 off = 0.5 / vec2(textureSize(clouds, 0));
	vec4 c = 0.25 * (texture(clouds, SCREEN_UV + off) + texture(clouds, SCREEN_UV - off)
			+ texture(clouds, SCREEN_UV + vec2(off.x, -off.y)) + texture(clouds, SCREEN_UV - vec2(off.x, -off.y)));
	float hidden = 1.0 - c.a;
	if (hidden < 0.002) {
		discard;
	}
	float far = c.b / hidden * 1000.0;
	vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(scene_depth, SCREEN_UV).r, 1.0);
	float seen = behind.w > 0.0 ? length(behind.xyz) / behind.w : 1e9;
	// In front of the cloud there is only the mist the camera is in, if any.
	float share = seen < far ? min((1.0 - exp(-here * seen)) / hidden, 1.0) : 1.0;
	vec3 colour = sunshine * c.r + skylight * c.g;
	colour = mix(colour, haze * hidden, 1.0 - exp(-haze_density * far));
	ALBEDO = colour * share;
	ALPHA = hidden * share;
}
