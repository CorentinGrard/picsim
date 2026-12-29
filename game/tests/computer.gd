extends SceneTree
## Checks the flight computer: what the game writes for XCSoar, and, where XCSoar is there (see `tools/xcsoar`), that it starts,
## draws, feels a finger, starts again after a jump in time and leaves nothing behind. Then what a real device hears.
##
##     godot --headless --path game -s tests/computer.gd

var checks := 0
## What XCSoar showed last. Without a display, a texture does not keep what is put into it.
var seen: Image
var wrong := 0


func _expect(what: bool, else_say: String) -> void:
	checks += 1
	if not what:
		wrong += 1
		print("WRONG: ", else_say)


func _initialize() -> void:
	await process_frame
	_check_files()
	_check_panels()
	await _check_devices()
	await _check_program()
	print("computer: %s" % ("%d wrong" % wrong if wrong or checks == 0 else "ok, %d checks" % checks))
	quit(1 if wrong or checks == 0 else 0)


func _check_files() -> void:
	_expect(FlightComputer._degrees(43.8008, "NS", 2) == "4348.048N", "a latitude is written as " + FlightComputer._degrees(43.8008, "NS", 2))
	_expect(FlightComputer._degrees(-3.7825, "EW", 3) == "00346.950W", "a longitude is written as " + FlightComputer._degrees(-3.7825, "EW", 3))
	_expect(FlightComputer._degrees(5.99999999, "NS", 2) == "0600.000N", "sixty minutes are written instead of a degree")
	var runways := [
		{name = "Le \"Champ\" 09/27", surface = "grass", ends = [[45.0, 3.0], [45.0, 3.01]]},
		{name = "Le \"Champ\" 18/36", surface = "asphalt", ends = [[45.0, 3.0], [45.005, 3.0]]}]
	var fields := FlightComputer.airfields_of(runways, func(_lat: float, _lon: float) -> float: return 312.4)
	_expect(fields.size() == 1 and absf(fields[0].length - 786.0) < 2.0 and is_equal_approx(fields[0].direction, 90.0), "two runways of a field are not one airfield with the longer one")
	var lines := FlightComputer.cup(fields).split("\r\n")
	_expect(lines[1] == "\"Le 'Champ'\",,,4500.000N,00300.300E,312m,2,90,786m,,", "an airfield is written as " + lines[1])


func _check_panels() -> void:
	_expect(FlightComputer.on_panel(Panels.as_delivered("twin3")).is_empty(), "a glider is delivered with a computer")
	for board: String in ["twin3", "ordinary"]:
		_expect(FlightComputer.on_panel(Panels.ready_made(board, "cross-country")) == FlightComputer.USUAL, board + ": no computer on the panel for cross-country")
	var odd := FlightComputer.sound({kind = "computer", screen = 7, side = "roof", light = NAN})
	_expect(odd == FlightComputer.USUAL, "a damaged panel gives " + str(odd))


## A real device, which hears the flight over the network although the panel has no flight computer.
func _check_devices() -> void:
	var computer := FlightComputer.new()
	root.add_child(computer)
	var flight := GliderFlight.new()
	flight.choose("ls4", 90.0, 0.0)
	flight.start(43.8, 3.78, 1500.0, 0.0, flight.usual_speed())
	computer.begin(flight, Panels.as_delivered("ls4"), {glider = "ls4", people = 90.0, water = 0.0}, [2026, 6, 15], 12.0, 1013.0, Vector2(43.8, 3.78))
	# Any port that is free.
	var port := 47000
	while not computer.send(true, port, true) and port < 47050:
		port += 1
	var device := StreamPeerTCP.new()
	device.connect_to_host("127.0.0.1", port)
	var heard := [""]
	var hears := func() -> bool:
		flight.advance(1.0 / 60.0)
		computer.follow(flight, false, 1.0 / 60.0)
		device.poll()
		if device.get_status() == StreamPeerTCP.STATUS_CONNECTED and device.get_available_bytes() > 0:
			heard[0] += device.get_utf8_string(device.get_available_bytes())
		return heard[0].count("$GPRMC") >= 3 and heard[0].count("$LXWP0") >= 5
	_expect(await _seconds(10.0, hears), "a device hears only: " + heard[0])
	_expect(heard[0].contains(",4348.") and heard[0].contains(",150626,"), "a device hears another place or day: " + heard[0])
	_expect(computer.devices() == 1, "there are %d devices instead of one" % computer.devices())
	# During a pause it hears the same again, or it would think that its receiver is broken.
	heard[0] = ""
	var waits := func() -> bool:
		computer.follow(flight, false, 1.0 / 60.0)
		device.poll()
		if device.get_available_bytes() > 0:
			heard[0] += device.get_utf8_string(device.get_available_bytes())
		return heard[0].count("$GPRMC") >= 1
	_expect(await _seconds(10.0, waits), "a device hears nothing during a pause")
	computer.send(false)
	var gone := func() -> bool:
		device.poll()
		return device.get_status() != StreamPeerTCP.STATUS_CONNECTED
	_expect(await _seconds(5.0, gone), "a device still hears after the player has said no")
	computer.free()


func _seconds(limit: float, what := Callable()) -> bool:
	var end := Time.get_ticks_msec() + limit * 1000.0
	while Time.get_ticks_msec() < end:
		if what.is_valid() and what.call():
			return true
		await process_frame
	return false


func _check_program() -> void:
	if FlightComputer.program() == "":
		print("XCSoar is not there: only the files were checked")
		return
	var folder := ProjectSettings.globalize_path("user://test-computer-%d" % OS.get_process_id())
	var computer := FlightComputer.new()
	computer.folder = folder
	computer.allowed = true
	computer.airfields = FlightComputer.airfields_of([{name = "LFNL 12/30", surface = "grass", ends = [[43.801481, 3.778757], [43.799156, 3.784407]]}], func(_lat: float, _lon: float) -> float: return 180.0)
	root.add_child(computer)
	var flight := GliderFlight.new()
	flight.choose("twin3", 90.0, 0.0)
	flight.start(43.8, 3.78, 1500.0, 0.0, flight.usual_speed())
	computer.begin(flight, Panels.ready_made("twin3", "cross-country"), {glider = "twin3", people = 90.0, water = 0.0}, [2026, 6, 15], 12.0, 1013.0, Vector2(43.8, 3.78))
	process_frame.connect(func() -> void:
		if is_instance_valid(computer):
			flight.advance(1.0 / 60.0)
			computer.follow(flight, false, 1.0 / 60.0)
			var new: Image = computer._link.picture()
			if new:
				seen = new)
	_expect(await _seconds(20.0, computer.runs), "XCSoar does not start: " + computer._link.fault())
	await _seconds(4.0)
	_expect(seen != null and seen.get_size() == Vector2i(800, 480), "its picture has the wrong size")
	if seen == null:
		return
	FlightComputer.picture.set_image(seen)
	var before := seen
	_expect(_colours(before) > 20, "its picture is empty")
	_look(before, "before")
	computer.touch(Vector2(0.4, 0.5), true)
	_expect(computer.is_touched(), "it doesn't know that a finger is on it")
	await _seconds(0.1)
	computer.touch(Vector2(0.4, 0.5), false)
	await _seconds(1.5)
	_look(seen, "touched")
	_expect(seen.get_data() != before.get_data(), "it doesn't feel a finger")
	computer.begin(flight, Panels.ready_made("twin3", "cross-country"), {glider = "twin3", people = 90.0, water = 0.0}, [2026, 6, 15], 12.0, 1013.0, Vector2(43.8, 3.78))
	await _seconds(0.5)
	_expect(await _seconds(20.0, computer.runs), "XCSoar does not start a second time: " + computer._link.fault())
	computer.stop()
	computer._link.finish()
	computer.free()
	_forget(folder)


## Keeps a picture for whoever wants to see it: `-- --out=<folder>`.
func _look(picture: Image, called: String) -> void:
	for option in OS.get_cmdline_user_args():
		if option.begins_with("--out="):
			picture.save_png(option.trim_prefix("--out=").path_join(called + ".png"))


func _colours(picture: Image) -> int:
	var seen := {}
	for y in range(0, picture.get_height(), 7):
		for x in range(0, picture.get_width(), 7):
			seen[picture.get_pixel(x, y).to_rgba32()] = true
	return seen.size()


## Deletes the folder that this test has made.
func _forget(folder: String) -> void:
	for below in DirAccess.get_directories_at(folder):
		_forget(folder.path_join(below))
	var there := DirAccess.open(folder)
	if there == null:
		return
	there.include_hidden = true
	for file in there.get_files():
		there.remove(file)
	DirAccess.remove_absolute(folder)
