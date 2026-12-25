class_name Windsock
extends Node3D
## Shows the simulated wind near the ground. OpenStreetMap tells where windsocks are, and windsock.rs how they hang.

const POLE := 6.0
const MOUTH := 0.30
const TAIL := 0.125

## Which one it is for `GliderFlight.blow_windsock`.
var number := 0
## Latitude, longitude and height of the ground.
var place: PackedFloat64Array
## Points around the sock.
const AROUND := 14
const COLOURS: Array[Color] = [Color(0.85, 0.2, 0.05), Color(0.9, 0.9, 0.9)]

var _sock := ArrayMesh.new()
var _cloth := StandardMaterial3D.new()


func _ready() -> void:
	var pole := MeshInstance3D.new()
	var shape := CylinderMesh.new()
	shape.top_radius = 0.04
	shape.bottom_radius = 0.06
	shape.height = POLE
	pole.mesh = shape
	pole.position.y = POLE / 2
	var paint := StandardMaterial3D.new()
	paint.albedo_color = Color(0.85, 0.85, 0.85)
	pole.material_override = paint
	add_child(pole)
	_cloth.vertex_color_use_as_albedo = true
	_cloth.vertex_color_is_srgb = true
	_cloth.cull_mode = BaseMaterial3D.CULL_DISABLED
	_cloth.roughness = 1.0
	var sock := MeshInstance3D.new()
	sock.mesh = _sock
	sock.position.y = POLE
	# It moves inside this box.
	sock.custom_aabb = AABB(Vector3(-3, -3, -3), Vector3(6, 6, 6))
	add_child(sock)


## Hangs the sock along these points from the top of the pole, the mouth first: x east, y up, z south.
func hang(points: PackedVector3Array) -> void:
	var last := points.size() - 1
	# Across it and level, so that it never twists.
	var side := Vector3(-points[last].z, 0, points[last].x).normalized()
	if side == Vector3.ZERO:
		side = Vector3.RIGHT
	var places := PackedVector3Array()
	var normals := PackedVector3Array()
	var colours := PackedColorArray()
	var corners := PackedInt32Array()
	for i in last:
		# Both ends of a stripe, each square to the way the cloth bends there.
		for end in [i, i + 1]:
			var along := (points[mini(end + 1, last)] - points[maxi(end - 1, 0)]).normalized()
			var up := side.cross(along)
			for a in AROUND + 1:
				var out := side * cos(TAU * a / AROUND) + up * sin(TAU * a / AROUND)
				places.append(points[end] + out * lerpf(MOUTH, TAIL, float(end) / last))
				normals.append(out)
				colours.append(COLOURS[i % 2])
		var from := i * 2 * (AROUND + 1)
		for a in AROUND:
			var here := from + a
			var next := here + AROUND + 1
			corners.append_array([here, here + 1, next, here + 1, next + 1, next])
	var parts := []
	parts.resize(Mesh.ARRAY_MAX)
	parts[Mesh.ARRAY_VERTEX] = places
	parts[Mesh.ARRAY_NORMAL] = normals
	parts[Mesh.ARRAY_COLOR] = colours
	parts[Mesh.ARRAY_INDEX] = corners
	_sock.clear_surfaces()
	_sock.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, parts)
	_sock.surface_set_material(0, _cloth)
