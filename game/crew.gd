class_name Crew
extends RefCounted
## The people in a glider. Their hands and feet stay on what they hold, wherever it moves.

## Seconds that the left hand takes to get to the airbrakes, and that it stays there once they are closed.
const REACHES := 0.45
const STAYS := 2.5
## How far elbows may go out, compared with down: the first that the hull leaves room for. Then how thick they are, metres.
const ELBOWS: Array[float] = [0.8, 0.55, 0.3, 0.1, -0.1, -0.3, -0.6]
const ELBOW := 0.050

var people: Array[Person] = []
var _seats: Array[Dictionary]
## For each person, how far the right elbow goes out, and the left one.
var _elbows: Array[Array] = []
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


## Lets the elbows go as far out as the hull leaves room, wherever the hands may be.
func _find_room(interior: Interior, i: int) -> void:
	var seat := _seats[i]
	for side in 2:
		var ways: Array = [0.0]
		if side == 1 and i == 0 and seat.has("brake"):
			ways.append(1.0)
		var poses: Array = [0.0] if side == 1 else [0.0, 1.0, -1.0]
		var best := -INF
		var found: float = ELBOWS[0]
		for out: float in ELBOWS:
			_elbows[i][side] = out
			var free := INF
			for way: float in ways:
				for pose: float in poses:
					people[i].sit(seat.sits, seat.hips.y)
					_put_arm(i, side, tilt_of(pose, pose), way, 0.0)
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


## Everybody holds the same controls, which move together. Only the first one takes the airbrakes, `reached` of the way.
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
		var way := smoothstep(0.0, 1.0, _on_brake) if i == 0 and seat.has("brake") else 0.0
		for side in 2:
			_put_arm(i, side, tilt, way, airbrakes)
		for side in 2:
			var hand := 1.0 if side == 0 else -1.0
			person.put_foot(side, seat.foot + Vector3(hand * seat.wide, 0, -Interior.ANKLES * rudder * hand), 0.93 - Interior.SOLES * rudder * hand, seat.aside)
		person.show_pose()


## The right hand is on the stick, and the left one on the knee, or `way` from there to the lever of the airbrakes.
func _put_arm(i: int, side: int, tilt: Basis, way: float, airbrakes: float) -> void:
	var seat := _seats[i]
	var out: float = _elbows[i][side]
	if side == 0:
		var right := on_stick(seat, tilt)
		people[i].put_hand(0, right.origin, right.basis, Vector3(out, -1.0, 0.25), 1.0)
		return
	var knee: Vector3 = seat.knee
	var lies: Vector3 = (seat.hips as Vector3).lerp(knee, 0.52) + Vector3(-lerpf(0.112, seat.apart, 0.52) - 0.004, 0.088, 0)
	var rests := Person.hand_at(1, lies, Vector3(1.0, -0.28, 0.0), Vector3(0.10, (knee.y - seat.hips.y) * 1.1, -1.0), 0.0)
	if way > 0.0:
		rests = rests.interpolate_with(on_brake(seat.brake, airbrakes), way)
		rests.origin += Vector3(0.03, 0.05, 0.02) * sin(way * PI)
	people[i].put_hand(1, rests.origin, rests.basis, Vector3(-out, -1.0, 0.35), smoothstep(0.55, 1.0, way))


## Where the right hand is on the stick: from behind and from the right, the palm to the left.
static func on_stick(seat: Dictionary, tilt: Basis) -> Transform3D:
	return Person.hand_at(0, seat.stick + tilt * (seat.grip - seat.stick), tilt * Vector3(0.0, 1.0, 0.10), Vector3(-0.35, 0.05, -1.0), 1.0)


## Where the left hand is on the lever of the airbrakes, which is at `brake` when they are closed.
static func on_brake(brake: Vector3, airbrakes: float) -> Transform3D:
	return Person.hand_at(1, brake + Interior.BRAKE * airbrakes + Vector3(0.015, -0.018, 0.008), Vector3(0.05, 1.0, -0.25), Vector3(-0.75, 0.0, -0.75), 1.0)


static func tilt_of(elevator: float, aileron: float) -> Basis:
	return Basis.from_euler(Vector3(deg_to_rad(14.0 * elevator), 0, deg_to_rad(-15.0 * aileron)))


func update(flight: GliderFlight, delta: float) -> void:
	_idle = 0.0 if flight.airbrakes > 0.01 else _idle + delta
	_on_brake = move_toward(_on_brake, 1.0 if _idle < STAYS else 0.0, delta / REACHES)
	move(flight.elevator, flight.aileron, flight.rudder, flight.airbrakes)
