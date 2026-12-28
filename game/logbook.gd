class_name Logbook
extends RefCounted
## Keeps the player's flights in a folder: each as the game needs it (".flight") and as an IGC file for other programs.
## IGC files that come from elsewhere lie next to them.

## Shorter flights are not worth keeping, seconds.
const WORTH := 60.0

var folder: String
## The file that this flight goes to, once it has been kept, without its ending.
var _file := ""


func _init(new_folder: String) -> void:
	folder = new_folder


## The next flight that is kept is another one.
func begin() -> void:
	_file = ""


## Keeps the flight so far, if it lasted `least` seconds. The next time, it replaces what was kept, until `begin`.
## `about` describes it: `date`, `hour` and whatever a replay needs. Returns where it is, or nothing.
func keep(flight: GliderFlight, about: Dictionary, least := WORTH) -> String:
	if flight.is_replay() or flight.kept_time() < least:
		return ""
	DirAccess.make_dir_recursive_absolute(folder)
	if _file == "":
		_file = _free(name_of(about))
	about.length = flight.kept_time()
	var path := folder.path_join(_file + ".flight")
	# All digits, or the air of the same place would be another one.
	var worked := flight.keep(path, JSON.stringify(about, "", true, true), PackedInt64Array(about.date), about.hour, ProjectSettings.get_setting("application/config/version"))
	return path if worked else ""


## Date, time and glider, as the files are called.
static func name_of(about: Dictionary) -> String:
	var minutes := int(about.hour * 60.0)
	var words := "%04d-%02d-%02d %02d.%02d %s" % [about.date[0], about.date[1], about.date[2], minutes / 60, minutes % 60, about.name]
	return words.validate_filename().replace(".flight", "")


## The name with a number after it if there is already such a file.
func _free(wanted: String) -> String:
	var found := wanted
	var number := 2
	while FileAccess.file_exists(folder.path_join(found + ".flight")) or FileAccess.file_exists(folder.path_join(found + ".igc")):
		found = "%s (%d)" % [wanted, number]
		number += 1
	return found


## Copies a flight that was recorded elsewhere. Returns its path here, or nothing if it cannot be read.
func import(path: String, flight: GliderFlight) -> String:
	if flight.look_into(path).is_empty():
		return ""
	if path.get_base_dir() == folder:
		return path
	DirAccess.make_dir_recursive_absolute(folder)
	var wanted := path.get_file().get_basename().validate_filename()
	var already := folder.path_join(wanted + ".igc")
	if FileAccess.file_exists(already) and FileAccess.get_sha256(already) == FileAccess.get_sha256(path):
		return already
	var here := folder.path_join(_free(wanted) + ".igc")
	return here if DirAccess.copy_absolute(path, here) == OK else ""


## All flights, the last ones first. Each has its `path`, whether it was `recorded` elsewhere, and `date`, `hour`, `length` and `name` of the glider.
func flights(flight: GliderFlight) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	if not DirAccess.dir_exists_absolute(folder):
		return found
	for file in DirAccess.get_files_at(folder):
		var path := folder.path_join(file)
		var about := {}
		match file.get_extension().to_lower():
			"flight":
				about = _sound(GliderFlight.about(path))
			"igc" when not FileAccess.file_exists(folder.path_join(file.get_basename() + ".flight")):
				about = flight.look_into(path)
				if not about.is_empty():
					about.merge({recorded = true, name = about.glider if about.glider != "" else file.get_basename()})
		if about.is_empty():
			continue
		about.path = path
		found.append(about)
	found.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return _when(a) > _when(b))
	return found


## What a kept flight says of itself. Empty if it makes no sense: the file may be damaged, or come from another version.
static func _sound(text: String) -> Dictionary:
	var said: Variant = JSON.parse_string(text) if text != "" else null
	if not said is Dictionary or not RealWeather.is_date(said.get("date")) or not said.get("weather") is Dictionary:
		return {}
	for key: String in ["hour", "length"]:
		if not Settings.is_number(said.get(key)) or said[key] < 0.0 or said[key] > 1e6:
			return {}
	for key: String in ["name", "glider"]:
		if not said.get(key) is String:
			return {}
	# Whatever is missing there is as usual for the air too. These are read by the pages.
	var known: Dictionary = WeatherPanel.USUAL
	said.weather = WeatherPanel.sound(said.weather).merged({wind_from = known.wind_from, wind_speed = known.wind_speed, temperature = known.temperature, hour = said.hour, visibility = known.visibility, station = 0.0})
	var usual := {place = "", lesson = "", highest = 0.0}
	for key: String in usual:
		said[key] = Settings.sound(said.get(key), usual[key])
	for key: String in ["begin", "tow", "people", "water", "detail"]:
		said[key] = Settings.right(key, said.get(key))
	return said


static func _when(about: Dictionary) -> String:
	return ("%04d-%02d-%02d" % [about.date[0], about.date[1], about.date[2]] if about.date.size() == 3 else "") + " %05.2f" % about.hour


## Moves a flight to the bin of the computer. Returns whether it worked.
static func throw_away(path: String) -> bool:
	var igc := path.get_basename() + ".igc"
	if path != igc and FileAccess.file_exists(igc):
		OS.move_to_trash(igc)
	return OS.move_to_trash(path) == OK
