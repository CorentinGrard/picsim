class_name ValuesPage
extends Page
## All the numbers of a day, at the start and some hours later, with a drawing of each.

const WIDE := 190.0

## Rows by group: what each number is called, and its limits.
const GROUPS := {
	"Wind": ["wind", {wind_from = ["From", [0, 350, 10]], wind_speed = ["Above the thermals", [0, 70, 5]], wind_aloft = ["At 5,000 m", [0, 140, 5]]}],
	"Sun and heat": ["sun", {month = ["Month", [1, 12, 1]], hour = ["Start, UTC", [Weather.HOURS[0], Weather.HOURS[1], 0.5]], temperature = ["Temperature", [0, 40, 1]], dew_point = ["Dew point", [-10, 25, 1]], mixed_to = ["Thermals stop at", [600, 6000, 100]]}],
	"Clouds and rain": ["cloud", {storms = ["Growing into storms", [0, 1, 0.1]], low = ["Low grey sheets", [0, 1, 0.1]], middle = ["At 3 to 8 km", [0, 1, 0.1]], high = ["Above 8 km", [0, 1, 0.1]], rain = ["Steady rain", [0, 5, 0.1]]}],
	"Air, sea and soil": ["", {moist_at = ["Moist air for wave clouds", [0, 7000, 250]], visibility = ["Visibility in the haze", [10, 150, 5]], pressure = ["Pressure at sea level", [985, 1040, 1]],
		sea = ["Temperature of the sea", [Weather.SEA_USUAL, 30, 1]], soil = ["Water in the soil", [Weather.SOIL_USUAL, 1, 0.1]]}]}

var weather: Weather
var _before: Weather
var _under: Label
var _sliders := {}
var _seconds: Array[Control] = []
var _after := OptionButton.new()
var _skies := [SkySection.new(), SkySection.new(false, Vector4.ZERO)]
var _said := [Look.soft_text(""), Look.soft_text("")]
var _second_half := Look.column(0)
var _rare := Look.column(0)
var _more: Button
var _following := false


func build() -> void:
	_under = title("All values", " ")[1]
	var both := Look.line(25)
	middle.add_child(both)
	var frame := PanelContainer.new()
	frame.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	frame.size_flags_stretch_ratio = 1.6
	both.add_child(frame)
	var rows := Look.rows(frame, 14, 1)
	rows.get_parent().add_theme_constant_override("margin_left", 25)
	rows.get_parent().add_theme_constant_override("margin_right", 25)
	var heads := _row(rows, "")
	var at_start := Look.label("At the start", Look.STRONG_WORDS)
	at_start.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	heads.add_child(at_start)
	for words: String in Weather.AFTER_WORDS:
		_after.add_item(words)
	_after.custom_minimum_size.y = 36
	_after.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_after.item_selected.connect(func(i: int) -> void:
		weather.change_after(Weather.AFTER[i])
		if not weather.real_day.is_empty() and Weather.AFTER[i] > 0:
			weather.real_day = {}
		_show())
	heads.add_child(_after)
	for group: String in GROUPS:
		var into: Control = rows
		if GROUPS[group][0] == "":
			_more = Look.button(rows, "Air, sea and soil: 5 more values", func() -> void:
				_rare.visible = not _rare.visible
				_more.icon = Look.icon("chevron-down" if _rare.visible else "chevron-right"), "chevron-right")
			_more.theme_type_variation = Look.BARE_BUTTON
			_more.custom_minimum_size.y = 38
			_rare.visible = false
			rows.add_child(_rare)
			into = _rare
		else:
			var head := Look.line(10)
			head.custom_minimum_size.y = 34
			head.add_child(Look.picture(GROUPS[group][0], 21))
			head.add_child(Look.label(group, Look.STRONG_WORDS))
			rows.add_child(head)
		for key: String in GROUPS[group][1]:
			_add(into, key, GROUPS[group][1][key][0], GROUPS[group][1][key][1])

	var side := PanelContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.custom_minimum_size.x = 330
	both.add_child(side)
	var drawn := Look.column(0)
	side.add_child(drawn)
	_second_half.size_flags_vertical = Control.SIZE_EXPAND_FILL
	for i in 2:
		var into: Control = drawn if i == 0 else _second_half
		_skies[i].size_flags_vertical = Control.SIZE_EXPAND_FILL
		_skies[i].custom_minimum_size.y = 110
		into.add_child(_skies[i])
		var space := Look.around(22, 9)
		space.add_child(_said[i])
		into.add_child(space)
	drawn.add_child(_second_half)
	var space := Look.around(22, 14)
	drawn.add_child(space)
	Look.button(space, "As it was", func() -> void:
		weather = _before.copy()
		_show(), "rotate-ccw")
	back()
	next("Take this weather", func() -> void:
		menu.weather.choose(weather.copy())
		menu.back())


static func _row(parent: Control, words: String) -> HBoxContainer:
	var line := Look.row(parent, words, WIDE)
	line.custom_minimum_size.y = 34
	line.add_theme_constant_override("separation", 16)
	return line


## What a number stands at, in words.
static func said_of(key: String, v: float) -> String:
	match key:
		"wind_from": return "%d° (%s)" % [v, Words.say(Weather.COMPASS[roundi(v / 45.0) % 8], [], "compass")]
		"wind_speed", "wind_aloft": return "%d km/h" % v
		"month": return Words.say(Weather.MONTHS[int(v) - 1])
		"hour": return Words.clock(v)
		"temperature", "dew_point": return "%d °C" % v
		"mixed_to": return Words.metres(v)
		"moist_at": return Words.say("none", [], "moist air") if v < 1.0 else Words.metres(v)
		"rain": return Words.say("none", [], "rain") if v < 0.05 else Words.decimals("%.1f mm/h" % v)
		"visibility": return "%d km" % v
		"pressure": return "%d hPa" % v
		"sea": return Words.say("as usual") if v <= Weather.SEA_USUAL else "%d °C" % v
		"soil": return Words.say("as usual") if v < 0.0 else "%d %%" % roundi(100.0 * v)
		"storms" when v < 0.05: return Words.say("no", [], "storms")
	return "%d %%" % roundi(100.0 * v)


func _add(parent: Control, key: String, words: String, limits: Array) -> void:
	var line := _row(parent, words)
	var shown := func(v: float) -> String: return said_of(key, v)
	_sliders[key] = _bar(line, limits, shown, func(v: float) -> void: _change(key, v, false))
	var side := Look.line(16)
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(side)
	_seconds.append(side)
	if key in Weather.CHANGES:
		_sliders["later_" + key] = _bar(side, limits, shown, func(v: float) -> void: _change(key, v, true))


static func _bar(line: Control, limits: Array, shown: Callable, action: Callable) -> HSlider:
	var half := Look.line(12)
	half.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(half)
	var bar := Look.slider_in(half, limits, limits[0], shown, action)
	bar.custom_minimum_size.x = 100
	bar.get_meta("label").custom_minimum_size.x = 92
	return bar


func _change(key: String, value: float, is_later: bool) -> void:
	if _following:
		return
	weather.change(key, value, is_later)
	_show()


func refresh() -> void:
	if weather == null:
		weather = menu.weather.shown().copy()
		_before = weather.copy()
	var from := weather.title()
	_under.text = Words.say("Made from “%s”", _before.title()) if from != _before.title() else Words.say("“%s”", from)
	_show()


func _show() -> void:
	_following = true
	var later := not weather.later.is_empty()
	_sliders.hour.min_value = weather.hours()[0]
	_sliders.hour.max_value = weather.hours()[1]
	for key: String in Weather.USUAL:
		_sliders[key].value = weather.values[key]
		_sliders[key].get_meta("label").text = said_of(key, weather.values[key])
		if key in Weather.CHANGES:
			var then: float = weather.later.get(key, weather.values[key])
			_sliders["later_" + key].value = then
			_sliders["later_" + key].get_meta("label").text = said_of(key, then)
	_following = false
	_after.select(maxi(Weather.AFTER.find(int(weather.later.get("after", 0))), 0))
	for side in _seconds:
		side.modulate.a = 1.0 if later else 0.0
		for bar: HSlider in side.find_children("*", "HSlider", true, false):
			bar.editable = later
			bar.focus_mode = Control.FOCUS_ALL if later else Control.FOCUS_NONE
			bar.mouse_filter = Control.MOUSE_FILTER_STOP if later else Control.MOUSE_FILTER_IGNORE
	_second_half.visible = later
	for i in 2 if later else 1:
		_skies[i].show_day(weather, menu.flight, menu.section(), i)
		var lines := weather.forecast(menu.flight, i > 0)
		_said[i].text = Words.say("%s: %s", [Words.say(Weather.AFTER_WORDS[int(weather.later.after)] if i > 0 else "At the start"), " ".join(lines.slice(0, 2 if later else 4))])


func leave() -> bool:
	weather = null
	return true
