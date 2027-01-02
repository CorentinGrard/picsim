shader_type spatial;
// Paint of a glider. Also moves what moves: wings bend under load, rudders and ailerons turn on their hinges,
// airbrakes rise. Doing it here keeps every part on the bent wing.

#include "res://around.gdshaderinc"

group_uniforms paint;
uniform vec3 paint : source_color = vec3(0.86);
uniform vec3 trim : source_color = vec3(0.6, 0.05, 0.04);
uniform float rough = 0.3;
// How far the surface waves, as a slope: moulds, spars and fillers show in what it reflects.
uniform float waves = 0.0035;
uniform float metal = 0.0;
// 0 for glass fibre, 1 for fabric over ribs, 2 for sheets of metal.
uniform int skin = 0;
// What is painted in the trim colour: in front of this distance aft, beyond this distance out, a stripe, or everything.
uniform float nose_to = -1000.0;
// Height where that is so: lower down, the paint reaches further back, by so much for each metre.
uniform float nose_top = 0.0;
uniform float nose_lean = 0.8;
// Or it ends in a point on each side: how high that is, how far above and below it the paint ends straight, and how much further aft the
// point is, metres. Below 0, the second says that its edge bulges a little instead of being hollow.
uniform vec3 nose_point = vec3(0.0);
// On the rudder: above this height, and a thin line below that, or without one.
uniform float trim_above = 1000.0;
uniform bool trim_lined = true;
// Or along its rear edge: how far aft that is at height 0, how much further for each metre up, and how wide the paint is, metres:
// less than 0 if it is the front edge.
uniform vec3 trim_edge = vec3(0.0);
// The front edge goes on over the top: how high that is, and the radius of the corners there.
uniform vec2 trim_top = vec2(0.0);
// Or in rows from its top downwards: how high each is, the top, and its rear edge as above. Bars, or chequers as wide as high.
uniform vec4 rows = vec4(0.0);
uniform bool chequered = false;
uniform float tips_from = 1000.0;
// A patch on the wing: from and to, metres out, and how far aft the leading edge is at both.
uniform vec4 patch = vec4(0.0);
uniform bool stripe = false;
// How far aft the stripe goes, from 0 to 1: as far as the registration.
uniform float stripe_to = 0.93;
// Or a stripe as on a real one, through these places: aft, up and half its width, metres. The paint of the nose ends at its lower
// edge, unless that has a point. It is open between each pair of distances aft, as where a name is.
const int BENDS = 12;
uniform int stripe_bends = 0;
uniform vec3 stripe_at[2 * BENDS];
// One more in a colour of its own, whose places come after those of the first.
uniform bool second_stripe = false;
uniform vec3 second_colour : source_color = vec3(0.0);
// It may have a colour of its own, and then leaves a gap below the paint of the nose.
uniform bool stripe_other = false;
uniform vec3 stripe_colour : source_color = vec3(0.0);
// A thin line below it, and a gap between them.
uniform bool stripe_twice = false;
// It may turn up the fin: how far aft its middle is there at height 0, how much further for each metre up, and half its width.
uniform vec3 stripe_up = vec3(0.0);
// Two thin lines before the paint of the wing tips.
uniform bool tips_lined = false;
const int GAPS = 12;
uniform int stripe_gaps = 0;
uniform vec2 stripe_gap[GAPS];
// How much further aft a gap is for each metre up. With some, only the wide stripe is open, not the thin lines beside it.
uniform float gap_leans = 0.0;
// A stripe on the side of a detailed hull, that gets wider: its lower and upper edge, metres, where it starts and where it ends aft.
uniform vec3 band_from = vec3(0.0);
uniform vec3 band_to = vec3(0.0);
// Width of the dark line at the edge given by UV2.x, and how far it is from it, metres.
uniform float seam_at = 0.0;

// What is written on it, as in marks.gd: all in one picture. Where each one is on the glider, in the picture, and its ink and width.
group_uniforms marks;
const int MARKS = 2;
uniform sampler2D marks : source_color, filter_linear_mipmap_anisotropic, repeat_disable;
uniform vec4 mark_at[MARKS];
uniform vec4 mark_part[MARKS];
uniform vec4 mark_ink[MARKS];
uniform bool marks_below = false;

group_uniforms wear;
// How much wax, dust and grass sticks to it, from 0 to 1.
uniform float grime = 0.0;
// Openings below the hull: from and to, metres aft, half their width, and 1 if doors close it.
const int WELLS = 3;
uniform vec4 wells[WELLS];
// Two doors on the back of the hull, over an engine: from and to, metres aft, and half their width at both. And the rows of slots along
// their edges: from and to.
uniform vec4 engine = vec4(0.0);
const int ROWS = 2;
uniform int engine_slots = 0;
uniform vec2 engine_slot[ROWS];
// Corners of a small window on each side behind the canopy, in order around it: metres aft and up.
uniform bool windowed = false;
uniform vec2 window[4];
// Hole in the nose: metres aft and up, and its radius.
uniform vec3 inlet = vec3(0.0);
// Openings for the airbrakes: from and to, metres out, and how far aft their middle is at both. Whether they are open, above and
// below the wing.
uniform vec4 slot = vec4(0.0);
uniform bool slot_above = false;
uniform bool slot_below = false;
// Half of how wide it is, metres, and how dark inside.
uniform vec2 slot_form = vec2(0.0255, 1.0);
// Where white tape covers the gap between wing and hull, metres out.
uniform float tape_at = 0.0;

group_uniforms shape;
uniform float half_span = 7.5;
// Only wings bend: factors of u², u³, u⁴ and u⁵ in the height of each one, metres, where u is a part of its span.
uniform vec4 bent_left = vec4(0.0);
uniform vec4 bent_right = vec4(0.0);
uniform vec3 hinge_at = vec3(0.0);
uniform vec3 hinge_along = vec3(1.0, 0.0, 0.0);
// Radians.
uniform float turned = 0.0;
uniform vec3 moved = vec3(0.0);

varying vec3 place;
varying vec3 at_world;
// How much this side of the part looks up, before it turns or bends.
varying float faces_up;

vec3 turn(vec3 v, vec3 axis, float angle) {
	return v * cos(angle) + cross(axis, v) * sin(angle) + axis * dot(axis, v) * (1.0 - cos(angle));
}

void vertex() {
	place = VERTEX;
	faces_up = NORMAL.y;
	if (turned != 0.0) {
		VERTEX = hinge_at + turn(VERTEX - hinge_at, hinge_along, turned);
		NORMAL = turn(NORMAL, hinge_along, turned);
	}
	VERTEX += moved;
	vec4 bent = VERTEX.x < 0.0 ? bent_left : bent_right;
	if (bent != vec4(0.0)) {
		float u = abs(VERTEX.x) / half_span;
		vec4 powers = vec4(1.0, u, u * u, u * u * u) * u;
		float slope = dot(bent, powers * vec4(2.0, 3.0, 4.0, 5.0)) / half_span * sign(VERTEX.x);
		VERTEX.y += dot(bent, powers) * u;
		NORMAL = normalize(vec3(NORMAL.x - slope * NORMAL.y, NORMAL.y + slope * NORMAL.x, NORMAL.z));
	}
	at_world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

// Slopes of long, irregular waves in the surface.
vec3 uneven(vec3 p) {
	vec3 a = sin(p.yzx * vec3(17.0, 23.0, 5.1) + p.zxy * vec3(9.0, 3.7, 13.0));
	vec3 b = sin(p.zxy * vec3(31.0, 11.0, 41.0) + p * vec3(7.3, 6.1, 19.0) + 1.7);
	return a * 0.65 + b * 0.35;
}

// 1 where `x` is above `edge`, without jagged edges.
float beyond(float edge, float x) {
	float soft = max(fwidth(x), 1e-5);
	return smoothstep(edge - 0.5 * soft, edge + 0.5 * soft, x);
}

// A dark line this wide around 0, that fades instead of flickering when it gets thinner than a pixel.
float line(float x, float wide) {
	float soft = max(fwidth(x), 1e-5);
	return (1.0 - smoothstep(0.5 * wide, 0.5 * wide + soft, abs(x))) * min(1.0, wide / soft);
}

// 1 in every other row of this height, beginning with the first.
float every_other(float x, float high) {
	float part = fract(x / (2.0 * high));
	float inside = (0.25 - min(abs(part - 0.25), 1.0 - abs(part - 0.25))) * 2.0 * high;
	float soft = max(fwidth(x), 1e-5);
	return clamp(0.5 + inside / soft, 0.0, 1.0);
}

// Height and half width of the stripe, this far aft.
vec2 stripe_here(float aft, int first) {
	vec3 before = stripe_at[first];
	for (int i = 1; i < stripe_bends; i++) {
		vec3 next = stripe_at[first + i];
		if (aft < next.x || i == stripe_bends - 1) {
			return mix(before.yz, next.yz, clamp((aft - before.x) / (next.x - before.x), 0.0, 1.0));
		}
		before = next;
	}
	return before.yz;
}

// How far above the middle of the first stripe this is. On the fin, as far as it is ahead of its middle there.
float above_stripe(vec2 here) {
	float up = place.y - here.x;
	if (stripe_up.z > 0.0) {
		return min(up, (stripe_up.x + stripe_up.y * place.y - place.z) * here.y / stripe_up.z);
	}
	return up;
}

// How much of a stripe is here, which is half as wide and has its middle so far below: see above. Where it has no width, only the
// paint of the nose ends.
float on_stripe(float up, float wide, int first) {
	if (wide < 0.0008) {
		return 0.0;
	}
	float ended = first == 0 && stripe_up.z > 0.0 ? 0.0 : beyond(stripe_at[first + stripe_bends - 1].x, place.z);
	return (1.0 - beyond(wide, abs(up))) * beyond(stripe_at[first].x, place.z) * (1.0 - ended);
}

// Lays what is written over the colour.
vec3 written(vec3 colour) {
	for (int i = 0; i < MARKS; i++) {
		if (mark_at[i].w <= 0.0) {
			continue;
		}
		vec2 at;
		float hidden = 0.0;
		if (marks_below) {
			// Read from below, with its head at the leading edge.
			at.x = abs(place.x) - mark_at[i].x;
			at.y = place.z - mark_at[i].y - mark_at[i].z * at.x;
			hidden = step(-0.2, faces_up);
		} else {
			at.x = place.z - mark_at[i].x;
			at.y = mark_at[i].y + mark_at[i].z * at.x - place.y;
		}
		at = vec2(at.x / mark_ink[i].w, at.y / mark_at[i].w + 0.5);
		// From nose to tail on the left side, and the other way on the right one.
		if (!marks_below && place.x > 0.0) {
			at.x = 1.0 - at.x;
		}
		vec4 ink = texture(marks, mark_part[i].xy + at * mark_part[i].zw);
		vec2 inside = step(vec2(0.0), at) * step(at, vec2(1.0));
		colour = mix(colour, ink.rgb * mark_ink[i].rgb, ink.a * inside.x * inside.y * (1.0 - hidden));
	}
	return colour;
}

// Thin streaks along the flow, in patches, more of them below.
float dirt(vec3 p) {
	float streaks = 0.5 + 0.5 * sin(p.x * 61.0 + 1.3 * sin(p.z * 2.1)) * sin(p.y * 83.0 + 1.1 * sin(p.z * 1.7 + 1.0));
	float patches = 0.6 + 0.4 * sin(p.x * 5.3 + p.z * 2.9) * sin(p.y * 7.1 - p.z * 1.9 + 0.7);
	return grime * mix(1.0, 0.12, smoothstep(-0.9, 0.3, faces_up)) * mix(0.35, 1.0, streaks) * patches;
}

// How deep this is inside an opening below the hull, from 0 to 1 (x), and how much of its edge is here (y).
vec2 opening() {
	vec2 found = vec2(0.0);
	for (int i = 0; i < WELLS; i++) {
		vec4 well = wells[i];
		if (well.y <= well.x || faces_up > -0.05) {
			continue;
		}
		const float ROUND = 0.03;
		vec2 off = abs(vec2(place.x, place.z - 0.5 * (well.x + well.y))) - vec2(well.z, 0.5 * (well.y - well.x)) + ROUND;
		float far = length(max(off, 0.0)) + min(max(off.x, off.y), 0.0) - ROUND;
		found.y = max(found.y, line(far, 0.004));
		if (well.w > 0.5) {
			// The gap between two doors.
			found.y = max(found.y, line(place.x, 0.003) * (1.0 - beyond(0.0, far)));
		} else {
			found.x = max(found.x, 1.0 - beyond(0.0, far));
		}
	}
	return found;
}

// How deep this is inside a slot beside the doors over an engine, from 0 to 1 (x), and how much of the edge of a door is here (y).
vec2 over_engine() {
	if (engine.y <= engine.x || faces_up < 0.05) {
		return vec2(0.0);
	}
	float half_wide = mix(engine.z, engine.w, clamp((place.z - engine.x) / (engine.y - engine.x), 0.0, 1.0));
	vec2 off = abs(vec2(place.x, place.z - 0.5 * (engine.x + engine.y))) - vec2(half_wide, 0.5 * (engine.y - engine.x));
	float far = max(off.x, off.y);
	float edge = max(line(far, 0.003), line(place.x, 0.003) * (1.0 - beyond(0.0, far)));
	float hole = 0.0;
	for (int i = 0; i < engine_slots; i++) {
		vec2 row = engine_slot[i];
		float on = beyond(row.x, place.z) * (1.0 - beyond(row.y, place.z)) * beyond(0.004, off.x) * (1.0 - beyond(0.030, off.x));
		// Thin bars between them.
		float bars = (place.z - row.x) / 0.075;
		float bar = (1.0 - beyond(0.045, abs(fract(bars + 0.5) - 0.5))) * (1.0 - smoothstep(0.15, 0.5, fwidth(bars)));
		hole = max(hole, on * (1.0 - 0.55 * bar));
	}
	return vec2(hole, edge * (1.0 - hole));
}

// How much of the window behind the canopy is here (x), and how much of the seal around it (y).
vec2 behind_canopy() {
	if (!windowed) {
		return vec2(0.0);
	}
	vec2 at = place.zy;
	float away = 1000.0;
	float side = 1.0;
	for (int i = 0; i < 4; i++) {
		vec2 from = window[i];
		vec2 along = window[(i + 3) % 4] - from;
		vec2 off = at - from;
		away = min(away, length(off - along * clamp(dot(off, along) / dot(along, along), 0.0, 1.0)));
		// Crossing an edge changes the side.
		bvec3 turns = bvec3(at.y >= from.y, at.y < from.y + along.y, along.x * off.y > along.y * off.x);
		side *= all(turns) || all(not(turns)) ? -1.0 : 1.0;
	}
	// Round corners.
	float far = side * away - 0.014;
	return vec2(1.0 - beyond(0.0, far), line(far - 0.006, 0.006));
}

void fragment() {
	float further = nose_lean * max(nose_top - place.y, 0.0);
	if (nose_point.z > 0.0) {
		float away = min(abs((place.y - nose_point.x) / nose_point.y), 1.0);
		further = nose_point.z * (nose_point.y < 0.0 ? 1.0 - pow(away, 1.2) : (1.0 - away) * (1.0 - away));
	}
	float trimmed = max(1.0 - beyond(nose_to, place.z - further), beyond(tips_from, abs(place.x)));
	if (tips_lined) {
		float before = tips_from - abs(place.x);
		trimmed = max(trimmed, max(line(before - 0.045, 0.009), line(before - 0.095, 0.009)));
	}
	if (trim_above < 100.0) {
		trimmed = max(trimmed, max(beyond(trim_above, place.y), trim_lined ? line(place.y - trim_above + 0.035, 0.014) : 0.0));
	}
	if (trim_edge.z != 0.0) {
		float inside = (trim_edge.x + trim_edge.y * place.y - place.z) * sign(trim_edge.z);
		float wide = abs(trim_edge.z);
		if (trim_top.x > 0.0) {
			float below = trim_top.x - place.y;
			float corner = trim_top.y;
			inside = max(inside, below) < corner ? corner - length(vec2(corner - inside, corner - below)) : min(inside, below);
		}
		trimmed = max(trimmed, max(1.0 - beyond(wide, inside), line(inside - wide - 0.024, 0.006)));
	}
	if (rows.x > 0.0) {
		float down = every_other(rows.y - place.y, rows.x);
		float ahead = every_other(rows.z + rows.w * place.y - place.z, rows.x);
		trimmed = chequered ? mix(ahead, 1.0 - ahead, down) : down;
	}
	if (patch.y > patch.x) {
		float out_there = abs(place.x);
		float behind = place.z - mix(patch.z, patch.w, (out_there - patch.x) / (patch.y - patch.x));
		trimmed = max(trimmed, beyond(patch.x, out_there) * (1.0 - beyond(patch.y, out_there)) * (1.0 - beyond(0.13, behind)));
	}
	float other = 0.0;
	float second = 0.0;
	if (stripe_bends > 1) {
		vec2 here = stripe_here(place.z, 0);
		if (nose_point.z <= 0.0) {
			trimmed *= beyond(stripe_other ? here.x + 1.8 * here.y : here.x - here.y, place.y);
		}
		float up = above_stripe(here);
		float on = on_stripe(up, here.y, 0);
		if (stripe_twice) {
			on *= 1.0 - beyond(-0.70 * here.y, up) * (1.0 - beyond(-0.42 * here.y, up));
		}
		if (second_stripe) {
			vec2 there = stripe_here(place.z, BENDS);
			second = on_stripe(place.y - there.x, there.y, BENDS);
		}
		for (int i = 0; i < stripe_gaps; i++) {
			float aft = place.z - gap_leans * up;
			float open = 1.0 - beyond(stripe_gap[i].x, aft) * (1.0 - beyond(stripe_gap[i].y, aft));
			if (gap_leans > 0.0) {
				on *= stripe_twice ? max(open, 1.0 - beyond(-0.56 * here.y, up)) : open;
			} else {
				on *= open;
				second *= open;
			}
		}
		if (stripe_other) {
			other = on;
		} else {
			trimmed = max(trimmed, on);
		}
	}
	if (stripe) {
		// Along the hull at half its height, thinner to the rear. UV holds distance aft and height from 0 to 1.
		float wide = mix(0.05, 0.03, UV.x);
		trimmed = max(trimmed, (1.0 - beyond(wide, abs(UV.y - 0.52))) * (1.0 - beyond(stripe_to, UV.x + 0.35 * abs(UV.y - 0.52))));
	}
	if (band_to.x > band_from.x) {
		vec2 edges = mix(band_from.yz, band_to.yz, (place.z - band_from.x) / (band_to.x - band_from.x));
		trimmed = max(trimmed, beyond(edges.x, place.y) * (1.0 - beyond(edges.y, place.y)) * beyond(band_from.x, place.z) * (1.0 - beyond(band_to.x, place.z - 1.6 * (place.y - band_to.y))));
	}
	vec3 colour = written(mix(mix(mix(paint, trim, trimmed), second_colour, second), stripe_colour, other));
	float dark = line(UV2.x - seam_at, 0.0035);
	if (skin == 1) {
		// Fabric sinks a little between the ribs.
		float ribs = place.x / 0.30;
		float faded = 1.0 - smoothstep(0.2, 0.7, fwidth(ribs));
		colour *= 1.0 - 0.05 * faded * smoothstep(0.35, 0.5, abs(fract(ribs) - 0.5));
	} else if (skin == 2) {
		float sheets = abs(fract(place.x / 0.9) - 0.5) * 0.9;
		dark = max(dark, 0.4 * line(0.45 - sheets, 0.004));
	}
	if (tape_at > 0.0) {
		float on = beyond(tape_at, abs(place.x)) * (1.0 - beyond(tape_at + 0.038, abs(place.x)));
		colour = mix(colour, vec3(0.86, 0.87, 0.88), 0.55 * on);
		dark = max(dark, 0.22 * max(line(abs(place.x) - tape_at, 0.0015), line(abs(place.x) - tape_at - 0.038, 0.0015)));
	}
	vec2 well = opening();
	vec2 above_engine = over_engine();
	dark = max(dark, max(well.y, 0.8 * above_engine.y));
	float hole = max(well.x, 0.96 * above_engine.x);
	if (inlet.z > 0.0 && place.z < inlet.x + 0.15) {
		hole = max(hole, 1.0 - beyond(inlet.z, length(vec2(place.x, place.y - inlet.y))));
	}
	if (faces_up > 0.0 ? slot_above : slot_below) {
		float along = abs(place.x);
		float off = abs(place.z - mix(slot.z, slot.w, (along - slot.x) / (slot.y - slot.x)));
		hole = max(hole, beyond(slot.x, along) * (1.0 - beyond(slot.y, along)) * (1.0 - beyond(slot_form.x, off)) * slot_form.y);
	}
	colour *= mix(vec3(1.0), vec3(0.62, 0.55, 0.43), dirt(place));
	// It is dark behind the small window, which shines like the canopy.
	vec2 pane = behind_canopy();
	dark = max(dark, 0.9 * pane.y) * (1.0 - pane.x);
	colour = mix(colour, vec3(0.022, 0.025, 0.028), pane.x);
	ALBEDO = colour * (1.0 - 0.75 * dark) * (1.0 - 0.97 * hole);
	ROUGHNESS = mix(mix(rough, 0.04, pane.x), 1.0, hole);
	METALLIC = metal * (1.0 - trimmed) * (1.0 - hole) * (1.0 - pane.x);
	// What the polished surface reflects, and the light from the sky above and from the ground below.
	NORMAL = normalize(NORMAL + (VIEW_MATRIX * vec4(mat3(MODEL_MATRIX) * uneven(place) * waves, 0.0)).xyz);
	vec3 outwards = normalize((INV_VIEW_MATRIX * vec4(NORMAL, 0.0)).xyz);
	vec3 ray = from_eye(VIEW, INV_VIEW_MATRIX);
	RADIANCE = vec4(world_seen(at_world, reflect(ray, outwards), rough * rough) * (1.0 - hole), 1.0);
	IRRADIANCE = vec4(light_around(outwards) * (1.0 - 0.8 * hole), 1.0);
}
