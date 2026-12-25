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

const ACCENT := Color(0.98, 0.63, 0.20)
const DARK := Color(0.045, 0.060, 0.085, 0.90)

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
var _controls := _text("")
var _credits := _text("")


## Builds the pages. `flight` answers questions about gliders and weather.
## `place` is the latitude and longitude of the middle of the terrain, and `station` the height of the ground there.
func build(new_settings: Settings, flight: GliderFlight, place: Array, station: float, runways: Array, rig: Rig, logbook: Logbook, service: RealWeather) -> void:
	settings = new_settings
	layer = 5
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.theme = _look()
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
	_pages.settings = _framed("Settings", _scrolled(SettingsPage.new().build(settings)), 900)
	var controls := TabContainer.new()
	for part: Array in [["Stick, pedals and levers", _scrolled(rig_page.build(rig, settings))], ["Keys and mouse", _scrolled(_controls)]]:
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
	_pages.credits = _framed("Credits", _scrolled(_credits), 1000)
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
	if _trail[-1] != "flights":
		_go("flights")
	flights.refresh()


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
	var first := _first_button(_pages[_trail[-1]])
	if first:
		first.grab_focus.call_deferred()


static func _first_button(page: Control) -> Button:
	for button: Button in page.find_children("*", "Button", true, false):
		if button.has_meta("first") and not button.disabled:
			return button
	return null


# --- Pages ----------------------------------------------------------------------------------------------

func _main_page() -> Control:
	var page := Control.new()
	var side := PanelContainer.new()
	side.set_anchors_preset(Control.PRESET_LEFT_WIDE)
	side.custom_minimum_size.x = 420
	page.add_child(side)
	var rows := _rows(side, 48, 14)
	rows.alignment = BoxContainer.ALIGNMENT_CENTER
	var title := _label("PicSim", 46)
	rows.add_child(title)
	var under := _label("Gliding in simulated air", 17)
	under.modulate.a = 0.7
	rows.add_child(under)
	rows.add_child(_gap(28))
	_button(rows, "Fly", func(): _go("flight"), true)
	_button(rows, "Lessons", show_lessons)
	_button(rows, "Flights", show_flights)
	_button(rows, "Settings", func(): _go("settings"))
	_button(rows, "Controls", func(): _go("controls"))
	_button(rows, "Credits", func(): _go("credits"))
	_button(rows, "Quit", func(): get_tree().quit())
	var version := _label(ProjectSettings.get_setting("application/config/version"), 14)
	version.modulate.a = 0.5
	rows.add_child(version)
	return page


func _pause_page() -> Control:
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", 12)
	_button(rows, "Resume", func(): resumed.emit(), true)
	_watch_button = _button(rows, "Watch this flight", func(): watched.emit())
	_button(rows, "Same flight again", func(): restarted.emit())
	_button(rows, "Another flight", func(): _go("flight"))
	_button(rows, "Settings", func(): _go("settings"))
	_button(rows, "Controls", func(): _go("controls"))
	_button(rows, "Main menu", func(): left.emit())
	_button(rows, "Quit", func(): get_tree().quit())
	return _framed("Paused", rows, 380, false)


func _flight_page() -> Control:
	var page := MarginContainer.new()
	for side in ["left", "right"]:
		page.add_theme_constant_override("margin_" + side, 30)
	for side in ["top", "bottom"]:
		page.add_theme_constant_override("margin_" + side, 24)
	var frame := PanelContainer.new()
	page.add_child(frame)
	var rows := _rows(frame, 24, 14)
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
	_button(bottom, "Back", back).custom_minimum_size = Vector2(140, 48)
	_summary.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_summary.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_summary.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	bottom.add_child(_summary)
	var go := _button(bottom, "Fly", func(): fly.emit(), true)
	go.custom_minimum_size = Vector2(220, 48)
	return page


func _sum_up() -> void:
	_summary.text = "%s   ·   %s   ·   %s" % [gliders.summary(), weather.summary(), starts.summary()]


func _framed(title: String, inside: Control, width: float, with_back := true) -> Control:
	var page := CenterContainer.new()
	var frame := PanelContainer.new()
	frame.custom_minimum_size.x = width
	page.add_child(frame)
	var rows := _rows(frame, 32, 16)
	if title != "":
		rows.add_child(_label(title, 28))
	rows.add_child(inside)
	if with_back:
		_button(rows, "Back", back, true)
	return page


## For a page that a small window cannot show whole.
static func _scrolled(inside: Control) -> Control:
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.custom_minimum_size.y = 440
	inside.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(inside)
	return scroll


static func _text(words: String) -> Label:
	var label := Label.new()
	label.text = words
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return label


# --- Pieces ---------------------------------------------------------------------------------------------

static func _rows(frame: PanelContainer, margin: int, separation: int) -> VBoxContainer:
	var space := MarginContainer.new()
	for side in ["left", "top", "right", "bottom"]:
		space.add_theme_constant_override("margin_" + side, margin)
	frame.add_child(space)
	var rows := VBoxContainer.new()
	rows.add_theme_constant_override("separation", separation)
	space.add_child(rows)
	return rows


static func _label(words: String, height: int) -> Label:
	var label := Label.new()
	label.text = words
	label.add_theme_font_size_override("font_size", height)
	return label


static func _gap(height: float) -> Control:
	var gap := Control.new()
	gap.custom_minimum_size.y = height
	return gap


static func _button(parent: Control, words: String, action: Callable, first := false) -> Button:
	var button := Button.new()
	button.text = words
	button.custom_minimum_size.y = 46
	button.pressed.connect(action)
	if first:
		button.set_meta("first", true)
	parent.add_child(button)
	return button


static func _box(color: Color, corner: int, margin := 10.0) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = color
	box.set_corner_radius_all(corner)
	box.set_content_margin_all(margin)
	return box


static func _look() -> Theme:
	var theme := Theme.new()
	theme.default_font_size = 17
	theme.set_stylebox("panel", "PanelContainer", _box(DARK, 10, 0))
	var idle := _box(Color(1, 1, 1, 0.07), 6)
	var focus := _box(Color(0, 0, 0, 0), 6)
	focus.draw_center = false
	focus.border_color = ACCENT
	focus.set_border_width_all(2)
	for kind in ["Button", "OptionButton"]:
		theme.set_stylebox("normal", kind, idle)
		theme.set_stylebox("hover", kind, _box(Color(1, 1, 1, 0.16), 6))
		theme.set_stylebox("pressed", kind, _box(ACCENT * Color(1, 1, 1, 0.45), 6))
		theme.set_stylebox("focus", kind, focus)
	theme.set_stylebox("normal", "LineEdit", idle)
	theme.set_stylebox("panel", "ItemList", _box(Color(0, 0, 0, 0.25), 6, 6))
	theme.set_stylebox("selected", "ItemList", _box(ACCENT * Color(1, 1, 1, 0.35), 4, 2))
	theme.set_stylebox("selected_focus", "ItemList", _box(ACCENT * Color(1, 1, 1, 0.45), 4, 2))
	theme.set_stylebox("panel", "TabContainer", _box(Color(0, 0, 0, 0), 0, 14))
	theme.set_stylebox("tab_selected", "TabContainer", _box(ACCENT * Color(1, 1, 1, 0.40), 6, 12))
	theme.set_stylebox("tab_unselected", "TabContainer", _box(Color(1, 1, 1, 0.05), 6, 12))
	theme.set_stylebox("tab_hovered", "TabContainer", _box(Color(1, 1, 1, 0.13), 6, 12))
	theme.set_font_size("font_size", "TabContainer", 19)
	return theme


## A labelled row, for pages with a list of choices.
static func row(parent: Control, words: String, width := 190.0) -> HBoxContainer:
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", 12)
	var label := Label.new()
	label.text = words
	label.custom_minimum_size.x = width
	line.add_child(label)
	parent.add_child(line)
	return line


## A slider in a labelled row. `shown` turns its value into words.
static func slider(parent: Control, words: String, limits: Array, value: float, shown: Callable, action: Callable, width := 215.0) -> HSlider:
	return slider_in(row(parent, words, width), limits, value, shown, action)


## The slider alone, with what it stands at.
static func slider_in(line: Control, limits: Array, value: float, shown: Callable, action: Callable) -> HSlider:
	var bar := HSlider.new()
	bar.min_value = limits[0]
	bar.max_value = limits[1]
	bar.step = limits[2]
	bar.value = value
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	bar.custom_minimum_size.x = 200
	var label := Label.new()
	label.custom_minimum_size.x = 110
	label.text = shown.call(bar.value)
	bar.value_changed.connect(func(v: float) -> void:
		label.text = shown.call(v)
		action.call(v))
	line.add_child(bar)
	line.add_child(label)
	bar.set_meta("label", label)
	bar.set_meta("shown", shown)
	return bar
