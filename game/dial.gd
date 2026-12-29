class_name Dial
extends Node3D
## One instrument in a hole of a board: its face a little behind the glass, a rim and four screws. Its origin is the middle of the
## hole on the front of the board, and its z axis points to the pilot. A plate closes a hole that is empty.

const DEEP := 0.0065
static var _meshes := {}


## Shows one of the `faces`, which are drawn into the `picture`. `wide` is the diameter of the hole, metres, or its width if it is
## square. `sky` tells how much of the light of the sky reaches it.
func _init(called: String, wide: float, faces: Instruments, picture: Texture2D, sky := 0.55) -> void:
	var kind := Instruments.kind_of(called)
	name = kind.capitalize()
	var tall: float = wide * Instruments.SQUARE.get(kind, 1.0)
	var part := faces.region(called)
	var face := ShaderMaterial.new()
	face.shader = preload("res://dial.gdshader")
	face.set_shader_parameter("picture", picture)
	face.set_shader_parameter("from", part.position / Vector2(faces.picture_size()))
	face.set_shader_parameter("size", part.size / Vector2(faces.picture_size()))
	face.set_shader_parameter("sky", sky)
	face.set_shader_parameter("is_round", not Instruments.SQUARE.has(kind))
	if Instruments.SQUARE.has(kind):
		# A box that sticks out a little.
		var body := BoxMesh.new()
		body.size = Vector3(wide + 0.002, tall + 0.002, 0.008)
		_add(body, _plastic(sky)).position.z = 0.0
		var front := QuadMesh.new()
		front.size = Vector2(wide, tall)
		_add(front, face).position.z = 0.0042
		return
	var r := wide / 2.0
	_add(_round("face", r, [Vector2(0.0, -DEEP), Vector2(r, -DEEP)]), face)
	# From the board into the hole, then down to the face.
	_add(_round("rim", r, [Vector2(r + 0.0012, -0.001), Vector2(r + 0.0010, 0.0010), Vector2(r - 0.0002, 0.0016), Vector2(r - 0.0022, 0.0010), Vector2(r - 0.0032, -0.0010), Vector2(r - 0.0034, -DEEP)]), _plastic(sky))
	var glass := ShaderMaterial.new()
	glass.shader = preload("res://dial_glass.gdshader")
	glass.set_shader_parameter("sky", sky)
	_add(_round("face", r, [Vector2(0.0, -0.0008), Vector2(r - 0.003, -0.0008)]), glass)
	_screw(self, r + 0.0046, sky)


## The ring that holds an instrument in a hole that is too `wide` for it, which leaves an opening for its rim.
static func ring(wide: float, opening: float, sky := 0.55) -> Node3D:
	var made := Node3D.new()
	made.name = "ring"
	var r := wide / 2.0
	_put(made, _round("ring:" + str(snappedf(opening, 0.00001)), r, [Vector2(r + 0.0060, -0.0008), Vector2(r + 0.0060, 0.0002), Vector2(r + 0.0054, 0.0008), Vector2(opening / 2.0, 0.0008)]), _plastic(sky))
	_screw(made, r + 0.0025, sky)
	return made


## Closes an empty hole. `tall` is 0 if it is round.
static func blank(wide: float, tall := 0.0, sky := 0.55) -> Node3D:
	var made := Node3D.new()
	made.name = "blank"
	if tall > 0.0:
		var plate := BoxMesh.new()
		plate.size = Vector3(wide + 0.008, tall + 0.008, 0.002)
		_put(made, plate, _plastic(sky))
		return made
	var r := wide / 2.0
	_put(made, _round("blank", r, [Vector2(0.0, 0.0008), Vector2(r + 0.0054, 0.0008), Vector2(r + 0.0060, 0.0002), Vector2(r + 0.0060, -0.0008)]), _plastic(sky))
	_screw(made, r + 0.0025, sky)
	return made


## Four screws, so far from the middle.
static func _screw(on: Node3D, out: float, sky: float) -> void:
	for i in 4:
		var at := Vector2.from_angle(PI / 4 + i * PI / 2) * out
		screw(on, sky).position = Vector3(at.x, at.y, 0.0)


static func screw(on: Node3D, sky: float) -> MeshInstance3D:
	return _put(on, _round("screw", 0.0026, [Vector2(0.0, 0.0010), Vector2(0.0017, 0.0010), Vector2(0.0026, 0.0002), Vector2(0.0026, -0.001)], 14), _metal(sky))


func _add(mesh: Mesh, material: Material) -> MeshInstance3D:
	return _put(self, mesh, material)


static func _put(on: Node3D, mesh: Mesh, material: Material) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	on.add_child(node)
	return node


static func _plastic(sky: float) -> ShaderMaterial:
	return _plain(Color(0.055, 0.055, 0.058), 0.42, 0.0, sky)


static func _metal(sky: float) -> ShaderMaterial:
	return _plain(Color(0.35, 0.35, 0.36), 0.4, 0.8, sky)


static func _plain(colour: Color, rough: float, metal: float, sky: float) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = preload("res://cockpit.gdshader")
	for given: Array in [["colour", colour], ["rough", rough], ["metal", metal], ["everywhere", sky]]:
		material.set_shader_parameter(given[0], given[1])
	return material


## Turns a line of points, each a distance from the axis and a height, around the z axis. Kept, as many dials have the same size.
static func _round(kind: String, size: float, line: Array[Vector2], sides := 56) -> ArrayMesh:
	var key := "%s %.5f %s" % [kind, size, line[0]]
	if _meshes.has(key):
		return _meshes[key]
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in sides:
		for k in line.size() - 1:
			var corners: Array[Vector3] = []
			for spot: Array in [[i, k], [i + 1, k], [i, k + 1], [i + 1, k + 1]]:
				var angle: float = TAU * spot[0] / sides
				var p: Vector2 = line[spot[1]]
				corners.append(Vector3(cos(angle) * p.x, sin(angle) * p.x, p.y))
			# Seen from the pilot, whichever way the line goes.
			var outwards := line[k + 1].x > line[k].x
			for index: int in [0, 1, 2, 1, 3, 2] if outwards else [0, 2, 1, 1, 2, 3]:
				tool.set_uv(Vector2(0.5, 0.5) + Vector2(corners[index].x, -corners[index].y) / (2.0 * size))
				tool.set_smooth_group(0 if kind == "rim" else -1)
				tool.add_vertex(corners[index])
	tool.index()
	tool.generate_normals()
	_meshes[key] = tool.commit()
	return _meshes[key]
