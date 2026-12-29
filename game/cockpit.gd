class_name Cockpit
extends Node3D
## What the pilot sees and moves inside the glider: board and dials, compass, stick, pedals, levers, legs.
##
## Colours of handles are those that gliders must have (CS 22.780): airbrakes blue, trim green, tow release
## yellow, canopy release red. Where things are is estimated; no two types are alike.

const BLUE := Color(0.03, 0.16, 0.55)
const GREEN := Color(0.03, 0.38, 0.12)
const YELLOW := Color(0.85, 0.62, 0.02)
const RED := Color(0.65, 0.03, 0.02)
const BLACK := Color(0.025, 0.025, 0.028)
const GREY := Color(0.33, 0.335, 0.34)
const LEAN := -14.0
## Half the outline of the board from its top to its foot, in metres from its middle.
const OUTLINE: Array[Vector2] = [
	Vector2(0.0, 0.196), Vector2(0.09, 0.192), Vector2(0.150, 0.178), Vector2(0.182, 0.150), Vector2(0.190, 0.105),
	Vector2(0.186, 0.040), Vector2(0.165, -0.030), Vector2(0.130, -0.075), Vector2(0.105, -0.115), Vector2(0.100, -0.215)]

## The holes of the ordinary board: the size that instruments are made for, the middle, to the right and up, and half the width
## that is drawn, metres. Main dials are 100 mm wide instead of the usual 80, because a screen shows less than an eye sees.
const HOLES := {
	front_1 = ["80", Vector2(-0.118, 0.105), 0.050], front_2 = ["80", Vector2(0.0, 0.105), 0.050], front_3 = ["80", Vector2(0.118, 0.105), 0.050],
	front_4 = ["57", Vector2(-0.100, -0.010), 0.036], front_5 = ["80", Vector2(0.0, -0.012), 0.043], front_6 = ["57", Vector2(0.100, -0.010), 0.036],
	front_7 = ["57", Vector2(0.0, -0.083), 0.021], front_8 = ["80x59", Vector2(-0.047, -0.150), 0.043]}
## Where the middle of the flight computer is, from the middle of the uppermost hole, metres, how far it turns towards the pilot,
## degrees, and the room that it leaves to the wall.
const ARM := Vector3(0.226, 0.020, 0.040)
## The same at the ordinary board, whose upper dials reach too far to the side: under the last of them, in front of the end of
## the lip.
const ARM_BELOW := Vector3(0.226, -0.080, 0.086)
const ARM_TURNS := 22.0
const ARM_LEAVES := 0.10
## The plate with the speeds, in the same way.
const PLATE := Vector3(0.047, -0.150, 0.043)

var faces := Instruments.new()
## What is in the holes, and which holes there are: `size` as instruments are made for it, `wide` as it is drawn, metres, `at`,
## which carries the instrument, and that itself, `holds`.
var panel: InstrumentPanel
var holes := {}
## The place of the plate with the speeds, in the same way. Every glider must have it, so no panel can leave it out.
var _plate := {}
var _view := SubViewport.new()
## How much light of the sky reaches the board.
var _sky := 0.6
## Whether only the dials are used, elsewhere on the screen.
var _dials_only := false
var _stick: Node3D
var _pedals: Array[Node3D] = []
var _brake: Node3D
var _trim: Node3D
var _flaps: Node3D
var _wheel: Node3D
var _card: Node3D
var _settings: PackedFloat64Array
var _folds := false
var _model: GliderModel


func build(flight: GliderFlight, model: GliderModel, fitted: InstrumentPanel) -> void:
	_model = model
	var eye := model.seat()
	_prepare(flight)
	_add_board(eye, model.board_from_eye())
	fit(fitted)
	_add_compass(eye, model.board_from_eye())
	_add_rail(model)
	var floor_at := func(aft: float) -> float:
		var here := model.room_at(aft)
		return here.x - here.z * 0.86
	_add_stick(Vector3(0, floor_at.call(eye.z - 0.30), eye.z - 0.30))
	_add_pedals_and_legs(eye, floor_at)
	_add_levers(eye, model)
	_add_seat(eye, floor_at)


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
		_fill(_plate, Dial.new("plate", _plate.wide, faces, _view.get_texture(), 0.6 if _sky > 0.5 else 0.45))


## The faces of the round dials in front, from left to right as on the board. If there are more than `most`, the smallest and the
## last ones are left out. The slip ball is not among them, because it always stands under the compass.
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
			found.append({face = panel.face_in(place, holes[place].size), wide = float(Instruments.KINDS[kind].made[0]), at = at, number = found.size()})
	found.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.wide > b.wide or a.wide == b.wide and a.number < b.number)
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
	if hole.size == "arm":
		return _computer_on(hole) if kind == "computer" else Node3D.new()
	if kind == InstrumentPanel.BLANK:
		var sides: PackedStringArray = hole.size.split("x")
		return Dial.blank(hole.wide, hole.wide * float(sides[1]) / float(sides[0]) if sides.size() > 1 else 0.0, _sky)
	var wide: float = hole.wide * InstrumentPanel.part_of(kind, hole.size)
	var made := Dial.new(panel.face_in(place, hole.size), wide, faces, _view.get_texture(), _sky)
	if wide < hole.wide:
		made.add_child(Dial.ring(hole.wide, wide, _sky))
	return made


## The flight computer, at the side that the panel says.
func _computer_on(hole: Dictionary) -> ComputerArm:
	var fitted := FlightComputer.on_panel(panel)
	var made := ComputerArm.new(fitted.screen, 0.0 if hole.has("in_board") else -1.0 if fitted.side == "left" else 1.0, _sky)
	made.transform = arm_place(hole, fitted.side)
	return made


## Where the middle of its glass is, from its place in `holes`.
func arm_place(hole: Dictionary, side: String) -> Transform3D:
	if hole.has("in_board"):
		return Transform3D(Basis.IDENTITY, Vector3(0, 0, ComputerArm.FRAME.z))
	var hand := -1.0 if side == "left" else 1.0
	return Transform3D(Basis(Vector3.UP, deg_to_rad(-ARM_TURNS * hand)), Vector3(hole.out * hand, hole.arm.y, hole.arm.z))


## How far the pilot of this seat, "front" or "back", sits from the one whose eyes are used in flight.
func behind(_seat: String) -> Vector3:
	return Vector3.ZERO


## The places that make room for a flight computer in the board. None if no board of this glider is cut for one.
func room_for_computer() -> Array[String]:
	return []


## Without the people, who would sit before the boards of others.
func show_board_alone() -> void:
	pass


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
	visible = shown and not dials_only
	_dials_only = shown and dials_only
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS if shown else SubViewport.UPDATE_DISABLED
	_fit_view()


func _fit_view() -> void:
	_view.size = faces.picture_size() * (2 if _dials_only else 1)
	_view.size_2d_override = faces.picture_size()
	_view.size_2d_override_stretch = true


func dials() -> Texture2D:
	return _view.get_texture()


func update(readings: Dictionary, instruments: Dictionary, flight: GliderFlight) -> void:
	if not visible and not _dials_only:
		return
	_show_dials(readings, instruments, flight)
	_card.rotation.y = deg_to_rad(instruments.compass)
	_stick.rotation = Vector3(deg_to_rad(14.0 * flight.elevator), 0, deg_to_rad(-15.0 * flight.aileron))
	for i in 2:
		_pedals[i].position.z = _pedals[i].get_meta("rest") + (0.05 if i == 0 else -0.05) * flight.rudder
	_brake.position.z = _brake.get_meta("rest") + 0.20 * flight.airbrakes
	_trim.position.z = _trim.get_meta("rest") + 0.04 * flight.trim
	if _flaps:
		_flaps.position.z = _flaps.get_meta("rest") + 0.16 * inverse_lerp(_settings[0], _settings[-1], flight.flaps)
	if _wheel:
		_wheel.position.z = move_toward(_wheel.position.z, _wheel.get_meta("rest") + (0.0 if flight.wheel_up else -0.16), 0.004)


func _show_dials(readings: Dictionary, instruments: Dictionary, flight: GliderFlight) -> void:
	faces.show_values(instruments, {hour = readings.hour, flown = readings.time, settings = settings_of(flight)})


## What the flight recorder says of the flaps and the wheel.
func settings_of(flight: GliderFlight) -> String:
	var words: PackedStringArray = []
	if not _settings.is_empty():
		words.append(Words.say("FLAPS %+d°", roundi(flight.flaps)))
	words.append(Words.say("WHEEL FIXED" if not _folds else "WHEEL UP" if flight.wheel_up else "WHEEL DOWN"))
	return "  ".join(words)


## `from_eye`: how far the board is, forwards, and how far below the eye its middle lies, metres.
func _add_board(eye: Vector3, from_eye: Vector2) -> void:
	var board := Node3D.new()
	board.position = eye + Vector3(0, -from_eye.y, -from_eye.x)
	board.rotation.x = deg_to_rad(LEAN)
	add_child(board)
	var edge: Array[Vector2] = []
	edge.append_array(OUTLINE)
	for i in range(OUTLINE.size() - 1, 0, -1):
		edge.append(OUTLINE[i] * Vector2(-1, 1))
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in edge.size():
		for p: Vector2 in [Vector2.ZERO, edge[i], edge[(i + 1) % edge.size()]]:
			tool.set_normal(Vector3.BACK)
			# Behind the faces of the dials, which have no holes to sit in.
			tool.add_vertex(Vector3(p.x, p.y, -0.0075))
	_mesh(tool.commit(), _paint(Color(0.215, 0.22, 0.225), 0.6), Vector3.ZERO, board)
	for place: String in HOLES:
		holes[place] = {size = HOLES[place][0], wide = 2.0 * HOLES[place][2], at = _spot(HOLES[place][1], board)}
	holes.front_arm = {size = "arm", at = _spot(HOLES.front_2[1], board), out = _arm_out(board.position + Vector3(0, HOLES.front_2[1].y + ARM_BELOW.y, ARM_BELOW.z)), arm = ARM_BELOW}
	_plate = {wide = 2.0 * PLATE.z, at = _spot(Vector2(PLATE.x, PLATE.y), board)}
	# A lip keeps the sun off the dials.
	var lip := SurfaceTool.new()
	lip.begin(Mesh.PRIMITIVE_TRIANGLES)
	const UPPER := 6
	for i in range(-UPPER + 1, UPPER - 1):
		var a := _outline(i)
		var b := _outline(i + 1)
		_plank(lip, Vector3(a.x, a.y, 0) * 1.03, Vector3(b.x, b.y, 0) * 1.03, 0.055, -0.14)
	lip.generate_normals()
	var matt := _paint(Color(0.035, 0.035, 0.037), 1.0)
	matt.cull_mode = BaseMaterial3D.CULL_DISABLED
	_mesh(lip.commit(), matt, Vector3.ZERO, board)
	var knob := _ball(0.013, YELLOW, Vector3(-0.150, -0.055, 0.03), board)
	knob.scale = Vector3(1, 1, 1.5)


## How far from the middle a computer fits at this place of the cockpit: not into the wall, nor out of the canopy.
func _arm_out(at: Vector3) -> float:
	return clampf(_model.half_width_at(at.z, at.y) - absf(position.x) - ARM_LEAVES, 0.206, ARM_BELOW.x)


static func _spot(where: Vector2, board: Node3D) -> Node3D:
	var made := Node3D.new()
	made.position = Vector3(where.x, where.y, 0.0)
	board.add_child(made)
	return made


## A point of the outline, counted from the top: to the right, or to the left when negative.
static func _outline(i: int) -> Vector2:
	return OUTLINE[absi(i)] * Vector2(-1 if i < 0 else 1, 1)


static func _plank(tool: SurfaceTool, a: Vector3, b: Vector3, near: float, far: float) -> void:
	var corners := [a + Vector3(0, 0, near), b + Vector3(0, 0, near), a + Vector3(0, -0.02, far), b + Vector3(0, -0.02, far)]
	for index in [0, 2, 1, 1, 2, 3]:
		tool.add_vertex(corners[index])


## A card that floats in liquid. Its far side carries the heading, so numbers run backwards.
func _add_compass(eye: Vector3, from_eye: Vector2) -> void:
	var at := eye + Vector3(0, -from_eye.y + 0.228, -from_eye.x - 0.075)
	_card = _compass_card(0.031, 0.026)
	_card.position = at
	add_child(_card)
	# Its case, open towards the pilot.
	for part: Array in [[Vector3(0.082, 0.010, 0.070), Vector3(0, 0.022, 0)], [Vector3(0.082, 0.022, 0.070), Vector3(0, -0.028, 0)],
			[Vector3(0.012, 0.050, 0.070), Vector3(-0.036, 0, 0)], [Vector3(0.012, 0.050, 0.070), Vector3(0.036, 0, 0)],
			[Vector3(0.082, 0.050, 0.008), Vector3(0, 0, -0.036)]]:
		_box(part[0], BLACK, at + part[1])
	_box(Vector3(0.0012, 0.030, 0.0012), Color(0.9, 0.35, 0.05), at + Vector3(0, 0, 0.034))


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


## The frame that the canopy closes on.
func _add_rail(model: GliderModel) -> void:
	var glass: PackedVector2Array = model.edge()
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	const PARTS := 40
	for side: float in [-1.0, 1.0]:
		var before := []
		for i in PARTS + 1:
			var aft := lerpf(glass[0].x, glass[-1].x, i / float(PARTS))
			var here := model.hull_at(aft)
			var sill := model.sill_at(aft)
			var out := model.half_width_at(aft, sill)
			var corners := []
			for p: Vector2 in [Vector2(0.002, 0.012), Vector2(-0.030, 0.012), Vector2(-0.034, -0.022), Vector2(0.002, -0.022)]:
				corners.append(Vector3(side * maxf(out + p.x, 0.0) - position.x, minf(sill + p.y, here.x + here.z), aft))
			if not before.is_empty():
				for k in 4:
					var quad := [before[k], corners[k], before[(k + 1) % 4], corners[(k + 1) % 4]]
					for index in [0, 1, 2, 2, 1, 3]:
						tool.add_vertex(quad[index])
			before = corners
	tool.generate_normals()
	var look := _paint(Color(0.62, 0.62, 0.61), 0.6)
	look.cull_mode = BaseMaterial3D.CULL_DISABLED
	_mesh(tool.commit(), look, Vector3.ZERO, self)


func _add_stick(foot: Vector3) -> void:
	_stick = Node3D.new()
	_stick.position = foot
	add_child(_stick)
	_rod(Vector3.ZERO, Vector3(0, 0.27, 0.035), 0.011, GREY, _stick)
	var grip := CapsuleMesh.new()
	grip.radius = 0.019
	grip.height = 0.125
	var handle := _mesh(grip, _paint(BLACK, 0.85), Vector3(0, 0.325, 0.045), _stick)
	handle.rotation.x = deg_to_rad(10)
	_ball(0.008, RED, Vector3(0.0, 0.388, 0.050), _stick)
	var boot := CylinderMesh.new()
	boot.bottom_radius = 0.075
	boot.top_radius = 0.018
	boot.height = 0.10
	_mesh(boot, _paint(Color(0.05, 0.045, 0.04), 0.9), foot + Vector3(0, 0.045, 0), self)


func _add_pedals_and_legs(eye: Vector3, floor_at: Callable) -> void:
	var reach := eye.z - 0.98
	var jeans := Color(0.07, 0.10, 0.19)
	for side: float in [-1.0, 1.0]:
		var pedal := Node3D.new()
		pedal.position = Vector3(side * 0.085, floor_at.call(reach) + 0.05, reach)
		pedal.set_meta("rest", reach)
		add_child(pedal)
		var plate := _box(Vector3(0.075, 0.11, 0.012), GREY, Vector3(0, 0.05, 0), pedal)
		plate.rotation.x = deg_to_rad(-25)
		var shoe := _box(Vector3(0.075, 0.075, 0.20), Color(0.10, 0.07, 0.05), Vector3(0, 0.04, 0.09), pedal)
		shoe.rotation.x = deg_to_rad(30)
		_pedals.append(pedal)
		# Low enough to leave the dials in sight.
		var hip := Vector3(side * 0.11, minf(floor_at.call(eye.z) + 0.17, eye.y - 0.49), eye.z - 0.02)
		var knee := Vector3(side * 0.165, minf(floor_at.call(eye.z - 0.45) + 0.25, eye.y - 0.445), eye.z - 0.45)
		var ankle := Vector3(side * 0.088, floor_at.call(reach) + 0.15, reach + 0.15)
		_limb(hip, knee, 0.078, jeans)
		_limb(knee, ankle, 0.056, jeans)


func _add_levers(eye: Vector3, model: GliderModel) -> void:
	var wall := func(aft: float, height: float) -> float:
		var here := model.room_at(aft)
		return model.half_width_at(aft, height) - (model.hull_at(aft).y - here.y) - 0.030
	var sill := model.sill_at(eye.z - 0.40)
	# Airbrakes: pulled to open.
	var at := eye.z - 0.42
	var high := sill - 0.075
	_brake = _lever(Vector3(-wall.call(at + 0.1, high), high, at), BLUE, 0.075)
	_slot(Vector3(-wall.call(at + 0.1, high) - 0.012, high - 0.012, at + 0.10), 0.26)
	high = sill - 0.15
	_trim = _lever(Vector3(-wall.call(eye.z - 0.36, high) + 0.005, high, eye.z - 0.36), GREEN, 0.028)
	_slot(Vector3(-wall.call(eye.z - 0.36, high) - 0.010, high - 0.008, eye.z - 0.36), 0.12)
	if not _settings.is_empty():
		high = sill - 0.045
		at = eye.z - 0.36
		_flaps = _lever(Vector3(-wall.call(at + 0.08, high) + 0.006, high, at), BLACK, 0.05)
		for i in _settings.size():
			var part := inverse_lerp(_settings[0], _settings[-1], _settings[i])
			_box(Vector3(0.004, 0.014, 0.003), Color(0.9, 0.9, 0.9), Vector3(-wall.call(at + 0.08, high) - 0.006, high + 0.022, at + 0.16 * part))
	if _folds:
		high = sill - 0.11
		at = eye.z - 0.28
		_wheel = _lever(Vector3(wall.call(at, high), high, at), BLACK, 0.06)
		_slot(Vector3(wall.call(at, high) + 0.012, high - 0.012, at - 0.08), 0.24)
	# Opens the canopy in an emergency.
	_lever(Vector3(wall.call(eye.z - 0.50, sill - 0.05), sill - 0.05, eye.z - 0.50), RED, 0.05)


func _add_seat(eye: Vector3, floor_at: Callable) -> void:
	var low: float = floor_at.call(eye.z)
	var cloth := Color(0.09, 0.10, 0.12)
	_box(Vector3(0.36, 0.05, 0.42), cloth, Vector3(0, low + 0.055, eye.z - 0.10)).rotation.x = deg_to_rad(8)
	var back := _box(Vector3(0.36, 0.62, 0.05), cloth, Vector3(0, low + 0.33, eye.z + 0.24))
	back.rotation.x = deg_to_rad(28)
	for side: float in [-1.0, 1.0]:
		# Straps over the shoulders and the lap.
		_limb(Vector3(side * 0.085, eye.y - 0.20, eye.z + 0.10), Vector3(side * 0.05, low + 0.27, eye.z - 0.13), 0.016, Color(0.05, 0.07, 0.16))
		_limb(Vector3(side * 0.17, low + 0.16, eye.z + 0.02), Vector3(side * 0.03, low + 0.27, eye.z - 0.15), 0.016, Color(0.05, 0.07, 0.16))


# --- Shapes ---------------------------------------------------------------------------------------------

func _lever(at: Vector3, color: Color, long: float) -> Node3D:
	var lever := Node3D.new()
	lever.position = at
	lever.set_meta("rest", at.z)
	add_child(lever)
	var inwards := -signf(at.x)
	var handle := CapsuleMesh.new()
	handle.radius = 0.011
	handle.height = maxf(long, 0.023)
	_mesh(handle, _paint(color, 0.5), Vector3(inwards * 0.022, 0.004, 0), lever)
	_rod(Vector3(-inwards * 0.03, -0.01, 0), Vector3(inwards * 0.02, 0.0, 0), 0.005, GREY, lever)
	return lever


func _slot(at: Vector3, long: float) -> void:
	_box(Vector3(0.006, 0.010, long), BLACK, at)


func _limb(from: Vector3, to: Vector3, radius: float, color: Color) -> void:
	var limb := CapsuleMesh.new()
	limb.radius = radius
	limb.height = from.distance_to(to) + 2.0 * radius
	limb.radial_segments = 20
	var node := _mesh(limb, _paint(color, 0.95), (from + to) / 2.0, self)
	node.basis = Basis(Quaternion(Vector3.UP, (to - from).normalized()))


func _rod(from: Vector3, to: Vector3, radius: float, color: Color, parent: Node3D) -> void:
	var rod := CylinderMesh.new()
	rod.top_radius = radius
	rod.bottom_radius = radius
	rod.height = from.distance_to(to)
	var node := _mesh(rod, _paint(color, 0.4), (from + to) / 2.0, parent)
	node.basis = Basis(Quaternion(Vector3.UP, (to - from).normalized()))


func _ball(radius: float, color: Color, at: Vector3, parent: Node3D) -> MeshInstance3D:
	var ball := SphereMesh.new()
	ball.radius = radius
	ball.height = 2.0 * radius
	return _mesh(ball, _paint(color, 0.45), at, parent)


func _box(box_size: Vector3, color: Color, at: Vector3, parent: Node3D = self) -> MeshInstance3D:
	var box := BoxMesh.new()
	box.size = box_size
	return _mesh(box, _paint(color, 0.7), at, parent)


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
