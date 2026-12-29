class_name ModelCockpit
extends Cockpit
## The cockpit of a detailed model: its parts move with the controls, its holes hold instruments, and the pilots reach for the
## stick, the pedals and the airbrakes.

## How far the second seat is from the first.
const BEHIND := Vector3(0, 0.03, 1.075)
## Seconds that the left hand takes to get to the airbrakes, and that it stays there once they are closed.
const REACHES := 0.45
const STAYS := 2.5
## Seconds between two pictures of the dials for those who look from outside.
const RARELY := 1.0
## How far a pedal moves each way, metres.
const PEDALS := 0.040

var _parts := {}
## The holes with the usual board in front, and with the one that is cut for a flight computer, if there is one.
var _usual := {}
var _beside := {}
var _limbs: Array[Dictionary] = []
var _brake_rest := {}
var _on_brake := 0.0
var _idle := 100.0
var _old := 0.0
## What was hung into the model for good, which knows nothing about it: the card of the compass, the second person.
var _added: Array[Node3D] = []


func build(flight: GliderFlight, model: GliderModel, fitted: InstrumentPanel) -> void:
	_model = model
	_sky = 0.5
	_prepare(flight)
	var detailed: Node3D = model.detailed
	for node: Node3D in detailed.find_children("*", "Node3D", true, false):
		_parts[String(node.name)] = node
	for name: String in _parts:
		# Its board, its seat, its number and its size.
		var words := name.split("_")
		if words.size() == 4 and words[0] in ["hole", "beside"]:
			var hole := {size = words[3], wide = float(words[3]) / 1000.0, at = _parts[name]}
			(_usual if words[0] == "hole" else _beside)[words[1] + "_" + words[2]] = hole
	if _usual.has("front_2"):
		var spot := Node3D.new()
		spot.transform = _usual.front_2.at.transform
		_usual.front_2.at.get_parent().add_child(spot)
		_usual.front_arm = {size = "arm", at = spot, out = ARM.x, arm = ARM}
	if not _beside.is_empty():
		var screen: Dictionary = _beside.front_arm
		_beside.erase("front_arm")
		_beside.front_arm = {size = "arm", at = screen.at, in_board = true}
		for place: String in _usual:
			if place.begins_with("back"):
				_beside[place] = _usual[place]
	if _parts.has("plate"):
		_plate = {wide = 0.105, at = _parts.plate}
	fit(fitted)
	_card = _compass_card(0.027, 0.021)
	_hang(_parts.compass, _card)
	for part: String in ["stick", "rear_stick", "brake", "rear_brake", "trim", "rear_trim", "pedal_left", "pedal_right", "rear_pedal_left", "rear_pedal_right"]:
		_parts[part].set_meta("rest", _parts[part].transform)
	_seat_people()


func _hang(where: Node, what: Node3D) -> void:
	where.add_child(what)
	_added.append(what)


func fit(fitted: InstrumentPanel) -> void:
	var in_board: bool = not _beside.is_empty() and FlightComputer.on_panel(fitted).get("side", "") == "board"
	holes = _beside if in_board else _usual
	if not _beside.is_empty():
		_parts.front_board.visible = not in_board
		_parts.front_board_beside.visible = in_board
		var other := _usual if in_board else _beside
		for place: String in other:
			if place.begins_with("front") and other[place].has("holds"):
				other[place].holds.free()
				other[place].erase("holds")
	super(fitted)
	_old = 0.0
	_show_added()


## In front of a real cockpit, nothing of this one shows.
func set_shown(shown: bool, dials_only := false) -> void:
	super(shown, dials_only)
	_show_added()
	_old = 0.0


func _show_added() -> void:
	for thing in _added:
		thing.visible = not _dials_only
	for hole: Dictionary in holes.values() + [_plate]:
		if hole.has("holds"):
			hole.holds.visible = not _dials_only


## The person in the second seat is the same as in the first, and holds the same controls, which move together.
func _seat_people() -> void:
	for seat in 2:
		var moved := BEHIND * seat
		var body := {}
		for part: String in ["body", "upper_arm", "forearm", "hand", "left_upper_arm", "left_forearm", "left_hand", "left_fist", "thigh_left", "thigh_right", "shin_left", "shin_right", "shoe_left", "shoe_right", "head"]:
			var node: Node3D = _parts[part]
			if seat == 1:
				node = node.duplicate()
				_hang(_parts[part].get_parent(), node)
				node.position += moved
			body[part] = node
			node.set_meta("rest", node.transform)
		var prefix := "rear_" if seat == 1 else ""
		_limbs.append({
			body = body, stick = _parts[prefix + "stick"], pedals = [_parts[prefix + "pedal_left"], _parts[prefix + "pedal_right"]],
			arm = Limb.new(body.upper_arm, body.forearm, body.hand.position), left_arm = Limb.new(body.left_upper_arm, body.left_forearm, body.left_hand.position),
			legs = [Limb.new(body.thigh_left, body.shin_left, body.shoe_left.position), Limb.new(body.thigh_right, body.shin_right, body.shoe_right.position)],
			lays = body.left_hand.transform, holds = body.left_fist.transform, brakes = seat == 0})
	set_inside(false)


func behind(seat: String) -> Vector3:
	return BEHIND if seat == "back" else Vector3.ZERO


func room_for_computer() -> Array[String]:
	var found: Array[String] = []
	if not _beside.is_empty():
		found.assign(_usual.keys().filter(func(place: String) -> bool: return not _beside.has(place)))
	return found


func show_board_alone() -> void:
	for person in _limbs:
		for part: Node3D in person.body.values():
			part.visible = false


## Whether the eyes are those of the first pilot, who then has no head.
func set_inside(inside: bool) -> void:
	_limbs[0].body.head.visible = not inside


func update(readings: Dictionary, instruments: Dictionary, flight: GliderFlight) -> void:
	if visible or _dials_only:
		_show_dials(readings, instruments, flight)
	else:
		_old -= get_process_delta_time()
		if _old <= 0.0:
			_old = RARELY
			_show_dials(readings, instruments, flight)
			_view.render_target_update_mode = SubViewport.UPDATE_ONCE
	if not _model.visible or _dials_only:
		return
	_card.rotation.y = deg_to_rad(instruments.compass)
	var tilt := Basis.from_euler(Vector3(deg_to_rad(14.0 * flight.elevator), 0, deg_to_rad(-15.0 * flight.aileron)))
	for part: String in ["stick", "rear_stick"]:
		_parts[part].basis = tilt
	for part: String in ["pedal_", "rear_pedal_"]:
		for side: String in ["left", "right"]:
			_move(part + side, Vector3(0, 0, (PEDALS if side == "left" else -PEDALS) * flight.rudder))
	for part: String in ["brake", "rear_brake"]:
		_move(part, Vector3(0.028 * flight.airbrakes, -0.012 * flight.airbrakes, 0.20 * flight.airbrakes))
	for part: String in ["trim", "rear_trim"]:
		_move(part, Vector3(0, 0, 0.045 * flight.trim))
	var delta := get_process_delta_time()
	_idle = 0.0 if flight.airbrakes > 0.01 else _idle + delta
	_on_brake = move_toward(_on_brake, 1.0 if _idle < STAYS else 0.0, delta / REACHES)
	for person in _limbs:
		_pose(person, tilt)


func _move(part: String, by: Vector3) -> void:
	_parts[part].transform = (_parts[part].get_meta("rest") as Transform3D).translated(by)


func _pose(person: Dictionary, tilt: Basis) -> void:
	var body: Dictionary = person.body
	var foot: Vector3 = person.stick.position
	var hand: Transform3D = body.hand.get_meta("rest")
	body.hand.transform = Transform3D(tilt, foot) * Transform3D(Basis.IDENTITY, -foot) * hand
	person.arm.reach(body.hand.position)
	for i in 2:
		var shoe: Node3D = [body.shoe_left, body.shoe_right][i]
		var pedal: Node3D = person.pedals[i]
		shoe.transform = (shoe.get_meta("rest") as Transform3D).translated(pedal.position - (pedal.get_meta("rest") as Transform3D).origin)
		person.legs[i].reach(shoe.position)
	# Only the first pilot takes the airbrakes. The hand goes there in a curve, and closes around the grip when it arrives.
	var way := smoothstep(0.0, 1.0, _on_brake) if person.brakes else 0.0
	var holds: Transform3D = person.holds
	if person.brakes:
		holds = holds.translated(_parts.brake.position - (_parts.brake.get_meta("rest") as Transform3D).origin)
	var there := (person.lays as Transform3D).interpolate_with(holds, way)
	there.origin += Vector3(0.03, 0.05, 0.03) * sin(way * PI)
	body.left_hand.visible = way < 0.6
	body.left_fist.visible = not body.left_hand.visible
	(body.left_hand if body.left_hand.visible else body.left_fist).transform = there
	# The elbow comes down, so that the arm passes beside the trim.
	person.left_arm.reach(there.origin, Vector3(0.9, -1.3, 0.0) * way)
