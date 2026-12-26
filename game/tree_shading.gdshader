shader_type spatial;
render_mode unshaded;

#include "res://tree_shape.gdshaderinc"

uniform sampler2D grain : filter_linear, repeat_enable;

varying vec3 ball;
varying float number;

// The shape that trees show to the sun. Nobody else sees it.
void vertex() {
	int outline = int(COLOR.a) % OUTLINES;
	number = fract(COLOR.a);
	ball = VERTEX;
	VERTEX = shaped(VERTEX, outline);
}

void fragment() {
	// Light through the leaves, and a ragged edge. The sun looks along z here, and sees the ball that the crown was.
	vec2 side = vec2(atan(ball.z, ball.x) * 0.64, ball.y * 0.8);
	float leaves = texture(grain, mix(side, ball.xz * 0.7, smoothstep(0.3, 0.7, ball.y)) + number * 7.0).r;
	if (leaves < 0.26 || leaves > NORMAL.z * 1.15 + 0.05) {
		discard;
	}
}
