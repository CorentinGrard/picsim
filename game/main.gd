extends Node3D
## Fly any glider over the terrain that `tools/terrain` prepared.
##
## Options go after "--":
##   --terrain=<folder>  use the land in this folder only
##   --land=<folder>     keep downloaded land elsewhere
##   --fly               start at once, with the last glider and weather
##   --still             start at once in still air
##   --glider=<id>       see data/gliders.csv
##   --day=<name>        weather, see `DAYS` in weather.gd
##   --set=<key>:<value>,...  weather, see `USUAL` there
##   --start=<name>      see `BEGINNINGS` in start_page.gd
##   --lesson=<id>       with --fly: take a lesson, see crates/soaring-core/src/lessons.rs
##   --measure=<seconds> with --fly: time each part of the flight, then quit (see flight_benchmark.gd)
##   --benchmark         fly a fixed path, print measurements and quit (see benchmark.gd)
##   --photos=<folder>   save pictures and quit (see photos.gd)
##   --air=<folder>      keep prepared air elsewhere
##   --flights=<folder>  keep flights elsewhere
##   --weather=<folder>  keep the weather of real days elsewhere
##   --settings=<file>   keep settings elsewhere
##   --computer=<folder> let the flight computer keep its files elsewhere
##   --panels=<folder>   keep the player's own panels elsewhere
##   --panel=<name>      one of the panels that come with the game, see `NAMES` in panels.gd

enum View { COCKPIT, OUTSIDE, FREE }

## Nothing in a glider warns of it, except this in most of them.
const WHEEL_WARNING := "Airbrakes open with the wheel up"
const UNPLUGGED := "A control is unplugged. The keyboard replaces it."
## Open ground that a launch needs ahead of the start, metres, and the strongest wind from behind, km/h.
const NEEDS := {winch = 400.0, tow = 430.0}
const TAILWIND := 10.0
## What to say once nothing holds the glider any more, and for how long, seconds.
const LET_GO := {
	pilot = "", hook = "The cable is off, %d m up", "weak link" = "The weak link broke: lower the nose", cable = "The cable broke: lower the nose",
	tug = "The tow pilot let you go: you were too high or too far to the side"}
const SAID_FOR := 5.0
## A lesson above open country begins so high above it, metres, and lessons are towed up to so many metres.
const IN_COUNTRY := {height = 400.0}
const LESSON_TOW := 500.0
## Room above the ground that a flight needs ahead when it begins in the sky, metres.
const AHEAD := 120.0
## Seconds between the end of a lesson and the words of the instructor.
const LOOKS_BACK := 3.0
## Seconds of a climb that are drawn afterwards.
const CIRCLES := 150.0
## Seconds between a landing and the page about it, and before the page that tells how the air gets on: often it is there
## already.
const LANDED_FOR := 2.0
const PATIENT := 0.4
## The view turns by this much, radians, so that the glider stands beside the words of a page, and takes about this long to
## go from one place to the next, seconds.
const ASIDE := 0.27
const GLIDES := 1.0
## Metres above the straight way that it passes in the middle.
const OVER := 2.5
## Heights of the view from the cockpit that make sense, degrees.
const VIEWS: Array[float] = [15.0, 85.0]

@onready var terrain: Terrain = $Terrain
@onready var scenery: SceneryView = $Scenery
@onready var camera: Camera3D = $Camera
@onready var model: GliderModel = $Glider
@onready var pilot: Pilot = $Pilot
@onready var sound: CockpitAudio = $Sound
@onready var wind: WindView = $Wind
@onready var sky: SkyView = $Sky
var pulls := LaunchView.new()
var trail := TrailView.new()

var settings: Settings
var menu := Menu.new()
var messages := Messages.new()
var work: AirWork
var rig := Rig.new()
var headset := Headset.new()
var flight := GliderFlight.new()
var shelf: Shelf
var catalogue: Catalogue
var fetcher: Fetcher
var finer: FinerImages
## The land that is open (see `Shelf.around`), and the place in it where most of it is. Both are empty without any land.
var land := {}
var start := {}
## Land beside it has come or gone since it was opened.
var _land_changed := false
var view := View.OUTSIDE
## Vertical resolution used to choose tiles; the benchmark replaces it.
var pixels_per_radian := 0.0
var placed := false
var flying := false
var paused := false
## The air is being prepared, or the weather is being asked for.
var waiting := false
var asking := false
var weather := {}
var detail := 32.0
## Name of one of the `BEGINNINGS`, how far an aeroplane tows, and how high a flight begins in the sky, metres.
var begin := "high"
var tow := 600.0
var above := Plan.ABOVE
## Latitude and longitude of a start in the sky away from airfields. Then there is no `runway`.
var spot := []
var runways: Array = []
## The one the flight starts from.
var runway := {}
var real_weather: RealWeather
var logbook: Logbook
var replay := ReplayBar.new()
## Describes the kept flight that is shown again (see `_about`), with its `path`. Empty while the player flies.
var replayed := {}
## The glider and its load, hour of the start, UTC, and the highest point so far, metres.
var _load := {}
var _began := 0.0
var _highest := 0.0
var _windsocks: Array[Windsock] = []
var _credits: Array[String] = []
## Large dials for those who sit in a real cockpit.
var _dials := DialStrip.new()
var panels: Panels
var computer := FlightComputer.new()
var computer_window := ComputerWindow.new()
## Only while the player wants it.
var _apart: ComputerApart
## The lesson that is being taken (see `GliderFlight.lessons`). Empty outside lessons.
var lesson := {}
## Open country where a lesson begins, far from airfields: latitude and longitude.
var _country := []
## Seconds since the lesson ended. Less than 0 once the player has read about it.
var _lesson_over := 0.0
## What the instructor asks, and when it was asked, in seconds of flight.
var _asked := ""
var _asked_at := 0.0
## How far the pilot leans towards the board, from 0 to 1.
var _lean := 0.0
## The flight is paused because the headset was taken off.
var _taken_off := false
## The glider flies in still air until its own is ready.
var _still_air := false
## The glider has left the ground.
var _flew := false
## Seconds since it stopped there again, and since a flight has been waiting for its air.
var _landed_for := 0.0
var _waited := 0.0
## The view to go back to after a pause.
var _view_before := View.COCKPIT
## Where the camera was when the view changed, seen from the glider, and how much of the way is left, from 1 to 0.
var _glides_from := Transform3D.IDENTITY
var _glides := 0.0
## How far the view is turned for a page, from 0 to 1.
var _aside := 0.0
## Seconds that have passed for the ripples on water.
var _rippled := 0.0
## Something that the player should know, and until when, in seconds of flight.
var _notice := ""
var _notice_until := 0.0
## When the glider was let go, in seconds of flight, and how high.
var _let_go := Vector2(-1.0, 0.0)
## Where the mouse last touched the flight computer in the cockpit, from 0 to 1, right and down.
var _touched := Vector2.ZERO
## Times each part of a frame, while measuring.
var _clock: Node = null


func _ready() -> void:
	sky.sound = sound
	settings = Settings.new(option("--settings=", ProjectSettings.globalize_path("user://settings.cfg")))
	Words.speak(settings.value("language"))
	var only := option("--terrain=", "")
	var downloads: Array[String] = []
	if option("--land=", "") != "":
		downloads.append(option("--land=", ""))
	elif only == "":
		downloads = LandPart.folders(settings)
	shelf = Shelf.new(Shelf.usual() if only == "" else Shelf.below(only), downloads)
	catalogue = Catalogue.newest(shelf.folders)
	fetcher = Fetcher.new(shelf)
	add_child(fetcher)
	fetcher.arrived.connect(_see_arrived)
	fetcher.keep(catalogue.wanted(settings.value("wanted"), shelf))
	fetcher.changed.connect(func() -> void: settings.store("wanted", fetcher.names()))
	finer = FinerImages.new(terrain, settings)
	add_child(finer)
	work = AirWork.new(settings, flight)
	work.saved = option("--air=", ProjectSettings.globalize_path("user://air"))
	if _open_land(shelf.at(settings.value("home"))) and not Shelf.is_place(settings.value("home")):
		settings.store("home", _start())
	add_child(pulls)
	add_child(trail)
	add_child(headset)
	if not headset.start() and _look_for_headset():
		return
	headset.worn.connect(_wear)
	add_child(rig)
	rig.use(settings)
	add_child(_dials)
	move_child(_dials, $Controls.get_index())
	pilot.rig = rig
	add_child(menu)
	logbook = Logbook.new(option("--flights=", ProjectSettings.globalize_path("user://flights")))
	real_weather = RealWeather.new(option("--weather=", ProjectSettings.globalize_path("user://weather")))
	add_child(real_weather)
	menu.on_panel = headset.on
	panels = Panels.new(settings, option("--panels=", ProjectSettings.globalize_path("user://panels")))
	menu.panels = panels
	menu.computer = computer
	menu.shelf = shelf
	menu.catalogue = catalogue
	menu.fetcher = fetcher
	menu.finer = finer
	menu.squares = land.get("names", {})
	menu.chart_credits = land.get("chart", [])
	menu.build(settings, flight, _start(), _station(), runways, rig, logbook, real_weather, work)
	add_child(messages)
	messages.build(settings, rig, menu.theme())
	add_child(replay)
	replay.build(flight, menu.theme())
	replay.taken_over.connect(_take_over)
	replay.air_wanted.connect(_air_of_now)
	computer.folder = option("--computer=", ProjectSettings.globalize_path("user://xcsoar"))
	add_child(computer)
	add_child(computer_window)
	computer_window.build(computer, menu.theme())
	computer_window.closed.connect(_show_computer.bind(false))
	replay.looked.connect(func() -> void: _show(View.COCKPIT if view == View.OUTSIDE else View.OUTSIDE))
	menu.replay_wanted.connect(_watch)
	menu.watched.connect(_watch_this)
	menu.taught.connect(_teach)
	menu.lesson_wanted.connect(func() -> void: _teach(menu.lessons.after(lesson.id)))
	menu.waiting.cancelled.connect(_cancel)
	menu.waiting.hurried.connect(_fly_in_still_air)
	menu.turned.connect(_follow_page)
	get_window().files_dropped.connect(_bring_in)
	menu.fly.connect(_fly)
	menu.resumed.connect(_resume)
	menu.restarted.connect(_same_again)
	menu.left.connect(_leave)
	menu.land_wanted.connect(_go_to)
	menu.land_changed.connect(_see_changed)
	menu.start_chosen.connect(func() -> void:
		settings.store("home", menu.plan.home())
		menu.last.take(menu.plan)
		menu.last.remember_start()
		_open_first_page())
	settings.changed.connect(_apply)
	get_window().size_changed.connect(_size_words)
	# Words only get smaller then: other lines would break, and sizes could go back and forth.
	menu.grown.connect(func() -> void: _size_words(get_window().content_scale_factor), CONNECT_DEFERRED)
	for key in ["language", "fullscreen", "vsync", "interface", "render_scale", "msaa", "clouds", "ground", "shadows", "trees", "wind", "volume", "vario_sound", "automatic_pedals", "automatic_flaps", "mouse", "apart", "send"]:
		_apply(key)

	camera.global_position = Vector3(0, 1000, 0)
	$Controls.pilot = pilot
	if land.is_empty():
		_ask_for_land()
		return
	_take_plan(menu.last)
	var known: String = option("--glider=", "")
	if known != "":
		_load = {glider = known, name = menu.last.name_of(known), people = settings.value("people"), water = 0.0}
		_choose_glider()
	above = Plan.above_for(option("--start=", begin), above)
	begin = Plan.start_called(option("--start=", begin))
	if not StartPage.BEGINNINGS.has(begin):
		begin = "high"
	_put_glider()
	_build_model()
	var arguments := OS.get_cmdline_user_args()
	if "--benchmark" in arguments:
		_show(View.FREE)
		var benchmark := preload("res://benchmark.gd").new()
		benchmark.main = self
		add_child(benchmark)
	elif "--still" in arguments:
		_show(View.COCKPIT)
		flying = true
	else:
		_show(View.OUTSIDE)
		var other := {}
		for pair in option("--set=", "").split(",", false):
			other[pair.get_slice(":", 0)] = float(pair.get_slice(":", 1))
		var day := option("--day=", "")
		var chosen := Weather.of(day, menu.last.ground(), menu.last.home(), other) if Weather.DAYS.has(day) else menu.last.weather.for_air().merged(other, true)
		if not chosen.has("levels"):
			chosen.day = chosen.month * 30.4 - 15.0
		var cells := float(option("--detail=", str(work.detail())))
		if option("--photos=", "") != "":
			var photos := preload("res://photos.gd").new()
			photos.main = self
			photos.folder = option("--photos=", "")
			add_child(photos)
			_prepare_air(chosen, cells)
		elif "--fly" in arguments:
			if option("--measure=", "") != "":
				_clock = preload("res://flight_benchmark.gd").new()
				_clock.main = self
				add_child(_clock)
			var wanted := menu.lessons.lessons.filter(func(l: Dictionary) -> bool: return l.id == option("--lesson=", ""))
			if wanted.is_empty():
				_prepare_air(chosen, cells)
			else:
				_teach(wanted[0])
		else:
			_open_first_page()
			if DisplayServer.get_name() != "headless":
				Launcher.follow()
				if not headset.on:
					add_child(StartScreen.new(terrain, settings.value("movement")))
	if settings.value("headset") and not headset.on:
		menu.tell("No headset", NO_HEADSET)


const NO_HEADSET := "The game found no VR headset, so it uses the screen.
Start SteamVR, or the program that came with the headset, then start the game again.
To stop looking for one, change it in the settings."
const CREDITS: Array[String] = [
	"PicSim is free software, under the GNU General Public License, version 3 or later. It comes without any warranty.",
	"Gliders: performance as published by their makers, from Wikipedia. How each one is modelled is in data/gliders.csv.",
	"Shapes of gliders: measured on drawings from Wikimedia Commons by Andrew Watson (CC BY 4.0), CambridgePerson and NiD.29 (CC BY-SA 4.0), Kaboldy and Bob Kuykendall (CC BY-SA 3.0) and Frank Murmann (CC BY 3.0), and most tails on drawings of the makers, else estimated from photographs.",
	"Weather of real days: Weather data by Open-Meteo.com, from the models of national weather services, under the CC BY 4.0 licence.",
	"Usual warmth of the sea and moisture of the soil: NOAA Physical Sciences Laboratory, in the public domain.",
	"Ground close up: photographs of materials from ambientCG.com, in the public domain (CC0 1.0).",
	"Trees: pictures of scanned trees from PolyHaven.com, by Rob Tuytel, Rico Cilliers, James Ray Cock and Jenelle van Heerden, in the public domain (CC0 1.0).",
	"Coasts and borders of the map of the world: Natural Earth, in the public domain.",
	"Magnetic field: IGRF-14, International Association of Geomagnetism and Aeronomy.",
	"Flight computer: XCSoar, by the XCSoar project, under the GNU General Public License, version 2 or later, with small changes that come with the source of PicSim. Its map: IGN RGE ALTI, BD TOPO and ADMIN EXPRESS, Etalab 2.0 open licence.",
	"Letters: Barlow, by The Barlow Project Authors, under the SIL Open Font License 1.1.",
	"Icons: Lucide, by its contributors, under the ISC licence, and by Cole Bemis as part of Feather, under the MIT licence.",
]


## Follows a setting that has just changed.
func _apply(key: String) -> void:
	var value: Variant = settings.value(key)
	match key:
		"language": _speak(value)
		"fullscreen": get_window().mode = Window.MODE_FULLSCREEN if value else Window.MODE_WINDOWED
		"vsync": DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED if value and not headset.on else Settings.without_waiting())
		"headset":
			if value != headset.on:
				_start_again("vulkan" if value else "")
		"interface", "screen", "distance": _size_words()
		"render_scale": _picture().scaling_3d_scale = value
		"msaa": _picture().msaa_3d = value
		"clouds": sky.cloud_scale = value
		"ground": terrain.show_ground(value)
		"finer", "finer_room": finer.follow()
		"shadows": scenery.show_shadows_to(value, $Sky/Sun)
		"trees": scenery.show_trees_to(value)
		"wind": wind.visible = value
		"volume": AudioServer.set_bus_volume_db(0, linear_to_db(maxf(value, 0.0001)))
		"vario_sound": _hear_vario()
		"panels": _change_panel()
		"apart": _show_apart(value)
		"send":
			if not computer.send(value):
				menu.tell("Not possible", Words.say("Another program uses port %d of this computer.", FlightComputer.PORT))
		"automatic_pedals": pilot.automatic_pedals = value
		"automatic_flaps": flight.automatic_flaps = value
		"mouse": pilot.mouse = value
		"help", "numbers", "dials", "display": _show(view)


func _speak(language: String) -> void:
	Words.speak(language)
	_tell_credits()


func _tell_credits() -> void:
	menu.credits.words.text = "\n\n".join(_credits.map(func(line: String) -> String: return Words.say(line)))


## Opens land: the landscape, its airfields, and all that knows it. Returns false if there is none, or if it cannot be read.
func _open_land(new_land: Dictionary) -> bool:
	finer.use(shelf, catalogue)
	if new_land.is_empty() or not terrain.open(new_land.paths, new_land.place[0], new_land.place[1], new_land.runways):
		return false
	land = new_land
	start = {lat = land.place[0], lon = land.place[1]}
	placed = false
	_land_changed = false
	# For fault reports, and for the checks of each release.
	print("PicSim %s with %d tiles of terrain" % [ProjectSettings.get_setting("application/config/version"), terrain.stats().known])
	scenery.open(terrain)
	flight.open_ground(land.paths, land.runways)
	runways = land.runways + Array(flight.more_runways())
	for old in _windsocks:
		old.queue_free()
	_windsocks.clear()
	for place in flight.windsocks():
		_add_windsock(place[0], place[1])
	_credits.assign(land.credits + finer.credits() + CREDITS)
	work.tiles = land.paths
	work.forget()
	computer.map = land.map
	computer.airfields = FlightComputer.airfields_of(runways, flight.ground_height)
	return true


## Where the land lies, and how high it is there, metres.
func _start() -> Array:
	return [start.lat, start.lon] if not land.is_empty() else Weather.TOLD_NEAR


func _station() -> float:
	return flight.ground_height(start.lat, start.lon) if not land.is_empty() else Weather.TOLD_AT


## Opens the land around another place, or the same once more with what has come since. Nobody may be flying.
func _change_land(place: Array) -> void:
	var found := shelf.at(place)
	if not _open_land(found):
		_land_changed = false
		if not found.is_empty():
			menu.tell("Scenery", "This scenery cannot be read. Delete it, and download it again.")
		if found.is_empty() or land.is_empty():
			land = {}
			menu.lose_land()
			_ask_for_land()
		return
	menu.use_land(_start(), _station(), runways, land.names, land.chart)
	_tell_credits()
	_prepare_behind()
	_build_model()
	if not flying:
		_show(View.OUTSIDE)


## Where the last flight began, if that land is still there.
func _last_home() -> Array:
	var kept: Variant = settings.value("home")
	return kept if Shelf.is_place(kept) and shelf.knows(kept) else _start()


## Whether the land that is open goes there, and is as good there as it can be.
func _reaches(place: Array) -> bool:
	return not land.is_empty() and not _land_changed and (land.names.has(Shelf.name_at(place)) or not shelf.knows(place)) and Places.metres(_start(), place).length() < Shelf.REACH / 2.0


## The player wants to fly from there next, and that is not in the land that is open.
func _go_to(place: Array) -> void:
	if flying or waiting:
		_stop_flying()
		menu.forget_flight()
	_change_land(place)


## Without any land, there is nothing to show but the page where it is chosen.
func _ask_for_land() -> void:
	paused = true
	model.visible = false
	_free_mouse()
	menu.open("start")
	_size_words()


## A square has arrived. What is open now stays as it is until its page is left, or the flight.
func _see_arrived(name_of_it: String) -> void:
	if not land.is_empty() and Shelf.around_square(name_of_it, 1).any(func(other: String) -> bool: return land.names.has(other)):
		_land_changed = true


## Land was deleted, or found.
func _see_changed() -> void:
	if land.is_empty() or land.names.is_empty() or shelf.around(_start()).get("paths", PackedStringArray()) == land.paths and finer.is_in(shelf):
		return
	_land_changed = true
	if not flying:
		_change_land(_start())
		# Nobody reads it any more.
		if fetcher.state != Fetcher.State.WORKING:
			shelf.sweep()


## Where the landscape is drawn.
func _picture() -> Viewport:
	return headset.eyes if headset.on else get_viewport()


## Looks for a headset, if the player wants one, by starting again. Returns whether the game is about to do so.
func _look_for_headset() -> bool:
	if not settings.value("headset"):
		return false
	match option("--headset-through=", ""):
		"":
			_start_again("vulkan")
			return true
		# On Windows, Microsoft's own support for headsets only takes pictures from Direct3D.
		"vulkan" when OS.get_name() == "Windows":
			_start_again("d3d12")
			return true
	return false


## Starts the game again, and looks for a headset `through` a graphics system, or not at all if empty. The engine
## hides its own options from the game, so one of ours tells what has been tried.
func _start_again(through: String) -> void:
	var options := OS.get_cmdline_args()
	if through != "":
		options.append_array(["--xr-mode", "on", "--rendering-driver", through])
		# Headsets were only tried this way. Without one, Wayland is used: through X11, some desktops ask for up to
		# four times as many pixels as the screen has.
		if OS.get_name() == "Linux":
			options.append_array(["--display-driver", "x11"])
	options.append("--")
	for old in OS.get_cmdline_user_args():
		if not old.begins_with("--headset-through="):
			options.append(old)
	if through != "":
		options.append("--headset-through=" + through)
	OS.set_restart_on_exit(true, options)
	set_process(false)
	set_process_unhandled_input(false)
	get_tree().quit()


## Time stands still while the headset is off.
func _wear(is_worn: bool) -> void:
	if is_worn and _taken_off:
		paused = menu.is_open()
	elif not is_worn and flying and not paused:
		paused = true
	else:
		return
	_taken_off = not is_worn


## Words follow the size and the density of the screen, and how far it is.
func _size_words(at_most := INF) -> void:
	var window := get_window()
	var needed := menu.needed() if menu.is_open() else WordSize.FLYING
	if headset.on:
		# The panel always looks the same, whatever the window. It has room for whole pages.
		if menu.is_open():
			needed = needed.max(WordSize.WHOLE)
		window.content_scale_factor = minf(minf(window.size.x / needed.x, window.size.y / needed.y), at_most)
		return
	var farther := WordSize.farther(settings.value("screen"), settings.value("distance"))
	var density := 0.0 if DisplayServer.get_name() == "headless" else float(DisplayServer.screen_get_dpi(window.current_screen))
	window.content_scale_factor = minf(WordSize.enlarged(window.size, density, settings.value("interface"), farther, needed), at_most)


func _open_menu(page: String) -> void:
	paused = true
	_keep_flight()
	menu.can_watch = flying and not flight.is_replay() and flight.kept_time() > 5.0
	menu.highest = _highest
	menu.flown = {name = _load.name, title = "" if weather.is_empty() else Weather.title_of(weather)}
	if flying:
		_view_before = view
		if view == View.COCKPIT:
			view = View.OUTSIDE
			_begin_to_glide()
	_free_mouse()
	menu.open(page)
	_show(view)


func _free_mouse() -> void:
	Input.mouse_mode = Input.MOUSE_MODE_CONFINED_HIDDEN if headset.on else Input.MOUSE_MODE_VISIBLE


func _resume() -> void:
	menu.close()
	paused = false
	if view != _view_before:
		_begin_to_glide()
	_show(_view_before)


## Another page is shown, or none.
func _follow_page(page: String) -> void:
	if not flying and not waiting and not page in ["", "start"] and not land.is_empty():
		# Other land may have been opened for a flight that was then not flown: the first page offers the last one again.
		var home := _last_home() if page == "home" else _start()
		if _land_changed or not _reaches(home):
			_change_land(home)
			menu.refresh()
	# These pages show a glider of their own.
	model.visible = (not page in ["glider", "panel"] or headset.on) and not land.is_empty()
	_size_words.call_deferred()
	# Once more when everything has found its place: lines that break get their height from their width.
	await get_tree().process_frame
	await get_tree().process_frame
	_size_words()


## The first page starts the last flight again. Who opens the game for the first time is asked one question instead.
func _open_first_page() -> void:
	var is_known: bool = settings.value("known") or not settings.value("weather").is_empty() or not settings.value("lessons").is_empty() or not logbook.newest().is_empty()
	_prepare_behind(is_known)
	_open_menu("home" if is_known else "first")


## Shows the day of the last flight behind the first page, and prepares its air, so that it can start at once. For somebody
## new, that is the air of the first lesson.
func _prepare_behind(is_known := true) -> void:
	_take_plan(menu.last)
	begin = "high"
	above = Plan.ABOVE
	weather = menu.last.weather.for_air() if is_known else menu.last.bring(LessonsPage.weather_of(menu.lessons.lessons[0])).for_air()
	detail = work.detail()
	if settings.value("prepare") or work.is_ready(_home(), weather):
		work.start(_home(), weather, detail)
	else:
		work.forget()
		flight.show_weather(_home()[0], _home()[1], weather)
	_show_haze()
	_put_glider()
	model.build(flight)


func _same_again() -> void:
	_keep_flight()
	menu.close()
	if weather.is_empty():
		_restart()
	else:
		_prepare_air(weather, detail)


## Back to the first page. The glider waits in the sky behind it.
func _leave() -> void:
	_stop_flying()
	var home := _last_home()
	if _reaches(home):
		_prepare_behind()
	else:
		# A flight over other land was shown, or more has arrived.
		_change_land(home)
	_open_menu("home")


func _stop_flying() -> void:
	_keep_flight()
	if not replayed.is_empty():
		_stop_watching()
	waiting = false
	flying = false
	_still_air = false
	lesson = {}
	view = View.OUTSIDE


## The player doesn't want to wait for this air: back to where the flight was chosen.
func _cancel() -> void:
	_leave()


func _take_plan(plan: Plan) -> void:
	_load = plan.load_of()
	_choose_glider()
	runway = plan.runway
	spot = plan.spot
	begin = plan.begin
	tow = plan.tow
	above = plan.above


func _fly() -> void:
	_keep_flight()
	_stop_watching()
	lesson = {}
	_take_plan(menu.plan)
	var chosen := menu.plan.weather.for_air()
	# The land around this place is opened next time.
	var known: Array = settings.value("home")
	if not Shelf.is_place(known) or Places.metres(known, _home()).length() > Plan.TOLD_FOR:
		settings.store("home", _home())
	menu.close()
	_prepare_air(chosen, work.detail())


## Begins a lesson, with the glider and at the airfield of the next flight, in air that suits it.
func _teach(new_lesson: Dictionary) -> void:
	_keep_flight()
	_stop_watching()
	flying = false
	lesson = new_lesson
	var plan := menu.plan.from_airfield()
	_take_plan(plan)
	begin = lesson.begin
	tow = LESSON_TOW
	menu.close()
	above = Plan.ABOVE
	weather = plan.bring(LessonsPage.weather_of(lesson)).for_air()
	if begin == "fields":
		var home: Array = _start() if runway.is_empty() else runway.ends[0]
		_country = Array(flight.open_country(home[0], home[1], randf()))
	if _country.is_empty() if begin == "fields" else not _find_room(begin):
		_leave()
		menu.tell("Lessons", "There is no room for this lesson in this terrain.")
		return
	_prepare_air(weather, work.detail())


## Takes the chosen runway, or else the nearest one where a glider can be launched like this, if it must be.
func _find_room(launched: String) -> bool:
	if runway.is_empty():
		return false
	if not StartPage.BEGINNINGS[launched].has("by"):
		return true
	var here: Array = runway.ends[0]
	var near := runways.duplicate()
	near.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return Places.metres(here, a.ends[0]).length() < Places.metres(here, b.ends[0]).length())
	for r: Dictionary in near:
		runway = r
		if _hook_on(launched):
			return true
	return false


## Tells the player how a lesson went, a moment after its end.
func _end_lesson(delta: float) -> void:
	if lesson.is_empty() or _lesson_over < 0.0 or paused:
		return
	var now := flight.lesson()
	if now.is_empty() or now.state == "flying":
		return
	_lesson_over += delta
	if _lesson_over < LOOKS_BACK:
		return
	_lesson_over = -1.0
	if now.state == "passed":
		menu.lessons.remember(lesson.id, DebriefPage.good(now), now.marks.size())
	menu.debrief.tell(lesson.title, now, menu.lessons.after(lesson.id), flight.landing().is_empty(), flight.circles(CIRCLES))
	_open_menu("debrief")


func _choose_glider() -> void:
	flight.choose(_load.glider, _load.people, _load.water)


## Everything that it takes to see the flight again.
func _about() -> Dictionary:
	return _load.merged({
		weather = weather, detail = detail, date = _date(), hour = _began, at = _home(), place = runway.get("name", ""),
		begin = begin, tow = tow, above = above, highest = _highest, lesson = lesson.get("title", "")})


## Year, month and day of the flight.
func _date() -> Array:
	var date: Array = replayed.get("date", weather.get("date", []))
	return date if date.size() == 3 else [Time.get_date_dict_from_system().year, int(weather.get("month", 6)), 15]


## Keeps the flight so far, unless it is too short, already kept, or the player doesn't want it.
func _keep_flight() -> void:
	if flying and replayed.is_empty() and settings.value("keep_flights") and _clock == null and not weather.is_empty():
		logbook.keep(flight, _about())


## Shows a kept flight again.
func _watch(about: Dictionary) -> void:
	_keep_flight()
	flying = false
	lesson = {}
	if not _reaches(about.at) and shelf.knows(about.at):
		_change_land(about.at)
	replayed = about
	_load = {glider = about.glider, name = menu.last.name_of(about.glider), people = about.people, water = about.water}
	_choose_glider()
	# The same air, so the same place.
	runway = {}
	spot = about.at if menu.is_open_land(about.at) else []
	for r: Dictionary in runways:
		if r.name == about.get("place", ""):
			runway = r
	menu.close()
	if about.get("that_day", false):
		about.weather = await _weather_then(about)
		if replayed != about:
			# The player has gone elsewhere meanwhile.
			return
	_prepare_air(about.weather, about.get("detail", work.detail()))


## The weather of a real flight, from the internet, or that which the player has chosen.
func _weather_then(about: Dictionary) -> Dictionary:
	waiting = true
	asking = true
	var date: Array = Array(about.date)
	var said: Variant = await real_weather.fetch(about.at[0], about.at[1], date)
	asking = false
	if said is RealWeather.Day:
		about.said = said
		var day := Weather.real_from(said, date, about.hour, flight.ground_height(about.at[0], about.at[1]))
		if not day.is_empty():
			return day.merged({visibility = about.weather.get("visibility", 50.0)})
		said = Words.say("Open-Meteo.com does not know the air of that day.")
	menu.tell(Words.say("The weather of that day"), "%s\n%s" % [said, Words.say("The flight is shown in the weather that you chose.")])
	return about.weather


## Prepares the air for the time that is shown: far into a long flight, it is no longer that of the start.
func _air_of_now() -> void:
	var hour := flight.readings().hour as float
	var then := {}
	if replayed.has("said"):
		then = Weather.real_from(replayed.said, Array(replayed.date), hour, weather.station)
	elif weather.has("later"):
		then = GliderFlight.weather_then(weather, hour)
	replayed.from = flight.replay_time()
	_prepare_air(weather.merged(then, true).merged({hour = hour}, true), detail)


## The flight that has just been flown, from its start.
func _watch_this() -> void:
	var path := logbook.keep(flight, _about(), 0.0)
	if path != "":
		_watch(_about().merged({path = path}))


func _stop_watching() -> void:
	replayed = {}
	replay.close()
	messages.watch("", "")
	trail.visible = false
	pilot.watching = false


## The player flies on from the middle of a kept flight.
func _take_over() -> void:
	if not flying or not flight.is_replay():
		return
	var again := replayed
	pilot.reset(flight)
	flight.take_over()
	pilot.trim = flight.trim
	pilot.airbrakes = flight.airbrakes
	_stop_watching()
	_began = again.hour
	above = Plan.above_for(again.get("begin", "high"), again.get("above", Plan.ABOVE))
	begin = Plan.start_called(again.get("begin", "high"))
	logbook.begin()
	paused = false
	_note(Words.say("You fly"), flight.readings().time)
	_show(View.COCKPIT)


## Files dropped on the window.
func _bring_in(files: PackedStringArray) -> void:
	if not menu.is_open():
		_open_menu("pause" if flying else "home")
	var panels_there := Array(files).filter(func(file: String) -> bool: return file.ends_with(Panels.ENDING))
	menu.panel.add_panels(panels_there)
	if menu.page() == "panel" and panels_there.is_empty():
		menu.panel.add_airspaces(files)
	elif panels_there.is_empty():
		menu.show_flights()
		menu.flights.bring_in(files)


## The game ends.
func _exit_tree() -> void:
	_keep_flight()


## Air already prepared for the same weather is ready in a second, and always the same.
func _prepare_air(new_weather: Dictionary, new_detail: float) -> void:
	weather = new_weather
	detail = new_detail
	waiting = true
	flying = false
	paused = false
	_still_air = false
	_waited = 0.0
	flight.subscale = weather.get("pressure", 1013.0)
	var home := _home()
	work.start(home, weather, detail)
	_show_haze()
	# The landscape loads there meanwhile.
	_put_glider()
	_build_model()
	_show(View.OUTSIDE)


## Haze reaches as high as thermals, which start from the ground.
func _show_haze() -> void:
	sky.haze_top = maxf(weather.get("mixed_to", 1900.0), weather.get("station", 0.0) + 300.0)
	sky.visibility = 1000.0 * weather.get("visibility", 50.0)


## While the air is prepared, and nobody flies yet.
func _wait(delta: float) -> void:
	var done := 0.0 if asking else work.progress()
	if done >= 1.0 and placed:
		waiting = false
		menu.close()
		_restart()
		return
	_waited += delta
	if _waited < PATIENT:
		return
	if not menu.is_open():
		_free_mouse()
		var from: Dictionary = StartPage.BEGINNINGS.get(begin, IN_COUNTRY)
		var forecast := Weather.words_of(Weather.USUAL.merged({station = Weather.TOLD_AT}).merged(weather, true), flight) if not weather.is_empty() else []
		var hurry := ""
		if not replayed.is_empty():
			hurry = Words.say("Watch now, without clouds")
		elif lesson.is_empty() and not from.has("by"):
			hurry = Words.say("Fly now, in still air")
		menu.waiting.tell(forecast, _load, hurry, KeyHelp.first() if replayed.is_empty() else KeyHelp.watching())
		menu.open("waiting")
		_show(view)
	menu.waiting.show_progress(done, -1.0 if asking else work.left(), Words.say("Asking Open-Meteo.com for the weather of that day") if asking else "")


## The player starts before the air is ready.
func _fly_in_still_air() -> void:
	if not waiting or asking or not placed:
		return
	waiting = false
	menu.close()
	_restart()
	_still_air = true
	# Whatever comes next can still have this air, as it was going to be at the start.
	work.used = false


## The air is ready while the glider already flies: its wind comes little by little.
func _let_air_come() -> void:
	if _still_air and work.progress() >= 1.0:
		_still_air = false
		work.used = true
		if flight.is_replay():
			return
		flight.let_wind_come()
		_note(Words.say("The wind and the lift are coming"), flight.readings().time)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_ESCAPE:
		_escape()
		return
	if menu.is_open():
		if event is InputEventKey and event.pressed and not event.echo and event.physical_keycode in [KEY_ENTER, KEY_KP_ENTER]:
			menu.go_on()
		return
	if waiting:
		return
	var watching := flight.is_replay()
	if _touch_computer(event):
		return
	if event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_LEFT:
				if not watching:
					Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
			MOUSE_BUTTON_WHEEL_UP: settings.store("view", maxf(settings.value("view") - 5.0, VIEWS[0]))
			MOUSE_BUTTON_WHEEL_DOWN: settings.store("view", minf(settings.value("view") + 5.0, VIEWS[1]))
	elif event is InputEventKey and event.pressed:
		match event.physical_keycode:
			KEY_PAGEUP: flight.subscale = minf(flight.subscale + 1.0, 1050.0)
			KEY_PAGEDOWN: flight.subscale = maxf(flight.subscale - 1.0, 950.0)
		if watching and replay.press(event.physical_keycode):
			return
		if event.echo:
			return
		match event.physical_keycode:
			KEY_SPACE: paused = not paused
			KEY_L:
				if flying and flight.launch().get("phase") == "stands":
					flight.ready()
				else:
					flight.release()
			KEY_ENTER: _same_again()
			KEY_C:
				if view != View.FREE:
					_begin_to_glide()
				_show(View.COCKPIT if view == View.OUTSIDE else View.OUTSIDE)
			KEY_F: _show(View.COCKPIT if view == View.FREE else View.FREE)
			KEY_V: settings.store("wind", not settings.value("wind"))
			KEY_M:
				if model.cockpit.panel.has_sound(model.cockpit.holes):
					settings.store("vario_sound", not settings.value("vario_sound"))
				else:
					_note(Words.say("This panel has no electric vario"), flight.readings().time)
			KEY_P: settings.store("automatic_pedals", not pilot.automatic_pedals)
			KEY_H: messages.show_all(not messages.shows_all())
			KEY_HOME: headset.centre()
			KEY_N: _show_computer(not computer_window.visible)
			KEY_I, KEY_O, KEY_K, KEY_U, KEY_J: computer.press(event.physical_keycode)


## The mouse is a finger on the glass of the flight computer in the cockpit, unless it is the stick. Returns whether it was one.
func _touch_computer(event: InputEvent) -> bool:
	var finger: bool = event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT
	if not finger and not (event is InputEventMouseMotion and computer.is_touched()):
		return false
	if computer.is_touched() and finger and not event.pressed:
		computer.touch(_touched, false)
		return true
	if view != View.COCKPIT or headset.on or Input.mouse_mode != Input.MOUSE_MODE_VISIBLE or finger and not event.pressed:
		return false
	var arm := model.cockpit.arm()
	if arm == null or not arm.is_visible_in_tree():
		return false
	var mouse := get_viewport().get_mouse_position()
	var at: Variant = arm.met_by(camera.project_ray_origin(mouse), camera.project_ray_normal(mouse))
	if at != null:
		_touched = at
		computer.touch(at, true)
	return at != null or computer.is_touched()


func _escape() -> void:
	if messages.shows_all():
		messages.show_all(false)
	elif not menu.is_open():
		if waiting:
			_cancel()
		else:
			_open_menu("pause")
	elif not menu.escape() and flying:
		_resume()


func _show(new_view: View) -> void:
	# A view that turns by itself makes people sick in a headset.
	view = View.COCKPIT if headset.on and new_view == View.OUTSIDE and not flying else new_view
	_size_words()
	var free := view == View.FREE
	var playing := not menu.is_open()
	camera.controlled = free and playing
	rig.playing = playing
	pilot.set_process_unhandled_input(not free and playing)
	# A flight recorder knows nothing of stick and pedals.
	$Controls.visible = not free and playing and settings.value("display") and not headset.on and not replayed.has("recorded")
	# The headset hides the real cockpit, if there is one.
	var real_cockpit: bool = settings.value("dials") != "cockpit" and not headset.on
	model.set_inside(view == View.COCKPIT, real_cockpit)
	_dials.visible = view == View.COCKPIT and real_cockpit and playing
	_dials.on_top = settings.value("dials") == "top"
	replay.visible = not replayed.is_empty() and flying and playing
	if not playing:
		computer_window.close()
	messages.arrange(playing and flying, (free or settings.value("numbers")) and not headset.on, not free and replayed.is_empty() and not headset.on,
		_dials.height() if _dials.visible and _dials.on_top else 0.0)
	if free:
		camera.rotation.z = 0.0
		camera.fov = 60.0


## The view goes from where it is to the next one, unless the player doesn't like that.
func _begin_to_glide() -> void:
	if headset.on or not settings.value("movement") or DisplayServer.get_name() == "headless":
		return
	_glides_from = model.global_transform.affine_inverse() * camera.global_transform
	_glides = 1.0


## Where the air is prepared, and most flights start: the middle of the runway, the place in the sky, or that of the land.
func _home() -> Array:
	if not replayed.is_empty():
		return replayed.at
	if runway.is_empty():
		return _start() if spot.is_empty() else spot
	return Plan.middle_of(runway)


## The airfield that the flight computer leads back to: that of the start, or the nearest one.
func _airfield_near(place: Array) -> Array:
	var best := place
	var least := 100000.0
	for one: Dictionary in runways:
		var away := Places.metres(place, one.ends[0]).length()
		if away < least:
			least = away
			best = Plan.middle_of(one)
	return best


## Draws the glider with the panel that the player has chosen for it.
func _build_model() -> void:
	var asked := option("--panel=", "")
	var id: String = flight.shape().id
	model.build(flight, true, Panels.ready_made(id, asked) if Panels.NAMES.has(asked) else panels.chosen(id))
	_hear_vario()


## The beeping belongs to the electric variometers: a panel without one is silent.
func _hear_vario() -> void:
	sound.vario_on = settings.value("vario_sound") and (model.cockpit == null or model.cockpit.panel.has_sound(model.cockpit.holes))


## The player has chosen another panel, perhaps for the glider that hangs here.
func _change_panel() -> void:
	if model.cockpit == null:
		return
	var wanted := panels.chosen(flight.shape().id)
	if wanted.places == model.cockpit.panel.places:
		return
	model.cockpit.fit(wanted)
	_hear_vario()
	if flying:
		_start_computer()


func _start_computer() -> void:
	var home := _airfield_near(_home()) if runway.is_empty() else _home()
	computer.tall = _apart.tall() if _apart else 0.0
	computer.begin(flight, model.cockpit.panel, _load, _date(), _began, weather.get("pressure", 1013.0), Vector2(home[0], home[1]))


## Shows the flight computer larger, for the mouse, or only in the cockpit.
func _show_computer(larger: bool) -> void:
	if larger and computer.fitted.is_empty():
		_note(Words.say("There is no flight computer on this panel"), flight.readings().time)
		return
	if larger:
		computer_window.open()
		_free_mouse()
	else:
		computer_window.close()


## The flight computer in a window of its own. Nobody would see that with a headset on.
func _show_apart(wanted: bool) -> void:
	wanted = wanted and not headset.on and DisplayServer.has_feature(DisplayServer.FEATURE_SUBWINDOWS)
	if wanted and _apart == null:
		_apart = ComputerApart.new(computer, settings)
		add_child(_apart)
		_apart.open()
	elif not wanted and _apart:
		_apart.queue_free()
		_apart = null


## Hangs the glider where the flight begins.
func _put_glider() -> void:
	if not replayed.is_empty() and _put_replay():
		return
	var from: Dictionary = StartPage.BEGINNINGS.get(begin, IN_COUNTRY)
	_notice = ""
	_let_go = Vector2(-1.0, 0.0)
	if from.has("by") and not (_hook_on(from.by) or _hook_on("tow" if from.by == "winch" else "winch")):
		_note(Words.say("There is no room here for a launch"))
		from = StartPage.BEGINNINGS.high
	if from.has("by"):
		pass
	elif from.has("before") and not runway.is_empty():
		_start_near_runway(from)
	else:
		# The air follows the glider to the open country of a lesson, sooner than new air would be ready there.
		var home := _country if begin == "fields" and not _country.is_empty() else _home()
		var ground := flight.ground_height(home[0], home[1])
		var wanted: float = above if begin == "high" else from.height
		var height := flight.clear_height(home[0], home[1], ground + wanted)
		if absf(height - ground - wanted) > 1.0:
			_note(Words.say("Clouds are in the way: you start %s above the ground", Words.metres(roundi((height - ground) / 10.0) * 10)))
		flight.start(home[0], home[1], height, _free_heading(home, height, from.get("heading", 135.0)), flight.usual_speed())
	# Low down, pilots have already lowered it.
	if not from.has("height") or from.has("before"):
		flight.wheel_up = false
	pilot.reset(flight)
	if not lesson.is_empty():
		_lesson_over = 0.0
		_asked = ""
		var ends := [] if runway.is_empty() else _ends_in_use()
		flight.teach(lesson.id, PackedFloat64Array([] if ends.is_empty() else ends[0] + ends[1]), runway.get("width", 0.0))


## The heading nearest to the wanted one with no high ground ahead, or the one with most room, degrees.
func _free_heading(place: Array, height: float, wanted: float) -> float:
	var best := wanted
	var most := -INF
	for turn: float in [0.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0]:
		var heading := deg_to_rad(wanted + turn)
		var room := INF
		for away: float in [250.0, 500.0, 1000.0, 1500.0, 2000.0, 3000.0]:
			var there := Land.moved(place, Vector2(sin(heading), cos(heading)) * away)
			# It sinks on the way.
			room = minf(room, height - away / 25.0 - flight.ground_height(there[0], there[1]))
		if room > most + 1.0:
			most = room
			best = wanted + turn
		if room > AHEAD:
			break
	return fposmod(best, 360.0)


## Puts the glider where the kept flight starts. Returns whether it could be read.
func _put_replay() -> bool:
	if not flight.is_replay() and not flight.replay(replayed.path, replayed.hour, replayed.has("recorded")):
		menu.tell(Words.say("Not a flight"), Words.say("This flight cannot be read again."))
		_stop_watching()
		return false
	flight.show(replayed.get("from", 0.0), 0.0)
	pilot.watching = true
	return true


func _restart() -> void:
	_put_glider()
	logbook.begin()
	_began = flight.readings().hour
	_start_computer()
	_highest = 0.0
	_landed_for = 0.0
	_flew = false
	flying = true
	work.used = true
	if flight.is_replay():
		Input.mouse_mode = Input.MOUSE_MODE_CONFINED_HIDDEN if headset.on else Input.MOUSE_MODE_VISIBLE
		var path := flight.trail()
		trail.build(path)
		replay.open(replayed.hour, replayed.has("recorded"), path.heights)
		messages.watch(FlightsPage.title_of(replayed), "%s · %s" % [Logbook.day_of(replayed), Plan.short(_load.name)])
	paused = false
	if view == View.OUTSIDE:
		_begin_to_glide()
	_show(View.COCKPIT if view == View.OUTSIDE else view)


## Latitude and longitude of the threshold and of the end of the runway, against the wind.
func _ends_in_use() -> Array:
	var ends: Array = runway.ends.duplicate()
	var from := deg_to_rad(weather.get("wind_from", 0.0))
	var there := Places.metres(ends[0], ends[1])
	if there.dot(Vector2(sin(from), cos(from))) < 0.0:
		ends.reverse()
	return ends


## The same in the terrain's coordinates.
func _runway_in_use() -> Array[Vector3]:
	var ends: Array[Vector3] = []
	for end in _ends_in_use():
		ends.append(terrain.position_at(end[0], end[1], flight.ground_height(end[0], end[1])))
	return ends


## Stands the glider on the runway, hooked on to a "winch" or for a "tow". Returns whether there is room for that.
func _hook_on(by: String) -> bool:
	if runway.is_empty():
		return false
	var ends := _ends_in_use()
	var ways: Array = [ends]
	var wind := deg_to_rad(weather.get("wind_from", 0.0))
	var along := Places.metres(ends[0], ends[1]).normalized().dot(Vector2(sin(wind), cos(wind))) * float(weather.get("wind_speed", 0.0))
	if along < TAILWIND:
		ways.append([ends[1], ends[0]])
	for way: Array in ways:
		var there := Places.metres(way[0], way[1])
		var heading := rad_to_deg(atan2(there.x, there.y))
		# The tail stays on the runway.
		var part := 8.0 / there.length()
		var latitude := lerpf(way[0][0], way[1][0], part)
		var longitude := lerpf(way[0][1], way[1][1], part)
		var room := flight.launch_room(latitude, longitude, heading)
		if room < NEEDS[by]:
			continue
		flight.stand(latitude, longitude, heading)
		if by == "winch":
			flight.hook_winch(room, randf_range(40.0, minf(180.0, 0.22 * room)) if lesson.get("breaks", false) else 0.0)
		else:
			flight.hook_tug(tow)
		if StartPage.BEGINNINGS[begin].by != by:
			_note(Words.say("There is no room here for a winch: an aeroplane tows you" if by == "tow" else "There is no room here for an aeroplane: a winch launches you"))
		return true
	return false


## Says something for some seconds, from this time of the flight on.
func _note(words: String, time := 0.0) -> void:
	_notice = words
	_notice_until = time + SAID_FOR


func _start_near_runway(from: Dictionary) -> void:
	var ends := _runway_in_use()
	var along := ((ends[1] - ends[0]) * Vector3(1, 0, 1)).normalized()
	var left := Vector3(along.z, 0, -along.x)
	var place := terrain.to_geographic(ends[0] - along * from.before + left * from.left)
	var height: float = terrain.to_geographic(ends[0])[2] + from.height
	flight.start(place[0], place[1], height, rad_to_deg(atan2(along.x, -along.z)) + from.turned, flight.usual_speed())


func _add_windsock(latitude: float, longitude: float) -> void:
	var sock := Windsock.new()
	sock.number = _windsocks.size()
	sock.place = [latitude, longitude, flight.ground_height(latitude, longitude)]
	add_child(sock)
	_windsocks.append(sock)


func _show_windsocks(delta: float) -> void:
	for sock in _windsocks:
		var at := sock.place
		sock.global_position = terrain.position_at(at[0], at[1], at[2])
		sock.visible = sock.global_position.distance_to(camera.global_position) < 2500.0
		if sock.visible:
			sock.hang(flight.blow_windsock(sock.number, at[2], delta))


## Whether time stands still: during a pause, and while somebody looks around with the free camera. A replay goes on.
func _is_still() -> bool:
	return paused or view == View.FREE and flying and not flight.is_replay()


func _process(delta: float) -> void:
	if land.is_empty():
		return
	# What passes in the world.
	var passes := 0.0 if _is_still() else delta
	if not placed and not is_nan(terrain.ground_height(camera.global_position)):
		placed = true
	if waiting:
		_wait(delta)
	elif not flying:
		work.progress()
	_let_air_come()
	var t := Time.get_ticks_usec()
	if flying and flight.is_replay():
		var step := replay.advance(0.0 if paused else delta)
		pilot.watch(flight, delta)
		# The air follows whoever looks.
		flight.watch(terrain, camera.global_position if view == View.FREE else model.global_position, step)
	elif flying and _is_still():
		# The glider hangs in the air until the pilot is back.
		flight.watch(terrain, camera.global_position, 0.0)
	elif flying:
		pilot.move(flight, delta)
		flight.advance(delta)
	t = _count("flight", t)
	model.global_transform = flight.placement(terrain)
	_place_camera(delta)

	var pixels := Vector2(get_viewport().size)
	var lens := tan(deg_to_rad(camera.fov) / 2.0) * Vector2(pixels.x / pixels.y, 1.0)
	if headset.on:
		pixels = headset.size()
		lens = headset.lens()
		camera.fov = 2.0 * rad_to_deg(atan(lens.y))
	var scale_now := pixels_per_radian if pixels_per_radian > 0.0 else pixels.y / (2.0 * lens.y)
	camera.global_transform = terrain.update_view(camera.global_transform, lens, scale_now) * camera.global_transform
	t = _count("terrain", t)
	scenery.update(terrain, camera.global_position)
	t = _count("scenery", t)
	# The origin may just have moved.
	model.global_transform = flight.placement(terrain)
	if headset.on:
		_place_headset()

	var readings := flight.readings()
	var instruments := flight.instruments()
	model.update(readings, instruments, flight, passes)
	t = _count("glider", t)
	if flying:
		computer.follow(flight, view == View.COCKPIT or computer_window.visible or _apart != null, delta)
		computer_window.update()
	t = _count("computer", t)
	replay.above(_dials.height() if _dials.visible and not _dials.on_top else 0.0)
	$Controls.offset_top = -170.0 - replay.height()
	if _dials.visible:
		_dials.update(model.cockpit, instruments.compass)
	_show_windsocks(passes)
	# All ripples are back where they were after so many seconds.
	_rippled = fmod(_rippled + passes, 1000.0)
	RenderingServer.global_shader_parameter_set("water_time", _rippled)
	t = _count("dials, socks", t)
	wind.update(flight, terrain, camera, delta)
	t = _count("wind", t)
	pulls.update(flight, terrain, camera, delta)
	trail.update(flight, terrain, camera)
	if flying and not flight.is_replay():
		_highest = maxf(_highest, readings.height)
	sky.update(flight, terrain, headset.camera if headset.on else camera, lens, pixels, model.global_position)
	t = _count("sky", t)
	sound.update(readings, flight.airbrakes, flying and not paused and view != View.FREE)
	_keep_above_ground()
	if flying and not waiting:
		_say_something(readings)
		_show_landing(delta)
		_end_lesson(delta)
		if view == View.FREE:
			_show_camera()
		else:
			messages.show_figures(readings, wind.visible)
	_count("words", t)


func _count(part: String, from: int) -> int:
	return _clock.count(part, from) if _clock else from


func _place_headset() -> void:
	var seat := camera.global_transform
	if view != View.COCKPIT:
		# The horizon stays level.
		seat.basis = Basis(Vector3.UP, seat.basis.get_euler().y)
	headset.update(seat, menu.is_open() or paused or messages.is_saying() or computer_window.visible, menu.is_open() or computer_window.visible)


func _place_camera(delta: float) -> void:
	if view == View.COCKPIT and headset.on:
		camera.global_transform = model.global_transform * Transform3D(Basis.IDENTITY, model.eye())
	elif view == View.COCKPIT:
		var dials: String = settings.value("dials")
		var closer := Input.is_physical_key_pressed(KEY_X) and not menu.is_open() and dials == "cockpit"
		_lean = move_toward(_lean, 1.0 if closer else 0.0, 5.0 * delta)
		var near := smoothstep(0.0, 1.0, _lean)
		var head := Basis.from_euler(Vector3(lerpf(pilot.look.y + (0.10 if dials == "top" else -0.10), -0.50, near), -pilot.look.x, 0))
		camera.global_transform = model.global_transform * Transform3D(_tremble() * head, model.eye() + Vector3(0, -0.05, -0.10) * near)
		var tall: float = settings.value("view")
		camera.fov = lerpf(tall, minf(tall, 42.0), near)
	elif view == View.OUTSIDE:
		camera.fov = 60.0
		if menu.is_open() and not flying and settings.value("movement"):
			pilot.look.x += 0.05 * delta
		# Follows the direction of flight but stays level.
		var nose := -model.global_basis.z
		var turn := Basis(Vector3.UP, atan2(-nose.x, -nose.z) - pilot.look.x) * Basis(Vector3.RIGHT, pilot.look.y - 0.18)
		# The words of a page stand at the left, and the glider beside them.
		_aside = move_toward(_aside, 1.0 if menu.is_open() else 0.0, delta / GLIDES)
		var place := model.global_position + turn * Vector3(0, 1.0, 6.0 + 0.62 * _wing_span())
		camera.global_transform = Transform3D(turn * Basis(Vector3.UP, ASIDE * smoothstep(0.0, 1.0, _aside)), place)
	if _glides > 0.0 and view != View.FREE:
		_glides = maxf(_glides - delta / GLIDES, 0.0)
		var part := smoothstep(0.0, 1.0, _glides)
		camera.global_transform = camera.global_transform.interpolate_with(model.global_transform * _glides_from, part)
		# Over the glider, not through it.
		camera.global_position += model.global_basis.y * OVER * sin(PI * part)


## Before a stall the glider shakes. A seat would make it felt, so a screen shows more of it than eyes would see. A
## headset must not: the head is not what moves.
func _tremble() -> Basis:
	var readings := flight.readings()
	var hard: float = readings.get("shaking", 0.0)
	if hard == 0.0:
		return Basis.IDENTITY
	var t: float = TAU * readings.time
	return Basis.from_euler(hard * Vector3(0.0022 * sin(11.0 * t) * sin(1.7 * t), 0.0, 0.0016 * sin(8.3 * t + 1.0)))


func _wing_span() -> float:
	var wing := flight.wing_shape()
	return 2.0 * wing[-1].x


func _keep_above_ground() -> void:
	if view == View.COCKPIT:
		return
	var ground := terrain.ground_height(camera.global_position)
	var place := terrain.to_geographic(camera.global_position)
	if not is_nan(ground) and place[2] < ground + 1.5:
		camera.global_position = terrain.position_at(place[0], place[1], ground + 1.5)


## The one thing that the player should read now, the most urgent first.
func _say_something(readings: Dictionary) -> void:
	var time: float = readings.time
	if flight.is_replay():
		messages.dim_title(replay.seen)
		messages.say(Messages.Kind.NONE)
		return
	if paused and not menu.is_open():
		messages.say(Messages.Kind.TELLS, Words.say("Paused"), "", Words.say("Space", [], "key"))
		return
	if flight.waits_for_air() and view != View.FREE:
		messages.say(Messages.Kind.TELLS, Words.say("The air is coming back around the glider"))
		return
	var landing := flight.landing()
	if not landing.is_empty():
		if landing.broken != "":
			messages.say(Messages.Kind.WARNS, Words.say("Crash: the %s broke against %s", [Words.say(landing.broken), Words.say(landing.against, [], "against")]))
		else:
			messages.say(Messages.Kind.NONE)
		return
	if readings.airspeed > readings.never_exceed:
		messages.say(Messages.Kind.WARNS, Words.say("Above the never-exceed speed"))
	elif flight.wheel_folds() and flight.wheel_up and flight.airbrakes > 0.05:
		messages.say(Messages.Kind.WARNS, Words.say(WHEEL_WARNING), "", KeyHelp.letter(KEY_G), Look.DARK)
	elif not rig.unplugged.is_empty():
		messages.say(Messages.Kind.WARNS, Words.say(UNPLUGGED))
	elif time < _notice_until and _notice != "":
		messages.say(Messages.Kind.TELLS, _notice)
	elif _say_launch(time) or _say_lesson(time):
		pass
	elif _still_air:
		var left := work.left()
		messages.say(Messages.Kind.TELLS, Words.say("Still air. Clouds and lift come in about %d s", maxi(ceili(left / 5.0) * 5, 5)), "", "", Look.INK, flight.air_progress())
	else:
		messages.say(Messages.Kind.NONE)


## What to do now for the launch. Returns false if nothing.
func _say_launch(time: float) -> bool:
	var launch := flight.launch()
	if launch.is_empty():
		return false
	match launch.phase:
		"stands":
			if flight.airbrakes > 0.02:
				messages.say(Messages.Kind.ASKS, Words.say("Close the airbrakes first"), "", KeyHelp.letter(KEY_W), Look.BLUE)
			else:
				messages.say(Messages.Kind.ASKS, Words.say("Pull the yellow handle when you are ready"), Words.say("Hooked on behind an aeroplane" if launch.tow else "Hooked on to the cable of a winch"), KeyHelp.letter(KEY_L), Look.NEXT)
			return true
		"slack":
			messages.say(Messages.Kind.TELLS, Words.say("The rope is being tightened" if launch.tow else "The cable is being tightened"))
			return true
		"goes":
			if launch.rocks:
				messages.say(Messages.Kind.ASKS, Words.say("The aeroplane rocks its wings: let the rope go"), "", KeyHelp.letter(KEY_L), Look.NEXT)
			return launch.rocks
	if _let_go.x < 0.0:
		_let_go = Vector2(time, flight.readings().clearance)
	# The instructor says better what to do now.
	if launch.why == "pilot" or time > _let_go.x + SAID_FOR or not lesson.is_empty():
		return false
	messages.say(Messages.Kind.TELLS if launch.why == "hook" else Messages.Kind.WARNS, Words.say(LET_GO[launch.why], _let_go.y if launch.why == "hook" else []))
	return true


## What the instructor asks for now, and how much of it is done. Returns false if nothing.
func _say_lesson(time: float) -> bool:
	var now := {} if lesson.is_empty() else flight.lesson()
	if now.is_empty() or now.state != "flying" and _lesson_over < 0.0:
		return false
	if now.state == "failed":
		messages.say(Messages.Kind.TEACHES, Words.say(now.why))
	elif now.state == "passed":
		messages.say(Messages.Kind.TEACHES, Words.say("The lesson is over"))
	else:
		var lines: Array = now.says.map(func(said: Array) -> String: return Words.say(said[0], Array(said[1])))
		if lines[0] != _asked:
			_asked = lines[0]
			_asked_at = time
		# In a headset, words hang in front of everything.
		if headset.on and time > _asked_at + SAID_FOR:
			return false
		var reached: String = Words.say(now.reached[0], Array(now.reached[1])) if now.done >= 0.0 else ""
		# The second line is what the bar shows already, unless it says what is wrong.
		var hint: String = lines[1] if lines.size() > 1 and (now.done < 0.0 or Array(now.says[1][1]).is_empty()) else ""
		messages.say(Messages.Kind.TEACHES, lines[0], hint, "", Look.INK, now.done, reached)
	return true


## The end of the flight has a page of its own, except after a lesson.
func _show_landing(delta: float) -> void:
	_flew = _flew or flight.readings().clearance > 5.0
	if not _flew or _landed_for < 0.0 or paused or not lesson.is_empty() or flight.is_replay():
		return
	var landing := flight.landing()
	if landing.is_empty() or not landing.get("stopped", false) and landing.broken == "":
		_landed_for = 0.0
		return
	_landed_for += delta
	if _landed_for < (LANDED_FOR if landing.get("stopped", false) else 2.0 * LANDED_FOR):
		return
	_landed_for = -1.0
	_open_menu("landed")
	menu.landed.tell(landing)


func _show_camera() -> void:
	var place := terrain.to_geographic(camera.global_position)
	var ground := terrain.ground_height(camera.global_position)
	messages.show_camera(place[2], place[2] - ground if not is_nan(ground) else 0.0, camera.speed * 3.6)


static func option(prefix: String, fallback: String) -> String:
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with(prefix):
			return argument.trim_prefix(prefix)
	return fallback
