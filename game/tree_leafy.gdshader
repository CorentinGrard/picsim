shader_type spatial;
render_mode specular_disabled, cull_disabled, fog_disabled;

// Trees close to the camera: pictures of slices of the scanned ones, each at its place in the crown, seen from the south,
// from the east and from above. See tools/trees/trees.py, and tree_photo.gdshader for further away.
#include "res://tree.gdshaderinc"

uniform sampler2D slices : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
// Where the leaves face, to the right and up on the picture, then how near they are.
uniform sampler2D shapes : filter_linear_mipmap_anisotropic, repeat_disable;

varying flat vec3 colour;
varying vec3 outwards;
varying vec3 seen_from;
varying float deep;

void vertex() {
	float number = fract(COLOR.a);
	float size = size_now(MODEL_MATRIX, CAMERA_POSITION_WORLD, COLOR.a, true);
	if (size > 0.0) {
		// Each tree has two rows of eight slices.
		UV.y = (UV.y + float(tree_of(int(COLOR.a) % OUTLINES, number, MODEL_MATRIX))) / 8.0;
		// The crown is the upper part of it, and leaves deep inside get less light.
		vec3 out_of_crown = vec3(VERTEX.x, (VERTEX.y - 0.55) * 1.8, VERTEX.z);
		deep = mix(0.5, 1.0, smoothstep(0.1, 0.9, length(out_of_crown))) * mix(0.75, 1.05, VERTEX.y);
		outwards = (MODELVIEW_MATRIX * vec4(stretched_normal(MODEL_MATRIX, out_of_crown + vec3(0.0, 0.3, 0.0)), 0.0)).xyz;
		seen_from = CAMERA_POSITION_WORLD - (MODEL_MATRIX * vec4(VERTEX * size, 1.0)).xyz;
		colour = photo_colour(COLOR.rgb, number);
		column = cloud_column(MODEL_MATRIX[3].xyz);
		Veil veil = look_through_haze(MODEL_MATRIX[3].xyz - CAMERA_POSITION_WORLD);
		left = veil.left;
		added = veil.added;
		NORMAL = stretched_normal(MODEL_MATRIX, NORMAL);
		VERTEX *= size;
	} else {
		// Too far for leaves.
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	vec4 leaf = texture(slices, UV);
	// A slice seen from its side would be a line. The others show the tree from there.
	float across = abs(dot(normalize(NORMAL), VIEW));
	ALPHA = leaf.a * smoothstep(0.08, 0.35, across);
	ALPHA_SCISSOR_THRESHOLD = 0.4;
	vec2 facing = texture(shapes, UV).rg * 2.0 - 1.0;
	// Both sides of a leaf are lit like the crown around it.
	NORMAL = normalize(normalize(outwards) + 0.6 * (facing.x * normalize(TANGENT) + facing.y * normalize(BINORMAL)));
	ALBEDO = colour * leaf.rgb / USUAL * deep * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
