class_name RealWeather
extends Node
## Asks Open-Meteo.com what the air was, or will be, like on a day, and keeps the answers for days without internet.
##
## It is asked only when the player presses a button, and told a place, rounded to a kilometre, a date, and points
## around that place, to know the weather that comes from there and to find the sea.
## Their data is free for uses that earn nothing, under the CC BY 4.0 licence, if they are named.

const PAST := "https://historical-forecast-api.open-meteo.com/v1/forecast"
const NEAR := "https://api.open-meteo.com/v1/forecast"
const SEA := "https://marine-api.open-meteo.com/v1/marine"
## The sea is looked for so far away, km, in eight directions.
const SEA_WITHIN: Array[int] = [20, 45, 80]
## The weather is asked for in a square of places so far apart, km, with the player's in the middle.
const APART := 100.0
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
## How much of the sky low clouds cover, percent. Without it, as in files of versions up to 0.2, the moisture tells.
const LOW := "cloud_cover_low"
## What falls during the hour before, mm: all of it, and what of it comes from showers. Then the energy that air wins by
## rising, J/kg. Files of versions up to 0.2 don't have them.
const FALLS := "precipitation"
const SHOWERS := "showers"
const ENERGY := "cape"
## Rain is that of a front, and not of storms, which the game makes by itself, if clouds of middle height cover more than
## the second of these parts of the sky, and if there is less energy than the first of these, J/kg. In between, a part of it
## is. Around LFNL, nine tenths of the rain of March to October falls from such clouds, most of it without any energy.
const COVERED: Array[float] = [0.5, 0.8]
const CALM: Array[float] = [200.0, 600.0]
## What the ground gives to the air. It tells how wet the soil is. Files of versions up to 0.2 don't have them.
const FROM_LAND := {heat = "sensible_heat_flux", vapour = "latent_heat_flux"}

## What the service said of one day.
class Day:
	## Each hour at the place itself, for `GliderFlight.weather_of`. Empty if the service doesn't know enough.
	var hours: Array[Dictionary] = []
	## The places around, at the crossings of these, degrees, both from the lowest. Empty if only the place itself is known.
	var latitudes := []
	var longitudes := []
	## Their `height` above the sea, metres, and their `hours`, in rows from the south-west. The place itself is among them.
	var there: Array[Dictionary] = []


var folder: String


func _init(new_folder: String) -> void:
	folder = new_folder


## The `Day` at a place, or words that say what went wrong.
func fetch(latitude: float, longitude: float, date: Array) -> Variant:
	var path := _path(latitude, longitude, date)
	var ahead := days_ahead(date)
	if FileAccess.file_exists(path):
		var age := Time.get_unix_time_from_system() - FileAccess.get_modified_time(path)
		if age < FRESH * 3600.0 or age > (SETTLED - ahead) * 86400.0:
			var kept := of_day(latitude, longitude, date)
			if not kept.hours.is_empty():
				return kept
	if date[0] < FIRST:
		return Words.say("The air at all heights is known since %d only.", FIRST)
	if ahead > AHEAD:
		return Words.say("Forecasts reach %d days ahead.", AHEAD)
	var on_day := "timezone=GMT"
	for end: String in ["start_date", "end_date"]:
		on_day += "&%s=%04d-%02d-%02d" % ([end] + date)
	var wanted: Array = GROUND.values() + FROM_LAND.values() + [LOW, FALLS, SHOWERS, ENERGY]
	for pressure in PRESSURES:
		wanted.append_array(EACH.map(func(what: String) -> String: return "%s_%dhPa" % [what, pressure]))
	var address := NEAR if ahead > -SETTLED else PAST
	var square := _square(latitude, longitude)
	var text := await _ask(address, "hourly=%s&wind_speed_unit=ms&%s&%s" % [",".join(wanted), _named(square), on_day], 40.0)
	if text == "":
		# What was said before is better than nothing.
		var kept := of_day(latitude, longitude, date)
		return Words.say("Open-Meteo.com, which knows the weather, could not be reached.") if kept.hours.is_empty() else kept
	var said := {places = JSON.parse_string(text), latitudes = square[0], longitudes = square[1]}
	if read(JSON.stringify(said)).hours.is_empty():
		return Words.say("Open-Meteo.com does not know the air of that day.")
	said.sea = nearest_sea(await _ask(SEA, "hourly=sea_surface_temperature&%s&%s" % [_named(_around(latitude, longitude)), on_day], 10.0))
	text = JSON.stringify(said)
	DirAccess.make_dir_recursive_absolute(folder)
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file:
		file.store_string(text)
		file.close()
	return read(text)


## Whether this day is on this computer.
func has_day(latitude: float, longitude: float, date: Array) -> bool:
	return FileAccess.file_exists(_path(latitude, longitude, date))


## The answer to a question at an address, empty if there is none.
func _ask(address: String, question: String, seconds: float) -> String:
	var request := HTTPRequest.new()
	request.timeout = seconds
	add_child(request)
	var answer := []
	if request.request(address + "?" + question) == OK:
		answer = await request.request_completed
	request.queue_free()
	if answer.is_empty() or answer[0] != HTTPRequest.RESULT_SUCCESS or answer[1] != 200:
		return ""
	return answer[3].get_string_from_utf8()


## The latitudes and longitudes, degrees, whose crossings are the places to ask for. Near the poles, only the place itself.
static func _square(latitude: float, longitude: float) -> Array:
	if absf(latitude) > 80.0:
		return [[latitude], [longitude]]
	var north := APART / 111.2
	var east := north / cos(deg_to_rad(latitude))
	return [[latitude - north, latitude, latitude + north], [longitude - east, longitude, longitude + east]]


## Points as the service wants them, given by the latitudes and longitudes of their rows or, if there are as many of both,
## of each.
static func _named(points: Array) -> String:
	var lists := [[], []]
	if points[0].size() > 3:
		lists = points
	else:
		for latitude: float in points[0]:
			for longitude: float in points[1]:
				lists[0].append(latitude)
				lists[1].append(longitude)
	var words := func(list: Array) -> String: return ",".join(list.map(func(at: float) -> String: return "%.2f" % at))
	return "latitude=%s&longitude=%s" % [words.call(lists[0]), words.call(lists[1].map(func(at: float) -> float: return wrapf(at, -180.0, 180.0)))]


## Points around a place, from the nearest to the farthest: their latitudes and their longitudes.
static func _around(latitude: float, longitude: float) -> Array:
	var lists := [[], []]
	for far in SEA_WITHIN:
		for direction in 8:
			var degrees := Vector2.from_angle(direction * PI / 4.0) * far / 111.2
			lists[0].append(clampf(latitude + degrees.x, -89.0, 89.0))
			lists[1].append(longitude + degrees.y / maxf(cos(deg_to_rad(latitude)), 0.02))
	return lists


## The temperature of the sea, °C, for each hour: that of the nearest points that lie on it. Empty if there is none.
static func nearest_sea(text: String) -> Array:
	var said: Variant = JSON.parse_string(text) if text != "" else null
	if not said is Array:
		return []
	for ring in SEA_WITHIN.size():
		var found := []
		for point: Variant in said.slice(ring * 8, ring * 8 + 8):
			var table: Variant = point.get("hourly") if point is Dictionary else null
			var hours: Variant = table.get("sea_surface_temperature") if table is Dictionary else null
			# The service guesses on land too, but knows how high it is.
			if point.get("elevation", 1.0) == 0.0 and hours is Array and not hours.is_empty() and hours.all(func(t: Variant) -> bool: return t is float):
				found.append(hours)
		if not found.is_empty():
			return range(found[0].size()).map(func(hour: int) -> float:
				return found.reduce(func(sum: float, hours: Array) -> float: return sum + hours[hour], 0.0) / found.size())
	return []


## What was asked before, without the internet. Without hours if there is nothing.
func of_day(latitude: float, longitude: float, date: Array) -> Day:
	var path := _path(latitude, longitude, date)
	return read(FileAccess.get_file_as_string(path)) if FileAccess.file_exists(path) else Day.new()


func _path(latitude: float, longitude: float, date: Array) -> String:
	return folder.path_join("%.2f %.2f %04d-%02d-%02d.json" % ([latitude, longitude] + date))


static func days_ahead(date: Array) -> int:
	var now := int(Time.get_unix_time_from_system() / 86400.0)
	return int(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]}) / 86400) - now


## From 1 to 366.
static func day_of_year(date: Array) -> int:
	var first := Time.get_unix_time_from_datetime_dict({year = date[0], month = 1, day = 1})
	return int(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]}) - first) / 86400 + 1


## Whether this is a year, a month and a day, whoever wrote it.
static func is_date(given: Variant) -> bool:
	return given is Array and given.size() == 3 and given.all(Settings.is_number) and given[0] >= 1900 and given[0] < 2200 and exists(given)


static func exists(date: Array) -> bool:
	var back := Time.get_datetime_dict_from_unix_time(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]}))
	return back.month == date[1] and back.day == date[2]


## Reads a kept answer: `places` with the `latitudes` and `longitudes` of their rows, and the temperature of the `sea`. Files
## of versions up to 0.2 hold what was said of one place. The day has no hours if something that is needed is missing.
static func read(text: String) -> Day:
	var day := Day.new()
	var said: Variant = JSON.parse_string(text)
	if not said is Dictionary:
		return day
	var places: Variant = said.get("places", said)
	if not places is Array:
		places = [places]
	for place: Variant in places:
		var hours: Array[Dictionary] = []
		if place is Dictionary:
			# The sea is exactly as high as the sea.
			hours = _hours(place.get("hourly"), said.get("sea"), not place.get("elevation") is float or place.elevation != 0.0)
		day.there.append({hours = hours, height = place.elevation if place is Dictionary and place.get("elevation") is float else 0.0})
	if day.there.is_empty():
		return day
	day.hours = day.there[day.there.size() / 2].hours
	var whole := day.there.size() == 9 and day.there.all(func(place: Dictionary) -> bool: return place.hours.size() == day.hours.size())
	var placed := ["latitudes", "longitudes"].all(func(key: String) -> bool: return said.get(key) is Array and said[key].size() == 3 and said[key].all(Settings.is_number))
	if whole and placed:
		day.latitudes = said.latitudes
		day.longitudes = said.longitudes
	else:
		day.there.clear()
	return day


## Rain of fronts during the hour before the one with this number, mm. `number` tells what the service said.
static func _steady_rain(number: Callable, hour: int) -> float:
	var falls: float = number.call(FALLS, hour)
	if is_nan(falls):
		return 0.0
	var other := func(key: String) -> float:
		var said: float = number.call(key, hour)
		return 0.0 if is_nan(said) else said
	var covered := clampf(inverse_lerp(COVERED[0], COVERED[1], 0.01 * other.call(GROUND.middle)), 0.0, 1.0)
	var calm := clampf(inverse_lerp(CALM[1], CALM[0], other.call(ENERGY)), 0.0, 1.0)
	return maxf(falls - other.call(SHOWERS), 0.0) * covered * calm


## Turns what was said of one place into hours. Empty if something that is needed is missing.
static func _hours(table: Variant, sea: Variant, on_land: bool) -> Array[Dictionary]:
	var none: Array[Dictionary] = []
	if not table is Dictionary:
		return none
	var times: Variant = table.get("time")
	var count: int = times.size() if times is Array else 0
	var number := func(key: String, i: int) -> float:
		var column: Variant = table.get(key)
		return column[i] if column is Array and i < column.size() and column[i] is float else NAN
	var hours: Array[Dictionary] = []
	for i in count:
		var hour := {}
		if sea is Array and i < sea.size() and sea[i] is float:
			hour.sea = sea[i]
		for key: String in GROUND:
			hour[key] = number.call(GROUND[key], i)
		# Few models tell these.
		for key: String in ["middle", "high", "mixed"]:
			hour[key] = 0.0 if is_nan(hour[key]) else hour[key] * (1.0 if key == "mixed" else 0.01)
		var low: float = number.call(LOW, i)
		if not is_nan(low):
			hour.low = 0.01 * low
		# The service gives the rain of the hour before. Half of that and half of the next one is how it rains now.
		hour.rain = 0.5 * (_steady_rain(number, i) + _steady_rain(number, mini(i + 1, count - 1)))
		for key: String in FROM_LAND if on_land else {}:
			var given: float = number.call(FROM_LAND[key], i)
			if not is_nan(given):
				hour[key] = given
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
