class_name AirView
extends MultiMeshInstance3D
## Shows the air around the glider: red arrows rise, blue ones sink.

const REFRESH := 0.5

var _age := INF


func _ready() -> void:
	visible = false
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	var arrow := CylinderMesh.new()
	arrow.top_radius = 0.0
	arrow.bottom_radius = 0.5
	arrow.height = 1.0
	arrow.radial_segments = 6
	arrow.rings = 1
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.vertex_color_use_as_albedo = true
	material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	# Arrows close to the eye would hide everything else.
	material.distance_fade_mode = BaseMaterial3D.DISTANCE_FADE_PIXEL_ALPHA
	material.distance_fade_min_distance = 80.0
	material.distance_fade_max_distance = 300.0
	arrow.material = material
	multimesh = MultiMesh.new()
	multimesh.transform_format = MultiMesh.TRANSFORM_3D
	multimesh.use_colors = true
	multimesh.mesh = arrow


func update(flight: GliderFlight, terrain: Terrain, delta: float) -> void:
	if not visible:
		_age = INF
		return
	_age += delta
	if _age > REFRESH:
		_age = 0.0
		var arrows := flight.air_arrows()
		multimesh.instance_count = arrows.size() / 16
		if not arrows.is_empty():
			multimesh.buffer = arrows
	global_transform = flight.air_frame(terrain)
