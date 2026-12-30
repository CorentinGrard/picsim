class_name StartPage
extends Page
## Where the flight begins, on one map of the world: an airfield, from the ground or in the air, or any place in the sky.
## Where there is no land yet, the same page downloads it: see `LandPart`.

## Ways to start. On the ground, behind a winch or an aeroplane (`by`). `high`: in the sky, over an airfield or any other
## place, as high as the player wants. The others follow the runway in use: distance before the threshold, distance to the
## left of the runway and height above it, in metres. `brief` says it beside the title, and `from` in a line with the name of
## the airfield.
const BEGINNINGS := {
	winch = {title = "Behind a winch", says = "From the ground", brief = "From the ground", from = "Behind a winch at %s", sign = "plane-takeoff", by = "winch"},
	tow = {title = "Behind an aeroplane", says = "From the ground, towed to %s", brief = "From the ground", from = "Behind an aeroplane at %s", sign = "plane-takeoff", by = "tow"},
	high = {title = "In the sky", says = "%s above the ground", brief = "As high as you like", from = "%s above %s", sign = "cloud-sun", height = Plan.ABOVE, heading = 135.0},
	circuit = {title = "Circuit", says = "Downwind, 250 m", brief = "Downwind, 250 m", from = "In the circuit of %s", sign = "route", before = -350.0, left = 600.0, height = 250.0, turned = 180.0},
	final = {title = "Final approach", says = "130 m, facing the wind", brief = "130 m, facing the wind", from = "On final approach to %s", sign = "plane-landing", before = 1100.0, left = 0.0, height = 130.0, turned = 0.0},
}
## Width of the panel beside the map.
const PANEL := 466
## So many airfields and countries are found at once.
const FOUND := 8
## Letters with signs are found without them.
const PLAIN := {"àâäáãå": "a", "éèêë": "e", "îïíì": "i", "ôöóòõø": "o", "ûüùú": "u", "ç": "c", "ñ": "n", "ß": "ss", "-'’": " "}

## Latitude and longitude of the chosen place, and the airfield and the runway there, if there is one.
var _place := []
var _field := {}
var _runway := {}
var _begin := "high"
var _shows_land := false
var _map := WorldMap.new()
## What the fields of the map were made from.
var _known := []
## Who made what the map shows.
var _credit := Look.text("")
var _wind := Look.label("", Look.STRONG_WORDS)
var _wind_paper: Control
var _faces := Look.label("", Look.SMALL)
var _arrow := Control.new()
var _search := LineEdit.new()
var _found := Look.column(6)
var _details := Look.column(8)
var _name := Look.label("", Look.HEADING)
var _about := Look.soft_text("")
var _runways := HFlowContainer.new()
var _parts: Choices
var _ways := {}
var _ways_box := Look.column(6)
var _tow_box := Look.column(0)
var _tow: HSlider
var _above_box := Look.column(0)
var _above: HSlider
var _land := LandPart.new()
var _back: Button
var _go: Button


func build() -> void:
	# The map fills the page, and the usual parts give way to a panel at its right.
	top.get_parent().get_parent().get_parent().visible = false
	_behind.visible = false
	var both := Look.line(0)
	add_child(both)
	_map.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_map.chosen.connect(_choose)
	_map.moved.connect(_tell_credits)
	both.add_child(_map)
	_build_signs()

	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", Look.box(Color("1a2022"), 0))
	panel.custom_minimum_size.x = PANEL
	both.add_child(panel)
	var space := Look.around(33, 28)
	panel.add_child(space)
	var rows := Look.column(10)
	space.add_child(rows)
	_search.placeholder_text = "Search an airfield or a country"
	_search.clear_button_enabled = true
	_search.right_icon = Look.icon("search")
	_search.custom_minimum_size.y = 44
	_search.text_changed.connect(func(_t: String) -> void: _find())
	_search.text_submitted.connect(func(_t: String) -> void:
		var first_found := _found.get_child(0) as Button if _found.get_child_count() > 0 else null
		if first_found:
			first_found.pressed.emit())
	rows.add_child(_search)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	scroll.custom_minimum_size.y = 200
	var outer := Look.outwards(scroll, 7)
	outer.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(outer)
	var inside := Look.around(7, 5)
	inside.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(inside)
	inside.add_child(_found)
	inside.add_child(_details)
	_build_details()
	rows.add_child(_land.way)
	_land.changed.connect(func() -> void:
		if is_visible_in_tree():
			_map.show_what_is_here()
			_show())
	var ends := Look.line(12)
	rows.add_child(ends)
	_back = Look.button(ends, "Back", _leave, "arrow-left", false, "Esc")
	_back.custom_minimum_size.y = 54
	_go = Look.button(ends, "Start here", _next, "", true, "Enter")
	_go.custom_minimum_size.y = 54
	_go.size_flags_horizontal = Control.SIZE_EXPAND_FILL


## What lies on the map: the name of the page, the wind, buttons for its size, and who made it.
func _build_signs() -> void:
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
	words.add_child(_faces)
	wind_line.add_child(words)
	_wind_paper = _paper(wind_line, 17, 9)
	column.add_child(_wind_paper)
	column.add_child(Look.spring())
	var sizes := Look.line(8)
	sizes.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(sizes)
	for one: Array in [["plus", "Closer", _map.enlarge.bind(1.8)], ["minus", "Farther", _map.enlarge.bind(1.0 / 1.8)], ["globe", "The whole world", _map.show_the_earth]]:
		var made := Look.button(sizes, "", one[2], one[0])
		made.theme_type_variation = Look.GLASS_BUTTON
		made.tooltip_text = one[1]
		made.custom_minimum_size = Vector2(46, 46)
	_credit.modulate = Look.MAP.soft
	_credit.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(_credit)


func _build_details() -> void:
	# With their width known from the start, their height is too, and with it the size of all words.
	_name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_name.custom_minimum_size.x = LandPart.WIDE
	_details.add_child(_name)
	_about.custom_minimum_size.x = LandPart.WIDE
	_details.add_child(_about)
	_runways.add_theme_constant_override("h_separation", 8)
	_details.add_child(_runways)
	_parts = Look.choices(_details, [["How you begin", false], ["Scenery", true]], false, func(land: bool) -> void:
		_shows_land = land
		_show())
	_parts.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	_details.add_child(_ways_box)
	for key: String in BEGINNINGS:
		_ways_box.add_child(_way(key))
	# Below all of them, so that none moves away from the mouse.
	_ways_box.add_child(Look.gap(1))
	_ways_box.add_child(_tow_box)
	_ways_box.add_child(_above_box)
	var metres := func(v: float) -> String: return Words.metres(v)
	# They are read when the player starts.
	var nothing := func(_v: float) -> void: pass
	_tow = Look.wide_slider(_tow_box, "Towed up to", [300, 1500, 50], 600.0, metres, nothing)
	_above = Look.wide_slider(_above_box, "Above the ground", [200, 4000, 50], Plan.ABOVE, metres, nothing)
	_details.add_child(_land)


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
	var space := Look.around(14, 8)
	var line := Look.line(12)
	space.add_child(line)
	line.add_child(Look.picture(how.sign, 22))
	var title := Look.label(how.title, Look.STRONG_WORDS)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(title)
	line.add_child(Look.soft(how.brief, Look.SMALL))
	var card := Card.new(space)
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
	_land.open(menu)
	var has_land := menu.land.texture != null
	_back.text = "Back" if has_land else "Quit"
	_back.icon = Look.icon("arrow-left" if has_land else "log-out")
	_gather_fields()
	_map.use(menu.catalogue, menu.shelf, menu.fetcher)
	_map.open_land(menu.land, menu.squares, menu.chart_credits)
	if _place.is_empty():
		_begin = plan.begin
		_shows_land = false
		_tow.set_value_no_signal(plan.tow)
		_tow.get_meta("label").text = Words.metres(plan.tow)
		_above.set_value_no_signal(plan.above)
		_above.get_meta("label").text = Words.metres(plan.above)
		_field = plan.field
		_runway = plan.runway
		_place = _field.at if not _field.is_empty() else plan.home()
		if not has_land and not _map.fields.is_empty():
			_field = _map.fields[0]
			_place = _field.at
		# Once the map knows how large it is.
		_map.look_at_place.call_deferred(_place, 62000.0 if has_land else 420000.0)
	elif not _field.is_empty():
		# The same airfield, as it is known now.
		_choose_field(_field_at(_place, _field))
	# Without it, coasts have steps.
	get_viewport().msaa_2d = Viewport.MSAA_4X
	_find()
	_show()


func leave() -> bool:
	_land.leave()
	if is_inside_tree():
		get_viewport().msaa_2d = Viewport.MSAA_DISABLED
	_search.text = ""
	_place = []
	return true


func first() -> Button:
	return _go


## Airfields of the open land with their runways, and those of the catalogue and of other land here.
func _gather_fields() -> void:
	var from := [menu.catalogue, menu.plan.fields, menu.shelf.whole.keys(), menu.squares]
	if from == _known:
		return
	_known = from
	var all: Array[Dictionary] = []
	var called := {}
	for one in menu.plan.fields + menu.shelf.airfields() + menu.catalogue.airfields:
		var is_open := one.has("code")
		if not is_open and menu.is_open_land(one.at) and menu.is_fine_land(one.at):
			continue
		var there := one
		if not is_open:
			there = one.duplicate()
			there.merge(Plan.without_code(one.title), true)
			# How they are used is known once their land is open.
			there.erase("runways")
		var same: Array = called.get_or_add(there.title, [])
		if not same.any(func(at: Array) -> bool: return Places.metres(at, there.at).length() < 5000.0):
			same.append(there.at)
			all.append(there)
	_map.fields = all


func _field_at(place: Array, or_else: Dictionary) -> Dictionary:
	for one in _map.fields:
		if Places.metres(one.at, place).length() < 1500.0:
			return one
	return or_else


func _tell_credits() -> void:
	var said: Array[String] = []
	for line: String in ["Coasts and borders: Natural Earth"] + _map.credits():
		# Many countries have the same airfields from the same people.
		for part in Words.say(line).split(". "):
			if not part in said:
				said.append(part)
	_credit.text = ". ".join(said)


# --- Choosing ---------------------------------------------------------------------------------------------------------

static func plain(words: String) -> String:
	var made := words.to_lower()
	for signs: String in PLAIN:
		for letter in signs:
			made = made.replace(letter, PLAIN[signs])
	return made


## Shows what the search finds in place of the details.
func _find() -> void:
	for old in _found.get_children():
		_found.remove_child(old)
		old.queue_free()
	var wanted := plain(_search.text.strip_edges())
	_found.visible = wanted != ""
	_details.visible = wanted == ""
	if wanted == "":
		return
	var found := []
	for country in menu.catalogue.countries:
		if plain(Words.say(country.name)).contains(wanted):
			found.append([Words.say(country.name), "map", _choose_country.bind(country)])
	# Names that begin like this come first.
	var fields := _map.fields.filter(func(one: Dictionary) -> bool: return plain(one.get("code", "") + " " + one.title).contains(wanted))
	var begins := func(one: Dictionary) -> bool: return Array(plain(one.get("code", "") + " " + one.title).split(" ")).any(func(word: String) -> bool: return word.begins_with(wanted))
	fields = fields.filter(begins) + fields.filter(func(one: Dictionary) -> bool: return not begins.call(one))
	for one: Dictionary in fields.slice(0, FOUND):
		var country := menu.catalogue.country_of(Shelf.name_at(one.at))
		found.append([one.title + (", " + Words.say(country.name) if country else ""), "plane-takeoff", _choose_found.bind(one)])
	for one: Array in found.slice(0, FOUND):
		var made := Look.button(_found, one[0], one[2], one[1])
		made.size_flags_horizontal = Control.SIZE_FILL
		made.alignment = HORIZONTAL_ALIGNMENT_LEFT
		made.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		made.custom_minimum_size.y = 42
	if found.is_empty():
		_found.add_child(Look.soft("Nothing of that name"))


func _choose_found(field: Dictionary) -> void:
	_search.text = ""
	_find()
	_choose(field.at, field)
	_map.look_at_place(field.at, 62000.0 if menu.is_open_land(field.at) else 260000.0)
	_go.grab_focus()


func _choose_country(country: Catalogue.Country) -> void:
	_search.text = ""
	_find()
	var whole := WorldMap._whole_of(country)
	var fields := _map.fields.filter(func(one: Dictionary) -> bool: return Shelf.name_at(one.at) in whole)
	if not whole.is_empty():
		_land.reach = INF
		_choose(fields[0].at if not fields.is_empty() else Shelf.middle_of(whole[0]), fields[0] if not fields.is_empty() else {})
		_map.look_at_squares(whole)
	_go.grab_focus()


func _choose(place: Array, field: Dictionary) -> void:
	_place = place
	_choose_field(field)
	_show()


func _choose_field(field: Dictionary) -> void:
	_field = field
	_runway = field.runways[0] if field.has("runways") else {}
	if _runway == {} or not field.runways.any(func(one: Dictionary) -> bool: return one.name == menu.plan.runway.get("name")):
		return
	_runway = menu.plan.runway


## Shows the chosen place: on the map, what it is, and what can be done there.
func _show() -> void:
	_land.tell(_place)
	var here := menu.is_land(_place)
	var with_land := _shows_land or not here
	# On the ground, there must be a runway.
	var on_ground := not _field.is_empty() and menu.is_fine_land(_place)
	_map.field = _field
	_map.place = _place
	_map.names = _land.names if with_land else []
	_map.reach = _land.reach if with_land and _land.offered else 0.0
	_tell_wind(menu.is_open_land(_place))
	_map.refresh()
	_name.text = _field.title if not _field.is_empty() else Plan.large_first(Plan.said_of(_place, _map.fields))
	_about.text = _tell_runway() if on_ground else ""
	if here and not menu.is_fine_land(_place) and not with_land:
		_about.text = Words.say("The scenery here is only good from afar: from low down, it is blurred.")
	elif not here and _land.offered and not _land.comes:
		_about.text = Words.say("The scenery of this place is not on this computer yet. Download it to fly here.")
	_about.visible = _about.text != ""
	_show_runways()
	_parts.visible = here
	_parts.choose(_shows_land)
	_land.visible = with_land
	_ways_box.visible = not with_land
	var begins := _begin if on_ground else "high"
	for key: String in _ways:
		_ways[key].chosen = key == begins
		_ways[key].visible = on_ground or key == "high"
	_tow_box.visible = begins == "tow"
	_above_box.visible = begins == "high"
	var bytes := Catalogue.bytes_of(_land.jobs)
	_go.disabled = not here and (bytes == 0 or not _land.fits or _land.comes)
	_go.text = "Start here" if here else "On its way" if _land.comes else "Download" if bytes > 0 else "Start here"
	_go.icon = Look.icon("download") if not here and bytes > 0 and not _land.comes else null


## The wind of the next flight, which is told for the land that is open.
func _tell_wind(is_told: bool) -> void:
	var wind := menu.plan.weather.at()
	_wind_paper.visible = is_told
	_map.wind_from = wind.wind_from if is_told else -1.0
	_wind.text = Words.say("From %d°, %d km/h", [roundi(wind.wind_from), roundi(wind.wind_speed)])
	var number := Plan.number_against(_runway, wind.wind_from)
	_faces.text = Words.say("Facing this wind, you use runway %s", number) if number != "" else Words.say("at the start")
	_arrow.set_meta("from", wind.wind_from)
	_arrow.queue_redraw()


func _tell_runway() -> String:
	if _runway.is_empty():
		return ""
	return " · ".join([_field.get("code", ""), about(_runway)].filter(func(part: String) -> bool: return part != ""))


func _show_runways() -> void:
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


# --- Doing ------------------------------------------------------------------------------------------------------------

func _next() -> void:
	if menu.is_land(_place):
		_take()
	else:
		_land.fetch()


func _take() -> void:
	menu.start_at(_place, _field, _runway, _begin, _tow.value, _above.value)


func _leave() -> void:
	if not menu.back():
		get_tree().quit()


## Points where the wind goes.
func _draw_arrow() -> void:
	var from := Vector2.UP.rotated(deg_to_rad(_arrow.get_meta("from", 0.0)))
	var tip := _arrow.size / 2.0 - from * 15.0
	var aside := from.orthogonal() * 8.0
	_arrow.draw_line(tip + from * 30.0, tip, Look.MAP.ink, 4.2, true)
	_arrow.draw_polyline([tip + from * 10.0 + aside, tip, tip + from * 10.0 - aside], Look.MAP.ink, 4.2, true)
