// Vines, for those that stand close to the camera (vines.gdshader) and for the ground further away.

// How far they stand, metres: `SPREAD` in vines.rs. They sink over the last part of it.
const float VINES_TO = 170.0;
const float VINES_SINK = 0.65;

// Vine leaves in summer. On the images, rows around LFNL are 0.092, 0.084, 0.063 (median of 60 fields), with the wood and
// the shade between their leaves, which are greener. By how much is estimated.
const vec3 GREEN = vec3(0.080, 0.108, 0.042);

/// The colour of the leaves at a place. Its image knows which are greener or darker. Where it only shows the soil beside
/// them, they keep their own colour.
vec3 vine_leaves(vec3 photo) {
	return mix(GREEN, min(photo, GREEN * 1.5), 0.3);
}
