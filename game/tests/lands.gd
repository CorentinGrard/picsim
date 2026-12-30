extends SceneTree
## Flies over all the land that is on this computer, one after the other, without a new start of the game: opens it, watches
## a flight over other land, sees more land come and go, and in the end has none. Without prepared squares there is nothing
## to try. Needs two minutes, and no display:
##
##   godot --headless --path game -s tests/lands.gd

const Flying := preload("res://tests/flying.gd")
const DETAIL := 100.0

var faults := Flying.Faults.new()
var main: Node3D
var flight: GliderFlight
var failures := 0


func _initialize() -> void:
	if Flying.main_options().is_empty():
		_start_apart()
	else:
		run()


## Runs this twice as other programs that keep everything in a folder of their own: with all land, and with copies of the
## smallest one only, as if it had been downloaded.
func _start_apart() -> void:
	var shelf := Shelf.new(Shelf.usual())
	var fields := shelf.airfields()
	if fields.is_empty():
		print("lands: no squares, nothing tried")
		quit(0)
		return
	var folder := OS.get_temp_dir().path_join("picsim-lands-%d" % OS.get_process_id())
	var size := func(land: Dictionary) -> int: return land.names.keys().reduce(func(sum: int, one: String) -> int: return sum + Shelf.size_of(shelf.best(one).about.files), 0)
	var lands := fields.map(func(field: Dictionary) -> Dictionary: return shelf.around(field.at))
	lands.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return size.call(a) < size.call(b))
	# Both at the same time.
	var both: Array[Thread] = []
	for alone: bool in [false, true]:
		var here := folder.path_join("alone" if alone else "all")
		DirAccess.make_dir_recursive_absolute(here.path_join("land"))
		DirAccess.make_dir_recursive_absolute(here.path_join("empty"))
		for one: String in lands[0].names:
			var square := shelf.best(one)
			for end: String in square.about.files.keys() + [Shelf.ABOUT]:
				DirAccess.copy_absolute("%s.%s" % [square.stem, end], here.path_join("land/%s.%s" % [square.stem.get_file(), end]))
		var arguments := ["--headless", "--path", ProjectSettings.globalize_path("res://"), "-s", "tests/lands.gd", "--", "--detail=%d" % DETAIL]
		for what: String in ["settings", "air", "flights", "weather", "land"]:
			arguments.append("--%s=%s" % [what, here.path_join(what)])
		if alone:
			arguments.append("--terrain=" + here.path_join("empty"))
		arguments.append_array(OS.get_cmdline_user_args())
		var thread := Thread.new()
		thread.start(func() -> Array:
			var said := []
			return [OS.execute(OS.get_executable_path(), arguments, said, true), said[0]])
		both.append(thread)
	var code := 0
	for thread in both:
		var ended: Array = thread.wait_to_finish()
		code = maxi(code, ended[0])
		print(ended[1])
	Flying._delete(folder)
	print("lands: %s" % ("ok" if code == 0 else "FAILED"))
	quit(code)


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


func until(what: Callable, seconds: float) -> bool:
	var end := Time.get_ticks_msec() + 1000.0 * seconds
	while not what.call():
		if Time.get_ticks_msec() > end:
			return false
		await process_frame
	return true


func run() -> void:
	OS.add_logger(faults)
	main = load("res://main.tscn").instantiate()
	root.add_child(main)
	flight = main.flight
	await process_frame
	if main.option("--terrain=", "") == "":
		await _from_land_to_land()
	else:
		await _only_downloads()
	check(faults.count == 0, "%d errors in scripts, see above" % faults.count)
	OS.remove_logger(faults)
	quit(mini(failures, 1))


## Goes there from the page of the start, and flies for so many seconds in still air.
func _fly_from(field: Dictionary, seconds := 20.0) -> void:
	# The first page comes after the first land.
	var opens := "home" if main.land.is_empty() else "flight"
	if opens == "flight":
		main.menu.open("home")
		main.menu.go("flight")
		main.menu.go("start")
	var page: StartPage = main.menu.starts
	page._choose_found(page._field_at(field.at, {}))
	page._above.value = 900.0
	check(Places.metres(page._place, field.at).length() < 1500.0 and page._field.has("title") and not page._go.disabled, "%s: one cannot start there: %s" % [field.title, page._field.get("title")])
	page._go.pressed.emit()
	await process_frame
	check(main.menu.page() == opens, "%s: '%s' opens instead of '%s'" % [field.title, main.menu.page(), opens])
	var plan: Plan = main.menu.plan
	check(Places.metres(plan.field.at, field.at).length() < 3000.0, "%s: the flight would start from %s" % [field.title, plan.field.get("title")])
	check(Places.metres(plan.place, field.at).length() < Plan.TOLD_FOR, "%s: real days are asked for at %s" % [field.title, plan.place])
	check(main.land.names.has(field.square) and main.shelf.holds(field.at), "%s: other land is open" % field.title)
	check(main._windsocks.size() == flight.windsocks().size(), "%s: %d windsocks" % [field.title, main._windsocks.size()])
	plan.begin = "high"
	main.menu.fly_plan()
	await _hurry(field.title)
	Engine.time_scale = 5.0
	check(await until(func() -> bool: return flight.readings().time > 1.0, 60.0), "%s: time stands still" % field.title)
	check(absf(flight.readings().clearance - 900.0) < 300.0, "%s: the flight begins %.0f m above the ground" % [field.title, flight.readings().clearance])
	check(await until(func() -> bool: return flight.readings().time > seconds, 60.0), "%s: time stands still" % field.title)
	Engine.time_scale = 1.0
	var ground: float = flight.ground_height(field.at[0], field.at[1])
	check(is_finite(ground) and not is_nan(main.terrain.ground_height(main.model.global_position)), "%s: there is no ground" % field.title)
	print("flew from %s, %.0f m above the sea, over %d squares" % [field.title, ground, main.land.paths.size()])


## Starts before the air is ready.
func _hurry(what: String) -> void:
	check(await until(func() -> bool: return main.flying or main.placed and main.menu.page() == "waiting", 60.0), "%s: nothing says that the air is being prepared" % what)
	if not main.flying:
		main._fly_in_still_air()
	check(main.flying, "%s: the flight does not begin" % what)


func _from_land_to_land() -> void:
	var fields: Array[Dictionary] = main.shelf.airfields()
	check(main.menu.page() in ["home", "first"], "the game begins with '%s'" % main.menu.page())
	for field in fields:
		await _fly_from(field, Logbook.WORTH + 5.0 if field == fields[0] else 20.0)
		main.menu.left.emit()
		await process_frame
		check(main.menu.page() == "home" and main.land.names.has(field.square), "%s: after the flight, other land is open" % field.title)
	# The first of these flights, watched while the last land is open.
	var kept: Array = main.logbook.flights(flight)
	check(kept.size() == 1 and Places.metres(kept[0].at, fields[0].at).length() < 5000.0, "%d flights were kept" % kept.size())
	main.menu.replay_wanted.emit(kept[0])
	await _hurry("a flight over other land")
	check(flight.is_replay() and main.land.names.has(fields[0].square), "a flight over other land is shown over this one")
	main.menu.left.emit()
	await process_frame
	check(main.land.names.has(fields[-1].square) and main.start.lat == fields[-1].at[0], "after a flight over other land, that stays open")
	# More land comes during a flight: it is there after it.
	await _fly_from(fields[-1])
	main.fetcher.arrived.emit(fields[-1].square)
	await process_frame
	check(main._land_changed and main.flying, "land that came during a flight is not noticed")
	main.menu.left.emit()
	await process_frame
	check(not main._land_changed and main.menu.page() == "home", "land that came during a flight is not opened after it")
	# The copies are deleted, and the land that came with the game is still there.
	var copies: Array = main.shelf.whole.keys().filter(func(one: String) -> bool: return main.shelf.is_own(main.shelf.whole[one]))
	check(not copies.is_empty(), "no square is taken for a downloaded one")
	main._change_land(Shelf.middle_of(copies[0]))
	main.menu.go("start")
	await process_frame
	main.shelf.remove(copies)
	main.menu.land_changed.emit()
	await process_frame
	check(main.shelf.taken() == 0 and main.land.names.has(copies[0]) and main.menu.page() == "start", "what came with the game is not used instead of what was deleted")
	check(not Array(main.land.paths).any(func(path: String) -> bool: return path.begins_with(main.shelf.own)), "deleted land stays open")


func _only_downloads() -> void:
	check(main.menu.page() in ["home", "first"], "with downloaded land only, the game begins with '%s'" % main.menu.page())
	# The last flight was over land that is no longer there: what is open stays open.
	var before: Land = main.menu.land
	main.settings.store("home", [43.8, 3.78])
	main.menu.open("flight")
	main.menu.open("home")
	await process_frame
	check(main.menu.land == before and main.menu.page() == "home", "the same land is opened again and again")
	var field: Dictionary = main.shelf.airfields()[0]
	await _fly_from(field)
	main.menu.left.emit()
	main.menu.go("start")
	await process_frame
	# All of it goes away, and comes back.
	var there := DirAccess.get_files_at(main.shelf.own)
	var elsewhere: String = main.shelf.own + "-elsewhere"
	DirAccess.make_dir_recursive_absolute(elsewhere)
	for file in there:
		DirAccess.copy_absolute(main.shelf.own.path_join(file), elsewhere.path_join(file))
	main.shelf.remove(main.shelf.whole.keys())
	main.menu.land_changed.emit()
	await process_frame
	check(main.land.is_empty() and main.menu.page() == "start" and DirAccess.get_files_at(main.shelf.own).is_empty(), "deleting all land leaves %s" % [main.land.get("paths")])
	await press(KEY_ESCAPE)
	check(main.menu.page() == "start", "Escape leads out of the page without any land")
	main.menu._pages.settings.keep_in(elsewhere)
	await process_frame
	check(main.shelf.holds(field.at), "land in another folder is not found")
	await _fly_from(field)


func press(key: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = key
		event.keycode = key
		event.pressed = down
		Input.parse_input_event(event)
	await process_frame
	await process_frame
