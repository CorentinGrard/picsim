extends Node
## Takes pictures of the scene from fixed places and quits, to compare versions of the drawing.
##
##   --photos=<folder>            where to save them
##   --only=<name>,<name>         only some of the views
##   --clouds=<number>            quality of the clouds, see `CARE` in sky_view.gd
##   --air=<folder>               where prepared air is kept (see main.gd)

## Latitude, longitude, height above sea level, heading, degrees up.
const VIEWS := {
	below = [43.80, 3.78, 1000.0, 160.0, 12.0],
	towards_sun = [43.80, 3.78, 900.0, 200.0, 40.0],
	ground = [43.8017, 3.7825, 182.0, 135.0, 14.0],
	level = [43.83, 3.74, 1750.0, 140.0, -4.0],
	above = [43.83, 3.74, 3000.0, 140.0, -18.0],
	down = [43.80, 3.78, 2900.0, 90.0, -75.0],
	base = [43.80, 3.78, 1380.0, 45.0, 8.0],
}

var main: Node3D
var folder := ""


func _ready() -> void:
	process_priority = 1
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	_run()


func _run() -> void:
	while not main.flying:
		await get_tree().process_frame
	main._show(main.View.FREE)
	main.camera.controlled = false
	for part in ["Info", "Help", "Controls", "Message"]:
		main.get_node(part).visible = false
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	RenderingServer.viewport_set_measure_render_time(main.sky._picture.get_viewport_rid(), true)
	main.sky.cloud_scale = float(main.option("--clouds=", str(main.sky.cloud_scale)))
	var only: String = main.option("--only=", "")
	for view in VIEWS:
		if only != "" and not view in only.split(","):
			continue
		var v: Array = VIEWS[view]
		# Let the air run a little, then the terrain load.
		for i in 40:
			_place(v)
			await get_tree().process_frame
		while main.terrain.stats().missing > 0:
			_place(v)
			await get_tree().process_frame
		var gpu := 0.0
		var clouds := 0.0
		for i in 30:
			_place(v)
			await get_tree().process_frame
			gpu += RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()) / 30.0
			clouds += RenderingServer.viewport_get_measured_render_time_gpu(main.sky._picture.get_viewport_rid()) / 30.0
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(folder.path_join(view + ".png"))
		print("%-12s GPU %.1f ms for the scene, %.1f ms for the clouds, %s" % [view, gpu, clouds, get_viewport().size])
	get_tree().quit()


func _place(v: Array) -> void:
	main.camera.global_position = main.terrain.position_at(v[0], v[1], v[2])
	main.camera.rotation_degrees = Vector3(v[4], -v[3], 0)
