// Where fog and low cloud are, see fog.rs: one layer in each column of the country.

/// Red: lower side above the sea, metres; green: top; blue: light stopped per metre.
global uniform sampler2D fog_map : filter_linear, repeat_disable;
/// Lowest and highest of all, metres, whether there is any, and by how much the way of sunlight is longer than straight down.
global uniform vec4 fog_heights;
/// Where the eye is on the map, parts of the map for a metre, and the height of the eye above the sea.
global uniform vec4 fog_eye;
/// Directions eastwards and northwards, times parts of the map for a metre, and upwards, with what the origin of the world
/// has there.
global uniform vec4 fog_eastwards;
global uniform vec4 fog_northwards;
global uniform vec4 fog_upwards;

/// The layer at a point of the world, and the height of that point.
vec4 fog_at(vec3 world, out float height) {
	vec4 point = vec4(world, 1.0);
	vec2 at = vec2(dot(point, fog_eastwards), dot(point, fog_northwards));
	vec2 away = (at - fog_eye.xy) / fog_eye.z;
	height = dot(point, fog_upwards) + dot(away, away) / 12742000.0;
	return textureLod(fog_map, at, 0.0);
}

/// Sunlight that comes straight through fog and low cloud.
float fog_light(vec3 world) {
	if (fog_heights.z <= 0.0) {
		return 1.0;
	}
	float height;
	vec4 bank = fog_at(world, height);
	return exp(-bank.b * max(bank.g - max(bank.r, height), 0.0) * fog_heights.w);
}

/// How much of something small and near is left behind the fog, for what is drawn after it.
float fog_left(vec3 world, float distant) {
	if (fog_heights.z <= 0.0) {
		return 1.0;
	}
	float height;
	vec4 bank = fog_at(world, height);
	float low = min(height, fog_eye.w);
	float tall = max(abs(height - fog_eye.w), 1.0);
	float share = clamp((min(low + tall, bank.g) - max(low, bank.r)) / tall, 0.0, 1.0);
	return exp(-bank.b * share * distant);
}
