// Air is simulated in a square, and the same clouds come back square after square: seen from high up, they would stand
// in rows. Far from the eye, their copies are moved a little, each its own way, and some lose their smallest clouds.
// Near the eye nothing changes: clouds stay on top of their lift, and come back there as one gets closer.

/// So many squares until the same again, as `SQUARES` in clouds.rs.
const float BEND_TURN = 6.28318530718 / 64.0;
/// How far they move, in squares. How they move apart must stay less than half of that.
const float BEND = 0.15;

/// It begins and is complete at these distances from the eye, in squares.
const float BEND_FROM = 0.6;
const float BEND_WHOLE = 2.2;

/// The country, where cumulus differ from those around the glider: height of their bases, and how far thermals go on
/// above them, metres (see `Sky` in local.rs).
global uniform sampler2D cloud_country : filter_linear, repeat_disable;
/// The same two numbers around the glider, and what makes as many clouds as there, at least.
global uniform vec2 cloud_here;
const float SOME_CLOUDS = 200.0;
/// Over fog, the second number is lower by up to `FOGGY`, as in local.rs. Clouds end sooner there.
const float FOGGY = 5000.0;

/// What part of the clouds is missing at a place on the map of the country, from 0 to 1, and how much higher they are, so
/// many squares `away`.
vec2 elsewhere(vec2 at, float away) {
	vec2 there = textureLod(cloud_country, at, 0.0).rg;
	float grown = smoothstep(BEND_FROM, BEND_WHOLE, away);
	float stand = clamp(there.y / max(cloud_here.y, SOME_CLOUDS), 0.0, 1.0);
	float foggy = smoothstep(0.4, 0.9, -there.y / FOGGY) * smoothstep(BEND_FROM, BEND_FROM + 0.3, away);
	return vec2(max((1.0 - stand) * (1.0 - stand) * grown, foggy), (there.x - cloud_here.x) * grown);
}

/// How far from its place what shows at `at` is, eastwards and northwards, and how much clouds shrink there, from 0 to 1.
/// Places and the distance from the eye are in squares.
vec3 bend(vec2 at, float away) {
	float grown = smoothstep(BEND_FROM, BEND_WHOLE, away);
	vec4 a = sin(BEND_TURN * vec4(20.0 * at.y + 9.0, 13.0 * at.x + 11.0 * at.y + 23.0, 19.0 * at.x + 41.0, 14.0 * at.y - 12.0 * at.x + 5.0));
	return grown * vec3(BEND * (a.xz + 0.6 * a.yw), smoothstep(-0.3, 1.0, 0.6 * (a.y - a.w) + 0.4 * a.x * a.z));
}
