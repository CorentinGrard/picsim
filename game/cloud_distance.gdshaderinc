// How clouds.gdshader tells cloud_layer.gdshader how far a cloud is, when a pixel may show several.
//
// Their mean distance would be wrong: a little of a high cloud 200 km away, behind the edge of one that is near, would
// put both in the haze 50 km away. So the mean is made of numbers that get smaller with distance as haze lets less
// through.

/// Distance over which that number gets 2.7 times smaller, metres: about that of the haze on a usual day.
const float CLOUD_NEARNESS = 25000.0;

float cloud_nearness(float metres) {
	return exp(-metres / CLOUD_NEARNESS);
}

/// The distance back, metres.
float cloud_distance(float nearness) {
	return -CLOUD_NEARNESS * log(clamp(nearness, 1e-6, 1.0));
}

/// The land disappears in a cloud on so many metres of the way, before and behind the distance of the cloud, and on so many
/// more for each metre of that distance. Close to the eye, on no more than a part of the way: the glider flies in the cloud
/// and never disappears. By eye.
const vec2 CLOUD_SOFT = vec2(60.0, 0.08);
const float CLOUD_SOFT_NEAR = 0.4;

/// Which part of a cloud so `far` away is before something that is `seen` at another distance.
float cloud_before(float seen, float far) {
	float soft = min(CLOUD_SOFT.x + CLOUD_SOFT.y * far, CLOUD_SOFT_NEAR * far);
	return smoothstep(far - soft, far + soft, seen);
}

/// How far a cloud must be for this `portion` of it to be before land at the distance `seen`. With all or nothing of it before
/// the land, that is how `far` it is.
float cloud_with_before(float portion, float seen, float far) {
	float off = -2.0 * sin(asin(1.0 - 2.0 * portion) / 3.0);
	float there = (seen - CLOUD_SOFT.x * off) / (1.0 + CLOUD_SOFT.y * off);
	if (there * (CLOUD_SOFT_NEAR - CLOUD_SOFT.y) < CLOUD_SOFT.x) {
		there = seen / (1.0 + CLOUD_SOFT_NEAR * off);
	}
	return portion < 0.01 ? max(there, far) : portion > 0.99 ? min(there, far) : there;
}
