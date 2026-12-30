extends Node
## Flies a fixed path and prints one line of measurements per stage.
##
## Options:
##   --headset=2064x2208     also draw both eyes of a headset, each at this size
##   --screenshots=<folder>  save a picture at the end of each stage
##   --step=1|2, --error=<pixels>  try other terrain settings
##   --over=<lat>,<lon>      start there instead, for example west of a village

const PIC := [43.7796, 3.8096]  # Pic Saint-Loup
## Name, seconds, metres above ground, metres per second, degrees turned per second.
const STAGES := [
	["glider along the ridge", 12.0, 80.0, 40.0, 0.0],
	["fast and low, 1500 km/h", 12.0, 250.0, 420.0, 0.0],
	["looking around at 1500 m", 8.0, 1500.0, 30.0, 45.0],
]
const EYE_FOV := 95.0
const LOAD_TIMEOUT := 40.0

var main: Node3D
var views: Array[RID] = []
var eyes: Array[Camera3D] = []
var screenshots := ""


func _ready() -> void:
	process_priority = 1  # after main, so the eyes follow this frame's camera
	main.camera.controlled = false
	DisplayServer.window_set_vsync_mode(Settings.without_waiting())
	screenshots = main.option("--screenshots=", "")
	main.terrain.max_error = float(main.option("--error=", str(main.terrain.max_error)))
	var step := int(main.option("--step=", str(main.terrain.mesh_step)))
	if step != main.terrain.mesh_step:
		main.terrain.mesh_step = step
		main.terrain.open(main.land.paths, main.start.lat, main.start.lon, main.land.runways)
	var headset: String = main.option("--headset=", "")
	if headset != "":
		_add_eyes(Vector2i(int(headset.get_slice("x", 0)), int(headset.get_slice("x", 1))))
	else:
		views.append(get_viewport().get_viewport_rid())
	for view in views:
		RenderingServer.viewport_set_measure_render_time(view, true)
	_run()


func _add_eyes(size: Vector2i) -> void:
	get_viewport().disable_3d = true
	for i in 2:
		var view := SubViewport.new()
		view.size = size
		view.msaa_3d = Viewport.MSAA_2X
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		var eye := Camera3D.new()
		eye.fov = EYE_FOV
		eye.near = main.camera.near
		eye.far = main.camera.far
		view.add_child(eye)
		add_child(view)
		eyes.append(eye)
		views.append(view.get_viewport_rid())
	main.pixels_per_radian = size.y / (2.0 * tan(deg_to_rad(EYE_FOV) / 2.0))


func _process(_delta: float) -> void:
	for i in eyes.size():
		eyes[i].global_transform = main.camera.global_transform.translated_local(Vector3(0.064 * i - 0.032, 0, 0))


func _run() -> void:
	while not main.placed:
		await get_tree().process_frame
	# The desktop may enlarge the window just after it opens.
	await get_tree().create_timer(1.5).timeout
	print("GPU %s, %s" % [RenderingServer.get_video_adapter_name(), "two eyes of %s" % eyes[0].get_viewport().size if eyes else "one view of %s" % get_viewport().size])
	for stage in STAGES:
		await _fly(stage)
	get_tree().quit()


func _fly(stage: Array) -> void:
	var camera: Camera3D = main.camera
	var terrain: Terrain = main.terrain
	# Start 1.5 km west of the summit, heading east along the ridge.
	var place: PackedStringArray = main.option("--over=", "%f,%f" % [PIC[0], PIC[1] - 0.0187]).split(",")
	var from := terrain.position_at(float(place[0]), float(place[1]), 700)
	camera.global_position = from
	camera.rotation_degrees = Vector3(-8, -90, 0)
	var began := Time.get_ticks_msec()
	var settled := 0
	while settled < 10 and Time.get_ticks_msec() - began < LOAD_TIMEOUT * 1000:
		await get_tree().process_frame
		settled = settled + 1 if terrain.stats().missing == 0 else 0
		_set_height(stage[2])
	var loading := (Time.get_ticks_msec() - began) / 1000.0

	var frames: PackedFloat32Array = []
	var gpu := 0.0
	var missing := 0
	var before := Time.get_ticks_usec()
	var left: float = stage[1]
	while left > 0.0:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		var delta := (now - before) / 1e6
		before = now
		left -= delta
		frames.append(delta * 1000.0)
		for view in views:
			gpu += RenderingServer.viewport_get_measured_render_time_gpu(view)
		missing += terrain.stats().missing
		camera.rotation.y += deg_to_rad(stage[4]) * delta
		var forward := -camera.global_basis.z
		camera.global_position += Vector3(forward.x, 0, forward.z).normalized() * stage[3] * delta
		_set_height(stage[2])
	if screenshots != "":
		var view := get_viewport() if eyes.is_empty() else eyes[0].get_viewport()
		await RenderingServer.frame_post_draw
		view.get_texture().get_image().save_png(screenshots.path_join("%s.png" % stage[0].validate_filename().replace(" ", "_")))

	var total := 0.0
	for f in frames:
		total += f
	frames.sort()
	var stats := terrain.stats()
	print("%-26s | ready in %4.1f s | %4.0f fps | frame ms: median %.1f, 99%% %.1f, worst %.1f | GPU %.1f ms | %d tiles shown, %d loaded, %.1f waiting | %.1f M triangles | %d MB video memory" % [
		stage[0], loading, 1000.0 * frames.size() / total, frames[frames.size() / 2], frames[int(frames.size() * 0.99)], frames[-1],
		gpu / frames.size(), stats.shown, stats.loaded, float(missing) / frames.size(),
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME) / 1e6,
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED) / 1e6])


func _set_height(above_ground: float) -> void:
	var camera: Camera3D = main.camera
	var ground: float = main.terrain.ground_height(camera.global_position)
	if not is_nan(ground):
		var place: PackedFloat64Array = main.terrain.to_geographic(camera.global_position)
		camera.global_position = main.terrain.position_at(place[0], place[1], ground + above_ground)
