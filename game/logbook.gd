class_name Logbook
extends RefCounted
## Keeps the player's flights in a folder: each as the game needs it (".flight") and as an IGC file for other programs.
## IGC files that come from elsewhere lie next to them.

## Shorter flights are not worth keeping, seconds.
const WORTH := 60.0

var folder: String
## The file that this flight goes to, once it has been kept, without its ending.
var _file := ""
## What each file tells, so that it is read once only, and the newest flight, with the time when the folder was last looked at.
var _stories := {}
var _newest := {}
var _looked := -1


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
	_stories.erase(path)
	_looked = -1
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


## All flights, the last ones first, whatever their date in the game. Each has its `path`, whether it was `recorded` elsewhere, and `date`, `hour`, `length` and `name` of the glider.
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
	var known: Dictionary = Weather.USUAL
	said.weather = Weather.sound(said.weather).merged({wind_from = known.wind_from, wind_speed = known.wind_speed, temperature = known.temperature, hour = said.hour, visibility = known.visibility, station = Weather.TOLD_AT})
	var usual := {place = "", lesson = "", highest = 0.0}
	for key: String in usual:
		said[key] = Settings.sound(said.get(key), usual[key])
	for key: String in ["begin", "tow", "above", "people", "water", "detail"]:
		said[key] = Settings.right(key, said.get(key))
	return said


## What a kept flight tells, see `GliderFlight.story`. Empty if it cannot be read.
func story(path: String) -> Dictionary:
	if not _stories.has(path):
		_stories[path] = GliderFlight.story(path, 160)
	return _stories[path]


## The flight that the player flew last, whatever its date in the game, or nothing.
func newest() -> Dictionary:
	var latest := 0
	var path := ""
	if DirAccess.dir_exists_absolute(folder):
		for file in DirAccess.get_files_at(folder):
			if file.get_extension().to_lower() == "flight":
				var time := FileAccess.get_modified_time(folder.path_join(file))
				if time > latest:
					latest = time
					path = folder.path_join(file)
	if path == "":
		return {}
	if latest != _looked or _newest.get("path", "") != path:
		_looked = latest
		_newest = _sound(GliderFlight.about(path))
		if not _newest.is_empty():
			_newest.path = path
	return _newest


## When a flight was flown, as people say it. That of a flight recorder knows its own day; others happened when the player
## flew them.
static func day_of(about: Dictionary) -> String:
	if about.has("recorded"):
		return Weather.date_words(about.date) if about.date.size() == 3 else Words.say("Unknown day")
	var there: int = Time.get_time_zone_from_system().bias * 60
	var then := int(FileAccess.get_modified_time(about.path)) + there
	var now := int(Time.get_unix_time_from_system()) + there
	var day := Time.get_datetime_dict_from_unix_time(then)
	var clock := "%02d:%02d" % [day.hour, day.minute]
	match now / 86400 - then / 86400:
		0: return Words.say("Today, %s", clock)
		1: return Words.say("Yesterday, %s", clock)
	if day.year == Time.get_date_dict_from_system().year:
		return "%s %d %s" % [Words.say(DatePage.WEEKDAYS[day.weekday]), day.day, Words.say(Weather.MONTHS[day.month - 1])]
	return Weather.date_words([day.year, day.month, day.day])


## Seconds since 1970 when a flight was flown: a real one on its own day, the others when the player flew them.
static func _when(about: Dictionary) -> float:
	if not about.has("recorded"):
		return FileAccess.get_modified_time(about.path)
	if about.date.size() != 3:
		return 0.0
	return Time.get_unix_time_from_datetime_dict({year = about.date[0], month = about.date[1], day = about.date[2]}) + about.hour * 3600.0


## Moves a flight to the bin of the computer. Returns whether it worked.
static func throw_away(path: String) -> bool:
	var igc := path.get_basename() + ".igc"
	if path != igc and FileAccess.file_exists(igc):
		OS.move_to_trash(igc)
	return OS.move_to_trash(path) == OK
