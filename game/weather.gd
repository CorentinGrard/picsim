class_name Weather
extends RefCounted
## What kind of day it is, and how it goes on: a ready-made one, a real one, or one that the player made.

## How fine the simulated air is: the width of its cells, metres.
const DETAILS := {"Coarse": 60.0, "Medium": 40.0, "Fine": 32.0, "Very fine": 24.0}
const COMPASS := ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
## The wind on a card, from the north on, clockwise.
const WINDS := ["Wind from the north, %d km/h", "Wind from the north-east, %d km/h", "Wind from the east, %d km/h", "Wind from the south-east, %d km/h",
	"Wind from the south, %d km/h", "Wind from the south-west, %d km/h", "Wind from the west, %d km/h", "Wind from the north-west, %d km/h"]
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
const USUAL := {
	wind_from = 340, wind_speed = 25, wind_aloft = 30, month = 6, hour = 12.5, temperature = 25, dew_point = 15,
	mixed_to = 1900, storms = 0, moist_at = 0, low = 0, middle = 0, high = 0, rain = 0, visibility = 50, pressure = 1018, sea = SEA_USUAL, soil = SOIL_USUAL}
## The sea and the soil are then as usual at that time of the year, where the flight starts.
const SEA_USUAL := 4
const SOIL_USUAL := -0.1
## What may change during the flight. The sun, the ground and the thermals see to the rest.
const CHANGES := ["wind_from", "wind_speed", "wind_aloft", "low", "middle", "high", "rain", "pressure"]
## Hours after which it may have changed. None: it never does.
const AFTER := [0, 1, 2, 3, 4]
const AFTER_WORDS := ["The same all along", "After 1 hour", "After 2 hours", "After 3 hours", "After 4 hours"]
## Those shown for a real day.
const USUAL_AFTER := 3
## Air that condenses less than so many metres above the ground makes fog or low cloud somewhere in the country. Found by
## simulating three such mornings.
const DAMP := 450.0
## Metres that the airfield of the `DAYS` lies above the sea. Above a higher one, thermals and the moist air over them reach
## as much higher, and the air is cooler by so many °C for each metre, as in the standard atmosphere: clouds are then as far
## above it, and as warm as they would be. Estimated: see question 39 of docs/open-questions.md.
const TOLD_AT := 180.0
const COOLER := 0.0065
## Latitude and longitude there. South of the equator, a day has the month of the same season. Everywhere, it begins at the
## half hour that is as far on the way from sunrise to noon, or from noon to sunset.
const TOLD_NEAR := [43.8, 3.78]
## The first and the last hour of a start there, UTC: see `hours`.
const HOURS := [7.0, 19.0]
## Rotors form under waves if thermals stop less than so many metres above the ground.
const ROTORS_BELOW := 950.0
## Typical days in the south of France. Whatever is not listed is as in `USUAL`, and stays as at the start unless it is
## in `later`, which says `after` how many hours. Nine of the 14 have clouds far above the thermals, as was measured on
## days with cumulus: see question 44 of docs/open-questions.md. How much of the sky they cover is estimated.
const DAYS := {
	"Cumulus": {middle = 0.1, high = 0.3},
	"Blue thermals": {wind_from = 320, wind_speed = 10, wind_aloft = 15, dew_point = 5, month = 7, temperature = 30, mixed_to = 2200, visibility = 35, pressure = 1020},
	"Sea breeze": {wind_from = 330, wind_speed = 5, wind_aloft = 15, month = 7, hour = 13.5, temperature = 31, dew_point = 16, mixed_to = 2200, visibility = 40},
	"High summer clouds": {wind_speed = 10, wind_aloft = 15, month = 8, hour = 14, temperature = 33, dew_point = 11, mixed_to = 3400, middle = 0.2, visibility = 40},
	"Storms": {wind_from = 220, wind_speed = 15, wind_aloft = 50, month = 7, hour = 13, temperature = 30, dew_point = 18, mixed_to = 1800, storms = 1, middle = 0.1, high = 0.3, visibility = 30, pressure = 1012},
	"Strong wind on the ridges": {wind_from = 330, wind_speed = 45, wind_aloft = 55, month = 4, temperature = 17, dew_point = 6, mixed_to = 1700, visibility = 90, pressure = 1014},
	"Mountain wave": {wind_from = 330, wind_speed = 50, wind_aloft = 90, month = 3, hour = 11, temperature = 14, dew_point = 3, mixed_to = 1300, moist_at = 4000, high = 0.2, visibility = 110, pressure = 1010},
	"Wave and rotor": {wind_from = 315, wind_speed = 45, wind_aloft = 115, month = 3, hour = 11, temperature = 12, dew_point = 6, mixed_to = 800, moist_at = 3500, high = 0.4, visibility = 90, pressure = 1012},
	"Fog in the valleys": {wind_from = 160, wind_speed = 5, wind_aloft = 15, month = 10, hour = 8, temperature = 9, dew_point = 8, mixed_to = 600, visibility = 30, pressure = 1024},
	"Low cloud from the sea": {wind_from = 150, wind_speed = 20, wind_aloft = 30, month = 4, hour = 10, temperature = 16, dew_point = 13, mixed_to = 900, high = 0.4, visibility = 25, pressure = 1012},
	"Grey sky": {wind_from = 300, wind_speed = 20, wind_aloft = 30, month = 3, temperature = 13, dew_point = 6, mixed_to = 1500, low = 0.8, visibility = 30, pressure = 1022},
	"Calm evening": {wind_speed = 5, wind_aloft = 10, hour = 18, temperature = 23, dew_point = 13, mixed_to = 1000, middle = 0.1, high = 0.4, visibility = 25, pressure = 1022},
	"The wind gets up": {wind_from = 330, wind_speed = 15, wind_aloft = 30, month = 4, temperature = 17, dew_point = 6, mixed_to = 1800, middle = 0.2, high = 0.1, visibility = 90, pressure = 1013,
		later = {after = 2, wind_speed = 50, wind_aloft = 80, middle = 0, high = 0}},
	"A front comes near": {wind_from = 200, wind_speed = 15, wind_aloft = 45, month = 5, temperature = 21, dew_point = 11, mixed_to = 2000, high = 0.3, visibility = 40, pressure = 1011,
		later = {after = 2, wind_from = 230, wind_speed = 35, wind_aloft = 85, low = 0.5, middle = 1.0, high = 1.0, rain = 1.5, pressure = 1007}},
}

## All of `USUAL`.
var values := {}
## What `after` how many hours has changed: all of `CHANGES`. Empty if the day stays as it is.
var later := {}
## A real day: its `date` and what the service `said`. Empty for others.
var real_day := {}
## Height of the ground where the day is described, and its latitude and longitude.
var station := TOLD_AT
var place := TOLD_NEAR


## One of the `DAYS`, as told for `TOLD_AT`: see `bring_to`.
static func called(name_of_day: String) -> Weather:
	var made := Weather.new()
	made.values = USUAL.duplicate()
	var day: Dictionary = DAYS[name_of_day]
	for key: String in USUAL:
		made.values[key] = float(day.get(key, USUAL[key]))
	if day.has("later"):
		made.later = {after = day.later.after}
		for key: String in CHANGES:
			made.later[key] = float(day.later.get(key, made.values[key]))
	return made


## The same kind of day at another airfield, of this height in metres and at this latitude and longitude: see `TOLD_AT`. A
## real day stays that of the place it was asked for.
func bring_to(height: float, where: Array) -> Weather:
	if real_day.is_empty():
		_raise(values, station, height)
		_turn(values, place, where)
		station = height
		place = where
	return self


## In the steps of the page with all values, and the same on any way from one height to another.
static func _raise(day: Dictionary, from: float, to: float) -> void:
	var steps := Vector2(roundf(from / 100.0), roundf(to / 100.0)) * 100.0
	var up := steps.y - steps.x
	var cooler := roundf(steps.y * COOLER) - roundf(steps.x * COOLER)
	day.mixed_to += up
	if day.moist_at >= 1.0:
		day.moist_at += up
	day.temperature -= cooler
	day.dew_point -= cooler


## The same season and the same part of the day at another place.
static func _turn(day: Dictionary, from: Array, to: Array) -> void:
	var part: float = (day.hour - _noon(from)) / _morning(from[0], day.month)
	if (from[0] < 0.0) != (to[0] < 0.0):
		day.month = fposmod(day.month + 5.0, 12.0) + 1.0
	day.hour = snappedf(_noon(to) + part * _morning(to[0], day.month), 0.5)


## When the sun stands highest at a place, hours UTC, give or take a quarter of an hour. May be before midnight.
static func _noon(where: Array) -> float:
	return 12.0 - where[1] / 15.0


## Hours from sunrise to noon in the middle of a month. Near the poles, the sun is said to rise and set all the year.
static func _morning(latitude: float, month: float) -> float:
	var lean := -0.409 * cos(TAU * (month * 30.4 - 5.0) / 365.0)
	return acos(clampf(-tan(deg_to_rad(latitude)) * tan(lean), -0.95, 0.95)) * 12.0 / PI


## What was kept of a weather, see `kept`, for an airfield at this `height` and place, or for that where it was kept. `said`
## is what the service said of its date, if it has one.
static func from_kept(day: Dictionary, said: RealWeather.Day = null, height := NAN, where := []) -> Weather:
	day = sound(day)
	var made := called("Cumulus")
	var told_at := float(day.get("station", TOLD_AT))
	var told_near := [float(day.get("latitude", TOLD_NEAR[0])), float(day.get("longitude", TOLD_NEAR[1]))]
	if is_nan(height):
		height = told_at
	if where.is_empty():
		where = told_near
	if day.is_empty():
		return made.bring_to(height, where)
	for key: String in USUAL:
		made.values[key] = float(day.get(key, USUAL[key]))
	var then: Array = day.get("later", [])
	if day.has("date"):
		made.station = height
		made.place = where
		if said and not said.hours.is_empty() and made.show_real(day.date, said):
			made.values.visibility = float(day.get("visibility", USUAL.visibility))
			return made
		then = []
	made.station = told_at
	made.place = told_near
	# The day there may begin before midnight UTC, or end after it.
	made.values.hour = _noon(told_near) + wrapf(made.values.hour - _noon(told_near), -12.0, 12.0)
	if then.is_empty():
		made.later = {}
	else:
		made.later = {after = clampi(roundi(then[0].hour - day.get("hour", USUAL.hour)), 1, AFTER.back())}
		for key: String in CHANGES:
			made.later[key] = float(then[0].get(key, made.values[key]))
	return made.bring_to(height, where)


## Another one that can be changed without changing this one.
func copy() -> Weather:
	var made := Weather.new()
	made.values = values.duplicate()
	made.later = later.duplicate()
	made.real_day = real_day.duplicate()
	made.station = station
	made.place = place
	return made


## From when to when it may begin, hours UTC. Of a real day, only what is known: one day by the clock of Greenwich.
func hours() -> Array:
	# Farther from the equator, summer days are longer.
	var longer := maxf(_morning(absf(place[0]), 6) / _morning(TOLD_NEAR[0], 6), 1.0)
	var both := HOURS.map(func(hour: float) -> float: return snappedf(_noon(place) + (hour - _noon(TOLD_NEAR)) * longer, 0.5))
	return both if real_day.is_empty() else both.map(func(hour: float) -> float: return clampf(hour, 0.0, 23.0))


## The hour UTC at `TOLD_NEAR` that is the same part of the day in the same season.
func by_the_sun(hour: float) -> float:
	var part := wrapf(hour - _noon(place), -12.0, 12.0) / _morning(place[0], values.month)
	return _noon(TOLD_NEAR) + part * _morning(TOLD_NEAR[0] * (-1.0 if place[0] < 0.0 else 1.0), values.month)


## Takes a real day over, at the same hour. Returns false if too little is known of it.
func show_real(date: Array, said: RealWeather.Day) -> bool:
	var before := real_day
	real_day = {date = date, said = said}
	values.hour = clampf(values.hour, 0.0, 23.0)
	if _follow_real():
		later = {}
		return true
	real_day = before
	return false


func _follow_real() -> bool:
	var day := real(real_day.said.hours, real_day.date, values.hour, station)
	if day.is_empty():
		return false
	for key: String in USUAL:
		if key != "hour" and key != "visibility":
			values[key] = float(day.get(key, USUAL[key]))
	return true


## Changes the hour of the start. A real day is then as it was at that hour.
func start_at(hour: float) -> void:
	values.hour = hour
	if not real_day.is_empty():
		_follow_real()


## Changes one number, or what it becomes `after` some hours. That makes another day of a real one, unless it only says how
## clear the air was, which nobody measured.
func change(key: String, value: float, is_later := false) -> void:
	if is_later:
		later[key] = value
	elif key == "hour":
		start_at(value)
		return
	else:
		values[key] = value
	if key != "visibility":
		real_day = {}


## After how many hours it has changed. 0 for never.
func change_after(hours: int) -> void:
	if hours == 0:
		later = {}
		return
	if later.is_empty():
		for key: String in CHANGES:
			later[key] = values[key]
	later.after = hours


## The numbers at the start, or those of later.
func at(is_later := false) -> Dictionary:
	if not real_day.is_empty() and is_later:
		var hours: Array[Dictionary] = real_day.said.hours
		var day := real(hours, real_day.date, minf(values.hour + USUAL_AFTER, hours.size() - 1), station)
		if not day.is_empty():
			return USUAL.merged(day, true).merged({station = station}, true)
	var day := values.duplicate()
	day.station = station
	if is_later and not later.is_empty():
		day.merge(later, true)
		day.hour = values.hour + later.after
		day.erase("after")
	return _whole(day)


## All that the air needs, see `GliderFlight.start_air`.
func for_air() -> Dictionary:
	if not real_day.is_empty():
		return real_from(real_day.said, real_day.date, values.hour, station).merged({visibility = values.visibility})
	var day := values.duplicate()
	_say_where(day, station, place)
	if not later.is_empty():
		day.later = later.duplicate()
	return _whole(day)


static func _say_where(day: Dictionary, height: float, where: Array) -> void:
	day.merge({station = height, latitude = where[0], longitude = where[1]}, true)
	day.hour = fposmod(day.hour, 24.0)


## What the settings keep of it.
func kept() -> Dictionary:
	var day := for_air()
	if day.has("date"):
		# It is read again from what the service said.
		for part: String in ["later", "earlier", "around"]:
			day.erase(part)
	return day


## Which of the `DAYS` it is, at any hour, or nothing.
func kind() -> String:
	if not real_day.is_empty():
		return ""
	for day: String in DAYS:
		var other := called(day).bring_to(station, place)
		if later.size() != other.later.size():
			continue
		var same := func(key: String) -> bool: return key == "hour" or is_equal_approx(values[key], other.values[key])
		var goes_on := func(key: String) -> bool: return is_equal_approx(later[key], other.later[key])
		if USUAL.keys().all(same) and later.keys().all(goes_on):
			return day
	return ""


## What to call it, in the player's language.
func title() -> String:
	if not real_day.is_empty():
		return date_words(real_day.date)
	var known := kind()
	return Words.say(known) if known != "" else Words.say("Your own weather")


## What to call the weather of a kept flight, or of the last one.
static func title_of(day: Dictionary) -> String:
	if RealWeather.is_date(day.get("date")):
		return date_words(day.date)
	var told := from_kept(day)
	if told.kind() == "":
		# Older flights kept the height of their own airfield, in a day that was told for this one.
		told.station = TOLD_AT
	return told.title()


func clock() -> String:
	return Words.clock(values.hour)


## Three short lines: the thermals, the wind, and the start.
func lines(flight: GliderFlight) -> String:
	var now := at()
	var base := flight.cloud_base(now)
	var top := Words.metres(roundi(now.mixed_to / 50.0) * 50)
	var said: Array[String] = []
	if base < minf(station + DAMP, now.mixed_to):
		said.append(Words.say("Fog or grey low cloud"))
	elif base >= now.mixed_to:
		said.append(Words.say("Blue sky, thermals to %s", top))
	else:
		said.append(Words.say("Clouds from %s, thermals to %s", [Words.metres(roundi(base / 50.0) * 50), top]))
	said.append(Words.say(WINDS[roundi(now.wind_from / 45.0) % 8], roundi(now.wind_speed)) if now.wind_speed >= 7.5 else Words.say("Hardly any wind"))
	said.append(Words.say("%d °C in %s, start at %s UTC", [roundi(now.temperature), Words.say(MONTHS[int(now.month) - 1]), clock()]))
	return "\n".join(said)


## What a pilot would say of it: the most important first.
func forecast(flight: GliderFlight, is_later := false) -> Array:
	return words_of(at(is_later), flight)


## What was kept of a weather, by the settings or with a flight, without what makes no sense: the file may be damaged, or
## come from another version.
static func sound(kept: Dictionary) -> Dictionary:
	var right := {}
	for key: Variant in kept:
		var given: Variant = kept[key]
		match str(key):
			"later", "earlier":
				var others: Array = given if given is Array else []
				right[key] = others.filter(func(w: Variant) -> bool: return w is Dictionary and Settings.is_number(w.get("hour"))).map(sound)
			"around":
				if given is Dictionary and ["latitudes", "longitudes", "there"].all(func(list: String) -> bool: return given.get(list) is Array):
					if given.there.all(func(w: Variant) -> bool: return w is Dictionary and Settings.is_number(w.get("hour"))):
						right[key] = given.merged({there = given.there.map(sound)}, true)
			"date":
				if RealWeather.is_date(given):
					right[key] = given
			"levels":
				if (given is Array and given.all(Settings.is_number)) or given is PackedFloat64Array:
					right[key] = given
			_:
				if Settings.is_number(given):
					right[key] = given
	return right


## The weather of a real day for `GliderFlight.start_air`. Empty if too little is known.
static func real(hours: Array[Dictionary], date: Array, hour: float, height: float) -> Dictionary:
	var day := GliderFlight.weather_of(hours, RealWeather.day_of_year(date), hour, height)
	if not day.is_empty():
		day.merge({date = date, month = date[1]})
		var nearest := hours[clampi(roundi(hour), 0, hours.size() - 1)]
		if nearest.has("sea"):
			day.sea = nearest.sea
	return day


## The same with every other hour of that day, and with the places around.
static func real_from(said: RealWeather.Day, date: Array, hour: float, height: float) -> Dictionary:
	var day := _whole_day(said.hours, date, hour, height)
	if not day.is_empty() and not said.there.is_empty():
		var there := said.there.map(func(place: Dictionary) -> Dictionary: return _whole_day(place.hours, date, hour, place.height))
		if not there.any(func(place: Dictionary) -> bool: return place.is_empty()):
			day.around = {latitudes = said.latitudes, longitudes = said.longitudes, there = there}
	return day


## A place at one hour with every other hour of that day.
static func _whole_day(hours: Array[Dictionary], date: Array, hour: float, height: float) -> Dictionary:
	var day := real(hours, date, hour, height)
	if not day.is_empty():
		var at := func(h: int) -> Dictionary: return real(hours, date, h, height)
		var known := func(then: Dictionary) -> bool: return not then.is_empty()
		day.earlier = range(ceili(hour)).map(at).filter(known)
		day.later = range(floori(hour) + 1, hours.size()).map(at).filter(known)
	return day


## Completes a day whose `later` only says what changes `after` how many hours.
static func _whole(day: Dictionary) -> Dictionary:
	day.day = day.month * 30.4 - 15.0
	if day.has("later"):
		var then := day.merged(day.later, true)
		then.erase("later")
		then.erase("after")
		then.hour = day.hour + day.later.after
		day.later = [then]
	return day


## One of the `DAYS` at an airfield of this height, metres, and at this place, but for what is `other`.
static func of(name_of_day: String, height: float, where: Array, other := {}) -> Dictionary:
	var day: Dictionary = DAYS[name_of_day].duplicate(true).merged(USUAL)
	_raise(day, TOLD_AT, height)
	_turn(day, TOLD_NEAR, where)
	_say_where(day, height, where)
	return _whole(day.merged(other, true))


## The same weather, beginning at another hour of the day.
static func beginning(day: Dictionary, hour: float) -> Dictionary:
	var other := day.duplicate(true)
	_move(other, hour - day.hour)
	return other


## Moves all that is known of a day by so many hours.
static func _move(day: Dictionary, hours: float) -> void:
	day.hour += hours
	for then: Dictionary in day.get("earlier", []) + day.get("later", []):
		then.hour += hours
	for there: Dictionary in day.get("around", {}).get("there", []):
		_move(there, hours)


## A day as people say it.
static func date_words(date: Array) -> String:
	return "%d %s %d" % [date[2], Words.say(MONTHS[int(date[1]) - 1]), date[0]]


## What a pilot would say of it.
static func words_of(w: Dictionary, flight: GliderFlight) -> Array:
	var base := flight.cloud_base(w)
	var top := roundi(w.mixed_to / 50.0) * 50
	var lines := []
	if base < minf(w.station + DAMP, w.mixed_to):
		lines.append(Words.say("Fog or grey low cloud is likely, above all on plains and in valleys. The sun thins it."))
	elif base >= w.mixed_to:
		lines.append(Words.say("Blue sky, dry thermals up to about %s.", Words.metres(top)))
	else:
		# Bases are not all at one height. On six ready-made days, a quarter of the clouds began above a height that was
		# within 240 m of the one half-way to the tops.
		var low := roundi(base / 50.0) * 50
		var high := maxi(roundi(lerpf(base, w.mixed_to, 0.5) / 50.0) * 50, low + 50)
		lines.append(Words.say("Clouds begin between about %s and %s, and end at %s.", [Words.number(low), Words.metres(high), Words.metres(maxi(top, high + 50))]))
	if w.get("low", 0.0) >= 0.5:
		lines.append(Words.say("A grey layer of low cloud hides much of the sun: thermals are weak."))
	if w.get("rain", 0.0) >= 0.05:
		lines.append(Words.say("A front rains for hours: %.1f mm/h on average, much more in places and none in others. Rain hides the view, spoils the wing, and ends the thermals.", w.rain))
	match flight.threat(w):
		1:
			lines.append(Words.say("Some clouds may grow tall and rain."))
		2:
			lines.append(Words.say("Clouds may grow into storms: hail, lightning, and strong gusts far ahead of them. Land before they come near."))
	if w.wind_speed >= 25.0:
		lines.append(Words.say("Slopes that face the wind lift."))
	if w.wind_speed >= 30.0 and w.wind_aloft >= 0.9 * w.wind_speed:
		lines.append(Words.say("Mountain waves behind the hills, well above the thermals."))
		# The lower the thermals stop and the more the wind grows with height, the more waves slow the low wind.
		if w.mixed_to - w.station <= ROTORS_BELOW and w.wind_aloft >= 1.5 * w.wind_speed:
			lines.append(Words.say("Rotors under their crests: rough air, and sudden sink."))
	if w.moist_at >= 1.0 and w.moist_at < w.mixed_to + 550.0:
		lines.append(Words.say("The moist layer is too close to the thermals to show wave clouds."))
	if w.wind_speed <= 20.0 and w.temperature >= 20.0:
		lines.append(Words.say("By day, a cooler wind comes inland from the sea, if it is near: low thermals behind its front, lift along it."))
	var layers: Array[String] = []
	for layer in GliderFlight.layers_of(w):
		layers.append(Words.say("%d%% of the sky at %s", [roundi(layer.y * 20.0) * 5, Words.metres(roundi(layer.x / 100.0) * 100)]))
	if not layers.is_empty():
		lines.append(Words.say("Higher clouds: %s.", ", ".join(layers)))
	var dims := GliderFlight.dims(w)
	if dims > 0.5:
		lines.append(Words.say("They hide the sun: weak thermals, or none."))
	elif dims > 0.03:
		lines.append(Words.say("Their shade comes and goes, and thermals with the sun."))
	return lines
