class_name LaunchView
extends Node3D
## Draws what pulls the glider off the ground: the cable, the winch and the aeroplane.

const POINTS := 24
## Colour and thickness of the cable of a winch, and of the rope behind an aeroplane, metres.
const CABLE := [Color(0.09, 0.10, 0.11), 0.005]
const ROPE := [Color(0.85, 0.72, 0.25), 0.012]

var _rope := MeshInstance3D.new()
var _material := ShaderMaterial.new()
var _tug: Node3D
var _winch: Node3D


func _ready() -> void:
	_material.shader = preload("res://rope.gdshader")
	_rope.mesh = WindView._ribbon(POINTS)
	_rope.material_override = _material
	_rope.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	# The shader moves it all over the place.
	_rope.custom_aabb = AABB(Vector3.ONE * -1e5, Vector3.ONE * 2e5)
	add_child(_rope)


func update(flight: GliderFlight, terrain: Terrain, camera: Camera3D, delta: float) -> void:
	var points := flight.cable(terrain)
	var tug: Variant = flight.tug(terrain)
	var winch: Variant = flight.winch(terrain)
	_rope.visible = points.size() > 1
	if _rope.visible:
		_material.set_shader_parameter("count", mini(points.size(), POINTS))
		points.resize(POINTS)
		_material.set_shader_parameter("points", points)
		var kind := CABLE if tug == null else ROPE
		_material.set_shader_parameter("colour", kind[0])
		_material.set_shader_parameter("thick", kind[1])
		_material.set_shader_parameter("line", 2.0 * tan(deg_to_rad(camera.fov) / 2.0) / 900.0)
	# Built the first time that one is seen.
	if tug != null and _tug == null:
		_tug = TugModel.new()
		add_child(_tug)
	if winch != null and _winch == null:
		_winch = WinchModel.new()
		add_child(_winch)
	if _tug:
		_tug.visible = tug != null
		if tug != null:
			_tug.global_transform = tug
			_tug.turn(delta)
	if _winch:
		_winch.visible = winch != null
		if winch != null:
			_winch.global_transform = winch
