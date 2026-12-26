shader_type spatial;
render_mode specular_disabled, cull_disabled, fog_disabled;

// Trees as photographs of scanned ones, taken from all around by tools/trees/trees.py. Two triangles face the camera and
// show the one taken from its side. Closer than the reach of leaves, tree_leafy.gdshader draws them instead.
#include "res://tree.gdshaderinc"

uniform sampler2D colours : source_color, filter_linear_mipmap, repeat_disable;
// Where the leaves face, to the right and up on the picture, then how near they are.
uniform sampler2D shapes : filter_linear_mipmap, repeat_disable;

// As in trees.py.
const int TURNS = 8;
const float CLIMBS[4] = float[4](0.0, 0.3927, 0.7854, 1.309);
const float CELL = 256.0;
const float EDGE = 8.0;
const vec2 SHEET = vec2(4096.0, 4096.0);

varying flat vec3 colour;
varying vec2 at;
// Half the height of the picture taken from below and of that from above, compared with that of the quad.
varying flat vec2 high;
// Place on the sheet, then the turn and the climb, both between two pictures.
varying flat vec2 place;
varying flat vec2 side;
varying flat vec3 right;
varying flat vec3 upwards;
varying flat vec3 towards;

void vertex() {
	float number = fract(COLOR.a);
	float size = size_now(MODEL_MATRIX, CAMERA_POSITION_WORLD, COLOR.a, false);
	if (size > 0.0) {
		float wide = length(MODEL_MATRIX[0].xyz) * size;
		float tall = length(MODEL_MATRIX[1].xyz) * size;
		int tree = tree_of(int(COLOR.a) % OUTLINES, number, MODEL_MATRIX);
		vec3 up = normalize(MODEL_MATRIX[1].xyz);
		vec3 middle = MODEL_MATRIX[3].xyz + up * tall * 0.5;
		vec3 away = CAMERA_POSITION_WORLD - middle;
		float far = length(away);
		towards = away / far;
		// From straight above, any way is right.
		right = cross(up, towards);
		right = length(right) > 0.02 ? normalize(right) : normalize(MODEL_MATRIX[0].xyz);
		upwards = cross(towards, right);
		float climb = max(asin(clamp(dot(towards, up), -1.0, 1.0)), 0.0);
		int above = climb < CLIMBS[1] ? 1 : climb < CLIMBS[2] ? 2 : 3;
		float share = clamp((climb - CLIMBS[above - 1]) / (CLIMBS[above] - CLIMBS[above - 1]), 0.0, 1.0);
		float turn = atan(dot(towards, MODEL_MATRIX[0].xyz), dot(towards, MODEL_MATRIX[2].xyz)) / TAU;
		side = vec2(fract(turn) * float(TURNS), float(above - 1) + share);
		place = vec2(float(tree % 2 * TURNS), float(tree / 2 * 4));

		high = vec2(tall * 0.5 * cos(CLIMBS[above - 1]) + wide * sin(CLIMBS[above - 1]),
				tall * 0.5 * cos(CLIMBS[above]) + wide * sin(CLIMBS[above]));
		float half_height = max(high.x, high.y);
		high /= half_height;
		at = VERTEX.xy;
		vec3 world = middle + right * at.x * wide + upwards * at.y * half_height;
		// Closer to the camera, or the foot of the picture would be in the ground: as far as the tree reaches.
		world = CAMERA_POSITION_WORLD + (world - CAMERA_POSITION_WORLD) * (1.0 - min(max(wide, tall * 0.5 * sin(climb)) / far, 0.5));
		VERTEX = (inverse(MODEL_MATRIX) * vec4(world, 1.0)).xyz;

		colour = photo_colour(COLOR.rgb, number);
		column = cloud_column(MODEL_MATRIX[3].xyz);
		Veil veil = look_through_haze(MODEL_MATRIX[3].xyz - CAMERA_POSITION_WORLD);
		left = veil.left;
		added = veil.added;
		right = (VIEW_MATRIX * vec4(right, 0.0)).xyz;
		upwards = (VIEW_MATRIX * vec4(upwards, 0.0)).xyz;
		towards = (VIEW_MATRIX * vec4(towards, 0.0)).xyz;
	} else {
		VERTEX = vec3(0.0);
	}
}

void fragment() {
	// Each point takes one of the pictures around, more often the closer one, so that they melt into each other.
	float dice = fract(52.9829189 * fract(dot(floor(FRAGCOORD.xy), vec2(0.06711056, 0.00583715))));
	vec2 share = smoothstep(0.2, 0.8, fract(side));
	float turn = mod(floor(side.x) + (dice < share.x ? 1.0 : 0.0), float(TURNS));
	bool above = fract(dice * 7.0) < share.y;
	float climb = min(floor(side.y) + (above ? 1.0 : 0.0), 3.0);
	vec2 on = vec2(at.x, -at.y / (above ? high.y : high.x));
	if (abs(on.y) > 1.0) {
		discard;
	}
	vec2 pixel = (place + vec2(turn, climb)) * CELL + EDGE + (on * 0.5 + 0.5) * (CELL - 2.0 * EDGE);
	// The same for all the pictures, or each change of picture would look like a jump.
	vec2 wide = dFdx(at) * vec2(0.5, -0.5) * CELL / SHEET;
	vec2 tall = dFdy(at) * vec2(0.5, -0.5) * CELL / SHEET;
	vec4 leaf = textureGrad(colours, pixel / SHEET, wide, tall);
	// Small pictures average leaves and gaps: without this, trees would thin out far away.
	float small = max(0.5 * log2(max(dot(wide * SHEET, wide * SHEET), dot(tall * SHEET, tall * SHEET))), 0.0);
	ALPHA = clamp(leaf.a * (1.0 + 0.3 * small), 0.0, 1.0);
	ALPHA_SCISSOR_THRESHOLD = 0.4;
	vec2 facing = textureGrad(shapes, pixel / SHEET, wide, tall).rg * 2.0 - 1.0;
	// Mostly the crown as a whole, or it would look as rough as a brush.
	vec3 crown = vec3(at.x, at.y * 0.8 + 0.2, sqrt(max(1.0 - dot(at, at) * 0.8, 0.05)));
	vec3 way = crown + 0.9 * vec3(facing, 0.0);
	NORMAL = normalize(way.x * right + way.y * upwards + way.z * towards);
	ALBEDO = colour * leaf.rgb / USUAL * left;
	EMISSION = added;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
