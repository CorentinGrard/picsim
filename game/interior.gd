class_name Interior
extends RefCounted
## The inside of any glider, made from the hull that flies: lining, seats, boards, levers, pedals and the frame of the canopy, all
## around people of real size. The people are placed first: eyes below the canopy, hips on the seat, and from there where hands
## and feet get to. Then come the things that they hold and sit on.
##
## What a type has of its own is in `Boards`. Everything else is estimated, by how its hull is built.

## For whoever sits in it, for a page that shows the glider, or for a small picture, in which nobody sees a lever.
enum Care { FLIGHT, PAGE, SKETCH }

## How high a bob reaches above the eyes, with some room below the canopy.
const HAT: Array[Vector2] = [Vector2(-0.09, 0.055), Vector2(-0.03, 0.12), Vector2(0.03, 0.142), Vector2(0.12, 0.142), Vector2(0.18, 0.12), Vector2(0.23, 0.05)]
## How far the hips are above the hull, on seat and shell.
const ABOVE_FLOOR := 0.123
## How deep whoever sits there sinks into the seat, metres.
const SINKS := 0.025
## The rear of a seated person who leans back as little as possible: above the hips, and behind them.
const REAR: Array[Vector2] = [Vector2(-0.10, 0.06), Vector2(-0.05, 0.110), Vector2(0.0, 0.135), Vector2(0.05, 0.166), Vector2(0.10, 0.196), Vector2(0.15, 0.226), Vector2(0.20, 0.254), Vector2(0.25, 0.280), Vector2(0.30, 0.298), Vector2(0.35, 0.306), Vector2(0.40, 0.306), Vector2(0.45, 0.300)]
## How far the inner side of the lining is from the outside of the hull.
const SKIN := 0.016
## How far the ball of a foot moves a pedal each way, metres: it tilts the pedal, and the ankle hardly moves. The sole turns so much.
const PEDALS := 0.040
const ANKLES := 0.008
const SOLES := 0.27
## How far the airbrake lever and the others go, metres.
const BRAKE := 0.19
## The rod of the airbrake lever slides in a tube on the wall: so far ahead of the closed grip that starts, and the rod, and there the
## tube ends.
const TUBE := 0.262
const ROD := 0.248
const MOUTH := 0.030
const TRIM := 0.045
## What is too thin for the shadows that the sun draws, which would be ragged.
const THIN := "thin"
const FLAPS := 0.16
const WHEEL := 0.17

## Colour, how dull it is, how much like metal, then which tiny bumps it has, how wide they are and how deep.
const LOOKS := {
	gelcoat = [Color(0.72, 0.72, 0.70), 0.42, 0.0], carpet = [Color(0.30, 0.305, 0.315), 0.97, 0.0, "cloth", 0.020, 0.55], cowl = [Color(0.115, 0.115, 0.12), 0.72, 0.0, "leather", 0.050, 0.30],
	board = [Color(0.17, 0.172, 0.178), 0.62, 0.0, "leather", 0.012, 0.14], fabric = [Color(0.30, 0.31, 0.34), 0.95, 0.0, "cloth", 0.020, 0.45], leather = [Color(0.075, 0.072, 0.07), 0.60, 0.0, "leather", 0.045, 0.45],
	rubber = [Color(0.045, 0.045, 0.047), 0.78, 0.0, "leather", 0.020, 0.18], metal = [Color(0.66, 0.67, 0.68), 0.34, 0.85], dark = [Color(0.055, 0.055, 0.06), 0.50, 0.0],
	white = [Color(0.80, 0.80, 0.78), 0.38, 0.0], frame = [Color(0.78, 0.78, 0.76), 0.35, 0.0], blue = [Color(0.03, 0.17, 0.60), 0.40, 0.0], green = [Color(0.03, 0.38, 0.13), 0.40, 0.0], yellow = [Color(0.90, 0.64, 0.03), 0.40, 0.0],
	red = [Color(0.66, 0.035, 0.025), 0.40, 0.0], webbing = [Color(0.10, 0.13, 0.22), 0.90, 0.0, "cloth", 0.012, 0.50], tubes = [Color(0.36, 0.42, 0.40), 0.40, 0.0], plywood = [Color(0.56, 0.37, 0.20), 0.46, 0.0, "cloth", 0.09, 0.10],
	linen = [Color(0.60, 0.56, 0.47), 0.95, 0.0, "cloth", 0.016, 0.35], primer = [Color(0.45, 0.50, 0.45), 0.55, 0.0], light = [Color(0.85, 0.85, 0.82), 0.5, 0.0],
	pane = [Color(0.42, 0.45, 0.47), 0.12, 0.0],
}
## What the light sends on: what one sees of a colour is brighter than what it is.
const BRIGHT := {gelcoat = 0.62, carpet = 0.10, cowl = 0.03, board = 0.06, fabric = 0.12, plywood = 0.30, linen = 0.40, primer = 0.30, frame = 0.6, white = 0.6, light = 0.6, metal = 0.4, person = 0.25}

var forms := Forms.new()
## Each with the points that its person and its controls need.
var seats: Array[Dictionary] = []
## Holes of the boards: `size`, `wide` and `at`, relative to the glider.
var holes := {}
## The same for the board that has room for a flight computer, if there is one.
var beside_holes := {}
## Holes that found no place, and how much is missing, metres.
var crowded := {}
## The nodes that were made, by name.
var parts := {}
var _of: GliderModel
var _spec: Dictionary
var _flaps: PackedFloat64Array
var _folds := false
var _open := false
var _from := 0.0
var _to := 0.0
static var _materials := {}


## How far a point is inside the hull, to the side, metres. Above the edge of an open cockpit, there is nothing in the way.
func room_at(at: Vector3) -> float:
	if _of.is_open() and at.y > _of.sill_at(at.z):
		return 1.0
	return _of.section_at(at.z).half_at(at.y) - absf(at.x)


func _init(model: GliderModel, id: String, flaps: PackedFloat64Array, folds: bool) -> void:
	_of = model
	# Its own, since holes move to where there is room.
	_spec = Boards.of(id).duplicate(true)
	_flaps = flaps
	_folds = folds
	_open = model.is_open()
	var glass := model.edge()
	_from = glass[0].x
	_to = glass[-1].x
	for eye in model.eyes():
		# Whoever can stretch the legs, or else the one who can do so most.
		var best := {stretched = 0.0}
		for who in Person.on_seat(id, seats.map(func(seat: Dictionary) -> String: return seat.who)):
			var seat := _seat(eye, seats.size(), who)
			if seat.stretched > best.stretched:
				best = seat
			if best.stretched > 0.92:
				break
		seats.append(best)
	forms.eye = seats[0].sits


# --- The hull ---------------------------------------------------------------------------------------------

func _point(aft: float, angle: float, inside: float) -> Vector3:
	var at := _of.section_at(aft).point(angle, inside)
	return Vector3(at.x, at.y, aft)


## Where the right side is this high.
func _angle(aft: float, up: float) -> float:
	return _of.section_at(aft).angle_at(up)


## How far from the middle the inner side of the hull is at this height.
func _wall(aft: float, up: float, inside := SKIN) -> float:
	return _point(aft, _angle(aft, up), inside).x


## The lowest and the highest place that far from the middle.
func _floor(aft: float, aside: float) -> float:
	return _of.section_at(aft).lower_at(aside, SKIN)


func _roof(aft: float, aside: float) -> float:
	return _of.section_at(aft).upper_at(aside)


# --- People first -----------------------------------------------------------------------------------------

func _seat(eye: Vector3, number: int, who: String) -> Dictionary:
	var sits := eye
	if not _open:
		for part in HAT:
			sits.y = minf(sits.y, _roof(eye.z + part.x, absf(eye.x) + 0.05) - part.y)
	var hips := Vector3(eye.x, 0, eye.z - 0.30)
	var most := Person.eyes_over_hips(who, Person.LEANS.x).x
	var leans := 0.0
	for turn in 4:
		hips.y = maxf(_floor(hips.z, absf(eye.x) + 0.12) + ABOVE_FLOOR, sits.y - most)
		leans = Person.lean_for(who, sits.y - hips.y)
		var over := Person.eyes_over_hips(who, leans)
		hips.y = sits.y - over.x
		hips.z = sits.z - over.y
	var seat := {eye = eye, who = who, sits = sits, hips = hips, number = number, leans = leans, prefix = "" if number == 0 else "rear_"}
	# The stick, as long as the hand needs that rests on the thigh.
	seat.stick = Vector3(eye.x, maxf(hips.y - 0.125, _floor(hips.z - 0.25, absf(eye.x)) + 0.02), hips.z - 0.250)
	seat.grip = Vector3(eye.x, hips.y + 0.175, hips.z - 0.205)
	# Nearer to those who lean back, so that they reach it right forward and to the left.
	for turn in 14:
		if _reached(seat, 1.0, Crew.on_stick(seat, Crew.tilt_of(-1.0, -1.0)).origin):
			break
		seat.stick.z += 0.01
		seat.grip.z += 0.01
	# Feet where the legs are bent a little, if the hull has room for them there. Pedals can be set for short legs.
	var legs: float = Person.LIMBS[who][2] + Person.LIMBS[who][3]
	var far := 0.965 * legs
	var foot := hips - Vector3(0, 0, 0.7)
	while far > 0.45:
		for turn in 3:
			foot.y = maxf(_floor(foot.z, absf(eye.x) + 0.10) + 0.090, hips.y - 0.42)
			foot.z = hips.z - sqrt(maxf(far * far - (hips.y - foot.y) * (hips.y - foot.y), 0.04))
		var toes := foot.z - 0.13
		if _of.hull_at(toes).y > absf(eye.x) + 0.130 and _pedals_apart(eye, foot) > 0.057 and _roof_inside(toes) > _floor(toes, absf(eye.x) + 0.10) + 0.25:
			break
		far -= 0.01
	if number > 0 and eye.x == 0.0:
		# Beside the seat in front.
		foot.z = maxf(foot.z, seats[0].hips.z + 0.10)
	seat.foot = foot
	seat.stretched = hips.distance_to(foot) / legs
	seat.knee = _knee(who, hips + Vector3(0, -0.015, 0), foot)
	# Knees go aside as far as the walls let them, so that they hide less of the board.
	var low := (seat.knee as Vector3).lerp(foot, 0.1)
	var bent: float = maxf(seat.knee.y - lerpf(hips.y, foot.y, 0.48), 0.05)
	# Their strap hangs lower than the foot.
	seat.wide = clampf(_pedals_apart(eye, foot, 0.035), 0.056, 0.112)
	var straight := lerpf(0.112, seat.wide, 0.48)
	seat.aside = clampf((_wall(low.z, low.y) - absf(eye.x) - straight - 0.078) / bent, 0.12, 0.60)
	seat.knee.y -= bent * (1.0 - cos(atan(seat.aside)))
	seat.apart = straight + bent * sin(atan(seat.aside))
	# In front of the hand with the stick right forward, and above the knees.
	var board := minf(hips.z - 0.385, eye.z - 0.56)
	seat.board = Vector3(eye.x, 0, board)
	return seat


## How far the pedals can be from the middle where the nose is narrow: at the height of the toes and so far under the foot, also right forward.
func _pedals_apart(eye: Vector3, foot: Vector3, under := 0.02) -> float:
	var tip := foot.z - 0.165 - PEDALS
	return minf(_wall(tip, foot.y + 0.11), _wall(tip, foot.y - under)) - absf(eye.x) - 0.053


## Where the knee comes.
static func _knee(who: String, hip: Vector3, foot: Vector3) -> Vector3:
	var upper: float = Person.LIMBS[who][2]
	var lower: float = Person.LIMBS[who][3]
	var far := clampf(hip.distance_to(foot), 0.1, upper + lower - 0.007)
	var way := (foot - hip).normalized()
	var along := (upper * upper - lower * lower + far * far) / (2.0 * far)
	return hip + way * along + (Vector3.UP - way * way.y).normalized() * sqrt(maxf(upper * upper - along * along, 0.0))


## Whether a wrist gets there, on the right (1) or on the left (-1), with the shoulder a little forward.
func _reached(seat: Dictionary, hand: float, wrist: Vector3) -> bool:
	var shoulder: Vector3 = seat.hips + Basis(Vector3.RIGHT, seat.leans) * Vector3(hand * 0.185, 0.381 + 0.095 * seat.leans, 0.206 + 0.088 * seat.leans)
	return shoulder.distance_to(wrist) < Person.LIMBS[seat.who][0] + Person.LIMBS[seat.who][1] + Person.GIVES * 0.6


## How high feet can go. In front of the board they may be under the glass, below the cowl.
func _roof_inside(aft: float) -> float:
	return _of.hull_at(aft).x + _of.hull_at(aft).z - (0.045 if aft > _from and not _open else 0.02)


## The rear of whoever sits there, further back by so much: from below to the shoulders.
func _back(seat: Dictionary, off: float, from := 0, to := REAR.size()) -> PackedVector3Array:
	var turn := Basis(Vector3.RIGHT, seat.leans)
	var line := PackedVector3Array()
	for i in range(from, to):
		var a := REAR[maxi(i - 1, 0)]
		var b := REAR[mini(i + 1, REAR.size() - 1)]
		var out := Vector2(a.x - b.x, b.y - a.y).normalized()
		line.append(seat.hips + turn * Vector3(0, REAR[i].x + minf(out.x, 0.0) * off, REAR[i].y + absf(out.y) * off))
	return line


# --- All of it --------------------------------------------------------------------------------------------

## `care`: how much of it, and how well its light is worked out.
func build(parent: Node3D, people: Array[Person], care := Care.FLIGHT) -> void:
	forms.light.rough = care != Care.FLIGHT
	_lining()
	if care == Care.SKETCH:
		for seat in seats:
			_head_rest(seat, _seat_line(seat, 0.030))
	else:
		for seat in seats:
			_seat_of(seat)
			_stick(seat)
			_pedals(seat)
		_consoles()
		for seat in seats:
			if seat.eye.x <= 0.0:
				_levers(seat)
	_rim()
	_boards()
	if care != Care.SKETCH:
		_details()
	for person in people:
		forms.light.add(person.faces(), BRIGHT.person)
	forms.gather(BRIGHT, THIN)
	parts = forms.finish(parent, material)
	parts[Forms.STILL].name = "interior"
	if parts.has(THIN):
		parts[THIN].cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var box := AABB(Vector3(-0.6, seats[0].hips.y - 0.3, _from - 0.5), Vector3.ZERO).expand(Vector3(0.6, seats[0].sits.y + 0.25, _to + 0.1))
	var field: Texture3D = forms.light.field(box.position, box.end, 10, 10, clampi(roundi(box.size.z / 0.09), 12, 40))
	for person in people:
		person.lit_by(field, box)


## Not at all in front of a real cockpit.
func set_shown(shown: bool) -> void:
	for part: Node3D in parts.values():
		part.visible = shown and not part.has_meta("hidden")


func material(look: String) -> ShaderMaterial:
	var given: Array = LOOKS[look].duplicate()
	if _spec.get("colours", {}).has(look):
		given[0] = Color.html(_spec.colours[look])
	var key := "%s %s %s" % [look, given[0], _of.studio]
	if not _materials.has(key):
		var made := ShaderMaterial.new()
		made.shader = preload("res://interior.gdshader")
		made.set_shader_parameter("studio", _of.studio)
		for pair: Array in [["colour", given[0]], ["rough", given[1]], ["metal", given[2]]]:
			made.set_shader_parameter(pair[0], pair[1])
		if given.size() > 3:
			made.set_shader_parameter("grain", load("res://models/" + given[3] + ".png"))
			made.set_shader_parameter("grain_wide", given[4])
			made.set_shader_parameter("grain_deep", given[5])
		_materials[key] = made
	return _materials[key]


## How its walls and its seats look.
func _style() -> String:
	return _spec.get("style", {wood = "tubes", metal = "metal"}.get(_of.build_kind(), "shell"))


func _rest_height(seat: Dictionary) -> float:
	return seat.hips.y + 0.085


# --- Walls ------------------------------------------------------------------------------------------------

func _lining() -> void:
	var style := _style()
	var walls: String = {tubes = "linen", metal = "primer", ply = "plywood"}.get(style, "carpet")
	var front := maxf(front_wall(), _of.first_ring() + 0.12)
	var rows: Array[PackedVector3Array] = []
	var steps := 46
	for i in steps + 1:
		var aft := lerpf(front, _to - 0.012, i / float(steps))
		var edge := _angle(aft, _edge_at(aft)) if aft > _from else PI / 2
		var row := PackedVector3Array()
		for k in 41:
			row.append(_point(aft, lerpf(PI - edge, TAU + edge, k / 40.0), SKIN))
		rows.append(row)
	forms.sheet(rows, walls, 60.0)
	# Walls in front of the feet and behind the last seat.
	for aft in [front + 0.002, _to - 0.014]:
		var top := _edge_at(aft) if aft > _from else INF
		var wall: Array[PackedVector3Array] = [PackedVector3Array(), PackedVector3Array(), PackedVector3Array()]
		for k in 41:
			var p := _point(aft, TAU * k / 40.0, SKIN)
			p.y = minf(p.y, top)
			for part in 3:
				wall[part].append(Vector3(0, _of.hull_at(aft).x - minf(0.05, _of.hull_at(aft).z * 0.3), aft).lerp(p, part / 2.0))
		forms.sheet(wall, walls if style != "shell" else "gelcoat", 60.0)
	if style == "tubes":
		_tubes(front)
	elif style == "metal":
		_ribs(front)
	if style != "shell":
		_floor_board(front)


## Where the lining begins aft, in front of the feet.
func front_wall() -> float:
	return seats[0].foot.z - 0.24


## How high the walls go.
func _edge_at(aft: float) -> float:
	return _of.sill_at(aft)


## The steel tubes of a fuselage covered with cloth: along the hull, and around it.
func _tubes(front: float) -> void:
	var lines := [0.0, 0.0, 0.0]
	var along: Array[PackedVector3Array] = []
	for hand: float in [-1.0, 1.0]:
		for part: float in [0.06, 0.55, 0.985]:
			var line := PackedVector3Array()
			for i in 15:
				var aft := lerpf(front + 0.02, _to - 0.03, i / 14.0)
				var low := _of.hull_at(aft).x - _of.hull_at(aft).z
				var up := lerpf(low, minf(_edge_at(aft), _of.hull_at(aft).x + _of.hull_at(aft).z * 0.9) - 0.02, part)
				line.append(Vector3(hand * (_wall(aft, up, SKIN + 0.013)), up, aft))
			forms.tube(line, [0.0105 if part != 0.55 else 0.008], "tubes", 10)
			along.append(line)
	for hand in 2:
		for i in range(1, 14, 3):
			for part in 2:
				forms.tube(PackedVector3Array([along[hand * 3 + part][i], along[hand * 3 + part + 1][i]]), [0.0075], "tubes", 8)
			if i + 3 < 15:
				forms.tube(PackedVector3Array([along[hand * 3][i], along[hand * 3 + 1][i + 3]]), [0.0065], "tubes", 8)


## Frames and rivets of a metal hull.
func _ribs(front: float) -> void:
	var aft := front + 0.12
	while aft < _to - 0.08:
		var rings: Array[PackedVector3Array] = []
		for given: Array in [[-0.018, SKIN], [-0.018, SKIN + 0.022], [-0.014, SKIN + 0.025], [0.014, SKIN + 0.025], [0.016, SKIN + 0.022], [0.016, SKIN]]:
			var at: float = aft + given[0]
			var edge := _angle(at, _edge_at(at) - 0.03) if at > _from else PI / 2 - 0.05
			var row := PackedVector3Array()
			for k in 31:
				row.append(_point(at, lerpf(PI - edge, TAU + edge, k / 30.0), given[1]))
			rings.append(row)
		forms.sheet(rings, "primer", 30.0)
		for k in range(-9, 10):
			for hand: float in [-1.0, 1.0]:
				var up := _of.hull_at(aft).x + k * 0.045
				if up < _edge_at(aft) - 0.05 and absf(up - _of.hull_at(aft + 0.03).x) < _of.hull_at(aft + 0.03).z * 0.8:
					var p := Vector3(hand * _wall(aft + 0.03, up), up, aft + 0.03)
					forms.turned([Vector2(0.0032, 0.0), Vector2(0.0024, 0.0014), Vector2(0.0, 0.0018)], p, Vector3(-hand, 0, 0), "primer", 6)
		aft += 0.31


## Where feet and heels rest, if the hull has a flat floor.
func _floor_board(front: float) -> void:
	var rows: Array[PackedVector3Array] = []
	for i in 24:
		var aft := lerpf(front + 0.02, _to - 0.03, i / 23.0)
		var half := 0.75 * _of.hull_at(aft).y
		var up := _floor(aft, half) + 0.004
		var row := PackedVector3Array()
		for k in 9:
			row.append(Vector3(lerpf(-half, half, k / 8.0), up, aft))
		rows.append(row)
	forms.sheet(rows, "plywood" if _style() != "metal" else "primer")


# --- Seats ------------------------------------------------------------------------------------------------

## The line of a seat in its middle, from below the knees over the lowest place to the shoulders.
func _seat_line(seat: Dictionary, off: float) -> PackedVector3Array:
	var line := PackedVector3Array()
	var hips: Vector3 = seat.hips
	var knee: Vector3 = seat.knee
	var under := func(part: float) -> Vector3:
		var p := hips.lerp(knee, part)
		return Vector3(hips.x, p.y - lerpf(0.112, 0.082, part) + SINKS - off, p.z)
	var lip: Vector3 = under.call(0.70)
	line.append(lip + Vector3(0, -0.075, -0.020))
	line.append(lip + Vector3(0, -0.022, -0.024))
	for part: float in [0.67, 0.50, 0.33, 0.16]:
		line.append(under.call(part))
	line.append(hips + Vector3(0, -0.118 + SINKS - off, 0.015))
	line.append_array(_back(seat, off, 1))
	return Forms.smooth(line, 54)


func _seat_of(seat: Dictionary) -> void:
	var style := _style()
	var shell: String = {tubes = "plywood", ply = "plywood", metal = "primer"}.get(style, "gelcoat")
	var line := _seat_line(seat, 0.030)
	var last := line.size() - 1
	var x: float = seat.hips.x
	# The slot for the stick goes back to where it stands.
	var slot := 0.050
	var end := 0
	while line[end].z < seat.stick.z + 0.075:
		end += 1
	var side_by_side: bool = x != 0.0
	var grid: Array[PackedVector3Array] = []
	var place := func(i: int, part: float) -> Vector3:
		# From the middle, 0, to the side, 1, where the shell rises.
		var p := line[i]
		var along := (line[mini(i + 1, last)] - line[maxi(i - 1, 0)]).normalized()
		var normal := Vector3(0, -along.z, along.y) * -1.0
		if normal.dot(seat.sits - p) < 0.0:
			normal = -normal
		var rise := 0.085 * pow(smoothstep(0.55, 1.0, absf(part)), 1.3) * smoothstep(0.0, 8.0, i)
		p += normal * rise
		var half := minf(_wall(p.z, p.y, SKIN + 0.006) - absf(x), 0.235)
		# Round shoulders.
		p -= along * 0.09 * smoothstep(0.45, 1.0, absf(part)) * smoothstep(last - 14, last, i)
		return Vector3(x + part * half * (1.0 - 0.12 * smoothstep(last - 12, last, i)), p.y, p.z)
	# Worked out once, since each is asked for many times.
	const ACROSS := 40
	for i in line.size():
		var row := PackedVector3Array()
		for k in ACROSS + 1:
			row.append(place.call(i, 2.0 * k / ACROSS - 1.0))
		grid.append(row)
	var point := func(i: int, part: float) -> Vector3:
		var at := (part + 1.0) * ACROSS / 2.0
		var k := clampi(int(at), 0, ACROSS - 1)
		return grid[i][k].lerp(grid[i][k + 1], at - k)
	for hand: float in [-1.0, 1.0]:
		var rows: Array[PackedVector3Array] = []
		for i in line.size():
			var half := absf(point.call(i, 1.0).x - x)
			var row := PackedVector3Array()
			for k in 13:
				row.append(point.call(i, hand * lerpf(slot / maxf(half, 0.06), 1.0, k / 12.0)))
			rows.append(row)
		forms.shell(rows, shell, 0.005, 50.0, seat.sits)
	var middle: Array[PackedVector3Array] = []
	for i in range(end, line.size()):
		var row := PackedVector3Array()
		for k in 7:
			row.append(point.call(i, lerpf(-1.0, 1.0, k / 6.0) * slot / maxf(absf(point.call(i, 1.0).x - x), 0.06)))
		middle.append(row)
	forms.shell(middle, shell, 0.005, 50.0, seat.sits)
	# Walls of the slot down to the floor, and a soft edge.
	var low := func(at: Vector3) -> float: return minf(maxf(_floor(seat.stick.z, absf(x)), _floor(at.z, absf(at.x)) + 0.002), at.y - 0.01)
	for hand: float in [-1.0, 1.0]:
		var edge := PackedVector3Array()
		var walls: Array[PackedVector3Array] = []
		for i in end + 1:
			var p := Vector3(x + hand * slot, line[i].y, line[i].z)
			edge.append(p + Vector3(0, 0.002, 0))
			walls.append(PackedVector3Array([p, Vector3(p.x, low.call(p), p.z)]))
		forms.tube(edge, [0.0048], "rubber", 8)
		forms.sheet(walls, "leather", 40.0, Vector3(x, seat.hips.y + 0.3, seat.stick.z))
	var back := [Vector3(x - slot, line[end].y, line[end].z), Vector3(x + slot, line[end].y, line[end].z)]
	forms.sheet([PackedVector3Array(back), PackedVector3Array(back.map(func(p: Vector3) -> Vector3: return Vector3(p.x, low.call(p), p.z)))], "leather")
	_cushion(seat, end + 1, _first_above(line, seat.hips.y - 0.02, seat.hips.z), 0.185, 3, point)
	_cushion(seat, _first_above(line, seat.hips.y + 0.03, seat.hips.z), last - 5, 0.195, 5, point)
	_head_rest(seat, line)


static func _first_above(line: PackedVector3Array, up: float, aft: float) -> int:
	for i in line.size():
		if line[i].z > aft and line[i].y > up:
			return i
	return line.size() - 1


## A quilted cushion on the shell, from one point of its line to another.
func _cushion(seat: Dictionary, from: int, to: int, half: float, seams: int, point: Callable) -> void:
	var x: float = seat.hips.x
	var rings: Array[PackedVector3Array] = []
	var steps := 30
	for j in steps + 1:
		var s := j / float(steps)
		var i := lerpf(from, to, s)
		var near := minf(s, 1.0 - s)
		var end := sqrt(maxf(1.0 - pow(1.0 - minf(near * 10.0, 1.0), 2.0), 0.0))
		var quilt := 0.72 + 0.28 * pow(absf(sin(PI * s * seams)), 0.35)
		var above := PackedVector3Array()
		var below := PackedVector3Array()
		for k in 21:
			var part := lerpf(-1.0, 1.0, k / 20.0)
			var side := sqrt(maxf(1.0 - pow(absf(part), 7.0), 0.0))
			var fold := 1.0 - 0.2 * exp(-pow((absf(part) - 0.62) / 0.04, 2.0))
			var at := func(row: int) -> Vector3:
				var wide := maxf(absf(point.call(row, 1.0).x - x), 0.06)
				return point.call(row, part * minf(half / wide, 0.94))
			var a: Vector3 = at.call(int(i))
			var b: Vector3 = at.call(mini(int(i) + 1, to))
			var p := a.lerp(b, i - int(i))
			var out: Vector3 = (seat.sits + (seat.hips - seat.sits) * 0.6 - p)
			out.x = 0.0
			var along := (at.call(mini(int(i) + 1, to)) as Vector3) - (at.call(maxi(int(i) - 1, from)) as Vector3)
			out = (out - along.normalized() * out.dot(along.normalized())).normalized()
			above.append(p + out * (0.004 + 0.032 * end * side * quilt * fold))
			below.append(p + out * 0.002)
		below.reverse()
		above.append_array(below)
		rings.append(above)
	forms.body(rings, "fabric", 70.0)


func _head_rest(seat: Dictionary, line: PackedVector3Array) -> void:
	if _style() == "tubes" and _open:
		return
	var along := (line[-1] - line[-6]).normalized()
	var at: Vector3 = Vector3(seat.hips.x, seat.sits.y + 0.0, seat.sits.z + 0.245)
	var lean := Basis(Vector3.RIGHT, atan2(along.z, along.y) * 0.5)
	if _of.hull_at(at.z).x + _of.hull_at(at.z).z < at.y + 0.05:
		at.y = _roof(at.z, 0.10) - 0.07
	var rings: Array[PackedVector3Array] = []
	for j in 25:
		# Closer to each other at both ends, where it is round.
		var t := sin(PI / 2.0 * lerpf(-1.0, 1.0, j / 24.0))
		var fat := pow(maxf(1.0 - pow(absf(t), 4.0), 0.0004), 0.35)
		var ring := PackedVector3Array()
		for k in 32:
			var a := TAU * k / 32.0
			ring.append(at + lean * Vector3(t * 0.105, 0.052 * fat * signf(sin(a)) * pow(absf(sin(a)), 0.6), 0.024 * fat * signf(cos(a)) * pow(absf(cos(a)), 0.6)))
		rings.append(ring)
	forms.body(rings, "fabric", 80.0)
	for side: float in [-0.045, 0.045]:
		forms.tube(PackedVector3Array([at + Vector3(side, -0.02, 0.008), Vector3(seat.hips.x + side, line[-1].y - 0.03, line[-1].z + 0.004)]), [0.0055], "metal", 10)


## Between the seat and the wall, on both sides: where elbows rest and levers come out.
func _consoles() -> void:
	if _style() != "shell":
		return
	for seat in seats:
		for hand: float in [-1.0, 1.0]:
			if seat.eye.x != 0.0 and hand != signf(seat.eye.x):
				continue
			var rows: Array[PackedVector3Array] = []
			var first: float = seat.board.z + 0.035
			var last: float = minf(seat.hips.z + 0.16, _to - 0.05)
			for i in 25:
				var aft := lerpf(first, last, i / 24.0)
				var ends := smoothstep(0.0, 0.05, aft - first)
				var up := _rest_height(seat) - 0.05 * (1.0 - ends) + 0.012 * sin(PI * i / 24.0)
				var wall := _wall(aft, up, SKIN + 0.001)
				var inner := minf(absf(seat.eye.x) + 0.212 + 0.012 * smoothstep(0.35, 0.0, aft - first), wall - 0.012)
				var row := PackedVector3Array()
				for p: Vector2 in [Vector2(wall, up + 0.004), Vector2(lerpf(inner, wall, 0.6), up + 0.001), Vector2(inner + 0.016, up), Vector2(inner + 0.006, up - 0.003), Vector2(inner + 0.001, up - 0.010), Vector2(inner - 0.002, up - 0.04), Vector2(inner - 0.012, up - 0.12), Vector2(inner - 0.03, _floor(aft, inner - 0.03))]:
					row.append(Vector3(hand * p.x, maxf(p.y, _floor(aft, p.x) + 0.002), aft))
				rows.append(row)
			# Its rear end is closed.
			var closed := PackedVector3Array()
			for p in rows[-1]:
				closed.append(Vector3(hand * _wall(p.z, p.y, SKIN + 0.001), p.y, p.z))
			rows.append(closed)
			forms.sheet(rows, "gelcoat", 35.0, Vector3(seat.eye.x, seat.sits.y, seat.sits.z))


# --- Controls ---------------------------------------------------------------------------------------------

func _stick(seat: Dictionary) -> void:
	var foot: Vector3 = seat.stick
	var grip: Vector3 = seat.grip
	forms.node = seat.prefix + "stick"
	forms.pivots[forms.node] = foot
	var tall := grip.y - foot.y
	var middle := foot + Vector3(0, tall * 0.55, 0.004)
	forms.tube(PackedVector3Array([foot, foot + Vector3(0, tall * 0.3, 0), middle, grip + Vector3(0, -0.055, -0.012)]), [0.0105], "metal", 14, 18)
	var line := Forms.smooth(PackedVector3Array([grip + Vector3(0, -0.075, -0.018), grip + Vector3(0, -0.025, -0.005), grip + Vector3(0, 0.022, 0.003), grip + Vector3(0, 0.056, 0.004)]), 34)
	if _spec.get("stick", "grip") == "plain":
		forms.tube(line, [0.0145, 0.0155, 0.0155, 0.0155, 0.0150], "rubber", 18, 0, true)
	else:
		# Room for four fingers.
		var swell := []
		for i in 34:
			var t := i / 33.0
			swell.append(0.0158 + (0.0021 * sin(t * 8.0 * PI) if t > 0.12 and t < 0.88 else 0.0) + 0.0045 * smoothstep(0.84, 1.0, t))
		forms.tube(line, swell, "rubber", 22, 0, true)
		forms.turned([Vector2(0.0080, -0.002), Vector2(0.0080, 0.003), Vector2(0.0060, 0.0055), Vector2(0.0, 0.006)], line[-1] + Vector3(0.0, 0.015, -0.004), Vector3(0, 1, -0.25), "red", 16)
		# The lever of the trim, or of the wheel brake.
		forms.tube(PackedVector3Array([grip + Vector3(0, 0.040, -0.016), grip + Vector3(0, 0.030, -0.034), grip + Vector3(0, -0.012, -0.040), grip + Vector3(0, -0.040, -0.036)]), [0.004, 0.0045, 0.0045, 0.003], "metal", 10, 14, true)
	# A leather boot that leans with it. It starts lower than one sees, so that no gap opens.
	var rings: Array[PackedVector3Array] = []
	for i in 27:
		var t := maxf(i - 1, 0) / 25.0
		var fold := 0.0042 * sin(t * 8.0 * PI)
		var ring := PackedVector3Array()
		for k in 32:
			var a := TAU * k / 32.0
			ring.append(foot + Vector3((lerpf(0.047, 0.014, t) + fold) * cos(a), (0.010 if i == 0 else 0.035 + 0.095 * t), 0.004 * t + (lerpf(0.072, 0.014, t) + fold) * sin(a)))
		rings.append(ring)
	forms.body(rings, "leather", 80.0)
	forms.node = Forms.STILL


func _pedals(seat: Dictionary) -> void:
	for hand: float in [-1.0, 1.0]:
		forms.node = seat.prefix + ("pedal_left" if hand < 0.0 else "pedal_right")
		# Where the ball of the foot is: a hand's width ahead of the ankle, and above it.
		var at: Vector3 = Vector3(seat.eye.x + hand * seat.wide, seat.foot.y + 0.055, seat.foot.z - 0.150)
		var low := maxf(_floor(at.z - 0.012, absf(at.x) + 0.036), at.y - 0.22) + 0.010
		var foot := Vector3(at.x, minf(low, at.y - 0.03), at.z - 0.012)
		forms.pivots[forms.node] = foot
		seat.tilts = atan(PEDALS / maxf(at.y - foot.y, 0.10))
		var lean := Basis(Vector3.RIGHT, deg_to_rad(-22))
		if _style() == "shell":
			forms.box(Vector3(0.082, 0.110, 0.006), at + Vector3(0, 0.0, -0.008), "metal", lean, 0.002)
			for k in 5:
				forms.box(Vector3(0.074, 0.005, 0.004), at + lean * Vector3(0, -0.045 + 0.0225 * k, 0.0) + Vector3(0, 0, -0.0035), "rubber", lean, 0.001)
			forms.tube(PackedVector3Array([foot + Vector3(-0.030, 0, 0), at + Vector3(-0.030, -0.02, -0.018)]), [0.006], "metal", 10)
			forms.tube(PackedVector3Array([foot + Vector3(0.030, 0, 0), at + Vector3(0.030, -0.02, -0.018)]), [0.006], "metal", 10)
		else:
			forms.tube(PackedVector3Array([foot, foot + Vector3(0, 0.08, 0.0), at + Vector3(-hand * 0.036, 0.0, -0.012), at + Vector3(-hand * 0.034, 0.030, -0.012), at + Vector3(hand * 0.040, 0.030, -0.012)]), [0.0095], "metal", 12, 40)
		forms.tube(PackedVector3Array([at + Vector3(0.036, -0.01, 0.0), at + Vector3(0.040, -0.085, 0.045), at + Vector3(0, -0.105, 0.070), at + Vector3(-0.040, -0.085, 0.045), at + Vector3(-0.036, -0.01, 0.0)]), [0.0028], "dark", 8, 26)
		forms.node = Forms.STILL
		# The cable that turns the rudder.
		forms.tube(PackedVector3Array([foot + Vector3(hand * 0.045, 0.03, 0.02), Vector3(seat.eye.x + hand * minf(_wall(seat.hips.z, foot.y + 0.10) - absf(seat.eye.x) - 0.02, 0.20), maxf(foot.y + 0.05, _floor(seat.hips.z, 0.18)), seat.hips.z)]), [0.0016], "dark", 6)
	# What they turn on.
	var aft: float = seat.foot.z - 0.162
	var up: float = forms.pivots[seat.prefix + "pedal_left"].y
	var half := minf(seat.wide + 0.05, _wall(aft, up) - absf(seat.eye.x) - 0.012)
	forms.tube(PackedVector3Array([Vector3(seat.eye.x - half, up, aft), Vector3(seat.eye.x + half, up, aft)]), [0.008], "metal", 10)


func _levers(seat: Dictionary) -> void:
	var left := -1.0
	var shell := _style() == "shell"
	var rest: float = _rest_height(seat)
	var hips: Vector3 = seat.hips
	# Airbrakes: a blue grip on a rod along the left wall, pulled back to open them.
	# Nearer to those who lean back.
	var aft := hips.z - 0.37
	var at: Vector3
	var up := 0.0
	var out := 0.0
	for turn in 20:
		up = minf(rest + 0.085, _of.sill_at(aft + 0.1) - 0.055)
		out = minf(_wall(aft, up), _wall(aft + 0.2, up)) - 0.036
		# Along the wall, but with room for the hand where it ends, and with the tube inside the hull where that gets narrower.
		var slides := 0.0
		for i in 12:
			slides = clampf(_wall(aft + BRAKE, up) - 0.056 - out, -0.03, 0.04)
			if out - slides * TUBE / BRAKE < _wall(aft - TUBE, up + 0.008 * TUBE / BRAKE) - 0.012:
				break
			out -= 0.003
		at = Vector3(left * out, up, aft)
		seat.brake = at
		seat.pulls = Vector3(left * slides, -0.008, BRAKE)
		seat.turns = [PI / 4.0, PI / 4.0]
		if _reached(seat, -1.0, Crew.on_brake(seat, 0.0).origin):
			break
		aft += 0.01
	var nearer := aft - (hips.z - 0.37)
	var back: Vector3 = seat.pulls.normalized()
	forms.node = seat.prefix + "brake"
	forms.pivots[forms.node] = at
	forms.tube(PackedVector3Array([at - back * ROD, at + back * 0.012]), [0.0062], "metal", 14, 0, true)
	forms.tube(PackedVector3Array([at, at + Vector3(0.012, -0.006, 0.004)]), [0.0075], "blue", 12)
	forms.tube(PackedVector3Array([at + Vector3(0.012, 0.030, -0.010), at + Vector3(0.015, 0.0, 0.002), at + Vector3(0.016, -0.035, 0.014), at + Vector3(0.016, -0.066, 0.026)]), [0.0105, 0.0135, 0.0130, 0.0140], "blue", 18, 24, true)
	forms.node = Forms.STILL
	forms.tube(PackedVector3Array([at - back * TUBE, at - back * MOUTH]), [0.0092], "dark", 16, 0, true)
	forms.turned([Vector2(0.0064, 0.003), Vector2(0.0118, 0.003), Vector2(0.0126, 0.001), Vector2(0.0126, -0.012), Vector2(0.0092, -0.014)], at - back * MOUTH, back, "metal", 20)
	for ahead: float in [0.062, 0.215]:
		var on := at - back * ahead
		var gap := maxf(_wall(on.z, on.y) - absf(on.x), 0.010)
		forms.box(Vector3(gap, 0.018, 0.026), on + Vector3(left * gap / 2.0, 0, 0), "dark", Basis.IDENTITY, 0.003)
	# Trim: a green knob in a slot.
	aft = hips.z - 0.20
	up = rest + 0.050
	out = _wall(aft, up)
	at = Vector3(left * (out - 0.012), up, aft)
	forms.node = seat.prefix + "trim"
	forms.pivots[forms.node] = at
	forms.tube(PackedVector3Array([at - Vector3(0.006, 0, 0), at + Vector3(0.024, 0.004, 0)]), [0.0038], "metal", 10)
	forms.turned([Vector2(0.006, 0.0), Vector2(0.0105, 0.004), Vector2(0.0125, 0.012), Vector2(0.0115, 0.021), Vector2(0.006, 0.026), Vector2(0.0, 0.027)], at + Vector3(0.018, 0.003, 0), Vector3(1, 0.14, 0), "green", 20)
	forms.node = Forms.STILL
	_slot(at + Vector3(0.0, 0, 0), 0.15, 0.036)
	seat.trim = at
	if not _flaps.is_empty():
		# Flaps: a black grip in front of the airbrakes, with a notch for each setting.
		aft = hips.z - 0.33 + nearer
		up = minf(rest + 0.135, _of.sill_at(aft) - 0.022)
		out = minf(_wall(aft, up), _wall(aft + FLAPS, up)) - 0.020
		at = Vector3(left * out, up, aft)
		forms.node = seat.prefix + "flaps"
		forms.pivots[forms.node] = at
		forms.tube(PackedVector3Array([at, at + Vector3(0.026, 0.002, 0)]), [0.0055], "metal", 10)
		forms.tube(PackedVector3Array([at + Vector3(0.030, 0.004, -0.032), at + Vector3(0.032, 0.0, 0.0), at + Vector3(0.030, -0.002, 0.034)]), [0.0095, 0.0115, 0.0105], "dark", 14, 14, true)
		forms.node = Forms.STILL
		var notches: Array[PackedVector3Array] = [PackedVector3Array(), PackedVector3Array()]
		for i in 7:
			var z := aft - 0.03 + (FLAPS + 0.06) * i / 6.0
			for k in 2:
				notches[k].append(Vector3(left * (_wall(z, up + 0.012 * (1 - 2 * k)) - 0.006), up + 0.012 * (1 - 2 * k), z))
		forms.shell(notches, "metal", 0.003)
		for i in _flaps.size():
			var z := aft + FLAPS * inverse_lerp(_flaps[0], _flaps[-1], _flaps[i])
			forms.box(Vector3(0.004, 0.010, 0.003), Vector3(left * (_wall(z, up + 0.018) - 0.006), up + 0.020, z), "white", Basis.IDENTITY, 0.0005)
	if _folds and seat.number == 0:
		# The wheel: a black grip on the right wall.
		aft = hips.z - 0.24
		up = rest + 0.055
		out = minf(_wall(aft, up), _wall(aft - WHEEL, up))
		at = Vector3(out - 0.016, up, aft)
		forms.node = "wheel"
		forms.pivots[forms.node] = at
		forms.tube(PackedVector3Array([at + Vector3(0.006, 0, 0), at + Vector3(-0.026, 0.004, 0)]), [0.0065], "metal", 10)
		forms.tube(PackedVector3Array([at + Vector3(-0.030, 0.008, -0.045), at + Vector3(-0.034, 0.004, 0.0), at + Vector3(-0.030, 0.004, 0.045)]), [0.0115, 0.0130, 0.0115], "dark", 16, 16, true)
		forms.node = Forms.STILL
		_slot(at + Vector3(0, 0, -WHEEL / 2.0), WHEEL + 0.05, 0.034)
	# Opens the canopy in an emergency.
	if not _open:
		for hand: float in [-1.0, 1.0]:
			# Below the glass, also in front of those who sit far forward.
			aft = maxf(hips.z - (0.10 if hand < 0.0 else 0.36), _from + 0.08)
			up = _of.sill_at(aft) - 0.050
			at = Vector3(hand * (_wall(aft, up) - 0.004), up, aft)
			forms.box(Vector3(0.012, 0.030, 0.052), at, "dark", Basis.IDENTITY, 0.003)
			var red := "red" if hand > 0.0 or shell else "white"
			forms.tube(PackedVector3Array([at + Vector3(-hand * 0.004, 0, -0.012), at + Vector3(-hand * 0.022, 0, -0.012), at + Vector3(-hand * 0.027, 0, -0.002), at + Vector3(-hand * 0.027, 0, 0.062)]), [0.0048, 0.006, 0.0072, 0.0080], red, 14, 22, true)


## A plate with a slot along the wall, in which something moves.
func _slot(at: Vector3, long: float, tall: float) -> void:
	var hand := signf(at.x)
	for given: Array in [[tall, long, 0.003, "board", 0.003], [0.007, long - 0.03, 0.0066, "rubber", 0.001]]:
		var rows: Array[PackedVector3Array] = [PackedVector3Array(), PackedVector3Array()]
		for i in 9:
			var z: float = at.z - given[1] / 2.0 + given[1] * i / 8.0
			for k in 2:
				var up: float = at.y + given[0] * (0.5 - k)
				rows[k].append(Vector3(hand * (_wall(z, up) - given[2]), up, z))
		forms.shell(rows, given[3], given[4])


# --- The edge of the opening ------------------------------------------------------------------------------

## Along the edge of the opening, from its rear end on top, down the right side, over the nose and back: points, and the ways
## outwards and up.
func _along_edge() -> Array:
	var side := PackedVector3Array()
	for i in 14:
		var z := _to - 0.10 * pow(i / 13.0, 2.0)
		side.append(_point(z, _angle(z, _edge_at(z)), 0.0))
	side[0].x = 0.0
	var aft := _to - 0.12
	while aft > _from + 0.10:
		side.append(_point(aft, _angle(aft, _edge_at(aft)), 0.0))
		aft -= 0.02
	for i in 14:
		var z := _from + 0.10 * pow(1.0 - i / 13.0, 2.0)
		side.append(_point(z, _angle(z, _edge_at(z)), 0.0))
	side[-1].x = 0.0
	var line := side.duplicate()
	for i in range(side.size() - 2, -1, -1):
		line.append(side[i] * Vector3(-1, 1, 1))
	line = Forms.even(line, 170)
	var found := []
	for i in line.size():
		var p := line[i]
		var along := (line[mini(i + 1, line.size() - 1)] - line[maxi(i - 1, 0)]).normalized()
		if i == 0 or i == line.size() - 1:
			# Both ends meet there.
			along = Vector3.RIGHT if i == 0 else Vector3.LEFT
		var here := _of.hull_at(p.z)
		# Outwards of the hull, from its own curve.
		var a := _angle(p.z, p.y)
		var tangent := _point(p.z, a + 0.02, 0.0) - _point(p.z, a - 0.02, 0.0)
		var ahead := _point(p.z + 0.01, a, 0.0) - _point(p.z - 0.01, a, 0.0)
		var out := tangent.cross(ahead).normalized()
		if out.dot(Vector3(_point(p.z, a, 0.0).x, p.y - here.x, 0)) < 0.0:
			out = -out
		if p.x < 0.0:
			out.x = -out.x
		var up := out.cross(along).normalized()
		if up.dot(Vector3(0, here.x + here.z, clampf(p.z, _from + 0.35, maxf(_to - 0.2, _from + 0.35))) - p) < 0.0:
			up = -up
		found.append([p, out, up])
	return found


## `profile`: how far into the cockpit, and up along the skin.
func _follow(edge: Array, profile: Array, look: String, sharp := 40.0) -> void:
	var rings: Array[PackedVector3Array] = []
	for given: Array in edge:
		var ring := PackedVector3Array()
		for p: Vector2 in profile:
			var at: Vector3 = given[0] - given[1] * p.x + given[2] * p.y
			if not _open:
				# Never through the skin, where the hull bends.
				var here := _of.hull_at(at.z)
				var by := clampf(1.0 - (_outside(at) + 0.0025) / minf(here.y, here.z), 0.2, 1.0)
				at = Vector3(at.x * by, here.x + (at.y - here.x) * by, at.z)
			ring.append(at)
		rings.append(ring)
	forms.body(rings, look, sharp)


func _rim() -> void:
	var edge := _along_edge()
	var shell := _style() == "shell"
	var ledge: String = _spec.get("ledge", "frame" if shell else "tubes" if _style() == "tubes" else "primer")
	# What the canopy closes on, with its seal.
	_follow(edge, [Vector2(0.003, 0.0), Vector2(0.003, -0.030), Vector2(0.010, -0.034), Vector2(0.032, -0.034), Vector2(0.039, -0.028), Vector2(0.041, -0.018), Vector2(0.038, -0.004), Vector2(0.031, 0.0)], ledge)
	if _open:
		# A leather roll around the opening.
		var roll := []
		for k in 12:
			roll.append(Vector2(0.018, 0.004) + Vector2.from_angle(TAU * k / 12.0) * 0.019)
		_follow(edge, roll, "leather", 60.0)
		return
	var seal := []
	for k in 8:
		seal.append(Vector2(0.013, 0.002) + Vector2.from_angle(TAU * k / 8.0) * 0.0042)
	_follow(edge, seal, "rubber", 60.0)
	_follow(edge, [Vector2(0.0035, 0.006), Vector2(0.0035, 0.038), Vector2(0.007, 0.040), Vector2(0.012, 0.037), Vector2(0.023, 0.022), Vector2(0.025, 0.013), Vector2(0.021, 0.006)], _spec.get("canopy", "dark" if shell else "metal"))
	for post in _of.posts() if not _spec.has("arches") else PackedVector2Array():
		var rows: Array[PackedVector3Array] = []
		for given: Array in [[-1.0, 0.001, 0.004], [-1.0, 0.001, 0.010], [-1.0, 0.009, 0.020], [1.0, 0.009, 0.020], [1.0, 0.001, 0.010], [1.0, 0.001, 0.004]]:
			var aft: float = post.x + given[0] * (post.y - given[1])
			var a := _angle(aft, _edge_at(aft) + 0.008)
			var row := PackedVector3Array()
			for k in 41:
				row.append(_point(aft, lerpf(a, PI - a, k / 40.0), given[2]))
			rows.append(row)
		forms.sheet(rows, _spec.get("canopy", "dark" if shell else "metal"), 30.0)
	# Wide frames, between two panes.
	for arch: Array in _spec.get("arches", []):
		var rows: Array[PackedVector3Array] = []
		for given: Array in [[arch[0], 0.004], [arch[0], 0.010], [arch[0] + 0.010, 0.022], [arch[1] - 0.010, 0.022], [arch[1], 0.010], [arch[1], 0.004]]:
			var a := _angle(given[0], _edge_at(given[0]) + 0.01)
			var row := PackedVector3Array()
			for k in 65:
				row.append(_point(given[0], lerpf(a, PI - a, k / 64.0), given[1]))
			rows.append(row)
		forms.shell(rows, _spec.get("canopy", "dark"), 0.002, 30.0, Vector3(0, _of.hull_at(arch[0]).x, (arch[0] + arch[1]) / 2.0))
	if shell or _style() == "metal":
		_window()


## The small window that slides open in the canopy, on the left, with its knob.
func _window() -> void:
	var seat := seats[0]
	var from: float = seat.eye.z - 0.44
	var to: float = seat.eye.z - 0.20
	for post in _of.posts():
		if post.x + post.y > from - 0.01 and post.x - post.y < to + 0.01:
			from = post.x + post.y + 0.03
			to = from + 0.22
	var ring := PackedVector3Array()
	var low := _edge_at((from + to) / 2.0) + 0.050
	forms.node = THIN
	for p in Forms.rounded(Vector2((from + to) / 2.0, low + 0.062), Vector2(to - from, 0.124), 0.025, 6):
		ring.append(_point(p.x, PI - _angle(p.x, p.y), 0.0055))
	ring.append(ring[0])
	forms.tube(ring, [0.0011], "pane", 6)
	for up: float in [low - 0.004, low + 0.128]:
		var rail := PackedVector3Array()
		for i in 12:
			var z := lerpf(from - 0.02, minf(to + 0.17, _to - 0.12), i / 11.0)
			rail.append(_point(z, PI - _angle(z, up), 0.0050))
		forms.tube(rail, [0.0017], "pane", 6)
	var knob := _point(to - 0.03, PI - _angle(to - 0.03, low + 0.062), 0.006)
	forms.turned([Vector2(0.004, 0.0), Vector2(0.004, 0.006), Vector2(0.009, 0.008), Vector2(0.009, 0.014), Vector2(0.0, 0.016)], knob, Vector3(1, -0.2, 0), "dark", 16)
	forms.node = Forms.STILL


# --- Boards -----------------------------------------------------------------------------------------------

func _boards() -> void:
	for board: Dictionary in _spec.boards:
		if board.seat == "back" and (seats.size() < 2 or seats[1].eye.x != seats[0].eye.x):
			continue
		var seat := seats[1] if board.seat == "back" else seats[0]
		var x: float = 0.0 if absf(seat.eye.x) > 0.0 else seat.eye.x
		var wide: float = board.wide
		var aft: float = seat.board.z
		if board.has("ahead"):
			aft = seat.eye.z - board.ahead
		var corner: float = board.outline.filter(func(p: Vector2) -> bool: return p.y < 0.012).back().x
		var top: float = minf(seat.eye.y - board.get("below", 0.185), _roof(aft - 0.02, minf(corner, wide * 0.7)) - 0.030)
		var lean := deg_to_rad(board.get("leans", 12.0))
		if _open:
			# Below the line of sight over the front edge of the opening and its padding.
			var edge := _roof(_from, 0.0) + 0.012
			var before := _from + 0.035
			top = minf(top, seat.eye.y - (seat.eye.y - edge) * (seat.eye.z - aft) / (seat.eye.z - before) - 0.012)
		else:
			# Low enough to be seen without looking through the canopy, which may have a dent in front.
			var upper: Array = board.outline.filter(func(p: Vector2) -> bool: return p.y < 0.075)
			for turn in 24:
				if _sees(seat.eye, Vector3(x, top + 0.012, aft)) and upper.all(func(p: Vector2) -> bool: return _sees(seat.eye, Vector3(x + p.x, top - p.y, aft))):
					break
				top -= 0.005
		var place := Transform3D(Basis(Vector3.RIGHT, -lean), Vector3(x, top, aft))
		_board(board, place, seat)


## Whether nothing of the hull or the canopy is between two places inside.
func _sees(from: Vector3, to: Vector3) -> bool:
	for i in range(2, 21):
		var p := from.lerp(to, i / 20.0)
		if _outside(p) > -0.004:
			return false
	return true


## About how far outside of the hull a place is, metres.
func _outside(p: Vector3) -> float:
	return _of.section_at(p.z).outside(Vector2(p.x, p.y))


## `place`: the middle of its upper edge, seen from its z.
func _board(board: Dictionary, place: Transform3D, seat: Dictionary) -> void:
	var half: Array = board.outline
	var ring := PackedVector2Array()
	var line := PackedVector3Array()
	for p: Vector2 in half:
		line.append(Vector3(p.x, p.y, 0))
	var foot: float = place.origin.y - (seat.stick.y + 0.02)
	var neck: float = board.get("neck", 0.0)
	var smoothed := _fitted(Forms.smooth(line, 60), place, seat, neck)
	for p in smoothed:
		ring.append(Vector2(p.x, -p.y))
	if neck > 0.0:
		var deep := foot / cos(deg_to_rad(board.get("leans", 12.0)))
		ring.append_array(PackedVector2Array([Vector2(neck, -smoothed[-1].y - 0.006), Vector2(neck, -deep + 0.008), Vector2(neck - 0.0025, -deep + 0.002), Vector2(neck - 0.008, -deep)]))
	else:
		ring.append(Vector2(0.0, -smoothed[-1].y))
	for i in range(ring.size() - 1, 0, -1):
		if ring[i].x > 0.0:
			ring.append(ring[i] * Vector2(-1, 1))
	if not board.exact:
		_settle(board, ring)
	for beside: bool in [false, true]:
		if beside and not board.has("beside"):
			break
		if board.has("beside"):
			forms.node = "front_board_beside" if beside else "front_board"
		forms.plate(ring, _cuts(board, place, beside), 0.003, place, "board")
		forms.node = Forms.STILL
	if board.seat == "front":
		seat.place = place
	_cowl(board, place, ring, seat)
	# Dark behind the dials, and the foot down to the floor.
	var low := smoothed[-1].y
	var back := PackedVector2Array()
	for p in smoothed:
		var behind := place * Vector3(0, -p.y - 0.006, -0.078)
		back.append(Vector2(minf(p.x * 0.95, _wall(behind.z, behind.y)), -p.y * 0.96 - 0.006))
	back.append(Vector2(0.0, back[-1].y))
	for i in range(back.size() - 2, 0, -1):
		back.append(back[i] * Vector2(-1, 1))
	forms.plate(back, [], 0.004, place * Transform3D(Basis.IDENTITY, Vector3(0, 0, -0.068)), "dark")
	if neck > 0.0:
		var deep := foot / cos(deg_to_rad(board.get("leans", 12.0)))
		for hand: float in [-1.0, 1.0]:
			var side: Array[PackedVector3Array] = []
			for z: float in [-0.002, -0.05, -0.10]:
				side.append(PackedVector3Array([place * Vector3(hand * (neck - 0.002), -low + 0.012, z), place * Vector3(hand * (neck - 0.002), -(low + deep) / 2.0, z), place * Vector3(hand * (neck - 0.002), -deep, z)]))
			forms.shell(side, "board", 0.002, 40.0, place * Vector3(hand * 0.5, -low, 0))
		forms.box(Vector3(2.0 * neck - 0.004, deep - low, 0.004), place * Vector3(0, -(deep + low) / 2.0, -0.10), "dark", place.basis)
	forms.node = THIN
	var screws := _screws(board, ring, smoothed.size())
	for spot in screws:
		forms.turned([Vector2(0.0042, -0.001), Vector2(0.0042, 0.0012), Vector2(0.0034, 0.0022), Vector2(0.0, 0.0026)], place * Vector3(spot.x, spot.y, 0.0), place.basis.z, "metal", 12)
	_fittings(board, place, ring, screws)
	forms.node = Forms.STILL
	if board.has("knob"):
		_release(place * Vector3(board.knob[0] / 1000.0, -board.knob[1] / 1000.0, 0.0), place.basis)


## Half the outline of a board, cut where the hull is, and below its wings where the legs are.
func _fitted(line: PackedVector3Array, place: Transform3D, seat: Dictionary, neck: float) -> PackedVector3Array:
	var widest := 0
	for i in line.size():
		var at := place * Vector3(0, -line[i].y, 0)
		line[i].x = minf(line[i].x, _wall(at.z, at.y) - 0.006)
		if line[i].x > line[widest].x + 0.0005:
			widest = i
	if absf(seat.eye.x) > 0.0:
		return line
	# From the lowest place of the wing on.
	while widest + 1 < line.size() and line[widest + 1].y > line[widest].y:
		widest += 1
	for i in range(widest, line.size()):
		if line[i].x <= neck + 0.004:
			break
		for turn in 40:
			if _off_legs(seat, place * Vector3(line[i].x, -line[i].y, 0)) > 0.010:
				break
			line[i].y -= 0.003
	return line


## Moves the holes of a board as little as possible until each has its rim on the board and beside the others: the hull and the legs
## leave less room here than in some real ones.
func _settle(board: Dictionary, ring: PackedVector2Array) -> void:
	const EDGE := 0.0048
	const BETWEEN := 0.0052
	var names: Array = board.holes.keys()
	var at := PackedVector2Array()
	var wide := PackedFloat32Array()
	for name: String in names:
		var hole: Array = board.holes[name]
		at.append(Vector2(hole[0], -hole[1]) / 1000.0)
		wide.append(float(String(hole[2]).get_slice("x", 0)) / 2000.0)
	if board.has("knob"):
		at.append(Vector2(board.knob[0], -board.knob[1]) / 1000.0)
		wide.append(0.0185)
	var free := names.size()
	var missing := PackedFloat32Array()
	missing.resize(free)
	for turn in 160:
		var still := true
		missing.fill(0.0)
		for i in free:
			var push := Vector2.ZERO
			for k in at.size():
				if k != i:
					var off := at[i] - at[k]
					var short := wide[i] + wide[k] + BETWEEN - off.length()
					if short > 0.0:
						push += off.normalized() * short * (0.52 if k < free else 1.0)
						missing[i] = maxf(missing[i], short)
			var near := ring[0]
			for k in ring.size():
				var there := Geometry2D.get_closest_point_to_segment(at[i], ring[k], ring[(k + 1) % ring.size()])
				if there.distance_squared_to(at[i]) < near.distance_squared_to(at[i]):
					near = there
			var inside := Geometry2D.is_point_in_polygon(at[i], ring)
			var short := wide[i] + EDGE - at[i].distance_to(near) * (1.0 if inside else -1.0)
			if short > 0.0:
				push += (at[i] - near).normalized() * short * (1.0 if inside else -1.0)
				missing[i] = maxf(missing[i], short)
			if board.holes[names[i]][0] == 0:
				# In the middle, where it stays.
				push.x = 0.0
			at[i] += push
			still = still and missing[i] < 0.0002
		if still:
			break
	for i in free:
		board.holes[names[i]][0] = at[i].x * 1000.0
		board.holes[names[i]][1] = -at[i].y * 1000.0
		if missing[i] > 0.001:
			crowded[board.seat + "_" + names[i]] = missing[i]


## Where a board is held: close to its edge, where no dial is in the way. `half`: how many points of `ring` go down on the right.
func _screws(board: Dictionary, ring: PackedVector2Array, half: int) -> PackedVector2Array:
	var found := PackedVector2Array()
	if board.has("screws"):
		for spot: Array in board.screws:
			for hand: float in [-1.0, 1.0]:
				found.append(Vector2(hand * spot[0], -spot[1]) / 1000.0)
		return found
	for part: float in [0.2, 0.42, 0.62, 0.8, 0.95]:
		var i := clampi(roundi(half * part), 1, half - 2)
		var along := (ring[i + 1] - ring[i - 1]).normalized()
		var spot := ring[i] + Vector2(along.y, -along.x) * 0.0095
		var free := func(at: Vector2) -> bool:
			return board.holes.values().all(func(hole: Array) -> bool: return at.distance_to(Vector2(hole[0], -hole[1]) / 1000.0) > float(String(hole[2]).get_slice("x", 0)) / 2000.0 + 0.0075)
		if free.call(spot) and free.call(spot * Vector2(-1, 1)):
			found.append(spot)
			found.append(spot * Vector2(-1, 1))
	return found


## Switches and fuses, or the type plate of older gliders, where the board has room for them.
func _fittings(board: Dictionary, place: Transform3D, ring: PackedVector2Array, screws: PackedVector2Array) -> void:
	# Where something is already, and how far it reaches.
	var taken: Array[Vector3] = []
	for holes: Dictionary in [board.holes, board.get("beside", {})]:
		for hole: Array in holes.values():
			taken.append(Vector3(hole[0], -hole[1], float(String(hole[2]).get_slice("x", 0)) / 2.0 + 3.5) / 1000.0)
	if board.has("knob"):
		taken.append(Vector3(board.knob[0], -board.knob[1], 22.0) / 1000.0)
	for spot in screws:
		taken.append(Vector3(spot.x, spot.y, 0.006))
	var box := Rect2(ring[0], Vector2.ZERO)
	for p in ring:
		box = box.expand(p)
	const NEEDS := {switch = 0.0130, fuses = 0.0135, plate = 0.0185}
	for what: String in ["switch", "fuses", "switch"] if _style() == "shell" else ["plate"]:
		var need: float = NEEDS[what]
		var best := Vector3.ZERO
		for i in int(box.size.x / 0.008):
			for k in int(minf(box.size.y, 0.36) / 0.008):
				var at := Vector2(box.position.x + i * 0.008, box.end.y - k * 0.008)
				var free := 0.024
				for other in taken:
					free = minf(free, at.distance_to(Vector2(other.x, other.y)) - other.z)
					if free < need:
						break
				if free < need or free <= best.z or not Geometry2D.is_point_in_polygon(at, ring):
					continue
				for n in ring.size():
					free = minf(free, at.distance_to(Geometry2D.get_closest_point_to_segment(at, ring[n], ring[(n + 1) % ring.size()])))
				if free > maxf(best.z, need):
					best = Vector3(at.x, at.y, free)
		if best.z == 0.0:
			continue
		taken.append(Vector3(best.x, best.y, need))
		var spot := place * Transform3D(Basis.IDENTITY, Vector3(best.x, best.y, 0.0))
		var out := spot.basis.z
		if what == "switch":
			forms.turned([Vector2(0.0088, -0.0005), Vector2(0.0088, 0.0010), Vector2(0.0, 0.0012)], spot.origin, out, "metal", 20)
			forms.turned([Vector2(0.0062, 0.0), Vector2(0.0062, 0.0040), Vector2(0.0034, 0.0046), Vector2(0.0034, 0.0066), Vector2(0.0, 0.0070)], spot.origin, out, "metal", 6, 20.0)
			forms.tube(PackedVector3Array([spot * Vector3(0, 0.0005, 0.005), spot * Vector3(0, 0.0055, 0.0165)]), [0.0016, 0.0027], "metal", 10, 5, true)
			forms.box(Vector3(0.0130, 0.0030, 0.0006), spot * Vector3(0, -0.0112, 0.0), "light", spot.basis, 0.0002)
		elif what == "fuses":
			for hand: float in [-0.0066, 0.0066]:
				forms.turned([Vector2(0.0056, -0.0005), Vector2(0.0056, 0.0030), Vector2(0.0042, 0.0034), Vector2(0.0042, 0.0085), Vector2(0.0034, 0.0092), Vector2(0.0, 0.0092)], spot * Vector3(hand, 0, 0), out, "dark", 16)
				forms.turned([Vector2(0.0024, 0.0090), Vector2(0.0024, 0.0095), Vector2(0.0, 0.0096)], spot * Vector3(hand, 0, 0), out, "light", 12)
		else:
			forms.box(Vector3(0.0330, 0.0150, 0.0009), spot.origin, "metal", spot.basis, 0.0003)
			for line in 3:
				forms.box(Vector3(0.0230 - 0.005 * (line % 2), 0.0011, 0.0002), spot * Vector3(0, 0.0040 - 0.0040 * line, 0.0006), "dark", spot.basis, 0.00005)
			for x: float in [-0.0145, 0.0145]:
				forms.turned([Vector2(0.0011, 0.0), Vector2(0.0, 0.0011)], spot * Vector3(x, 0, 0.0004), out, "metal", 8)


## How far a place is from the legs of whoever sits there, metres.
static func _off_legs(seat: Dictionary, at: Vector3) -> float:
	var p := Vector3(absf(at.x - seat.eye.x), at.y, at.z)
	var hip: Vector3 = seat.hips + Vector3(0.100 - seat.eye.x, -0.015, 0)
	var knee := Vector3(seat.apart, seat.knee.y, seat.knee.z)
	var foot: Vector3 = seat.foot + Vector3(seat.wide - seat.eye.x, 0, 0)
	return minf(p.distance_to(Geometry3D.get_closest_point_to_segment(p, hip, knee)) - 0.080, p.distance_to(Geometry3D.get_closest_point_to_segment(p, knee, foot)) - 0.066)


## The holes of a board, which it remembers. `beside`: those around a flight computer that is in the board itself.
func _cuts(board: Dictionary, place: Transform3D, beside: bool) -> Array[PackedVector2Array]:
	var cuts: Array[PackedVector2Array] = []
	var found: Dictionary = board.beside if beside else board.holes
	for name: String in found:
		var hole: Array = found[name]
		var size: String = hole[2]
		var at := Vector2(hole[0], -hole[1]) / 1000.0
		var wide := float(size.get_slice("x", 0)) / 1000.0
		if size.contains("x"):
			cuts.append(Forms.rounded(at, Vector2(wide, float(size.get_slice("x", 1)) / 1000.0), 0.003))
		else:
			cuts.append(Forms.circle(at, wide / 2.0 + 0.0006))
		(beside_holes if beside else holes)[board.seat + "_" + name] = {size = size, wide = wide, at = place * Transform3D(Basis.IDENTITY, Vector3(at.x, at.y, 0.0))}
	return cuts


## Lets the cable go: yellow.
func _release(at: Vector3, turn: Basis) -> void:
	var out := turn.z
	forms.turned([Vector2(0.0185, 0.0), Vector2(0.0185, 0.0016), Vector2(0.0, 0.0018)], at, out, "metal", 28)
	forms.turned([Vector2(0.0032, 0.0), Vector2(0.0032, 0.020), Vector2(0.006, 0.020), Vector2(0.0135, 0.026), Vector2(0.0170, 0.034), Vector2(0.0165, 0.043), Vector2(0.0110, 0.050), Vector2(0.0, 0.052)], at, out, "yellow", 24)


## A cowl over the dials with a rounded lip, that runs forward and gets smaller.
func _cowl(board: Dictionary, place: Transform3D, ring: PackedVector2Array, seat: Dictionary) -> void:
	var limit: float = -board.get("cowl", 0.12)
	var arc := PackedVector3Array()
	var upper := PackedVector2Array()
	for p in ring:
		# As far as the ends of its wings, if it has some.
		if p.y <= limit or not upper.is_empty() and p.x < upper[-1].x - 0.0005:
			break
		upper.append(p)
	for i in range(upper.size() - 1, 0, -1):
		arc.append(Vector3(-upper[i].x, upper[i].y, 0))
	for p in upper:
		arc.append(Vector3(p.x, p.y, 0))
	arc = Forms.even(arc, 49)
	var away := PackedVector3Array()
	for i in arc.size():
		var along := (arc[mini(i + 1, arc.size() - 1)] - arc[maxi(i - 1, 0)]).normalized()
		away.append(Vector3(-along.y, along.x, 0))
	var lip: float = board.get("lip", 0.036)
	var rows: Array[PackedVector3Array] = []
	# From the board itself, so that no light comes in between.
	for given: Array in [[-0.0015, -0.0020], [0.004, 0.0002], [0.004, lip * 0.8], [0.006, lip * 0.95], [0.010, lip], [0.0135, lip * 0.92], [0.015, lip * 0.75], [0.015, 0.0]]:
		var row := PackedVector3Array()
		for i in arc.size():
			row.append(place * (arc[i] + away[i] * given[0] + Vector3(0, 0, given[1])))
		rows.append(row)
	# Of bare metal in some.
	if _spec.has("rim"):
		forms.sheet(rows, _spec.rim, 60.0, place.origin + Vector3(0, 1.0, 0.6))
		rows = [rows[-1]]
	var start := rows[-1]
	# Over the feet, as far as the front of the glass.
	var long := clampf(place.origin.z - _from + 0.02, 0.10, 0.62) if board.seat == "front" else 0.20
	var last := place.origin.z - long
	# Smaller there, and below the glass.
	var top := minf(place.origin.y - 0.02, _roof(last, 0.08) - 0.035)
	var middle := top - 0.5 * (place.origin.y - start[0].y)
	for step in range(1, 13):
		var t := step / 12.0
		var s := t * t * (1.4 - 0.4 * t)
		var row := PackedVector3Array()
		for i in start.size():
			var p := start[i]
			var far := Vector3(place.origin.x + (p.x - place.origin.x) * 0.62, middle + (p.y - (place.origin.y + start[0].y) / 2.0) * 0.72, last)
			var at := Vector3(lerpf(p.x, far.x, s), lerpf(p.y, far.y, s), lerpf(p.z, far.z, t))
			# A narrow nose gets smaller sooner.
			at.x = signf(at.x) * clampf(absf(at.x) + room_at(at) - 0.008, 0.0, absf(at.x))
			row.append(at)
		rows.append(row)
	forms.sheet(rows, "cowl", 60.0, place.origin + Vector3(0, 1.0, 0.6))
	# Where the compass stands, in the middle: the same curve as above.
	var back := minf(long * 0.38, 0.115)
	var part := back / long
	var crest := start[start.size() / 2].y
	var ahead := middle + (crest - (place.origin.y + start[0].y) / 2.0) * 0.72
	seat.cowl = Vector3(place.origin.x, lerpf(crest, ahead, part * part * (1.4 - 0.4 * part)) - 0.003, place.origin.z - back)


# --- Small things -----------------------------------------------------------------------------------------

func _details() -> void:
	var seat := seats[0]
	_compass(seat)
	if _style() == "shell":
		# Fresh air: a nozzle that turns, on each side of the board.
		for hand: float in [-1.0, 1.0]:
			var z: float = seat.board.z + 0.05
			var up := minf(_rest_height(seat) + 0.13, _of.sill_at(z) - 0.065)
			var at := Vector3(hand * (_wall(z, up) - 0.002), up, z)
			var out := Vector3(-hand, 0.12, 0.45).normalized()
			forms.turned([Vector2(0.027, -0.004), Vector2(0.027, 0.004), Vector2(0.024, 0.008), Vector2(0.020, 0.008), Vector2(0.020, 0.002)], at, out, "dark", 28, 40.0, false)
			forms.turned([Vector2(0.0195, 0.0), Vector2(0.0195, 0.006), Vector2(0.016, 0.012), Vector2(0.009, 0.0145), Vector2(0.0085, 0.008), Vector2(0.0, 0.0075)], at, out, "rubber", 28)
	# A microphone on a neck that bends, from the left wall.
	if not _open and _spec.get("microphone", _style() == "shell"):
		var z: float = seat.board.z + 0.10
		var up := _of.sill_at(z) - 0.045
		var foot := Vector3(-(_wall(z, up) - 0.004), up, z)
		var mouth: Vector3 = seat.sits + Vector3(-0.150, -0.185, -0.290)
		forms.node = THIN
		forms.tube(PackedVector3Array([foot, foot + Vector3(0.05, 0.035, 0.05), foot.lerp(mouth, 0.55) + Vector3(-0.01, 0.045, 0), mouth]), [0.0024], "dark", 10, 40)
		forms.tube(PackedVector3Array([mouth, mouth + (seat.sits + Vector3(0, -0.07, -0.09) - mouth).normalized() * 0.022]), [0.0050, 0.0058, 0.0050], "rubber", 14, 6, true)
		forms.node = Forms.STILL
	for one in seats:
		# A pocket for maps on each wall.
		for hand: float in [-1.0, 1.0]:
			if one.eye.x != 0.0 and hand != signf(one.eye.x):
				continue
			_pocket(one, hand)
	# A shelf behind the last head.
	var last := seats[-1]
	var from: float = minf(last.sits.z + 0.20, _to - 0.10)
	var rows: Array[PackedVector3Array] = []
	for i in 7:
		var z := lerpf(from, _to - 0.014, i / 6.0)
		var up := _of.sill_at(z) - 0.05
		var row := PackedVector3Array()
		var half := _wall(z, up)
		for k in 15:
			row.append(Vector3(lerpf(-half, half, k / 14.0), up + (0.0 if i > 0 else -0.02), z))
		rows.append(row)
	if not _open and _to - from > 0.06:
		forms.sheet(rows, "carpet" if _style() == "shell" else "linen", 40.0, Vector3(0, last.sits.y + 0.5, last.sits.z))


func _pocket(seat: Dictionary, hand: float) -> void:
	var rows: Array[PackedVector3Array] = []
	var edge := PackedVector3Array()
	var low: float = _rest_height(seat) + 0.012
	var tall := minf(0.13, _of.sill_at(seat.hips.z) - 0.06 - low)
	if tall < 0.05:
		return
	for i in 20:
		var t := i / 19.0
		var z: float = seat.hips.z - 0.085 + 0.21 * t
		var row := PackedVector3Array()
		for k in 12:
			var s := k / 11.0
			var up := low + tall * s + 0.006 * sin(PI * t)
			var bulge := 0.024 * pow(sin(PI * t), 0.6) * pow(sin(PI * minf(s * 0.62 + 0.05, 1.0)), 0.8)
			row.append(Vector3(hand * (_wall(z, up) - 0.002 - bulge), up, z))
		rows.append(row)
		edge.append(row[-1] + Vector3(-hand * 0.001, 0.001, 0))
	forms.sheet(rows, "leather", 70.0, Vector3(0, seat.sits.y, seat.hips.z))
	forms.tube(edge, [0.0036], "webbing", 8)


## Where the plate with the speeds is: on the right wall, facing the pilot.
func plate_place() -> Transform3D:
	var seat := seats[0]
	var aft: float = seat.hips.z - 0.09
	var up: float = minf(_rest_height(seat) + 0.115, _of.sill_at(aft) - 0.060)
	var out := (_point(aft, _angle(aft, up) + 0.02, 0.0) - _point(aft, _angle(aft, up) - 0.02, 0.0)).cross(_point(aft + 0.01, _angle(aft, up), 0.0) - _point(aft - 0.01, _angle(aft, up), 0.0)).normalized()
	if out.x > 0.0:
		out = -out
	var side := (Vector3.BACK - out * out.z).normalized()
	return Transform3D(Basis(side, out.cross(side), out), _point(aft, _angle(aft, up), SKIN + 0.004))


## On its foot on the cowl.
func _compass(seat: Dictionary) -> void:
	var foot: Vector3 = seat.get("cowl", Vector3(seat.eye.x, seat.eye.y - 0.17, seat.board.z - 0.06))
	if not _open:
		# Below the canopy, or the skin before it: nearer to the edge of the cowl if it would sink into it.
		var below := func(aft: float) -> float: return minf(_roof(aft - 0.03, 0.03), _roof(aft + 0.03, 0.03)) - 0.088
		if seat.has("cowl"):
			var edge: Vector3 = seat.place.origin
			var from := foot
			for step in range(1, 9):
				if below.call(foot.z) >= foot.y:
					break
				foot = from.lerp(edge, step / 10.0)
		foot.y = minf(foot.y, below.call(foot.z))
	else:
		# On the deck, ahead of the windscreen, where it hides no dial.
		foot = Vector3(0, 0, _from - 0.055)
		foot.y = _roof(foot.z, 0.0)
	forms.turned([Vector2(0.024, -0.012), Vector2(0.022, 0.002), Vector2(0.011, 0.006), Vector2(0.009, 0.018)], foot, Vector3.UP, "dark", 24)
	var middle := foot + Vector3(0, 0.044, 0)
	var look := Vector3(0, 0.18, 1.0).normalized()
	var outer: Array[Vector2] = [Vector2(0.0, -0.0325)]
	var ball := 0.035
	for k in range(20, 0, -1):
		var a := lerpf(0.80, PI, k / 21.0)
		outer.append(Vector2(ball * sin(a) * 0.93, ball * cos(a) * 0.93))
	outer.append_array([Vector2(0.0244, 0.0222), Vector2(0.0240, 0.0246), Vector2(0.0251, 0.0262)])
	for k in 22:
		var a := lerpf(0.80, PI, k / 21.0)
		outer.append(Vector2(ball * sin(a), ball * cos(a)))
	forms.turned(outer, middle, look, "dark", 32, 40.0, false)
	forms.box(Vector3(0.0011, 0.036, 0.0008), middle + look * 0.0292, "red", Basis(Vector3.RIGHT, -0.18), 0.0002)
	seat.compass = middle
