extends SceneTree
## Opens every page of the menu, and reads what the weather page says of each ready-made day, in each language. Checks
## that words can be read over the brightest sky. Needs no display:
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
	_read_over_bright_sky()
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


## The contrast that the rules for web pages (WCAG 2.2) want: 4.5 for ordinary words, 3 for large or strong ones.
func _read_over_bright_sky() -> void:
	var glass := Color.WHITE.blend(Look.GLASS)
	var shaded := Color.WHITE.blend(Color(Look.SHADE, 0.70))
	for pair: Array in [["words", Look.INK, glass, 4.5], ["soft words", Look.SOFT, glass, 4.5], ["faint words", Look.FAINT, glass, 4.5],
			["words on the landscape", Look.INK, shaded, 4.5], ["soft words on the landscape", Look.SOFT, shaded, 4.5],
			["the next step", Look.DARK, Look.NEXT, 4.5], ["what is chosen", Look.DARK, Look.INK, 4.5], ["what removes something", Look.DARK, Look.RED, 4.5],
			["blue", Look.BLUE, glass, 3.0], ["green", Look.GREEN, glass, 3.0], ["yellow", Look.NEXT, glass, 3.0], ["red", Look.RED, glass, 3.0]]:
		var behind: Color = pair[2]
		var both := [_light(behind.blend(pair[1])), _light(behind)]
		var contrast: float = (both.max() + 0.05) / (both.min() + 0.05)
		check(contrast >= pair[3], "%s: contrast of only %.1f" % [pair[0], contrast])


static func _light(color: Color) -> float:
	return color.srgb_to_linear().get_luminance()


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
	await _read_debrief(menu, language)
	for made: Node in [menu, weather, rig]:
		made.queue_free()
	await process_frame


## A lesson that failed has no marks, and leaves no room for them. The keyboard is on the next step.
func _read_debrief(menu: Menu, language: String) -> void:
	var mark := {what = "Climb", found = ["%.1f m/s on average", [0.6]], good = true, advice = ""}
	var heights: Array[float] = []
	for lesson: Dictionary in [{state = "failed", why = "The glider touched the ground.", marks = []}, {state = "passed", marks = [mark, mark]}]:
		menu.debrief.tell("Climb in a thermal", lesson, false, false)
		menu.open("debrief")
		await process_frame
		await process_frame
		heights.append(menu._pages.debrief.get_combined_minimum_size().y)
		var first := root.gui_get_focus_owner() as Button
		check(first != null and first.theme_type_variation == Look.NEXT_BUTTON, "%s: after a lesson that %s, the keyboard is not on the next step" % [language, lesson.state])
	check(heights[0] < heights[1] - 300.0, "%s: the debrief leaves %.0f pixels for no marks" % [language, heights[0]])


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
