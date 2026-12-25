// What leafy and simple trees share. A tree is 1 high with a crown of radius 1, stretched to its size.
// Its colour is the one of the aerial image, and COLOR.a is a number of its own from 0 to 1.
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

// Metres. See the `Scenery` node.
uniform float leaves_to;
uniform float trees_to;

varying vec2 column;
varying flat vec3 left;
varying flat vec3 added;

// Size of the tree now: it shrinks into the image far away, and only one of the two kinds shows.
float size_now(mat4 model, vec3 eye, float number, bool leafy) {
	float distance_now = distance(model[3].xyz, eye);
	bool near = distance_now < leaves_to * (0.75 + 0.25 * number);
	return near == leafy ? 1.0 - smoothstep(0.75, 1.0, distance_now / trees_to) : 0.0;
}

// Seen from above, leaves hide each other's light, which makes them darker on the image than they are.
vec3 leaf_colour(vec4 photo) {
	return photo.rgb * vec3(1.55, 1.5, 1.15) * mix(0.8, 1.2, fract(photo.a * 13.0));
}

// Undoes the stretching, which would tilt it the wrong way.
vec3 stretched_normal(mat4 model, vec3 normal) {
	vec3 size = vec3(dot(model[0], model[0]), dot(model[1], model[1]), dot(model[2], model[2]));
	return normalize(normal / size);
}

void light() {
	// Leaves let some light through, so the side away from the sun is not black.
	float lit = clamp(dot(NORMAL, LIGHT) * 0.7 + 0.3, 0.0, 1.0);
	DIFFUSE_LIGHT += lit * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
