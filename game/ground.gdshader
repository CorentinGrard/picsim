shader_type spatial;
render_mode specular_disabled, fog_disabled;

// The ground as photographed. Close to the camera, ground_close.gdshader adds what is too small for the image: it has to
// give the same as this one at the end of its reach.
#include "res://ground.gdshaderinc"

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
}

void fragment() {
	vec2 place = UV;
	vec2 dx = dFdx(UV);
	vec2 dy = dFdy(UV);
	wet = 0.0;
	float vines = 0.0;
	if (coarse > 0.0) {
		place = ragged(UV, length(abs(dx) + abs(dy)) * coarse);
	}
	if (wide > 0.0) {
		vec4 found = edges_at(UV);
		vines = found.a;
		float pixel = length(fwidth(UV)) * wide;
		place = beside_edges(UV, found.rgb, pixel);
		wet = clamp(0.5 - found.b / pixel, 0.0, 1.0) * clamp(0.5 + min(found.r, found.g) / pixel, 0.0, 1.0);
	}
	vec3 photo = textureGrad(image, place, dx, dy).rgb;
	shaded = coarse > 0.0 ? 0.0 : shaded_already(UV, photo, length(VERTEX));
	if (coarse > 0.0) {
		photo = structured(photo, COLOR, UV, dx, dy);
	}
	if (strips > 0) {
		on_strips(photo, UV, dx, dy);
	}
	ALBEDO = vines > 0.0 ? among_vines(photo, photo, vines, dot(NORMAL, VIEW), length(VERTEX)) : photo;
	ALBEDO *= left;
	EMISSION = added;
	if (wet > 0.0) {
		vec3 up = normalize(MODEL_MATRIX[1].xyz);
		vec4 sky = mirrored(up, (INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		NORMAL = normalize(mix(NORMAL, (VIEW_MATRIX * vec4(up, 0.0)).xyz, wet));
		ALBEDO *= mix(1.0, sky.a, wet);
		EMISSION += sky.rgb * left * wet;
	}
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
