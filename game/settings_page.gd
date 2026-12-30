class_name SettingsPage
extends Page
## Lets the player change `Settings`, in short groups. Everything applies at once, and shows in the picture behind.

const GROUPS := [["Picture", "image"], ["Scenery", "map"], ["View and headset", "eye"], ["Sound", "volume-2"], ["Flying", "gauge"], ["Controls", "gamepad-2"], ["General", "languages"]]
## Ready-made levels of what costs most on the graphics card.
const QUALITY := {
	"Light": {clouds = 0.33, ground = 0, trees = 1000.0, shadows = 250.0, msaa = 0, render_scale = 0.8, blur = false},
	"Balanced": {clouds = 0.5, ground = 1, trees = 2000.0, shadows = 1000.0, msaa = 1, render_scale = 1.0, blur = true},
	"Fine": {clouds = 0.75, ground = 2, trees = 3000.0, shadows = 1000.0, msaa = 2, render_scale = 1.0, blur = true},
	"Very fine": {clouds = 1.0, ground = 2, trees = 4000.0, shadows = 2000.0, msaa = 2, render_scale = 1.0, blur = true}}
const SHADOWS: Array[float] = [0.0, 250.0, 500.0, 1000.0, 2000.0]

var _group := "Picture"
var _tabs := {}
var _rows := Look.column(0)
## How to connect a real flight computer.
var _connect: Label
var _levels := {}
var _rate: Label
var _life: Label
var _tall: Range
## How much room finer images take, the button that deletes them, and what the player should know about them.
var _finer_size: Label
var _finer_delete: Button
var _finer_says: Label
var _settings: Settings
var _until_next := 0.0


func _init() -> void:
	super(Behind.LEFT)


func build() -> void:
	title("Settings", "Changes show at once in the picture behind")
	var both := Look.line(25)
	middle.add_child(both)
	var list := Look.column(5)
	list.custom_minimum_size.x = 233
	both.add_child(list)
	for group: Array in GROUPS:
		var made := Look.button(list, group[0], func() -> void:
			if group[0] == "Controls":
				menu.go("controls")
			else:
				_open(group[0]), group[1])
		made.alignment = HORIZONTAL_ALIGNMENT_LEFT
		made.size_flags_horizontal = Control.SIZE_FILL
		_tabs[group[0]] = made
	var frame := Look.glass(PanelContainer.new())
	frame.custom_minimum_size.x = 667
	frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	both.add_child(frame)
	var space := Look.around(28, 10)
	frame.add_child(space)
	space.add_child(_rows)
	back()


func refresh() -> void:
	if _settings == null:
		_settings = menu.settings
		# Not a function made here: it would hold the settings, which would hold it, and neither would ever be freed.
		_settings.changed.connect(_follow)
	_open(_group)


## The pieces translate themselves, and must stay where they are: one of them is what was just used.
func reword() -> void:
	_follow("language")


func first() -> Button:
	return _tabs[_group]


func _open(group: String) -> void:
	_group = group
	for words: String in _tabs:
		_tabs[words].theme_type_variation = Look.WHITE_BUTTON if words == group else Look.TAB_BUTTON
	for old in _rows.get_children():
		_rows.remove_child(old)
		old.queue_free()
	_levels.clear()
	_rate = null
	_life = null
	_tall = null
	_finer_size = null
	match group:
		"Picture": _picture()
		"Scenery": _scenery()
		"View and headset": _view()
		"Sound":
			_bar("Volume", "", "volume", [0.0, 1.0, 0.05])
			_switch("Variometer beeps", "They rise as the glider does", "vario_sound")
		"Flying": _flying()
		"General":
			var languages := [["As the computer", ""]]
			for code: String in Words.LANGUAGES:
				languages.append([Words.LANGUAGES[code], code])
			_choice("Language", "", "language", languages)
			_bar("Size of words", "Pages that get too full can be scrolled", "interface", [0.7, 2.0, 0.05])
			_switch("Pages move", "They slide and fade when they open", "movement")
			if Launcher.is_possible():
				_launcher()


func _picture() -> void:
	var space := Look.around(0, 11)
	_rows.add_child(space)
	var level := Look.column(10)
	space.add_child(level)
	var above := Look.line(12)
	level.add_child(above)
	var what := Look.label("Quality", Look.STRONG_WORDS)
	what.add_theme_font_size_override("font_size", 21)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	above.add_child(what)
	_rate = Look.soft("")
	above.add_child(_rate)
	var line := Look.line(9)
	level.add_child(line)
	for words: String in QUALITY:
		var inside := Look.label(words, Look.STRONG_WORDS)
		inside.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		var card := Card.new(inside)
		card.custom_minimum_size.y = 50
		card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		card.pressed.connect(func() -> void:
			for key: String in QUALITY[words]:
				_settings.store(key, QUALITY[words][key])
			_open("Picture")
			_levels[words].button.grab_focus())
		line.add_child(card)
		_levels[words] = card
	_choice("Clouds", "What costs most of all", "clouds", [["Coarse", 0.33], ["Medium", 0.5], ["Fine", 0.75], ["Very fine", 1.0]])
	_choice("Ground close up", "", "ground", [["Photograph", 0], ["Detailed", 1], ["Blades of grass", 2]])
	_slider("Trees up to", "", [1.0, 4.0, 0.5], _settings.value("trees") / 1000.0, func(v: float) -> String: return Words.decimals("%s km" % String.num(v, 1).trim_suffix(".0")), func(v: float) -> void: _settings.store("trees", v * 1000.0))
	var nearest := 0
	for i in SHADOWS.size():
		if absf(SHADOWS[i] - _settings.value("shadows")) < absf(SHADOWS[nearest] - _settings.value("shadows")):
			nearest = i
	_slider("Shadows up to", "", [0, SHADOWS.size() - 1, 1], nearest, _say_shadow, func(v: float) -> void: _settings.store("shadows", SHADOWS[int(v)]))
	_choice("Smooth edges", "", "msaa", [["Off", 0], ["Twice", 1], ["Four times", 2]])
	_bar("Sharpness of the landscape", "", "render_scale", [0.5, 1.5, 0.05])
	_switch("Full screen", "", "fullscreen")
	_switch("Wait for the screen", "No torn pictures", "vsync")
	_switch("Blurred pages", "The landscape shows through pages like through frosted glass", "blur")
	_follow("clouds")


## Finer images during the flight, and what is kept on the disk.
func _scenery() -> void:
	_switch(FinerImages.TITLE, FinerImages.ABOUT, "finer")
	_finer_says = Look.soft_text("", Look.SMALL)
	_below(_finer_says)
	_slider("Room for them on the disk", "When it is full, the oldest places go first", [1.0, 50.0, 1.0], _settings.value("finer_room"), func(v: float) -> String: return Words.say("%d GB", roundi(v)), func(v: float) -> void: _settings.store("finer_room", v))
	var line := Look.line(14)
	_finer_size = Look.label("")
	line.add_child(_finer_size)
	_finer_delete = Look.button(line, "Delete", _ask_to_delete, "trash-2")
	_row("Finer images on this computer", "They also show without internet", line)
	line = Look.line(14)
	line.add_child(Look.label(LandPart.size_words(menu.shelf.taken())))
	if menu.shelf.own != "":
		Look.button(line, "Folder", _choose_folder, "folder-open")
	_row("Downloaded scenery", "There is more on the map where you start", line)
	_tell_finer()


func _tell_finer() -> void:
	var finer := menu.finer
	var bytes := finer.bytes()
	_finer_size.text = LandPart.size_words(bytes)
	_finer_delete.disabled = bytes == 0
	_finer_says.text = finer.says()


func _ask_to_delete() -> void:
	menu.ask("Delete the finer images?", Words.say("This frees %s. They come again when you fly there.", LandPart.size_words(menu.finer.bytes())), "Keep them", "Delete", menu.finer.clear, "trash-2")


func _choose_folder() -> void:
	var ask := FileDialog.new()
	ask.file_mode = FileDialog.FILE_MODE_OPEN_DIR
	ask.access = FileDialog.ACCESS_FILESYSTEM
	ask.use_native_dialog = true
	ask.title = Words.say("Where to keep downloaded scenery")
	ask.current_dir = menu.shelf.own
	ask.dir_selected.connect(keep_in)
	ask.visibility_changed.connect(func() -> void:
		if not ask.visible:
			ask.queue_free())
	add_child(ask)
	ask.popup_centered_ratio(0.7)


## Downloads and finer images go into this folder from now on. Squares in the old one stay, and stay known.
func keep_in(folder: String) -> void:
	if folder == menu.shelf.own:
		return
	if not DirAccess.dir_exists_absolute(folder) or DirAccess.open(folder) == null:
		menu.tell("Folder", FinerImages.UNUSABLE)
		return
	var wanted := menu.fetcher.names()
	menu.fetcher.give_up()
	menu.settings.store("land", folder)
	menu.shelf.use(LandPart.folders(menu.settings))
	menu.shelf.read()
	menu.fetcher.keep(menu.catalogue.wanted(wanted, menu.shelf))
	menu.land_changed.emit()
	menu.refresh()


static func _say_shadow(at: float) -> String:
	var metres := SHADOWS[int(at)]
	return Words.say("none", [], "shadows") if metres == 0.0 else "%d m" % metres if metres < 1000.0 else "%d km" % (metres / 1000.0)


func _view() -> void:
	_switch("VR headset", "The game starts again", "headset")
	_choice("Instruments", "", "dials", [["Drawn cockpit", "cockpit"], ["Large, at the bottom", "bottom"], ["Large, at the top", "top"]], "The large ones are for a real cockpit without its own")
	_switch("Flight computer in a window of its own", "For a second screen, or in a real cockpit. F11 fills the screen with it", "apart")
	_devices()
	_slider("Screen", "", [15.0, 120.0, 1.0], _settings.value("screen"), func(v: float) -> String: return Words.say("%d inches", v), func(v: float) -> void: _settings.store("screen", v))
	_slider("From your eyes to the screen", "", [0.3, 5.0, 0.1], _settings.value("distance"), func(v: float) -> String: return Words.say("%.1f m", v), func(v: float) -> void: _settings.store("distance", v))
	_tall = _slider("Height of the view", "Also with the mouse wheel in flight", [15.0, 85.0, 1.0], _settings.value("view"), func(v: float) -> String: return "%d°" % roundi(v), func(v: float) -> void: _settings.store("view", v))
	_life = Look.soft_text("")
	var space := Look.around(0, 13)
	space.add_child(_life)
	_rows.add_child(Look.rule())
	_rows.add_child(space)
	_follow("view")


## The switch, and what to choose on the device.
func _devices() -> void:
	_switch("Real flight computers hear the flight", "A phone or tablet with XCSoar in the same network", "send")
	_connect = Look.soft_text("", Look.SMALL)
	_below(_connect)
	_follow("send")


## What must be chosen on a real flight computer, if one may hear the flight.
static func how_to_connect() -> String:
	var there := FlightComputer.addresses()
	# Not as numbers, whose points become commas in other languages.
	return Words.say("On the device, choose under Devices: TCP client, address %s, port %d, Condor Soaring Simulator 3.") % [
		"?" if there.is_empty() else " / ".join(there.slice(0, 2)), FlightComputer.PORT]


func _flying() -> void:
	_switch("Pedals by themselves", "They coordinate turns", "automatic_pedals")
	_switch("Flaps by themselves", "They follow the speed", "automatic_flaps")
	_bar("Speed of the mouse", "", "mouse", [0.3, 3.0, 0.1])
	_choice("Detail of the air", "Finer air shows smaller thermals, and takes longer to prepare", "detail", Weather.DETAILS.keys().map(func(words: String) -> Array: return [words, Weather.DETAILS[words]]))
	_switch("Prepare the air early", "That of your last flight, behind the first page", "prepare")
	_switch("Figures", "Speed, climb and height, at the top left", "numbers")
	_switch("First keys", "Until you have used each of them", "help")
	_switch("Stick and pedals in the corner", "How far they are moved", "display")
	_switch("Show the wind", "Red air rises, blue air sinks", "wind")
	_switch("Keep each flight", "To see it again", "keep_flights")


func _launcher() -> void:
	var box := CheckBox.new()
	box.button_pressed = Launcher.is_there()
	box.toggled.connect(func(on: bool) -> void:
		if not (Launcher.add() if on else Launcher.remove()):
			menu.tell(Words.say("Not possible"), Words.say("The game cannot change %s", Launcher.file))
		box.set_pressed_no_signal(Launcher.is_there()))
	_row("Among your applications", "PicSim is in their list, with its icon", box)


## A row: what it is, some words about it, and what changes it.
func _row(words: String, more: String, changes: Control) -> void:
	if _rows.get_child_count() > 0:
		_rows.add_child(Look.rule())
	var line := Look.line(16)
	line.custom_minimum_size.y = 57
	_rows.add_child(line)
	var both := Look.column(-1)
	both.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	both.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(both)
	both.add_child(Look.label(words, Look.STRONG_WORDS))
	if more != "":
		both.add_child(Look.soft_text(more, Look.SMALL))
	if changes.get_parent() == null:
		line.add_child(changes)
	changes.size_flags_vertical = Control.SIZE_SHRINK_CENTER


func _switch(words: String, more: String, key: String) -> void:
	var box := CheckBox.new()
	box.button_pressed = _settings.value(key)
	box.toggled.connect(func(on: bool) -> void: _settings.store(key, on))
	_row(words, more, box)


func _choice(words: String, more: String, key: String, options: Array, below := "") -> void:
	var made := Choices.new()
	made.offer(options, _settings.value(key), func(value: Variant) -> void: _settings.store(key, value))
	_row(words, more, made)
	if below != "":
		_below(Look.soft_text(below, Look.SMALL))


## More words, across the whole row above.
func _below(words: Label) -> void:
	var space := MarginContainer.new()
	space.add_theme_constant_override("margin_bottom", 10)
	space.add_child(words)
	_rows.add_child(space)


func _slider(words: String, more: String, limits: Array, value: float, shown: Callable, action: Callable) -> HSlider:
	var side := Look.line(14)
	side.custom_minimum_size.x = 290
	var bar := Look.slider_in(side, limits, value, shown, action)
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.get_meta("label").horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	bar.get_meta("label").custom_minimum_size.x = 82
	_row(words, more, side)
	return bar


func _bar(words: String, more: String, key: String, limits: Array) -> void:
	_slider(words, more, limits, _settings.value(key), func(v: float) -> String: return "%d %%" % roundi(v * 100), func(v: float) -> void: _settings.store(key, v))


func _process(delta: float) -> void:
	_until_next -= delta
	if _until_next > 0.0 or not is_visible_in_tree():
		return
	_until_next = 0.5
	if _rate:
		_rate.text = Words.say("%d pictures per second now", Engine.get_frames_per_second())
	if _finer_size:
		_tell_finer()


func _follow(key: String) -> void:
	if is_instance_valid(_connect):
		_connect.get_parent_control().visible = _settings.value("send")
		_connect.text = how_to_connect()
	if key == "view" and _tall:
		_tall.value = _settings.value("view")
	if _life and key in ["screen", "distance", "view", "language"]:
		_life.text = _against_life(_settings)
	for level: String in _levels:
		_levels[level].chosen = QUALITY[level].keys().all(func(k: String) -> bool: return is_equal_approx(float(_settings.value(k)), float(QUALITY[level][k])))
	if key == "language":
		for bar: HSlider in _rows.find_children("*", "HSlider", true, false):
			bar.get_meta("label").text = bar.get_meta("shown").call(bar.value)


## How large things look on this screen compared with life.
static func _against_life(settings: Settings) -> String:
	const INCH := 0.0254
	# Screens are 16 wide for 9 high.
	var half: float = settings.value("screen") * INCH * 9.0 / sqrt(16.0 * 16.0 + 9.0 * 9.0) / 2.0
	var there := half / float(settings.value("distance"))
	var smaller := tan(deg_to_rad(settings.value("view")) / 2.0) / there
	if absf(smaller - 1.0) < 0.05:
		return Words.say("Everything looks as large as in life")
	if smaller < 1.0:
		return Words.say("Everything looks %.1f times larger than in life", 1.0 / smaller)
	return Words.say("Everything looks %.1f times smaller than in life; life size would be %d°", [smaller, roundi(2.0 * rad_to_deg(atan(there)))])
