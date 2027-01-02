class_name Outside
extends RefCounted
## What hangs on the outside of a glider or opens in its hull: wheels, the doors that close behind the main one, the hole in the
## nose that lets air in, and the tube on the fin that feeds the variometer. Sizes are estimated from photographs.

const DARK := Color(0.030, 0.030, 0.031)
## The opening for a main wheel that folds: free in front of its tyre, how far it goes on behind the middle of the wheel, compared
## with its radius, and half its width, metres. The mean of those measured on photographs, for the types that have no own ones.
const ROOM := 0.015
const BEHIND := 1.5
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
		if wheel.middle.z > model.hull_end():
			_add_spring(holder, wheel.radius)
		body.add_child(holder)
		_wheels.append(holder)
		_cover(wheel, folds and _wheels.size() == 1)
		if _wells.size() < 3:
			_wells.append(_well(wheel, folds and _wells.is_empty()))
	while _wells.size() < 3:
		_wells.append(Vector4.ZERO)
	if folds:
		# The doors may begin behind the front of the opening. Then a plate on the leg closes what is ahead of them.
		var from := _wells[0].x
		var doors := _model.doors()
		if doors.z > 0.0:
			from = maxf(from, _wheels[0].position.z + doors.x)
		for hand: float in [-1.0, 1.0]:
			_add_door(hand, Vector4(from, _wells[0].y, _wells[0].z, 0.0))
		if from - _wells[0].x > 0.05:
			_add_plate(_wheels[0], from - _wells[0].x)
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
	var up := middle.y - _belly(0.0, middle.z).y
	if folds:
		var front := middle.z - sqrt(maxf(radius * radius - up * up, 0.0)) - ROOM
		var doors := _model.doors()
		if doors.z > 0.0:
			return Vector4(minf(front, middle.z + doors.x), middle.z + doors.y, doors.z, 0.0)
		return Vector4(front, middle.z + BEHIND * radius, HALF, 0.0)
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
	return Vector3(across, _model.section_at(aft).lower_at(across), aft)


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


## The plate on the leg, ahead of the tyre, and the two struts that hold it.
func _add_plate(holder: Node3D, long: float) -> void:
	var wheel: Dictionary = holder.get_meta("wheel")
	var radius: float = wheel.radius
	var wide := wide_for(radius) + 0.05
	var plate := MeshInstance3D.new()
	var sheet := BoxMesh.new()
	sheet.size = Vector3(wide, THICK, long)
	plate.mesh = sheet
	plate.material_override = _model.plain_paint()
	plate.position = Vector3(0.0, 0.30 * radius, -1.10 * radius - 0.30 * long)
	plate.rotation.x = deg_to_rad(24.0)
	holder.add_child(plate)
	for hand: float in [-1.0, 1.0]:
		var strut := MeshInstance3D.new()
		var rod := CylinderMesh.new()
		rod.top_radius = 0.011
		rod.bottom_radius = 0.011
		rod.height = 1.35 * radius
		rod.radial_segments = 8
		rod.rings = 0
		strut.mesh = rod
		strut.material_override = _model._plain(Color(0.34, 0.35, 0.36), 0.5)
		strut.position = Vector3(hand * (0.5 * wide_for(radius) + 0.018), 0.42 * radius, -0.52 * radius)
		strut.rotation.x = deg_to_rad(-52.0)
		holder.add_child(strut)


## The leaf of steel that carries a small wheel behind the end of the hull, and the fork at its end.
func _add_spring(holder: Node3D, radius: float) -> void:
	var steel := _model._plain(Color(0.10, 0.10, 0.11), 0.5)
	var foot := _belly(0.0, _model.hull_end() - 0.10) - holder.position
	var end := Vector3(0, radius + 0.015, 0.01)
	var parts: Array[Transform3D] = [Transform3D(Basis.looking_at(foot - end).scaled_local(Vector3(0.032, 0.007, foot.distance_to(end))), (foot + end) / 2.0)]
	for hand: float in [-1.0, 1.0]:
		parts.append(Transform3D(Basis.from_scale(Vector3(0.005, end.y + 0.01, 0.026)), Vector3(hand * (0.5 * wide_for(radius) + 0.008), 0.5 * end.y, 0)))
	parts.append(Transform3D(Basis.from_scale(Vector3(wide_for(radius) + 0.021, 0.005, 0.026)), end))
	for part in parts:
		var bar := MeshInstance3D.new()
		bar.mesh = BoxMesh.new()
		bar.transform = part
		bar.material_override = steel
		holder.add_child(bar)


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


## A leaf of steel below the tail, from the hull down to a shoe on which the glider stands, this far aft and this high.
func add_tail_skid(shoe: Vector2) -> void:
	const LONG := 0.46
	const STEPS := 16
	var from := _belly(0.0, shoe.x - LONG) + Vector3(0, 0.004, 0)
	for part: Array in [[0.0, 1.0, 0.021, 0.0, 0.007, Color(0.16, 0.16, 0.165)], [0.66, 1.06, 0.028, -0.007, 0.012, Color(0.07, 0.07, 0.07)]]:
		var skin := GliderModel.Shell.new()
		for face in 4:
			for i in STEPS + 1:
				var t := lerpf(part[0], part[1], i / float(STEPS))
				var bent := minf(t, 1.0)
				var top: float = lerpf(from.y, shoe.y + 0.019, bent * bent * (3.0 - 2.0 * bent)) + maxf(t - 1.0, 0.0) * 0.5 * LONG + part[3]
				var half: float = part[2]
				var corners := [Vector2(-half, top), Vector2(half, top), Vector2(half, top - part[4]), Vector2(-half, top - part[4]), Vector2(-half, top)]
				skin.start()
				for corner: Vector2 in [corners[face], corners[face + 1]]:
					skin.add(Vector3(corner.x, corner.y, shoe.x + (t - 1.0) * LONG), [Vector3.UP, Vector3.RIGHT, Vector3.DOWN, Vector3.LEFT][face], Vector2.ZERO, Vector2.ONE)
				if i > 0:
					skin.join_last_two()
		var node := MeshInstance3D.new()
		node.mesh = skin.commit(true)
		node.material_override = _model._plain(part[5], 0.55)
		_body.add_child(node)


## A runner below the nose, whose lower side goes through these places (aft, up): a strip of ash on a steel sole, held away
## from the hull by blocks of rubber behind a skirt of dark cloth.
func add_runner(line: PackedVector2Array) -> void:
	const PARTS := 48
	var spine := PackedVector2Array()
	for i in PARTS + 1:
		spine.append(_through(line, lerpf(line[0].x, line[-1].x, i / float(PARTS))))
	# For each: half its width, how far its top and its bottom are above the line, and its colour. Cloth goes up to the hull.
	for part: Array in [[0.030, INF, 0.022, Color(0.035, 0.035, 0.037)], [0.037, 0.026, 0.004, Color(0.40, 0.26, 0.13)], [0.033, 0.005, 0.0, Color(0.30, 0.30, 0.31)]]:
		var skin := GliderModel.Shell.new()
		for face in 4:
			for i in PARTS + 1:
				var at := spine[i]
				var roof := _belly(0.0, at.x).y + 0.012
				# Its front end is round, and its rear one goes up to the hull.
				var half: float = part[0] * sqrt(clampf((at.x - line[0].x + 0.004) / 0.07, 0.05, 1.0))
				var top := roof if part[1] == INF else minf(at.y + part[1], roof)
				var low := minf(at.y + part[2], top)
				var corners := [Vector2(-half, top), Vector2(half, top), Vector2(half, low), Vector2(-half, low), Vector2(-half, top)]
				skin.start()
				for corner: Vector2 in [corners[face], corners[face + 1]]:
					skin.add(Vector3(corner.x, corner.y, at.x), [Vector3.UP, Vector3.RIGHT, Vector3.DOWN, Vector3.LEFT][face], Vector2.ZERO, Vector2.ONE)
				if i > 0:
					skin.join_last_two()
		var node := MeshInstance3D.new()
		node.mesh = skin.commit(true)
		node.material_override = _model._plain(part[3], 0.8 if part[1] == INF else 0.5)
		_body.add_child(node)


## A smooth curve through points (aft, up), at this distance aft.
static func _through(line: PackedVector2Array, aft: float) -> Vector2:
	var i := 0
	while i < line.size() - 2 and aft > line[i + 1].x:
		i += 1
	var a := line[maxi(i - 1, 0)]
	var b := line[i]
	var c := line[i + 1]
	var d := line[mini(i + 2, line.size() - 1)]
	var run := c.x - b.x
	var t := (aft - b.x) / run
	var into := (c.y - a.y) / (c.x - a.x) * run
	var out := (d.y - b.y) / (d.x - b.x) * run
	return Vector2(aft, b.y * (1.0 + 2.0 * t) * (1.0 - t) * (1.0 - t) + into * t * (1.0 - t) * (1.0 - t) + c.y * t * t * (3.0 - 2.0 * t) + out * t * t * (t - 1.0))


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
