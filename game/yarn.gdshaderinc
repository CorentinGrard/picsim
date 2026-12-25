// Shape of the yaw string, for the wool itself and for the loose fibres around it.

const int POINTS = 13;
uniform vec3 points[POINTS];
// Of the whole string, metres.
uniform float radius = 0.0015;
uniform vec3 colour : source_color = vec3(0.88, 0.05, 0.04);

// Turns from one end to the other, and the part of the length that has come undone at the end.
const float TWISTS = 20.0;
const float FRAYED = 0.09;

// A smooth curve through the points.
vec3 curve(float along, out vec3 direction) {
	float s = clamp(along, 0.0, 1.0) * float(POINTS - 1);
	int i = min(int(s), POINTS - 2);
	float t = s - float(i);
	vec3 b = points[i];
	vec3 c = points[i + 1];
	vec3 a = i > 0 ? points[i - 1] : 2.0 * b - c;
	vec3 d = i < POINTS - 2 ? points[i + 2] : 2.0 * c - b;
	vec3 p1 = 0.5 * (c - a);
	vec3 p2 = a - 2.5 * b + 2.0 * c - 0.5 * d;
	vec3 p3 = 0.5 * (d - a) + 1.5 * (b - c);
	direction = normalize(p1 + t * (2.0 * p2 + 3.0 * t * p3) + vec3(0.0, 0.0, 1e-6));
	return b + t * (p1 + t * (p2 + t * p3));
}
