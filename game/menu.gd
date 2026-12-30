class_name Menu
extends CanvasLayer
## Everything between two flights: opens pages, goes back, and asks questions. The landscape stays visible behind it.

## The flight of the `plan` should start.
signal fly
signal resumed
signal restarted
signal left
## Something on the page takes more room than before.
signal grown
## The player wants to see the present flight again, or one from the logbook.
signal watched
signal replay_wanted(about: Dictionary)
## The player wants to take a lesson, or the one after the last.
signal taught(lesson: Dictionary)
signal lesson_wanted
## The player wants to fly from this place, whose land has to be opened first.
signal land_wanted(place: Array)
## The start is chosen, and there is no page to go back to: the game had no land until now.
signal start_chosen
## Land was deleted, or other land was found.
signal land_changed
## Another page is shown, by name.
signal turned(page: String)

const SLIDES := 0.2

var settings: Settings
var flight: GliderFlight
var rig: Rig
var logbook: Logbook
var panels: Panels
var computer: FlightComputer
var land: Land
## The land on this computer, that which can be downloaded, and what brings it.
var shelf: Shelf
var catalogue: Catalogue
var fetcher: Fetcher
var finer: FinerImages
## The names of the squares that are open, none for loose tiles, and who made what their charts show.
var squares := {}
var chart_credits := []
var pictures := GliderPictures.new()
## Knows whether air is ready, and how long it takes.
var work: AirWork
## The last flight, which the first page starts again, and the next one, which other pages change.
var last := Plan.new()
var plan := Plan.new()
var weather := WeatherPage.new()
var gliders := GliderPage.new()
var panel := PanelPage.new()
var compare := ComparePage.new()
var starts := StartPage.new()
var rig_page := ControlsPage.new()
var flights := FlightsPage.new()
var lessons := LessonsPage.new()
var debrief := DebriefPage.new()
var landed := LandedPage.new()
var waiting := WaitingPage.new()
var credits := CreditsPage.new()
## Whether there is a flight to see again, how high it was, and with what: `name` of the glider and `title` of the day.
var can_watch := false
var highest := 0.0
var flown := {}
## Pages by name, and the way back from each.
var _pages := {}
var _trail: Array[String] = []
var _root := Control.new()
var _question: Question
var _moves: Tween
## The pages float on a panel in a headset. There, nothing moves by itself, and soft words need something dark behind
## them, because the panel lets the bright sky through.
var on_panel := false:
	set(value):
		on_panel = value
		_backing.visible = value
var _backing := ColorRect.new()


## Builds the pages. `flight` answers questions about gliders and weather.
## `place` is the latitude and longitude of the middle of the terrain, and `station` the height of the ground there.
func build(new_settings: Settings, new_flight: GliderFlight, place: Array, station: float, runways: Array, new_rig: Rig, new_logbook: Logbook, service: RealWeather, new_work: AirWork = null) -> void:
	settings = new_settings
	flight = new_flight
	rig = new_rig
	logbook = new_logbook
	work = new_work if new_work else AirWork.new(settings, flight)
	if panels == null:
		panels = Panels.new(settings, ProjectSettings.globalize_path("user://panels"))
	if computer == null:
		computer = FlightComputer.new()
		add_child(computer)
	if shelf == null:
		shelf = Shelf.new()
	if catalogue == null:
		catalogue = Catalogue.new()
	if fetcher == null:
		fetcher = Fetcher.new(shelf)
		add_child(fetcher)
	if finer == null:
		finer = FinerImages.new(null, new_settings)
		add_child(finer)
	land = Land.of(flight)
	last.is_land = is_open_land
	last.use(settings, flight, service, place, station, runways)
	plan = last.copy()
	layer = 5
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.theme = Look.theme()
	add_child(_root)
	add_child(pictures)
	_backing.color = Color(Look.GLASS, 0.93)
	_backing.set_anchors_preset(Control.PRESET_FULL_RECT)
	_backing.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_backing.visible = on_panel
	_root.add_child(_backing)
	_pages = {home = HomePage.new(), first = FirstPage.new(), flight = FlightPage.new(), glider = gliders, panel = panel, compare = compare, weather = weather, values = ValuesPage.new(), date = DatePage.new(),
		start = starts, waiting = waiting, lessons = lessons, debrief = debrief, flights = flights, settings = SettingsPage.new(), controls = rig_page, credits = credits, pause = PausePage.new(), landed = landed}
	for page: Page in _pages.values():
		page.menu = self
		page.minimum_size_changed.connect(func() -> void:
			if page.is_visible_in_tree():
				grown.emit())
		_root.add_child(page)
	settings.changed.connect(func(key: String) -> void:
		if key == "blur":
			Look.blur(_root, settings.value("blur")))
	Look.blur(_root, settings.value("blur"))
	visible = false


## Other land is open now. The next flight stays as it was planned, as far as that is possible there.
func use_land(place: Array, station: float, runways: Array, new_squares: Dictionary, charts: Array) -> void:
	land = Land.of(flight)
	squares = new_squares
	chart_credits = charts
	last.use(settings, flight, last.service, place, station, runways)
	plan.move(place, station, runways)


## No land is open any more.
func lose_land() -> void:
	land = Land.new()
	squares = {}
	chart_credits = []
	for one: Plan in [last, plan]:
		one.fields = []


## Whether a flight can start over a place in the land that is open.
func is_open_land(place: Array) -> bool:
	if not Shelf.is_place(place):
		return false
	return land.at(place) >= 0.0 if squares.is_empty() else squares.has(Shelf.name_at(place)) and shelf.knows(place)


## The same in all land on this computer.
func is_land(place: Array) -> bool:
	return is_open_land(place) or shelf.knows(place)


## Whether that land is in full detail, with its runways, rather than only good from afar.
func is_fine_land(place: Array) -> bool:
	return shelf.holds(place) or squares.is_empty() and is_open_land(place)


## The next flight starts at a place: from an airfield if there is one, else in the sky. Goes back to where that was asked.
func start_at(place: Array, field: Dictionary, runway: Dictionary, begin: String, tow: float, above: float) -> void:
	if not is_open_land(place):
		land_wanted.emit(place)
		if not is_open_land(place):
			return
		# Only now it is known which runways it has.
		if not field.is_empty():
			field = plan.field_near(place, 3000.0)
			runway = {}
	if not field.has("runways"):
		field = {}
		plan.start_over(place)
	else:
		plan.start_from(field, runway)
	plan.begin = "high" if field.is_empty() else begin
	plan.tow = tow
	plan.above = above
	plan.changed.emit()
	if not back():
		start_chosen.emit()


## Shows again what is true now on the page that is open.
func refresh() -> void:
	if page() != "":
		_pages[page()].refresh()


## Room that the open page takes before words are enlarged. What is in its middle can be scrolled.
func needed() -> Vector2:
	return Vector2.ONE if _trail.is_empty() else _pages[_trail[-1]].get_combined_minimum_size().max(Vector2.ONE)


func is_open() -> bool:
	return visible


## The page that is shown, by name, or nothing.
func page() -> String:
	return _trail[-1] if visible and not _trail.is_empty() else ""


func open(new_page: String) -> void:
	_leave_all()
	visible = true
	_trail = [new_page]
	_show()


func close() -> void:
	_leave_all()
	visible = false
	_trail.clear()
	for one: Page in _pages.values():
		one.visible = false
	turned.emit("")


func _leave_all() -> void:
	drop_question()
	for name_of_it in _trail:
		_pages[name_of_it].leave()


## The flight behind these pages has ended: they lead back to the first page.
func forget_flight() -> void:
	if not _trail.is_empty() and _trail[0] in ["pause", "landed", "debrief"]:
		_trail[0] = "home"


func go(new_page: String) -> void:
	_trail.append(new_page)
	_show()


## Goes back by one page. Returns false when there is nowhere to go.
func back() -> bool:
	if _question:
		drop_question()
		return true
	if rig_page.cancel():
		return true
	if _trail.size() < 2:
		return false
	_pages[_trail.pop_back()].leave()
	_show(true)
	return true


## What Escape does. Returns false if nothing.
func escape() -> bool:
	return _question == null and rig.guide == null and not _trail.is_empty() and _pages[_trail[-1]].escape() or back()


## Enter does the one next step, unless the keyboard is on another button: then it presses that. A button that the mouse has
## clicked keeps the keyboard too, but shows no frame, so nobody means it.
func go_on() -> bool:
	var held := _root.get_viewport().gui_get_focus_owner() as BaseButton
	if held:
		if held.has_focus(true):
			return false
		held.release_focus()
	return _question == null and not _trail.is_empty() and _pages[_trail[-1]].go_on()


func _show(goes_back := false) -> void:
	var now: Page = _pages[_trail[-1]]
	now.refresh()
	for one: Page in _pages.values():
		one.visible = one == now
	# So that arrows and Enter work without a mouse.
	var first := now.first()
	if first == null:
		first = Look.first_button(now)
	if first:
		first.grab_focus.call_deferred()
	now.start_at_top()
	_slide(now, goes_back)
	turned.emit(_trail[-1])


## The new page fades in while it slides into its place.
func _slide(now: Page, goes_back: bool) -> void:
	if _moves:
		_moves.kill()
	now.modulate.a = 1.0
	_push(0.0, now)
	if on_panel or not settings.value("movement") or DisplayServer.get_name() == "headless":
		return
	now.modulate.a = 0.0
	_moves = create_tween().set_parallel().set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	_moves.tween_property(now, "modulate:a", 1.0, SLIDES)
	_moves.tween_method(_push.bind(now), -28.0 if goes_back else 28.0, 0.0, SLIDES)


## Moves a page aside. Setting its position would keep the width that it has now, whatever the window becomes.
static func _push(aside: float, page_moved: Page) -> void:
	page_moved.offset_left = aside
	page_moved.offset_right = aside


# --- What pages ask for -----------------------------------------------------------------------------------------------

func show_flights() -> void:
	if page() == "flights":
		flights.refresh()
	else:
		go("flights")


func show_lessons() -> void:
	go("lessons")


## Another day with the glider and the place of the last flight. The weather page then starts the flight.
func choose_day() -> void:
	plan.take(last)
	weather.flies = true
	go("weather")


func fly_again() -> void:
	plan.take(last)
	fly_plan()


## The next flight becomes the last one, and starts.
func fly_plan() -> void:
	last.take(plan)
	last.remember()
	fly.emit()


func take_lesson(number: int) -> void:
	taught.emit(lessons.lessons[number])


## The land below the sky of a day, cut at the airfield.
func section() -> Dictionary:
	return land.section(plan.home())


func is_air_ready(for_plan: Plan, with_weather: Weather = null) -> bool:
	return work.is_ready(for_plan.home(), (with_weather if with_weather else for_plan.weather).for_air())


## How long new air takes, in words.
func air_takes() -> String:
	return work.words()


## Pixels of the screen for each unit of a page.
func sharpness() -> float:
	return _root.get_window().content_scale_factor if _root.is_inside_tree() else 1.0


func theme() -> Theme:
	return _root.theme


# --- Questions --------------------------------------------------------------------------------------------------------

## Asks before something is done. `no` changes nothing, and comes first.
func ask(title: String, words: String, no: String, yes: String, action: Callable, sign_beside := "") -> void:
	_put(Question.new(title, words, no, yes, action, sign_beside))


## Shows a few words that must be read.
func tell(title: String, words: String) -> void:
	_put(Question.new(title, words, "Close"))


func _put(question: Question) -> void:
	drop_question()
	_question = question
	_question.closed.connect(func() -> void:
		if _question == question:
			_question = null
			if visible and not _trail.is_empty():
				var first := Look.first_button(_pages[_trail[-1]])
				if first:
					first.grab_focus())
	_root.add_child(question)


func drop_question() -> void:
	if _question:
		_question.close()
		_question = null
