class_name LandPage
extends Page
## Where the player chooses land on a map of the world, downloads it, and flies from it. Nothing is downloaded before a
## button says how much, and it was pressed.

## How far around the place, metres: 0 is only the square where it lies, and INF all of the country.
const REACHES: Array[float] = [0.0, 50000.0, 100000.0, 200000.0, INF]
const PANEL := StartPage.PANEL
## So many airfields and countries are found at once.
const FOUND := 8
## Letters with signs are found without them.
const PLAIN := {"àâäáãå": "a", "éèêë": "e", "îïíì": "i", "ôöóòõø": "o", "ûüùú": "u", "ç": "c", "ñ": "n", "ß": "ss", "-'’": " "}
## Bytes that a catalogue may have.
const CATALOGUE := 64_000_000

var _map := WorldMap.new()
var _place := []
var _field := {}
var _reach := 50000.0
var _names: Array = []
var _jobs: Array[Catalogue.Job] = []
var _of: Catalogue
## Who made what the map shows.
var _credit := Look.text("")
var _search := LineEdit.new()
var _found := Look.column(6)
var _details := Look.column(8)
var _name := Look.label("", Look.HEADING)
var _about := Look.soft_text("")
var _chips := HFlowContainer.new()
var _size := Look.label("", Look.PART)
var _says := Look.soft_text("", Look.SMALL)
var _more: Button
var _delete: Button
var _way := Look.column(7)
var _bar := ProgressBar.new()
var _come := Look.label("")
var _left := Look.soft("", Look.SMALL)
var _pause: Button
var _kept := Look.soft("", Look.SMALL)
var _newer: Button
var _back: Button
var _go: Button
var _clock := Timer.new()


## The folders where downloads are, the one where they go last.
static func folders(settings: Settings) -> Array[String]:
	# The usual one, and that of the player.
	var found: Array[String] = [ProjectSettings.globalize_path("user://land")]
	var other: String = settings.value("land")
	if other != "" and other.is_absolute_path() and not other in found:
		found.append(other)
	return found


func build() -> void:
	# The map fills the page, and the usual parts give way to a panel at its right, as on the page of the start.
	top.get_parent().get_parent().get_parent().visible = false
	_behind.visible = false
	var both := Look.line(0)
	add_child(both)
	_map.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_map.chosen.connect(_choose)
	_map.moved.connect(_tell_credits)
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
	var head := Look.label("Land", Look.TITLE)
	head.add_theme_font_size_override("font_size", 38)
	column.add_child(StartPage._paper(head, 20, 9))
	column.add_child(Look.spring())
	_credit.modulate = Look.MAP.soft
	_credit.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(_credit)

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
	_build_way(rows)
	rows.add_child(Look.rule())
	var disk := Look.line(10)
	rows.add_child(disk)
	_kept.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_kept.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_kept.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	disk.add_child(_kept)
	_newer = Look.button(disk, "Look for more", _look_for_newer, "rotate-ccw")
	_newer.custom_minimum_size.y = 38
	Look.button(disk, "Folder", _choose_folder, "folder-open").custom_minimum_size.y = 38
	var ends := Look.line(12)
	rows.add_child(ends)
	_back = Look.button(ends, "Back", _leave, "arrow-left", false, "Esc")
	_back.custom_minimum_size.y = 54
	_go = Look.button(ends, "Fly here", _next, "", true, "Enter")
	_go.custom_minimum_size.y = 54
	_go.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_clock.wait_time = 0.25
	_clock.timeout.connect(_follow)
	add_child(_clock)


func _build_details() -> void:
	# With their width known from the start, their height is too, and with it the size of all words.
	_name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_name.custom_minimum_size.x = PANEL - 66
	_details.add_child(_name)
	_about.custom_minimum_size.x = PANEL - 66
	_details.add_child(_about)
	_details.add_child(Look.gap(2))
	_details.add_child(Look.soft("How much land around it"))
	_chips.add_theme_constant_override("h_separation", 8)
	_chips.add_theme_constant_override("v_separation", 8)
	_details.add_child(_chips)
	_details.add_child(Look.gap(2))
	_details.add_child(_size)
	_says.custom_minimum_size.x = PANEL - 66
	_details.add_child(_says)
	var line := HFlowContainer.new()
	line.add_theme_constant_override("h_separation", 10)
	line.add_theme_constant_override("v_separation", 10)
	_details.add_child(line)
	_more = Look.button(line, "", _fetch, "download")
	_delete = Look.button(line, "Delete", _ask_to_delete, "trash-2")


## What shows how a download gets on.
func _build_way(rows: Control) -> void:
	rows.add_child(_way)
	_way.add_child(Look.rule())
	var above := Look.line(10)
	_way.add_child(above)
	_come.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	above.add_child(_come)
	above.add_child(_left)
	_bar.show_percentage = false
	_bar.custom_minimum_size.y = 9
	_way.add_child(_bar)
	var line := Look.line(10)
	_way.add_child(line)
	_pause = Look.button(line, "Pause", func() -> void:
		if menu.fetcher.state == Fetcher.State.WORKING:
			menu.fetcher.halt()
		else:
			menu.fetcher.go_on(), "pause")
	var stop := Look.button(line, "Stop", func() -> void: menu.fetcher.give_up(), "x")
	for one: Button in [_pause, stop]:
		one.custom_minimum_size.y = 38


func refresh() -> void:
	if not menu.fetcher.changed.is_connected(_follow_fetcher):
		menu.fetcher.changed.connect(_follow_fetcher)
		menu.fetcher.arrived.connect(func(_name_of_it: String) -> void: _follow_fetcher())
	if _of != menu.catalogue:
		_of = menu.catalogue
		_map.fields = _all_fields()
	var has_land := not menu.shelf.whole.is_empty() or not menu.plan.fields.is_empty()
	_back.text = "Back" if has_land else "Quit"
	_back.icon = Look.icon("arrow-left" if has_land else "log-out")
	if _place.is_empty() or not has_land:
		_start_with(menu.plan.field)
	# Without it, coasts have steps.
	get_viewport().msaa_2d = Viewport.MSAA_4X
	_clock.start()
	_map.use(menu.catalogue, menu.shelf, menu.fetcher)
	_find()
	_show()


func leave() -> bool:
	_clock.stop()
	if is_inside_tree():
		get_viewport().msaa_2d = Viewport.MSAA_DISABLED
	_search.text = ""
	_place = []
	return true


func first() -> Button:
	return _go


## The airfield of the next flight, or else the first one that there is.
func _start_with(field: Dictionary) -> void:
	_field = field
	if _field.is_empty() and not _map.fields.is_empty():
		_field = _map.fields[0]
	_place = _field.at if not _field.is_empty() else menu.plan.place
	# Once the map knows how large it is.
	_look.call_deferred(_place, 420000.0)


func _look(there: Array, metres: float) -> void:
	_map.look_at_place(there, metres)


## Those of the catalogue, and those of squares that it doesn't know.
func _all_fields() -> Array[Dictionary]:
	var all := menu.catalogue.airfields.duplicate()
	for one in menu.shelf.airfields():
		if not all.any(func(known: Dictionary) -> bool: return Places.metres(known.at, one.at).length() < 5000.0):
			all.append(one)
	return all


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
	var fields := _map.fields.filter(func(one: Dictionary) -> bool: return plain(one.title).contains(wanted))
	var begins := func(one: Dictionary) -> bool: return Array(plain(one.title).split(" ")).any(func(word: String) -> bool: return word.begins_with(wanted))
	fields = fields.filter(begins) + fields.filter(func(one: Dictionary) -> bool: return not begins.call(one))
	for one: Dictionary in fields:
		var country := menu.catalogue.country_of(one.square)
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
	_map.look_at_place(field.at, 260000.0)
	_go.grab_focus()


func _choose_country(country: Catalogue.Country) -> void:
	_search.text = ""
	_find()
	var whole := WorldMap._whole_of(country)
	var fields := _map.fields.filter(func(one: Dictionary) -> bool: return one.square in whole)
	if not whole.is_empty():
		_reach = INF
		_choose(fields[0].at if not fields.is_empty() else Shelf.middle_of(whole[0]), fields[0] if not fields.is_empty() else {})
		_map.look_at_squares(whole)
	_go.grab_focus()


func _choose(place: Array, field: Dictionary) -> void:
	_place = place
	_field = field
	_show()


## Shows the chosen land: on the map, how large it is, and what can be done with it.
func _show() -> void:
	var shelf := menu.shelf
	var catalogue := menu.catalogue
	var home := Shelf.name_at(_place)
	var country := catalogue.country_of(home)
	var here := shelf.whole.has(home) or shelf.whole.is_empty() and not menu.plan.fields.is_empty() and Shelf.name_at(menu.plan.place) == home
	var offered := catalogue.offers(home)
	_names = []
	if offered and _reach == INF:
		_names = WorldMap._whole_of(country)
	elif offered:
		_names = catalogue.around(_place, _reach)
	if (here or offered) and not home in _names:
		_names.append(home)
	# The nearest first: one can fly there soon.
	var middle := Vector2(Shelf.at_of(home))
	_names.sort_custom(func(a: String, b: String) -> bool: return middle.distance_squared_to(Shelf.at_of(a)) < middle.distance_squared_to(Shelf.at_of(b)))
	_jobs.assign(catalogue.missing(_names, shelf).filter(func(job: Catalogue.Job) -> bool: return not menu.fetcher.is_wanted(job.name, job.far)) if shelf.own != "" and offered else [])
	_map.place = _place
	_map.field = _field
	_map.reach = _reach
	_map.names = _names
	_map.refresh()

	_name.text = _field.title if not _field.is_empty() else _spoken(_place)
	var there := _names.filter(func(one: String) -> bool: return shelf.whole.has(one)).size()
	var said: Array[String] = []
	if country:
		said.append(Words.say(country.name))
	if not _names.is_empty():
		said.append(Words.say("1 square of land") if _names.size() == 1 else Words.say("%d squares of land", _names.size()))
		said.append(Words.say("all here") if there == _names.size() else Words.say("none here yet") if there == 0 else Words.say("%d here", there))
	_about.text = " · ".join(said) if offered or here else Words.say("There is no land for the game here yet.")
	_show_chips(country if offered else null)

	var bytes := Catalogue.bytes_of(_jobs)
	var room := shelf.room()
	var fits := bytes + Fetcher.SPARE < room
	_size.visible = bytes > 0
	_size.text = Words.say("%s to download", size_words(bytes))
	_says.text = _explain(bytes, room, fits, offered, here)
	_says.visible = _says.text != ""
	var on_its_way := menu.fetcher.is_wanted(home, false)
	_more.visible = here and bytes > 0
	_more.text = Words.say("Download %s", size_words(bytes))
	_more.disabled = not fits
	_delete.visible = not _names.is_empty() and shelf.taken(_names) > 0 and menu.fetcher.state != Fetcher.State.WORKING
	_newer.visible = catalogue.newer != "" and shelf.own != "" and not offered and not here
	_go.set_meta("flies", here)
	_go.disabled = not here and (bytes == 0 or not fits or on_its_way)
	_go.text = "On its way" if on_its_way and not here else "Download" if not here and bytes > 0 else "Fly here"
	_go.icon = Look.icon("download") if not here and bytes > 0 else null
	_kept.text = Words.say("Downloaded land: %s", size_words(shelf.taken()))
	_follow()


func _explain(bytes: int, room: int, fits: bool, offered: bool, here: bool) -> String:
	if bytes == 0:
		return Words.say("This land is known, but nobody offers it for download yet.") if offered and not here and not menu.fetcher.is_wanted(Shelf.name_at(_place)) else ""
	if not fits:
		return Words.say("There is not enough room: only %s are free on this disk.", size_words(room))
	var host := Catalogue.host_of(_jobs[0].files[0].address)
	return "%s %s" % [Words.say("%s are free on this disk.", size_words(room)), Words.say("It comes from %s, which then sees the internet address of this computer.", host)]


func _show_chips(country: Catalogue.Country) -> void:
	for old in _chips.get_children():
		_chips.remove_child(old)
		old.queue_free()
	for reach in REACHES:
		var words := Words.say("%d km", roundi(reach / 1000.0)) if is_finite(reach) else ""
		if reach == 0.0:
			words = Words.say("This square")
		elif reach == INF:
			words = Words.say("All of the country")
		var chip := Look.button(_chips, words, func() -> void:
			_reach = reach
			_show())
		chip.theme_type_variation = Look.CHOSEN_CHIP if reach == _reach else Look.CHIP
		chip.custom_minimum_size.y = 34
		chip.disabled = country == null


## Latitude and longitude as people write them.
static func _spoken(place: Array) -> String:
	var north: String = Weather.COMPASS[0 if place[0] >= 0.0 else 4]
	var east: String = Weather.COMPASS[2 if place[1] >= 0.0 else 6]
	return Words.decimals("%.2f° %s, %.2f° %s" % [absf(place[0]), Words.say(north, [], "compass"), absf(place[1]), Words.say(east, [], "compass")])


static func size_words(bytes: int) -> String:
	if bytes >= 1_000_000_000:
		return Words.say("%.1f GB", bytes / 1e9) if bytes < 10_000_000_000 else Words.say("%s GB", Words.number(bytes / 1e9))
	return Words.say("%d MB", ceili(bytes / 1e6))


# --- Doing ------------------------------------------------------------------------------------------------------------

func _next() -> void:
	if _go.get_meta("flies", false):
		menu.land_wanted.emit(_place)
	else:
		_fetch()


func _fetch() -> void:
	if not _jobs.is_empty():
		menu.fetcher.fetch(_jobs)


func _leave() -> void:
	if not menu.back():
		get_tree().quit()


func _ask_to_delete() -> void:
	var names := _names.duplicate()
	menu.ask("Delete this land?", Words.say("This frees %s. You can download it again.", size_words(menu.shelf.taken(names))), "Keep it", "Delete", func() -> void:
		menu.shelf.remove(names)
		menu.land_changed.emit()
		if menu.page() == "land":
			refresh(), "trash-2")


func _choose_folder() -> void:
	var ask := FileDialog.new()
	ask.file_mode = FileDialog.FILE_MODE_OPEN_DIR
	ask.access = FileDialog.ACCESS_FILESYSTEM
	ask.use_native_dialog = true
	ask.title = Words.say("Where to keep downloaded land")
	ask.current_dir = menu.shelf.own
	ask.dir_selected.connect(keep_in)
	ask.visibility_changed.connect(func() -> void:
		if not ask.visible:
			ask.queue_free())
	add_child(ask)
	ask.popup_centered_ratio(0.7)


## Downloads go into this folder from now on. What is in the old one stays, and stays known.
func keep_in(folder: String) -> void:
	if folder == menu.shelf.own:
		return
	if not DirAccess.dir_exists_absolute(folder) or DirAccess.open(folder) == null:
		menu.tell("Folder", "This folder cannot be used.")
		return
	var wanted := menu.fetcher.names()
	menu.fetcher.give_up()
	menu.settings.store("land", folder)
	menu.shelf.use(folders(menu.settings))
	menu.shelf.read()
	menu.fetcher.keep(menu.catalogue.wanted(wanted, menu.shelf))
	menu.land_changed.emit()
	refresh()


# --- What is on its way -----------------------------------------------------------------------------------------------

func _follow_fetcher() -> void:
	if is_visible_in_tree():
		_map.show_what_is_here()
		_show()


func _follow() -> void:
	var fetcher := menu.fetcher
	_way.visible = fetcher.left() > 0
	if not _way.visible:
		return
	_come.text = Words.say("%s of %s", [size_words(fetcher.done), size_words(fetcher.total)])
	_bar.max_value = maxf(fetcher.total, 1.0)
	_bar.value = fetcher.done
	var works := fetcher.state == Fetcher.State.WORKING
	_pause.text = "Pause" if works else "Go on"
	_pause.icon = Look.icon("pause" if works else "play")
	if works and fetcher.speed > 1000.0:
		var seconds := (fetcher.total - fetcher.done) / fetcher.speed
		_left.text = "%s · %s" % [Words.say("%.1f MB/s", fetcher.speed / 1e6), Words.time(seconds) if seconds > 90.0 else "%d s" % maxi(ceili(seconds), 1)]
	else:
		_left.text = "" if works else Words.say(fetcher.why) if fetcher.why != "" else Words.say("Paused")


## Asks for a newer list of land, and takes it if it makes sense.
func _look_for_newer() -> void:
	_newer.disabled = true
	var address := menu.catalogue.newer
	var list: Variant = await _ask(address)
	var fields: Variant = await _ask(address.get_base_dir().path_join(Catalogue.AIRFIELDS)) if list is PackedByteArray else null
	_newer.disabled = false
	var found := Catalogue.read(list.get_string_from_utf8(), fields.get_string_from_utf8()) if fields is PackedByteArray else null
	if found == null:
		menu.tell("Land", Fetcher.UNREACHABLE)
		return
	if found.made > menu.catalogue.made:
		DirAccess.make_dir_recursive_absolute(menu.shelf.own)
		for one: Array in [[Catalogue.AIRFIELDS, fields], [Catalogue.FILE, list]]:
			var file := FileAccess.open(menu.shelf.own.path_join(one[0]), FileAccess.WRITE)
			if file:
				file.store_buffer(one[1])
		menu.catalogue = found
		refresh()
	else:
		menu.tell("Land", "You know of all the land there is.")


## The bytes at an address, or nothing.
func _ask(address: String) -> Variant:
	var request := HTTPRequest.new()
	request.timeout = 60.0
	request.body_size_limit = CATALOGUE
	request.use_threads = true
	add_child(request)
	var said := [HTTPRequest.RESULT_CANT_CONNECT, 0, [], PackedByteArray()]
	if Catalogue.is_address(address) and request.request(address) == OK:
		said = await request.request_completed
	request.queue_free()
	return said[3] if said[0] == HTTPRequest.RESULT_SUCCESS and said[1] == 200 else null
