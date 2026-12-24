class_name GliderModel
extends Node3D
## Draws any glider from the same dimensions as the simulation, seen from outside and from the front seat.
##
## Built around the datum (wing leading edge at the root): x to the right, y up, z to the rear.
## The simulation gives the span, chords, length and tail; the lines of the hull are those of the Twin III
## (drawing in R. H. Johnson's test report), or an estimated outline of a single-seater, stretched to fit.

## Distance aft, height of the middle, half width, half height.
const TWO_SEATS := [
	[-2.42, -0.16, 0.01, 0.01], [-2.32, -0.155, 0.10, 0.11], [-2.10, -0.12, 0.20, 0.23], [-1.70, -0.05, 0.30, 0.38],
	[-1.10, 0.01, 0.355, 0.49], [-0.40, 0.03, 0.36, 0.51], [0.30, 0.05, 0.34, 0.45], [1.00, 0.06, 0.25, 0.33],
	[1.80, 0.07, 0.17, 0.22], [3.00, 0.10, 0.12, 0.16], [4.40, 0.14, 0.09, 0.13], [5.60, 0.16, 0.03, 0.09]]
const ONE_SEAT := [
	[-1.95, -0.12, 0.01, 0.01], [-1.87, -0.115, 0.09, 0.09], [-1.68, -0.09, 0.18, 0.185], [-1.35, -0.04, 0.262, 0.30],
	[-0.85, 0.02, 0.305, 0.395], [-0.25, 0.03, 0.31, 0.41], [0.35, 0.05, 0.28, 0.35], [0.95, 0.07, 0.19, 0.24],
	[1.70, 0.09, 0.12, 0.155], [2.80, 0.11, 0.09, 0.115], [3.90, 0.14, 0.065, 0.09], [4.80, 0.16, 0.02, 0.07]]
const AIRBRAKE_HEIGHT := 0.127
const PAINTS := {
	wood = [Color(0.79, 0.70, 0.52), 0.45], metal = [Color(0.68, 0.69, 0.71), 0.35],
	glass = [Color(0.80, 0.80, 0.79), 0.35], late = [Color(0.82, 0.82, 0.82), 0.25],
}
## Thickness of the wing compared with its chord.
const THICK := {wood = 0.155, metal = 0.16, glass = 0.165, late = 0.14}
const ACCENTS: Array[Color] = [Color(0.72, 0.06, 0.05), Color(0.05, 0.14, 0.45), Color(0.85, 0.30, 0.02), Color(0.03, 0.30, 0.16)]

var cockpit: Cockpit
var _eye := Vector3.ZERO
var _yaw_string: Node3D
var _airbrakes: Array[MeshInstance3D] = []
var _body: Node3D
var _wheels: Array[MeshInstance3D] = []
var _head: MeshInstance3D
var _shape: Dictionary
var _hull := []
## Where the glass starts and ends, and the height of its lower edge.
var _canopy := Vector2.ZERO
var _sill := 0.0
## How far the main wheel is folded away, from 0 to 1.
var _folded := 0.0


## Draws the glider that `flight` has chosen, instead of the one before.
func build(flight: GliderFlight, with_cockpit := true) -> void:
	if _body:
		_body.free()
	_airbrakes.clear()
	_wheels.clear()
	cockpit = null
	_shape = flight.shape()
	_body = Node3D.new()
	_body.position = flight.datum()
	add_child(_body)
	_fit_hull()

	var look: Array = PAINTS[_shape.build]
	var paint := _paint(look[0], look[1])
	if _shape.build == "metal":
		paint.metallic = 0.6
	var accent := _paint(ACCENTS[absi(hash(_shape.id)) % ACCENTS.size()], look[1])
	var inside := _paint(Color(0.20, 0.205, 0.21), 0.95)
	inside.cull_mode = BaseMaterial3D.CULL_FRONT
	# Only its outer face is drawn, so the pilot sees through it perfectly.
	var glass := _paint(Color(0.10, 0.14, 0.18, 0.55), 0.05)
	glass.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	var hull := _fuselage(false)
	_add(hull, paint)
	_add(hull, inside)
	_add(_fuselage(true), glass)
	_add_wings(flight, paint, accent)
	_add_tail(paint, accent)
	_add_wheels(flight)

	_head = MeshInstance3D.new()
	var ball := SphereMesh.new()
	ball.radius = 0.11
	ball.height = 0.26
	_head.mesh = ball
	_head.material_override = _paint(Color(0.86, 0.84, 0.78), 0.9)
	_head.position = _eye + Vector3(0, -0.02, 0.06)
	_body.add_child(_head)
	if with_cockpit:
		cockpit = Cockpit.new()
		_body.add_child(cockpit)
		cockpit.build(flight, self)
		_add_yaw_string()
	# Lit by its own sun, which clouds dim where the glider is.
	for part: VisualInstance3D in _body.find_children("*", "VisualInstance3D", true, false):
		part.layers = 2
	_folded = 1.0 if flight.wheel_up else 0.0


## Transform of the pilot's eye, before looking around, relative to the centre of gravity.
func eye() -> Vector3:
	return _body.position + _eye


## The same from the datum.
func seat() -> Vector3:
	return _eye


## Whether the camera is in the pilot's head.
func set_inside(is_inside: bool) -> void:
	_head.visible = not is_inside
	if cockpit:
		cockpit.set_shown(is_inside)


## Middle, half width and half height of the hull at a distance aft of the datum.
func hull_at(aft: float) -> Vector3:
	for i in _hull.size() - 1:
		var a: Array = _hull[i]
		var b: Array = _hull[i + 1]
		if aft <= b[0]:
			var t := clampf(inverse_lerp(a[0], b[0], aft), 0.0, 1.0)
			return Vector3(lerpf(a[1], b[1], t), lerpf(a[2], b[2], t), lerpf(a[3], b[3], t))
	return Vector3(_hull[-1][1], _hull[-1][2], _hull[-1][3])


## Ends and height of the lower edge of the canopy.
func canopy() -> Vector3:
	return Vector3(_canopy.x, _canopy.y, _sill)


func update(readings: Dictionary, instruments: Dictionary, flight: GliderFlight, delta: float) -> void:
	if cockpit:
		cockpit.update(readings, instruments, flight)
		# The string points where the air goes: to the left when it comes from the right.
		# In a breath of air it just lies on the canopy.
		var blown := clampf(readings.airspeed / 20.0, 0.0, 1.0)
		_yaw_string.rotation.y = -deg_to_rad(clampf(readings.sideslip * 1.5, -80, 80)) * blown
	var pushed := flight.wheels_pushed()
	_folded = move_toward(_folded, 1.0 if flight.wheel_up else 0.0, delta / 1.5)
	for i in _wheels.size():
		var wheel: Dictionary = _wheels[i].get_meta("wheel")
		_wheels[i].position.y = wheel.middle.y + (pushed[i] if i < pushed.size() else 0.0)
		_wheels[i].rotation.y = -deg_to_rad(wheel.steering * flight.rudder)
	if not _wheels.is_empty() and _shape.folds:
		_wheels[0].position.y += _folded * 0.36
		_wheels[0].visible = _folded < 0.95
	var airbrakes: float = flight.airbrakes
	for brake in _airbrakes:
		brake.position.y = brake.get_meta("surface") + AIRBRAKE_HEIGHT * (airbrakes - 0.5)
		brake.visible = airbrakes > 0.01


## Stretches the outline to the length, width and height of this glider.
func _fit_hull() -> void:
	var two: bool = _shape.seats > 1
	var outline: Array = TWO_SEATS if two else ONE_SEAT
	var widest := 0.36 if two else 0.31
	var highest := 0.51 if two else 0.41
	var lift: float = _shape.middle - 0.03
	_hull = []
	for ring in outline:
		var along: float = ring[0] * _shape.nose / outline[0][0] if ring[0] < 0.0 else ring[0] * _shape.tail / outline[-1][0]
		# Under a high wing, the tail boom still leaves at the height of the wing.
		var lifted := lift * (1.0 - smoothstep(0.3, 2.5, along))
		_hull.append([along, ring[1] + lifted, ring[2] * _shape.wide / widest, ring[3] * _shape.high / highest])
	_canopy = Vector2(-2.05, 0.28) if two else Vector2(-1.62, 0.02)
	if _shape.middle < -0.1:
		_canopy.y = minf(_canopy.y, -0.05)
	_sill = _shape.middle + (0.09 if two else 0.07)
	var back := -1.0 if two else -0.66
	var here := hull_at(back)
	_eye = Vector3(0, here.x + here.z - (0.15 if two else 0.125), back)


func _add_wings(flight: GliderFlight, paint: Material, accent: Material) -> void:
	var wing := flight.wing_shape()
	var thick: float = THICK[_shape.build]
	var rise := tan(deg_to_rad(_shape.dihedral))
	var half: float = wing[-1].x
	var at := func(span: float) -> Vector4:
		for i in wing.size() - 1:
			if span <= wing[i + 1].x:
				return wing[i].lerp(wing[i + 1], inverse_lerp(wing[i].x, wing[i + 1].x, span))
		return wing[-1]
	# Tips in a bright colour, so that others see the glider.
	var painted := half - 0.05 * half
	for side: float in [-1.0, 1.0]:
		var section := func(s: Vector4) -> Array:
			return [Vector3(side * s.x, s.x * rise, s.z), s.y, thick, s.w]
		var inner := []
		for s in wing:
			if s.x < painted:
				inner.append(section.call(s))
		inner.append(section.call(at.call(painted)))
		_add(_surface(inner, Vector3.UP), paint)
		_add(_surface([section.call(at.call(painted)), section.call(wing[-1])], Vector3.UP), accent)
		var from: float = _shape.airbrakes.x
		var to: float = _shape.airbrakes.y
		var middle: Vector4 = at.call((from + to) / 2.0)
		var brake := MeshInstance3D.new()
		var plate := BoxMesh.new()
		plate.size = Vector3(to - from, AIRBRAKE_HEIGHT, 0.015)
		brake.mesh = plate
		brake.material_override = _paint(Color(0.75, 0.75, 0.75), 0.5)
		brake.position = Vector3(side * middle.x, 0, middle.z + 0.55 * middle.y)
		brake.rotation.z = side * deg_to_rad(_shape.dihedral)
		brake.set_meta("surface", middle.x * rise + 0.44 * thick * middle.y)
		_body.add_child(brake)
		_airbrakes.append(brake)


func _add_tail(paint: Material, accent: Material) -> void:
	var flat: Vector4 = _shape.flat
	var upright: Vector4 = _shape.upright
	var boom := hull_at(_shape.tail - 0.8)
	var chord := flat.x / flat.y
	if _shape.tail_shape == "V":
		# Two surfaces do the work of three.
		var length := 0.62 * flat.y
		var mean := (flat.x + 0.8 * upright.x) / (2.0 * length)
		for side: float in [-1.0, 1.0]:
			var out := Vector3(side, 0.95, 0).normalized()
			var foot := Vector3(0, boom.x, flat.z - 0.3 * mean)
			_add(_surface([[foot, 1.25 * mean, 0.12, 0.0], [foot + out * length + Vector3(0, 0, 0.35 * mean), 0.7 * mean, 0.10, 0.0]],
				Vector3(-out.y * side, out.x * side, 0)), paint)
		return
	for side: float in [-1.0, 1.0]:
		var edge := flat.z - 0.28 * chord
		var tip := side * flat.y / 2.0
		_add(_surface([[Vector3(0, flat.w, edge), 1.22 * chord, 0.12, 0.0], [Vector3(tip * 0.84, flat.w, edge + 0.12 * chord), 0.92 * chord, 0.12, 0.0],
			[Vector3(tip, flat.w, edge + 0.32 * chord), 0.6 * chord, 0.11, 0.0]], Vector3.UP), paint)
	var foot := boom.x + 0.3 * boom.z
	var top := flat.w if _shape.tail_shape == "T" else foot + maxf(upright.y, 0.9)
	var mean := upright.x / (top - foot)
	var root := Vector3(0, foot, upright.z - 0.42 * mean)
	var head := Vector3(0, top, upright.z - 0.05 * mean)
	_add(_surface([[root, 1.32 * mean, 0.12, 0.0], [root.lerp(head, 0.72), lerpf(1.32, 0.78, 0.72) * mean, 0.12, 0.0]], Vector3.RIGHT), paint)
	_add(_surface([[root.lerp(head, 0.72), lerpf(1.32, 0.78, 0.72) * mean, 0.12, 0.0], [head, 0.78 * mean, 0.12, 0.0]], Vector3.RIGHT), accent)


func _add_wheels(flight: GliderFlight) -> void:
	for wheel in flight.wheels():
		var tyre := MeshInstance3D.new()
		var shape := CylinderMesh.new()
		shape.top_radius = wheel.radius
		shape.bottom_radius = wheel.radius
		shape.height = wheel.radius * 0.65
		tyre.mesh = shape
		tyre.material_override = _paint(Color(0.05, 0.05, 0.05), 0.9)
		tyre.position = wheel.middle
		tyre.rotation.z = PI / 2
		tyre.set_meta("wheel", wheel)
		_body.add_child(tyre)
		_wheels.append(tyre)


func _add(mesh: Mesh, material: Material) -> void:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	_body.add_child(node)


static func _paint(color: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = roughness
	return material


## Either the painted shell, open where the canopy is, or the canopy.
func _fuselage(glazing: bool) -> Mesh:
	var rings := []
	for i in _hull.size() - 1:
		for step in 6:
			rings.append(_ring(i, step / 6.0))
	rings.append(_hull[-1])
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in rings.size() - 1:
		var a: Array = rings[i]
		var b: Array = rings[i + 1]
		var glazed: bool = a[0] >= _canopy.x and b[0] <= _canopy.y
		if not glazing:
			_strip(tool, a, b, false)
		if glazing == glazed:
			_strip(tool, a, b, true)
	tool.generate_normals()
	return tool.commit()


func _ring(i: int, weight: float) -> Array:
	var before: Array = _hull[maxi(i - 1, 0)]
	var after: Array = _hull[mini(i + 2, _hull.size() - 1)]
	var ring := [lerpf(_hull[i][0], _hull[i + 1][0], weight)]
	for k in [1, 2, 3]:
		ring.append(cubic_interpolate(_hull[i][k], _hull[i + 1][k], before[k], after[k], weight))
	return ring


## Joins two rings, either above the canopy sill or below it.
func _strip(tool: SurfaceTool, a: Array, b: Array, above: bool) -> void:
	const PARTS := 16
	for k in PARTS:
		var points := []
		for ring in [a, b]:
			for part in [k, k + 1]:
				var sill := asin(clampf((_sill - ring[1]) / maxf(ring[3], 0.01), -1, 1))
				var angle: float = lerpf(sill, PI - sill, part / float(PARTS)) if above else lerpf(PI - sill, TAU + sill, part / float(PARTS))
				points.append(Vector3(cos(angle) * ring[2], ring[1] + sin(angle) * ring[3], ring[0]))
		for index in [0, 2, 1, 1, 2, 3]:
			tool.add_vertex(points[index])


## A wing-like surface through sections given as [leading edge, chord, thickness, incidence in degrees].
func _surface(sections: Array, normal: Vector3) -> Mesh:
	const POINTS := 14
	var outlines := []
	for s in sections:
		var outline: PackedVector3Array = []
		var rear := Vector3.BACK * cos(deg_to_rad(s[3])) - normal * sin(deg_to_rad(s[3]))
		for k in range(-POINTS, POINTS + 1):
			var x := pow(absf(k) / POINTS, 1.6)
			var half: float = 5.0 * s[2] * (0.2969 * sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x ** 3 - 0.1036 * x ** 4)
			outline.append(s[0] + rear * (x * s[1]) + normal * (half * s[1] * signf(k)))
		outlines.append(outline)
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var flip: bool = (sections[1][0] - sections[0][0]).cross(Vector3.BACK).dot(normal) > 0.0
	for i in outlines.size() - 1:
		for k in 2 * POINTS:
			var quad := [outlines[i][k], outlines[i + 1][k], outlines[i][k + 1], outlines[i + 1][k + 1]]
			for index in ([0, 1, 2, 2, 1, 3] if flip else [0, 2, 1, 1, 2, 3]):
				tool.add_vertex(quad[index])
	# Closes the outer end.
	var last: PackedVector3Array = outlines[-1]
	for k in 2 * POINTS:
		var end := [last[0], last[k], last[k + 1]]
		for index in ([0, 1, 2] if flip else [0, 2, 1]):
			tool.add_vertex(end[index])
	tool.generate_normals()
	return tool.commit()


func _add_yaw_string() -> void:
	var tilt := Node3D.new()
	# On the glass, in front of the eyes.
	var ahead := _eye.z - 0.68
	var here := hull_at(ahead)
	tilt.position = Vector3(0, here.x + here.z + 0.004, ahead)
	var slope := hull_at(ahead + 0.1)
	tilt.rotation.x = -atan2(slope.x + slope.z - here.x - here.z, 0.1)
	_yaw_string = Node3D.new()
	var thread := MeshInstance3D.new()
	var shape := BoxMesh.new()
	shape.size = Vector3(0.004, 0.002, 0.13)
	thread.mesh = shape
	thread.position.z = 0.065
	var red := _paint(Color(0.85, 0.05, 0.05), 1.0)
	red.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	thread.material_override = red
	_yaw_string.add_child(thread)
	tilt.add_child(_yaw_string)
	_body.add_child(tilt)
