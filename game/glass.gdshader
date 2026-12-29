shader_type canvas_item;
// A panel of dark glass: what is behind it shows through, blurred.

uniform sampler2D behind : hint_screen_texture, repeat_disable, filter_linear_mipmap;
/// How much the panel covers: its own opacity.
uniform float covers = 0.8;
/// How blurred: each step doubles the width.
uniform float blur = 4.0;

void fragment() {
	// Four places of a coarse picture, so that its pixels don't show.
	vec2 aside = SCREEN_PIXEL_SIZE * exp2(blur) * 0.5;
	vec3 seen = textureLod(behind, SCREEN_UV - aside, blur).rgb + textureLod(behind, SCREEN_UV + aside, blur).rgb
		+ textureLod(behind, SCREEN_UV + vec2(aside.x, -aside.y), blur).rgb + textureLod(behind, SCREEN_UV + vec2(-aside.x, aside.y), blur).rgb;
	// Its round corners stay smooth.
	COLOR = vec4(mix(seen * 0.25, COLOR.rgb, covers), COLOR.a / covers);
}
