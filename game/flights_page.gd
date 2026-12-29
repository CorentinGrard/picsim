class_name FlightsPage
extends VBoxContainer
## Lists the flights that were kept, and brings in those of real flight recorders.

## Shows a flight again. `about` describes it, with `glider`, `people`, `water`, `begin` of its hour and its `weather`.
signal watch(about: Dictionary)
## Something must be said to the player.
signal told(title: String, words: String)

var logbook: Logbook
var flight: GliderFlight
var gliders: GliderPage
var weather: WeatherPanel
var _list := ItemList.new()
var _about := Label.new()
var _choices := VBoxContainer.new()
var _glider := OptionButton.new()
var _air := OptionButton.new()
var _go: Button
var _delete: Button
var _flights: Array[Dictionary] = []
var _asked := AcceptDialog.new()
var _keep: Button


func build(new_logbook: Logbook, new_flight: GliderFlight, new_gliders: GliderPage, new_weather: WeatherPanel) -> Control:
	logbook = new_logbook
	flight = new_flight
	gliders = new_gliders
	weather = new_weather
	add_theme_constant_override("separation", 12)
	_list.custom_minimum_size.y = 250
	_list.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_list.item_selected.connect(func(_i: int) -> void: _describe())
	_list.item_activated.connect(func(_i: int) -> void: _watch())
	add_child(_list)
	_about.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_about.custom_minimum_size.y = 52
	add_child(_about)
	add_child(_choices)
	for known: Dictionary in flight.gliders():
		_glider.add_item(known.name)
		_glider.set_item_metadata(-1, known.id)
	_glider.fit_to_longest_item = false
	Look.row(_choices, "Shown as", 240.0).add_child(_glider)
	_air.add_item("The weather of that day, from the internet")
	_air.add_item("The weather chosen for the next flight")
	Look.row(_choices, "Air around it", 240.0).add_child(_air)
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 12)
	add_child(buttons)
	_go = Look.button(buttons, "Watch", _watch, "eye", true)
	Look.button(buttons, "Bring in an IGC file…", _choose_file, "file-up")
	Look.button(buttons, "Open the folder", _open_folder, "folder-open")
	_delete = Look.button(buttons, "Delete", _ask_to_delete, "trash-2")
	_asked.ok_button_text = "Move to the bin"
	_asked.get_ok_button().theme_type_variation = Look.DANGER_BUTTON
	_keep = _asked.add_cancel_button("Keep it")
	_asked.confirmed.connect(_throw_away)
	add_child(_asked)
	return self


## Reads the folder again.
func refresh(select := "") -> void:
	_flights = logbook.flights(flight)
	_list.clear()
	for about in _flights:
		_list.add_item(_line(about))
		if about.path == select:
			_list.select(_list.item_count - 1)
	if not _flights.is_empty() and _list.get_selected_items().is_empty():
		_list.select(0)
	if not _flights.is_empty():
		_list.ensure_current_is_visible()
	_describe()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and logbook != null and is_visible_in_tree():
		refresh()


static func _line(about: Dictionary) -> String:
	var date := "%04d-%02d-%02d" % [about.date[0], about.date[1], about.date[2]] if about.date.size() == 3 else "?"
	var line := "%s   %s UTC   %s   %s" % [date, clock(about.hour), length_of(about.length), about.name]
	if about.has("recorded"):
		return line + "   " + Words.say("real flight")
	return line + ("   " + Words.say(about.lesson) if about.get("lesson", "") != "" else "")


## Hours as they are read on a clock.
static func clock(hour: float) -> String:
	var minutes := roundi(fposmod(hour, 24.0) * 60.0) % 1440
	return "%02d:%02d" % [minutes / 60, minutes % 60]


static func length_of(seconds: float) -> String:
	return "%d h %02d" % [int(seconds) / 3600, int(seconds) / 60 % 60] if seconds >= 3600.0 else "%d min" % maxi(roundi(seconds / 60.0), 1)


func _chosen() -> Dictionary:
	var at := _list.get_selected_items()
	return {} if at.is_empty() else _flights[at[0]]


func _describe() -> void:
	var about := _chosen()
	_choices.visible = about.has("recorded")
	_go.disabled = about.is_empty() or not about.get("known", true)
	_delete.disabled = about.is_empty()
	if about.is_empty():
		_about.text = Words.say("No flights yet. Each flight longer than a minute is kept here by itself. Bring in the IGC file of a real flight, or drop it on the window, to see it here in the same air.")
		return
	var words := []
	if about.has("recorded"):
		if about.pilot != "":
			words.append(about.pilot)
		if about.registration != "":
			words.append(about.registration)
		words.append(Words.say("up to %d m", about.highest))
		if not about.known:
			words = [Words.say("This flight is not above the terrain that you have.")]
		var same: String = about.id if about.id != "" else gliders.chosen()
		for i in _glider.item_count:
			if _glider.get_item_metadata(i) == same:
				_glider.select(i)
		# Without a date, nobody knows its weather.
		_air.set_item_disabled(0, about.date.size() != 3)
		if about.date.size() != 3:
			_air.select(1)
	else:
		words.append(about.get("place", ""))
		words.append(Words.say("up to %d m", about.get("highest", 0.0)))
		words.append(Words.say("wind %d° %d km/h, %d °C", [about.weather.wind_from, about.weather.wind_speed, about.weather.temperature]))
	_about.text = "   ·   ".join(words.filter(func(w: String) -> bool: return w != ""))


func _watch() -> void:
	if _go.disabled:
		return
	var about := _chosen().duplicate(true)
	if about.has("recorded"):
		about.glider = _glider.get_selected_metadata()
		about.people = 0.0
		about.water = 0.0
		about.that_day = _air.selected == 0
		about.weather = WeatherPanel.beginning(weather.weather(), about.hour)
	watch.emit(about)


func _choose_file() -> void:
	var ask := FileDialog.new()
	ask.file_mode = FileDialog.FILE_MODE_OPEN_FILES
	ask.access = FileDialog.ACCESS_FILESYSTEM
	ask.use_native_dialog = true
	ask.filters = ["*.igc,*.IGC;" + Words.say("Flights of flight recorders")]
	ask.files_selected.connect(bring_in)
	ask.visibility_changed.connect(func() -> void:
		if not ask.visible:
			ask.queue_free())
	add_child(ask)
	ask.popup_centered_ratio(0.7)


## Copies these files to the other flights.
func bring_in(paths: PackedStringArray) -> void:
	var last := ""
	var wrong := []
	for path in paths:
		var here := logbook.import(path, flight)
		if here == "":
			wrong.append(path.get_file())
		else:
			last = here
	refresh(last)
	if not wrong.is_empty():
		told.emit(Words.say("Not a flight"), Words.say("No flight could be read in:") + "\n" + "\n".join(wrong))


func _open_folder() -> void:
	DirAccess.make_dir_recursive_absolute(logbook.folder)
	OS.shell_open(logbook.folder)


func _ask_to_delete() -> void:
	_asked.title = Words.say("Delete")
	_asked.dialog_text = Words.say("Move this flight to the bin of the computer?") + "\n" + _line(_chosen())
	_asked.popup_centered()
	# The answer that changes nothing comes first.
	_keep.grab_focus()


func _throw_away() -> void:
	if not Logbook.throw_away(_chosen().path):
		told.emit(Words.say("Delete"), Words.say("The flight could not be moved to the bin."))
	refresh()
