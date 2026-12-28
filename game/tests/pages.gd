extends SceneTree
## Opens every page of the menu, and reads what the weather page says of each ready-made day, in each language. Needs no
## display:
##
##   godot --headless --path game -s tests/pages.gd
##   godot --headless --path game -s tests/pages.gd -- --show     also prints what the weather page says

## The smallest window that the pages must fit into without smaller words, pixels.
const ROOM := Vector2(1600, 900)
const PLACE := [43.8017, 3.7825]
const STATION := 180.0

## Counts what goes wrong in any script, which Godot only writes to its log.
class Faults extends Logger:
	var count := 0

	func _log_error(_function: String, _file: String, _line: int, _code: String, _why: String, _editor: bool, type: int, _traces: Array[ScriptBacktrace]) -> void:
		if type != ERROR_TYPE_WARNING:
			count += 1


var faults := Faults.new()
var folder := OS.get_temp_dir().path_join("picsim-pages-%d" % OS.get_process_id())
var failures := 0


func _initialize() -> void:
	run()


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


func run() -> void:
	OS.add_logger(faults)
	await process_frame
	DirAccess.make_dir_recursive_absolute(folder)
	for language: String in ["en"] + Array(TranslationServer.get_loaded_locales()):
		TranslationServer.set_locale(language)
		await _look_at_all(language)
	for file in DirAccess.get_files_at(folder):
		DirAccess.remove_absolute(folder.path_join(file))
	DirAccess.remove_absolute(folder)
	check(faults.count == 0, "%d errors in scripts, see above" % faults.count)
	OS.remove_logger(faults)
	print("pages: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func _look_at_all(language: String) -> void:
	var settings := Settings.new(folder.path_join("settings.cfg"))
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
	menu.reword("", "")
	for page: String in menu._pages:
		menu.open(page)
		await process_frame
		check(menu._pages[page].visible, "%s: the page %s does not open" % [language, page])
		var takes: Vector2 = menu._pages[page].get_combined_minimum_size()
		check(takes.x <= ROOM.x and takes.y <= ROOM.y, "%s: the page %s takes %s" % [language, page, takes])
	for day: String in WeatherPanel.DAYS:
		_read(menu.weather, day, language)
	for made: Node in [menu, weather, rig]:
		made.queue_free()
	await process_frame


## What the weather page says must agree with itself and with the day.
func _read(panel: WeatherPanel, day: String, language: String) -> void:
	panel._set_day(WeatherPanel.DAYS[day])
	var words := panel._forecast_label.text
	if "--show" in OS.get_cmdline_user_args():
		print("%s, %s: %s" % [language, day, words])
	check(words.length() > 20 and not "%" + "d" in words and not "%" + "s" in words, "%s: it says '%s' of '%s'" % [language, words, day])
	var now := panel._shown(false)
	var given: Dictionary = WeatherPanel.DAYS[day]
	var layers := GliderFlight.layers_of(now)
	var wanted := int(given.get("middle", 0.0) > 0.0) + int(given.get("high", 0.0) > 0.0)
	check(layers.size() == wanted, "%s: %d layers of cloud, not %d" % [day, layers.size(), wanted])
	for layer in layers:
		check(layer.x > now.mixed_to + 500.0, "%s: a layer at %.0f m touches the thermals" % [day, layer.x])
