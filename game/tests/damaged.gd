extends SceneTree
## Settings, kept flights and kept weather that were damaged, or written by another version, must not stop the game. Needs
## no display:
##
##   godot --headless --path game -s tests/damaged.gd

const RealDays := preload("res://tests/real_days.gd")
const PLACE := [43.8017, 3.7825]
const STATION := 180.0
const DATE := [2026, 6, 20]
## What stands where something else should.
const WRONG: Array = [null, "", "nonsense", -1, 1e30, NAN, true, [], {}, [null], {"a": 1}, Vector2.ONE]

## Counts what goes wrong in any script, which Godot only writes to its log.
class Faults extends Logger:
	var count := 0

	func _log_error(_function: String, _file: String, _line: int, _code: String, _why: String, _editor: bool, type: int, _traces: Array[ScriptBacktrace]) -> void:
		if type == ERROR_TYPE_SCRIPT:
			count += 1


var faults := Faults.new()
var folder := OS.get_temp_dir().path_join("picsim-damaged-%d" % OS.get_process_id())
var failures := 0
var dice := RandomNumberGenerator.new()


func _initialize() -> void:
	run()


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


## Nothing has gone wrong in a script since the last time.
func calm(what: String) -> void:
	check(faults.count == 0, "%d errors in scripts with %s" % [faults.count, what])
	faults.count = 0


func run() -> void:
	OS.add_logger(faults)
	dice.seed = 1
	await process_frame
	DirAccess.make_dir_recursive_absolute(folder)
	await _settings()
	await _flights()
	_weather()
	# An error ends the function that it is in, and its checks with it.
	calm("something above")
	for file in DirAccess.get_files_at(folder):
		DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(folder)
	OS.remove_logger(faults)
	print("damaged: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func _store(name: String, bytes: PackedByteArray) -> String:
	var path := folder.path_join(name)
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_buffer(bytes)
	file.close()
	return path


## Builds the whole menu with some settings, and opens every page.
func _open_all(path: String, what: String) -> void:
	var settings := Settings.new(path)
	for key: String in Settings.USUAL:
		var usual: Variant = Settings.USUAL[key]
		var given: Variant = settings.value(key)
		var number := func(v: Variant) -> bool: return v is float or v is int
		check(typeof(given) == typeof(usual) or number.call(given) and number.call(usual), "%s: %s is %s" % [what, key, given])
	var rig := Rig.new()
	rig.list = func() -> Array: return []
	root.add_child(rig)
	rig.use(settings)
	var weather := RealWeather.new(folder)
	root.add_child(weather)
	var menu := Menu.new()
	root.add_child(menu)
	var runways := [{name = "13/31", ends = [[43.8035, 3.7790], [43.7990, 3.7870]], surface = "grass", width = 40.0}]
	menu.build(settings, GliderFlight.new(), PLACE, STATION, runways, rig, Logbook.new(folder), weather)
	for page: String in menu._pages:
		menu.open(page)
		await process_frame
	for made: Node in [menu, weather, rig]:
		made.queue_free()
	await process_frame
	calm(what)


func _settings() -> void:
	for wrong: Variant in WRONG:
		var file := ConfigFile.new()
		for key: String in Settings.USUAL:
			file.set_value("settings", key, wrong)
		var path := folder.path_join("settings.cfg")
		file.save(path)
		await _open_all(path, "settings that are all %s" % var_to_str(wrong))
	# The weather and the controls hold more inside.
	for key: String in ["weather", "rig", "lessons"]:
		for wrong: Variant in WRONG:
			var inside := {}
			var known: Array = {weather = WeatherPanel.DAYS["Cumulus"].keys() + ["later", "around", "hour"], rig = ["aileron", "elevator", "rudder", "airbrakes"], lessons = ["circuit", "winch"]}[key]
			for name: String in known:
				inside[name] = wrong
			var file := ConfigFile.new()
			file.set_value("settings", key, inside)
			var path := folder.path_join("settings.cfg")
			file.save(path)
			await _open_all(path, "%s that is all %s" % [key, var_to_str(wrong)])
	await _open_all(_store("settings.cfg", "[settings]\n\nvolume=0.3\npeople=\"a".to_utf8_buffer()), "settings that were cut off")
	await _open_all(_store("settings.cfg", PackedByteArray([0, 255, 254, 13, 91, 91, 0])), "settings that are something else")
	DirAccess.remove_absolute(folder.path_join("settings.cfg"))


## A kept flight with this description, and without anything after it.
func _flight(name: String, about: Variant) -> void:
	var words := JSON.stringify(about).to_utf8_buffer()
	var file := StreamPeerBuffer.new()
	file.put_data("SOARINGSIM FLIGHT 1\n".to_ascii_buffer())
	file.put_u32(words.size())
	file.put_data(words)
	file.put_u32(0)
	_store(name, file.data_array)


func _flights() -> void:
	var good := {date = [2026, 6, 20], hour = 11.5, length = 3600.0, name = "Twin III", glider = "twin3", weather = {}}
	_flight("good.flight", good)
	var number := 0
	for key: String in good:
		for wrong: Variant in WRONG:
			var bad := good.duplicate(true)
			bad[key] = wrong if not wrong is Vector2 else "(1, 1)"
			_flight("bad %d.flight" % number, bad)
			number += 1
	for wrong: Variant in [[null, 6, 20], ["a", "b", "c"], [2026, 6], [2026, 99, -5]]:
		var bad := good.duplicate(true)
		bad.date = wrong
		_flight("bad %d.flight" % number, bad)
		number += 1
	_store("cut.flight", "SOARINGSIM FLI".to_ascii_buffer())
	_store("empty.flight", PackedByteArray())
	_store("empty.igc", PackedByteArray())
	_store("other.igc", PackedByteArray([0, 255, 200, 66, 49]))
	var logbook := Logbook.new(folder)
	var found := logbook.flights(GliderFlight.new())
	check(found.any(func(about: Dictionary) -> bool: return about.path.ends_with("/good.flight")), "one damaged flight hides the good ones")
	calm("%d damaged flights" % number)
	await _open_all(folder.path_join("none.cfg"), "a page of damaged flights")


## Changes something somewhere inside, at any depth.
func _change(inside: Variant) -> void:
	var keys: Array = inside.keys() if inside is Dictionary else range(inside.size())
	if keys.is_empty():
		return
	var key: Variant = keys[dice.randi_range(0, keys.size() - 1)]
	if (inside[key] is Dictionary or inside[key] is Array) and dice.randf() < 0.85:
		_change(inside[key])
	elif inside is Dictionary and dice.randf() < 0.3:
		inside.erase(key)
	else:
		var wrong: Variant = WRONG[dice.randi_range(0, WRONG.size() - 1)]
		# The files hold no vectors, and what is written here must not be shared.
		inside[key] = str(wrong) if wrong is Vector2 else wrong.duplicate() if wrong is Array or wrong is Dictionary else wrong


func _weather() -> void:
	var maker: Object = RealDays.new()
	var used := 0
	for i in 400:
		var said: Dictionary = maker._nine() if i % 2 == 0 else maker._said(0.0)
		for again in dice.randi_range(1, 4):
			_change(said)
		var day := RealWeather.read(JSON.stringify(said))
		if day.hours.is_empty():
			continue
		var weather := WeatherPanel.real_from(day, DATE, 11.0, STATION)
		if weather.is_empty():
			continue
		used += 1
		var base := GliderFlight.new().cloud_base(weather)
		var layers := GliderFlight.layers_of(weather)
		check(is_finite(base) and layers.size() <= 4, "damaged weather %d: clouds at %f m" % [i, base])
		calm("damaged weather %d" % i)
	calm("damaged weather")
	check(used > 100, "only %d of 400 damaged days could still be used" % used)
	for text: String in ["{\"places\":", "[[[[", "\u0000"]:
		check(RealWeather.read(text).hours.is_empty(), "'%s' has hours" % text)
	maker.free()
