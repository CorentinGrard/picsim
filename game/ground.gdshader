shader_type spatial;
render_mode specular_disabled;

uniform sampler2D image : source_color, filter_linear_mipmap_anisotropic, repeat_disable;

// Sunlight that clouds let through: red just before now, green just after. See sky.gd.
global uniform sampler2D cloud_map : filter_linear, repeat_enable;
global uniform vec4 cloud_moved;
global uniform vec2 cloud_origin;
global uniform vec3 cloud_east;
global uniform vec3 cloud_north;
global uniform float cloud_part;
global uniform float cloud_on;

varying vec2 column;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_origin + vec2(dot(world, cloud_east), dot(world, cloud_north));
}

void fragment() {
	ALBEDO = texture(image, UV).rgb;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}

void light() {
	float before = texture(cloud_map, column + cloud_moved.xy).r;
	float after = texture(cloud_map, column + cloud_moved.zw).g;
	float shade = mix(1.0, mix(before, after, cloud_part), cloud_on);
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * ATTENUATION * LIGHT_COLOR * shade / PI;
}
