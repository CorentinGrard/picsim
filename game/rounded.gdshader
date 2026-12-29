shader_type canvas_item;
// Rounds the corners of whatever is drawn, and cuts it along a line if asked to.

/// Size of the piece, and the radius of its corners: top left, top right, bottom right, bottom left.
uniform vec2 room = vec2(100.0);
uniform vec4 corners = vec4(0.0);
/// Keeps one side of the line where x times its first part, plus y times the second, plus the third is 0.
uniform vec3 cut = vec3(0.0, 0.0, 1.0);
varying vec2 at;

void vertex() {
	at = VERTEX;
}

void fragment() {
	vec2 from = at - room * 0.5;
	float corner = from.x < 0.0 ? (from.y < 0.0 ? corners.x : corners.w) : (from.y < 0.0 ? corners.y : corners.z);
	vec2 past = abs(from) - room * 0.5 + corner;
	float outside = length(max(past, 0.0)) + min(max(past.x, past.y), 0.0) - corner;
	float soft = max(fwidth(at.x), 0.001);
	float beyond = -(dot(cut.xy, at) + cut.z);
	COLOR.a *= clamp(0.5 - outside / soft, 0.0, 1.0) * clamp(0.5 - beyond / soft, 0.0, 1.0);
}
