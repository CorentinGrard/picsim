class_name Menu
extends CanvasLayer
## Everything between two flights: main page, preparing a flight, settings, controls, credits, and the pause.
## The landscape stays visible behind it.

signal fly
signal resumed
signal restarted
signal left
## A page needs more room than it seemed to before it was shown.
signal grown
## The player wants to see the present flight again.
signal watched
## The player wants to take a lesson.
signal taught(lesson: Dictionary)

var settings: Settings
var gliders: GliderPage
var weather: WeatherPanel
var starts: StartPage
var rig_page := ControlsPage.new()
var flights := FlightsPage.new()
var lessons: LessonsPage
var debrief := DebriefPage.new()
## Whether there is a flight to see again.
var can_watch := false:
	set(value):
		can_watch = value
		_watch_button.visible = value
var _watch_button: Button
## Pages by name, and the way back from each.
var _pages := {}
var _trail: Array[String] = []
var _root := Control.new()
var _summary := Label.new()
var _tabs := TabContainer.new()
var _controls := Look.text("")
var _credits := Look.text("")


## Builds the pages. `flight` answers questions about gliders and weather.
## `place` is the latitude and longitude of the middle of the terrain, and `station` the height of the ground there.
func build(new_settings: Settings, flight: GliderFlight, place: Array, station: float, runways: Array, rig: Rig, logbook: Logbook, service: RealWeather) -> void:
	settings = new_settings
	layer = 5
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.theme = Look.theme()
	add_child(_root)
	_pages.main = _main_page()
	gliders = GliderPage.new()
	weather = WeatherPanel.new()
	starts = StartPage.new()
	_pages.flight = _flight_page()
	gliders.build(settings)
	weather.flight = flight
	weather.service = service
	weather.place = place
	weather.station = station
	weather.build(settings)
	starts.build(settings, runways)
	_pages.settings = _framed("Settings", Look.scrolled(SettingsPage.new().build(settings)), 900)
	var controls := TabContainer.new()
	for part: Array in [["Stick, pedals and levers", Look.scrolled(rig_page.build(rig, settings))], ["Keys and mouse", Look.scrolled(_controls)]]:
		part[1].name = part[0]
		controls.add_child(part[1])
	_pages.controls = _framed("Controls", controls, 1100)
	_pages.flights = _framed("Flights", flights.build(logbook, flight, gliders, weather), 1000)
	flights.told.connect(tell)
	weather.told.connect(tell)
	lessons = LessonsPage.new()
	_pages.lessons = _framed("Lessons", lessons.build(settings, func() -> String:
		return Words.say("With the glider and the airfield of your last flight:") + " %s   ·   %s" % [gliders.summary(), starts.runway().get("name", "")]), 900)
	lessons.chosen.connect(func(lesson: Dictionary) -> void: taught.emit(lesson))
	_pages.debrief = _framed("", debrief.build(), 1080, false)
	debrief.again.connect(func() -> void: restarted.emit())
	debrief.watched.connect(func() -> void: watched.emit())
	debrief.resumed.connect(func() -> void: resumed.emit())
	debrief.left.connect(func() -> void: left.emit())
	_pages.credits = _framed("Credits", Look.scrolled(_credits), 1000)
	_pages.pause = _pause_page()
	for page: Control in _pages.values():
		page.visible = false
		page.minimum_size_changed.connect(func() -> void:
			if page.is_visible_in_tree():
				grown.emit())
		page.set_anchors_preset(Control.PRESET_FULL_RECT)
		_root.add_child(page)
	for part in [gliders, weather, starts]:
		part.changed.connect(_sum_up)
	_sum_up()
	visible = false


## Gives the long texts, and finds the words again that depend on numbers, when the language changes.
func reword(controls: String, credits: String) -> void:
	_controls.text = controls
	_credits.text = credits
	for bar: HSlider in _root.find_children("*", "HSlider", true, false):
		if bar.has_meta("label"):
			bar.get_meta("label").text = bar.get_meta("shown").call(bar.value)
	_sum_up()


## Room that the largest page takes before words are enlarged.
func needed() -> Vector2:
	var most := Vector2.ONE
	for page: Control in _pages.values():
		most = most.max(page.get_combined_minimum_size())
	return most


func is_open() -> bool:
	return visible


func open(page: String) -> void:
	visible = true
	_trail = [page]
	_show()


func close() -> void:
	visible = false
	gliders.show_preview(false)


## Shows a few words that must be read.
func tell(title: String, words: String) -> void:
	var box := AcceptDialog.new()
	box.title = title
	box.dialog_text = words
	box.theme = _root.theme
	add_child(box)
	box.popup_centered()


## Goes back by one page. Returns false when there is nowhere to go.
func back() -> bool:
	if rig_page.cancel():
		return true
	if _trail.size() < 2:
		return false
	_trail.pop_back()
	_show()
	return true


func show_flights() -> void:
	# Before the page opens, so that the keyboard starts where it can do something.
	flights.refresh()
	if _trail[-1] != "flights":
		_go("flights")


func show_lessons() -> void:
	lessons.refresh()
	_go("lessons")


func theme() -> Theme:
	return _root.theme


func _go(page: String) -> void:
	_trail.append(page)
	_show()


func _show() -> void:
	for page: String in _pages:
		_pages[page].visible = page == _trail[-1]
	gliders.show_preview(_trail[-1] == "flight")
	# So that arrows and Enter work without a mouse.
	var first := Look.first_button(_pages[_trail[-1]])
	if first:
		first.grab_focus.call_deferred()


# --- Pages ----------------------------------------------------------------------------------------------

func _main_page() -> Control:
	var page := Control.new()
	page.add_child(Look.shade())
	var side := Look.around(56, 40)
	side.set_anchors_preset(Control.PRESET_LEFT_WIDE)
	side.custom_minimum_size.x = 440
	page.add_child(side)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 10)
	rows.alignment = BoxContainer.ALIGNMENT_CENTER
	side.add_child(rows)
	rows.add_child(Look.label("PicSim", Look.TITLE))
	var under := Look.label("Gliding in simulated air")
	under.modulate = Look.SOFT
	rows.add_child(under)
	rows.add_child(Look.gap(24))
	_line(rows, "Fly", func(): _go("flight"), "play", true)
	_line(rows, "Lessons", show_lessons, "graduation-cap")
	_line(rows, "Flights", show_flights, "history")
	_line(rows, "Settings", func(): _go("settings"), "settings")
	_line(rows, "Controls", func(): _go("controls"), "gamepad-2")
	_line(rows, "Credits", func(): _go("credits"), "info")
	_line(rows, "Quit", func(): get_tree().quit(), "log-out")
	var version := Look.label(ProjectSettings.get_setting("application/config/version"), Look.SMALL)
	version.modulate = Look.FAINT
	rows.add_child(version)
	return page


func _pause_page() -> Control:
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 10)
	_line(rows, "Resume", func(): resumed.emit(), "play", true)
	_watch_button = _line(rows, "Watch this flight", func(): watched.emit(), "eye")
	_line(rows, "Same flight again", func(): restarted.emit(), "rotate-ccw")
	_line(rows, "Another flight", func(): _go("flight"), "cloud-sun")
	_line(rows, "Settings", func(): _go("settings"), "settings")
	_line(rows, "Controls", func(): _go("controls"), "gamepad-2")
	_line(rows, "Main menu", func(): left.emit(), "arrow-left")
	_line(rows, "Quit", func(): get_tree().quit(), "log-out")
	return _framed("Paused", rows, 400, false)


## A button in a column of them, where icons stand below each other.
static func _line(parent: Control, words: String, action: Callable, sign_beside: String, next := false) -> Button:
	var button := Look.button(parent, words, action, sign_beside, next)
	button.alignment = HORIZONTAL_ALIGNMENT_LEFT
	button.size_flags_horizontal = Control.SIZE_FILL
	if next:
		button.custom_minimum_size.y = 58
	return button


func _flight_page() -> Control:
	var page := Look.around(30, 24)
	var frame := Look.glass(PanelContainer.new())
	page.add_child(frame)
	var rows := Look.rows(frame, 24, 14)
	_tabs.size_flags_vertical = Control.SIZE_EXPAND_FILL
	# The largest of them decides how large words may be.
	_tabs.use_hidden_tabs_for_min_size = true
	rows.add_child(_tabs)
	for part: Array in [["Glider", gliders], ["Weather", weather], ["Start", starts]]:
		part[1].name = part[0]
		_tabs.add_child(part[1])
	var bottom := HBoxContainer.new()
	bottom.add_theme_constant_override("separation", 16)
	rows.add_child(bottom)
	Look.button(bottom, "Back", back, "arrow-left")
	_summary.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_summary.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_summary.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	bottom.add_child(_summary)
	Look.button(bottom, "Fly", func(): fly.emit(), "play", true)
	return page


func _sum_up() -> void:
	_summary.text = "%s   ·   %s   ·   %s" % [gliders.summary(), weather.summary(), starts.summary()]


func _framed(title: String, inside: Control, width: float, with_back := true) -> Control:
	var page := CenterContainer.new()
	var frame := Look.glass(PanelContainer.new())
	frame.custom_minimum_size.x = width
	page.add_child(frame)
	var rows := Look.rows(frame, 32, 16)
	if title != "":
		rows.add_child(Look.label(title, Look.HEADING))
	rows.add_child(inside)
	if with_back:
		Look.start_at(Look.button(rows, "Back", back, "arrow-left"))
	return page
