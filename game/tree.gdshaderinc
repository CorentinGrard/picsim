// What leafy trees and their photographs share. Their colour is the one of the aerial image.
#include "res://tree_shape.gdshaderinc"
#include "res://leaves.gdshaderinc"
#include "res://cloud_shade.gdshaderinc"
#include "res://haze.gdshaderinc"

// Metres. See the `Scenery` node.
uniform float leaves_to;
uniform float woods_from;
uniform float trees_to;

varying vec4 column;
varying flat vec3 left;
varying flat vec3 added;

// Size of the tree now: it shrinks into the image far away, and only one of the two kinds shows.
float size_now(mat4 model, vec3 eye, float kind, bool leafy) {
	float distance_now = distance(model[3].xyz, eye);
	float number = fract(kind);
	// From there on, canopy.gdshader shows the whole wood.
	if (kind >= float(OUTLINES) && distance_now > woods_from * (0.85 + 0.15 * number)) {
		return 0.0;
	}
	bool near = distance_now < leaves_to * (0.75 + 0.25 * number);
	return near == leafy ? 1.0 - smoothstep(0.75, 1.0, distance_now / trees_to) : 0.0;
}

// Seen from above, leaves hide each other's light, which makes them darker on the image than they are.
vec3 leaf_colour(vec3 photo, float number) {
	photo = without_ground(photo);
	return photo * vec3(1.55, 1.5, 1.15) * mix(0.8, 1.2, fract(number * 13.0));
}

// Colour that the average leaf has in the pictures of game/trees, out of 1. As in trees.py.
const float USUAL = 0.35;

// What to multiply those pictures by. Their leaves get more light than a plain crown would.
vec3 photo_colour(vec3 photo, float number) {
	return leaf_colour(photo, number) * vec3(0.7, 0.72, 0.8);
}

// Which of the scanned trees to show, in the order of trees.py: one about as wide as this one.
int tree_of(int outline, float number, mat4 model) {
	bool other = fract(number * 7.0) > 0.5;
	bool wide = length(model[0].xyz) > (0.45 + 0.2 * number) * length(model[1].xyz);
	switch (outline) {
		case CONE: return 7;
		case CUSHION: return wide ? 4 : 6;
		case COLUMN: return 1;
		case BUSH: return other ? 0 : 1;
	}
	return wide ? (other ? 3 : 5) : (other ? 2 : 4);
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
