class_name GliderModel
extends Node3D
## Draws the glider from the same dimensions as the simulation, seen from outside and from the front seat.
##
## Built around the datum (wing leading edge at the root): x to the right, y up, z to the rear.
## Sizes that the simulation doesn't know come from the drawing in R. H. Johnson's test report.

const EYE := Vector3(0, 0.34, -1.0)

## Distance aft, height of the middle, half width, half height.
const FUSELAGE := [
	[-2.42, -0.16, 0.01, 0.01], [-2.32, -0.155, 0.10, 0.11], [-2.10, -0.12, 0.20, 0.23], [-1.70, -0.05, 0.30, 0.38],
	[-1.10, 0.01, 0.355, 0.49], [-0.40, 0.03, 0.36, 0.51], [0.30, 0.05, 0.34, 0.45], [1.00, 0.06, 0.25, 0.33],
	[1.80, 0.07, 0.17, 0.22], [3.00, 0.10, 0.12, 0.16], [4.40, 0.14, 0.09, 0.13], [5.60, 0.16, 0.03, 0.09]]
const CANOPY := [-2.05, 0.28]
const SILL := 0.12
const AIRBRAKE_HEIGHT := 0.127

var panel: InstrumentPanel
var _yaw_string: Node3D
var _airbrakes: Array[MeshInstance3D] = []
var _body: Node3D
var _wheels: Array[MeshInstance3D] = []


func build(flight: GliderFlight) -> void:
	_body = Node3D.new()
	_body.position = flight.datum()
	add_child(_body)
	var white := _paint(Color(0.80, 0.80, 0.79), 0.35)
	var inside := _paint(Color(0.16, 0.165, 0.17), 0.9)
	inside.cull_mode = BaseMaterial3D.CULL_FRONT
	# Only its outer face is drawn, so the pilot sees through it perfectly.
	var glass := _paint(Color(0.10, 0.14, 0.18, 0.6), 0.05)
	glass.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA

	var hull := _fuselage(false)
	_add(hull, white)
	_add(hull, inside)
	_add(_fuselage(true), glass)

	var wing := flight.wing_shape()
	for side in [-1.0, 1.0]:
		var sections := []
		for s in wing:
			sections.append([Vector3(side * s.x, s.x * tan(deg_to_rad(3.5)), s.z), s.y, 0.17, s.w])
		_add(_surface(sections, Vector3.UP), white)
		var brake := MeshInstance3D.new()
		var plate := BoxMesh.new()
		plate.size = Vector3(1.7, AIRBRAKE_HEIGHT, 0.015)
		brake.mesh = plate
		brake.material_override = _paint(Color(0.8, 0.8, 0.8), 0.5)
		brake.position = Vector3(side * 3.15, 0, 0.6)
		brake.rotation.z = side * deg_to_rad(3.5)
		_body.add_child(brake)
		_airbrakes.append(brake)
		_add(_surface([[Vector3(0, 1.15, 4.86), 0.62, 0.12, 0.0], [Vector3(side * 1.4, 1.15, 4.98), 0.46, 0.12, 0.0],
			[Vector3(side * 1.67, 1.15, 5.06), 0.32, 0.12, 0.0]], Vector3.UP), white)
	_add(_surface([[Vector3(0, 0.16, 4.35), 1.25, 0.12, 0.0], [Vector3(0, 1.15, 4.78), 0.80, 0.12, 0.0]], Vector3.RIGHT), white)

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

	_add_panel()
	_add_yaw_string()
	# Lit by its own sun, which clouds dim where the glider is.
	for part: VisualInstance3D in _body.find_children("*", "VisualInstance3D", true, false):
		part.layers = 2


## Transform of the pilot's eye, before looking around, relative to the centre of gravity.
func eye() -> Vector3:
	return _body.position + EYE


func update(readings: Dictionary, flight: GliderFlight) -> void:
	panel.readings = readings
	# The string points where the air goes: to the left when it comes from the right.
	# In a breath of air it just lies on the canopy.
	var blown := clampf(readings.airspeed / 20.0, 0.0, 1.0)
	_yaw_string.rotation.y = -deg_to_rad(clampf(readings.sideslip * 1.5, -80, 80)) * blown
	var pushed := flight.wheels_pushed()
	for i in _wheels.size():
		var wheel: Dictionary = _wheels[i].get_meta("wheel")
		_wheels[i].position.y = wheel.middle.y + (pushed[i] if i < pushed.size() else 0.0)
		_wheels[i].rotation.y = -deg_to_rad(wheel.steering * flight.rudder)
	var airbrakes: float = flight.airbrakes
	for brake in _airbrakes:
		# 0.27 is the height of the wing's upper surface there.
		brake.position.y = 0.27 + AIRBRAKE_HEIGHT * (airbrakes - 0.5)
		brake.visible = airbrakes > 0.01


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
func _fuselage(canopy: bool) -> Mesh:
	var rings := []
	for i in FUSELAGE.size() - 1:
		for step in 6:
			rings.append(_ring(i, step / 6.0))
	rings.append(FUSELAGE[-1])
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in rings.size() - 1:
		var a: Array = rings[i]
		var b: Array = rings[i + 1]
		var glazed: bool = a[0] >= CANOPY[0] and b[0] <= CANOPY[1]
		if not canopy:
			_strip(tool, a, b, false)
		if canopy == glazed:
			_strip(tool, a, b, true)
	tool.generate_normals()
	return tool.commit()


func _ring(i: int, weight: float) -> Array:
	var before: Array = FUSELAGE[maxi(i - 1, 0)]
	var after: Array = FUSELAGE[mini(i + 2, FUSELAGE.size() - 1)]
	var ring := [lerpf(FUSELAGE[i][0], FUSELAGE[i + 1][0], weight)]
	for k in [1, 2, 3]:
		ring.append(cubic_interpolate(FUSELAGE[i][k], FUSELAGE[i + 1][k], before[k], after[k], weight))
	return ring


## Joins two rings, either above the canopy sill or below it.
func _strip(tool: SurfaceTool, a: Array, b: Array, above: bool) -> void:
	const PARTS := 16
	for k in PARTS:
		var points := []
		for ring in [a, b]:
			for part in [k, k + 1]:
				var sill := asin(clampf((SILL - ring[1]) / maxf(ring[3], 0.01), -1, 1))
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
	tool.generate_normals()
	return tool.commit()


func _add_panel() -> void:
	var view := SubViewport.new()
	view.size = Vector2i(1024, 640)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	panel = InstrumentPanel.new()
	panel.size = view.size
	view.add_child(panel)
	add_child(view)
	var board := MeshInstance3D.new()
	var shape := QuadMesh.new()
	shape.size = Vector2(0.46, 0.2875)
	board.mesh = shape
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_texture = view.get_texture()
	material.texture_filter = BaseMaterial3D.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS_ANISOTROPIC
	board.material_override = material
	board.position = Vector3(0, 0.045, -1.62)
	board.rotation.x = deg_to_rad(-18)
	_body.add_child(board)


func _add_yaw_string() -> void:
	var tilt := Node3D.new()
	tilt.position = Vector3(0, 0.33, -1.68)
	tilt.rotation.x = deg_to_rad(-22)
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
