class_name WeatherPanel
extends PanelContainer
## Asks for the day's weather before the flight.

signal chosen(weather: Dictionary, detail: float, begin: String)

const DETAILS := {"Fast (60 m cells)": 60.0, "Medium (40 m cells)": 40.0, "Fine (32 m cells)": 32.0}
const COMPASS := ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]

## Set by main: works out where clouds form, and the height of the ground where the day is described.
var flight: GliderFlight
var station := 0.0:
	set(value):
		station = value
		_forecast()

var _sliders := {}
var _clouds := Label.new()
var _detail := OptionButton.new()
var _start := OptionButton.new()
var _rows := VBoxContainer.new()


func _ready() -> void:
	custom_minimum_size.x = 560
	var margin := MarginContainer.new()
	for side in ["left", "top", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 20)
	add_child(margin)
	margin.add_child(_rows)
	_rows.add_theme_constant_override("separation", 10)
	var title := Label.new()
	title.text = "Today's weather"
	title.add_theme_font_size_override("font_size", 24)
	_rows.add_child(title)
	_slider("wind_from", "Wind from", 0, 350, 10, 340, func(v): return "%d° (%s)" % [v, COMPASS[roundi(v / 45.0) % 8]])
	_slider("wind_speed", "Wind speed", 0, 60, 5, 25, func(v): return "%d km/h" % v)
	_slider("month", "Month", 1, 12, 1, 6, func(v): return MONTHS[int(v) - 1])
	_slider("hour", "Start, UTC", 7, 19, 0.5, 12.5, func(v): return "%02d:%02d" % [int(v), roundi(fmod(v, 1.0) * 60)])
	_slider("temperature", "Temperature", 5, 40, 1, 25, func(v): return "%d °C" % v)
	_slider("dew_point", "Dew point", -5, 25, 1, 15, func(v): return "%d °C" % v)
	_slider("mixed_to", "Inversion at", 600, 4000, 100, 1900, func(v): return "%d m" % v)
	_row("").add_child(_clouds)
	var row := _row("Detail of the air")
	for text in DETAILS:
		_detail.add_item(text)
	_detail.select(2)
	row.add_child(_detail)
	_row("Start").add_child(_start)
	var button := Button.new()
	button.text = "Fly"
	button.custom_minimum_size.y = 44
	button.pressed.connect(func(): chosen.emit(weather(), DETAILS.values()[_detail.selected], _start.get_selected_metadata()))
	_rows.add_child(button)
	button.grab_focus.call_deferred()


## Where the flight may begin: names, each with a `title`.
func set_starts(starts: Dictionary, usual: String) -> void:
	_start.clear()
	for key in starts:
		_start.add_item(starts[key].title)
		_start.set_item_metadata(-1, key)
		if key == usual:
			_start.select(_start.item_count - 1)


func weather() -> Dictionary:
	return {
		wind_from = _sliders.wind_from.value, wind_speed = _sliders.wind_speed.value, hour = _sliders.hour.value,
		day = _sliders.month.value * 30.4 - 15.0, mixed_to = _sliders.mixed_to.value,
		temperature = _sliders.temperature.value, dew_point = _sliders.dew_point.value, station = station,
	}


func _forecast() -> void:
	if flight == null or not _sliders.has("mixed_to"):
		return
	var base := flight.cloud_base(weather())
	var top: float = _sliders.mixed_to.value
	if base >= top:
		_clouds.text = "Blue sky, dry thermals up to about %d m" % top
	else:
		_clouds.text = "Cumulus from about %d m" % (roundi(base / 50.0) * 50)


func _row(text: String) -> HBoxContainer:
	var row := HBoxContainer.new()
	var label := Label.new()
	label.text = text
	label.custom_minimum_size.x = 150
	row.add_child(label)
	_rows.add_child(row)
	return row


func _slider(key: String, text: String, low: float, high: float, step: float, value: float, show_value: Callable) -> void:
	var row := _row(text)
	var slider := HSlider.new()
	slider.min_value = low
	slider.max_value = high
	slider.step = step
	slider.value = value
	slider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	slider.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var shown := Label.new()
	shown.custom_minimum_size.x = 100
	shown.text = show_value.call(value)
	slider.value_changed.connect(func(v):
		shown.text = show_value.call(v)
		_forecast())
	row.add_child(slider)
	row.add_child(shown)
	_sliders[key] = slider
