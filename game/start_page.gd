class_name StartPage
extends Page
## Where the flight begins: airfields on a map, and the ways to begin there.

## Ways to start. On the ground, behind a winch or an aeroplane (`by`). High ones: over the airfield. The others follow
## the runway in use: distance before the threshold, distance to the left of the runway and height above it, in metres.
## `from` says it in a line with the name of the airfield.
const BEGINNINGS := {
	winch = {title = "Behind a winch", says = "From the ground", from = "Behind a winch at %s", sign = "plane-takeoff", by = "winch"},
	tow = {title = "Behind an aeroplane", says = "From the ground, towed to %s", from = "Behind an aeroplane at %s", sign = "plane-takeoff", by = "tow"},
	high = {title = "High above", says = "900 m above the airfield", from = "900 m above %s", sign = "cloud-sun", height = 900.0, heading = 135.0},
	higher = {title = "Very high", says = "2,500 m above, for waves", from = "2,500 m above %s", sign = "cloud-sun", height = 2500.0, heading = 135.0},
	circuit = {title = "Circuit", says = "Downwind, 250 m", from = "In the circuit of %s", sign = "route", before = -350.0, left = 600.0, height = 250.0, turned = 180.0},
	final = {title = "Final approach", says = "130 m, facing the wind", from = "On final approach to %s", sign = "plane-landing", before = 1100.0, left = 0.0, height = 130.0, turned = 0.0},
}
## Width of the panel beside the map.
const PANEL := 466

var _field := {}
var _runway := {}
var _begin := "high"
var _map := MapView.new()
## Who made what the chart shows. Another country has another source.
var credit := Look.label("", Look.SMALL)
var _more: Button
var _wind := Look.label("", Look.STRONG_WORDS)
var _arrow := Control.new()
var _name := Look.label("", Look.HEADING)
var _about := Look.soft_text("")
var _runways := HFlowContainer.new()
var _ways := {}
var _tow_box := Look.column(0)
var _tow: HSlider


func build() -> void:
	# The map fills the page, and the usual parts give way to a panel at its right.
	var usual := top.get_parent().get_parent().get_parent()
	usual.visible = false
	_behind.visible = false
	var both := Look.line(0)
	add_child(both)
	_map.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_map.moves = true
	_map.chosen.connect(_choose)
	both.add_child(_map)
	var signs := MarginContainer.new()
	signs.set_anchors_preset(Control.PRESET_FULL_RECT)
	signs.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for side: Array in [["left", 37], ["top", 33], ["bottom", 13]]:
		signs.add_theme_constant_override("margin_" + side[0], side[1])
	_map.add_child(signs)
	var column := Look.column(14)
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	signs.add_child(column)
	var head := Look.label("Start", Look.TITLE)
	head.add_theme_font_size_override("font_size", 38)
	column.add_child(_paper(head, 20, 9))
	_arrow.custom_minimum_size = Vector2(38, 38)
	_arrow.draw.connect(_draw_arrow)
	var wind_line := Look.line(13)
	wind_line.add_child(_arrow)
	var words := Look.column(-2)
	words.add_child(_wind)
	words.add_child(Look.label("at the start", Look.SMALL))
	wind_line.add_child(words)
	column.add_child(_paper(wind_line, 17, 9))
	column.add_child(Look.spring())
	_more = Look.button(column, "More land", func() -> void: menu.go("land"), "map")
	_more.theme_type_variation = Look.GLASS_BUTTON
	credit.modulate = Look.MAP.soft
	column.add_child(credit)

	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Look.box(Color("1a2022"), 0))
	panel.custom_minimum_size.x = PANEL
	both.add_child(panel)
	var space := Look.around(33, 33)
	panel.add_child(space)
	var rows := Look.column(8)
	space.add_child(rows)
	rows.add_child(Look.soft("Airfield"))
	# With their width known from the start, their height is too, and with it the size of all words.
	_name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_name.custom_minimum_size.x = PANEL - 66
	rows.add_child(_name)
	_about.custom_minimum_size = Vector2(PANEL - 66, 52)
	rows.add_child(_about)
	_runways.add_theme_constant_override("h_separation", 8)
	rows.add_child(_runways)
	rows.add_child(Look.rule())
	rows.add_child(Look.soft("How you begin"))
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	scroll.custom_minimum_size.y = 240
	var outer := Look.outwards(scroll, 7)
	outer.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(outer)
	var inside := Look.around(7, 7)
	inside.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(inside)
	var ways := Look.column(9)
	inside.add_child(ways)
	for key: String in BEGINNINGS:
		ways.add_child(_way(key))
		if key == "tow":
			ways.add_child(_tow_box)
	_tow = Look.wide_slider(_tow_box, "Towed up to", [300, 1500, 50], 600.0, func(v: float) -> String: return Words.metres(v), func(_v: float) -> void: _show())
	var ends := Look.line(12)
	rows.add_child(ends)
	Look.button(ends, "Back", func() -> void: menu.back(), "arrow-left", false, "Esc").custom_minimum_size.y = 54
	var go := Look.button(ends, "Start here", _take, "", true, "Enter")
	go.custom_minimum_size.y = 54
	go.size_flags_horizontal = Control.SIZE_EXPAND_FILL


static func _paper(inside: Control, beside: int, above: int) -> PanelContainer:
	var made := PanelContainer.new()
	made.add_theme_stylebox_override("panel", Look.box(Color(Look.MAP.paper, 0.91), Look.CORNER, beside, above))
	made.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for words: Label in inside.find_children("*", "Label", true, false) + ([inside] if inside is Label else []):
		words.add_theme_color_override("font_color", Look.MAP.ink)
	made.add_child(inside)
	return made


func _way(key: String) -> Card:
	var how: Dictionary = BEGINNINGS[key]
	var space := Look.around(18, 9)
	var line := Look.line(17)
	space.add_child(line)
	line.add_child(Look.picture(how.sign, 24))
	var words := Look.column(-2)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(words)
	words.add_child(Look.label(how.title, Look.STRONG_WORDS))
	var says := Look.soft(how.says, Look.SMALL)
	words.add_child(says)
	var card := Card.new(space)
	card.set_meta("says", says)
	card.pressed.connect(func() -> void:
		_begin = key
		_show())
	card.taken.connect(_take)
	_ways[key] = card
	return card


## Length, surface and direction of a runway.
static func about(one: Dictionary) -> String:
	return Words.say("%s, %s, runway %s", [Words.say(one.surface).capitalize() if one.surface.length() < 20 else Words.say(one.surface), Words.metres(roundi(Plan.length_of(one))), one.get("number", "")])


func refresh() -> void:
	var plan := menu.plan
	_field = plan.field
	_runway = plan.runway
	_begin = plan.begin
	_tow.set_value_no_signal(plan.tow)
	_tow.get_meta("label").text = Words.metres(plan.tow)
	credit.text = "\n".join(menu.chart_credits.map(func(line: String) -> String: return Words.say(line)))
	_map.use(menu.land)
	_map.fields = plan.fields
	_map.look_at_place(_field.get("at", plan.place), 62000.0)
	_show()


func _choose(field: Dictionary) -> void:
	_field = field
	_runway = field.runways[0]
	_show()


func _show() -> void:
	var wind := menu.plan.weather.at()
	_map.field = _field
	_map.refresh()
	_wind.text = Words.say("From %d°, %d km/h", [roundi(wind.wind_from), roundi(wind.wind_speed)])
	_arrow.set_meta("from", wind.wind_from)
	_arrow.queue_redraw()
	_name.text = _field.get("title", Words.say("No airfield"))
	var said: Array[String] = []
	if not _runway.is_empty():
		said.append(" · ".join([_field.code, about(_runway)].filter(func(part: String) -> bool: return part != "")))
		var number := Plan.number_against(_runway, wind.wind_from)
		if number != "":
			said.append(Words.say("Facing this wind, you use runway %s", number))
	_about.text = "\n".join(said)
	for old in _runways.get_children():
		_runways.remove_child(old)
		old.queue_free()
	_runways.visible = _field.get("runways", []).size() > 1
	if _runways.visible:
		for one: Dictionary in _field.runways:
			var chip := Look.button(_runways, "%s · %s" % [one.number, Words.say(one.surface)], func() -> void:
				_runway = one
				_show())
			chip.theme_type_variation = Look.CHOSEN_CHIP if one.name == _runway.name else Look.CHIP
			chip.custom_minimum_size.y = 34
	for key: String in _ways:
		_ways[key].chosen = key == _begin
		_ways[key].visible = not _field.is_empty() or not (BEGINNINGS[key].has("by") or BEGINNINGS[key].has("before"))
	_ways.tow.get_meta("says").text = Words.say(BEGINNINGS.tow.says, Words.metres(_tow.value))
	_tow_box.visible = _begin == "tow"


func _take() -> void:
	if not _field.is_empty():
		menu.plan.start_from(_field, _runway)
	menu.plan.begin = _begin
	menu.plan.tow = _tow.value
	menu.plan.changed.emit()
	menu.back()


## Points where the wind goes.
func _draw_arrow() -> void:
	var from := Vector2.UP.rotated(deg_to_rad(_arrow.get_meta("from", 0.0)))
	var tip := _arrow.size / 2.0 - from * 15.0
	var aside := from.orthogonal() * 8.0
	_arrow.draw_line(tip + from * 30.0, tip, Look.MAP.ink, 4.2, true)
	_arrow.draw_polyline([tip + from * 10.0 + aside, tip, tip + from * 10.0 - aside], Look.MAP.ink, 4.2, true)
