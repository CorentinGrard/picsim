class_name Solids
## Simple shapes for things that are seen from outside only.


## A skin over sections, each a ring of as many points. Closed at both ends if `closed`. `paint` gives the colour of a
## point. The rings turn clockwise seen from behind the last one.
static func loft(rings: Array[PackedVector3Array], paint: Callable, closed := true) -> ArrayMesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var around := rings[0].size()
	for ring in rings:
		for point in ring:
			tool.set_color(paint.call(point))
			tool.add_vertex(point)
	for i in rings.size() - 1:
		for a in around:
			var here := i * around + a
			var beside := i * around + (a + 1) % around
			for corner: int in [here, beside, here + around, beside, beside + around, here + around]:
				tool.add_index(corner)
	if closed:
		for end: int in [0, rings.size() - 1]:
			var from := end * around
			for a in range(1, around - 1):
				var corners := [from, from + a, from + a + 1]
				if end == 0:
					corners.reverse()
				for corner: int in corners:
					tool.add_index(corner)
	tool.generate_normals()
	return tool.commit()


## A ring around a point, across the z axis: `wide` and `high` are halves. It is rounder with a `power` of 2.
static func ring(middle: Vector3, wide: float, high: float, power := 2.0, points := 20) -> PackedVector3Array:
	var all := PackedVector3Array()
	for i in points:
		var angle := -TAU * i / points
		var x := cos(angle)
		var y := sin(angle)
		all.append(middle + Vector3(signf(x) * pow(absf(x), 2.0 / power) * wide, signf(y) * pow(absf(y), 2.0 / power) * high, 0))
	return all


## Section of a wing: its front at `front`, `chord` long towards the rear, and `up` the way its thickness goes.
static func foil(front: Vector3, chord: float, thick: float, up := Vector3.UP) -> PackedVector3Array:
	var all := PackedVector3Array()
	const ALONG: Array[float] = [1.0, 0.7, 0.4, 0.2, 0.08, 0.02, 0.0]
	for side: float in [1.0, -1.0]:
		var order := ALONG.duplicate()
		if side < 0.0:
			order.reverse()
			order = order.slice(1)
		for x: float in order:
			# The usual thickness of a wing section.
			var y := 5.0 * thick * (0.2969 * sqrt(x) - 0.1260 * x - 0.3516 * x * x + 0.2843 * x * x * x - 0.1015 * x * x * x * x)
			all.append(front + Vector3(0, 0, x * chord) + up * (y * chord * side * (1.0 if side > 0.0 else 0.6)))
	return all


## Adds a shape to a node, lit like the glider.
static func add(parent: Node3D, mesh: Mesh, material: Material, at := Transform3D.IDENTITY) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = material
	part.transform = at
	part.layers = 2
	parent.add_child(part)
	return part


static func paint(roughness := 0.35) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.vertex_color_use_as_albedo = true
	material.vertex_color_is_srgb = true
	material.roughness = roughness
	return material


static func plain(colour: Color, roughness := 0.6) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	material.roughness = roughness
	return material


static func box(size: Vector3) -> BoxMesh:
	var mesh := BoxMesh.new()
	mesh.size = size
	return mesh


static func drum(radius: float, length: float) -> CylinderMesh:
	var mesh := CylinderMesh.new()
	mesh.top_radius = radius
	mesh.bottom_radius = radius
	mesh.height = length
	mesh.radial_segments = 24
	mesh.rings = 1
	return mesh
