// What trees and far woods share about the colours of the aerial image.

// Where it is too pale for leaves, it shows the ground, or a tree that was cut since. This gives the colour of leaves.
vec3 without_ground(vec3 photo) {
	float light = dot(photo, vec3(0.2, 0.7, 0.1));
	return mix(photo, vec3(0.075, 0.09, 0.05), smoothstep(0.16, 0.30, light));
}
