class_name WeatherPanel
extends VBoxContainer
## Describes the day and how it goes on: ready-made ones, a real one, and sliders to change them.

signal changed
## Words that must be read.
signal told(title: String, words: String)

const DETAILS := {"Fast (60 m cells)": 60.0, "Medium (40 m cells)": 40.0, "Fine (32 m cells)": 32.0, "Very fine (24 m cells, in a smaller area)": 24.0}
const COMPASS := ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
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

## Works out where clouds form.
var flight: GliderFlight
## Height of the ground where the day is described.
var station := 0.0:
	set(value):
		station = value
		_forecast()

var settings: Settings
## Knows real days, and the place they are asked for: latitude and longitude.
var service: RealWeather
var place := [0.0, 0.0]
## The real day that is shown: its `date` and what the service `said`. Empty as soon as a slider changes it.
var _real := {}
## Day, month and year to ask for.
var _date: Array[OptionButton] = []
var _ask: Button
var _said := Label.new()
## The sliders follow the real day instead of changing it.
var _following := false
var _sliders := {}
## Hours after which the second column shows the weather, and what belongs to that column.
var _after := OptionButton.new()
var _seconds: Array[Control] = []
var _forecast_label := Label.new()
var _detail := OptionButton.new()


func build(new_settings: Settings) -> void:
	settings = new_settings
	add_theme_constant_override("separation", 2)
	var days := HFlowContainer.new()
	days.add_theme_constant_override("h_separation", 8)
	days.add_theme_constant_override("v_separation", 3)
	add_child(days)
	for day: String in DAYS:
		_small(Look.button(days, day, func() -> void: _set_day(DAYS[day])))
	_add_date(days)
	var degrees := func(v: float) -> String: return "%d° (%s)" % [v, Words.say(COMPASS[roundi(v / 45.0) % 8], [], "compass")]
	var speed := func(v: float) -> String: return "%d km/h" % v
	var celsius := func(v: float) -> String: return "%d °C" % v
	var part := func(v: float) -> String: return "%d %%" % roundi(100.0 * v)
	_add_after()
	_slider("wind_from", "Wind from", [0, 350, 10], degrees)
	_slider("wind_speed", "Wind above the thermals", [0, 70, 5], speed)
	_slider("wind_aloft", "Wind at 5,000 m", [0, 140, 5], speed)
	_slider("month", "Month", [1, 12, 1], func(v: float) -> String: return Words.say(MONTHS[int(v) - 1]))
	_slider("hour", "Start, UTC", [7, 19, 0.5], func(v: float) -> String: return "%02d:%02d" % [int(v), roundi(fmod(v, 1.0) * 60)])
	_slider("temperature", "Temperature", [0, 40, 1], celsius)
	_slider("dew_point", "Dew point", [-10, 25, 1], celsius)
	_slider("mixed_to", "Thermals stop at", [600, 4000, 100], func(v: float) -> String: return "%d m" % v)
	_slider("storms", "Clouds grow into storms", [0, 1, 0.1], func(v: float) -> String: return Words.say("no", [], "storms") if v < 0.05 else part.call(v))
	_slider("moist_at", "Moist air for wave clouds", [0, 7000, 250], func(v: float) -> String: return Words.say("none", [], "moist air") if v < 1.0 else "%d m" % v)
	_slider("low", "Grey sheets of low cloud", [0, 1, 0.1], part)
	_slider("middle", "Clouds at 3 to 8 km", [0, 1, 0.1], part)
	_slider("high", "Clouds above 8 km", [0, 1, 0.1], part)
	_slider("rain", "Steady rain of a front", [0, 5, 0.1], func(v: float) -> String: return Words.say("none", [], "rain") if v < 0.05 else "%.1f mm/h" % v)
	_slider("visibility", "Visibility in the haze", [10, 150, 5], func(v: float) -> String: return "%d km" % v)
	_slider("pressure", "Pressure at sea level", [985, 1040, 1], func(v: float) -> String: return "%d hPa" % v)
	var usual := func() -> String: return Words.say("as usual")
	_slider("sea", "Temperature of the sea", [SEA_USUAL, 30, 1], func(v: float) -> String: return usual.call() if v <= SEA_USUAL else celsius.call(v))
	_slider("soil", "Water in the soil", [SOIL_USUAL, 1, 0.1], func(v: float) -> String: return usual.call() if v < 0.0 else part.call(v))
	_forecast_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	# Without a width, a page that has never been shown would seem endlessly tall.
	_forecast_label.custom_minimum_size = Vector2(1000, 52)
	add_child(_forecast_label)
	var row := Look.row(self, "Detail of the air", 290.0)
	for text: String in DETAILS:
		_detail.add_item(text)
		if DETAILS[text] == settings.value("detail"):
			_detail.select(_detail.item_count - 1)
	row.add_child(_detail)
	var last := _last()
	if last.has("date"):
		var said := service.of_day(place[0], place[1], last.date)
		if not said.hours.is_empty():
			_show_real(last.date, said)
	_show_after()
	_forecast()


static func _small(button: Button) -> void:
	button.theme_type_variation = Look.SMALL_BUTTON
	button.custom_minimum_size.y = 36


## Heads the two columns: the weather at the start, and that of some hours later.
func _add_after() -> void:
	var line := Look.row(self, "", 290.0)
	var first := Label.new()
	first.text = "At the start"
	first.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(first)
	for words: String in AFTER_WORDS:
		_after.add_item(words)
	_after.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_after.custom_minimum_size.y = 34
	_after.select(maxi(AFTER.find(roundi(_last_after())), 0))
	_after.item_selected.connect(func(_i: int) -> void:
		if _real.is_empty():
			_show_after()
		else:
			_follow_real()
		_forecast())
	line.add_child(_after)


## The weather that was chosen last.
func _last() -> Dictionary:
	return sound(settings.value("weather"))


## What comes later in it, and after how many hours.
func _last_later() -> Dictionary:
	var later: Array = _last().get("later", [])
	return {} if later.is_empty() else later[0]


func _last_after() -> float:
	return _last_later().hour - _last().get("hour", 0.0) if _last_later() else 0.0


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


## Shows the second column, if there is anything to say there.
func _show_after() -> void:
	# A real day always changes.
	_after.set_item_disabled(0, not _real.is_empty())
	for part in _seconds:
		part.visible = AFTER[_after.selected] > 0


func _add_date(days: Control) -> void:
	var line := Look.row(days, "or a real one:", 0.0)
	line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_theme_constant_override("separation", 8)
	var now := Time.get_date_dict_from_system()
	for part in 3:
		_date.append(OptionButton.new())
		line.add_child(_date[part])
	for day in 31:
		_date[0].add_item(str(day + 1))
	for month: String in MONTHS:
		_date[1].add_item(month)
	for year in range(RealWeather.FIRST, now.year + 2):
		_date[2].add_item(str(year))
	_choose_date([now.year, now.month, now.day])
	_ask = Look.button(line, "Get its weather", _ask_for_day)
	_small(_ask)
	_said.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_said.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_said.custom_minimum_size.x = 120
	line.add_child(_said)


func _choose_date(date: Array) -> void:
	_date[0].select(int(date[2]) - 1)
	_date[1].select(int(date[1]) - 1)
	_date[2].select(clampi(int(date[0]) - RealWeather.FIRST, 0, _date[2].item_count - 1))


func _ask_for_day() -> void:
	var date := [_date[2].selected + RealWeather.FIRST, _date[1].selected + 1, _date[0].selected + 1]
	if not RealWeather.exists(date):
		told.emit(Words.say("A real day"), Words.say("There is no such day."))
		return
	_ask.disabled = true
	_said.text = Words.say("Asking Open-Meteo.com…")
	var said: Variant = await service.fetch(place[0], place[1], date)
	_ask.disabled = false
	_said.text = ""
	if said is String:
		told.emit(Words.say("A real day"), said)
	elif real(said.hours, date, _sliders.hour.value, station).is_empty():
		told.emit(Words.say("A real day"), Words.say("Open-Meteo.com does not know the air of that day."))
	else:
		_show_real(date, said)
		_forecast()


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


func _show_real(date: Array, said: RealWeather.Day) -> void:
	if AFTER[_after.selected] == 0:
		_after.select(AFTER.find(USUAL_AFTER))
	_real = {date = date, said = said}
	_choose_date(date)
	_follow_real()


## Sets the sliders as the real day is at that hour.
func _follow_real() -> void:
	var hours: Array[Dictionary] = _real.said.hours
	var day := real(hours, _real.date, _sliders.hour.value, station)
	if day.is_empty():
		_real = {}
		return
	var then := real(hours, _real.date, minf(_sliders.hour.value + AFTER[_after.selected], hours.size() - 1), station)
	_following = true
	for key: String in USUAL:
		if day.has(key) and key != "hour":
			_sliders[key].value = day[key]
	for key: String in ["sea", "soil"]:
		_sliders[key].value = day.get(key, USUAL[key])
	for key: String in CHANGES:
		_sliders["later_" + key].value = then.get(key, day[key])
	_following = false
	_show_after()


## The language has changed.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		_forecast()


## A day as people say it.
static func date_words(date: Array) -> String:
	return "%d %s %d" % [date[2], Words.say(MONTHS[int(date[1]) - 1]), date[0]]


func summary() -> String:
	if not _real.is_empty():
		return Words.say("weather of %s, %02d:%02d", [date_words(_real.date), int(_sliders.hour.value), roundi(fmod(_sliders.hour.value, 1.0) * 60)])
	return Words.say("wind %d° %d km/h, %d °C", [_sliders.wind_from.value, _sliders.wind_speed.value, _sliders.temperature.value])


func detail() -> float:
	return DETAILS.values()[_detail.selected]


func weather() -> Dictionary:
	if not _real.is_empty():
		return real_from(_real.said, _real.date, _sliders.hour.value, station).merged({visibility = _sliders.visibility.value})
	var day := {station = station}
	for key: String in USUAL:
		day[key] = _sliders[key].value
	if AFTER[_after.selected] > 0:
		day.later = {after = AFTER[_after.selected]}
		for key: String in CHANGES:
			day.later[key] = _sliders["later_" + key].value
	return _whole(day)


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


## One of the `DAYS`, without its `station`, but for what is `other`.
static func of(name_of_day: String, other := {}) -> Dictionary:
	return _whole(DAYS[name_of_day].duplicate(true).merged(USUAL).merged(other, true))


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


func remember() -> void:
	var day := weather()
	day.erase("station")
	if day.has("date"):
		# It is read again from what the service said.
		day.erase("later")
		day.erase("earlier")
		day.erase("around")
	settings.store("weather", day)
	settings.store("detail", detail())


func _set_day(day: Dictionary) -> void:
	_real = {}
	for key: String in USUAL:
		_sliders[key].value = day.get(key, USUAL[key])
	var later: Dictionary = day.get("later", {})
	_after.select(AFTER.find(later.get("after", 0)))
	for key: String in CHANGES:
		_sliders["later_" + key].value = later.get(key, _sliders[key].value)
	_show_after()
	_forecast()


func _forecast() -> void:
	if flight == null or _sliders.size() < USUAL.size() + CHANGES.size():
		return
	var now := _shown(false)
	var lines := _words(now)
	if AFTER[_after.selected] > 0:
		var then := _words(_shown(true)).filter(func(line: String) -> bool: return not line in lines)
		if not then.is_empty():
			lines.append("%s — %s" % [Words.say(AFTER_WORDS[_after.selected]), "  ".join(then)])
	_forecast_label.text = "  ".join(lines)
	if not _real.is_empty():
		_said.text = Words.say("Data: Open-Meteo.com")
	elif _ask != null and not _ask.disabled:
		_said.text = ""
	changed.emit()


## The weather of one of the columns.
func _shown(second: bool) -> Dictionary:
	var hours: int = AFTER[_after.selected] if second else 0
	if not _real.is_empty():
		var said: Array[Dictionary] = _real.said.hours
		var day := real(said, _real.date, minf(_sliders.hour.value + hours, said.size() - 1), station)
		if not day.is_empty():
			return day
	var day := {station = station}
	for key: String in USUAL:
		day[key] = _sliders["later_" + key if second and key in CHANGES else key].value
	return _whole(day)


## What a pilot would say of it.
func _words(w: Dictionary) -> Array:
	var base := flight.cloud_base(w)
	var top := roundi(w.mixed_to / 50.0) * 50
	var lines := []
	if base < minf(station + DAMP, w.mixed_to):
		lines.append(Words.say("Fog or grey low cloud is likely, above all on plains and in valleys. The sun thins it."))
	elif base >= w.mixed_to:
		lines.append(Words.say("Blue sky, dry thermals up to about %d m.", top))
	else:
		# Bases are not all at one height. On six ready-made days, a quarter of the clouds began above a height that was
		# within 240 m of the one half-way to the tops.
		var low := roundi(base / 50.0) * 50
		var high := maxi(roundi(lerpf(base, w.mixed_to, 0.5) / 50.0) * 50, low + 50)
		lines.append(Words.say("Cumulus: bases between about %d and %d m, tops at %d m.", [low, high, maxi(top, high + 50)]))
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
		if w.mixed_to <= 1100.0 and w.wind_aloft >= 1.5 * w.wind_speed:
			lines.append(Words.say("Rotors under their crests: rough air, and sudden sink."))
	if w.moist_at >= 1.0 and w.moist_at < w.mixed_to + 550.0:
		lines.append(Words.say("The moist layer is too close to the thermals to show wave clouds."))
	if w.wind_speed <= 20.0 and w.temperature >= 20.0:
		lines.append(Words.say("By day, a cooler wind comes inland from the sea, if it is near: low thermals behind its front, lift along it."))
	var layers: Array[String] = []
	for layer in GliderFlight.layers_of(w):
		layers.append(Words.say("%d%% of the sky at %d m", [roundi(layer.y * 20.0) * 5, roundi(layer.x / 100.0) * 100]))
	if not layers.is_empty():
		lines.append(Words.say("Higher clouds: %s.", ", ".join(layers)))
	var dims := GliderFlight.dims(w)
	if dims > 0.5:
		lines.append(Words.say("They hide the sun: weak thermals, or none."))
	elif dims > 0.03:
		lines.append(Words.say("Their shade comes and goes, and thermals with the sun."))
	return lines


func _slider(key: String, words: String, limits: Array, shown: Callable) -> void:
	var last := _last()
	_sliders[key] = Look.slider(self, words, limits, last.get(key, USUAL[key]), shown, func(_v: float) -> void: _changed(key), 290.0)
	# The second column.
	var side := HBoxContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.custom_minimum_size.x = 310
	_sliders[key].get_parent().add_child(side)
	_seconds.append(side)
	if key in CHANGES:
		var later := "later_" + key
		_sliders[later] = Look.slider_in(side, limits, _last_later().get(key, _sliders[key].value), shown, func(_v: float) -> void: _changed(later))


## The hour moves through the real day, and nobody measured how clear its air was. Anything else makes another day of it.
func _changed(key: String) -> void:
	if _following:
		return
	if key == "hour" and not _real.is_empty():
		_follow_real()
	elif key != "visibility":
		_real = {}
		if AFTER[_after.selected] == 0 and key in CHANGES:
			_sliders["later_" + key].value = _sliders[key].value
		_show_after()
	_forecast()
