class_name Crew
extends RefCounted
## The people in a glider. Their hands and feet stay on what they hold, wherever it moves.

## Seconds that the left hand takes to get to the airbrakes and back, and that it stays there once they are closed.
const REACHES := 0.5
const RETURNS := 0.9
const STAYS := 2.5
## Part of that way after which it holds the lever, which waits for it. Then how fast it catches up, in whole ways a second.
const HOLDS := 0.9
const PULLS := 3.5
## How far its fingers point to the wall at the lever, degrees: the first that leaves so much room behind the knuckles, metres.
const TURNS: Array[float] = [22.0, 30.0, 38.0, 46.0, 54.0]
const KNUCKLES := 0.013
## How far elbows may go out, compared with down: the first that the hull leaves room for. Then how thick they are, metres.
const ELBOWS: Array[float] = [0.8, 0.55, 0.3, 0.1, -0.1, -0.3, -0.6]
const ELBOW := 0.050

var people: Array[Person] = []
var _seats: Array[Dictionary]
## For each person, how far the right elbow goes out, and the left one.
var _elbows: Array[Array] = []
## Where the lever of the airbrakes is, from 0 to 1: that of the glider, as soon as the hand is there.
var lever := 0.0
var _on_brake := 0.0
var _idle := 100.0
## What the controls were when everybody was last moved.
var _shown := []


func _init(interior: Interior, parent: Node3D, studio: bool) -> void:
	_seats = interior.seats
	for seat in _seats:
		var person := Person.new(seat.who)
		person.set_studio(studio)
		parent.add_child(person)
		people.append(person)
		person.sit(seat.sits, seat.hips.y)
		person.set_meta("wrists", [])
		_elbows.append([ELBOWS[0], ELBOWS[0]])
	for i in people.size():
		_find_room(interior, i)
	move(0.0, 0.0, 0.0, 0.0)
	for person in people:
		person.lay_fingers()
		person.show_pose()


## Lets the elbows go as far out as the hull leaves room, wherever the hands may be.
func _find_room(interior: Interior, i: int) -> void:
	var seat := _seats[i]
	if i == 0 and seat.has("brake"):
		for end in 2:
			for turn in TURNS:
				seat.turns[end] = deg_to_rad(turn)
				people[i].sit(seat.sits, seat.hips.y)
				_put_arm(i, 1, Basis.IDENTITY, 1.0, end)
				if ["index_01_l", "pinky_01_l", "pinky_02_l", "middle_02_l"].all(func(called: String) -> bool: return interior.room_at(people[i].placed(people[i].bone(called))) > KNUCKLES):
					break
	for side in 2:
		var ways: Array = [[0.0, 0.0]]
		if side == 1 and i == 0 and seat.has("brake"):
			ways.append_array([[1.0, 0.0], [1.0, 1.0]])
		var poses: Array = [0.0] if side == 1 else [0.0, 1.0, -1.0]
		var best := -INF
		var found: float = ELBOWS[0]
		for out: float in ELBOWS:
			_elbows[i][side] = out
			var free := INF
			for way: Array in ways:
				for pose: float in poses:
					people[i].sit(seat.sits, seat.hips.y)
					_put_feet(i, 0.0)
					_put_arm(i, side, tilt_of(pose, pose), way[0], way[1])
					free = minf(free, interior.room_at(people[i].placed(people[i].bone("lowerarm_" + Person.SIDES[side]))) - ELBOW)
			if free > best + 0.001:
				best = free
				found = out
			if free > 0.010:
				break
		_elbows[i][side] = found


## Not at all in front of a real cockpit.
func set_shown(shown: bool) -> void:
	for person in people:
		person.visible = shown


## Everybody holds the same controls, which move together. Only the first one takes the airbrakes.
func move(elevator: float, aileron: float, rudder: float, airbrakes: float) -> void:
	var now := [elevator, aileron, rudder, airbrakes, _on_brake]
	if now == _shown:
		return
	_shown = now
	var tilt := tilt_of(elevator, aileron)
	for i in people.size():
		var person := people[i]
		var seat := _seats[i]
		person.sit(seat.sits, seat.hips.y)
		var way := _on_brake if i == 0 and seat.has("brake") else 0.0
		# First the legs, since a hand lies on one.
		_put_feet(i, rudder)
		for side in 2:
			_put_arm(i, side, tilt, way, airbrakes)
		person.show_pose()


func _put_feet(i: int, rudder: float) -> void:
	var seat := _seats[i]
	for side in 2:
		var hand := 1.0 if side == 0 else -1.0
		people[i].put_foot(side, seat.foot + Vector3(hand * seat.wide, 0, -Interior.ANKLES * rudder * hand), 0.93 - Interior.SOLES * rudder * hand, seat.aside)


## The right hand is on the stick, and the left one on the thigh, or `way` from there to the lever of the airbrakes.
func _put_arm(i: int, side: int, tilt: Basis, way: float, airbrakes: float) -> void:
	var seat := _seats[i]
	var out: float = _elbows[i][side]
	if side == 0:
		var right := on_stick(seat, tilt)
		people[i].put_hand(0, right.origin, right.basis, Vector3(out, -1.0, 0.25), 1.0)
		return
	var there := on_leg(people[i])
	var closed := 0.0
	if way > 0.0:
		var holds := on_brake(seat, airbrakes)
		# It lifts, comes from behind with its fingers open, and closes them around the grip at the end.
		var goes := smoothstep(0.0, 0.78, way)
		var takes := smoothstep(0.55, HOLDS, way)
		var before := holds.origin - holds.basis.y * 0.050 + Vector3(0.006, 0.012, 0.0)
		var lifts := Vector3(0.010, 0.055, 0.0) * sin(goes * PI)
		there = Transform3D(Basis(there.basis.get_rotation_quaternion().slerp(holds.basis.get_rotation_quaternion(), goes)), there.origin.lerp(before, goes).lerp(holds.origin, takes) + lifts)
		closed = lerpf(0.18 * goes, 1.0, takes)
	people[i].put_hand(1, there.origin, there.basis, Vector3(-out, -1.0, 0.35), closed)


## Where the left hand lies on the thigh of `who`.
static func on_leg(who: Person) -> Transform3D:
	var ahead := who.on_thigh(0.80, 2.0) - who.on_thigh(0.40, 10.0)
	var inwards := who.on_thigh(0.55, -12.0) - who.on_thigh(0.55, 28.0)
	var off := inwards.cross(ahead).normalized()
	return Person.hand_at(1, who.on_thigh(0.55, 8.0) + off * 0.006, inwards, ahead, 0.0)


## Where the right hand is on the stick: from behind and from the right, the palm to the left.
static func on_stick(seat: Dictionary, tilt: Basis) -> Transform3D:
	return Person.hand_at(0, seat.stick + tilt * (seat.grip - seat.stick), tilt * Vector3(0.0, 1.0, 0.10), Vector3(-0.35, 0.05, -1.0), 1.0)


## Where the left hand is on the lever of the airbrakes. It turns around the grip as it comes nearer.
static func on_brake(seat: Dictionary, airbrakes: float) -> Transform3D:
	var turned := lerpf(seat.turns[0], seat.turns[1], airbrakes)
	return Person.hand_at(1, seat.brake + seat.pulls * airbrakes + Vector3(0.015, -0.018, 0.008), Vector3(0.05, 1.0, -0.25), Vector3(-sin(turned), 0.0, -cos(turned)), 1.0)


static func tilt_of(elevator: float, aileron: float) -> Basis:
	return Basis.from_euler(Vector3(deg_to_rad(14.0 * elevator), 0, deg_to_rad(-15.0 * aileron)))


func update(flight: GliderFlight, delta: float) -> void:
	_idle = 0.0 if maxf(flight.airbrakes, lever) > 0.01 else _idle + delta
	var needed := _idle < STAYS
	_on_brake = move_toward(_on_brake, 1.0 if needed else 0.0, delta / (REACHES if needed else RETURNS))
	if _on_brake >= HOLDS:
		lever = move_toward(lever, flight.airbrakes, delta * PULLS)
	move(flight.elevator, flight.aileron, flight.rudder, lever)


## The hand and the lever where they will be in a moment.
func settle(flight: GliderFlight) -> void:
	lever = flight.airbrakes
	_on_brake = 1.0 if lever > 0.01 else 0.0
	_idle = 0.0 if lever > 0.01 else 100.0
	update(flight, 0.0)
