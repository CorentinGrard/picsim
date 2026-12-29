shader_type spatial;
// Paint of a glider. Also moves what moves: wings bend under load, rudders and ailerons turn on their hinges,
// airbrakes rise. Doing it here keeps every part on the bent wing.

group_uniforms paint;
uniform vec3 paint : source_color = vec3(0.86);
uniform vec3 trim : source_color = vec3(0.6, 0.05, 0.04);
uniform float rough = 0.3;
uniform float metal = 0.0;
// 0 for glass fibre, 1 for fabric over ribs, 2 for sheets of metal.
uniform int skin = 0;
// What is painted in the trim colour: in front of this distance aft, beyond this distance out, a stripe, or everything.
uniform float nose_to = -1000.0;
// Height where that is so: lower down, the paint reaches further back.
uniform float nose_top = 0.0;
uniform float tips_from = 1000.0;
uniform bool stripe = false;
// A stripe on the side of a detailed hull, that gets wider: its lower and upper edge, metres, where it starts and where it ends aft.
uniform vec3 band_from = vec3(0.0);
uniform vec3 band_to = vec3(0.0);
// Width of the dark line at the edge given by UV2.x, and how far it is from it, metres.
uniform float seam_at = 0.0;

group_uniforms shape;
uniform float half_span = 7.5;
// Only wings bend: factors of u², u³, u⁴ and u⁵ in the height of each one, metres, where u is a part of its span.
uniform vec4 bent_left = vec4(0.0);
uniform vec4 bent_right = vec4(0.0);
uniform vec3 hinge_at = vec3(0.0);
uniform vec3 hinge_along = vec3(1.0, 0.0, 0.0);
// Radians.
uniform float turned = 0.0;
uniform vec3 moved = vec3(0.0);

varying vec3 place;

vec3 turn(vec3 v, vec3 axis, float angle) {
	return v * cos(angle) + cross(axis, v) * sin(angle) + axis * dot(axis, v) * (1.0 - cos(angle));
}

void vertex() {
	place = VERTEX;
	if (turned != 0.0) {
		VERTEX = hinge_at + turn(VERTEX - hinge_at, hinge_along, turned);
		NORMAL = turn(NORMAL, hinge_along, turned);
	}
	VERTEX += moved;
	vec4 bent = VERTEX.x < 0.0 ? bent_left : bent_right;
	if (bent != vec4(0.0)) {
		float u = abs(VERTEX.x) / half_span;
		vec4 powers = vec4(1.0, u, u * u, u * u * u) * u;
		float slope = dot(bent, powers * vec4(2.0, 3.0, 4.0, 5.0)) / half_span * sign(VERTEX.x);
		VERTEX.y += dot(bent, powers) * u;
		NORMAL = normalize(vec3(NORMAL.x - slope * NORMAL.y, NORMAL.y + slope * NORMAL.x, NORMAL.z));
	}
}

// 1 where `x` is above `edge`, without jagged edges.
float beyond(float edge, float x) {
	float soft = max(fwidth(x), 1e-5);
	return smoothstep(edge - 0.5 * soft, edge + 0.5 * soft, x);
}

// A dark line this wide around 0, that fades instead of flickering when it gets thinner than a pixel.
float line(float x, float wide) {
	float soft = max(fwidth(x), 1e-5);
	return (1.0 - smoothstep(0.5 * wide, 0.5 * wide + soft, abs(x))) * min(1.0, wide / soft);
}

void fragment() {
	float trimmed = max(1.0 - beyond(nose_to, place.z - 0.8 * max(nose_top - place.y, 0.0)), beyond(tips_from, abs(place.x)));
	if (stripe) {
		// Along the hull at half its height, thinner to the rear. UV holds distance aft and height from 0 to 1.
		float wide = mix(0.05, 0.03, UV.x);
		trimmed = max(trimmed, (1.0 - beyond(wide, abs(UV.y - 0.52))) * (1.0 - beyond(0.93, UV.x)));
	}
	if (band_to.x > band_from.x) {
		vec2 edges = mix(band_from.yz, band_to.yz, (place.z - band_from.x) / (band_to.x - band_from.x));
		trimmed = max(trimmed, beyond(edges.x, place.y) * (1.0 - beyond(edges.y, place.y)) * beyond(band_from.x, place.z) * (1.0 - beyond(band_to.x, place.z - 1.6 * (place.y - band_to.y))));
	}
	vec3 colour = mix(paint, trim, trimmed);
	float dark = line(UV2.x - seam_at, 0.005);
	if (skin == 1) {
		// Fabric sinks a little between the ribs.
		float ribs = place.x / 0.30;
		float faded = 1.0 - smoothstep(0.2, 0.7, fwidth(ribs));
		colour *= 1.0 - 0.05 * faded * smoothstep(0.35, 0.5, abs(fract(ribs) - 0.5));
	} else if (skin == 2) {
		float sheets = abs(fract(place.x / 0.9) - 0.5) * 0.9;
		dark = max(dark, 0.4 * line(0.45 - sheets, 0.004));
	}
	ALBEDO = colour * (1.0 - 0.75 * dark);
	ROUGHNESS = rough;
	METALLIC = metal * (1.0 - trimmed);
}
