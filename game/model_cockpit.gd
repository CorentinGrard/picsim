class_name ModelCockpit
extends Cockpit
## The cockpit of a detailed model: its parts move with the controls, its holes hold instruments, and the pilots reach for the
## stick, the pedals and the airbrakes.

## Which instrument is in which hole. Those of the Twin III are where the flight manual of the Twin II puts them; where it says
## "variable" or names the unit of another variometer, an instrument that the game has.
const FITTED := {
	twin3 = {
		front_2 = "indicator", front_3 = "airspeed", front_4 = "vane", front_5 = "altimeter", front_6 = "averager", front_7 = "load",
		front_8 = "ball", front_9 = "thermometer", front_10 = "logger",
		back_1 = "altimeter", back_2 = "airspeed", back_3 = "vane", back_4 = "electronic", back_5 = "ball", back_6 = "load",
	},
}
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
var _limbs: Array[Dictionary] = []
var _brake_rest := {}
var _on_brake := 0.0
var _idle := 100.0
var _old := 0.0
## What was hung into the model, which knows nothing about it: instruments, the card of the compass, the second person.
var _added: Array[Node3D] = []


func build(flight: GliderFlight, model: GliderModel) -> void:
	_model = model
	_prepare(flight)
	var detailed: Node3D = model.detailed
	for node: Node3D in detailed.find_children("*", "Node3D", true, false):
		_parts[String(node.name)] = node
	for name: String in _parts:
		if name.begins_with("hole_"):
			var words := name.split("_")
			var hole: Node3D = _parts[name]
			var fitted: Dictionary = FITTED[flight.shape().id]
			_hang(hole, Dial.new(fitted[words[1] + "_" + words[2]], float(words[3]) / 1000.0, _view.get_texture(), 0.5))
	var used: Array[String] = []
	for id: String in FITTED[flight.shape().id].values() + ["electronic", "plate"]:
		if not used.has(id):
			used.append(id)
	panel.used = used
	if _parts.has("plate"):
		_hang(_parts.plate, Dial.new("plate", 0.105, _view.get_texture(), 0.45))
	_card = _compass_card(0.027, 0.021)
	_hang(_parts.compass, _card)
	for part: String in ["stick", "rear_stick", "brake", "rear_brake", "trim", "rear_trim", "pedal_left", "pedal_right", "rear_pedal_left", "rear_pedal_right"]:
		_parts[part].set_meta("rest", _parts[part].transform)
	_seat_people()


func _hang(where: Node, what: Node3D) -> void:
	where.add_child(what)
	_added.append(what)


## In front of a real cockpit, nothing of this one shows.
func set_shown(shown: bool, dials_only := false) -> void:
	super(shown, dials_only)
	for thing in _added:
		thing.visible = not _dials_only
	_old = 0.0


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
