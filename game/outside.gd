class_name Outside
extends RefCounted
## What hangs on the outside of a glider or opens in its hull: wheels, the doors that close behind the main one, the hole in the
## nose that lets air in, and the tube on the fin that feeds the variometer. Sizes are estimated from photographs.

const DARK := Color(0.030, 0.030, 0.031)
## Half the length of the opening for the main wheel beyond its tyre, and half its width, metres.
const ROOM := 0.055
const HALF := 0.108
## Free around a wheel that does not fold.
const SLOT := 0.014
## Doors hang down like this, radians, and close in the last part of the way of the wheel.
const HANGS := 1.66
const CLOSES := 0.70
const THICK := 0.006
## Way of the wheel into the hull.
const LIFT := 0.36
const UP := 0.95

var _model: GliderModel
var _body: Node3D
var _hull: ShaderMaterial
var _wheels: Array[Node3D] = []
var _doors: Array[Node3D] = []
var _wells: Array[Vector4] = []
var _covers: Array[Fairings.Cover] = []
## How far the main wheel is folded away, from 0 to 1.
var _folded := 0.0


## `hull` is its paint, in which openings are drawn.
func _init(model: GliderModel, body: Node3D, hull: ShaderMaterial, flight: GliderFlight, folds: bool) -> void:
	_model = model
	_body = body
	_hull = hull
	_folded = 1.0 if folds and flight.wheel_up else 0.0
	for wheel: Dictionary in flight.wheels():
		var holder := Node3D.new()
		holder.position = wheel.middle
		holder.set_meta("wheel", wheel)
		_add_wheel(holder, wheel.radius, wide_for(wheel.radius))
		body.add_child(holder)
		_wheels.append(holder)
		_cover(wheel, folds and _wheels.size() == 1)
		if _wells.size() < 3:
			_wells.append(_well(wheel, folds and _wells.is_empty()))
	while _wells.size() < 3:
		_wells.append(Vector4.ZERO)
	if folds:
		for hand: float in [-1.0, 1.0]:
			_add_door(hand, _wells[0])
	_hull.set_shader_parameter("wells", _wells)
	_show(flight)


## Tyres of gliders: 5 inches wide for the main wheel of most, and 50 mm for those of 200 mm below the tail.
static func wide_for(radius: float) -> float:
	return clampf(radius * (0.72 if radius > 0.115 else 0.5), 0.03, 0.135)


func update(flight: GliderFlight, delta: float) -> void:
	_folded = move_toward(_folded, 1.0 if flight.wheel_up else 0.0, delta / 1.5)
	_show(flight)


func _show(flight: GliderFlight) -> void:
	var pushed := flight.wheels_pushed()
	for i in _wheels.size():
		var wheel: Dictionary = _wheels[i].get_meta("wheel")
		_wheels[i].position.y = wheel.middle.y + (pushed[i] if i < pushed.size() else 0.0)
		_wheels[i].rotation.y = -deg_to_rad(wheel.steering * flight.rudder)
	if _doors.is_empty():
		return
	_wheels[0].position.y += _folded * LIFT
	_wheels[0].visible = _folded < UP
	var shut := smoothstep(CLOSES, 1.0, _folded)
	for i in 2:
		_doors[i].visible = shut < 1.0
		_doors[i].transform.basis = (_doors[i].get_meta("closed") as Basis) * Basis(Vector3.BACK, HANGS * (1.0 - shut) * (-1.0 if i == 0 else 1.0))
	_wells[0].w = 1.0 if shut >= 1.0 else 0.0
	_hull.set_shader_parameter("wells", _wells)


## Where a wheel goes through the hull: from and to, half the width, and whether it is shut.
func _well(wheel: Dictionary, folds: bool) -> Vector4:
	var middle: Vector3 = wheel.middle
	var radius: float = wheel.radius
	if folds:
		return Vector4(middle.z - radius - ROOM, middle.z + radius + ROOM, HALF, 0.0)
	var up := middle.y - _belly(0.0, middle.z).y
	for cover in _covers:
		up += cover.depth_at(0.0, middle.z)
	if absf(up) >= radius:
		return Vector4.ZERO
	var half := sqrt(radius * radius - up * up) + SLOT
	return Vector4(middle.z - half, middle.z + half, 0.5 * wide_for(radius) + SLOT, 0.0)


## Gives a wheel its fairing: a long one around the main wheel, if it has one, and a small one for that below the tail. Most
## nose wheels have none: half of them is in the hull.
func _cover(wheel: Dictionary, folds: bool) -> void:
	var radius: float = wheel.radius
	var at: float = wheel.middle.z
	var cover: Fairings.Cover
	if at > _model.tail_from():
		if _model.has_covers():
			# Never wider than the thin end of the hull, nor so deep that it hides the tyre.
			var shows: float = _belly(0.0, at).y - wheel.middle.y + radius
			cover = Fairings.Cover.new(at, 2.4 * radius, minf(1.6 * radius, _model.hull_end() - at - 0.01), minf(0.049, 0.62 * _model.hull_at(at).y), clampf(shows - 0.03, 0.005, 0.055))
	elif _wheels.size() > 1:
		if _model.covers().y > 0.0:
			cover = Fairings.Cover.new(at, 1.9 * radius, 2.3 * radius, 0.055 + 0.25 * radius, _model.covers().y)
	elif not folds and _model.covers().x > 0.0:
		var deep := _model.covers().x
		cover = Fairings.Cover.new(at, radius * lerpf(2.2, 3.1, clampf(deep / 0.12, 0.0, 1.0)), radius * lerpf(2.8, 3.7, clampf(deep / 0.12, 0.0, 1.0)), 0.5 * wide_for(radius) + 0.02 + 0.55 * deep, deep)
	if not cover:
		return
	_covers.append(cover)
	var skin := GliderModel.Shell.new()
	Fairings.new(_model).add_cover(skin, cover, _belly)
	var node := MeshInstance3D.new()
	node.mesh = skin.commit()
	node.material_override = _hull
	_body.add_child(node)


## A point below the hull.
func _belly(across: float, aft: float) -> Vector3:
	var here := _model.hull_at(aft)
	var power := _model.power_at(aft)
	return Vector3(across, here.x - here.z * pow(maxf(1.0 - pow(minf(absf(across) / maxf(here.y, 0.001), 1.0), power), 0.0), 1.0 / power), aft)


## One of the two doors: a piece of the hull itself, on a hinge at the edge of the opening.
func _add_door(hand: float, well: Vector4) -> void:
	const ALONG := 18
	const ACROSS := 6
	const CORNER := 0.035
	var front := _belly(hand * well.z, well.x)
	var back := _belly(hand * well.z, well.y)
	var way := (back - front).normalized()
	var right := Vector3.UP.cross(way).normalized()
	var closed := Transform3D(Basis(right, way.cross(right), way), front)
	var skin := GliderModel.Shell.new()
	for side: float in [1.0, -1.0]:
		for i in ALONG + 1:
			var aft := lerpf(well.x, well.y, i / float(ALONG))
			# Round at its free corners.
			var end := minf(aft - well.x, well.y - aft)
			var free := 0.002 + CORNER - sqrt(maxf(CORNER * CORNER - pow(maxf(CORNER - end, 0.0), 2.0), 0.0))
			skin.start()
			for k in ACROSS + 1:
				var across := hand * lerpf(well.z, minf(free, well.z - 0.002), k / float(ACROSS))
				var at := _belly(across, aft)
				var normal := (_belly(across + 0.004, aft) - _belly(across - 0.004, aft)).cross(_belly(across, aft + 0.01) - _belly(across, aft - 0.01)).normalized()
				normal = -normal if normal.y > 0.0 else normal
				skin.add(closed.affine_inverse() * (at - normal * (0.0 if side > 0.0 else THICK)), closed.basis.inverse() * normal * side, Vector2.ZERO, Vector2.ONE)
			if i > 0:
				skin.join_last_two()
		skin.shut()
	var door := MeshInstance3D.new()
	door.mesh = skin.commit(true)
	door.material_override = _model.plain_paint()
	door.transform = closed
	door.set_meta("closed", closed.basis)
	_body.add_child(door)
	_doors.append(door)


## A tyre on a rim with a dish on both sides.
func _add_wheel(holder: Node3D, radius: float, wide: float) -> void:
	const TURN := deg_to_rad(148.0)
	var tyre := PackedVector2Array()
	for i in 23:
		var angle := lerpf(-TURN, TURN, i / 22.0)
		tyre.append(Vector2(0.5 * wide * signf(sin(angle)) * pow(absf(sin(angle)), 0.75), radius * (0.77 + 0.23 * signf(cos(angle)) * pow(absf(cos(angle)), 0.8))))
	_revolve(holder, tyre, _model._plain(DARK, 0.85))
	# The lip that holds the tyre, the hollow behind it, which gets little light, and the hub.
	for part: Array in [[[Vector2(0.40, 0.66), Vector2(0.45, 0.62), Vector2(0.45, 0.57), Vector2(0.38, 0.54)], Color(0.50, 0.51, 0.52)],
			[[Vector2(0.38, 0.54), Vector2(0.22, 0.49), Vector2(0.16, 0.34), Vector2(0.18, 0.22)], Color(0.13, 0.13, 0.135)],
			[[Vector2(0.18, 0.22), Vector2(0.36, 0.20), Vector2(0.38, 0.17), Vector2(0.38, 0.0)], Color(0.40, 0.41, 0.42)]]:
		for hand: float in [-1.0, 1.0]:
			var profile := PackedVector2Array()
			for point: Vector2 in part[0]:
				profile.append(Vector2(hand * point.x * wide, point.y * radius))
			if hand < 0.0:
				profile.reverse()
			_revolve(holder, profile, _model._plain(part[1], 0.42))


## Turns a profile (across, out) around the axle.
static func _revolve(holder: Node3D, profile: PackedVector2Array, material: Material) -> void:
	const SIDES := 40
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in SIDES + 1:
		var out := Vector3.UP.rotated(Vector3.RIGHT, TAU * i / SIDES)
		for k in profile.size():
			var along := (profile[mini(k + 1, profile.size() - 1)] - profile[maxi(k - 1, 0)]).normalized()
			tool.set_normal((Vector3.RIGHT * -along.y + out * along.x).normalized())
			tool.add_vertex(Vector3.RIGHT * profile[k].x + out * profile[k].y)
	var count := profile.size()
	for i in SIDES:
		for k in count - 1:
			var a := i * count + k
			for index: int in [a, a + 1, a + count, a + 1, a + count + 1, a + count]:
				tool.add_index(index)
	var node := MeshInstance3D.new()
	node.mesh = tool.commit()
	node.material_override = material
	holder.add_child(node)


## A thin tube ahead of the fin, bent at its end, from `foot` on the leading edge: total energy for the variometer.
func add_probe(foot: Vector3) -> void:
	_tube([foot + Vector3(0, 0, 0.03), foot + Vector3(0, 0.015, -0.12), foot + Vector3(0, 0.030, -0.24), foot + Vector3(0, 0.024, -0.262), foot + Vector3(0, 0.002, -0.285)], 0.0042, Color(0.10, 0.10, 0.11))


## The metal edge of a windscreen.
func add_rim(path: Array[Vector3]) -> void:
	_tube(path, 0.0045, Color(0.42, 0.43, 0.44))


## Older gliders measure the speed at a tube on the nose.
func add_pitot(tip: Vector3) -> void:
	_tube([tip + Vector3(0, 0, 0.03), tip + Vector3(0, 0, -0.05), tip + Vector3(0, 0, -0.11)], 0.006, Color(0.55, 0.50, 0.38))


func _tube(path: Array[Vector3], radius: float, colour: Color) -> void:
	const SIDES := 10
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in path.size():
		var way := (path[mini(i + 1, path.size() - 1)] - path[maxi(i - 1, 0)]).normalized()
		var side := (Vector3.UP if absf(way.y) < 0.8 else Vector3.BACK).cross(way).normalized()
		var up := side.cross(way).normalized()
		for k in SIDES + 1:
			var out := side * cos(TAU * k / SIDES) + up * sin(TAU * k / SIDES)
			tool.set_normal(out)
			tool.add_vertex(path[i] + out * radius)
	for i in path.size() - 1:
		for k in SIDES:
			var a := i * (SIDES + 1) + k
			for index: int in [a, a + 1, a + SIDES + 1, a + 1, a + SIDES + 2, a + SIDES + 1]:
				tool.add_index(index)
	var node := MeshInstance3D.new()
	node.mesh = tool.commit()
	var material: StandardMaterial3D = _model._plain(colour, 0.35)
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	node.material_override = material
	_body.add_child(node)
