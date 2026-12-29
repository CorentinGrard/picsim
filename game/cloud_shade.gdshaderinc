// Sunlight that clouds let through: red just before now, green just after. See sky_view.gd.
global uniform sampler2D cloud_map : filter_linear, repeat_enable;
global uniform vec4 cloud_moved;
global uniform vec2 cloud_origin;
global uniform vec3 cloud_east;
global uniform vec3 cloud_north;
global uniform float cloud_part;
global uniform float cloud_on;
// Where the eye is on that map, and which of the squares that all show it.
global uniform vec4 cloud_eye;
// Where it is on the map of the country, and the part of that map that a square takes: 0 if there is none.
global uniform vec3 cloud_country_eye;

// Storms of the country, see storm.rs. Red: the part of the sunlight that they let through, at two times.
global uniform sampler2D storm_before : filter_linear, repeat_disable;
global uniform sampler2D storm_after : filter_linear, repeat_disable;
// Where the terrain's origin is on both, and parts of them for a metre eastwards and northwards.
global uniform vec4 storm_origin;
global uniform vec3 storm_east;
global uniform vec3 storm_north;
global uniform float storm_part;
global uniform float storm_on;

// Light that the layers far above the thermals let through, see layers.rs. Red: all of it, and green: what comes straight from
// the sun, at a first time; blue and alpha: the same at a second one.
global uniform sampler2D layer_shade : filter_linear, repeat_disable;
// Parts of the map for a metre in each direction of the world, and where its origin is.
global uniform vec4 layer_east;
global uniform vec4 layer_north;
// Whether there is any, how far it is from the first time to the second, the light from all sides that everything gets already
// (see sky_view.gd), and the usual light, for what is outside the map.
global uniform vec4 layer_sky;

#include "res://fog_map.gdshaderinc"
#include "res://cloud_bend.gdshaderinc"

float storm_light(vec3 world) {
	if (storm_on <= 0.0) {
		return 1.0;
	}
	vec2 at = vec2(dot(world, storm_east), dot(world, storm_north));
	return mix(textureLod(storm_before, storm_origin.xy + at, 0.0).r, textureLod(storm_after, storm_origin.zw + at, 0.0).r, storm_part);
}

/// All the light of the sun that comes through the layers, also that which they turn aside.
float layer_all(vec3 world) {
	if (layer_sky.x <= 0.0) {
		return 1.0;
	}
	vec4 point = vec4(world, 1.0);
	vec2 at = vec2(dot(point, layer_east), dot(point, layer_north));
	vec4 light = textureLod(layer_shade, at, 0.0);
	return mix(mix(light.r, light.b, layer_sky.y), layer_sky.w, smoothstep(0.4, 0.5, distance(at, vec2(0.5))));
}

float layer_light(vec3 world) {
	return max(layer_all(world) - layer_sky.x * layer_sky.z, 0.0);
}

/// Where to look on the map, what part of the clouds is missing there, and the sunlight that storms and other clouds let through.
vec4 cloud_column(vec3 world) {
	float storm = storm_light(world) * fog_light(world) * layer_light(world);
	vec2 at = cloud_origin + vec2(dot(world, cloud_east), dot(world, cloud_north));
	// Shadows stay below the clouds. Most of what is drawn is nearer than this.
	float away = distance(at, cloud_eye.xy);
	if (away <= BEND_FROM) {
		return vec4(at, 0.0, storm);
	}
	float missing = 0.0;
	if (cloud_country_eye.z > 0.0) {
		missing = elsewhere(cloud_country_eye.xy + (at - cloud_eye.xy) * cloud_country_eye.z, away).x;
	}
	return vec4(at + bend(at + cloud_eye.zw, away).xy, missing, storm);
}

float sunlight(vec4 column) {
	float before = texture(cloud_map, column.xy + cloud_moved.xy).r;
	float after = texture(cloud_map, column.xy + cloud_moved.zw).g;
	return column.w * mix(1.0, mix(before, after, cloud_part), cloud_on * (1.0 - min(1.5 * column.z, 1.0)));
}
