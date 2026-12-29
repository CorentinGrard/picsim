class_name TerrainView
extends Terrain
## The ground. What it is made of comes from the survey and the aerial images (see terrain.rs); this gives grass and vines
## their shapes.

const BLADES := 11


func _init() -> void:
	tuft = _tuft()
	grass_look = ShaderMaterial.new()
	grass_look.shader = preload("res://grass.gdshader")
	vine = _vine()
	vine_look = ShaderMaterial.new()
	vine_look.shader = preload("res://vines.gdshader")
	vine_look.set_shader_parameter("leaves", preload("res://vines/row.webp"))


func _ready() -> void:
	close_look.set_shader_parameter("waves", _waves())


## Slopes of small waves on water, which repeat without a seam.
static func _waves() -> Texture2D:
	var noise := FastNoiseLite.new()
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = 0.03
	noise.fractal_octaves = 3
	var image := noise.get_seamless_image(256, 256)
	image.convert(Image.FORMAT_RGBA8)
	image.bump_map_to_normal_map(4.0)
	image.generate_mipmaps(true)
	return ImageTexture.create_from_image(image)


## Blades that lean away from the middle, 1 high and 1 wide on each side. UV.y is how far up a point is.
static func _tuft() -> Mesh:
	var random := RandomNumberGenerator.new()
	random.seed = 11
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for blade in BLADES:
		var way := Vector3.RIGHT.rotated(Vector3.UP, TAU * (blade + random.randf()) / BLADES)
		var side := way.cross(Vector3.UP) * random.randf_range(0.014, 0.026)
		var foot := way * random.randf_range(0.0, 0.9)
		var tall := random.randf_range(0.45, 1.0)
		var lean := random.randf_range(0.25, 1.1)
		var middle := foot + way * lean * 0.35 + Vector3.UP * tall * 0.6
		var tip := foot + way * lean + Vector3.UP * tall
		var points: Array[Vector3] = [foot - side, foot + side, middle + side * 0.7, middle - side * 0.7, tip]
		for i: int in [0, 1, 2, 0, 2, 3, 3, 2, 4]:
			tool.set_color(Color((blade + 0.5) / BLADES, 0, 0))
			tool.set_uv(Vector2(0, points[i].y))
			tool.set_normal(way)
			tool.add_vertex(points[i])
	tool.index()
	return tool.commit()


## A piece of a row, on sheets that show the picture of tools/vines.py: 1 long along x, and in metres upwards and to its
## sides. Two sheets stand along the row, one lies on top, and two stand across it for whoever looks along the row.
static func _vine() -> Mesh:
	const HIGH := 1.75
	const LONG := 2.0
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	var sheet := func(corner: Vector3, along: Vector3, up: Vector3, normal: Vector3, from: Rect2) -> void:
		for i: int in [0, 1, 2, 0, 2, 3]:
			var u := 0.0 if i in [0, 3] else 1.0
			var v := 0.0 if i < 2 else 1.0
			tool.set_uv(Vector2(from.position.x + u * from.size.x, from.end.y - v * from.size.y))
			tool.set_normal(normal.normalized())
			tool.add_vertex(corner + along * u + up * v)
	for side: float in [-1.0, 1.0]:
		# They lean a little outwards. The other side of a row shows another part of the picture.
		sheet.call(Vector3(-0.5, 0, side * 0.08), Vector3.RIGHT, Vector3(0, HIGH, side * 0.10), Vector3(0, 0.7, side), Rect2(0.25 + 0.25 * side, 0, side, 1))
	for end: float in [-0.25, 0.25]:
		sheet.call(Vector3(end, 0, -0.3), Vector3(0, 0, 0.6), Vector3(0, HIGH, 0), Vector3(signf(end) * 0.5, 1, 0), Rect2(0.5 + end, 0, 0.6 / LONG, 1))
	# Only leaves, no wood.
	sheet.call(Vector3(-0.5, 1.2, 0.3), Vector3.RIGHT, Vector3(0, 0, -0.6), Vector3.UP, Rect2(0, 0.25, 1, 0.6 / HIGH))
	tool.index()
	return tool.commit()
