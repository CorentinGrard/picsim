extends SceneTree
## Tries the page where instruments are chosen: puts, swaps and takes out, goes back, keeps the player's own panel, and reads
## those of others, also damaged ones. Needs no display:
##
##     godot --headless --path game -s tests/panels.gd

const PLACE := [43.8017, 3.7825]

var checks := 0
var wrong := 0
var folder := OS.get_temp_dir().path_join("picsim-panels-%d" % OS.get_process_id())
var menu := Menu.new()
var page: PanelPage


func _expect(what: bool, else_say: String) -> void:
	checks += 1
	if not what:
		wrong += 1
		print("WRONG: ", else_say)


func _initialize() -> void:
	await process_frame
	# As small as a window can be.
	root.size = Vector2i(1280, 720)
	_check_ready_made()
	_check_units()
	var settings := Settings.new(folder.path_join("settings.cfg"))
	var rig := Rig.new()
	rig.list = func() -> Array: return []
	root.add_child(rig)
	rig.use(settings)
	var weather := RealWeather.new(folder)
	root.add_child(weather)
	menu.panels = Panels.new(settings, folder.path_join("panels"))
	root.add_child(menu)
	var runways := [{name = "13/31", ends = [[43.8035, 3.7790], [43.7990, 3.7870]], surface = "grass", width = 40.0}]
	menu.build(settings, GliderFlight.new(), PLACE, 180.0, runways, rig, Logbook.new(folder), weather)
	page = menu.panel
	for id: String in ["twin3", "ls4"]:
		await _try(id)
	await _try_files()
	await _try_airspaces()
	for made: Node in [menu, weather, rig]:
		made.queue_free()
	await process_frame
	_remove(folder)
	print("panels: %s" % ("%d wrong" % wrong if wrong or checks == 0 else "ok, %d checks" % checks))
	quit(1 if wrong or checks == 0 else 0)


## Needles point to the same thing in all units: 100 km/h is 54 knots, 10 knots are 5.14 m/s, and 1000 feet are 304.8 m.
func _check_units() -> void:
	var faces := Instruments.new()
	var flight := GliderFlight.new()
	flight.choose("ls4", 0.0, 0.0)
	faces.describe(flight.speed_marks(), "LS4", 472.0)
	var used: Array[String] = ["airspeed", "airspeed@kt", "vane", "vane@kt", "averager@kt", "altimeter@ft", "turn"]
	faces.use(used)
	faces._go_to("airspeed@kt", faces)
	# The scale of the LS4 goes from 20 to 160 knots, over 315 degrees.
	var knots := func(kmh: float) -> float: return 20.0 + (rad_to_deg(faces._airspeed_angle(kmh)) - 22.0) / 315.0 * (faces._last_speed() - 20.0)
	_expect(faces._last_speed() == 160.0 and absf(knots.call(100.0) - 54.0) < 0.1 and absf(knots.call(270.0) - 145.8) < 0.1, "100 km/h are shown as %.1f knots" % knots.call(100.0))
	faces._go_to("vane@kt", faces)
	_expect(absf(rad_to_deg(faces._climb_angle(5.1444)) - 60.0) < 0.1 and absf(rad_to_deg(faces._climb_angle(-2.5722)) + 165.0) < 0.1, "10 knots of climb are not at the end of the scale")
	_expect(faces._climb_words(1.0) == "+1.9", "1 m/s is written as %s knots" % faces._climb_words(1.0))
	faces._go_to("vane", faces)
	_expect(absf(rad_to_deg(faces._climb_angle(5.0)) - 60.0) < 0.1 and faces._climb_words(-1.04) == "-1.0", "5 m/s are not at the end of the scale")
	_expect(absf(1000.0 * Instruments.FOOT - 304.8) < 0.001, "a foot is not a foot")
	faces.free()


static func _remove(there: String) -> void:
	for sub in DirAccess.get_directories_at(there):
		_remove(there.path_join(sub))
	for file in DirAccess.get_files_at(there):
		DirAccess.remove_absolute(there.path_join(file))
	DirAccess.remove_absolute(there)


## Every glider may fly with those that come with the game: they have what the law wants, and each instrument fits.
func _check_ready_made() -> void:
	for board: String in ["twin3", "ls4", "ka8", "sgs233", "m200"]:
		var holes := {}
		for key: String in Panels.NAMES:
			var panel := Panels.ready_made(board, key)
			_expect(panel != null and panel.title == Panels.NAMES[key] and panel.board == board, "%s: the panel %s is not what it says" % [board, key])
			if holes.is_empty():
				for place: String in panel.places:
					holes[place] = true
			_expect(panel.places.keys().all(func(place: String) -> bool: return holes.has(place)) and panel.places.size() == holes.size(), "%s: %s forgets a place" % [board, key])
			for seat: String in ["front", "back"] if board == "twin3" else ["front"]:
				for needed: String in ["airspeed", "altimeter"]:
					_expect(panel.places.keys().any(func(place: String) -> bool: return place.begins_with(seat) and panel.places[place].kind == needed), "%s: %s has no %s in the %s seat" % [board, key, needed, seat])


func _open(id: String) -> void:
	menu.open("glider")
	page.start(menu.plan.with_id(id))
	menu.go("panel")
	await process_frame
	await process_frame


## Those of a gamepad, which are also those of the panel of a real cockpit.
func _press(button: JoyButton) -> void:
	for down: bool in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button
		event.pressed = down
		root.push_input(event)
		# It becomes a key, which arrives with the next picture.
		await process_frame
		await process_frame


## The flight computer in the board, for gliders that have a board for it. Some places are then gone, and come back.
func _check_in_board(id: String, page: PanelPage) -> void:
	var room := page._model.cockpit.room_for_computer()
	_expect(room.is_empty() == (id != "twin3"), "%s: %s make room for the computer" % [id, room])
	if room.is_empty():
		return
	var kinds := room.map(func(place: String) -> String: return _kind(place))
	page._set_what("side", "board")
	_expect(FlightComputer.on_panel(page._panel).screen == FlightComputer.IN_BOARD and page._model.cockpit.arm().position.x == 0.0, id + ": the computer is not in the board")
	_expect(room.all(func(place: String) -> bool: return not page._places.has(place) or page._places[place].is_queued_for_deletion()), id + ": there are buttons for places that are gone")
	# Another screen has no hole there.
	page._set_what("screen", "7 wide")
	_expect(FlightComputer.on_panel(page._panel).side == "right" and room.map(func(place: String) -> String: return _kind(place)) == kinds, id + ": a larger screen doesn't bring the usual board back")
	# Back to a board that lacks the chosen place.
	page._choose(room[0])
	page._step_back()
	_expect(page._place == "front_arm" and FlightComputer.on_panel(page._panel).side == "board", id + ": undo chose a place that is gone")
	page._set_what("side", "left")


## Without mouse and keyboard: to the next place, into the shelf, and another instrument from there.
func _try_buttons(id: String) -> void:
	var from := page._first_place()
	page._places[from].grab_focus()
	await _press(JOY_BUTTON_DPAD_RIGHT)
	var there := root.gui_get_focus_owner() as PanelPlace
	_expect(there != null and there.place != from, id + ": a button doesn't lead to the next place")
	if there == null:
		return
	await _press(JOY_BUTTON_A)
	await process_frame
	var had := _kind(there.place)
	_expect(page._place == there.place and page._grid.is_ancestor_of(root.gui_get_focus_owner()), id + ": a button doesn't open the shelf")
	# What fits on the arm takes one row only, and nothing is there, which comes last.
	await _press(JOY_BUTTON_DPAD_DOWN if page._cards.size() > page._grid.columns else JOY_BUTTON_DPAD_LEFT)
	await _press(JOY_BUTTON_A)
	_expect(_kind(there.place) != had, id + ": a button doesn't put another instrument there")
	while not page._before.is_empty():
		page._step_back()


func _kind(place: String) -> String:
	return page._panel.places[place].kind


func _try(id: String) -> void:
	await _open(id)
	var holes: Dictionary = page._model.cockpit.holes
	_expect(menu.page() == "panel" and page._key == "delivered", id + ": the page doesn't open with the panel that was delivered")
	for place: String in holes:
		_expect(InstrumentPanel.fits(page._panel.places.get(place, {kind = "blank"}).kind, holes[place].size), "%s: what is in %s doesn't fit" % [id, place])
		_expect(place.begins_with("front") == page._places.has(place), "%s: %s can%s be touched" % [id, place, "" if page._places.has(place) else "not"])
	var room := Rect2(Vector2.ZERO, page.size)
	var shelf := page.size.x - PanelPage.SHELF
	for place: String in page._places:
		var box: Rect2 = page._places[place].get_rect()
		_expect(room.encloses(box) and box.end.x < shelf and box.size.x > 20.0, "%s: %s lies at %s" % [id, place, box])
	# Arrow keys lead to every place.
	var reached := [page._first_place()]
	for place: String in reached:
		for side in 4:
			var other := page._places[place].get_node_or_null(page._places[place].get_focus_neighbor(side)) as PanelPlace if page._places[place].get_focus_neighbor(side) else null
			if other and not other.place in reached:
				reached.append(other.place)
	_expect(reached.size() == page._places.size(), "%s: arrow keys only lead to %s" % [id, reached])
	_expect(page.first() == page._places[page._first_place()], id + ": the keyboard doesn't start on the board")
	await _try_buttons(id)
	# Two of a kind of hole.
	var round := holes.keys().filter(func(place: String) -> bool: return place.begins_with("front") and holes[place].size == "80")
	var a: String = round[0]
	var b: String = round[1]
	var was := [_kind(a), _kind(b)]
	page._places[b]._drop_data(Vector2.ZERO, {instrument = page._places[a].there, from = a})
	_expect([_kind(a), _kind(b)] == [was[1], was[0]] and page._key == Panels.OWN, id + ": two instruments don't change places")
	_expect(page._place == b, id + ": what was moved is not what is chosen")
	# From a wide hole into a narrow one that takes it, and what was there goes the other way.
	var narrow: String = holes.keys().filter(func(place: String) -> bool: return place.begins_with("front") and holes[place].size == "57")[0]
	_expect(not page._places[narrow].takes({instrument = {kind = "airspeed"}, from = ""}), id + ": a wide instrument goes into a narrow hole")
	_expect(page._places[a].takes({instrument = {kind = "clock"}, from = ""}), id + ": a narrow instrument doesn't go into a wide hole")
	page._put(a, {kind = "clock"})
	_expect(_kind(a) == "clock" and page._model.cockpit.panel == page._panel, id + ": the board doesn't show the new instrument")
	page._put(narrow, page._there_in(a), a)
	_expect(_kind(narrow) == "clock", id + ": the clock doesn't go into its own hole")
	page._put(b, PanelPage.NOTHING)
	_expect(_kind(b) == "blank", id + ": nothing can be taken out")
	# The warning, when there is neither.
	for place: String in holes:
		if place.begins_with("front") and _kind(place) == "airspeed":
			page._put(place, PanelPage.NOTHING)
	_expect(page._missing.text.contains("airspeed"), id + ": nobody says that the airspeed is missing")
	# The computer: its screen and its side.
	page._put("front_arm", {kind = "computer", screen = "5 wide", side = "right", light = 0.85})
	page._choose("front_arm")
	_expect(not page._instead.visible and page._model.cockpit.arm() != null, id + ": no computer on the arm")
	page._set_what("screen", "7 wide")
	page._set_what("side", "left")
	_expect(FlightComputer.on_panel(page._panel).screen == "7 wide" and page._model.cockpit.arm().position.x < 0.0, id + ": the computer doesn't change its screen and its side")
	_check_in_board(id, page)
	var before := page._before.size()
	page._shine(0.5)
	page._shine(0.6)
	_expect(page._before.size() == before + 1 and FlightComputer.on_panel(page._panel).light == 0.6, id + ": the slider makes a change of each step")
	# Units: the same instrument, in the ones that the player reads.
	page._put(a, {kind = "airspeed"})
	page._choose(a)
	page._set_what("unit", "kt")
	_expect(page._panel.face_in(a, holes[a].size) == "airspeed@kt" and page._model.cockpit.faces.used.has("airspeed@kt"), id + ": the airspeed is not in knots")
	_expect(page._model.cockpit.faces.in_knots, id + ": the plate with the speeds is not in the unit of the airspeed indicator")
	_expect(FlightComputer._units_on(page._panel) == {"SpeedUnit" = "5"}, id + ": XCSoar has other units than the dials")
	page._set_what("unit", "km/h")
	_expect(page._panel.face_in(a, holes[a].size) == "airspeed" and not page._model.cockpit.faces.in_knots and FlightComputer._units_on(page._panel).is_empty(), id + ": the airspeed stays in knots")
	# All the way back.
	while not page._before.is_empty():
		page._step_back()
	_expect(page._key == "delivered" and page._panel.places == Panels.as_delivered(id).places, id + ": undo doesn't lead back to the start")
	# Leaving with changes asks, and forgets them.
	page._put(b, PanelPage.NOTHING)
	menu.escape()
	_expect(menu._question != null and menu.page() == "panel", id + ": the page is left without a question")
	await process_frame
	menu.drop_question()
	page._keep()
	_expect(menu.page() == "glider" and menu.panels.key_of(id) == Panels.OWN and menu.panels.chosen(id).places[b].kind == "blank", id + ": the panel is not kept")
	# With an own panel already there, a change to another one asks first.
	await _open(id)
	_expect(page._key == Panels.OWN, id + ": the page forgets which panel was chosen")
	page._take_ready("vintage")
	page._put(b, {kind = "vane"} if _kind(b) != "vane" else {kind = "clock"})
	_expect(menu._question != null and page._key == "vintage", id + ": the player's own panel is replaced without a question")
	menu.drop_question()
	page._take_ready(Panels.OWN)
	_expect(_kind(b) == "blank", id + ": the player's own panel is gone")
	menu.close()


## Files with airspaces for the flight computer: only real ones, and each can be taken out again.
func _try_airspaces() -> void:
	menu.computer.folder = folder.path_join("computer")
	var there := folder.path_join("sky")
	DirAccess.make_dir_recursive_absolute(there)
	for one: Array in [["Sky | of 2026.TXT", "* 2026\r\nAC D\r\nAN CTR\r\nAL SFC\r\nAH 3000ft\r\n", true], ["recipe.txt", "Flour, eggs", false], ["empty.air", "", false], ["map.zip", "AC D", false]]:
		var file := FileAccess.open(there.path_join(one[0]), FileAccess.WRITE)
		file.store_string(one[1])
		file.close()
		_expect(menu.computer.add_airspace(there.path_join(one[0])) == one[2], "%s is %staken for airspaces" % [one[0], "not " if one[2] else ""])
	_expect(not menu.computer.add_airspace(there.path_join("nowhere.txt")), "a file that is not there is taken for airspaces")
	_expect(menu.computer.airspaces() == PackedStringArray(["Sky _ of 2026.txt"]), "the airspaces are called %s" % menu.computer.airspaces())
	await _open("twin3")
	page._replaces = true
	page._put("front_arm", {kind = "computer"})
	_expect(page._there_in("front_arm").screen == "5 wide", "a computer without a word about its screen has none")
	page._set_up()
	await process_frame
	_expect(page._setup != null and page._setup.is_ancestor_of(root.gui_get_focus_owner()), "the settings of XCSoar don't hold the keyboard")
	menu.escape()
	await process_frame
	_expect(page._setup == null and menu.page() == "panel" and menu._question == null, "Escape doesn't only close the settings of XCSoar")
	menu.computer.drop_airspace("Sky _ of 2026.txt")
	_expect(menu.computer.airspaces().is_empty(), "airspaces can't be taken out")
	menu.close()


func _try_files() -> void:
	var there := folder.path_join("elsewhere")
	DirAccess.make_dir_recursive_absolute(there)
	var friend := Panels.ready_made("ls4", "vintage")
	friend.title = "Anna"
	friend.places.front_4 = {kind = "clock"}
	friend.write(there.path_join("Anna's.panel"))
	await _open("ls4")
	page.add_panels([there.path_join("Anna's.panel")])
	_expect(menu._question == null and page._key == "Anna's.panel" and _kind("front_4") == "clock", "the panel of a friend is not shown")
	page._keep()
	_expect(menu.panels.chosen("ls4").places.front_4.kind == "clock", "the panel of a friend is not kept")
	_expect(menu.panels.key_of("twin3") == Panels.OWN and menu.panels.panel("twin3", "Anna's.panel") == null, "a glider takes the panel of another board")
	# A file with the name of a glider must not replace the player's own panel.
	friend.write(there.path_join("ls4.panel"))
	var own: Dictionary = menu.panels.panel("ls4", Panels.OWN).places
	var key := menu.panels.bring_in(there.path_join("ls4.panel"))
	_expect(key != "" and key != "ls4.panel" and menu.panels.panel("ls4", Panels.OWN).places == own, "the panel of a friend replaces the player's own")
	for words: String in ["", "{", "[]", "{\"format\": \"picsim-panel-1\"}", "{\"format\": \"picsim-panel-1\", \"board\": 3, \"places\": []}"]:
		var file := FileAccess.open(there.path_join("bad.panel"), FileAccess.WRITE)
		file.store_string(words)
		file.close()
		_expect(menu.panels.bring_in(there.path_join("bad.panel")) == "", "a damaged file is taken for a panel: " + words)
	var odd := InstrumentPanel.of({format = InstrumentPanel.FORMAT, board = "ls4", places = {front_1 = {kind = "teapot"}, front_2 = 7, front_99 = {kind = "vane"}, front_arm = {kind = "computer", screen = []}, front_3 = {}}})
	odd.write(folder.path_join("panels/odd.panel"))
	menu.settings.store("panels", {"ls4" = "odd.panel"})
	await _open("ls4")
	_expect(page._key == "odd.panel" and page._there_in("front_1").kind == "blank" and page._there_in("front_3").kind == "blank", "a strange panel is not shown as far as it makes sense")
	for place: String in page._places:
		page._choose(place)
	# A file that is gone.
	DirAccess.remove_absolute(folder.path_join("panels/odd.panel"))
	_expect(menu.panels.key_of("ls4") == "delivered", "a glider has no panel once the file is gone")
	menu.close()
