// Sunlight that clouds let through: red just before now, green just after. See sky_view.gd.
global uniform sampler2D cloud_map : filter_linear, repeat_enable;
global uniform vec4 cloud_moved;
global uniform vec2 cloud_origin;
global uniform vec3 cloud_east;
global uniform vec3 cloud_north;
global uniform float cloud_part;
global uniform float cloud_on;

vec2 cloud_column(vec3 world) {
	return cloud_origin + vec2(dot(world, cloud_east), dot(world, cloud_north));
}

float sunlight(vec2 column) {
	float before = texture(cloud_map, column + cloud_moved.xy).r;
	float after = texture(cloud_map, column + cloud_moved.zw).g;
	return mix(1.0, mix(before, after, cloud_part), cloud_on);
}
