class_name LandPart
extends VBoxContainer
## The part of the page of the start that tells how much land there is around the chosen place, downloads more, and deletes
## it. Nothing is downloaded before a button says how much, and it was pressed.

## Something else is there, on its way, or chosen now.
signal changed

## How far around the place, metres: 0 is only the square where it lies, and INF all of the country.
const REACHES: Array[float] = [0.0, 50000.0, 100000.0, 200000.0, INF]
## Bytes that a catalogue may have.
const CATALOGUE := 64_000_000
## Width of its lines.
const WIDE := StartPage.PANEL - 66 - 14

var menu: Menu
var reach := 50000.0
## The chosen squares, the nearest first, and what is missing of them.
var names: Array = []
var jobs: Array[Catalogue.Job] = []
## Whether the place itself can be downloaded, whether it is on its way, and whether there is room for the `jobs`.
var offered := false
var comes := false
var fits := false
## Shows how a download gets on. The page keeps it in sight.
var way := Look.column(7)
var _place := []
var _about := Look.soft_text("")
var _how_much := Look.soft("How much land around it")
var _chips := HFlowContainer.new()
var _size := Look.label("", Look.PART)
var _says := Look.soft_text("", Look.SMALL)
var _more: Button
var _delete: Button
var _kept := Look.soft("", Look.SMALL)
var _newer: Button
var _bar := ProgressBar.new()
var _come := Look.label("")
var _left := Look.soft("", Look.SMALL)
var _pause: Button
var _clock := Timer.new()


## The folders where downloads are, the one where they go last.
static func folders(settings: Settings) -> Array[String]:
	# The usual one, and that of the player.
	var found: Array[String] = [ProjectSettings.globalize_path("user://land")]
	var other: String = settings.value("land")
	if other != "" and other.is_absolute_path() and not other in found:
		found.append(other)
	return found


func _init() -> void:
	add_theme_constant_override("separation", 8)
	# With their width known from the start, their height is too, and with it the size of all words.
	for words: Label in [_about, _says]:
		words.custom_minimum_size.x = WIDE
	add_child(_about)
	add_child(_how_much)
	for side: String in ["h_separation", "v_separation"]:
		_chips.add_theme_constant_override(side, 8)
	add_child(_chips)
	add_child(Look.gap(2))
	add_child(_size)
	add_child(_says)
	var line := _flow()
	_more = Look.button(line, "", fetch, "download")
	_delete = Look.button(line, "Delete", _ask_to_delete, "trash-2")
	add_child(Look.rule())
	add_child(_kept)
	line = _flow()
	_newer = Look.button(line, "Look for more", _look_for_newer, "rotate-ccw")
	for one: Button in [_newer, Look.button(line, "Folder", _choose_folder, "folder-open")]:
		one.custom_minimum_size.y = 38
	_build_way()
	_clock.wait_time = 0.25
	_clock.timeout.connect(_follow)
	add_child(_clock)


func _flow() -> HFlowContainer:
	var made := HFlowContainer.new()
	for side: String in ["h_separation", "v_separation"]:
		made.add_theme_constant_override(side, 10)
	add_child(made)
	return made


func _build_way() -> void:
	way.add_child(Look.rule())
	var above := Look.line(10)
	way.add_child(above)
	_come.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	above.add_child(_come)
	above.add_child(_left)
	_bar.show_percentage = false
	_bar.custom_minimum_size.y = 9
	way.add_child(_bar)
	var line := Look.line(10)
	way.add_child(line)
	_pause = Look.button(line, "Pause", func() -> void:
		if menu.fetcher.state == Fetcher.State.WORKING:
			menu.fetcher.halt()
		else:
			menu.fetcher.go_on(), "pause")
	for one: Button in [_pause, Look.button(line, "Stop", func() -> void: menu.fetcher.give_up(), "x")]:
		one.custom_minimum_size.y = 38


## The page opens.
func open(new_menu: Menu) -> void:
	menu = new_menu
	if not menu.fetcher.changed.is_connected(_follow_fetcher):
		menu.fetcher.changed.connect(_follow_fetcher)
		menu.fetcher.arrived.connect(func(_name_of_it: String) -> void: _follow_fetcher())
	_clock.start()


func leave() -> void:
	_clock.stop()


## Shows what there is around a place.
func tell(place: Array) -> void:
	_place = place
	var shelf := menu.shelf
	var catalogue := menu.catalogue
	var home := Shelf.name_at(place)
	var here := menu.is_fine_land(place)
	offered = catalogue.offers(home)
	names = []
	if offered:
		names = WorldMap._whole_of(catalogue.country_of(home)) if reach == INF else catalogue.around(place, reach)
	if (here or offered) and not home in names:
		names.append(home)
	# The nearest first: one can fly there soon.
	var middle := Vector2(Shelf.at_of(home))
	names.sort_custom(func(a: String, b: String) -> bool: return middle.distance_squared_to(Shelf.at_of(a)) < middle.distance_squared_to(Shelf.at_of(b)))
	jobs.assign(catalogue.missing(names, shelf).filter(func(job: Catalogue.Job) -> bool: return not menu.fetcher.is_wanted(job.name, job.far)) if shelf.own != "" and offered else [])
	comes = menu.fetcher.is_wanted(home, false)

	var bytes := Catalogue.bytes_of(jobs)
	var room := shelf.room()
	fits = bytes + Fetcher.SPARE < room
	_about.text = about(place)
	_show_chips()
	_size.visible = bytes > 0
	_size.text = Words.say("%s to download", size_words(bytes))
	_says.text = _explain(bytes, room, here)
	_says.visible = _says.text != ""
	_more.visible = menu.is_land(place) and bytes > 0
	_more.text = Words.say("Download %s", size_words(bytes))
	_more.disabled = not fits
	_delete.visible = not names.is_empty() and shelf.taken(names) > 0 and menu.fetcher.state != Fetcher.State.WORKING
	_newer.visible = catalogue.newer != "" and shelf.own != "" and not offered and not here
	_kept.text = Words.say("Downloaded land: %s", size_words(shelf.taken()))
	_follow()


## The country, and how much of the chosen land is here.
func about(place: Array) -> String:
	var country := menu.catalogue.country_of(Shelf.name_at(place))
	var there := names.filter(func(one: String) -> bool: return menu.shelf.whole.has(one)).size()
	var said: Array[String] = []
	if country:
		said.append(Words.say(country.name))
	if names.is_empty():
		return Words.say("There is no better land for the game here yet." if menu.is_land(place) else "There is no land for the game here yet.")
	said.append(Words.say("1 square of land") if names.size() == 1 else Words.say("%d squares of land", names.size()))
	said.append(Words.say("all here") if there == names.size() or menu.squares.is_empty() and menu.is_open_land(place) else Words.say("none here yet") if there == 0 else Words.say("%d here", there))
	return " · ".join(said)


func _explain(bytes: int, room: int, here: bool) -> String:
	if bytes == 0:
		return Words.say("This land is known, but nobody offers it for download yet.") if offered and not here and not comes else ""
	if not fits:
		return Words.say("There is not enough room: only %s are free on this disk.", size_words(room))
	var host := Catalogue.host_of(jobs[0].files[0].address)
	return "%s %s" % [Words.say("%s are free on this disk.", size_words(room)), Words.say("It comes from %s, which then sees the internet address of this computer.", host)]


func _show_chips() -> void:
	_how_much.visible = offered
	_chips.visible = offered
	for old in _chips.get_children():
		_chips.remove_child(old)
		old.queue_free()
	for one in REACHES:
		var words := Words.say("%d km", roundi(one / 1000.0)) if is_finite(one) else ""
		if one == 0.0:
			words = Words.say("This square")
		elif one == INF:
			words = Words.say("All of the country")
		var chip := Look.button(_chips, words, func() -> void:
			reach = one
			changed.emit())
		chip.theme_type_variation = Look.CHOSEN_CHIP if one == reach else Look.CHIP
		chip.custom_minimum_size.y = 34


static func size_words(bytes: int) -> String:
	if bytes >= 1_000_000_000:
		return Words.say("%.1f GB", bytes / 1e9) if bytes < 10_000_000_000 else Words.say("%s GB", Words.number(bytes / 1e9))
	return Words.say("%d MB", ceili(bytes / 1e6))


func fetch() -> void:
	if not jobs.is_empty():
		menu.fetcher.fetch(jobs)


func _ask_to_delete() -> void:
	var gone := names.duplicate()
	menu.ask("Delete this land?", Words.say("This frees %s. You can download it again.", size_words(menu.shelf.taken(gone))), "Keep it", "Delete", func() -> void:
		menu.shelf.remove(gone)
		menu.land_changed.emit()
		if menu.page() == "start":
			menu.refresh(), "trash-2")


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
	menu.refresh()


func _follow_fetcher() -> void:
	changed.emit()


func _follow() -> void:
	var fetcher := menu.fetcher
	way.visible = fetcher.left() > 0
	if not way.visible:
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
		menu.refresh()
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
