class_name WeatherPanel
extends VBoxContainer
## Describes the day: ready-made ones, a real one, and sliders to change them.

signal changed

const DETAILS := {"Fast (60 m cells)": 60.0, "Medium (40 m cells)": 40.0, "Fine (32 m cells)": 32.0, "Very fine (24 m cells, in a smaller area)": 24.0}
const COMPASS := ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
const USUAL := {
	wind_from = 340, wind_speed = 25, wind_aloft = 30, month = 6, hour = 12.5, temperature = 25, dew_point = 15,
	mixed_to = 1900, moist_at = 0, visibility = 50, pressure = 1018}
## Typical days in the south of France. Whatever is not listed is as in `USUAL`.
const DAYS := {
	"Cumulus": {},
	"Blue thermals": {wind_from = 320, wind_speed = 10, wind_aloft = 15, dew_point = 5, month = 7, temperature = 30, mixed_to = 2200, visibility = 35, pressure = 1020},
	"High summer clouds": {wind_speed = 10, wind_aloft = 15, month = 8, hour = 14, temperature = 33, dew_point = 11, mixed_to = 3400, visibility = 40},
	"Strong wind on the ridges": {wind_from = 330, wind_speed = 45, wind_aloft = 55, month = 4, temperature = 17, dew_point = 6, mixed_to = 1700, visibility = 90, pressure = 1014},
	"Mountain wave": {wind_from = 330, wind_speed = 50, wind_aloft = 90, month = 3, hour = 11, temperature = 14, dew_point = 3, mixed_to = 1300, moist_at = 4000, visibility = 110, pressure = 1010},
	"Wave and rotor": {wind_from = 315, wind_speed = 45, wind_aloft = 115, month = 3, hour = 11, temperature = 12, dew_point = 6, mixed_to = 800, moist_at = 3500, visibility = 90, pressure = 1012},
	"Calm evening": {wind_speed = 5, wind_aloft = 10, hour = 18, temperature = 23, dew_point = 13, mixed_to = 1000, visibility = 25, pressure = 1022},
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
## The real day that is shown: `date` and its `hours`. Empty as soon as a slider changes it.
var _real := {}
## Day, month and year to ask for.
var _date: Array[OptionButton] = []
var _ask: Button
var _said := Label.new()
## The sliders follow the real day instead of changing it.
var _following := false
var _sliders := {}
var _forecast_label := Label.new()
var _detail := OptionButton.new()


func build(new_settings: Settings) -> void:
	settings = new_settings
	add_theme_constant_override("separation", 3)
	var days := HFlowContainer.new()
	days.add_theme_constant_override("h_separation", 8)
	add_child(days)
	for day: String in DAYS:
		Menu._button(days, day, func() -> void: _set_day(DAYS[day])).custom_minimum_size.y = 38
	_add_date()
	var degrees := func(v: float) -> String: return "%d° (%s)" % [v, Words.say(COMPASS[roundi(v / 45.0) % 8], [], "compass")]
	var speed := func(v: float) -> String: return "%d km/h" % v
	var celsius := func(v: float) -> String: return "%d °C" % v
	_slider("wind_from", "Wind from", [0, 350, 10], degrees)
	_slider("wind_speed", "Wind above the thermals", [0, 70, 5], speed)
	_slider("wind_aloft", "Wind at 5,000 m", [0, 140, 5], speed)
	_slider("month", "Month", [1, 12, 1], func(v: float) -> String: return Words.say(MONTHS[int(v) - 1]))
	_slider("hour", "Start, UTC", [7, 19, 0.5], func(v: float) -> String: return "%02d:%02d" % [int(v), roundi(fmod(v, 1.0) * 60)])
	_slider("temperature", "Temperature", [0, 40, 1], celsius)
	_slider("dew_point", "Dew point", [-10, 25, 1], celsius)
	_slider("mixed_to", "Thermals stop at", [600, 4000, 100], func(v: float) -> String: return "%d m" % v)
	_slider("moist_at", "Moist air for wave clouds", [0, 7000, 250], func(v: float) -> String: return Words.say("none", [], "moist air") if v < 1.0 else "%d m" % v)
	_slider("visibility", "Visibility in the haze", [10, 150, 5], func(v: float) -> String: return "%d km" % v)
	_slider("pressure", "Pressure at sea level", [985, 1040, 1], func(v: float) -> String: return "%d hPa" % v)
	_forecast_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	# Without a width, a page that has never been shown would seem endlessly tall.
	_forecast_label.custom_minimum_size = Vector2(1000, 52)
	_forecast_label.add_theme_color_override("font_color", Menu.ACCENT)
	add_child(_forecast_label)
	var row := Menu.row(self, "Detail of the air", 290.0)
	for text: String in DETAILS:
		_detail.add_item(text)
		if DETAILS[text] == settings.value("detail"):
			_detail.select(_detail.item_count - 1)
	row.add_child(_detail)
	var last: Dictionary = settings.value("weather")
	if last.has("date"):
		var hours := service.of_day(place[0], place[1], last.date)
		if not hours.is_empty():
			_show_real(last.date, hours)
	_forecast()


func _add_date() -> void:
	var line := Menu.row(self, "A real day", 290.0)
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
	_ask = Menu._button(line, "Get its weather", _ask_for_day)
	_ask.custom_minimum_size.y = 38
	_said.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_said.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	line.add_child(_said)


func _choose_date(date: Array) -> void:
	_date[0].select(int(date[2]) - 1)
	_date[1].select(int(date[1]) - 1)
	_date[2].select(clampi(int(date[0]) - RealWeather.FIRST, 0, _date[2].item_count - 1))


func _ask_for_day() -> void:
	var date := [_date[2].selected + RealWeather.FIRST, _date[1].selected + 1, _date[0].selected + 1]
	if not RealWeather.exists(date):
		_said.text = Words.say("There is no such day.")
		return
	_ask.disabled = true
	_said.text = Words.say("Asking Open-Meteo.com…")
	var hours: Variant = await service.fetch(place[0], place[1], date)
	_ask.disabled = false
	if hours is String:
		_said.text = hours
	elif real(hours, date, _sliders.hour.value, station).is_empty():
		_said.text = Words.say("Open-Meteo.com does not know the air of that day.")
	else:
		_show_real(date, hours)
		_forecast()


## The weather of a real day for `GliderFlight.start_air`. Empty if too little is known.
static func real(hours: Array[Dictionary], date: Array, hour: float, height: float) -> Dictionary:
	var day := GliderFlight.weather_of(hours, RealWeather.day_of_year(date), hour, height)
	if not day.is_empty():
		day.merge({date = date, month = date[1]})
	return day


func _show_real(date: Array, hours: Array[Dictionary]) -> void:
	_real = {date = date, hours = hours}
	_choose_date(date)
	_follow_real()


## Sets the sliders as the real day is at that hour.
func _follow_real() -> void:
	var day := real(_real.hours, _real.date, _sliders.hour.value, station)
	if day.is_empty():
		_real = {}
		return
	_following = true
	for key: String in USUAL:
		if day.has(key) and key != "hour":
			_sliders[key].value = day[key]
	_following = false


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
		return real(_real.hours, _real.date, _sliders.hour.value, station).merged({visibility = _sliders.visibility.value})
	var day := {station = station}
	for key: String in _sliders:
		day[key] = _sliders[key].value
	day.day = day.month * 30.4 - 15.0
	return day


## One of the `DAYS`, without its `station`.
static func of(name_of_day: String) -> Dictionary:
	var day: Dictionary = DAYS[name_of_day].merged(USUAL)
	day.day = day.month * 30.4 - 15.0
	return day


func remember() -> void:
	var day := weather()
	day.erase("station")
	settings.store("weather", day)
	settings.store("detail", detail())


func _set_day(day: Dictionary) -> void:
	_real = {}
	for key: String in USUAL:
		_sliders[key].value = day.get(key, USUAL[key])


func _forecast() -> void:
	if flight == null or _sliders.size() < USUAL.size():
		return
	var w := weather()
	var base := flight.cloud_base(w)
	var lines := []
	if base >= w.mixed_to:
		lines.append(Words.say("Blue sky, dry thermals up to about %d m.", w.mixed_to))
	else:
		lines.append(Words.say("Cumulus from about %d m, up to %d m.", [roundi(base / 50.0) * 50, w.mixed_to]))
	if w.wind_speed >= 25.0:
		lines.append(Words.say("Slopes that face the wind lift."))
	if w.wind_speed >= 30.0 and w.wind_aloft >= 0.9 * w.wind_speed:
		lines.append(Words.say("Mountain waves behind the hills, well above the thermals."))
		# The lower the thermals stop and the more the wind grows with height, the more waves slow the low wind.
		if w.mixed_to <= 1100.0 and w.wind_aloft >= 1.5 * w.wind_speed:
			lines.append(Words.say("Rotors under their crests: rough air, and sudden sink."))
	if w.moist_at >= 1.0 and w.moist_at < w.mixed_to + 550.0:
		lines.append(Words.say("The moist layer is too close to the thermals to show wave clouds."))
	if w.get("veil", 0.0) > 0.15:
		lines.append(Words.say("High clouds, which are not drawn, weaken the sun and the thermals."))
	_forecast_label.text = "  ".join(lines)
	if not _real.is_empty():
		_said.text = Words.say("Weather data by Open-Meteo.com")
	elif _ask != null and not _ask.disabled:
		_said.text = ""
	changed.emit()


func _slider(key: String, words: String, limits: Array, shown: Callable) -> void:
	var last: Dictionary = settings.value("weather")
	_sliders[key] = Menu.slider(self, words, limits, last.get(key, USUAL[key]), shown, func(_v: float) -> void: _changed(key), 290.0)


## The hour moves through the real day, and nobody measured how clear its air was. Anything else makes another day of it.
func _changed(key: String) -> void:
	if _following:
		return
	if key == "hour" and not _real.is_empty():
		_follow_real()
	elif key != "visibility":
		_real = {}
	_forecast()
