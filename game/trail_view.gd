class_name TrailView
extends MeshInstance3D
## Draws the path of a flight that is shown again.

## Climb that has the full colour, m/s.
const STRONG := 3.0

var _material := ShaderMaterial.new()


func _ready() -> void:
	_material.shader = preload("res://trail.gdshader")
	material_override = _material
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	visible = false


## `trail` is what `GliderFlight.trail` says.
func build(trail: Dictionary) -> void:
	var points: PackedVector3Array = trail.points
	visible = points.size() > 1
	if not visible:
		return
	var corners := PackedVector3Array()
	var along := PackedVector3Array()
	var times := PackedVector2Array()
	var colours := PackedColorArray()
	for i in points.size():
		var way := (points[mini(i + 1, points.size() - 1)] - points[maxi(i - 1, 0)]).normalized()
		# Averaged, or each gust would show.
		var climb := 0.0
		var from := maxi(i - 4, 0)
		var to := mini(i + 5, points.size())
		for j in range(from, to):
			climb += trail.climbs[j]
		climb /= (to - from) * STRONG
		var calm := Color(0.95, 0.95, 0.88)
		var colour := calm.lerp(Color(1.0, 0.16, 0.03) if climb > 0.0 else Color(0.05, 0.25, 1.0), smoothstep(0.0, 1.0, absf(climb)))
		for side: float in [-1.0, 1.0]:
			corners.append(points[i])
			along.append(way if way != Vector3.ZERO else Vector3.FORWARD)
			times.append(Vector2(i, side))
			colours.append(colour)
	var parts := []
	parts.resize(Mesh.ARRAY_MAX)
	parts[Mesh.ARRAY_VERTEX] = corners
	parts[Mesh.ARRAY_NORMAL] = along
	parts[Mesh.ARRAY_TEX_UV] = times
	parts[Mesh.ARRAY_COLOR] = colours
	var new_mesh := ArrayMesh.new()
	new_mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLE_STRIP, parts)
	mesh = new_mesh


func update(flight: GliderFlight, terrain: Terrain, camera: Camera3D) -> void:
	if not visible:
		return
	global_transform = flight.trail_place(terrain)
	_material.set_shader_parameter("now", flight.replay_time())
	_material.set_shader_parameter("line", 2.0 * tan(deg_to_rad(camera.fov) / 2.0) / 700.0)
