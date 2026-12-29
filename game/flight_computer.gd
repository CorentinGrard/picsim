class_name FlightComputer
extends Node
## The flight computer on the panel: the real XCSoar, which runs beside the game (see `computer.rs` and `tools/xcsoar`). It knows
## only what the instruments measure, and finds out the rest by itself, as in a real glider.

## The screens that it can have: pixels, their size in metres, and what part of the height of the window it fills when it is
## shown larger.
const SCREENS := {
	"5 wide" = {pixels = Vector2i(800, 480), size = Vector2(0.108, 0.0648), fills = 0.366},
	"5 upright" = {pixels = Vector2i(480, 800), size = Vector2(0.0648, 0.108), fills = 0.60},
	"7 wide" = {pixels = Vector2i(800, 480), size = Vector2(0.152, 0.0912), fills = 0.46}}
## The sides of the board where its arm can be. Some gliders have a second board, with a hole for one of the screens.
const SIDES := ["right", "left", "board"]
const IN_BOARD := "5 upright"
## What a panel says of it, unless it says something else.
const USUAL := {screen = "5 wide", side = "right", light = 0.85}
## What keys and buttons do to it.
const EVENTS := {KEY_I: "Zoom in", KEY_O: "Zoom out", KEY_K: "ScreenModes", KEY_U: "MacCready up", KEY_J: "MacCready down"}
## Words and lines keep their size in inches on a screen with more pixels.
const DOTS := 186.0
## Pictures with more pixels than this, compared with those of `SCREENS`, would only take time.
const FINEST := 2.0
## Seconds before it starts again: after a jump to another moment of a flight, in case another jump follows, and after it ended
## by itself, which it may do once in a flight.
const SETTLES := 0.7
const TRIES_AGAIN := 1.5
## Where real flight computers look for a simulator, unless they are told otherwise.
const PORT := 4353
## Networks of this kind lead to no other device.
const NO_WAY := ["docker", "podman", "veth", "virbr", "vbox", "vmnet", "virtual", "vethernet", "loopback", "br-", "tun", "tap", "wg"]
## Seconds without news after which it is told the same again: it would think that its receiver is broken.
const REPEATS := 1.0
const BACK := 1.5
## Its settings that are always so, because the game depends on them, and because it asks questions otherwise.
const ALWAYS := {
	"DisclaimerAcknowledgedVersion" = "7.47.1", "LastSeenNewsVersion" = "7.47.1", "HideQuickGuideDialogOnStartup" = "1",
	"PortType" = "tcp_client", "PortIPAddress" = "127.0.0.1", "DeviceA" = "Condor3", "PortEnabled" = "1", "Port2Type" = "disabled",
	"PlanePath" = "%LOCAL_PATH%\\planes/picsim.xcp"}
## Those that the player may change there.
const WISHED := {
	"CloudEnabled" = "0", "DisableAutoLogger" = "1", "MapFile" = "%LOCAL_PATH%\\maps/picsim.xcm",
	"WPFileList" = "%LOCAL_PATH%\\waypoints/picsim.cup",
	# Its numbers for km, km/h, m/s, m, °C, hPa, kg/m² and kg, as on the dials. Else it takes those of the country.
	"DistanceUnit" = "1", "SpeedUnit" = "4", "TaskSpeedUnit" = "4", "LiftUnit" = "7", "AltitudeUnit" = "9", "TemperatureUnit" = "13",
	"Pressure" = "15", "WingLoadingUnit" = "19", "MassUnit" = "21"}
## Its numbers for other units, for the dials that decide which of its own it takes.
const UNITS := {airspeed = {"kt" = {"SpeedUnit" = "5"}}, altimeter = {"ft" = {"AltitudeUnit" = "10"}},
	vane = {"kt" = {"LiftUnit" = "5"}}, indicator = {"kt" = {"LiftUnit" = "5"}}, electronic = {"kt" = {"LiftUnit" = "5"}}, averager = {"kt" = {"LiftUnit" = "5"}}}
## How files with airspaces end, and what one of their lines begins with: those of OpenAir and of Tim Newport-Peace.
const AIRSPACES := ["txt", "openair", "air", "sua"]
const SIGNS := ["AC ", "TYPE=", "TITLE=", "INCLUDE="]
## Its languages by those of the game. "none" is English.
const LANGUAGES := {en = "none", fr = "fr.mo"}

## What it shows where it doesn't run: a flight over the terrain around LFNL.
const EXAMPLE: Texture2D = preload("res://panels/xcsoar_wide.webp")
const EXAMPLE_UPRIGHT: Texture2D = preload("res://panels/xcsoar_upright.webp")

## What its screens show, wherever they are.
static var picture := ImageTexture.create_from_image(Image.create_empty(8, 8, false, Image.FORMAT_RGBA8))
static var glass := _new_glass()

## Where it keeps its files, and where the map of the terrain is.
var folder := ""
var map := ""
## The airfields that it knows: name, latitude, longitude, height, metres, direction and length of a runway, and whether it is hard.
var airfields: Array[Dictionary] = []
## Whether it may run at all: not where nobody can see it, for instance in most tests.
var allowed := DisplayServer.get_name() != "headless"
## Which one is on the panel now, see `USUAL`. Empty if there is none.
var fitted := {}
var _units := {}
## So many pixels high is the largest place that shows its picture, beside the window of the game.
var tall := 0.0
var _link := ComputerLink.new()
var _devices := DeviceLink.new()
var _load := {}
var _moment := {}
## Where the flight begins: latitude and longitude, degrees.
var _home := Vector2.ZERO
var _time := 0.0
var _silent := 0.0
## Seconds until it starts again, or less than 0.
var _starts_in := -1.0
var _tried := false
var _finger := Vector2i(-1, -1)
## The example on its glass, see `show_example`.
var _example := {}


static func _new_glass() -> ShaderMaterial:
	var made := ShaderMaterial.new()
	made.shader = preload("res://screen.gdshader")
	made.set_shader_parameter("picture", picture)
	return made


## The program, next to the game once it is packaged, else where `tools/xcsoar/build.py` puts it. Empty if there is none.
static func program() -> String:
	var windows := OS.get_name() == "Windows"
	var called := "xcsoar.exe" if windows else "xcsoar"
	for place: String in [OS.get_executable_path().get_base_dir().path_join("xcsoar"), ProjectSettings.globalize_path("res://").path_join("../data/xcsoar/" + ("windows" if windows else "linux"))]:
		if FileAccess.file_exists(place.path_join(called)):
			return place.path_join(called)
	return ""


## What a panel says of its computer, without anything that makes no sense. Empty if it has none.
static func on_panel(panel: InstrumentPanel) -> Dictionary:
	for place: String in panel.places:
		var there: Dictionary = panel.places[place]
		if place.begins_with("front") and there.get("kind") is String and there.kind == "computer":
			return sound(there)
	return {}


## Its settings for the units on the dials in front.
static func _units_on(panel: InstrumentPanel) -> Dictionary:
	var found := {}
	for place: String in panel.places:
		if place.begins_with("front"):
			var there: Dictionary = panel.places[place]
			found.merge(UNITS.get(str(there.get("kind")), {}).get(str(there.get("unit")), {}))
	return found


static func sound(there: Dictionary) -> Dictionary:
	var light: Variant = there.get("light")
	var side: String = there.side if there.get("side") is String and there.side in SIDES else USUAL.side
	return {
		screen = IN_BOARD if side == "board" else there.screen if there.get("screen") is String and SCREENS.has(there.screen) else USUAL.screen,
		side = side,
		light = clampf(light, 0.2, 1.0) if Settings.is_number(light) else USUAL.light}


## Starts it for a flight, or stops it if this panel has none. `load` is the glider with its people and water, `date` is year,
## month and day, `hour` that of the start, UTC, `sea_level` the pressure there, hPa, and `home` the latitude and longitude of the
## airfield.
func begin(flight: GliderFlight, panel: InstrumentPanel, load: Dictionary, date: Array, hour: float, sea_level: float, home: Vector2) -> void:
	fitted = on_panel(panel)
	_units = _units_on(panel)
	_load = load
	_home = home
	_moment = {date = PackedInt64Array(date), hour = hour, sea_level = sea_level}
	_devices.plug_in(_moment.date, hour, sea_level)
	_time = flight.readings().get("time", 0.0)
	_tried = false
	_start()


func stop() -> void:
	fitted = {}
	_starts_in = -1.0
	_link.stop()
	_show()


## Starts it without a flight, for its settings: it then hears nothing.
func set_up(panel: InstrumentPanel, load: Dictionary, home: Vector2) -> void:
	fitted = on_panel(panel)
	_units = _units_on(panel)
	_load = load
	_home = home
	var now := Time.get_date_dict_from_system()
	_moment = {date = PackedInt64Array([now.year, now.month, now.day]), hour = 12.0, sea_level = 1013.25}
	_start()


## Takes its picture over. `follow` does so in flight.
func look() -> void:
	_link.draw(picture)
	_show()


func has_ended() -> bool:
	return _link.state() == "ended"


func runs() -> bool:
	return _link.state() == "runs"


## Keeps it going. Call it in every frame of a flight. `seen` tells whether anybody looks at it.
func follow(flight: GliderFlight, seen: bool, delta: float) -> void:
	if fitted.is_empty() and not _devices.is_open():
		return
	var time: float = flight.readings().time
	if time < _time - BACK:
		_starts_in = SETTLES
	_silent = 0.0 if time != _time else _silent + delta
	_time = time
	if _silent > REPEATS:
		_silent = 0.0
		_link.repeat()
		_devices.repeat()
	_devices.hear(flight)
	if fitted.is_empty():
		return
	_link.hear(flight)
	if _link.state() == "ended" and _starts_in < 0.0 and not _tried:
		push_warning("The flight computer stopped: ", _link.fault())
		_tried = true
		_starts_in = TRIES_AGAIN
	if _starts_in >= 0.0:
		_starts_in -= delta
		if _starts_in < 0.0:
			_start()
	if seen:
		_link.draw(picture)
	_show()


func _show() -> void:
	var seen: Dictionary = _example if _example else fitted if runs() else {}
	glass.set_shader_parameter("light", seen.get("light", 0.0))


static func example(screen: String) -> Texture2D:
	return EXAMPLE_UPRIGHT if screen == "5 upright" else EXAMPLE


## Shows an example on the screen that a panel describes, or with nothing again what really is there.
func show_example(of: Dictionary) -> void:
	_example = of
	glass.set_shader_parameter("picture", example(of.screen) if of else picture)
	_show()


func _start() -> void:
	_starts_in = -1.0
	var path := program()
	if fitted.is_empty() or path == "" or not allowed:
		_link.stop()
		return
	# Nothing of it is written while the last one may still use it, except these, which it only reads.
	for part: String in ["maps", "planes", "waypoints", "airspace"]:
		DirAccess.make_dir_recursive_absolute(folder.path_join(part))
	# Else it would ask whether to move files from an older version.
	_write(".xcsoar-subdir-layout-v1", "")
	_write("waypoints/picsim.cup", cup(airfields))
	_write("planes/picsim.xcp", GliderFlight.file_for_computer(_load.glider, _load.people, _load.water))
	var copy := folder.path_join("maps/picsim.xcm")
	if FileAccess.file_exists(map) and (not FileAccess.file_exists(copy) or FileAccess.get_md5(copy) != FileAccess.get_md5(map)):
		DirAccess.copy_absolute(map, copy)
	var pixels := _pixels()
	var always := ALWAYS.duplicate()
	always["CrewWeightTemplate"] = str(roundi(_load.people))
	always["HomeWaypoint"] = "-1"
	always["HomeLocation"] = "%.6f %.6f" % [_home.y, _home.x]
	var wished := WISHED.duplicate()
	wished["AirspaceFileList"] = "|".join(Array(airspaces()).map(func(file: String) -> String: return "%LOCAL_PATH%\\airspace/" + file))
	wished.merge(_units, true)
	wished["LanguageFile"] = LANGUAGES.get(TranslationServer.get_locale().left(2), "auto")
	_link.start(path, folder, pixels, roundi(DOTS * pixels.x / SCREENS[fitted.screen].pixels.x), always, wished)
	_link.plug_in(_moment.date, _moment.hour, _moment.sea_level)


## Lets real flight computers in the network hear the flight too, or no longer. Returns whether that was possible.
func send(on: bool, port := PORT, near := false) -> bool:
	if on:
		return _devices.open(port, near)
	_devices.close()
	return true


## How many of them listen, during a flight.
func devices() -> int:
	return _devices.devices()


## Where they find this computer in the network, the likeliest first.
static func addresses() -> PackedStringArray:
	var found := PackedStringArray()
	for one in IP.get_local_interfaces():
		var called := (str(one.name) + " " + str(one.friendly)).to_lower()
		if NO_WAY.any(func(part: String) -> bool: return called.contains(part)):
			continue
		for address: String in one.addresses:
			if address.count(".") == 3 and not address.begins_with("127.") and not address.begins_with("169.254."):
				found.append(address)
	return found


## The files with airspaces that the player has added.
func airspaces() -> PackedStringArray:
	var there := folder.path_join("airspace")
	if not DirAccess.dir_exists_absolute(there):
		return []
	return Array(DirAccess.get_files_at(there)).filter(func(file: String) -> bool: return file.get_extension().to_lower() in AIRSPACES)


## Copies one to the others. Returns false if it is none, or cannot be copied.
func add_airspace(path: String) -> bool:
	if not path.get_extension().to_lower() in AIRSPACES or not _has_airspace(FileAccess.get_file_as_bytes(path)):
		return false
	var there := folder.path_join("airspace")
	DirAccess.make_dir_recursive_absolute(there)
	# It takes all of them as one text, which must not become too long.
	var called := path.get_file().get_basename().validate_filename().replace("|", "_").left(40).strip_edges()
	return DirAccess.copy_absolute(path, there.path_join("%s.%s" % [called, path.get_extension().to_lower()])) == OK


static func _has_airspace(bytes: PackedByteArray) -> bool:
	return Array(bytes.get_string_from_ascii().split("\n")).any(func(line: String) -> bool:
		var words := line.strip_edges().to_upper()
		return SIGNS.any(func(one: String) -> bool: return words.begins_with(one)))


func drop_airspace(file: String) -> void:
	DirAccess.remove_absolute(folder.path_join("airspace").path_join(file.get_file()))


## Runways of two names that are closer than this belong to one airfield, metres.
const SAME_FIELD := 800.0


## The airfields of these runways, each once, with its longest one and the first name that it has. `height_of` gives the height of a place, metres.
static func airfields_of(runways: Array, height_of: Callable) -> Array[Dictionary]:
	var found := {}
	for runway: Dictionary in runways:
		var ends: Array = runway.ends
		var from := Vector2(ends[0][0], ends[0][1])
		var to := Vector2(ends[1][0], ends[1][1])
		var middle := (from + to) / 2.0
		# Northwards and eastwards, metres.
		var way := (to - from) * Vector2(1.0, cos(deg_to_rad(middle.x))) * 111_200.0
		# The number of the runway is the last word.
		var called: String = str(runway.name).rsplit(" ", false, 1)[0]
		for known: String in found:
			var apart := (middle - Vector2(found[known].latitude, found[known].longitude)) * Vector2(1.0, cos(deg_to_rad(middle.x))) * 111_200.0
			if apart.length() < SAME_FIELD:
				called = known
				break
		if not found.has(called) or found[called].length < way.length():
			found[called] = {
				name = called, latitude = middle.x, longitude = middle.y, height = height_of.call(middle.x, middle.y),
				direction = fposmod(rad_to_deg(atan2(way.y, way.x)), 180.0), length = way.length(), hard = runway.get("surface", "") != "grass"}
	var all: Array[Dictionary] = []
	all.assign(found.values())
	return all


## The same as a file that XCSoar reads (SeeYou's).
static func cup(fields: Array[Dictionary]) -> String:
	var lines := PackedStringArray(["name,code,country,lat,lon,elev,style,rwdir,rwlen,freq,desc"])
	for field in fields:
		lines.append("\"%s\",,,%s,%s,%.0fm,%d,%.0f,%.0fm,," % [
			str(field.name).replace("\"", "'"), _degrees(field.latitude, "NS", 2), _degrees(field.longitude, "EW", 3),
			field.height, 5 if field.hard else 2, field.direction, field.length])
	return "\r\n".join(lines) + "\r\n"


## Degrees and minutes without anything between them, for instance 4348.048N.
static func _degrees(value: float, sides: String, digits: int) -> String:
	# Thousandths of a minute, so that 60.000 minutes never come out.
	var whole := roundi(absf(value) * 60_000.0)
	return "%0*d%06.3f%s" % [digits, whole / 60_000, (whole % 60_000) / 1000.0, sides[0 if value >= 0.0 else 1]]


func _write(name_there: String, words: String) -> void:
	var file := FileAccess.open(folder.path_join(name_there), FileAccess.WRITE)
	if file:
		file.store_string(words)


## As many as the window shows when the computer is shown larger, so that its letters are sharp there.
func _pixels() -> Vector2i:
	var kind: Dictionary = SCREENS[fitted.screen]
	var shown: float = maxf(get_window().size.y * kind.fills, tall) / kind.pixels.y
	# Whole blocks of 8, or the shape would change a little.
	return Vector2i((Vector2(kind.pixels) * clampf(shown, 1.0, FINEST) / 8.0).round()) * 8


## A finger on the glass: `at` goes from 0 to 1, right and down. It is `down` until it is lifted.
func touch(at: Vector2, down: bool) -> void:
	if not runs():
		return
	var size := Vector2(picture.get_size())
	var there := Vector2i((at * size).clamp(Vector2.ZERO, size - Vector2.ONE))
	if down and there == _finger:
		return
	var what := "u" if not down else "d" if _finger.x < 0 else "m"
	if not down and _finger.x < 0:
		return
	_link.enter("%s %d %d" % [what, there.x, there.y])
	_finger = there if down else Vector2i(-1, -1)


## Whether a finger is on it.
func is_touched() -> bool:
	return _finger.x >= 0


## One of the keys in `EVENTS`.
func press(key: Key) -> void:
	_link.enter("e " + EVENTS[key])


func _exit_tree() -> void:
	_link.stop()
