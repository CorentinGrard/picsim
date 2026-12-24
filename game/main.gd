extends Node3D
## Fly the Twin III over the terrain around LFNL.
##
## Options go after "--":
##   --terrain=<folder>  use other tiles
##   --fly               start at once with the usual weather
##   --still             start at once in still air
##   --benchmark         fly a fixed path, print measurements and quit (see benchmark.gd)

enum View { COCKPIT, OUTSIDE, FREE }

const START_ABOVE_GROUND := 900.0
const START_HEADING := 135.0  # towards Pic Saint-Loup
const START_SPEED := 100.0
## Letters in brackets are replaced by those printed on the player's keyboard.
const HELP := "Click: take the stick   Mouse or arrows: stick   Right button: look around   {A} {D}: pedals   {S} {W}: open, close airbrakes
T: trim for this speed   C: outside view   V: show the air   M: variometer sound   F: free camera   Space: pause   Enter: same flight again   N: new weather   Escape: release the mouse   H: hide this"

@onready var terrain: Terrain = $Terrain
@onready var camera: Camera3D = $Camera
@onready var model: GliderModel = $Glider
@onready var pilot: Pilot = $Pilot
@onready var sound: CockpitAudio = $Sound
@onready var air: AirView = $Air
@onready var panel: WeatherPanel = $Weather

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
var detail := 40.0
var folder: String


func _ready() -> void:
	folder = option("--terrain=", ProjectSettings.globalize_path("res://").path_join("../data/terrain/lfnl"))
	var description := folder.path_join("tileset.json")
	var info = JSON.parse_string(FileAccess.get_file_as_string(description)) if FileAccess.file_exists(description) else null
	if info == null:
		$Info.text = "No terrain in %s\nSee the README to download and build it." % folder
		set_process(false)
		return
	start = info.start
	$Credits.text = info.credits + ("\n" + info.land_credits if info.has("land_credits") else "")
	$Help.text = HELP.format({A = _letter(KEY_A), D = _letter(KEY_D), S = _letter(KEY_S), W = _letter(KEY_W)})
	if not terrain.open(folder, start.lat, start.lon):
		set_process(false)
		return
	camera.global_position = Vector3(0, 1000, 0)
	$Controls.pilot = pilot
	flight.start(start.lat, start.lon, 1000, START_HEADING, START_SPEED)
	model.build(flight)
	var arguments := OS.get_cmdline_user_args()
	panel.visible = false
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
		if "--fly" in arguments:
			_prepare_air(panel.weather(), 40.0)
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
func _prepare_air(new_weather: Dictionary, new_detail: float) -> void:
	weather = new_weather
	detail = new_detail
	waiting = true
	flying = false
	panel.visible = false
	flight.start_air(folder, start.lat, start.lon, weather, detail, ProjectSettings.globalize_path("user://air"))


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
	if view == View.FREE:
		camera.rotation.z = 0.0


func _restart() -> void:
	var place := terrain.position_at(start.lat, start.lon, 0)
	var ground := terrain.ground_height(place)
	flight.start(start.lat, start.lon, (0.0 if is_nan(ground) else ground) + START_ABOVE_GROUND, START_HEADING, START_SPEED)
	pilot.reset(flight)
	flying = true
	paused = false
	$Message.text = ""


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
	# The origin may just have moved.
	model.global_transform = flight.placement(terrain)

	var readings := flight.readings()
	model.update(readings, flight.airbrakes)
	air.update(flight, terrain, delta)
	sound.update(readings, flight.airbrakes, flying and not paused and view != View.FREE)
	_keep_above_ground()
	_check_touchdown(readings)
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


## Landing is not simulated yet: the flight stops at the first contact.
func _check_touchdown(readings: Dictionary) -> void:
	if not flying or not placed:
		return
	var wheel := model.global_transform * model.wheel()
	var ground := terrain.ground_height(wheel)
	if not is_nan(ground) and terrain.to_geographic(wheel)[2] <= ground:
		flying = false
		$Message.text = "Touchdown at %d km/h, sinking at %.1f m/s\nPress Enter to fly again" % [readings.airspeed, -readings.climb]


func _write_info(readings: Dictionary) -> void:
	var place := terrain.to_geographic(camera.global_position)
	var ground := terrain.ground_height(model.global_position if view != View.FREE else camera.global_position)
	var lines := ["%d fps" % Engine.get_frames_per_second()]
	if view == View.FREE:
		lines.append("%.5f, %.5f" % [place[0], place[1]])
		lines.append("Altitude %d m, %d m above ground" % [place[2], place[2] - ground if not is_nan(ground) else 0.0])
		lines.append("Speed %d km/h (mouse wheel)" % (camera.speed * 3.6))
	else:
		lines.append("%d km/h   %+.1f m/s" % [readings.airspeed, readings.vario])
		lines.append("Altitude %d m, %d m above ground" % [readings.height, readings.height - ground if not is_nan(ground) else 0.0])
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
