class_name WeatherPage
extends Page
## Chooses a kind of day: each is a picture of its sky.

const GROUPS := {
	"Thermals": ["Cumulus", "Blue thermals", "High summer clouds", "Sea breeze"],
	"Wind": ["Strong wind on the ridges", "Mountain wave", "Wave and rotor", "The wind gets up"],
	"Grey or wet": ["Grey sky", "A front comes near", "Storms", "Low cloud from the sea"],
	"Calm": ["Calm evening", "Fog in the valleys"]}
## Sentences that are shown.
const MOST := 4

## The weather that is shown. The plan takes it over with the yellow button.
var weather: Weather
## The page was opened from the first one: its yellow button starts the flight.
var flies := false
var _cards := {}
var _own: Array[Card] = []
var _under: Label
var _sky := SkySection.new(true)
var _name := Look.label("", Look.HEADING)
var _said := Look.column(5)
var _hour: HSlider
var _go: Button


func build() -> void:
	_under = title("Weather", "Choose a kind of day")[1]
	var both := Look.line(28)
	middle.add_child(both)
	var left := Look.column(9)
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left.size_flags_stretch_ratio = 1.06
	both.add_child(left)
	for group: String in GROUPS:
		var grid := GridContainer.new()
		grid.columns = 4
		grid.size_flags_vertical = Control.SIZE_EXPAND_FILL
		grid.add_theme_constant_override("h_separation", 12)
		var names := Look.line(12)
		left.add_child(names)
		for words: String in [group] + (["Your own"] if group == "Calm" else []):
			var label := Look.soft(words)
			label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			names.add_child(label)
		left.add_child(grid)
		for day: String in GROUPS[group]:
			grid.add_child(_day_card(day))
		if group == "Calm":
			for more: Array in [["A real date", "calendar-days", "date"], ["All values", "sliders-horizontal", "values"]]:
				grid.add_child(_own_card(more[0], more[1], more[2]))

	var frame := PanelContainer.new()
	frame.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	frame.custom_minimum_size.x = 420
	both.add_child(frame)
	var rows := Look.column(0)
	frame.add_child(rows)
	_sky.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_sky.size_flags_stretch_ratio = 1.25
	_sky.custom_minimum_size.y = 170
	rows.add_child(_sky)
	var space := Look.around(25, 18)
	space.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(space)
	var below := Look.column(10)
	space.add_child(below)
	var line := Look.line(12)
	below.add_child(line)
	_name.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_name.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	line.add_child(_name)
	Look.button(line, "Change it", func() -> void: menu.go("values"), "sliders-horizontal").custom_minimum_size.y = 40
	below.add_child(_said)
	below.add_child(Look.spring())
	_hour = Look.wide_slider(below, "Start", [7, 19, 0.5], 12.5, func(v: float) -> String: return Words.clock(v) + " UTC", func(v: float) -> void:
		weather.start_at(v)
		_show())
	back()
	note.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_go = next("Take this weather", take)


func _day_card(day: String) -> Card:
	var rows := Look.column(0)
	var sky := SkySection.new()
	sky.size_flags_vertical = Control.SIZE_EXPAND_FILL
	sky.custom_minimum_size.y = 62
	rows.add_child(sky)
	rows.add_child(_name_under(day))
	var card := Card.new(rows)
	_fill(card)
	card.pressed.connect(func() -> void: choose(Weather.called(day)))
	card.taken.connect(func() -> void: take())
	card.set_meta("sky", sky)
	_cards[day] = card
	return card


func _own_card(words: String, sign_shown: String, page: String) -> Card:
	var rows := Look.column(0)
	var large := Look.picture(sign_shown, 42)
	large.size_flags_vertical = Control.SIZE_EXPAND | Control.SIZE_SHRINK_CENTER
	large.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	rows.add_child(large)
	rows.add_child(_name_under(words))
	var card := Card.new(rows)
	_fill(card)
	card.pressed.connect(func() -> void: menu.go(page))
	_own.append(card)
	return card


static func _name_under(words: String) -> MarginContainer:
	var space := Look.around(11, 4)
	var name_of_it := Look.label(words, Look.STRONG_WORDS)
	name_of_it.add_theme_font_size_override("font_size", 17)
	name_of_it.add_theme_constant_override("line_spacing", -3)
	name_of_it.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	name_of_it.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	name_of_it.custom_minimum_size.y = 40
	space.add_child(name_of_it)
	return space


static func _fill(card: Card) -> void:
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.size_flags_vertical = Control.SIZE_EXPAND_FILL
	card.custom_minimum_size.x = 142


## The weather that is shown, or else that of the plan.
func shown() -> Weather:
	return menu.plan.weather if weather == null else weather


## Shows another weather. A ready-made one keeps nothing of the one before.
func choose(other: Weather) -> void:
	weather = other.lift(menu.plan.ground())
	_show()


func take() -> void:
	menu.plan.weather = weather.copy()
	menu.plan.changed.emit()
	if flies:
		menu.fly_plan()
	else:
		menu.back()


func refresh() -> void:
	if weather == null:
		weather = menu.plan.weather.copy()
	var ground := menu.plan.ground()
	for day: String in _cards:
		_cards[day].get_meta("sky").show_day(Weather.called(day).lift(ground), menu.flight, menu.section())
	_go.text = "Fly" if flies else "Take this weather"
	_go.icon = Look.icon("play") if flies else null
	var where := Words.say("In the %s: %s", [Plan.short(menu.plan.glider.name), menu.plan.beginning()])
	_under.text = where if flies else "Choose a kind of day"
	_show()


func _show() -> void:
	var kind := weather.kind()
	for day: String in _cards:
		_cards[day].chosen = day == kind
	_own[0].chosen = not weather.real_day.is_empty()
	_own[1].chosen = kind == "" and weather.real_day.is_empty()
	_name.text = weather.title()
	_sky.show_day(weather, menu.flight, menu.section())
	_hour.set_value_no_signal(weather.values.hour)
	_hour.get_meta("label").text = Words.clock(weather.values.hour) + " UTC"
	for old in _said.get_children():
		_said.remove_child(old)
		old.queue_free()
	var lines := weather.forecast(menu.flight)
	if not weather.later.is_empty():
		var then := weather.forecast(menu.flight, true).filter(func(line: String) -> bool: return not line in lines)
		if not then.is_empty():
			lines = lines.slice(0, MOST - 1)
			lines.append(Words.say("%s: %s", [Words.say(Weather.AFTER_WORDS[int(weather.later.after)]), then[0]]))
	for words: String in lines.slice(0, MOST):
		var line := Look.line(10)
		var point := Look.label("•")
		point.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		line.add_child(point)
		var said := Look.text(words)
		said.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(said)
		_said.add_child(line)
	note.text = "" if menu.is_air_ready(menu.plan, weather) else menu.air_takes()


func leave() -> bool:
	weather = null
	flies = false
	return true


## The keyboard starts on the day that is chosen.
func first() -> Button:
	for day: String in _cards:
		if _cards[day].chosen:
			return _cards[day].button
	return null
