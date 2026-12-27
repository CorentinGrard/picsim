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
