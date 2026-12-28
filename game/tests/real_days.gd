extends SceneTree
## Reads answers of the weather service, made up here, and what the game makes of them. Needs no display and no internet:
##
##   godot --headless --path game -s tests/real_days.gd

const DATE := [2026, 6, 20]
const STATION := 180.0

var failures := 0


func _initialize() -> void:
	_one_place()
	_nine_places()
	_what_is_asked()
	_another_hour()
	_soil()
	_low_cloud()
	_rain()
	print("real days: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


## What the service says of a place that is so many degrees warmer than usual.
func _said(warmer: float, elevation := 120.0) -> Dictionary:
	var table := {time = range(24)}
	var all := func(key: String, of: Callable) -> void: table[key] = range(24).map(of)
	all.call("temperature_2m", func(hour: int) -> float: return 16.5 + warmer + 9.0 * sin(PI * (hour - 5) / 20.0))
	all.call("dew_point_2m", func(_hour: int) -> float: return 9.5)
	all.call("pressure_msl", func(hour: int) -> float: return 1016.5 - 0.1 * hour)
	all.call("cloud_cover_mid", func(_hour: int) -> float: return 40.0)
	all.call("cloud_cover_high", func(_hour: int) -> Variant: return null)
	all.call("boundary_layer_height", func(hour: int) -> float: return 100.5 + 80.0 * hour)
	for pressure in RealWeather.PRESSURES:
		var height := 44330.0 * (1.0 - pow(pressure / 1013.25, 0.1903))
		all.call("geopotential_height_%dhPa" % pressure, func(_hour: int) -> float: return height + 0.5)
		all.call("temperature_%dhPa" % pressure, func(_hour: int) -> float: return maxf(15.0 + warmer - 0.0065 * height, -55.0) + 0.05)
		all.call("relative_humidity_%dhPa" % pressure, func(_hour: int) -> float: return 50.0)
		all.call("wind_direction_%dhPa" % pressure, func(_hour: int) -> float: return 270.0)
		all.call("wind_speed_%dhPa" % pressure, func(_hour: int) -> float: return 5.0 + 0.002 * height)
	return {latitude = 43.8, longitude = 3.8, elevation = elevation, hourly = table}


func _nine() -> Dictionary:
	var square := RealWeather._square(43.8, 3.78)
	return {places = range(9).map(func(i: int) -> Dictionary: return _said(i - 4.0, 50.0 * i)), latitudes = square[0], longitudes = square[1], sea = range(24).map(func(_h: int) -> float: return 21.5)}


## Files of versions up to 0.2 hold one place only.
func _one_place() -> void:
	var old := _said(0.0)
	old.sea = range(24).map(func(_hour: int) -> float: return 19.5)
	var day := RealWeather.read(JSON.stringify(old))
	check(day.hours.size() == 24 and day.there.is_empty(), "an old file has %d hours and %d places" % [day.hours.size(), day.there.size()])
	var weather := WeatherPanel.real_from(day, DATE, 11.0, STATION)
	check(not weather.is_empty() and not weather.has("around") and weather.sea == 19.5, "an old file makes no weather")
	check(weather.earlier.size() == 11 and weather.later.size() == 12, "%d hours before and %d after" % [weather.earlier.size(), weather.later.size()])
	for nothing: String in ["", "{}", "[]", "{\"places\": []}", "{\"places\": [1, null]}", "{\"error\": true}"]:
		check(RealWeather.read(nothing).hours.is_empty(), "'%s' has hours" % nothing)
	old.hourly.erase("temperature_2m")
	check(RealWeather.read(JSON.stringify(old)).hours.is_empty(), "a day without temperature has hours")


func _nine_places() -> void:
	var said := _nine()
	var day := RealWeather.read(JSON.stringify(said))
	check(day.there.size() == 9 and day.latitudes.size() == 3 and day.longitudes.size() == 3, "%d places" % day.there.size())
	var weather := WeatherPanel.real_from(day, DATE, 11.0, STATION)
	check(weather.around.there.size() == 9, "the weather has no places around")
	for i in 9:
		var there: Dictionary = weather.around.there[i]
		check(is_equal_approx(there.temperature - weather.temperature, i - 4.0), "place %d is %.1f degrees warmer" % [i, there.temperature - weather.temperature])
		check(there.station == 50.0 * i and there.later.size() == 12 and there.sea == 21.5, "place %d is at %.0f m" % [i, there.station])
	# What a kept flight says of the weather makes the same air again.
	var kept := JSON.stringify(weather, "", true, true)
	var again: Dictionary = JSON.parse_string(kept)
	for i in 9:
		var pair := [weather.around.there[i], again.around.there[i]]
		check(Array(pair[0].levels) == pair[1].levels and pair[0].temperature == pair[1].temperature, "place %d changes when it is kept" % i)
	check(kept.length() < 250_000, "the weather takes %d letters" % kept.length())
	# One place that nobody knows, and the others don't count.
	said.places[7] = {}
	day = RealWeather.read(JSON.stringify(said))
	check(day.hours.size() == 24 and day.there.is_empty(), "a place is missing, and the others are used")


func _what_is_asked() -> void:
	# The date changes just east of this place.
	var square := RealWeather._square(-17.5, 179.9)
	var words := RealWeather._named(square)
	var parts := words.trim_prefix("latitude=").split("&longitude=")
	var lists := [parts[0].split_floats(","), parts[1].split_floats(",")]
	check(lists[0].size() == 9 and lists[1].size() == 9, "it asks for '%s'" % words)
	check(lists[0][4] == -17.5 and lists[1][4] == 179.9, "the place itself is not in the middle of '%s'" % words)
	check(lists[1][5] < -178.0 and lists[1][3] > 178.0 and lists[0][0] < lists[0][8], "the places are not around: '%s'" % words)
	check(RealWeather._square(85.0, 10.0) == [[85.0], [10.0]], "near a pole, it asks for more than one place")
	var sea := RealWeather._named(RealWeather._around(43.8, 3.78))
	check(sea.count(",") == 2 * (8 * RealWeather.SEA_WITHIN.size() - 1), "the sea is looked for at '%s'" % sea)


## The more of its heat the ground gives as vapour, the wetter it is.
func _soil() -> void:
	var said := _nine()
	for i in 9:
		var shares := 0.2 + 0.05 * i
		var sunny := func(hour: int) -> float: return maxf(sin(PI * (hour - 5) / 14.0), -0.1) if hour in range(5, 20) else -0.1
		said.places[i].hourly.sensible_heat_flux = range(24).map(func(hour: int) -> float: return -400.5 * (1.0 - shares) * sunny.call(hour))
		said.places[i].hourly.latent_heat_flux = range(24).map(func(hour: int) -> float: return -400.5 * shares * sunny.call(hour))
	var weather := WeatherPanel.real_from(RealWeather.read(JSON.stringify(said)), DATE, 11.0, STATION)
	var there: Array = weather.around.there
	check(absf(weather.get("soil", -1.0) - 0.4) < 0.08, "the soil holds %.2f" % weather.get("soil", -1.0))
	check(not there[0].has("soil"), "the sea has soil")
	check(range(2, 9).all(func(i: int) -> bool: return there[i].soil > there[i - 1].soil), "the soil is not wetter where more evaporates")
	check(weather.later[3].soil == weather.soil, "the soil changes during the day")
	check(not WeatherPanel.real_from(RealWeather.read(JSON.stringify(_nine())), DATE, 11.0, STATION).has("soil"), "nothing is known of the soil, and it has water")


## The service says how much low cloud there is. If it doesn't, the moisture does.
func _low_cloud() -> void:
	var said := _said(0.0)
	var weather := func() -> Dictionary: return WeatherPanel.real_from(RealWeather.read(JSON.stringify(said)), DATE, 11.0, STATION)
	check(weather.call().low < 0.1, "there is low cloud in dry air")
	for pressure: int in [925, 900]:
		said.hourly["relative_humidity_%dhPa" % pressure] = range(24).map(func(_hour: int) -> float: return 99.5)
	check(weather.call().low > 0.8, "there is no low cloud in air full of water")
	said.hourly.cloud_cover_low = range(24).map(func(hour: int) -> float: return 60.5 if hour < 12 else 20.5)
	var day: Dictionary = weather.call()
	check(absf(day.low - 0.605) < 1e-6 and absf(day.later[2].low - 0.205) < 1e-6, "low cloud covers %.2f, then %.2f" % [day.low, day.later[2].low])


## Rain counts if it falls from the clouds of a front, and not from showers and storms, which come by themselves.
func _rain() -> void:
	var said := _said(0.0)
	var weather := func() -> Dictionary: return WeatherPanel.real_from(RealWeather.read(JSON.stringify(said)), DATE, 11.0, STATION)
	check(weather.call().rain == 0.0, "nobody said anything of rain, and it rains")
	said.hourly.precipitation = range(24).map(func(hour: int) -> float: return 1.5 if hour >= 12 else 0.5)
	check(weather.call().rain == 0.0, "it rains steadily from a broken sky")
	said.hourly.cloud_cover_mid = range(24).map(func(_hour: int) -> float: return 99.5)
	# What fell until 11 and until 12 o'clock.
	check(absf(weather.call().rain - 1.0) < 1e-6 and absf(weather.call().later[1].rain - 1.5) < 1e-6, "it rains %.2f mm/h" % weather.call().rain)
	said.hourly.showers = range(24).map(func(_hour: int) -> float: return 0.5)
	check(absf(weather.call().rain - 0.5) < 1e-6, "showers count as steady rain")
	said.hourly.cape = range(24).map(func(_hour: int) -> float: return 1500.5)
	check(weather.call().rain == 0.0, "storms count as steady rain")


## A real day for a flight that began at another hour.
func _another_hour() -> void:
	var weather := WeatherPanel.real_from(RealWeather.read(JSON.stringify(_nine())), DATE, 11.0, STATION)
	var other := WeatherPanel.beginning(weather, 13.0)
	check(other.hour == 13.0 and other.earlier[-1].hour == 12.0 and other.later[0].hour == 14.0, "the hours before or after don't follow")
	check(other.around.there[2].hour == 13.0 and other.around.there[2].later[0].hour == 14.0, "the places around don't follow")
	check(weather.hour == 11.0 and weather.around.there[2].hour == 11.0, "the day itself has changed")
