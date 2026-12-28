extends Node
## Takes pictures of the scene from fixed places and quits, to compare versions of the drawing.
##
##   --photos=<folder>            where to save them
##   --only=<name>,<name>         only some of the views
##   --at=43.79,3.73,-20,90,-10   another view instead, as in `VIEWS`. Several with / in between
##   --clouds=<number>            quality of the clouds, see `CARE` in sky_view.gd
##   --air=<folder>               where prepared air is kept (see main.gd)

## Latitude, longitude, height above sea level or, if negative, above the ground, heading, degrees up.
const VIEWS := {
	below = [43.80, 3.78, 1000.0, 160.0, 12.0],
	towards_sun = [43.80, 3.78, 900.0, 200.0, 40.0],
	ground = [43.8017, 3.7825, 182.0, 135.0, 14.0],
	level = [43.83, 3.74, 1750.0, 140.0, -4.0],
	above = [43.83, 3.74, 3000.0, 140.0, -18.0],
	down = [43.80, 3.78, 2900.0, 90.0, -75.0],
	base = [43.80, 3.78, 1380.0, 45.0, 8.0],
	# Far clouds: rows of the same ones would show here.
	rows = [43.80, 3.78, 4500.0, 140.0, -9.0],
	from_space = [43.80, 3.78, 30000.0, 90.0, -42.0],
	along = [43.80, 3.78, 3000.0, 90.0, -5.0],
	# Near the ground, heights are above it.
	seat = [43.8010, 3.7830, -1.2, 135.0, -4.0],
	flare = [43.8010, 3.7830, -6.0, 135.0, -8.0],
	final = [43.8035, 3.7790, -40.0, 135.0, -8.0],
	field = [43.8120, 3.7700, -3.0, 45.0, -6.0],
	wood = [43.7900, 3.7950, -25.0, 180.0, -12.0],
	village = [43.7905, 3.7370, -60.0, 60.0, -20.0],
	roofs = [43.7893, 3.7318, -45.0, 20.0, -24.0],
	street = [43.78975, 3.73335, -2.0, 350.0, 4.0],
	pines = [43.7905, 3.8205, -22.0, 180.0, -10.0],
	firs = [43.9845, 3.6667, -30.0, 180.0, -10.0],
	cypresses = [43.7942, 3.7318, -14.0, 180.0, -8.0],
}

var main: Node3D
var folder := ""


func _ready() -> void:
	process_priority = 1
	DisplayServer.window_set_vsync_mode(Settings.without_waiting())
	_run()


func _run() -> void:
	while not main.flying:
		await get_tree().process_frame
	main._show(main.View.FREE)
	main.camera.controlled = false
	for part in ["Info", "Help", "Controls", "Message"]:
		main.get_node(part).visible = false
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	var pictures: Array[RID] = [main.sky._picture.get_viewport_rid(), main.sky._low_picture.get_viewport_rid()]
	for picture in pictures:
		RenderingServer.viewport_set_measure_render_time(picture, true)
	main.sky.cloud_scale = float(main.option("--clouds=", str(main.sky.cloud_scale)))
	var only: String = main.option("--only=", "")
	var views := VIEWS.duplicate()
	var at: String = main.option("--at=", "")
	if at != "":
		views.clear()
		for place in at.split("/"):
			views["at_%d" % (views.size() + 1)] = Array(place.split_floats(","))
	for view: String in views:
		if only != "" and not view in only.split(","):
			continue
		var v: Array = views[view]
		# Let the air run a little, then the terrain load.
		for i in 40:
			_place(v)
			await get_tree().process_frame
		while main.terrain.stats().missing > 0 or main.scenery.stats().missing > 0:
			_place(v)
			await get_tree().process_frame
		var gpu := 0.0
		var clouds := 0.0
		for i in 30:
			_place(v)
			await get_tree().process_frame
			gpu += RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()) / 30.0
			for picture in pictures:
				clouds += RenderingServer.viewport_get_measured_render_time_gpu(picture) / 30.0
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(folder.path_join(view + ".png"))
		print("%-12s GPU %.1f ms for the scene, %.1f ms for the clouds, %s" % [view, gpu, clouds, get_viewport().size])
	get_tree().quit()


func _place(v: Array) -> void:
	var height: float = v[2] if v[2] > 0.0 else main.flight.ground_height(v[0], v[1]) - v[2]
	main.camera.global_position = main.terrain.position_at(v[0], v[1], height)
	main.camera.rotation_degrees = Vector3(v[4], -v[3], 0)
