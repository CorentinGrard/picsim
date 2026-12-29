extends Node3D
## Fly any glider over the terrain that `tools/terrain` prepared.
##
## Options go after "--":
##   --terrain=<folder>  use other tiles
##   --fly               start at once, with the last glider and weather
##   --still             start at once in still air
##   --glider=<id>       see data/gliders.csv
##   --day=<name>        weather, see `DAYS` in weather_panel.gd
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

enum View { COCKPIT, OUTSIDE, FREE }

## Letters in brackets are replaced by those printed on the player's keyboard.
const HELP := "Arrows: bank, and nose up or down   {S} {W}: open, close airbrakes (fully open: wheel brake)   {L}: launch, then let the cable go   {X}: closer to the instruments
Right button: look around   {C}: outside view   Space: pause   Escape: menu and all controls   {H}: hide this"
const CONTROLS := "FLYING
Arrow keys: bank, and nose up or down. The glider stays as you leave it.
Or click, then the mouse is the stick. Or a joystick, best set up on the other tab.
{A} {D}: pedals    {P}: pedals by themselves, or not    {T}: trim for this speed (with the mouse or a stick)
{S} {W}: open and close the airbrakes. Fully open, they pull the wheel brake.
{Q} {E}: flaps up and down, on gliders that have some    {R}: flaps by themselves again    {G}: wheel up or down
{L}: ready for the launch. Later, let the cable or the rope go.
Page up, page down: pressure set on the altimeter

LOOKING
Right mouse button: look around    Mouse wheel: narrower or wider view    {X}: closer to the instruments
Home: with a headset, look straight ahead, then press it
{C}: outside view    {F}: free camera ({W} {A} {S} {D}, {Q} {E}, Shift to go faster)

SHOWING
{V}: show the wind (red air rises, blue air sinks, and it flows three times faster than in life)    {M}: variometer sound    {H}: hide the keys

Space: pause    Enter: same flight again    Escape: menu

WATCHING A KEPT FLIGHT
Space: stop and go on    Left, right: 10 seconds back or ahead    Up, down: faster or slower
{T}: fly on from here    {C}, {F}: other views    Right mouse button: look around"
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
const SAID_FOR := 7.0
## A lesson above open country begins so high above it, metres, and lessons are towed up to so many metres.
const IN_COUNTRY := {height = 400.0}
const LESSON_TOW := 500.0
## Seconds between the end of a lesson and the words of the instructor.
const LOOKS_BACK := 3.0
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
var rig := Rig.new()
var headset := Headset.new()
var flight := GliderFlight.new()
var start: Dictionary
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
var folder: String
## Name of one of the `BEGINNINGS`, and how far an aeroplane tows, metres.
var begin := "high"
var tow := 600.0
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
## Something that the player should know, and until when, in seconds of flight.
var _notice := ""
var _notice_until := 0.0
## When the glider was let go, in seconds of flight, and how high.
var _let_go := Vector2(-1.0, 0.0)
## Times each part of a frame, while measuring.
var _clock: Node = null


func _ready() -> void:
	sky.sound = sound
	var look := Look.theme()
	for words: Label in [$Message, $Help, $Info]:
		words.theme = look
	$Message.theme_type_variation = Look.HEADING
	$Info.theme_type_variation = Look.FIGURES
	settings = Settings.new(option("--settings=", ProjectSettings.globalize_path("user://settings.cfg")))
	folder = option("--terrain=", usual_terrain())
	var description := folder.path_join("tileset.json")
	var info = JSON.parse_string(FileAccess.get_file_as_string(description)) if FileAccess.file_exists(description) else null
	if info == null:
		$Info.text = Words.say("No terrain in %s\nSee the README to download and build it.", folder)
		set_process(false)
		return
	start = info.start
	if not terrain.open(folder, start.lat, start.lon, info.get("runways", [])):
		set_process(false)
		return
	# For fault reports, and for the checks of each release.
	print("PicSim %s with %d tiles of terrain" % [ProjectSettings.get_setting("application/config/version"), terrain.stats().known])
	scenery.open(folder)
	flight.open_ground(folder, info.get("runways", []))
	for r in info.get("runways", []):
		runways.append(r.merged({name = "%s %s" % [info.title, r.name]}, true))
	runways.append_array(flight.more_runways())
	for place in flight.windsocks():
		_add_windsock(place[0], place[1])
	for key: String in ["credits", "scenery_credits", "woods_credits", "ways_credits", "landmark_credits", "land_credits"]:
		if info.has(key):
			_credits.append(info[key])
	_credits.append_array(CREDITS)
	Words.speak(settings.value("language"))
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
	menu.build(settings, flight, [start.lat, start.lon], flight.ground_height(start.lat, start.lon), runways, rig, logbook, real_weather)
	add_child(replay)
	replay.build(flight, menu.theme())
	replay.taken_over.connect(_take_over)
	replay.air_wanted.connect(_air_of_now)
	menu.flights.watch.connect(_watch)
	menu.watched.connect(_watch_this)
	menu.taught.connect(_teach)
	menu.debrief.next.connect(func() -> void: _teach(menu.lessons.after(lesson.id)))
	get_window().files_dropped.connect(_bring_in)
	menu.fly.connect(_fly)
	menu.resumed.connect(_resume)
	menu.restarted.connect(_same_again)
	menu.left.connect(_leave)
	settings.changed.connect(_apply)
	get_window().size_changed.connect(_size_words)
	# Words only get smaller then: other lines would break, and sizes could go back and forth.
	menu.grown.connect(func() -> void: _size_words(get_window().content_scale_factor), CONNECT_DEFERRED)
	for key in ["language", "fullscreen", "vsync", "interface", "render_scale", "msaa", "clouds", "ground", "shadows", "trees", "wind", "volume", "vario_sound", "automatic_pedals", "automatic_flaps", "mouse"]:
		_apply(key)

	camera.global_position = Vector3(0, 1000, 0)
	$Controls.pilot = pilot
	_load = menu.gliders.load_of()
	var known: String = option("--glider=", "")
	if known != "":
		_load = {glider = known, name = menu.gliders.name_of(known), people = settings.value("people"), water = 0.0}
	_choose_glider()
	runway = menu.starts.runway()
	begin = option("--start=", menu.starts.begin())
	if not StartPage.BEGINNINGS.has(begin):
		begin = "high"
	tow = menu.starts.tow()
	_put_glider()
	model.build(flight)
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
		var chosen := WeatherPanel.of(day, other) if WeatherPanel.DAYS.has(day) else menu.weather.weather().merged(other, true)
		if not chosen.has("levels"):
			chosen.day = chosen.month * 30.4 - 15.0
		var cells := float(option("--detail=", str(menu.weather.detail())))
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
			_open_menu("main")
	if settings.value("headset") and not headset.on:
		menu.tell("No headset", NO_HEADSET)


const NO_HEADSET := "The game found no VR headset, so it uses the screen.
Start SteamVR, or the program that came with the headset, then start the game again.
To stop looking for one, change it in the settings."
const CREDITS: Array[String] = [
	"PicSim is free software, under the GNU General Public License, version 3 or later. It comes without any warranty.",
	"Gliders: performance as published by their makers, from Wikipedia. How each one is modelled is in data/gliders.csv.",
	"Shapes of gliders: measured on drawings from Wikimedia Commons by Andrew Watson (CC BY 4.0), CambridgePerson and NiD.29 (CC BY-SA 4.0), Kaboldy and Bob Kuykendall (CC BY-SA 3.0) and Frank Murmann (CC BY 3.0), else estimated from photographs.",
	"Weather of real days: Weather data by Open-Meteo.com, from the models of national weather services, under the CC BY 4.0 licence.",
	"Usual warmth of the sea and moisture of the soil: NOAA Physical Sciences Laboratory, in the public domain.",
	"Ground close up: photographs of materials from ambientCG.com, in the public domain (CC0 1.0).",
	"Trees: pictures of scanned trees from PolyHaven.com, by Rob Tuytel, Rico Cilliers, James Ray Cock and Jenelle van Heerden, in the public domain (CC0 1.0).",
	"Magnetic field: IGRF-14, International Association of Geomagnetism and Aeronomy.",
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
		"shadows": scenery.show_shadows_to(value, $Sky/Sun)
		"trees": scenery.show_trees_to(value)
		"wind": wind.visible = value
		"volume": AudioServer.set_bus_volume_db(0, linear_to_db(maxf(value, 0.0001)))
		"vario_sound": sound.vario_on = value
		"automatic_pedals": pilot.automatic_pedals = value
		"automatic_flaps": flight.automatic_flaps = value
		"mouse": pilot.mouse = value
		"help", "numbers", "dials": _show(view)


func _speak(language: String) -> void:
	Words.speak(language)
	var letters := {}
	for key in [KEY_A, KEY_C, KEY_D, KEY_E, KEY_F, KEY_G, KEY_H, KEY_L, KEY_M, KEY_P, KEY_Q, KEY_R, KEY_S, KEY_T, KEY_V, KEY_W, KEY_X]:
		letters[OS.get_keycode_string(key)] = _letter(key)
	$Help.text = Words.say(HELP).format(letters)
	menu.reword(Words.say(CONTROLS).format(letters), "\n\n".join(_credits.map(func(line: String) -> String: return Words.say(line))))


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
		# The panel always looks the same, whatever the window.
		window.content_scale_factor = minf(minf(window.size.x / needed.x, window.size.y / needed.y), at_most)
		return
	var farther := WordSize.farther(settings.value("screen"), settings.value("distance"))
	var density := 0.0 if DisplayServer.get_name() == "headless" else float(DisplayServer.screen_get_dpi(window.current_screen))
	window.content_scale_factor = minf(WordSize.enlarged(window.size, density, settings.value("interface"), farther, needed), at_most)


func _open_menu(page: String) -> void:
	paused = true
	_keep_flight()
	menu.can_watch = flying and not flight.is_replay() and flight.kept_time() > 5.0
	Input.mouse_mode = Input.MOUSE_MODE_CONFINED_HIDDEN if headset.on else Input.MOUSE_MODE_VISIBLE
	menu.open(page)
	_show(view)


func _resume() -> void:
	menu.close()
	paused = false
	_show(view)


func _same_again() -> void:
	_keep_flight()
	menu.close()
	if weather.is_empty():
		_restart()
	else:
		_prepare_air(weather, detail)


## Back to the main page. The glider waits in the sky behind it.
func _leave() -> void:
	_keep_flight()
	if not replayed.is_empty():
		_stop_watching()
		_put_glider()
	waiting = false
	flying = false
	lesson = {}
	$Message.text = ""
	view = View.OUTSIDE
	_open_menu("main")


func _fly() -> void:
	_keep_flight()
	_stop_watching()
	lesson = {}
	menu.gliders.remember()
	_load = menu.gliders.load_of()
	_choose_glider()
	menu.weather.remember()
	menu.starts.remember()
	runway = menu.starts.runway()
	begin = menu.starts.begin()
	tow = menu.starts.tow()
	menu.close()
	_prepare_air(menu.weather.weather(), menu.weather.detail())


## Begins a lesson, with the glider and at the airfield of the last flight, in air that suits it.
func _teach(new_lesson: Dictionary) -> void:
	_keep_flight()
	_stop_watching()
	flying = false
	lesson = new_lesson
	_load = menu.gliders.load_of()
	_choose_glider()
	runway = menu.starts.runway()
	begin = lesson.begin
	tow = LESSON_TOW
	menu.close()
	weather = WeatherPanel.of("Calm evening" if lesson.calm else "Cumulus")
	if begin == "fields":
		var home: Array = [start.lat, start.lon] if runway.is_empty() else runway.ends[0]
		_country = Array(flight.open_country(home[0], home[1], randf()))
	if _country.is_empty() if begin == "fields" else not _find_room(begin):
		_leave()
		menu.tell("Lessons", "There is no room for this lesson in this terrain.")
		return
	_prepare_air(weather, menu.weather.detail())


## Takes the chosen runway, or else the nearest one where a glider can be launched like this, if it must be.
func _find_room(launched: String) -> bool:
	if runway.is_empty():
		return false
	if not StartPage.BEGINNINGS[launched].has("by"):
		return true
	var here: Array = runway.ends[0]
	var near := runways.duplicate()
	near.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return _metres(here, a.ends[0]).length() < _metres(here, b.ends[0]).length())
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
	menu.debrief.tell(lesson.title, now, menu.lessons.after(lesson.id).is_empty(), flight.landing().is_empty())
	_open_menu("debrief")


## What the instructor asks for now.
func _lesson_words(time: float) -> String:
	var now := {} if lesson.is_empty() else flight.lesson()
	if now.is_empty():
		return ""
	if now.state == "failed":
		return Words.say(now.why)
	if now.state == "passed":
		return Words.say("The lesson is over") if _lesson_over >= 0.0 else ""
	var lines: Array = now.says.map(func(said: Array) -> String: return Words.say(said[0], Array(said[1])))
	if lines[0] != _asked:
		_asked = lines[0]
		_asked_at = time
	# In a headset, words hang in front of everything.
	if headset.on:
		return lines[0] if time < _asked_at + SAID_FOR else ""
	return "\n".join(lines)


func _choose_glider() -> void:
	flight.choose(_load.glider, _load.people, _load.water)


## Everything that it takes to see the flight again.
func _about() -> Dictionary:
	var date: Array = weather.get("date", [])
	if date.is_empty():
		date = [Time.get_date_dict_from_system().year, int(weather.get("month", 6)), 15]
	return _load.merged({
		weather = weather, detail = detail, date = date, hour = _began, at = _home(), place = runway.get("name", ""),
		begin = begin, tow = tow, highest = _highest, lesson = lesson.get("title", "")})


## Keeps the flight so far, unless it is too short, already kept, or the player doesn't want it.
func _keep_flight() -> void:
	if flying and replayed.is_empty() and settings.value("keep_flights") and _clock == null and not weather.is_empty():
		logbook.keep(flight, _about())


## Shows a kept flight again.
func _watch(about: Dictionary) -> void:
	_keep_flight()
	flying = false
	lesson = {}
	replayed = about
	_load = {glider = about.glider, name = menu.gliders.name_of(about.glider), people = about.people, water = about.water}
	_choose_glider()
	for r: Dictionary in runways:
		if r.name == about.get("place", ""):
			runway = r
	menu.close()
	if about.get("that_day", false):
		about.weather = await _weather_then(about)
		if replayed != about:
			# The player has gone elsewhere meanwhile.
			return
	_prepare_air(about.weather, about.get("detail", menu.weather.detail()))


## The weather of a real flight, from the internet, or that which the player has chosen.
func _weather_then(about: Dictionary) -> Dictionary:
	waiting = true
	asking = true
	$Message.text = Words.say("Asking Open-Meteo.com for the weather of that day")
	var date: Array = Array(about.date)
	var said: Variant = await real_weather.fetch(about.at[0], about.at[1], date)
	asking = false
	if said is RealWeather.Day:
		about.said = said
		var day := WeatherPanel.real_from(said, date, about.hour, flight.ground_height(about.at[0], about.at[1]))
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
		then = WeatherPanel.real_from(replayed.said, Array(replayed.date), hour, weather.station)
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
	begin = again.get("begin", "high")
	logbook.begin()
	paused = false
	_note(Words.say("You fly"), flight.readings().time)
	_show(View.COCKPIT)


## Files dropped on the window.
func _bring_in(files: PackedStringArray) -> void:
	if not menu.is_open():
		_open_menu("pause" if flying else "main")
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
	flight.subscale = weather.get("pressure", 1013.0)
	var home := _home()
	weather.station = flight.ground_height(home[0], home[1])
	# Haze reaches as high as thermals, which start from the ground.
	sky.haze_top = maxf(weather.get("mixed_to", 1900.0), weather.station + 300.0)
	sky.visibility = 1000.0 * weather.get("visibility", 50.0)
	flight.start_air(folder, home[0], home[1], weather, detail, option("--air=", ProjectSettings.globalize_path("user://air")))
	# The landscape loads there meanwhile.
	_put_glider()
	model.build(flight)
	_show(View.OUTSIDE)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_ESCAPE:
		_escape()
		return
	if waiting or menu.is_open():
		return
	var watching := flight.is_replay()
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
			KEY_C: _show(View.COCKPIT if view == View.OUTSIDE else View.OUTSIDE)
			KEY_F: _show(View.COCKPIT if view == View.FREE else View.FREE)
			KEY_V: settings.store("wind", not settings.value("wind"))
			KEY_M: settings.store("vario_sound", not sound.vario_on)
			KEY_P: settings.store("automatic_pedals", not pilot.automatic_pedals)
			KEY_H: settings.store("help", not settings.value("help"))
			KEY_HOME: headset.centre()


func _escape() -> void:
	if not menu.is_open():
		if waiting:
			_leave()
		else:
			_open_menu("pause")
	elif not menu.back() and flying:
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
	$Controls.visible = not free and playing and settings.value("numbers") and not headset.on
	$Info.visible = playing and (free or settings.value("numbers"))
	$Help.visible = playing and settings.value("help") and not headset.on
	$Message.visible = playing
	# The headset hides the real cockpit, if there is one.
	var real_cockpit: bool = settings.value("dials") != "cockpit" and not headset.on
	model.set_inside(view == View.COCKPIT, real_cockpit)
	_dials.visible = view == View.COCKPIT and real_cockpit and playing
	_dials.on_top = settings.value("dials") == "top"
	for text: Label in [$Info, $Help]:
		text.offset_top = 12.0 + (_dials.height() if _dials.visible and _dials.on_top else 0.0)
	# A flight recorder knows nothing of them.
	$Controls.visible = $Controls.visible and not replayed.has("recorded")
	replay.visible = not replayed.is_empty() and flying and playing
	if free:
		camera.rotation.z = 0.0
		camera.fov = 60.0


## Where the air is prepared, and most flights start: the middle of the runway, or of the terrain.
func _home() -> Array:
	if not replayed.is_empty():
		return replayed.at
	if runway.is_empty():
		return [start.lat, start.lon]
	return [(runway.ends[0][0] + runway.ends[1][0]) / 2.0, (runway.ends[0][1] + runway.ends[1][1]) / 2.0]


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
		var height := flight.clear_height(home[0], home[1], ground + from.height)
		if absf(height - ground - from.height) > 1.0:
			_note(Words.say("Clouds are in the way: you start %d m above the ground", roundi((height - ground) / 10.0) * 10))
		flight.start(home[0], home[1], height, from.get("heading", 135.0), flight.usual_speed())
	# Low down, pilots have already lowered it.
	if not from.has("height") or from.has("before"):
		flight.wheel_up = false
	pilot.reset(flight)
	$Message.add_theme_font_size_override("font_size", 32 if lesson.is_empty() else 24)
	if not lesson.is_empty():
		_lesson_over = 0.0
		_asked = ""
		var ends := [] if runway.is_empty() else _ends_in_use()
		flight.teach(lesson.id, PackedFloat64Array([] if ends.is_empty() else ends[0] + ends[1]), runway.get("width", 0.0))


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
	_highest = 0.0
	flying = true
	if flight.is_replay():
		Input.mouse_mode = Input.MOUSE_MODE_CONFINED_HIDDEN if headset.on else Input.MOUSE_MODE_VISIBLE
		var path := flight.trail()
		trail.build(path)
		replay.open(replayed.hour, replayed.has("recorded"), path.heights)
	paused = false
	$Message.text = ""
	_show(View.COCKPIT if view == View.OUTSIDE else view)


## Latitude and longitude of the threshold and of the end of the runway, against the wind.
func _ends_in_use() -> Array:
	var ends: Array = runway.ends.duplicate()
	var from := deg_to_rad(weather.get("wind_from", 0.0))
	var there := _metres(ends[0], ends[1])
	if there.dot(Vector2(sin(from), cos(from))) < 0.0:
		ends.reverse()
	return ends


## East and north from one place to another nearby.
static func _metres(from: Array, to: Array) -> Vector2:
	return Vector2((to[1] - from[1]) * cos(deg_to_rad(from[0])), to[0] - from[0]) * 111200.0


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
	var along := _metres(ends[0], ends[1]).normalized().dot(Vector2(sin(wind), cos(wind))) * float(weather.get("wind_speed", 0.0))
	if along < TAILWIND:
		ways.append([ends[1], ends[0]])
	for way: Array in ways:
		var there := _metres(way[0], way[1])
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
			sock.hang(flight.blow_windsock(sock.number, at[2], 0.0 if paused else delta))


func _process(delta: float) -> void:
	if not placed and not is_nan(terrain.ground_height(camera.global_position)):
		placed = true
	if waiting and placed and not asking:
		var done := flight.air_progress()
		$Message.text = Words.say("Preparing the air: %d%%", done * 100)
		if done >= 1.0:
			waiting = false
			_restart()
	var t := Time.get_ticks_usec()
	if flying and flight.is_replay():
		var step := replay.advance(0.0 if paused else delta)
		pilot.watch(flight, delta)
		# The air follows whoever looks.
		flight.watch(terrain, camera.global_position if view == View.FREE else model.global_position, step)
	elif flying and (paused or view == View.FREE):
		# The free camera leaves the glider hanging in the air until the pilot is back, and takes the air with it.
		flight.watch(terrain, camera.global_position, 0.0 if paused else delta)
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
	model.update(readings, instruments, flight, delta)
	t = _count("glider", t)
	replay.above(_dials.height() if _dials.visible and not _dials.on_top else 0.0)
	$Controls.offset_top = -170.0 - replay.height()
	if _dials.visible:
		_dials.update(model.cockpit.dials(), instruments.compass)
	_show_windsocks(delta)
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
	_tell_landing()
	if flying and not waiting:
		_end_lesson(delta)
	_write_info(readings)
	_count("words", t)


func _count(part: String, from: int) -> int:
	return _clock.count(part, from) if _clock else from


func _place_headset() -> void:
	var seat := camera.global_transform
	if view != View.COCKPIT:
		# The horizon stays level.
		seat.basis = Basis(Vector3.UP, seat.basis.get_euler().y)
	# In flight, only what must be read.
	$Info.visible = paused and not menu.is_open()
	headset.update(seat, menu.is_open() or paused or $Message.text != "", menu.is_open())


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
		if menu.is_open() and not flying:
			pilot.look.x += 0.05 * delta
		# Follows the direction of flight but stays level.
		var nose := -model.global_basis.z
		var turn := Basis(Vector3.UP, atan2(-nose.x, -nose.z) - pilot.look.x) * Basis(Vector3.RIGHT, pilot.look.y - 0.18)
		camera.global_transform = Transform3D(turn, model.global_position + turn * Vector3(0, 1.0, 6.0 + 0.62 * _wing_span()))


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


func _tell_landing() -> void:
	if not flying or waiting:
		return
	if flight.is_replay():
		$Message.text = ""
		return
	if flight.waits_for_air() and view != View.FREE:
		$Message.text = Words.say("The air is coming back around the glider")
		return
	var landing := flight.landing()
	if landing.is_empty():
		var forgotten: bool = flight.wheel_folds() and flight.wheel_up and flight.airbrakes > 0.05
		var time: float = flight.readings().time
		var pulled := _launch_words(time)
		var asked := _lesson_words(time)
		if asked != "" and pulled != "":
			# One thing at a time: the instructor waits for the tow pilot, and says better what to do afterwards.
			match flight.launch().phase:
				"goes": asked = ""
				"free": pulled = ""
		var lines := [_notice if time < _notice_until else "", pulled, asked].filter(func(line: String) -> bool: return line != "")
		$Message.text = WHEEL_WARNING if forgotten else UNPLUGGED if not rig.unplugged.is_empty() else "\n".join(lines)
		return
	var lines := []
	if landing.broken != "":
		lines.append(Words.say("Crash: the %s broke against %s", [Words.say(landing.broken), Words.say(landing.against, [], "against")]))
		if not landing.has("stopped"):
			$Message.text = lines[0]
			return
	elif not landing.stopped:
		$Message.text = ""
		return
	elif landing.sink > landing.firm:
		lines.append(Words.say("Hard landing: the glider needs an inspection"))
	else:
		lines.append(Words.say("Smooth landing" if landing.sink < 0.8 else "Landed"))
	lines.append(Words.say("Touched at %d km/h, sinking at %.1f m/s, %.1f g at most", [landing.airspeed, maxf(landing.sink, 0.0), landing.hardest]))
	if landing.stopped:
		lines.append(Words.say("Rolled %d m, stopped on %s", [landing.distance, Words.say(landing.on, [], "against")]))
	lines.append(Words.say("Press Enter to fly again"))
	$Message.text = "\n".join(lines)


## What to do now for the launch, or nothing.
func _launch_words(time: float) -> String:
	var launch := flight.launch()
	if launch.is_empty():
		return ""
	var key := _letter(KEY_L)
	match launch.phase:
		"stands":
			var lines := [Words.say("Hooked on behind an aeroplane" if launch.tow else "Hooked on to the cable of a winch")]
			lines.append(Words.say("Close the airbrakes first" if flight.airbrakes > 0.02 else "Press {key} when you are ready").format({key = key}))
			return "\n".join(lines)
		"slack":
			return Words.say("The rope is being tightened" if launch.tow else "The cable is being tightened")
		"goes":
			return Words.say("The aeroplane rocks its wings: let the rope go with {key}").format({key = key}) if launch.rocks else ""
	if _let_go.x < 0.0:
		_let_go = Vector2(time, flight.readings().clearance)
	if launch.why == "pilot" or time > _let_go.x + SAID_FOR:
		return ""
	return Words.say(LET_GO[launch.why], _let_go.y if launch.why == "hook" else [])


func _write_info(readings: Dictionary) -> void:
	var place := terrain.to_geographic(camera.global_position)
	var ground := terrain.ground_height(camera.global_position)
	var lines := ["%d fps" % Engine.get_frames_per_second()]
	if view == View.FREE:
		lines.append("%.5f, %.5f" % [place[0], place[1]])
		lines.append(Words.say("Altitude %d m, %d m above ground", [place[2], place[2] - ground if not is_nan(ground) else 0.0]))
		lines.append(Words.say("Speed %d km/h (mouse wheel)", camera.speed * 3.6))
	else:
		lines.append(Words.say("%d km/h   %+.1f m/s", [readings.airspeed, readings.vario]))
		if is_finite(readings.clearance):
			lines.append(Words.say("Altitude %d m, %d m above ground", [readings.height, maxf(readings.clearance, 0.0)]))
		else:
			lines.append(Words.say("Altitude %d m", readings.height))
		if readings.wind_speed > 1.0:
			lines.append(Words.say("Wind %d km/h from %03d°", [readings.wind_speed, roundi(readings.wind_from / 10.0) * 10 % 360]))
		if wind.visible:
			lines.append(Words.say("Air here %+.1f m/s", readings.lift))
		if readings.airspeed > readings.never_exceed:
			lines.append(Words.say("ABOVE NEVER-EXCEED SPEED"))
	if paused and not menu.is_open():
		lines.append(Words.say("Paused"))
	$Info.text = "\n".join(lines)


static func _letter(key: Key) -> String:
	var label := key if DisplayServer.get_name() == "headless" else DisplayServer.keyboard_get_label_from_physical(key)
	# The sign itself rather than its English name, such as "Comma".
	return String.chr(label) if label > KEY_SPACE and label < KEY_SPECIAL else OS.get_keycode_string(label)


## Next to the program once it is packaged, else next to the project.
static func usual_terrain() -> String:
	var near := OS.get_executable_path().get_base_dir().path_join("data/terrain/lfnl")
	return near if DirAccess.dir_exists_absolute(near) else ProjectSettings.globalize_path("res://").path_join("../data/terrain/lfnl")


static func option(prefix: String, fallback: String) -> String:
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with(prefix):
			return argument.trim_prefix(prefix)
	return fallback
