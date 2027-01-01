class_name Cockpit
extends Node3D
## What moves in a cockpit: instruments in their holes, the compass, stick, pedals and levers, and the people who hold them. What
## stands still is made by `Interior`, with the board that `Boards` has for the glider.
##
## Colours of handles are those that gliders must have (CS 22.780): airbrakes blue, trim green, tow release
## yellow, canopy release red.

## Where the middle of the flight computer is, from the middle of the uppermost hole, metres, how far it turns towards the pilot,
## degrees, and the room that it leaves to the wall.
const ARM := Vector3(0.226, 0.020, 0.040)
const ARM_TURNS := 22.0
const ARM_LEAVES := 0.10
## Seconds between two pictures of the dials for those who look from outside.
const RARELY := 1.0
const LONGEST := 0.105
const BLACK := Color(0.045, 0.045, 0.05)

var faces := Instruments.new()
## What is in the holes, and which holes there are: `size` as instruments are made for it, `wide` as it is drawn, metres, `at`,
## which carries the instrument, and that itself, `holds`.
var panel: InstrumentPanel
var holes := {}
## The holes of the usual board, and of the one that is cut for a flight computer, if there is one.
var _usual := {}
var _beside := {}
## The place of the plate with the speeds, in the same way. Every glider must have it, so no panel can leave it out.
var _plate := {}
var _view := SubViewport.new()
## Whether only the dials are used, elsewhere on the screen.
var _dials_only := false
var _shown := false
var _parts := {}
var _card: Node3D
var _settings: PackedFloat64Array
var _folds := false
var _model: GliderModel
var _old := 0.0
var _behind := Vector3.ZERO


func build(flight: GliderFlight, model: GliderModel, fitted: InstrumentPanel) -> void:
	_model = model
	_prepare(flight)
	var interior := model.interior
	_parts = interior.parts
	if interior.seats.size() > 1:
		_behind = interior.seats[1].eye - interior.seats[0].eye
	for given: Array in [[interior.holes, _usual], [interior.beside_holes, _beside]]:
		for place: String in given[0]:
			var hole: Dictionary = given[0][place]
			var at: Transform3D = hole.at
			given[1][place] = {size = hole.size, wide = hole.wide, at = _spot(at), sky = interior.forms.light.at(at * Vector3(0, 0, 0.012), at.basis.z)}
	_add_arm(interior)
	if not _beside.is_empty():
		var screen: Dictionary = _beside.front_arm
		_beside.erase("front_arm")
		_beside.front_arm = {size = "arm", at = screen.at, sky = screen.sky, in_board = true}
		for place: String in _usual:
			if place.begins_with("back"):
				_beside[place] = _usual[place]
	var at := interior.plate_place()
	_plate = {wide = LONGEST, at = _spot(at), sky = interior.forms.light.at(at * Vector3(0, 0, 0.004), at.basis.z)}
	fit(fitted)
	_card = _compass_card(0.026, 0.026)
	_card.position = interior.seats[0].compass
	add_child(_card)
	for part: String in _parts:
		_parts[part].set_meta("rest", _parts[part].position)


## The flight computer, beside the uppermost hole.
func _add_arm(interior: Interior) -> void:
	var highest := ""
	for place: String in _usual:
		if place.begins_with("front") and (highest == "" or _usual[place].at.position.y > _usual[highest].at.position.y):
			highest = place
	var spot: Transform3D = _usual[highest].at.transform
	# In the middle of the board, at that height.
	spot.origin.x = interior.seats[0].board.x if interior.seats[0].eye.x == 0.0 else 0.0
	_usual.front_arm = {size = "arm", at = _spot(spot), sky = _usual[highest].sky, arm = _arm_from(spot, interior.seats[0].eye)}


## Where the computer hides no dial from the pilot, on either side, as near to its usual place as the walls let it: otherwise further
## down, further out, or nearer to the pilot.
func _arm_from(spot: Transform3D, eye: Vector3) -> Vector3:
	var best := ARM
	var least := INF
	for near in 5:
		for down in 12:
			var arm := ARM + Vector3(0, -0.02 * down, 0.03 * near)
			var there := spot.origin + Vector3(0, arm.y, arm.z)
			var most := minf(_model.section_at(there.z).half_at(there.y), _model.section_at(there.z).half_at(there.y - 0.09)) - ARM_LEAVES
			for out: float in [minf(most, ARM.x), lerpf(minf(most, ARM.x), most, 0.5), most]:
				arm.x = maxf(out, 0.12)
				var cost := 0.02 * down + 0.05 * near + absf(arm.x - ARM.x)
				for hand: float in [-1.0, 1.0]:
					var face := spot * _on_arm(arm, hand)
					for place: String in _usual:
						if place.begins_with("front") and place != "front_arm":
							cost += 50.0 * maxf(0.8 * _usual[place].wide / 2.0 - beside_screen(face, eye, _usual[place].at.position), 0.0)
				if cost < least:
					least = cost
					best = arm
	return best


## How far beside the largest screen on the arm one sees a place from there, metres: 0 if it is hidden.
static func beside_screen(face: Transform3D, eye: Vector3, at: Vector3) -> float:
	var way := at - eye
	var ahead := way.dot(face.basis.z)
	if absf(ahead) < 0.001:
		return INF
	var met := face.affine_inverse() * (eye + way * (face.origin - eye).dot(face.basis.z) / ahead)
	return (Vector2(absf(met.x), absf(met.y)) - ComputerArm.outline(FlightComputer.USUAL.screen) / 2.0).max(Vector2.ZERO).length()


## What every cockpit needs: the picture with the faces of its instruments.
func _prepare(flight: GliderFlight) -> void:
	_settings = flight.flap_settings()
	_folds = flight.wheel_folds()
	_view.msaa_2d = Viewport.MSAA_4X
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	_view.add_child(faces)
	add_child(_view)
	var shape := flight.shape()
	for known in GliderFlight.gliders():
		if known.id == shape.id:
			faces.describe(flight.speed_marks(), known.name, known.most)


## Puts the instruments of a panel into the holes, instead of those before.
func fit(fitted: InstrumentPanel) -> void:
	panel = fitted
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
	# The plate and the ball of the large dials keep their cells, whatever the panel.
	var wanted: Array[String] = ["plate", "ball"]
	for place: String in holes:
		var face := panel.face_in(place, holes[place].size)
		if face != InstrumentPanel.BLANK and holes[place].size != "arm":
			wanted.append(face)
	# It is in front, and says its speeds as the airspeed indicator there does.
	var in_front := holes.keys().filter(func(place: String) -> bool: return place.begins_with("front")).map(
		func(place: String) -> String: return panel.face_in(place, holes[place].size))
	faces.in_knots = "airspeed@kt" in in_front and not "airspeed" in in_front
	faces.use(wanted)
	_fit_view()
	for place: String in holes:
		_fill(holes[place], _made_for(place))
	if not _plate.is_empty():
		_fill(_plate, Dial.new("plate", _plate.wide, faces, _view.get_texture(), _plate.sky))
	_old = 0.0


## The faces of the round dials in front, from left to right as on the board. If there are more than `most`, the airspeed and the
## altitude stay, and the smallest and the last ones are left out. The slip ball is not among them, because it always stands under the compass.
func dials_in_front(most: int) -> Array[String]:
	var found := []
	for place: String in holes:
		var kind := panel.kind_in(place, holes[place].size)
		if place.begins_with("front") and kind not in [InstrumentPanel.BLANK, "computer", "ball"] and not Instruments.SQUARE.has(kind):
			var at := Vector3.ZERO
			var there: Node3D = holes[place].at
			while there and there != _model:
				at = there.transform * at
				there = there.get_parent_node_3d()
			found.append({face = panel.face_in(place, holes[place].size), wide = float(holes[place].size) * InstrumentPanel.part_of(kind, holes[place].size), at = at, number = found.size(), first = kind in ["airspeed", "altimeter"]})
	found.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.first and not b.first if a.first != b.first else a.wide > b.wide or a.wide == b.wide and a.number < b.number)
	found.resize(mini(found.size(), most))
	# Those above each other are not quite above each other.
	found.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.at.x < b.at.x - 0.02 or absf(a.at.x - b.at.x) <= 0.02 and a.at.y > b.at.y)
	var faces_there: Array[String] = []
	for one: Dictionary in found:
		faces_there.append(one.face)
	return faces_there


func _made_for(place: String) -> Node3D:
	var hole: Dictionary = holes[place]
	var kind := panel.kind_in(place, hole.size)
	var sky: float = hole.sky
	if hole.size == "arm":
		return _computer_on(hole) if kind == "computer" else Node3D.new()
	if kind == InstrumentPanel.BLANK:
		var sides: PackedStringArray = hole.size.split("x")
		return Dial.blank(hole.wide, hole.wide * float(sides[1]) / float(sides[0]) if sides.size() > 1 else 0.0, sky)
	var wide: float = hole.wide * InstrumentPanel.part_of(kind, hole.size)
	var made := Dial.new(panel.face_in(place, hole.size), wide, faces, _view.get_texture(), sky)
	if wide < hole.wide:
		made.add_child(Dial.ring(hole.wide, wide, sky))
	return made


## The flight computer, at the side that the panel says.
func _computer_on(hole: Dictionary) -> ComputerArm:
	var fitted := FlightComputer.on_panel(panel)
	var made := ComputerArm.new(fitted.screen, 0.0 if hole.has("in_board") else -1.0 if fitted.side == "left" else 1.0, hole.sky)
	made.transform = arm_place(hole, fitted.side)
	return made


## Where the middle of its glass is, from its place in `holes`.
func arm_place(hole: Dictionary, side: String) -> Transform3D:
	if hole.has("in_board"):
		return Transform3D(Basis.IDENTITY, Vector3(0, 0, ComputerArm.FRAME.z))
	return _on_arm(hole.arm, -1.0 if side == "left" else 1.0)


static func _on_arm(arm: Vector3, hand: float) -> Transform3D:
	return Transform3D(Basis(Vector3.UP, deg_to_rad(-ARM_TURNS * hand)), arm * Vector3(hand, 1, 1))


## How far the pilot of this seat, "front" or "back", sits from the one whose eyes are used in flight.
func behind(seat: String) -> Vector3:
	return _behind if seat == "back" else Vector3.ZERO


## The places that make room for a flight computer in the board. None if no board of this glider is cut for one.
func room_for_computer() -> Array[String]:
	var found: Array[String] = []
	if not _beside.is_empty():
		found.assign(_usual.keys().filter(func(place: String) -> bool: return not _beside.has(place)))
	return found


## Without the people, who would sit before the boards of others.
func show_board_alone() -> void:
	for person in _model.crew.people:
		person.visible = false


## The arm of the flight computer, if there is one.
func arm() -> ComputerArm:
	return holes.front_arm.holds as ComputerArm if holes.has("front_arm") else null


static func _fill(hole: Dictionary, held: Node3D) -> void:
	if hole.has("holds"):
		hole.holds.free()
	hole.holds = held
	hole.at.add_child(held)
	# Lit by the sun of the glider.
	for part: VisualInstance3D in held.find_children("*", "VisualInstance3D", true, false):
		part.layers = 2


## Saves the drawing of the dials when nobody sees them. For `dials_only`, they are twice as fine.
func set_shown(shown: bool, dials_only := false) -> void:
	visible = not dials_only
	_shown = shown and not dials_only
	_dials_only = shown and dials_only
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS if shown else SubViewport.UPDATE_DISABLED
	_old = 0.0
	_fit_view()


func _fit_view() -> void:
	_view.size = faces.picture_size() * (2 if _dials_only else 1)
	_view.size_2d_override = faces.picture_size()
	_view.size_2d_override_stretch = true


func dials() -> Texture2D:
	return _view.get_texture()


func update(readings: Dictionary, instruments: Dictionary, flight: GliderFlight) -> void:
	if _shown or _dials_only:
		_show_dials(readings, instruments, flight)
	else:
		_old -= get_process_delta_time()
		if _old <= 0.0:
			_old = RARELY
			_show_dials(readings, instruments, flight)
			_view.render_target_update_mode = SubViewport.UPDATE_ONCE
	if _dials_only or not _model.visible:
		return
	_card.rotation.y = deg_to_rad(instruments.compass)
	var tilt := Crew.tilt_of(flight.elevator, flight.aileron)
	var airbrakes: float = _model.crew.lever if _model.crew else flight.airbrakes
	for seat in _model.interior.seats:
		var prefix: String = seat.prefix
		if not _parts.has(prefix + "stick"):
			continue
		_parts[prefix + "stick"].basis = tilt
		_parts[prefix + "pedal_left"].basis = Basis(Vector3.RIGHT, seat.tilts * flight.rudder)
		_parts[prefix + "pedal_right"].basis = Basis(Vector3.RIGHT, -seat.tilts * flight.rudder)
		if seat.has("pulls"):
			_move(prefix + "brake", seat.pulls * airbrakes)
		_move(prefix + "trim", Vector3(0, 0, Interior.TRIM * flight.trim))
		if not _settings.is_empty():
			_move(prefix + "flaps", Vector3(0, 0, Interior.FLAPS * inverse_lerp(_settings[0], _settings[-1], flight.flaps)))
	if _parts.has("wheel"):
		var there: float = _parts.wheel.get_meta("rest").z - (0.0 if flight.wheel_up else Interior.WHEEL)
		_parts.wheel.position.z = move_toward(_parts.wheel.position.z, there, 0.4 * get_process_delta_time())


func _move(part: String, by: Vector3) -> void:
	if _parts.has(part):
		_parts[part].position = _parts[part].get_meta("rest") + by


func _show_dials(readings: Dictionary, instruments: Dictionary, flight: GliderFlight) -> void:
	faces.show_values(instruments, {hour = readings.hour, flown = readings.time, settings = settings_of(flight)})


## What the flight recorder says of the flaps and the wheel.
func settings_of(flight: GliderFlight) -> String:
	var words: PackedStringArray = []
	if not _settings.is_empty():
		words.append(Words.say("FLAPS %+d°", roundi(flight.flaps + flight.flaps_neutral())))
	words.append(Words.say("WHEEL FIXED" if not _folds else "WHEEL UP" if flight.wheel_up else "WHEEL DOWN"))
	return "  ".join(words)


func _spot(at: Transform3D) -> Node3D:
	var made := Node3D.new()
	made.transform = at
	add_child(made)
	return made


## The card alone: how far its numbers are from its middle, and how tall they are, metres.
func _compass_card(radius: float, tall: float) -> Node3D:
	var strip := SubViewport.new()
	strip.size = Vector2i(1440, 180)
	strip.render_target_update_mode = SubViewport.UPDATE_ONCE
	strip.add_child(CompassCard.new())
	add_child(strip)
	var card := Node3D.new()
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	const SIDES := 48
	for i in SIDES:
		var points := []
		var places := []
		for k in [i, i + 1]:
			# With the card at rest, the side towards the pilot says north, and smaller numbers lie to its right.
			var turn: float = TAU * k / SIDES
			for up in [0.5, -0.5]:
				points.append(Vector3(-sin(turn) * radius, up * tall, cos(turn) * radius))
				places.append(Vector2(1.0 - float(k) / SIDES, 0.5 - up))
		for index in [0, 2, 1, 1, 2, 3]:
			tool.set_uv(places[index])
			tool.set_normal((points[index] * Vector3(1, 0, 1)).normalized())
			tool.add_vertex(points[index])
	var paper := StandardMaterial3D.new()
	paper.albedo_texture = strip.get_texture()
	paper.cull_mode = BaseMaterial3D.CULL_DISABLED
	paper.emission_enabled = true
	paper.emission_texture = strip.get_texture()
	paper.emission_energy_multiplier = 0.3
	_mesh(tool.commit(), paper, Vector3.ZERO, card)
	var core := CylinderMesh.new()
	core.top_radius = radius * 0.96
	core.bottom_radius = radius * 0.96
	core.height = tall
	_mesh(core, _paint(BLACK, 0.9), Vector3.ZERO, card)
	return card


func _mesh(mesh: Mesh, material: Material, at: Vector3, parent: Node3D) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	node.position = at
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(node)
	return node


static func _paint(color: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = roughness
	return material


## The numbers around the card of the compass.
class CompassCard extends Control:
	func _draw() -> void:
		draw_rect(Rect2(0, 0, 1440, 180), Color(0.02, 0.02, 0.02))
		var font := get_theme_default_font()
		for degrees in range(0, 360, 10):
			# From left to right, as numbers grow to the left.
			var x := 1440.0 - degrees * 4.0
			var tall := 50.0 if degrees % 30 == 0 else 32.0
			draw_line(Vector2(x, 180), Vector2(x, 180 - tall), Color(0.95, 0.95, 0.9), 5)
			if degrees % 30 == 0:
				var text: String = {0: "N", 90: "E", 180: "S", 270: "W"}.get(degrees, str(degrees / 10))
				for around in [0.0, -1440.0]:
					draw_string(font, Vector2(x - 60 + around, 105), text, HORIZONTAL_ALIGNMENT_CENTER, 120, 92, Color(0.95, 0.95, 0.9))
