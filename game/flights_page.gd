class_name FlightsPage
extends Page
## Lists the flights that were kept, and brings in those of real flight recorders.

const WEEKDAYS := DatePage.WEEKDAYS

var _under: Label
var _flights: Array[Dictionary] = []
var _chosen := -1
var _list := Look.column(9)
var _cards: Array[Card] = []
var _none := Look.soft_text("No flights yet. Each flight longer than a minute is kept here by itself. Bring in the IGC file of a real flight, or drop it on the window, to see it here in the same air.")
var _side := PanelContainer.new()
var _map := MapView.new(Vector4(Look.CORNER, Look.CORNER, 0, 0))
var _name := Look.label("", Look.HEADING)
var _from := Look.soft_text("")
var _figures := {}
var _choices := Look.column(8)
var _glider := OptionButton.new()
var _air := OptionButton.new()
var _go: Button
## Cards are made a few in each picture: a logbook can be long.
var _waiting: Array[int] = []


func build() -> void:
	_under = title("Flights", " ")[1]
	for what: Array in [["Bring in an IGC file", _choose_file, "file-up"], ["Folder", _open_folder, "folder-open"]]:
		var made := Look.button(top, what[0], what[1], what[2])
		made.theme_type_variation = Look.GLASS_BUTTON
		made.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var both := Look.line(25)
	middle.add_child(both)
	var scroll := ScrollContainer.new()
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	scroll.custom_minimum_size.y = 400
	var outer := Look.outwards(scroll, 7, 7)
	outer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	both.add_child(outer)
	var space := Look.around(7, 7)
	space.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(space)
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	space.add_child(_list)
	_side.custom_minimum_size.x = 520
	both.add_child(_side)
	var rows := Look.column(0)
	_side.add_child(rows)
	_map.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_map.custom_minimum_size.y = 200
	_map.moves = true
	rows.add_child(_map)
	var below := Look.around(25, 18)
	rows.add_child(below)
	var words := Look.column(4)
	below.add_child(words)
	_name.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	words.add_child(_name)
	words.add_child(_from)
	words.add_child(Look.gap(4))
	var line := Look.line(8)
	words.add_child(line)
	for what: String in ["in the air", "highest", "flown", "best climb"]:
		var column := Look.column(-3)
		column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		_figures[what] = Look.figure(what, Look.PART)
		_figures[what][0].add_theme_font_size_override("font_size", 26)
		for label: Label in _figures[what]:
			column.add_child(label)
		line.add_child(column)
	words.add_child(Look.gap(4))
	words.add_child(_choices)
	_glider.fit_to_longest_item = false
	_glider.clip_text = true
	_glider.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	Look.row(_choices, "Shown as", 130.0).add_child(_glider)
	_air.add_item("The weather of that day, from the internet")
	_air.add_item("The weather chosen for the next flight")
	_air.fit_to_longest_item = false
	_air.clip_text = true
	_air.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	Look.row(_choices, "Air around it", 130.0).add_child(_air)
	var bin := Look.button(words, "Move to the bin", _ask_to_delete, "trash-2")
	bin.theme_type_variation = Look.BARE_BUTTON
	bin.custom_minimum_size.y = 40
	back()
	_go = next("Watch it", _watch, "play")
	set_process(false)


## Reads the folder again.
func refresh() -> void:
	if _glider.item_count == 0:
		for known in menu.plan.gliders:
			_glider.add_item(known.name)
			_glider.set_item_metadata(-1, known.id)
	var before: String = _flights[_chosen].path if _chosen >= 0 and _chosen < _flights.size() else ""
	_fill(before)


func _fill(select: String) -> void:
	_flights = menu.logbook.flights(menu.flight)
	_chosen = -1 if _flights.is_empty() else 0
	var seconds := 0.0
	for i in _flights.size():
		seconds += _flights[i].length
		if _flights[i].path == select:
			_chosen = i
	_under.text = "" if _flights.is_empty() else Words.say("1 flight, %s", Words.time(seconds)) if _flights.size() == 1 else Words.say("%d flights, %s", [_flights.size(), Words.time(seconds)])
	if _none.get_parent() == _list:
		_list.remove_child(_none)
	for old in _list.get_children():
		_list.remove_child(old)
		old.queue_free()
	_cards.clear()
	for i in _flights.size():
		_cards.append(_card(i))
		_list.add_child(_cards[i])
	_waiting.assign(range(_flights.size()))
	set_process(not _waiting.is_empty())
	if _flights.is_empty():
		_list.add_child(_none)
	_describe()


## Finds the curves, one in each picture.
func _process(_delta: float) -> void:
	if _waiting.is_empty() or not is_visible_in_tree():
		set_process(false)
		return
	var i: int = _waiting.pop_front()
	if i < _cards.size():
		_cards[i].get_meta("curve").heights = menu.logbook.story(_flights[i].path).get("heights", PackedFloat32Array())


func _card(i: int) -> Card:
	var about := _flights[i]
	var space := Look.around(22, 0)
	var line := Look.line(20)
	space.add_child(line)
	var curve := HeightCurve.new()
	curve.colour = Look.BLUE if about.has("recorded") else Look.INK
	curve.custom_minimum_size = Vector2(130, 52)
	curve.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(curve)
	var words := Look.column(1)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(words)
	var above := Look.label(title_of(about), Look.STRONG_WORDS)
	above.add_theme_font_size_override("font_size", 20)
	var under := Look.soft("%s · %s" % [Logbook.day_of(about), about.name], Look.SMALL)
	for label: Label in [above, under]:
		label.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		words.add_child(label)
	var right := Look.column(-2)
	right.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(right)
	var long := Look.label(Words.time(about.length), Look.PART)
	long.add_theme_font_size_override("font_size", 23)
	for label: Label in [long, Look.soft(Words.say("up to %s", Words.metres(about.get("highest", 0.0))), Look.SMALL)]:
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		right.add_child(label)
	var card := Card.new(space)
	card.custom_minimum_size.y = 94
	card.set_meta("curve", curve)
	card.pressed.connect(func() -> void:
		_chosen = i
		_describe())
	card.taken.connect(_watch)
	return card


## What to call a flight.
static func title_of(about: Dictionary) -> String:
	if about.has("recorded"):
		return Words.say("Real flight, from its IGC file")
	if about.get("lesson", "") != "":
		return Words.say("Lesson: %s", Words.say(about.lesson))
	return Weather.title_of(about.weather)


func _describe() -> void:
	for i in _cards.size():
		_cards[i].chosen = i == _chosen
	_side.visible = _chosen >= 0
	_go.disabled = _chosen < 0 or not _flights[_chosen].get("known", true)
	if _chosen < 0:
		return
	var about := _flights[_chosen]
	_choices.visible = about.has("recorded")
	_name.text = title_of(about)
	var words: Array[String] = []
	if about.has("recorded"):
		words.assign([about.pilot, about.registration].filter(func(w: String) -> bool: return w != ""))
		if not about.known:
			words = [Words.say("This flight is not above the terrain that you have.")]
		var same: String = about.id if about.id != "" else menu.plan.glider.id
		for i in _glider.item_count:
			if _glider.get_item_metadata(i) == same:
				_glider.select(i)
		# Without a date, nobody knows its weather.
		_air.set_item_disabled(0, about.date.size() != 3)
		_air.select(1 if about.date.size() != 3 else 0)
	elif about.get("place", "") != "":
		words.append(Words.say("From %s", Plan.field_named(about.place)))
	words.append(Words.clock(about.hour) + " UTC")
	_from.text = ", ".join(words)
	var story := menu.logbook.story(about.path)
	_figures["in the air"][0].text = Words.time(about.length)
	_figures["highest"][0].text = Words.metres(about.get("highest", 0.0))
	_figures["flown"][0].text = Words.say("%s km", Words.number(story.get("flown", 0.0) / 1000.0))
	_figures["best climb"][0].text = Words.decimals("%+.1f m/s" % maxf(story.get("climb", 0.0), 0.0))
	_map.use(menu.land)
	_map.way = story.get("places", PackedVector2Array())
	# Once it knows how large it is.
	_map.look_at_way.call_deferred()


func first() -> Button:
	return null if _chosen < 0 else _cards[_chosen].button


func _watch() -> void:
	if _go.disabled or _chosen < 0:
		return
	var about: Dictionary = _flights[_chosen].duplicate(true)
	if about.has("recorded"):
		about.glider = _glider.get_selected_metadata()
		about.people = 0.0
		about.water = 0.0
		about.that_day = _air.selected == 0
		about.weather = Weather.beginning(menu.last.weather.for_air(), about.hour)
	menu.replay_wanted.emit(about)


func _choose_file() -> void:
	var ask := FileDialog.new()
	ask.file_mode = FileDialog.FILE_MODE_OPEN_FILES
	ask.access = FileDialog.ACCESS_FILESYSTEM
	ask.use_native_dialog = true
	ask.filters = ["*.igc,*.IGC;" + Words.say("Flights of flight recorders")]
	ask.files_selected.connect(bring_in)
	ask.visibility_changed.connect(func() -> void:
		if not ask.visible:
			ask.queue_free())
	add_child(ask)
	ask.popup_centered_ratio(0.7)


## Copies these files to the other flights.
func bring_in(paths: PackedStringArray) -> void:
	var last := ""
	var wrong := []
	for path in paths:
		var here := menu.logbook.import(path, menu.flight)
		if here == "":
			wrong.append(path.get_file())
		else:
			last = here
	_fill(last)
	if not wrong.is_empty():
		menu.tell(Words.say("Not a flight"), Words.say("No flight could be read in:") + "\n" + "\n".join(wrong))


func _open_folder() -> void:
	DirAccess.make_dir_recursive_absolute(menu.logbook.folder)
	OS.shell_open(menu.logbook.folder)


func _ask_to_delete() -> void:
	var about := _flights[_chosen]
	menu.ask("Move this flight to the bin of the computer?", "%s\n%s · %s" % [title_of(about), Logbook.day_of(about), about.name], "Keep it", "Move to the bin", func() -> void:
		if not Logbook.throw_away(about.path):
			menu.tell(Words.say("Move to the bin"), Words.say("The flight could not be moved to the bin."))
		_fill(""), "trash-2")
