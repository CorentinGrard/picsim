class_name WeatherPanel
extends PanelContainer
## Asks for the day's weather before the flight.

signal chosen(weather: Dictionary, detail: float)

const DETAILS := {"Fast (60 m cells)": 60.0, "Normal (40 m cells)": 40.0, "Fine (32 m cells, fast computer)": 32.0}
const COMPASS := ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
const MONTHS := ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]

var _sliders := {}
var _detail := OptionButton.new()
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
	_slider("mixed_to", "Thermals up to", 600, 3000, 100, 1500, func(v): return "%d m" % v)
	var row := _row("Detail of the air")
	for text in DETAILS:
		_detail.add_item(text)
	_detail.select(1)
	row.add_child(_detail)
	var button := Button.new()
	button.text = "Fly"
	button.custom_minimum_size.y = 44
	button.pressed.connect(func(): chosen.emit(weather(), DETAILS.values()[_detail.selected]))
	_rows.add_child(button)
	button.grab_focus.call_deferred()


func weather() -> Dictionary:
	return {
		wind_from = _sliders.wind_from.value, wind_speed = _sliders.wind_speed.value, hour = _sliders.hour.value,
		day = _sliders.month.value * 30.4 - 15.0, mixed_to = _sliders.mixed_to.value,
	}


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
	slider.value_changed.connect(func(v): shown.text = show_value.call(v))
	row.add_child(slider)
	row.add_child(shown)
	_sliders[key] = slider
