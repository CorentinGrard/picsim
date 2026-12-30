class_name DatePage
extends Page
## The weather of a real day, chosen in a calendar, and the best hour to start.

const WEEK := ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
const WEEKDAYS := ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"]

var _month := []
var _date := []
var _weather: Weather
var _name := Look.label("", Look.HEADING)
var _grid := GridContainer.new()
var _earlier: Button
var _later: Button
var _sky := SkySection.new(true)
var _title := Look.label("", Look.HEADING)
var _said := Look.soft_text("")
var _bars := HourBars.new()
var _how := Look.soft_text("", Look.SMALL)
var _take: Button
## The day that the service was asked for last.
var _asked := []


func build() -> void:
	title("A real date", Words.say("From %d to two weeks from now", RealWeather.FIRST))
	var both := Look.line(25)
	middle.add_child(both)
	var frame := PanelContainer.new()
	frame.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	frame.size_flags_stretch_ratio = 0.57
	frame.custom_minimum_size.x = 400
	both.add_child(frame)
	var rows := Look.rows(frame, 24, 12)
	var line := Look.line(10)
	rows.add_child(line)
	_earlier = Look.button(line, "", func() -> void: _turn(-1), "arrow-left")
	_name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	line.add_child(_name)
	_later = Look.button(line, "", func() -> void: _turn(1), "arrow-right")
	for made: Button in [_earlier, _later]:
		made.theme_type_variation = Look.SMALL_BUTTON
	_grid.columns = 7
	_grid.add_theme_constant_override("h_separation", 6)
	_grid.add_theme_constant_override("v_separation", 6)
	rows.add_child(_grid)
	rows.add_child(Look.soft_text("A dot marks days that are already on this computer. Only the place and the date are sent, to Open-Meteo.com.", Look.SMALL))

	var side := PanelContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.custom_minimum_size.x = 500
	both.add_child(side)
	var drawn := Look.column(0)
	side.add_child(drawn)
	_sky.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_sky.custom_minimum_size.y = 180
	drawn.add_child(_sky)
	var space := Look.around(27, 18)
	drawn.add_child(space)
	var below := Look.column(8)
	space.add_child(below)
	below.add_child(_title)
	_said.custom_minimum_size.y = 50
	below.add_child(_said)
	_bars.custom_minimum_size.y = 130
	_bars.moved.connect(func(hour: float) -> void:
		_weather.start_at(hour)
		_show())
	below.add_child(_bars)
	below.add_child(_how)
	back()
	_take = next("Take this day", func() -> void:
		menu.weather.choose(_weather.copy())
		menu.back())


func _turn(by: int) -> void:
	var months: int = _month[0] * 12 + _month[1] - 1 + by
	_month = [months / 12, months % 12 + 1]
	_fill()


func refresh() -> void:
	if _weather == null:
		_weather = menu.weather.shown().copy()
		_date = Array(_weather.real_day.get("date", []))
	if _month.is_empty():
		var now := Time.get_date_dict_from_system()
		_month = [_date[0], _date[1]] if not _date.is_empty() else [now.year, now.month]
	_fill()
	_show()


func _fill() -> void:
	var month := Words.say(Weather.MONTHS[int(_month[1]) - 1])
	_name.text = "%s %d" % [month.left(1).to_upper() + month.substr(1), _month[0]]
	for old in _grid.get_children():
		_grid.remove_child(old)
		old.queue_free()
	for day: String in WEEK:
		var head := Look.soft(day, Look.SMALL)
		head.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		head.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_grid.add_child(head)
	var first := Time.get_datetime_dict_from_unix_time(Time.get_unix_time_from_datetime_dict({year = _month[0], month = _month[1], day = 1}))
	for i in posmod(first.weekday - 1, 7):
		_grid.add_child(Control.new())
	for day in range(1, 32):
		var date := [int(_month[0]), int(_month[1]), day]
		if RealWeather.exists(date):
			_grid.add_child(_day(date))
	_earlier.disabled = _month[0] <= RealWeather.FIRST and _month[1] == 1
	_later.disabled = RealWeather.days_ahead([_month[0] + int(_month[1] == 12), _month[1] % 12 + 1, 1]) > RealWeather.AHEAD


func _day(date: Array) -> Button:
	var made := Button.new()
	made.text = str(date[2])
	made.custom_minimum_size.y = 46
	made.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	made.disabled = RealWeather.days_ahead(date) > RealWeather.AHEAD
	var here := date == _date
	if here:
		made.theme_type_variation = &"ChosenChoice"
		Look.start_at(made)
	if menu.plan.service.has_day(menu.plan.place[0], menu.plan.place[1], date):
		made.draw.connect(func() -> void: made.draw_circle(Vector2(made.size.x / 2.0, made.size.y - 8.0), 3.0, Look.DARK if here else Look.INK, true, -1.0, true))
	made.pressed.connect(func() -> void: _ask(date))
	return made


func _ask(date: Array) -> void:
	_date = date
	_asked = date
	_fill()
	_title.text = Weather.date_words(date)
	_said.text = Words.say("Asking Open-Meteo.com…")
	_bars.visible = false
	_take.disabled = true
	var said: Variant = await menu.plan.service.fetch(menu.plan.place[0], menu.plan.place[1], date)
	if _asked != date or not is_visible_in_tree():
		return
	if said is RealWeather.Day:
		var other := _weather.copy()
		other.station = menu.plan.station
		other.place = menu.plan.place
		if other.show_real(date, said):
			_weather = other
			_fill()
			_show()
			return
		said = Words.say("Open-Meteo.com does not know the air of that day.")
	_said.text = said


func _show() -> void:
	var real: bool = not _weather.real_day.is_empty()
	_take.disabled = not real
	_bars.visible = real
	_how.visible = real
	_sky.show_day(_weather, menu.flight, menu.section())
	if not real:
		_title.text = _weather.title()
		_said.text = Words.say("Choose a day in the calendar.")
		return
	var date: Array = _weather.real_day.date
	var weekday: int = Time.get_datetime_dict_from_unix_time(Time.get_unix_time_from_datetime_dict({year = date[0], month = date[1], day = date[2]})).weekday
	_title.text = "%s %s" % [Words.say(WEEKDAYS[weekday]), Weather.date_words(date)]
	_said.text = " ".join(_weather.forecast(menu.flight).slice(0, 3))
	var heights := PackedFloat32Array()
	var known := _weather.hours()
	for hour in range(ceili(known[0]), floori(known[1]) + 1):
		var then := Weather.real(_weather.real_day.said.hours, date, hour, _weather.station)
		heights.append(maxf(then.get("mixed_to", _weather.station) - _weather.station, 0.0))
	_bars.show_hours(ceili(known[0]), heights, _weather.values.hour)
	_how.text = Words.say("How high thermals go at each hour. The yellow bar is the start: %s UTC.", _weather.clock())


func leave() -> bool:
	_weather = null
	_asked = []
	return true


## A bar for each hour. The mouse and the arrows move the yellow one.
class HourBars:
	extends Control

	signal moved(hour: float)
	var _first := 0
	var _heights := PackedFloat32Array()
	var _now := 0.0

	func _init() -> void:
		focus_mode = Control.FOCUS_ALL
		focus_entered.connect(queue_redraw)
		focus_exited.connect(queue_redraw)

	func show_hours(first: int, heights: PackedFloat32Array, now: float) -> void:
		_first = first
		_heights = heights
		_now = now
		queue_redraw()

	func _gui_input(event: InputEvent) -> void:
		var held: bool = event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT
		var to := roundi(_now)
		if held or (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT):
			to = _first + int(event.position.x / size.x * _heights.size())
		elif event.is_action_pressed("ui_left", true):
			to -= 1
		elif event.is_action_pressed("ui_right", true):
			to += 1
		else:
			return
		accept_event()
		to = clampi(to, _first, _first + _heights.size() - 1)
		if to != _now:
			moved.emit(float(to))

	func _draw() -> void:
		if _heights.is_empty():
			return
		var most := maxf(Array(_heights).max(), 500.0)
		var each := size.x / _heights.size()
		var room := size.y - 26.0
		for i in _heights.size():
			var here := _first + i == roundi(_now)
			var tall := maxf(room * _heights[i] / most, 3.0)
			draw_style_box(Look.box(Look.NEXT if here else Color(1, 1, 1, 0.45), 4), Rect2(i * each + 2.5, room - tall, each - 5.0, tall))
			draw_string(Look.NARROW, Vector2(i * each, size.y - 5.0), str(_first + i), HORIZONTAL_ALIGNMENT_CENTER, each, 16, Look.INK if here else Look.FAINT)
		if has_focus():
			draw_style_box(Look.frame_of_keyboard(), Rect2(Vector2.ZERO, size))
