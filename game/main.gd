extends Node3D
## Fly the Twin III over the terrain around LFNL.
##
## Options go after "--":
##   --terrain=<folder>  use other tiles
##   --fly               start at once with the usual weather
##   --still             start at once in still air
##   --start=<name>      high, circuit or final
##   --benchmark         fly a fixed path, print measurements and quit (see benchmark.gd)
##   --photos=<folder>   save pictures of the usual weather and quit (see photos.gd)
##   --air=<folder>      keep prepared air elsewhere

enum View { COCKPIT, OUTSIDE, FREE }

const START_SPEED := 100.0
## Ways to start. High: over the airfield, towards Pic Saint-Loup. The others follow the runway in use:
## distance before the threshold, distance to the left of the runway and height above it, in metres.
const STARTS := {
	high = {title = "900 m above the airfield", height = 900.0, heading = 135.0},
	circuit = {title = "Circuit: downwind, 250 m", before = -350.0, left = 600.0, height = 250.0, turned = 180.0},
	final = {title = "Final approach, 130 m", before = 1100.0, left = 0.0, height = 130.0, turned = 0.0},
}
## Letters in brackets are replaced by those printed on the player's keyboard.
const HELP := "Arrows: bank, and nose up or down   Or click, then mouse: stick   Right button: look around   {A} {D}: pedals   P: automatic pedals   {S} {W}: open, close airbrakes (fully open: wheel brake)
T: trim for this speed   C: outside view   V: show the air   M: variometer sound   F: free camera   Space: pause   Enter: same flight again   N: new weather   Escape: release the mouse   H: hide this"

@onready var terrain: Terrain = $Terrain
@onready var scenery: SceneryView = $Scenery
@onready var camera: Camera3D = $Camera
@onready var model: GliderModel = $Glider
@onready var pilot: Pilot = $Pilot
@onready var sound: CockpitAudio = $Sound
@onready var air: AirView = $Air
@onready var sky: SkyView = $Sky
@onready var panel: WeatherPanel = $Weather
@onready var windsock: Windsock = $Windsock

var flight := GliderFlight.new()
var start: Dictionary
var view := View.COCKPIT
## Vertical resolution used to choose tiles; the benchmark replaces it.
var pixels_per_radian := 0.0
var placed := false
var flying := false
var paused := false
## The air is being prepared, or its weather is still to be chosen.
var waiting := false
var weather := {}
var detail := 32.0
var folder: String
## Name of one of the `STARTS`.
var begin := "high"
var runways: Array = []


func _ready() -> void:
	folder = option("--terrain=", ProjectSettings.globalize_path("res://").path_join("../data/terrain/lfnl"))
	var description := folder.path_join("tileset.json")
	var info = JSON.parse_string(FileAccess.get_file_as_string(description)) if FileAccess.file_exists(description) else null
	if info == null:
		$Info.text = "No terrain in %s\nSee the README to download and build it." % folder
		set_process(false)
		return
	start = info.start
	runways = info.get("runways", [])
	$Credits.text = "\n".join(["credits", "scenery_credits", "land_credits"].filter(func(key: String) -> bool: return info.has(key)).map(func(key: String) -> String: return info[key]))
	$Help.text = HELP.format({A = _letter(KEY_A), D = _letter(KEY_D), S = _letter(KEY_S), W = _letter(KEY_W)})
	if not terrain.open(folder, start.lat, start.lon):
		set_process(false)
		return
	scenery.open(folder)
	flight.open_ground(folder, runways)
	windsock.visible = false
	camera.global_position = Vector3(0, 1000, 0)
	$Controls.pilot = pilot
	flight.start(start.lat, start.lon, 1000, STARTS.high.heading, START_SPEED)
	model.build(flight)
	begin = option("--start=", begin)
	if not STARTS.has(begin):
		begin = "high"
	var arguments := OS.get_cmdline_user_args()
	panel.visible = false
	panel.flight = flight
	panel.station = flight.ground_height(start.lat, start.lon)
	panel.set_starts(STARTS if not runways.is_empty() else {high = STARTS.high}, begin)
	panel.chosen.connect(_prepare_air)
	if "--benchmark" in arguments:
		_show(View.FREE)
		var benchmark := preload("res://benchmark.gd").new()
		benchmark.main = self
		add_child(benchmark)
	elif "--still" in arguments:
		_show(View.COCKPIT)
	else:
		waiting = true
		_show(View.OUTSIDE)
		if option("--photos=", "") != "":
			var photos := preload("res://photos.gd").new()
			photos.main = self
			photos.folder = option("--photos=", "")
			add_child(photos)
			var chosen := panel.weather()
			for pair in option("--set=", "").split(",", false):
				chosen[pair.get_slice(":", 0)] = float(pair.get_slice(":", 1))
			_prepare_air(chosen, float(option("--detail=", str(detail))))
		elif "--fly" in arguments:
			_prepare_air(panel.weather(), float(option("--detail=", str(detail))))
		else:
			panel.visible = true


func _choose_weather() -> void:
	waiting = true
	flying = false
	Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	_show(View.OUTSIDE)
	$Message.text = ""
	panel.visible = true


## Air already prepared for the same weather is ready in a second, and always the same.
func _prepare_air(new_weather: Dictionary, new_detail: float, new_begin := begin) -> void:
	weather = new_weather
	detail = new_detail
	begin = new_begin
	waiting = true
	flying = false
	panel.visible = false
	flight.start_air(folder, start.lat, start.lon, weather, detail, option("--air=", ProjectSettings.globalize_path("user://air")))


func _unhandled_input(event: InputEvent) -> void:
	if waiting:
		return
	if event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	elif event is InputEventKey and event.pressed and not event.echo:
		match event.physical_keycode:
			KEY_ESCAPE: Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
			KEY_SPACE: paused = not paused
			KEY_ENTER:
				if weather.is_empty():
					_restart()
				else:
					_prepare_air(weather, detail)
			KEY_N: _choose_weather()
			KEY_C: _show(View.COCKPIT if view == View.OUTSIDE else View.OUTSIDE)
			KEY_F: _show(View.COCKPIT if view == View.FREE else View.FREE)
			KEY_V: air.visible = not air.visible
			KEY_M: sound.vario_on = not sound.vario_on
			KEY_H: $Help.visible = not $Help.visible


func _show(new_view: View) -> void:
	view = new_view
	camera.controlled = view == View.FREE
	pilot.set_process_unhandled_input(view != View.FREE)
	$Controls.visible = view != View.FREE
	# They would cover the instruments.
	$Credits.visible = view != View.COCKPIT
	if view == View.FREE:
		camera.rotation.z = 0.0


func _restart() -> void:
	var from: Dictionary = STARTS[begin]
	if from.has("before") and not runways.is_empty():
		_start_near_runway(from)
	else:
		flight.start(start.lat, start.lon, flight.ground_height(start.lat, start.lon) + from.height, from.get("heading", STARTS.high.heading), START_SPEED)
	pilot.reset(flight)
	flying = true
	paused = false
	$Message.text = ""
	if not runways.is_empty():
		_place_windsock()


## Threshold and end of the first runway, landing against the wind, in the terrain's coordinates.
func _runway_in_use() -> Array[Vector3]:
	var ends: Array[Vector3] = []
	for end in runways[0].ends:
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
	flight.start(place[0], place[1], height, rad_to_deg(atan2(along.x, -along.z)) + from.turned, START_SPEED)


func _place_windsock() -> void:
	var ends := _runway_in_use()
	var along := (ends[1] - ends[0]).normalized()
	var side: Vector3 = Vector3(along.z, 0, -along.x) * (runways[0].width / 2.0 + 8.0)
	var place := terrain.to_geographic(ends[0].lerp(ends[1], 0.25) + side)
	windsock.place = [place[0], place[1], flight.ground_height(place[0], place[1])]
	windsock.visible = true


func _process(delta: float) -> void:
	if not placed and not is_nan(terrain.ground_height(camera.global_position)):
		placed = true
		_restart()
		flying = not waiting
	if waiting and placed and not panel.visible:
		var done := flight.air_progress()
		$Message.text = "Preparing the air: %d%%" % (done * 100)
		if done >= 1.0:
			waiting = false
			if view != View.COCKPIT:
				_show(View.COCKPIT)
			_restart()
	# The free camera leaves the glider hanging in the air until the pilot is back.
	if flying and not paused and view != View.FREE:
		pilot.move(flight, delta)
		flight.advance(delta)
	model.global_transform = flight.placement(terrain)
	_place_camera()

	var scale_now := pixels_per_radian
	if scale_now == 0.0:
		scale_now = get_viewport().size.y / (2.0 * tan(deg_to_rad(camera.fov) / 2.0))
	camera.global_transform = terrain.update_view(camera.global_position, scale_now) * camera.global_transform
	scenery.update(terrain, camera.global_position)
	# The origin may just have moved.
	model.global_transform = flight.placement(terrain)

	var readings := flight.readings()
	model.update(readings, flight)
	if windsock.visible:
		var at := windsock.place
		windsock.update(terrain, flight.wind_at(at[0], at[1], at[2] + Windsock.POLE), delta)
	air.update(flight, terrain, delta)
	sky.update(flight, terrain, camera, model.global_position)
	sound.update(readings, flight.airbrakes, flying and not paused and view != View.FREE)
	_keep_above_ground()
	_tell_landing()
	_write_info(readings)


func _place_camera() -> void:
	if view == View.COCKPIT:
		var head := Basis.from_euler(Vector3(pilot.look.y - 0.06, -pilot.look.x, 0))
		camera.global_transform = model.global_transform * Transform3D(head, model.eye())
	elif view == View.OUTSIDE:
		# Follows the direction of flight but stays level.
		var nose := -model.global_basis.z
		var turn := Basis(Vector3.UP, atan2(-nose.x, -nose.z) - pilot.look.x) * Basis(Vector3.RIGHT, pilot.look.y - 0.18)
		camera.global_transform = Transform3D(turn, model.global_position + turn * Vector3(0, 1.0, 17))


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
	var landing := flight.landing()
	if landing.is_empty():
		$Message.text = ""
		return
	var lines := []
	if landing.broken != "":
		lines.append("Crash: the %s broke against %s" % [landing.broken, landing.against])
		if not landing.has("stopped"):
			$Message.text = lines[0]
			return
	elif not landing.stopped:
		$Message.text = ""
		return
	elif landing.sink > landing.firm:
		lines.append("Hard landing: the glider needs an inspection")
	else:
		lines.append("Smooth landing" if landing.sink < 0.8 else "Landed")
	lines.append("Touched at %d km/h, sinking at %.1f m/s, %.1f g at most" % [landing.airspeed, maxf(landing.sink, 0.0), landing.hardest])
	if landing.stopped:
		lines.append("Rolled %d m, stopped on %s" % [landing.distance, landing.on])
	lines.append("Press Enter to fly again")
	$Message.text = "\n".join(lines)


func _write_info(readings: Dictionary) -> void:
	var place := terrain.to_geographic(camera.global_position)
	var ground := terrain.ground_height(camera.global_position)
	var lines := ["%d fps" % Engine.get_frames_per_second()]
	if view == View.FREE:
		lines.append("%.5f, %.5f" % [place[0], place[1]])
		lines.append("Altitude %d m, %d m above ground" % [place[2], place[2] - ground if not is_nan(ground) else 0.0])
		lines.append("Speed %d km/h (mouse wheel)" % (camera.speed * 3.6))
	else:
		lines.append("%d km/h   %+.1f m/s" % [readings.airspeed, readings.vario])
		if is_finite(readings.clearance):
			lines.append("Altitude %d m, %d m above ground" % [readings.height, maxf(readings.clearance, 0.0)])
		else:
			lines.append("Altitude %d m" % readings.height)
		if readings.wind_speed > 1.0:
			lines.append("Wind %d km/h from %03d°" % [readings.wind_speed, roundi(readings.wind_from / 10.0) * 10 % 360])
		if air.visible:
			lines.append("Air here %+.1f m/s" % readings.lift)
		if readings.airspeed > readings.never_exceed:
			lines.append("ABOVE NEVER-EXCEED SPEED")
	if paused:
		lines.append("Paused")
	$Info.text = "\n".join(lines)


static func _letter(key: Key) -> String:
	return OS.get_keycode_string(DisplayServer.keyboard_get_label_from_physical(key))


static func option(prefix: String, fallback: String) -> String:
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with(prefix):
			return argument.trim_prefix(prefix)
	return fallback
