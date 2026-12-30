extends SceneTree
## Opens every page of the menu, finds the way back from each, and reads what is said of each ready-made day, in each
## language. Checks that words can be read over the brightest sky. Needs no display:
##
##   godot --headless --path game -s tests/pages.gd
##   godot --headless --path game -s tests/pages.gd -- --show     also prints what is said of the days

## The room that the pages may take at most, without smaller words. What is in their middle can be scrolled, pixels.
const ROOM := Vector2(1320, 660)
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
	# What belongs to nothing is never freed, and Godot complains about it at the end.
	await process_frame
	for id in Node.get_orphan_node_ids():
		var left: Node = instance_from_id(id)
		check(left.get_parent() != null, "a %s belongs to no page: %s" % [left.get_class(), left.get("text")])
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
	# Also before the page of the controls was ever open.
	var cancelled := []
	menu.waiting.cancelled.connect(func() -> void: cancelled.append(true))
	menu.open("waiting")
	menu.escape()
	check(cancelled.size() == 1, "%s: Escape doesn't stop the wait for the air" % language)
	for page: String in menu._pages:
		menu.open(page)
		await process_frame
		check(menu._pages[page].visible and menu.page() == page, "%s: the page %s does not open" % [language, page])
		var takes: Vector2 = menu._pages[page].get_combined_minimum_size()
		check(takes.x <= ROOM.x and takes.y <= ROOM.y, "%s: the page %s takes %s" % [language, page, takes])
	for day: String in Weather.DAYS:
		_read(menu, day, language)
	await _go_and_back(menu, language)
	await _read_debrief(menu, language)
	await _ask(menu, language)
	_land(menu, language)
	for made: Node in [menu, weather, rig]:
		made.queue_free()
	await process_frame


## A lesson that failed has no marks, and leaves no room for them. The keyboard is on the next step.
func _read_debrief(menu: Menu, language: String) -> void:
	var mark := {what = "Climb", found = ["%.1f m/s on average", [0.6]], good = true, advice = ""}
	var heights: Array[float] = []
	for lesson: Dictionary in [{state = "failed", why = "The glider touched the ground.", marks = []}, {state = "passed", marks = [mark, mark]}]:
		menu.debrief.tell("Climb in a thermal", lesson, {}, false)
		menu.open("debrief")
		await process_frame
		await process_frame
		heights.append(menu.debrief.middle.get_combined_minimum_size().y)
		var first := root.gui_get_focus_owner() as Button
		check(first != null and first.theme_type_variation == Look.NEXT_BUTTON, "%s: after a lesson that %s, the keyboard is not on the next step" % [language, lesson.state])
	check(heights[0] < heights[1] - 100.0, "%s: the debrief leaves %.0f pixels for no marks" % [language, heights[0]])


## From the first page to a page that a card opens, and back the same way. Escape does nothing on the first page.
func _go_and_back(menu: Menu, language: String) -> void:
	menu.open("home")
	var way: Array[String] = ["flight", "weather", "values"]
	for page in way:
		menu.go(page)
		await process_frame
		var held := root.gui_get_focus_owner()
		check(held != null and menu._pages[page].is_ancestor_of(held), "%s: the keyboard is nowhere on the page %s" % [language, page])
	for page: String in ["weather", "flight", "home"]:
		menu.escape()
		check(menu.page() == page, "%s: back leads to '%s' instead of %s" % [language, menu.page(), page])
	menu.escape()
	check(menu.page() == "home", "%s: Escape leaves the first page for '%s'" % [language, menu.page()])
	# Enter presses the button with the frame, and does the next step after a click of the mouse.
	menu.open("flight")
	menu.go("glider")
	var compare: Button = menu._pages.glider.find_children("*", "Button", true, false).filter(func(one: Button) -> bool: return one.text == "Compare with another")[0]
	compare.grab_focus()
	check(not menu.go_on() and menu.page() == "glider", "%s: Enter does the next step while the keyboard is on another button" % language)
	compare.grab_focus(true)
	check(menu.go_on() and menu.page() == "flight", "%s: after a click, Enter doesn't do the next step" % language)
	# What was changed and not taken is forgotten.
	menu.open("weather")
	var before := menu.plan.weather.kind()
	menu.weather.choose(Weather.called("Storms"))
	menu.escape()
	check(menu.plan.weather.kind() == before, "%s: the plan takes weather over that nobody took" % language)
	menu.open("weather")
	menu.weather.choose(Weather.called("Storms"))
	menu.weather.take()
	check(menu.plan.weather.kind() == "Storms", "%s: the plan does not take the weather over" % language)


## A question holds the keyboard until it is answered, and then the page has it again.
func _ask(menu: Menu, language: String) -> void:
	var answered := []
	menu.open("flights")
	menu.ask("Move to the bin", "", "Cancel", "Move to the bin", func() -> void: answered.append(true))
	await process_frame
	check(menu._question != null and menu._question.is_ancestor_of(root.gui_get_focus_owner()), "%s: a question does not hold the keyboard" % language)
	menu.escape()
	await process_frame
	check(menu._question == null and answered.is_empty() and menu.page() == "flights", "%s: Escape does not only close a question" % language)


## A glider may hit a tree before it ever touches the ground.
func _land(menu: Menu, language: String) -> void:
	for landing: Dictionary in [{broken = "", sink = 0.4, firm = 1.5, airspeed = 78.0, hardest = 1.2, stopped = true, distance = 162.0, on = "grass", against = ""},
			{broken = "", sink = 2.0, firm = 1.5, airspeed = 90.0, hardest = 3.0, stopped = true, distance = 60.0, on = "grass", against = ""}, {broken = "wing", against = "a tree"}]:
		menu.landed.tell(landing)
		menu.open("landed")
		check(menu.landed._name.text.length() > 5, "%s: nothing is said of a landing" % language)


## What is said of a day must agree with itself and with the day.
func _read(menu: Menu, day: String, language: String) -> void:
	var weather := Weather.called(day).lift(STATION)
	check(weather.kind() == day, "%s: it takes itself for '%s'" % [day, weather.kind()])
	# The same day in high mountains, and back. Every number stays within its limits.
	var high := Weather.from_kept(weather.kept(), null, STATION + 1200.0)
	check(high.kind() == day and Weather.title_of(high.kept()) == Words.say(day), "%s: in the mountains, it takes itself for '%s'" % [day, high.title()])
	for group: Array in ValuesPage.GROUPS.values():
		for key: String in group[1]:
			var limits: Array = group[1][key][1]
			check(high.values[key] >= limits[0] and high.values[key] <= limits[1], "%s: %s is %s in the mountains" % [day, key, high.values[key]])
	var gap := func(w: Weather) -> float: return minf(menu.flight.cloud_base(w.at()), w.values.mixed_to) - w.station
	check(absf(gap.call(high) - gap.call(weather)) < 150.0, "%s: clouds or tops are %.0f m above the ground, in the mountains %.0f m" % [day, gap.call(weather), gap.call(high)])
	for height: float in [STATION + 50.0, STATION + 100.0, STATION + 150.0, STATION]:
		high.lift(height)
	check(high.values == weather.values, "%s: it comes back changed from the mountains" % day)
	var words := " ".join(weather.forecast(menu.flight)) + " / " + weather.lines(menu.flight).replace("\n", ", ")
	if "--show" in OS.get_cmdline_user_args():
		print("%s, %s: %s" % [language, day, words])
	check(words.length() > 20 and not "%" + "d" in words and not "%" + "s" in words, "%s: it says '%s' of '%s'" % [language, words, day])
	var now := weather.at()
	var given: Dictionary = Weather.DAYS[day]
	var layers := GliderFlight.layers_of(now)
	var wanted := int(given.get("middle", 0.0) > 0.0) + int(given.get("high", 0.0) > 0.0)
	check(layers.size() == wanted, "%s: %d layers of cloud, not %d" % [day, layers.size(), wanted])
	for layer in layers:
		check(layer.x > now.mixed_to + 500.0, "%s: a layer at %.0f m touches the thermals" % [day, layer.x])
