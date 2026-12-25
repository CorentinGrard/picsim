class_name WindView
extends MultiMeshInstance3D
## Shows the wind as threads that flow with it: red where the air rises, blue where it sinks.

var _threads := WindThreads.new()
var _material := ShaderMaterial.new()
var _shown := false


func _ready() -> void:
	visible = false
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_material.shader = preload("res://threads.gdshader")
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.mesh = _ribbon(WindThreads.POINTS + 1)
	multimesh.instance_count = WindThreads.COUNT
	for i in WindThreads.COUNT:
		multimesh.set_instance_transform(i, Transform3D.IDENTITY)
	material_override = _material
	# The shader moves them all over the place.
	custom_aabb = AABB(Vector3.ONE * -1e5, Vector3.ONE * 2e5)


## A flat band, of which the shader sets the shape: `x` counts the points from the moving end, `y` is the side.
static func _ribbon(points: int) -> ArrayMesh:
	var corners := PackedVector3Array()
	for i in points:
		corners.append_array([Vector3(i, -1, 0), Vector3(i, 1, 0)])
	var parts := []
	parts.resize(Mesh.ARRAY_MAX)
	parts[Mesh.ARRAY_VERTEX] = corners
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLE_STRIP, parts)
	return mesh


## The threads flow even while the flight is paused, to leave time to look at them.
func update(flight: GliderFlight, terrain: Terrain, camera: Camera3D, delta: float) -> void:
	if not visible:
		if _shown:
			_threads.stop(flight)
			_shown = false
		return
	_shown = true
	var now := _threads.update(flight, terrain, delta)
	multimesh.visible_instance_count = 0 if now.is_empty() else -1
	if now.is_empty():
		return
	global_transform = now.place
	for key: String in ["heads", "trails", "latest", "age"]:
		_material.set_shader_parameter(key, now[key])
	# Threads far away stay as wide as a line on the screen.
	var high := 2.0 * tan(deg_to_rad(camera.fov) / 2.0)
	_material.set_shader_parameter("line", high / 900.0)
