class_name ComputerArm
extends Node3D
## The flight computer on its arm beside the board, or in a board that is cut for it. Its origin is the middle of the glass, and
## its z axis points to the pilot.

## How far the case reaches past its screen, right and left, above and below, and to the back, metres.
const CASE := Vector3(0.016, 0.0106, 0.019)
## The same in a board, where only a frame is seen, which lies on it.
const FRAME := Vector3(0.0046, 0.0085, 0.0035)
const CORNER := 0.009
const EDGE := 0.0016
const SIDES := 6

var _size: Vector2


## `kind` is one of the `FlightComputer.SCREENS`. The arm leaves to the wall at the right, or at the left if `hand` is -1. If it
## is 0, there is no arm, but a frame with four screws.
func _init(kind: String, hand: float, sky := 0.55) -> void:
	name = "computer"
	_size = FlightComputer.SCREENS[kind].size
	var in_board := hand == 0.0
	var case := outline(kind, in_board)
	Dial._put(self, _case(case, CORNER if not in_board else 0.004, CASE.z if not in_board else FRAME.z), Dial._plastic(sky * 1.1))
	var quad := QuadMesh.new()
	quad.size = _size
	Dial._put(self, quad, FlightComputer.glass).position.z = 0.0005
	var glass := ShaderMaterial.new()
	glass.shader = preload("res://dial_glass.gdshader")
	glass.set_shader_parameter("sky", sky)
	var front := QuadMesh.new()
	front.size = _size + Vector2(0.008, 0.006)
	Dial._put(self, front, glass).position.z = 0.0008
	if in_board:
		for corner: Vector2 in [Vector2(-1, -1), Vector2(-1, 1), Vector2(1, -1), Vector2(1, 1)]:
			Dial.screw(self, sky).position = Vector3(corner.x * (case.x / 2.0 - 0.0050), corner.y * (case.y / 2.0 - 0.0042), 0.0)
		return
	# A ball joint at the back, then two pieces of tube.
	var joint := Vector3(0, -0.02, -CASE.z - 0.004)
	var knee := Vector3(0.03 * hand, -0.085, -0.055)
	var wall := Vector3(0.120 * hand, -0.103, 0.026)
	for ball: Array in [[joint, 0.013], [knee, 0.010]]:
		var round := SphereMesh.new()
		round.radius = ball[1]
		round.height = 2.0 * ball[1]
		round.radial_segments = 20
		round.rings = 10
		Dial._put(self, round, Dial._plastic(sky)).position = ball[0]
	for ends: Array in [[joint, knee], [knee, wall]]:
		var tube := CylinderMesh.new()
		tube.top_radius = 0.006
		tube.bottom_radius = 0.006
		tube.height = ends[0].distance_to(ends[1])
		tube.radial_segments = 16
		var piece := Dial._put(self, tube, Dial._metal(sky * 0.5))
		piece.transform = Transform3D(Basis(Quaternion(Vector3.UP, (ends[1] - ends[0]).normalized())), (ends[0] + ends[1]) / 2.0)


## How wide and tall its case is, metres, or its frame in a board.
static func outline(kind: String, in_board := false) -> Vector2:
	var around := FRAME if in_board else CASE
	return FlightComputer.SCREENS[kind].size + 2.0 * Vector2(around.x, around.y)


## Where a line from the eye meets the glass, from 0 to 1, right and down. Nothing if it misses.
func met_by(from: Vector3, towards: Vector3) -> Variant:
	var there: Variant = Plane(global_basis.z.normalized(), global_position).intersects_ray(from, towards)
	if there == null:
		return null
	var at := global_transform.affine_inverse() * (there as Vector3)
	var part := Vector2(at.x, -at.y) / _size + Vector2(0.5, 0.5)
	return part if Rect2(0, 0, 1, 1).has_point(part) else null


## A box with round corners and a small slope around its front.
static func _case(size: Vector2, round_by: float, deep: float) -> ArrayMesh:
	var line := func(shrink: float) -> Array[Vector2]:
		var points: Array[Vector2] = []
		for corner in 4:
			var middle := (size / 2.0 - Vector2(round_by, round_by)) * Vector2([1, -1, -1, 1][corner], [1, 1, -1, -1][corner])
			for i in SIDES + 1:
				points.append(middle + Vector2.from_angle((corner + i / float(SIDES)) * PI / 2.0) * (round_by - shrink))
		return points
	var rows: Array[Array] = []
	for row: Array in [[EDGE, 0.0], [0.0, -EDGE], [0.0, -deep + EDGE], [EDGE, -deep]]:
		rows.append([line.call(row[0]), row[1]])
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_smooth_group(-1)
	var count: int = rows[0][0].size()
	for k in rows.size() - 1:
		for i in count:
			var corners: Array[Vector3] = []
			for spot: Array in [[k, i], [k, (i + 1) % count], [k + 1, i], [k + 1, (i + 1) % count]]:
				var p: Vector2 = rows[spot[0]][0][spot[1]]
				corners.append(Vector3(p.x, p.y, rows[spot[0]][1]))
			for index: int in [0, 1, 2, 1, 3, 2]:
				tool.add_vertex(corners[index])
	for end: Array in [[rows[0], [0, 2, 1]], [rows[-1], [0, 1, 2]]]:
		for i in count:
			var corners := [Vector3(0, 0, end[0][1]), Vector3(end[0][0][i].x, end[0][0][i].y, end[0][1]), Vector3(end[0][0][(i + 1) % count].x, end[0][0][(i + 1) % count].y, end[0][1])]
			for index: int in end[1]:
				tool.add_vertex(corners[index])
	tool.index()
	tool.generate_normals()
	return tool.commit()
