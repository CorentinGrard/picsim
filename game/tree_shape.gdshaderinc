// The outline of each tree. The meshes hold a ball of radius 1, which becomes a crown on a tree 1 high and of radius 1.
// COLOR.a of each tree is the number of its outline, plus `OUTLINES` in a closed wood, plus a number of its own from 0 to
// 1. See `Outline` in scenery.rs.

const int ROUND = 0;
const int CUSHION = 1;
const int CONE = 2;
const int COLUMN = 3;
const int BUSH = 4;
const int OUTLINES = 5;

vec3 shaped(vec3 p, int outline) {
	if (outline == ROUND) {
		// It starts a tenth of the way up, and is widest below its middle.
		float wide = 1.0 + 0.18 * clamp(-p.y, 0.0, 1.0);
		return vec3(p.x * wide, 0.55 + 0.45 * p.y, p.z * wide);
	}
	if (outline == BUSH) {
		return vec3(p.x, 0.45 + 0.55 * p.y, p.z);
	}
	if (outline == CUSHION) {
		float wide = 1.05 + 0.1 * clamp(-p.y, 0.0, 1.0);
		return vec3(p.x * wide, 0.72 + 0.28 * p.y, p.z * wide);
	}
	float up = clamp(p.y * 0.5 + 0.5, 0.0, 1.0);
	vec2 out_from_trunk = p.xz / max(sqrt(max(1.0 - p.y * p.y, 0.0)), 0.4);
	if (outline == CONE) {
		return vec3(out_from_trunk.x, 0.0, out_from_trunk.y) * 1.2 * pow(1.0 - up, 0.85) + vec3(0.0, 0.06 + 0.94 * up, 0.0);
	}
	float wide = pow(max(4.0 * up * (1.0 - up), 0.0), 0.35) * (1.1 - 0.35 * up);
	return vec3(out_from_trunk.x * wide, 0.03 + 0.97 * up, out_from_trunk.y * wide);
}

// From that of the ball.
vec3 shaped_normal(vec3 n, int outline) {
	switch (outline) {
		case ROUND: return vec3(n.x, n.y / 0.45, n.z);
		case BUSH: return vec3(n.x, n.y / 0.55, n.z);
		case CUSHION: return vec3(n.x, n.y / 0.28, n.z);
		case CONE: return vec3(n.x, 0.3 * n.y + 0.9 * length(n.xz) + 0.05, n.z);
	}
	return vec3(n.x, 0.3 * n.y, n.z);
}
