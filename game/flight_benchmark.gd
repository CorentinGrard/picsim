extends Node
## Flies the last glider in the last weather, with everything on, and prints how long frames take and where the
## time goes. The other benchmark (benchmark.gd) draws the landscape alone.
##
##   --measure=<seconds>     how long to fly
##   --picture=<file>        save the last picture
##   --table=<file>          save how long everything took in each picture, ms. What the graphics card did is told two or
##                           three pictures later
##
## With Godot's own option `--gpu-profile`, it also tells what the graphics card does longer in slow pictures.

var main: Node3D
var parts := {}
## Milliseconds that each step took on the graphics card, by its name and the number of the picture.
var steps := {}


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
	var views: Array[RID] = [get_viewport().get_viewport_rid(), main.sky._picture.get_viewport_rid(), main.sky._low_picture.get_viewport_rid()]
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
		clouds.append(RenderingServer.viewport_get_measured_render_time_gpu(views[1]) + RenderingServer.viewport_get_measured_render_time_gpu(views[2]))
		_note_steps(gpu.size() - 1)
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
	_tell_steps(gpu)
	var table: String = main.option("--table=", "")
	if table != "":
		_save_table(table, start / 1e6, frames)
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


## Adds what the graphics card did in the last picture that it finished, which counts as this one.
func _note_steps(picture: int) -> void:
	var card := RenderingServer.get_rendering_device()
	var count := card.get_captured_timestamps_count() if card else 0
	for i in count - 1:
		var step := card.get_captured_timestamp_name(i)
		if not steps.has(step):
			steps[step] = {}
		var took := (card.get_captured_timestamp_gpu_time(i + 1) - card.get_captured_timestamp_gpu_time(i)) / 1e6
		steps[step][picture] = steps[step].get(picture, 0.0) + took


## The first column is when a picture was done, in seconds since the game started.
func _save_table(path: String, at: float, frames: PackedFloat32Array) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_csv_line(PackedStringArray(["s"] + parts.keys() + steps.keys()))
	for i in frames.size():
		at += frames[i] / 1000.0
		var line := PackedStringArray(["%.4f" % at])
		for part: String in parts:
			line.append("%.3f" % parts[part][i] if i < parts[part].size() else "")
		for step: String in steps:
			line.append("%.3f" % steps[step].get(i, 0.0))
		file.store_csv_line(line)


## Compares the slowest hundredth of the pictures with those in the middle, step by step.
func _tell_steps(gpu: PackedFloat32Array) -> void:
	if steps.is_empty():
		return
	var order := range(gpu.size())
	order.sort_custom(func(a: int, b: int) -> bool: return gpu[a] < gpu[b])
	var slow := order.slice(-maxi(gpu.size() / 100, 1))
	var usual := order.slice(gpu.size() * 2 / 5, gpu.size() * 3 / 5)
	var lines := []
	for step: String in steps:
		var mean := func(which: Array) -> float: return which.reduce(func(sum: float, i: int) -> float: return sum + steps[step].get(i, 0.0), 0.0) / which.size()
		lines.append([mean.call(slow) - mean.call(usual), mean.call(usual), step])
	lines.sort_custom(func(a: Array, b: Array) -> bool: return a[0] > b[0])
	print("what takes longer in the slowest hundredth, ms, and how long it usually takes:")
	for line: Array in lines.slice(0, 12):
		print("  %+6.2f  %6.2f  %s" % line)
