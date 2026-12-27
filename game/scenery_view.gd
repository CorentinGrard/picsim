class_name SceneryView
extends Scenery
## Trees, buildings and power lines around the camera. This gives them their shapes and their looks;
## where they stand comes from the survey (see scenery.rs and tools/terrain/scenery.py).

## Slices of the scanned trees seen from the south, from the east and from above, as in tools/trees/trees.py, and what is
## left empty around each on its picture.
const SLICES: Array[int] = [5, 5, 6]
const SLICE_EDGE := 8.0 / 512.0

var _looks: Array[ShaderMaterial] = []


func _ready() -> void:
	var leafy_look := _material(preload("res://tree_leafy.gdshader"))
	leafy_look.set_shader_parameter("slices", preload("res://trees/slices.webp"))
	leafy_look.set_shader_parameter("shapes", preload("res://trees/slice_shapes.webp"))
	leafy = _sliced_tree(leafy_look)
	var photo_look := _material(preload("res://tree_photo.gdshader"))
	photo_look.set_shader_parameter("colours", preload("res://trees/colours.webp"))
	photo_look.set_shader_parameter("shapes", preload("res://trees/shapes.webp"))
	photo = _photo_tree(photo_look)
	var grain := _grain()
	shading = _shading_tree(grain)
	canopy_material = _material(preload("res://canopy.gdshader"))
	canopy_material.set_shader_parameter("grain", grain)
	var building_look := _material(preload("res://building.gdshader"))
	building_look.set_shader_parameter("grain", grain)
	building_material = building_look
	cable_material = _material(preload("res://cable.gdshader"))


## Changes how far trees and buildings cast shadows, metres. 0 for the glider only.
func show_shadows_to(distance: float, sun: DirectionalLight3D) -> void:
	shadows_to = distance
	# That of the glider needs no more than this.
	sun.directional_shadow_max_distance = maxf(distance, 250.0)
	RenderingServer.global_shader_parameter_set("shadows_to", sun.directional_shadow_max_distance)
	var far := distance > 0.0
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS if far else DirectionalLight3D.SHADOW_PARALLEL_2_SPLITS
	sun.directional_shadow_split_1 = 0.05 if far else 0.1
	sun.directional_shadow_split_2 = 0.15
	sun.directional_shadow_split_3 = 0.4
	RenderingServer.directional_shadow_atlas_set_size(4096 if far else 2048, true)


## Changes how far trees are drawn, metres.
func show_trees_to(distance: float) -> void:
	trees_to = distance
	buildings_to = maxf(3500.0, distance)
	for look: ShaderMaterial in _looks:
		look.set_shader_parameter("trees_to", distance)


func _material(shader: Shader) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = shader
	material.set_shader_parameter("leaves_to", leaves_to)
	material.set_shader_parameter("woods_from", woods_from)
	material.set_shader_parameter("trees_to", trees_to)
	_looks.append(material)
	return material


## Two triangles, which the shader turns towards the camera.
static func _photo_tree(material: Material) -> Mesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(-1, -1, 0), Vector3(-1, 1, 0), Vector3(1, 1, 0), Vector3(1, -1, 0)])
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2, 0, 2, 3])
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh.surface_set_material(0, material)
	return mesh


## Few triangles, as there are many trees and each is drawn several times. A little smaller than the leaves, so that
## those on the outside are in the sun.
static func _shading_tree(grain: Texture2D) -> Mesh:
	const SIDES := 6
	var material := ShaderMaterial.new()
	material.shader = preload("res://tree_shading.gdshader")
	material.set_shader_parameter("grain", grain)
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_material(material)
	var points: Array[Vector3] = [Vector3.DOWN]
	for height: float in [-0.5, 0.5]:
		for side in SIDES:
			points.append(Vector3(cos(TAU * side / SIDES), height, sin(TAU * side / SIDES)))
	points.append(Vector3.UP)
	for p in points:
		tool.set_normal(p.normalized())
		tool.add_vertex(p * 0.98)
	for side in SIDES:
		var a := 1 + side
		var b := 1 + (side + 1) % SIDES
		_add(tool, points, [0, a, b])
		_add(tool, points, [13, a + SIDES, b + SIDES])
		_add(tool, points, [a, b, a + SIDES])
		_add(tool, points, [b, a + SIDES, b + SIDES])
	return tool.commit()


## Adds a triangle of a ball so that it shows from outside: clockwise.
static func _add(tool: SurfaceTool, points: Array[Vector3], corners: Array) -> void:
	var a: Vector3 = points[corners[0]]
	var b: Vector3 = points[corners[1]]
	var c: Vector3 = points[corners[2]]
	if (c - a).cross(b - a).dot(a + b + c) < 0.0:
		corners = [corners[0], corners[2], corners[1]]
	for i in corners:
		tool.add_index(i)


## A card for each slice, where it was in a tree of radius 1 and height 1.
static func _sliced_tree(material: Material) -> Mesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_material(material)
	var card := 0
	for way in 3:
		var right: Vector3 = [Vector3.RIGHT, Vector3.FORWARD, Vector3.RIGHT][way]
		var up: Vector3 = [Vector3.UP * 0.5, Vector3.UP * 0.5, Vector3.FORWARD][way]
		var towards: Vector3 = [Vector3.BACK, Vector3.RIGHT, Vector3.UP * 0.5][way]
		for slice in SLICES[way]:
			var middle := Vector3.UP * 0.5 + towards * (2.0 * (slice + 0.5) / SLICES[way] - 1.0)
			var first := card * 4
			for corner: Vector2 in [Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 1)]:
				var on := corner * (1.0 - 2.0 * SLICE_EDGE) + Vector2.ONE * SLICE_EDGE
				tool.set_uv(Vector2((card % 8 + on.x) / 8.0, (card / 8 + on.y) / 2.0))
				tool.set_normal(towards.normalized())
				tool.set_tangent(Plane(right, 1.0))
				tool.add_vertex(middle + right * (corner.x * 2.0 - 1.0) + up * (1.0 - corner.y * 2.0))
			for i: int in [0, 1, 2, 0, 2, 3]:
				tool.add_index(first + i)
			card += 1
	return tool.commit()


static func _grain() -> Texture2D:
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_CELLULAR
	noise.frequency = 0.09
	noise.fractal_octaves = 3
	var image := noise.get_seamless_image(128, 128)
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)
