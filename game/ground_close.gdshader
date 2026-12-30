shader_type spatial;
render_mode specular_disabled, fog_disabled;

#include "res://ground.gdshaderinc"

// What is too small for the image, made by tools/ground.py. One layer for each kind of ground, in the order below.
uniform sampler2DArray colours : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
// Without the slower filter, where it would not show.
uniform sampler2DArray far_colours : source_color, filter_linear_mipmap, repeat_enable;
uniform sampler2DArray slopes : filter_linear_mipmap, repeat_enable;
// Slopes of small waves.
uniform sampler2D waves : hint_normal, filter_linear_mipmap, repeat_enable;
// How many patches of about 28 m the tile is wide. A picture must fit a whole number of times in a patch.
uniform float patches = 1.0;

// How often the pictures repeat in a patch, and once more, larger.
const float OFTEN = 11.0;
const float SELDOM = 2.0;
// Grass, dry grass, soil, stones, dead leaves and asphalt: how rough they are.
const float ROUGH[] = {0.9, 1.0, 0.9, 1.0, 0.8, 0.3};
// The colour that means neither brighter nor darker.
const float USUAL = 0.214;

varying vec3 east;
varying vec3 south;

void vertex() {
	vec3 world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	column = cloud_column(world);
	Veil veil = look_through_haze(world - CAMERA_POSITION_WORLD);
	left = veil.left;
	added = veil.added;
	east = (MODELVIEW_MATRIX * vec4(1.0, 0.0, 0.0, 0.0)).xyz;
	south = (MODELVIEW_MATRIX * vec4(0.0, 0.0, 1.0, 0.0)).xyz;
}

/// Which two kinds there is most of, and how much of each, from the survey and from the image, which knows more about
/// small places.
vec4 most(vec4 cover, vec3 photo) {
	float light = photo.r + photo.g + photo.b;
	float green = smoothstep(-0.02, 0.10, (2.0 * photo.g - photo.r - photo.b) / max(light, 0.01));
	float pale = smoothstep(0.5, 1.1, light);
	float dry = 1.0 - green;
	float shares[6] = {
		cover.r * mix(0.25, 1.0, green) + cover.g * green * 0.8 + cover.b * green * 0.6 + cover.a * green * 0.4,
		cover.r * dry * 0.75 + cover.b * dry * mix(0.8, 0.3, pale),
		cover.g * mix(1.0, 0.2, green),
		cover.b * dry * mix(0.2, 0.7, pale) + cover.b * green * 0.1,
		cover.a * mix(1.0, 0.6, green),
		1.0 - dot(cover, vec4(1.0))
	};
	vec4 found = vec4(0.0);
	for (int i = 0; i < 6; i++) {
		if (shares[i] > found.y) {
			found = vec4(float(i), shares[i], found.xy);
		} else if (shares[i] > found.w) {
			found.zw = vec2(float(i), shares[i]);
		}
	}
	return found;
}

void fragment() {
	vec2 at = UV * patches;
	float away = length(VERTEX) / max(ground_to, 0.01);
	float shown = 1.0 - smoothstep(0.4, 1.0, away);
	// The smallest things are thinner than a pixel sooner than that, and cost the most.
	float close = 1.0 - smoothstep(0.12, 0.3, away);
	vec3 photo;
	vec2 place = UV;
	// Of paved roads, of others and of water, how much of the pixel there is.
	vec3 ways = vec3(0.0);
	vec4 cover = COLOR;
	float vines = 0.0;
	float steep = dot(NORMAL, VIEW);
	vec2 dx = dFdx(UV);
	vec2 dy = dFdy(UV);
	if (coarse > 0.0) {
		place = ragged(UV, length(abs(dx) + abs(dy)) * coarse);
	}
	if (wide > 0.0) {
		vec4 found = edges_at(UV);
		vines = found.a;
		float pixel = length(fwidth(UV)) * wide;
		place = beside_edges(UV, found.rgb, pixel);
		ways = clamp(0.5 - found.rgb / pixel, 0.0, 1.0);
		// Roads cross water on bridges, and paved ones go on over others.
		ways.b *= 1.0 - max(ways.r, ways.g);
		ways.g *= 1.0 - ways.r;
		// Tracks are soil and stones, and not known as exactly.
		cover = mix(cover, vec4(0.0, 0.5, 0.5, 0.0), clamp(0.5 - found.g, 0.0, 1.0)) * (1.0 - ways.r);
	}
	wet = ways.b;
	if (shown > 0.0 && wet < 1.0) {
		vec3 detail = vec3(1.0);
		if (close > 0.0 && place == UV) {
			// Rough edges instead of soft ones between the pixels of the image.
			place += (texture(slopes, vec3(at * 7.0, 1.0)).xy - 0.5) * close * 3.0 / vec2(textureSize(image, 0));
		}
		photo = textureGrad(image, place, dx, dy).rgb;
		shaded = shaded_already(UV, photo, length(VERTEX));
		if (coarse > 0.0) {
			photo = structured(photo, cover, UV, dx, dy);
		}
		if (strips > 0) {
			// Earth and gravel, or short grass.
			vec3 strip = on_strips(photo, UV, dx, dy);
			cover = mix(cover, mix(vec4(0.0, 0.5, 0.5, 0.0), vec4(1.0, 0.0, 0.0, 0.0), strip.z), strip.x) * (1.0 - strip.y);
		}
		vec4 kinds = most(cover, photo);
		float roughness = ROUGH[int(kinds.x)];
		if (close > 0.0) {
			vec3 first = texture(slopes, vec3(at * OFTEN, kinds.x)).rgb;
			vec3 second = texture(slopes, vec3(at * OFTEN, kinds.z)).rgb;
			// What sticks out hides what does not.
			vec2 shares = kinds.yw * kinds.yw * (vec2(first.b, second.b) + 0.15);
			float share = shares.y / max(shares.x + shares.y, 0.001);
			roughness = mix(roughness, mix(roughness, ROUGH[int(kinds.z)], share), close);
			detail = mix(texture(colours, vec3(at * OFTEN, kinds.x)).rgb, texture(colours, vec3(at * OFTEN, kinds.z)).rgb, share) / USUAL;
			detail = mix(vec3(1.0), detail, close);
			vec2 slope = (mix(first.rg, second.rg, share) * 2.0 - 1.0) * close * roughness;
			NORMAL = normalize(NORMAL + east * slope.x - south * slope.y);
		}
		// Once more, larger, turned and blurred: it shows further, and hides how the first one repeats.
		detail *= mix(vec3(1.0), texture(far_colours, vec3(at.yx * SELDOM, kinds.x), 2.5).rgb / USUAL, 0.5);
		ALBEDO = photo * mix(vec3(1.0), detail, shown * roughness);
	} else {
		photo = textureGrad(image, place, dx, dy).rgb;
		shaded = shaded_already(UV, photo, length(VERTEX));
		if (coarse > 0.0) {
			photo = structured(photo, cover, UV, dx, dy);
		}
		if (strips > 0) {
			on_strips(photo, UV, dx, dy);
		}
		ALBEDO = photo;
	}
	if (coarse > 0.0) {
		shaded = 0.0;
	}
	if (vines > 0.0) {
		ALBEDO = among_vines(ALBEDO, photo, vines, steep, length(VERTEX));
	}
	ALBEDO *= left;
	EMISSION = added;
	if (wet > 0.0) {
		vec3 up = normalize(MODEL_MATRIX[1].xyz);
		if (close > 0.0) {
			vec2 slope = texture(waves, at * 3.0 + water_time * vec2(0.021, 0.013)).xy + texture(waves, at.yx * 4.0 - water_time * vec2(0.017, 0.027)).xy - 1.0;
			slope *= close * 3.0 * sqrt(water_slopes);
			up = normalize(up + MODEL_MATRIX[0].xyz * slope.x - MODEL_MATRIX[2].xyz * slope.y);
		}
		vec4 sky = mirrored(up, (INV_VIEW_MATRIX * vec4(VIEW, 0.0)).xyz);
		NORMAL = normalize(mix(NORMAL, (VIEW_MATRIX * vec4(up, 0.0)).xyz, wet));
		ALBEDO *= mix(1.0, sky.a, wet);
		EMISSION += sky.rgb * left * wet;
	}
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
