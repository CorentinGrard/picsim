class_name GliderPictures
extends Node
## Takes pictures of gliders, one after another, and remembers them.

## Seen a little from above and from the front, or from straight `above`.
var _view := SubViewport.new()
var _model := GliderModel.new()
var _camera := Camera3D.new()
var _flight := GliderFlight.new()
var _wanted: Array[Dictionary] = []
var _kept := {}
var _busy := false


func _ready() -> void:
	_view.transparent_bg = true
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	light(_view)
	_view.add_child(_model)
	_view.add_child(_camera)
	add_child(_view)


## Lights a small world of its own like a day in the open.
static func light(view: SubViewport) -> void:
	view.own_world_3d = true
	view.msaa_3d = Viewport.MSAA_4X
	var world := WorldEnvironment.new()
	var environment := Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = Color(0, 0, 0, 0)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.66, 0.74, 0.86)
	environment.ambient_light_energy = 0.85
	world.environment = environment
	view.add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48, 40, 0)
	# White paint in it must stay darker than pure white, or it loses its shape.
	sun.light_energy = 0.72
	sun.shadow_enabled = true
	sun.shadow_bias = 0.05
	sun.shadow_normal_bias = 2.5
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	sun.directional_shadow_max_distance = 100.0
	view.add_child(sun)


## Puts the picture of a glider there, as soon as it is taken. `size` is in pixels of the screen.
func show_in(place: TextureRect, id: String, size: Vector2i, above := false) -> void:
	size = size.max(Vector2i(8, 8))
	var name_of_it := "%s %s %s" % [id, size, above]
	place.set_meta("wanted", name_of_it)
	if _kept.has(name_of_it):
		place.texture = _kept[name_of_it]
		return
	place.texture = null
	_wanted.append({name = name_of_it, id = id, size = size, above = above, place = place})
	if not _busy:
		_take()


func _take() -> void:
	_busy = true
	# A page asks just before it is shown.
	await get_tree().process_frame
	while not _wanted.is_empty() and is_inside_tree():
		var next: Dictionary = _wanted.pop_front()
		if not is_instance_valid(next.place) or next.place.get_meta("wanted", "") != next.name:
			continue
		if not next.place.is_visible_in_tree():
			next.place.remove_meta("wanted")
			continue
		if not _kept.has(next.name):
			_flight.choose(next.id, 0.0, 0.0)
			_model.small = true
			_model.build(_flight, false)
			_view.size = next.size
			aim(_camera, _flight, float(next.size.x) / next.size.y, next.above)
			_model.rotation.y = 0.0 if next.above else deg_to_rad(208.0)
			_view.render_target_update_mode = SubViewport.UPDATE_ONCE
			await RenderingServer.frame_post_draw
			var taken := _view.get_texture().get_image()
			if taken == null:
				# Without a display there is nothing to see.
				continue
			taken.generate_mipmaps()
			_kept[next.name] = ImageTexture.create_from_image(taken)
		if is_instance_valid(next.place) and next.place.get_meta("wanted", "") == next.name:
			next.place.texture = _kept[next.name]
	_busy = false


## Places a camera so that all of the glider is seen, in a picture so many times wider than high.
static func aim(camera: Camera3D, flight: GliderFlight, shape: float, above := false) -> void:
	var span: float = 2.0 * flight.wing_shape()[-1].x
	if above:
		camera.projection = Camera3D.PROJECTION_ORTHOGONAL
		camera.keep_aspect = Camera3D.KEEP_WIDTH
		camera.size = span * 1.02
		camera.look_at_from_position(Vector3(0, 30, 0), Vector3.ZERO, Vector3.FORWARD)
		return
	camera.projection = Camera3D.PROJECTION_PERSPECTIVE
	camera.keep_aspect = Camera3D.KEEP_WIDTH
	camera.fov = 24.0
	var away := span * 0.52 / tan(deg_to_rad(12.0))
	# Nothing is nearer, and depth is finer this way: the frame of the canopy lies only millimetres below the skin.
	camera.near = away * 0.3
	camera.far = away * 2.0
	camera.look_at_from_position(Vector3(0, 0.24, 1.0).normalized() * away, Vector3(0, 0.2, 0))
