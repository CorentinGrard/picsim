// Where fog and low cloud are, see fog.rs: one layer in each column of the country.
#ifndef FOG_MAP
#define FOG_MAP

/// Red: lower side above the sea, metres; green: top; blue: light stopped per metre; alpha: how much of the sky is covered.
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
/// The picture that gaps in sheets of cloud are made from, see `picture_of_lumps` in layers.rs, and that of their tufts, see
/// `Shapes` there. Where the eye is on the second one, and how far eastwards and northwards sunlight goes for each metre
/// down. What part of it a metre eastwards, then northwards, crosses.
global uniform sampler2D fog_picture : filter_linear_mipmap, repeat_enable;
global uniform sampler2D fog_tufts : filter_linear_mipmap, repeat_enable;
global uniform vec4 fog_gaps;
global uniform vec4 fog_gaps_axes;

/// How the thickness of a sheet differs, as in fog.rs.
const vec2 FOG_THINNER = vec2(0.2, 0.4);
const vec2 FOG_RELIEF = vec2(0.25, 0.15);
/// See `LUMPED` in layers.rs.
const float FOG_LUMPED = 0.985;

/// How dense a sheet is that covers so much of the sky, and how thick, from 0 to 1, so many metres east and north of the eye.
/// Shapes smaller than `finest`, metres, are averaged. `lumps` in layers.rs does the same: change both.
vec2 fog_lumps(vec2 metres, float cover, float finest) {
	if (cover > FOG_LUMPED) {
		return vec2(1.0);
	}
	vec2 at = fog_gaps.xy + vec2(dot(fog_gaps_axes.xy, metres), dot(fog_gaps_axes.zw, metres));
	// Points of the picture of lumps in `finest`, as a power of two: its side is that of five pictures of tufts.
	float detail = log2(max(finest * length(fog_gaps_axes.xy) * 2048.0 / 5.0, 0.01));
	vec2 seen = textureLod(fog_picture, at / 5.0, detail).rg;
	cover += seen.g * min(cover, 1.0 - cover);
	// The smallest shapes, as long as they are larger than that.
	float tufts = detail < 1.5 ? textureLod(fog_tufts, at * 17.0, detail + 3.41).r : 0.5;
	float field = seen.r + 0.035 + mix(0.3, 0.06, smoothstep(0.3, 0.9, cover)) * (tufts - 0.5);
	float least = cover < 0.5 ? 1.0 - sqrt(0.5 * cover) : sqrt(0.5 * (1.0 - cover));
	least -= 0.24 * (0.1 + 0.9 * pow(cover, 12.0));
	// Lumps that are too small to be seen are a thinner sheet.
	vec2 found = vec2(smoothstep(least, least + 0.24, field), smoothstep(0.2, 0.8, field));
	return mix(found, vec2(cover, 0.5), smoothstep(3.7, 5.7, detail));
}

/// The layer where there are such lumps.
vec4 fog_torn(vec4 bank, vec2 lumps) {
	float whole = bank.g - bank.r;
	vec2 thinner = (FOG_THINNER * (1.0 - lumps.x) + FOG_RELIEF * (1.0 - lumps.y)) * whole;
	bank.rg += vec2(thinner.x, -thinner.y);
	bank.b *= lumps.x;
	return bank;
}

/// The layer at a point of the world, how far that is east and north of the eye, metres, and the height of that point.
vec4 fog_at(vec3 world, out vec2 away, out float height) {
	vec4 point = vec4(world, 1.0);
	vec2 at = vec2(dot(point, fog_eastwards), dot(point, fog_northwards));
	away = (at - fog_eye.xy) / fog_eye.z;
	height = dot(point, fog_upwards) + dot(away, away) / 12742000.0;
	return textureLod(fog_map, at, 0.0);
}

/// Sunlight that comes straight through fog and low cloud.
float fog_light(vec3 world) {
	if (fog_heights.z <= 0.0) {
		return 1.0;
	}
	float height;
	vec2 away;
	vec4 bank = fog_at(world, away, height);
	float lowest = max(bank.r, height);
	if (bank.b <= 0.0 || bank.g <= lowest) {
		return 1.0;
	}
	// Where the light comes through its middle.
	bank = fog_torn(bank, fog_lumps(away + fog_gaps.zw * (0.5 * (lowest + bank.g) - height), bank.a, 50.0));
	return exp(-bank.b * max(bank.g - max(bank.r, height), 0.0) * fog_heights.w);
}

/// Light on other clouds there, on average around that place: sunlight that comes straight, then the part of it that comes from
/// all sides, and how much of the light of the sky is left. As `_show_fog` in sky_view.gd does it for the land.
vec3 fog_lights(vec3 world) {
	if (fog_heights.z <= 0.0) {
		return vec3(1.0, 0.0, 1.0);
	}
	float height;
	vec2 away;
	vec4 bank = fog_at(world, away, height);
	float over = bank.b * max(bank.g - max(bank.r, height), 0.0);
	float straight = mix(1.0, exp(-over * fog_heights.w), bank.a);
	float passes = mix(1.0, 2.0 / (2.0 + 0.15 * over), bank.a);
	return vec3(straight, passes - straight, passes);
}

/// How much of something small and near is left behind the fog, for what is drawn after it.
float fog_left(vec3 world, float distant) {
	if (fog_heights.z <= 0.0) {
		return 1.0;
	}
	float height;
	vec2 away;
	vec4 bank = fog_at(world, away, height);
	bank = fog_torn(bank, fog_lumps(0.5 * away, bank.a, 50.0));
	float low = min(height, fog_eye.w);
	float tall = max(abs(height - fog_eye.w), 1.0);
	float share = clamp((min(low + tall, bank.g) - max(low, bank.r)) / tall, 0.0, 1.0);
	return exp(-bank.b * share * distant);
}
#endif
