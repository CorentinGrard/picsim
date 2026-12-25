// What leafy and simple trees share. Their colour is the one of the aerial image.
#include "res://tree_shape.gdshaderinc"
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
vec3 leaf_colour(vec3 photo, float number) {
	// Too pale for leaves: the image shows the ground there, or a tree that was cut since.
	float light = dot(photo, vec3(0.2, 0.7, 0.1));
	photo = mix(photo, vec3(0.075, 0.09, 0.05), smoothstep(0.16, 0.30, light));
	return photo * vec3(1.55, 1.5, 1.15) * mix(0.8, 1.2, fract(number * 13.0));
}

// Undoes the stretching, which would tilt it the wrong way.
vec3 stretched_normal(mat4 model, vec3 normal) {
	vec3 size = vec3(dot(model[0], model[0]), dot(model[1], model[1]), dot(model[2], model[2]));
	return normalize(normal / size);
}

void light() {
	// Leaves let some light through, so neither the side away from the sun nor the shade is black.
	float lit = clamp(dot(NORMAL, LIGHT) * 0.7 + 0.3, 0.0, 1.0);
	DIFFUSE_LIGHT += lit * mix(0.3, 1.0, ATTENUATION) * LIGHT_COLOR * sunlight(column) / PI;
}
