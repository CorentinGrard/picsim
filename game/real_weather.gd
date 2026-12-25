class_name RealWeather
extends Node
## Asks Open-Meteo.com what the air was, or will be, like on a day, and keeps the answers for days without internet.
##
## It is asked only when the player presses a button, and told a place, rounded to a kilometre, and a date.
## Their data is free for uses that earn nothing, under the CC BY 4.0 licence, if they are named.

const PAST := "https://historical-forecast-api.open-meteo.com/v1/forecast"
const NEAR := "https://api.open-meteo.com/v1/forecast"
## First year with the air at all heights.
const FIRST := 2022
## Days ahead that are forecast.
const AHEAD := 15
## Days after which a day is no longer changed, and hours after which a forecast is asked again.
const SETTLED := 5
const FRESH := 3
const PRESSURES: Array[int] = [1000, 975, 950, 925, 900, 850, 800, 700, 600, 500, 400, 300, 250, 200, 150]
## Order of the numbers of a level in real_day.rs, after its pressure.
const EACH: Array[String] = ["geopotential_height", "temperature", "relative_humidity", "wind_direction", "wind_speed"]
const GROUND := {
	temperature = "temperature_2m", dew_point = "dew_point_2m", pressure = "pressure_msl",
	middle = "cloud_cover_mid", high = "cloud_cover_high", mixed = "boundary_layer_height"}

var folder: String


func _init(new_folder: String) -> void:
	folder = new_folder


## Each hour of the day at a place, for `GliderFlight.weather_of`, or words that say what went wrong.
func fetch(latitude: float, longitude: float, date: Array) -> Variant:
	var path := _path(latitude, longitude, date)
	var ahead := days_ahead(date)
	if FileAccess.file_exists(path):
		var age := Time.get_unix_time_from_system() - FileAccess.get_modified_time(path)
		if age < FRESH * 3600.0 or age > (SETTLED - ahead) * 86400.0:
			var kept := of_day(latitude, longitude, date)
			if not kept.is_empty():
				return kept
	if date[0] < FIRST:
		return Words.say("The air at all heights is known since %d only.", FIRST)
	if ahead > AHEAD:
		return Words.say("Forecasts reach %d days ahead.", AHEAD)
	var asked := ["latitude=%.2f" % latitude, "longitude=%.2f" % longitude, "timezone=GMT", "wind_speed_unit=ms"]
	for end: String in ["start_date", "end_date"]:
		asked.append("%s=%04d-%02d-%02d" % ([end] + date))
	var wanted: Array = GROUND.values()
	for pressure in PRESSURES:
		wanted.append_array(EACH.map(func(what: String) -> String: return "%s_%dhPa" % [what, pressure]))
	asked.append("hourly=" + ",".join(wanted))
	var request := HTTPRequest.new()
	request.timeout = 25.0
	add_child(request)
	var words := Words.say("Open-Meteo.com, which knows the weather, could not be reached.")
	var answer := []
	if request.request((NEAR if ahead > -SETTLED else PAST) + "?" + "&".join(asked)) == OK:
		answer = await request.request_completed
	request.queue_free()
	if answer.is_empty() or answer[0] != HTTPRequest.RESULT_SUCCESS or answer[1] != 200:
		# What was said before is better than nothing.
		var kept := of_day(latitude, longitude, date)
		return words if kept.is_empty() else kept
	var text: String = answer[3].get_string_from_utf8()
	var hours := read(text)
	if hours.is_empty():
		return Words.say("Open-Meteo.com does not know the air of that day.")
	DirAccess.make_dir_recursive_absolute(folder)
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file:
		file.store_string(text)
	return hours


## What was asked before, without the internet. Empty if there is nothing.
func of_day(latitude: float, longitude: float, date: Array) -> Array[Dictionary]:
	var path := _path(latitude, longitude, date)
	return read(FileAccess.get_file_as_string(path)) if FileAccess.file_exists(path) else ([] as Array[Dictionary])


func _path(latitude: float, longitude: float, date: Array) -> String:
	return folder.path_join("%.2f %.2f %04d-%02d-%02d.json" % ([latitude, longitude] + date))


static func days_ahead(date: Array) -> int:
	var now := int(Time.get_unix_time_from_system() / 86400.0)
	return int(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]}) / 86400) - now


## From 1 to 366.
static func day_of_year(date: Array) -> int:
	var first := Time.get_unix_time_from_datetime_dict({year = date[0], month = 1, day = 1})
	return int(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]}) - first) / 86400 + 1


static func exists(date: Array) -> bool:
	var back := Time.get_datetime_dict_from_unix_time(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]}))
	return back.month == date[1] and back.day == date[2]


## Turns the answer into hours. Empty if something that is needed is missing.
static func read(text: String) -> Array[Dictionary]:
	var none: Array[Dictionary] = []
	var said: Variant = JSON.parse_string(text)
	if not said is Dictionary or not said.get("hourly") is Dictionary:
		return none
	var table: Dictionary = said.hourly
	var count: int = table.get("time", []).size()
	var number := func(key: String, i: int) -> float:
		var column: Variant = table.get(key)
		return column[i] if column is Array and i < column.size() and column[i] is float else NAN
	var hours: Array[Dictionary] = []
	for i in count:
		var hour := {}
		for key: String in GROUND:
			hour[key] = number.call(GROUND[key], i)
		# Few models tell these.
		for key: String in ["middle", "high", "mixed"]:
			hour[key] = 0.0 if is_nan(hour[key]) else hour[key] * (1.0 if key == "mixed" else 0.01)
		if is_nan(hour.temperature) or is_nan(hour.dew_point) or is_nan(hour.pressure):
			return none
		var levels := PackedFloat64Array()
		for pressure in PRESSURES:
			var level := EACH.map(func(what: String) -> float: return number.call("%s_%dhPa" % [what, pressure], i))
			if not level.any(is_nan):
				levels.append(pressure)
				levels.append_array(PackedFloat64Array(level))
		hour.levels = levels
		hours.append(hour)
	return hours
