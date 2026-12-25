class_name TerrainView
extends Terrain
## The ground. What it is made of comes from the survey and the aerial images (see terrain.rs); this gives grass its
## shape.

const BLADES := 11


func _init() -> void:
	tuft = _tuft()
	grass_look = ShaderMaterial.new()
	grass_look.shader = preload("res://grass.gdshader")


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
