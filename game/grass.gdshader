shader_type spatial;
render_mode specular_disabled, cull_disabled, fog_disabled;

#include "res://cloud_shade.gdshaderinc"

uniform sampler2D image : source_color, filter_linear_mipmap, repeat_disable;
// How far there is grass, metres.
uniform float grass_to = 42.0;

varying flat vec3 colour;
varying vec4 column;

void vertex() {
	// INSTANCE_CUSTOM: where the tuft is on the image, a number of its own from 0 to 1, and its height.
	vec3 photo = textureLod(image, INSTANCE_CUSTOM.xy, 0.5).rgb;
	float light = photo.r + photo.g + photo.b;
	float green = smoothstep(-0.02, 0.10, (2.0 * photo.g - photo.r - photo.b) / max(light, 0.01));
	// Nothing grows on what is pale: paths, stones and dust.
	float grown = mix(1.0 - smoothstep(0.45, 0.8, light), 1.0, green * 0.7) * mix(0.55, 1.0, green);
	vec3 foot = MODEL_MATRIX[3].xyz;
	vec3 away = foot - CAMERA_POSITION_WORLD;
	float own = INSTANCE_CUSTOM.z;
	// They go one by one, not all at the same distance.
	grown *= 1.0 - smoothstep(0.55 + 0.35 * own, 0.65 + 0.35 * own, length(away) / grass_to);
	grown *= step(0.25, grown);
	// Flattened by the glider, or it would grow through its floor.
	float flat_here = 1.0 - smoothstep(0.9, 1.5, length(away.xz));
	VERTEX.y *= grown * mix(1.0, min(1.0, 0.05 / max(INSTANCE_CUSTOM.w, 0.01)), flat_here);
	VERTEX.xz *= grown;
	// Straw among green blades. COLOR.r is a number for each blade, and UV.y how far up it is.
	float straw = smoothstep(0.55, 1.0, COLOR.r + 0.35 * (1.0 - green));
	// From above, the image shows much soil and shade between the blades, which are greener than that.
	vec3 fresh = photo * mix(vec3(1.05), vec3(1.07, 1.18, 0.85), green) * mix(0.85, 1.3, COLOR.r);
	colour = mix(fresh, light * vec3(0.46, 0.40, 0.27), straw * 0.6);
	column = cloud_column(foot);
	// Lit like the ground, so that it melts into it.
	NORMAL = normalize(vec3(NORMAL.x * 0.35, 1.0, NORMAL.z * 0.35));
}

void fragment() {
	// The foot of a tuft is in its own shade.
	ALBEDO = colour * mix(0.6, 1.5, UV.y);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
	if (!FRONT_FACING) {
		NORMAL = -NORMAL;
	}
}

void light() {
	DIFFUSE_LIGHT += clamp(dot(NORMAL, LIGHT), 0.0, 1.0) * ATTENUATION * LIGHT_COLOR * sunlight(column) / PI;
}
