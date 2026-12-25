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
##   --measure=<seconds> with --fly: time each part of the flight, then quit (see flight_benchmark.gd)
##   --benchmark         fly a fixed path, print measurements and quit (see benchmark.gd)
##   --photos=<folder>   save pictures and quit (see photos.gd)
##   --air=<folder>      keep prepared air elsewhere
##   --settings=<file>   keep settings elsewhere

enum View { COCKPIT, OUTSIDE, FREE }

## Letters in brackets are replaced by those printed on the player's keyboard.
const HELP := "Arrows: bank, and nose up or down   {S} {W}: open, close airbrakes (fully open: wheel brake)   {X}: closer to the instruments
Right button: look around   {C}: outside view   Space: pause   Escape: menu and all controls   {H}: hide this"
const CONTROLS := "FLYING
Arrow keys: bank, and nose up or down. The glider stays as you leave it.
Or click, then the mouse is the stick. Or a joystick, best set up on the other tab.
{A} {D}: pedals    {P}: pedals by themselves, or not    {T}: trim for this speed (with the mouse or a stick)
{S} {W}: open and close the airbrakes. Fully open, they pull the wheel brake.
{Q} {E}: flaps up and down, on gliders that have some    {R}: flaps by themselves again    {G}: wheel up or down
Page up, page down: pressure set on the altimeter

LOOKING
Right mouse button: look around    Mouse wheel: narrower or wider view    {X}: closer to the instruments
Home: with a headset, look straight ahead, then press it
{C}: outside view    {F}: free camera ({W} {A} {S} {D}, {Q} {E}, Shift to go faster)

SHOWING
{V}: show the wind (red air rises, blue air sinks, and it flows three times faster than in life)    {M}: variometer sound    {H}: hide the keys

Space: pause    Enter: same flight again    Escape: menu"
## Nothing in a glider warns of it, except this in most of them.
const WHEEL_WARNING := "Airbrakes open with the wheel up"
const UNPLUGGED := "A control is unplugged. The keyboard replaces it."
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
## The air is being prepared.
var waiting := false
var weather := {}
var detail := 32.0
var folder: String
## Name of one of the `BEGINNINGS`.
var begin := "high"
var runways: Array = []
## The one the flight starts from.
var runway := {}
var _windsocks: Array[Windsock] = []
var _credits: Array[String] = []
## Large dials for those who sit in a real cockpit.
var _dials := DialStrip.new()
## How far the pilot leans towards the board, from 0 to 1.
var _lean := 0.0
## The flight is paused because the headset was taken off.
var _taken_off := false
## Times each part of a frame, while measuring.
var _clock: Node = null


func _ready() -> void:
	settings = Settings.new(option("--settings=", ProjectSettings.globalize_path("user://settings.cfg")))
	folder = option("--terrain=", usual_terrain())
	var description := folder.path_join("tileset.json")
	var info = JSON.parse_string(FileAccess.get_file_as_string(description)) if FileAccess.file_exists(description) else null
	if info == null:
		$Info.text = Words.say("No terrain in %s\nSee the README to download and build it.", folder)
		set_process(false)
		return
	start = info.start
	if not terrain.open(folder, start.lat, start.lon):
		set_process(false)
		return
	# For fault reports, and for the checks of each release.
	print("Soaring Sim %s with %d tiles of terrain" % [ProjectSettings.get_setting("application/config/version"), terrain.stats().known])
	scenery.open(folder)
	flight.open_ground(folder, info.get("runways", []))
	for r in info.get("runways", []):
		runways.append(r.merged({name = "%s %s" % [info.title, r.name]}, true))
	runways.append_array(flight.more_runways())
	for place in flight.windsocks():
		_add_windsock(place[0], place[1])
	for key: String in ["credits", "scenery_credits", "landmark_credits", "land_credits"]:
		if info.has(key):
			_credits.append(info[key])
	_credits.append_array(CREDITS)
	Words.speak(settings.value("language"))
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
	menu.build(settings, flight, flight.ground_height(start.lat, start.lon), runways, rig)
	menu.fly.connect(_fly)
	menu.resumed.connect(_resume)
	menu.restarted.connect(_same_again)
	menu.left.connect(_leave)
	settings.changed.connect(_apply)
	get_window().size_changed.connect(_size_words)
	for key in ["language", "fullscreen", "vsync", "interface", "render_scale", "msaa", "clouds", "trees", "wind", "volume", "vario_sound", "automatic_pedals", "automatic_flaps", "mouse"]:
		_apply(key)

	camera.global_position = Vector3(0, 1000, 0)
	$Controls.pilot = pilot
	var known: String = option("--glider=", "")
	if known != "":
		flight.choose(known, settings.value("people"), 0.0)
	else:
		menu.gliders.apply(flight)
	runway = menu.starts.runway()
	begin = option("--start=", menu.starts.begin())
	if not StartPage.BEGINNINGS.has(begin):
		begin = "high"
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
		var chosen := menu.weather.weather()
		if WeatherPanel.DAYS.has(option("--day=", "")):
			chosen.merge(WeatherPanel.USUAL, true)
			chosen.merge(WeatherPanel.DAYS[option("--day=", "")], true)
		for pair in option("--set=", "").split(",", false):
			chosen[pair.get_slice(":", 0)] = float(pair.get_slice(":", 1))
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
			_prepare_air(chosen, cells)
		else:
			_open_menu("main")
	if settings.value("headset") and not headset.on:
		menu.tell("No headset", NO_HEADSET)


const NO_HEADSET := "The game found no VR headset, so it uses the screen.
Start SteamVR, or the program that came with the headset, then start the game again.
To stop looking for one, change it in the settings."
const CREDITS: Array[String] = [
	"Soaring Sim is free software, under the GNU General Public License, version 3 or later. It comes without any warranty.",
	"Gliders: performance as published by their makers, from Wikipedia. How each one is modelled is in data/gliders.csv.",
	"Shapes of gliders: measured on drawings from Wikimedia Commons by Andrew Watson (CC BY 4.0), CambridgePerson and NiD.29 (CC BY-SA 4.0), Kaboldy and Bob Kuykendall (CC BY-SA 3.0) and Frank Murmann (CC BY 3.0), else estimated from photographs.",
	"Magnetic field: IGRF-14, International Association of Geomagnetism and Aeronomy.",
]


## Follows a setting that has just changed.
func _apply(key: String) -> void:
	var value: Variant = settings.value(key)
	match key:
		"language": _speak(value)
		"fullscreen": get_window().mode = Window.MODE_FULLSCREEN if value else Window.MODE_WINDOWED
		"vsync": DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_ENABLED if value and not headset.on else DisplayServer.VSYNC_DISABLED)
		"headset":
			if value != headset.on:
				_start_again("vulkan" if value else "")
		"interface", "screen", "distance": _size_words()
		"render_scale": _picture().scaling_3d_scale = value
		"msaa": _picture().msaa_3d = value
		"clouds": sky.cloud_scale = value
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
	for key in [KEY_A, KEY_C, KEY_D, KEY_E, KEY_F, KEY_G, KEY_H, KEY_M, KEY_P, KEY_Q, KEY_R, KEY_S, KEY_T, KEY_V, KEY_W, KEY_X]:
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
func _size_words() -> void:
	var window := get_window()
	var needed := menu.needed() if menu.is_open() else WordSize.FLYING
	if headset.on:
		# The panel always looks the same, whatever the window.
		window.content_scale_factor = minf(window.size.x / needed.x, window.size.y / needed.y)
		return
	var farther := WordSize.farther(settings.value("screen"), settings.value("distance"))
	var density := 0.0 if DisplayServer.get_name() == "headless" else float(DisplayServer.screen_get_dpi(window.current_screen))
	window.content_scale_factor = WordSize.enlarged(window.size, density, settings.value("interface"), farther, needed)


func _open_menu(page: String) -> void:
	paused = true
	Input.mouse_mode = Input.MOUSE_MODE_CONFINED_HIDDEN if headset.on else Input.MOUSE_MODE_VISIBLE
	menu.open(page)
	_show(view)


func _resume() -> void:
	menu.close()
	paused = false
	_show(view)


func _same_again() -> void:
	menu.close()
	if weather.is_empty():
		_restart()
	else:
		_prepare_air(weather, detail)


## Back to the main page. The glider waits in the sky behind it.
func _leave() -> void:
	waiting = false
	flying = false
	$Message.text = ""
	view = View.OUTSIDE
	_open_menu("main")


func _fly() -> void:
	menu.gliders.apply(flight)
	menu.weather.remember()
	menu.starts.remember()
	runway = menu.starts.runway()
	begin = menu.starts.begin()
	menu.close()
	_prepare_air(menu.weather.weather(), menu.weather.detail())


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
	if event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_LEFT: Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
			MOUSE_BUTTON_WHEEL_UP: settings.store("view", maxf(settings.value("view") - 5.0, VIEWS[0]))
			MOUSE_BUTTON_WHEEL_DOWN: settings.store("view", minf(settings.value("view") + 5.0, VIEWS[1]))
	elif event is InputEventKey and event.pressed:
		match event.physical_keycode:
			KEY_PAGEUP: flight.subscale = minf(flight.subscale + 1.0, 1050.0)
			KEY_PAGEDOWN: flight.subscale = maxf(flight.subscale - 1.0, 950.0)
		if event.echo:
			return
		match event.physical_keycode:
			KEY_SPACE: paused = not paused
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
	if free:
		camera.rotation.z = 0.0
		camera.fov = 60.0


## Where the flight starts: the middle of the runway, or of the terrain.
func _home() -> Array:
	if runway.is_empty():
		return [start.lat, start.lon]
	return [(runway.ends[0][0] + runway.ends[1][0]) / 2.0, (runway.ends[0][1] + runway.ends[1][1]) / 2.0]


## Hangs the glider where the flight begins.
func _put_glider() -> void:
	var from: Dictionary = StartPage.BEGINNINGS[begin]
	if from.has("before") and not runway.is_empty():
		_start_near_runway(from)
	else:
		var home := _home()
		flight.start(home[0], home[1], flight.ground_height(home[0], home[1]) + from.height, from.get("heading", 135.0), flight.usual_speed())
	# Low down, pilots have already lowered it.
	if from.has("before"):
		flight.wheel_up = false
	pilot.reset(flight)


func _restart() -> void:
	_put_glider()
	flying = true
	paused = false
	$Message.text = ""
	_show(View.COCKPIT if view == View.OUTSIDE else view)


## Threshold and end of the runway, landing against the wind, in the terrain's coordinates.
func _runway_in_use() -> Array[Vector3]:
	var ends: Array[Vector3] = []
	for end in runway.ends:
		ends.append(terrain.position_at(end[0], end[1], flight.ground_height(end[0], end[1])))
	var from := deg_to_rad(weather.get("wind_from", 0.0))
	var upwind := Vector3(sin(from), 0, -cos(from))
	if (ends[1] - ends[0]).dot(upwind) < 0.0:
		ends.reverse()
	return ends


func _start_near_runway(from: Dictionary) -> void:
	var ends := _runway_in_use()
	var along := ((ends[1] - ends[0]) * Vector3(1, 0, 1)).normalized()
	var left := Vector3(along.z, 0, -along.x)
	var place := terrain.to_geographic(ends[0] - along * from.before + left * from.left)
	var height: float = terrain.to_geographic(ends[0])[2] + from.height
	flight.start(place[0], place[1], height, rad_to_deg(atan2(along.x, -along.z)) + from.turned, flight.usual_speed())


func _add_windsock(latitude: float, longitude: float) -> void:
	var sock := Windsock.new()
	sock.place = [latitude, longitude, flight.ground_height(latitude, longitude)]
	add_child(sock)
	_windsocks.append(sock)


func _show_windsocks(delta: float) -> void:
	for sock in _windsocks:
		var at := sock.place
		sock.visible = terrain.position_at(at[0], at[1], at[2]).distance_to(camera.global_position) < 2500.0
		if sock.visible:
			sock.update(terrain, flight.wind_at(at[0], at[1], at[2] + Windsock.POLE), delta)


func _process(delta: float) -> void:
	if not placed and not is_nan(terrain.ground_height(camera.global_position)):
		placed = true
	if waiting and placed:
		var done := flight.air_progress()
		$Message.text = Words.say("Preparing the air: %d%%", done * 100)
		if done >= 1.0:
			waiting = false
			_restart()
	var t := Time.get_ticks_usec()
	if flying and (paused or view == View.FREE):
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
	if _dials.visible:
		_dials.update(model.cockpit.dials(), instruments.compass)
	_show_windsocks(delta)
	t = _count("dials, socks", t)
	wind.update(flight, terrain, camera, delta)
	t = _count("wind", t)
	sky.update(flight, terrain, headset.camera if headset.on else camera, lens, pixels, model.global_position)
	t = _count("sky", t)
	sound.update(readings, flight.airbrakes, flying and not paused and view != View.FREE)
	_keep_above_ground()
	_tell_landing()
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
		camera.global_transform = model.global_transform * Transform3D(head, model.eye() + Vector3(0, -0.05, -0.10) * near)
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
	if flight.waits_for_air() and view != View.FREE:
		$Message.text = Words.say("The air is coming back around the glider")
		return
	var landing := flight.landing()
	if landing.is_empty():
		var forgotten: bool = flight.wheel_folds() and flight.wheel_up and flight.airbrakes > 0.05
		$Message.text = WHEEL_WARNING if forgotten else UNPLUGGED if not rig.unplugged.is_empty() else ""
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
