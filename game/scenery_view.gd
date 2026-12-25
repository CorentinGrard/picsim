class_name SceneryView
extends Scenery
## Trees, buildings and power lines around the camera. This gives them their shapes and their looks;
## where they stand comes from the survey (see scenery.rs and tools/terrain/scenery.py).

const CLUMPS := 9
const CARDS := 7
const LEAF_PICTURE := 256

var _looks: Array[ShaderMaterial] = []


func _ready() -> void:
	var random := RandomNumberGenerator.new()
	random.seed = 7
	var leafy_look := _material(preload("res://tree_leafy.gdshader"))
	leafy_look.set_shader_parameter("leaves", _leaves(random))
	leafy_look.set_shader_parameter("needles", _needles(random))
	leafy = _leafy_tree(random, leafy_look)
	var simple_look := _material(preload("res://tree_simple.gdshader"))
	var grain := _grain()
	simple_look.set_shader_parameter("grain", grain)
	simple = _simple_tree(simple_look)
	shading = _shading_tree(grain)
	building_material = _material(preload("res://building.gdshader"))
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
	material.set_shader_parameter("trees_to", trees_to)
	_looks.append(material)
	return material


static func _simple_tree(material: Material) -> Mesh:
	const SIDES := 9
	const RINGS: Array[float] = [-0.75, -0.2, 0.35, 0.78]
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_material(material)
	var points: Array[Vector3] = [Vector3.DOWN]
	for ring in RINGS.size():
		for side in SIDES:
			var turn := TAU * (side + 0.5 * (ring % 2)) / SIDES
			var out := sqrt(1.0 - RINGS[ring] * RINGS[ring])
			points.append(Vector3(cos(turn) * out, RINGS[ring], sin(turn) * out))
	points.append(Vector3.UP)
	for p in points:
		tool.set_normal(p)
		tool.add_vertex(p)
	var last := points.size() - 1
	for side in SIDES:
		var next := (side + 1) % SIDES
		_add(tool, points, [0, 1 + side, 1 + next])
		_add(tool, points, [last, last - SIDES + side, last - SIDES + next])
		for ring in RINGS.size() - 1:
			var a := 1 + ring * SIDES
			var b := a + SIDES
			# Every other ring is turned by half a side.
			if ring % 2 == 0:
				_add(tool, points, [a + side, a + next, b + side])
				_add(tool, points, [a + next, b + side, b + next])
			else:
				_add(tool, points, [a + side, b + side, b + next])
				_add(tool, points, [a + side, a + next, b + next])
	return tool.commit()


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


## Pictures of leaves spread over the clumps of a crown, facing every way, on a trunk.
static func _leafy_tree(random: RandomNumberGenerator, material: Material) -> Mesh:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	tool.set_material(material)
	for clump in CLUMPS:
		var centre := _spiral(clump, CLUMPS) * Vector3(0.58, 0.62, 0.58) * random.randf_range(0.8, 1.1)
		var radius := random.randf_range(0.34, 0.46)
		for i in CARDS:
			var direction := (_spiral(i, CARDS) + centre * 0.9).normalized()
			var middle := centre + direction * radius * random.randf_range(0.6, 1.0)
			var facing := (direction + Vector3(random.randfn(), random.randfn(), random.randfn()) * 0.4).normalized()
			var side := facing.cross(Vector3.UP if absf(facing.y) < 0.9 else Vector3.RIGHT).normalized()
			var angle := random.randf() * TAU
			var u := side.rotated(facing, angle) * random.randf_range(0.26, 0.38)
			var v := facing.cross(u)
			# Darker inside the crown and below.
			var shade := clampf(0.25 + 0.5 * middle.length() + 0.3 * middle.y, 0.3, 1.0)
			var normal := (direction * 0.6 + middle.normalized()).normalized() * Vector3(1.0, 0.45, 1.0)
			for corner: Vector2 in [Vector2(0, 0), Vector2(1, 0), Vector2(1, 1), Vector2(0, 0), Vector2(1, 1), Vector2(0, 1)]:
				var p := middle + u * (corner.x * 2.0 - 1.0) + v * (corner.y * 2.0 - 1.0)
				tool.set_uv(corner)
				tool.set_uv2(Vector2(0.0, shade))
				tool.set_normal(normal)
				tool.add_vertex(p)
	const SIDES := 5
	for side in SIDES:
		var a := Vector3(cos(TAU * side / SIDES), 0, sin(TAU * side / SIDES))
		var b := Vector3(cos(TAU * (side + 1) / SIDES), 0, sin(TAU * (side + 1) / SIDES))
		var low := Vector3(0, -0.08, 0)
		var high := Vector3(0, 0.6, 0)
		for p: Vector3 in [low + a * 0.07, low + b * 0.07, high + b * 0.03, low + a * 0.07, high + b * 0.03, high + a * 0.03]:
			tool.set_uv2(Vector2(1.0, 1.0))
			tool.set_uv(Vector2.ZERO)
			tool.set_normal((a + b).normalized())
			tool.add_vertex(p)
	return tool.commit()


## Point `i` of `count` spread evenly over a ball (Fibonacci's spiral).
static func _spiral(i: int, count: int) -> Vector3:
	var y := 1.0 - 2.0 * (i + 0.5) / count
	var turn := i * 2.39996
	var out := sqrt(1.0 - y * y)
	return Vector3(cos(turn) * out, y, sin(turn) * out)


## A clump of leaves on nothing. Red is brightness.
static func _leaves(random: RandomNumberGenerator) -> Texture2D:
	var image := Image.create(LEAF_PICTURE, LEAF_PICTURE, false, Image.FORMAT_RGBA8)
	image.fill(Color(0.45, 0.45, 0.45, 0.0))
	# Without gaps in the middle, or the sky would sparkle through.
	for y in LEAF_PICTURE:
		for x in LEAF_PICTURE:
			var out := Vector2(x, y).distance_to(Vector2(0.5, 0.5) * LEAF_PICTURE) / LEAF_PICTURE
			if out < 0.33:
				image.set_pixel(x, y, Color(0.32, 0.32, 0.32, 1.0))
	for i in 520:
		var out := sqrt(random.randf()) * 0.43 * LEAF_PICTURE
		var turn := random.randf() * TAU
		var middle := Vector2(0.5, 0.5) * LEAF_PICTURE + Vector2(cos(turn), sin(turn)) * out
		var along := Vector2.from_angle(random.randf() * TAU)
		var length := random.randf_range(6.0, 11.0)
		var width := length * random.randf_range(0.35, 0.5)
		var bright := random.randf_range(0.3, 0.75)
		var r := int(length) + 1
		for y in range(-r, r + 1):
			for x in range(-r, r + 1):
				var p := Vector2(x, y)
				if pow(p.dot(along) / length, 2) + pow(p.dot(along.orthogonal()) / width, 2) < 1.0:
					var at := Vector2i(middle) + Vector2i(x, y)
					if at.x >= 0 and at.y >= 0 and at.x < LEAF_PICTURE and at.y < LEAF_PICTURE:
						image.set_pixelv(at, Color(bright, bright, bright, 1.0))
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)


## Tufts of needles on nothing, each spreading from the end of a twig.
static func _needles(random: RandomNumberGenerator) -> Texture2D:
	var image := Image.create(LEAF_PICTURE, LEAF_PICTURE, false, Image.FORMAT_RGBA8)
	image.fill(Color(0.4, 0.4, 0.4, 0.0))
	for tuft in 95:
		# The first ones are the darkest, and further in.
		var late := tuft / 95.0
		var turn := random.randf() * TAU
		var middle := Vector2(0.5, 0.5) * LEAF_PICTURE + Vector2.from_angle(turn) * sqrt(random.randf()) * 0.36 * LEAF_PICTURE
		var twig := Vector2.from_angle(turn + random.randf_range(-0.7, 0.7))
		for needle in 26:
			var way := twig.rotated(random.randfn() * 0.75)
			var length := random.randf_range(14.0, 30.0)
			var bright := lerpf(0.22, 0.62, late) * random.randf_range(0.8, 1.25)
			for i in int(length * 1.5):
				var at := Vector2i(middle + way * i / 1.5)
				for next: Vector2i in [Vector2i.ZERO, Vector2i.RIGHT, Vector2i.DOWN]:
					var p := at + next
					if p.x >= 0 and p.y >= 0 and p.x < LEAF_PICTURE and p.y < LEAF_PICTURE:
						image.set_pixelv(p, Color(bright, bright, bright, 1.0))
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)


static func _grain() -> Texture2D:
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_CELLULAR
	noise.frequency = 0.09
	noise.fractal_octaves = 3
	var image := noise.get_seamless_image(128, 128)
	image.generate_mipmaps()
	return ImageTexture.create_from_image(image)
