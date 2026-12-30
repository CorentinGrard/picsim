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
const FAR := [46.5, 8.3]

## Counts what goes wrong in any script, which Godot only writes to its log.
class Faults extends Logger:
	var count := 0

	func _log_error(_function: String, _file: String, _line: int, _code: String, _why: String, _editor: bool, type: int, _traces: Array[ScriptBacktrace]) -> void:
		if type != ERROR_TYPE_WARNING:
			count += 1


## Whatever disk this runs on.
class Disk extends Shelf:
	func room() -> int:
		return 30_000_000_000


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
	menu.shelf = Disk.new([] as Array[String], [folder] as Array[String])
	menu.catalogue = _lands()
	menu.fetcher = Fetcher.new(menu.shelf)
	menu.add_child(menu.fetcher)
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
	await _choose_land(menu, language)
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


## Two countries. Nobody ever asks the address for anything here.
static func _lands() -> Catalogue:
	var files := {}
	for end: String in Catalogue.ENDS:
		files[end] = [200_000_000, "0".repeat(64)]
	var squares := {}
	for name_of_it in Shelf.around_square(Shelf.name_at(FAR), 3):
		squares[name_of_it] = {whole = files, far = {Shelf.ABOUT: files[Shelf.ABOUT]}}
	var other := {Shelf.name_at([-23.87, 18.0]): {whole = files}}
	return Catalogue.read(JSON.stringify({form = Catalogue.FORM, made = "2026-01-02", newer = "https://example.invalid/catalogue.json", countries = [
		{name = "Switzerland", from = "https://a-rather-long-name.example.invalid/land", chart = "Relief: © swisstopo and Copernicus. Airfields: © OpenStreetMap contributors", squares = squares},
		{name = "Namibia", from = "", squares = other}]}), "LSXX Saint-Martin-de-Londres,46.5,8.3,800\nFYBJ Bitterwasser,-23.87,18.0,2000\n")


## The page of the start, with everything that it may have to say of land.
func _choose_land(menu: Menu, language: String) -> void:
	var page: StartPage = menu.starts
	var fits := func(what: String) -> void:
		await process_frame
		await process_frame
		var takes := page.get_combined_minimum_size()
		check(takes.x <= ROOM.x and takes.y <= ROOM.y, "%s: the page of the start takes %s with %s" % [language, takes, what])
	menu.open("start")
	await fits.call("no land at all")
	check(page._go.disabled == (menu.catalogue.missing([Shelf.name_at(page._place)], menu.shelf).is_empty()) and not page._ways_box.visible, "%s: one can start without any land" % language)
	page._choose(FAR, menu.catalogue.airfields[0])
	await fits.call("a square to choose")
	check(page._go.visible and not page._go.disabled and page._land._size.text != "", "%s: nothing can be downloaded: %s, %s, %d squares" % [language, page._land._size.text, page._land._says.text, page._land.names.size()])
	page._choose_country(menu.catalogue.countries[0])
	await fits.call("a whole country")
	check(page._land.names.size() == 49 and page._go.disabled, "%s: %d squares of a country, larger than any disk, can be downloaded" % [language, page._land.names.size()])
	for words: String in ["bitter", "SAINT martin", Words.say("Switzerland").left(4).to_lower(), "nothing such"]:
		page._search.text = words
		page._find()
		await fits.call("a search for '%s'" % words)
		check((page._found.get_child_count() > 0) and page._found.get_child(0) is Button == (words != "nothing such"), "%s: a search for '%s' finds nothing, or too much" % [language, words])
	page._search.text_submitted.emit("nothing such")
	page._search.text = ""
	page._find()
	page._choose(FAR, menu.catalogue.airfields[0])
	menu.fetcher.keep(menu.catalogue.wanted([Shelf.name_at(FAR)], menu.shelf))
	for state: int in Fetcher.State.values():
		menu.fetcher.state = state
		menu.fetcher.why = Fetcher.DAMAGED if state == Fetcher.State.FAILED else ""
		menu.fetcher.speed = 12.3e6
		menu.fetcher.changed.emit()
		await fits.call("a download in state %d" % state)
	menu.fetcher.state = Fetcher.State.STOPPED
	menu.fetcher.give_up()
	page._choose([-23.87, 18.0], menu.catalogue.airfields[1])
	await fits.call("land that nobody offers")
	check(page._go.disabled and page._land._says.text != "", "%s: land without an address can be downloaded" % language)
	page._choose([0.0, 0.0], {})
	await fits.call("a place without land")
	check(page._go.disabled, "%s: one can fly where there is no land" % language)
	# The coarse form of a square is good enough for the sky, and the fine one also for the ground.
	menu.squares = {Shelf.name_at(FAR): true}
	for shown: Dictionary in [menu.shelf.coarse, menu.shelf.whole]:
		var square := Shelf.Square.new()
		square.about = {files = {}}
		shown[Shelf.name_at(FAR)] = square
		page._choose(FAR, menu.catalogue.airfields[0])
		await fits.call("land to start over")
		check(not page._go.disabled and page._ways.high.visible and page._ways.winch.visible == (shown == menu.shelf.whole), "%s: the page offers the wrong starts" % language)
		page._choose([FAR[0] - 0.1, FAR[1] - 0.1], {})
		await fits.call("a place in the sky")
		check(not page._go.disabled and page._ways.high.chosen and not page._ways.winch.visible and page._name.text.length() > 10, "%s: one cannot start in the sky" % language)
		menu.shelf.coarse.clear()
	await _use_the_mouse(page, language)
	for far: float in [3.0e7, 2.0e6, 4.0e5, 1.5e5, 6.0e4, 5.0e3]:
		page._map.look_at_place(FAR, far)
		await process_frame
	menu.shelf.whole.clear()
	menu.squares = {}


## A click chooses a place in the sky or an airfield, the wheel shows more or less of the world, and pulling chooses nothing.
func _use_the_mouse(page: StartPage, language: String) -> void:
	var map := page._map
	root.size = Vector2i(ROOM)
	map.look_at_place(FAR, 60000.0)
	await process_frame
	await process_frame
	var middle := map.get_global_rect().get_center()
	var press := func(at: Vector2, button: MouseButton, down: bool) -> void:
		var event := InputEventMouseButton.new()
		event.position = at
		event.global_position = at
		event.button_index = button
		event.pressed = down
		root.push_input(event, true)
	for down: bool in [true, false]:
		press.call(middle + Vector2(150, 60), MOUSE_BUTTON_LEFT, down)
	var off := Places.metres(FAR, page._place)
	check(page._field.is_empty() and off.x > 3000.0 and off.y < -1000.0, "%s: a click on the map chooses %s" % [language, page._place])
	var field: Dictionary = map.fields.filter(func(one: Dictionary) -> bool: return Places.metres(one.at, FAR).length() < 1000.0)[0]
	for down: bool in [true, false]:
		press.call(map.global_position + map.spot(field.at), MOUSE_BUTTON_LEFT, down)
	check(page._field == field, "%s: a click on an airfield chooses %s" % [language, page._name.text])
	var before := map.middle
	press.call(middle, MOUSE_BUTTON_LEFT, true)
	for i in 5:
		var pull := InputEventMouseMotion.new()
		pull.position = middle + Vector2(20.0 * (i + 1), 0)
		pull.relative = Vector2(20, 0)
		pull.button_mask = MOUSE_BUTTON_MASK_LEFT
		root.push_input(pull, true)
	press.call(middle + Vector2(100, 0), MOUSE_BUTTON_LEFT, false)
	check(map.middle.x < before.x and page._field == field, "%s: the map cannot be pulled without choosing something else" % language)
	for i in 60:
		press.call(middle, MOUSE_BUTTON_WHEEL_DOWN, true)
	check(map.side == map.size.x, "%s: the wheel does not lead to the whole world: %.0f km" % [language, map.across() / 1000.0])
	for i in 80:
		press.call(middle, MOUSE_BUTTON_WHEEL_UP, true)
	check(absf(map.across() - WorldMap.NEAREST) < 500.0, "%s: the wheel does not lead down to a runway: %.0f km" % [language, map.across() / 1000.0])


## How high the sun stands when a day begins, degrees.
func _sun(place: Array, day: Dictionary) -> float:
	var lean := -deg_to_rad(23.44) * cos(TAU * (day.day + 10.0) / 365.0)
	var turned := deg_to_rad((day.hour - 12.0) * 15.0 + place[1])
	var north := deg_to_rad(place[0])
	return rad_to_deg(asin(sin(north) * sin(lean) + cos(north) * cos(lean) * cos(turned)))


## What is said of a day must agree with itself and with the day.
func _read(menu: Menu, day: String, language: String) -> void:
	var weather := Weather.called(day).bring_to(STATION, PLACE)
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
		high.bring_to(height, PLACE)
	check(high.values == weather.values, "%s: it comes back changed from the mountains" % day)
	# The same day all over the world: the season and the part of the day stay, whatever the calendar and the clock say.
	var lowest := _sun(PLACE, weather.kept())
	for place: Array in [[46.5, 8.3], [-23.9, 18.0], [39.0, -120.0], [-44.5, 170.0], [1.0, 37.0], [61.0, 10.0], [35.0, 139.0], PLACE]:
		var far := Weather.from_kept(weather.kept(), null, STATION, place)
		var kept := far.kept()
		check(far.kind() == day and Weather.title_of(kept) == Words.say(day), "%s: at %s, it takes itself for '%s'" % [day, place, far.title()])
		check(kept.hour >= 0.0 and kept.hour < 24.0 and kept.month >= 1 and kept.month <= 12, "%s: at %s, it begins at %s in month %s" % [day, place, kept.hour, kept.month])
		check(far.values.hour >= far.hours()[0] and far.values.hour <= far.hours()[1], "%s: at %s, it begins at %s, outside %s" % [day, place, far.values.hour, far.hours()])
		check(absf(far.by_the_sun(kept.hour) - weather.values.hour) < 0.5, "%s: at %s, %s is like %s at home" % [day, place, kept.hour, far.by_the_sun(kept.hour)])
		check((kept.month == weather.values.month) == (place[0] > 0.0), "%s: at %s, it is in month %s" % [day, place, kept.month])
		var high_up := _sun(place, kept)
		# In the far north, it stands low in autumn, even at noon.
		check(high_up > minf(0.5 * lowest, 25.0) and high_up > 7.0, "%s: at %s, the sun is %.0f° high at %s UTC, and %.0f° at home" % [day, place, high_up, kept.hour, lowest])
		var back := Weather.from_kept(kept, null, STATION, PLACE)
		check(absf(back.values.hour - weather.values.hour) <= 0.5, "%s: back from %s, it begins at %s" % [day, place, back.values.hour])
		back.values.hour = weather.values.hour
		check(back.values == weather.values, "%s: it comes back changed from %s" % [day, place])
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
