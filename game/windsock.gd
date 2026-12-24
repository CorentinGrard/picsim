class_name Windsock
extends Node3D
## Shows the simulated wind beside the runway. Its place beside the strip is made up.

const POLE := 6.0
const LENGTH := 2.4
const RINGS := 5

var place: PackedFloat64Array
var _sock := Node3D.new()
var _parts: Array[Node3D] = []


func _ready() -> void:
	var pole := MeshInstance3D.new()
	var shape := CylinderMesh.new()
	shape.top_radius = 0.04
	shape.bottom_radius = 0.06
	shape.height = POLE
	pole.mesh = shape
	pole.position.y = POLE / 2
	pole.material_override = _paint(Color(0.85, 0.85, 0.85))
	add_child(pole)
	_sock.position.y = POLE
	add_child(_sock)
	# Each part hangs from the one before, so that a weak wind only lifts the first ones.
	var parent := _sock
	for i in RINGS:
		var joint := Node3D.new()
		joint.position.z = LENGTH / RINGS if i > 0 else 0.0
		parent.add_child(joint)
		var part := MeshInstance3D.new()
		var cone := CylinderMesh.new()
		cone.bottom_radius = 0.30 - 0.035 * i
		cone.top_radius = 0.30 - 0.035 * (i + 1)
		cone.height = LENGTH / RINGS
		cone.cap_top = false
		cone.cap_bottom = false
		part.mesh = cone
		part.rotation.x = PI / 2
		part.position.z = LENGTH / RINGS / 2
		part.material_override = _paint(Color(0.85, 0.2, 0.05) if i % 2 == 0 else Color(0.9, 0.9, 0.9))
		joint.add_child(part)
		_parts.append(joint)
		parent = joint


## `wind` holds a speed in km/h and where it comes from, or nothing when that is not known.
func update(terrain: Terrain, wind: PackedFloat64Array, delta: float) -> void:
	global_position = terrain.position_at(place[0], place[1], place[2])
	if wind.is_empty():
		return
	var smooth := 1.0 - exp(-delta / 0.6)
	# The open end faces the wind; +z is where the wind goes.
	_sock.rotation.y = lerp_angle(_sock.rotation.y, PI - deg_to_rad(wind[1]), smooth)
	# Standard windsocks are straight at about 28 km/h (15 knots).
	var lifted := clampf(wind[0] / 28.0, 0.0, 1.0)
	for i in _parts.size():
		var hang := clampf(1.0 - lifted * _parts.size() + i, 0.0, 1.0)
		var angle := deg_to_rad(80.0) * hang
		_parts[i].set_meta("angle", angle)
		var before: float = _parts[i - 1].get_meta("angle") if i > 0 else 0.0
		_parts[i].rotation.x = lerp_angle(_parts[i].rotation.x, angle - before, smooth)


static func _paint(color: Color) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = color
	material.roughness = 1.0
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return material
