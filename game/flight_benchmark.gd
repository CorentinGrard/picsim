extends Node
## Flies the last glider in the last weather, with everything on, and prints how long frames take and where the
## time goes. The other benchmark (benchmark.gd) draws the landscape alone.
##
##   --measure=<seconds>     how long to fly
##   --picture=<file>        save the last picture

var main: Node3D
var parts := {}


func _ready() -> void:
	process_priority = 1
	DisplayServer.window_set_vsync_mode(Settings.without_waiting())
	_run()


## Adds the time since `from`, in µs, to one part of the frame, and returns the time now.
func count(part: String, from: int) -> int:
	var now := Time.get_ticks_usec()
	if not parts.has(part):
		parts[part] = PackedFloat32Array()
	parts[part].append((now - from) / 1000.0)
	return now


func _run() -> void:
	var told := -1
	while not main.flying:
		await get_tree().process_frame
		var tenths := int(main.flight.air_progress() * 10.0)
		if tenths > told:
			told = tenths
			print("%5.1f s: air ready at %d%%" % [Time.get_ticks_msec() / 1000.0, tenths * 10])
	main._show(main.View.COCKPIT)
	print("%5.1f s: flying" % (Time.get_ticks_msec() / 1000.0))
	# The window settles and the landscape loads. In a fast glider over fine ground, a few tiles are always on
	# their way, so this doesn't wait for the last.
	var began := Time.get_ticks_msec()
	while Time.get_ticks_msec() - began < 6000 or (main.terrain.stats().missing > 0 and Time.get_ticks_msec() - began < 12000):
		await get_tree().process_frame
	print("%5.1f s: measuring, %d tiles still loading" % [Time.get_ticks_msec() / 1000.0, main.terrain.stats().missing])
	parts.clear()
	var views: Array[RID] = [get_viewport().get_viewport_rid(), main.sky._picture.get_viewport_rid()]
	for view in views:
		RenderingServer.viewport_set_measure_render_time(view, true)
	var frames := PackedFloat32Array()
	var gpu := PackedFloat32Array()
	var clouds := PackedFloat32Array()
	var drawing := PackedFloat32Array()
	var before := Time.get_ticks_usec()
	var start := before
	var air: float = main.flight.readings().hour
	var length := float(main.option("--measure=", "30"))
	while before - start < length * 1e6:
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		frames.append((now - before) / 1000.0)
		before = now
		gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(views[0]))
		clouds.append(RenderingServer.viewport_get_measured_render_time_gpu(views[1]))
		drawing.append(RenderingServer.viewport_get_measured_render_time_cpu(views[0]) + RenderingServer.get_frame_setup_time_cpu())
	# Through X11, the size may be larger than the screen really is.
	print("%s, %s, %s, %d frames, %.0f fps" % [RenderingServer.get_video_adapter_name(), DisplayServer.get_name(), get_viewport().size, frames.size(), frames.size() / ((before - start) / 1e6)])
	print("air ran at %.2f of real time" % ((main.flight.readings().hour - air) * 3600.0 / ((before - start) / 1e6)))
	var late := 0
	for f in frames:
		if f > 1000.0 / 60.0:
			late += 1
	print("%d frames later than 60 Hz allows (%.1f%%)" % [late, 100.0 * late / frames.size()])
	parts["GPU, scene"] = gpu
	parts["GPU, clouds"] = clouds
	parts["CPU, drawing"] = drawing
	parts["whole frame"] = frames
	for part: String in parts:
		var times: PackedFloat32Array = parts[part].duplicate()
		times.sort()
		print("%-14s median %6.2f  99%% %6.2f  worst %6.2f ms" % [part, times[times.size() / 2], times[int(times.size() * 0.99)], times[-1]])
	print("%.2f M triangles, %d draws, %d MB of video memory (%d textures, %d buffers), %d trees, %d with leaves" % [
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_PRIMITIVES_IN_FRAME) / 1e6,
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME),
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED) / 1e6,
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TEXTURE_MEM_USED) / 1e6,
		RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_BUFFER_MEM_USED) / 1e6,
		main.scenery.stats().trees, main.scenery.stats().leaves])
	var file: String = main.option("--picture=", "")
	if file != "":
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(file)
	get_tree().quit()
