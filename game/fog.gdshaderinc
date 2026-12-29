// How fog and low cloud look. `haze.gdshaderinc` must come before.

#include "res://fog_map.gdshaderinc"

/// Even shapes, from 0 to 1, where the eye is on them, and how many times they go across the map.
uniform sampler2D fog_shapes : filter_linear_mipmap, repeat_enable;
uniform vec3 fog_shape = vec3(0.0, 0.0, 32.0);
/// How near and how far there is any, metres over the ground, in each direction from the east through the north.
uniform sampler2D fog_ways : filter_nearest, repeat_enable;
uniform vec3 fog_east = vec3(1.0, 0.0, 0.0);
uniform vec3 fog_north = vec3(0.0, 0.0, -1.0);

/// Width of a pixel of the shapes, and how high and low they reach at most, metres.
const float FOG_FINE = 31.0;
const float FOG_WAVES = 45.0;
const int FOG_STEPS = 18;
/// Sheets of cloud have lumps smaller than a step. How far apart one looks for them near the eye, metres, and as a part of
/// the distance; how often the last of these steps is halved once there is one, and how much each step is longer than the
/// one before from there on. After so many looks, the rest of a step is taken at once.
const float FOG_NEAR = 50.0;
const float FOG_FAR = 0.02;
const int FOG_HALVES = 2;
const float FOG_GROWS = 1.6;
const int FOG_LOOKS = 24;
/// How far the sides of its lumps are frayed near the eye: as a part of its thickness, and at most, metres, since tufts are as
/// wide in thick sheets as in thin ones. And from which distance on they are not.
const float FOG_FRAYED = 0.35;
const float FOG_FRAYED_MOST = 60.0;
const float FOG_FRAYED_TO = 18000.0;
/// Part of the light that comes back from thick fog in sunlight. By eye, compared with cumulus.
const float FOG_SHINES = 0.85;
/// See `FORWARD` in clouds.rs.
const float FOG_BACK = 0.15;

/// What one sees of the fog on a way: how much of the light of the sun, and of that of the sky, it sends to the eye, before
/// any haze in front of it. Then the light that it lets through, and how far it is on average.
struct Fog {
	vec2 light;
	float left;
	float far;
};

/// Height above the sea on a ray that climbs by `up` each metre.
float fog_height(float s, float up) {
	return haze_up.w + s * up + s * s * (1.0 - up * up) / (2.0 * HAZE_EARTH);
}

/// How far a ray that starts `over` metres above a height gets there: first on its way down, then on its way up. Never:
/// further than anything.
vec2 fog_reaches(float over, float up) {
	float bend = 2.0 * (1.0 - up * up) / HAZE_EARTH;
	float inside = up * up - bend * over;
	if (inside < 0.0) {
		return vec2(1e9);
	}
	float root = sqrt(inside);
	float down = over > 0.0 && up < 0.0 ? 2.0 * over / (root - up) : 1e9;
	float rise = bend > 1e-12 ? 2.0 * (root - up) / bend : 1e9;
	rise = up > 0.0 ? 2.0 * max(-over, 0.0) / (root + up) : rise;
	return vec2(down, over > 0.0 && up >= 0.0 ? 1e9 : rise);
}

float fog_wave(vec2 at, float wide) {
	vec2 there = fog_shape.xy + (at - fog_eye.xy) * fog_shape.z;
	return 2.0 * textureLod(fog_shapes, there, log2(max(wide / FOG_FINE, 1.0))).r - 1.0;
}

/// How far the lower side and the top of a lump are moved by its small tufts, from -1 to 1, at a height above the sea. Shapes
/// smaller than `finest`, metres, are averaged.
vec2 fog_frays(vec2 metres, float height, float finest) {
	// Tufts change with the height too, or they would be ribs.
	vec2 at = fog_gaps.xy + vec2(dot(fog_gaps_axes.xy, metres), dot(fog_gaps_axes.zw, metres));
	float detail = log2(max(finest * length(fog_gaps_axes.xy) * 256.0, 1e-3));
	vec4 coarse = textureLod(fog_tufts, at * 23.0 + height * vec2(0.0007, 0.0004), max(detail + 4.52, 0.0));
	vec4 fine = textureLod(fog_tufts, at * 71.0 - height * vec2(0.0011, 0.0019), max(detail + 6.15, 0.0));
	return 1.2 * (coarse.rg - 0.5) + 0.8 * (fine.gr - 0.5);
}

/// The part of a short way, from 0 to 1, that is in a layer, from how deep both of its ends are below the top and above the
/// lower side: less than 0 if they are outside.
vec2 fog_inside(vec2 one, vec2 other) {
	if (any(lessThanEqual(max(one, other), vec2(0.0)))) {
		return vec2(0.0);
	}
	vec2 crossing = one / (one - other + vec2(1e-4) * sign(one - other + 1e-9));
	vec2 from = mix(vec2(0.0), crossing, lessThan(one, vec2(0.0)));
	vec2 to = mix(vec2(1.0), crossing, lessThan(other, vec2(0.0)));
	return clamp(vec2(max(from.x, from.y), min(to.x, to.y)), 0.0, 1.0);
}

/// What is the same for all looks between two distances: the layer at both ends, how far away and how high they are, the wave
/// of the top of fog, and whether it is a sheet of cloud.
struct FogStep {
	vec4 from;
	vec4 to;
	vec4 way;
	float wave;
	bool sheet;
};

/// How deep a point of the way is in the layer: below its top and above its lower side, metres. Then the light stopped per
/// metre there, and how far away it is. Shapes smaller than `finest`, metres, are averaged.
vec4 fog_deep(FogStep here, vec2 flat_way, float far, float finest) {
	float part = (far - here.way.x) / max(here.way.z - here.way.x, 1e-3);
	vec4 bank = mix(here.from, here.to, part);
	float height = mix(here.way.y, here.way.w, part);
	float thin = 1.0 - smoothstep(0.002, 0.012, bank.b);
	float whole = bank.g - bank.r;
	// Nothing smaller than a pixel.
	finest = max(finest * length(flat_way), 0.0015 * far);
	bank = fog_torn(bank, fog_lumps(flat_way * far, bank.a, finest));
	if (here.sheet && far < FOG_FRAYED_TO) {
		float near = far / FOG_FRAYED_TO;
		bank.rg += (1.0 - near * near) * min(FOG_FRAYED * whole, FOG_FRAYED_MOST) * fog_frays(flat_way * far, height, max(0.003 * far, 0.7 * finest));
	}
	float high = here.wave * min(0.25 * (bank.g - max(bank.r, bank.g - 200.0)), FOG_WAVES);
	// Thin fog is torn.
	bank.b *= here.sheet ? 1.0 : mix(1.0, smoothstep(-0.7, 0.5, here.wave), thin);
	return vec4(bank.g + high - height, height - bank.r - 0.4 * high, bank.b, far);
}

/// The next distance to look at. They are the same in all directions, or the edges of clouds would look like combs.
/// `coarser`: how much longer the steps are.
float fog_next(float far, float coarser) {
	const float EVEN = FOG_NEAR / FOG_FAR;
	if (far < EVEN) {
		float near = FOG_NEAR * coarser;
		return (floor(far / near + 0.001) + 1.0) * near;
	}
	float each = log2(1.0 + FOG_FAR * coarser);
	return EVEN * exp2((floor(log2(far / EVEN) / each + 0.001) + 1.0) * each);
}

/// The fog between two distances on the way of a `ray`, with steps `coarser` than usual.
Fog through_fog(vec3 ray, float from, float to, float coarser) {
	Fog fog = Fog(vec2(0.0), 1.0, 0.0);
	if (fog_heights.z <= 0.0) {
		return fog;
	}
	float up = dot(ray, haze_up.xyz);
	vec2 flat_way = vec2(dot(ray, fog_east), dot(ray, fog_north));
	vec2 along = flat_way * fog_eye.z;
	// Only between the lowest and the highest of it.
	float over = haze_up.w - fog_heights.y;
	vec2 top = fog_reaches(over, up);
	float enters = over > 0.0 ? top.x : 0.0;
	float leaves = over > 0.0 ? max(top.y, top.x) : top.y;
	float under = haze_up.w - fog_heights.x;
	vec2 bottom = fog_reaches(under, up);
	if (under < 0.0) {
		enters = max(enters, bottom.y);
	} else {
		leaves = min(leaves, bottom.x);
	}
	leaves = min(leaves, enters + 150000.0);
	vec2 ways = textureLod(fog_ways, vec2(atan(flat_way.y, flat_way.x) / TAU, 0.5), 0.0).rg / max(length(flat_way), 1e-4);
	from = max(from, max(enters, ways.x));
	to = min(to, min(leaves, ways.y));
	if (from >= to) {
		return fog;
	}
	float sun_up = max(dot(haze_to_sun, haze_up.xyz), 0.0);
	float towards = dot(ray, haze_to_sun);
	// Sunlight that meets droplets for the first time goes on almost straight.
	const float G = 0.7;
	float glow = 0.25 * (1.0 - G * G) / pow(1.0 + G * G - 2.0 * G * towards, 1.5);
	float seen = 0.0;
	vec4 there = textureLod(fog_map, fog_eye.xy + along * from, 0.0);
	int looks = 0;
	float before = from;
	float z = fog_height(from, up);
	float step_from = enters;
	// The steps are the same whatever stands in the fog, or its outline would show.
	for (int i = 1; i <= FOG_STEPS && before < to; i++) {
		float so_far = float(i) / float(FOG_STEPS);
		float s = enters + (leaves - enters) * so_far * so_far * so_far;
		float step_long = s - step_from;
		step_from = s;
		if (s <= from) {
			continue;
		}
		s = min(s, to);
		float next = fog_height(s, up);
		vec4 there_next = textureLod(fog_map, fog_eye.xy + along * s, 0.0);
		// The part of this step that is as high as the layer, which runs straight between both ends.
		const vec2 WAVES = vec2(1.0, 0.4) * FOG_WAVES;
		vec2 crosses = before + (s - before) * fog_inside(vec2(there.g - z, z - there.r) + WAVES, vec2(there_next.g - next, next - there_next.r) + WAVES);
		if (max(there.b, there_next.b) > 1e-6 && crosses.y > crosses.x) {
			FogStep here = FogStep(there, there_next, vec4(before, z, s, next), 0.0, min(there.a, there_next.a) <= FOG_LUMPED);
			if (!here.sheet) {
				here.wave = fog_wave(fog_eye.xy + along * 0.5 * (before + s), step_long);
			}
			vec4 last = fog_deep(here, flat_way, crosses.x, 0.0);
			float stride = 0.0;
			// Whether the last look was inside a lump.
			bool met = false;
			while (last.w < crosses.y && fog.left >= 0.01) {
				looks++;
				float at = !here.sheet || looks > FOG_LOOKS ? crosses.y : met ? last.w + stride * FOG_GROWS : fog_next(last.w, coarser);
				at = min(at, crosses.y);
				stride = at - last.w;
				vec4 deep = fog_deep(here, flat_way, at, stride);
				vec2 inside = fog_inside(last.xy, deep.xy);
				bool some = inside.y > inside.x && max(last.z, deep.z) > 0.0;
				if (some && here.sheet && !met) {
					// Where does it begin? One sees little more than the surface of a dense cloud.
					for (int halved = 0; halved < FOG_HALVES; halved++) {
						float half_way = 0.5 * (last.w + deep.w);
						vec4 middle = fog_deep(here, flat_way, half_way, half_way - last.w);
						inside = fog_inside(last.xy, middle.xy);
						if (inside.y > inside.x && max(last.z, middle.z) > 0.0) {
							deep = middle;
						} else {
							last = middle;
						}
					}
					inside = fog_inside(last.xy, deep.xy);
					stride = deep.w - last.w;
				}
				met = some;
				vec4 enters_at = mix(last, deep, inside.x);
				vec4 leaves_at = mix(last, deep, inside.y);
				float depth_now = 0.5 * (enters_at.z + leaves_at.z) * (leaves_at.w - enters_at.w);
				if (some && depth_now > 0.0) {
					// One's look ends early in dense fog, on average here: that is the light to show.
					float ends = depth_now < 0.02 ? 0.5 : 1.0 / depth_now - 1.0 / (exp(min(depth_now, 50.0)) - 1.0);
					vec4 seen_at = mix(enters_at, leaves_at, ends);
					float stops = 1.0 - exp(-depth_now);
					float above = seen_at.z * max(seen_at.x, 0.0);
					float whole = above + seen_at.z * max(seen_at.y, 0.0);
					// Light that has bounced between droplets, as in `passes` of clouds.rs: more of it goes down than up.
					// Then that which has not yet.
					vec2 light = vec2(sun_up, 1.0) * (1.0 + up + FOG_BACK * (whole - above)) / (2.0 + FOG_BACK * whole);
					light.x += glow * exp(-above * fog_heights.w);
					fog.light += fog.left * stops * light;
					fog.far += fog.left * stops * seen_at.w;
					seen += fog.left * stops;
					fog.left *= 1.0 - stops;
				}
				last = deep;
			}
		}
		if (fog.left < 0.01) {
			break;
		}
		before = s;
		z = next;
		there = there_next;
	}
	fog.far = seen > 0.0 ? fog.far / seen : from;
	if (over > 0.0 && seen > 0.02 && sun_up > 0.0) {
		// The low sun shows the waves of its top. Further away, only the wide ones.
		vec2 at = fog_eye.xy + along * fog.far;
		float wide = max(FOG_FINE, 0.003 * fog.far / max(-up, 0.03));
		vec2 off = vec2(wide * fog_eye.z, 0.0);
		vec2 slope = vec2(fog_wave(at + off.xy, wide) - fog_wave(at - off.xy, wide), fog_wave(at + off.yx, wide) - fog_wave(at - off.yx, wide));
		slope *= FOG_WAVES / (2.0 * wide);
		vec4 bank = textureLod(fog_map, at, 0.0);
		if (bank.a <= FOG_LUMPED) {
			// The tops of its lumps.
			vec2 here = flat_way * fog.far;
			vec2 step_off = vec2(max(120.0, wide), 0.0);
			vec4 round_it = vec4(fog_torn(bank, fog_lumps(here + step_off.xy, bank.a, step_off.x)).g, fog_torn(bank, fog_lumps(here - step_off.xy, bank.a, step_off.x)).g,
					fog_torn(bank, fog_lumps(here + step_off.yx, bank.a, step_off.x)).g, fog_torn(bank, fog_lumps(here - step_off.yx, bank.a, step_off.x)).g);
			slope += (round_it.xz - round_it.yw) / (2.0 * step_off.x);
		}
		vec2 sun_flat = vec2(dot(haze_to_sun, fog_east), dot(haze_to_sun, fog_north));
		float facing = 1.0 - dot(slope, sun_flat) / max(sun_up, 0.15);
		fog.light *= mix(1.0, clamp(facing, 0.55, 1.6), 0.6);
	}
	fog.light *= FOG_SHINES;
	return fog;
}
