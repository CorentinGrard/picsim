shader_type spatial;
render_mode unshaded, shadows_disabled;
// The screen of the flight computer. It shines by itself, and is nearly black without its picture.

uniform sampler2D picture : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// 0 while it is off.
uniform float light = 0.0;

void fragment() {
	ALBEDO = mix(vec3(0.004, 0.005, 0.006), texture(picture, UV).rgb * light, step(0.001, light));
}
