class_name SettingsPage
extends VBoxContainer
## Lets the player change `Settings`. Everything applies at once.

var _settings: Settings
## Says how large things look, and sets the height of the view.
var _life := Label.new()
var _tall: Range


func build(settings: Settings) -> SettingsPage:
	_settings = settings
	add_theme_constant_override("separation", 9)
	var percent := func(v: float) -> String: return "%d%%" % roundi(v * 100)
	var tick := func(words: String, key: String) -> void:
		var box := CheckBox.new()
		box.button_pressed = settings.value(key)
		box.toggled.connect(func(on: bool) -> void: settings.store(key, on))
		Menu.row(self, words, 340).add_child(box)
	var choice := func(words: String, key: String, options: Array) -> void:
		var button := OptionButton.new()
		for option: Array in options:
			button.add_item(option[0])
			button.set_item_metadata(-1, option[1])
			var now: Variant = settings.value(key)
			if now == option[1] or (now is float and is_equal_approx(option[1], now)):
				button.select(button.item_count - 1)
		button.item_selected.connect(func(i: int) -> void: settings.store(key, button.get_item_metadata(i)))
		Menu.row(self, words, 340).add_child(button)
	var bar := func(words: String, key: String, limits: Array) -> void:
		Menu.slider(self, words, limits, settings.value(key), percent, func(v: float) -> void: settings.store(key, v), 340.0)

	var languages := [["As the computer", ""]]
	for code: String in Words.LANGUAGES:
		languages.append([Words.LANGUAGES[code], code])
	choice.call("Language", "language", languages)
	_title("Picture")
	tick.call("Full screen", "fullscreen")
	tick.call("Wait for the screen (no tearing)", "vsync")
	choice.call("Smooth edges", "msaa", [["Off", 0], ["Twice", 1], ["Four times", 2]])
	choice.call("Ground close up", "ground", [["As photographed", 0], ["Detailed", 1], ["With blades of grass", 2]])
	choice.call("Shadows up to", "shadows", [["Of the glider only", 0.0], ["250 m", 250.0], ["500 m", 500.0], ["1 km", 1000.0], ["2 km", 2000.0]])
	choice.call("Trees up to", "trees", [["1 km", 1000.0], ["2 km", 2000.0], ["3 km", 3000.0], ["4 km", 4000.0]])
	choice.call("Clouds", "clouds", [["Coarse", 0.33], ["Medium", 0.5], ["Fine", 0.75], ["Very fine", 1.0]])
	bar.call("Sharpness of the landscape", "render_scale", [0.5, 1.5, 0.05])
	bar.call("Size of words", "interface", [0.7, 2.0, 0.05])
	tick.call("Show the wind", "wind")
	_title("View from the cockpit")
	tick.call("VR headset (starts the game again)", "headset")
	choice.call("Instruments", "dials", [["In the drawn cockpit", "cockpit"], ["Large, at the bottom, for a real cockpit", "bottom"], ["Large, at the top, for a real cockpit", "top"]])
	Menu.slider(self, "Screen", [15.0, 120.0, 1.0], settings.value("screen"),
		func(v: float) -> String: return Words.say("%d inches", v), func(v: float) -> void: settings.store("screen", v), 340.0)
	Menu.slider(self, "From your eyes to the screen", [0.3, 5.0, 0.1], settings.value("distance"),
		func(v: float) -> String: return Words.say("%.1f m", v), func(v: float) -> void: settings.store("distance", v), 340.0)
	_tall = Menu.slider(self, "Height of the view (mouse wheel)", [15.0, 85.0, 1.0], settings.value("view"),
		func(v: float) -> String: return "%d°" % roundi(v), func(v: float) -> void: settings.store("view", v), 340.0)
	Menu.row(self, "", 340).add_child(_life)
	# Not a function made here: it would hold the settings, which would hold it, and neither would ever be freed.
	settings.changed.connect(_follow)
	_follow("view")
	_title("Sound")
	bar.call("Volume", "volume", [0.0, 1.0, 0.05])
	tick.call("Variometer beeps", "vario_sound")
	_title("Flying")
	tick.call("Pedals coordinate turns by themselves", "automatic_pedals")
	tick.call("Flaps follow the speed by themselves", "automatic_flaps")
	bar.call("Speed of the mouse", "mouse", [0.3, 3.0, 0.1])
	tick.call("Numbers in the corner", "numbers")
	tick.call("Keys on the screen", "help")
	tick.call("Keep each flight, to see it again", "keep_flights")
	return self


func _follow(key: String) -> void:
	if key == "view":
		_tall.value = _settings.value("view")
	if key in ["screen", "distance", "view", "language"]:
		_life.text = _against_life(_settings)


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


func _title(words: String) -> void:
	var label := Menu._label(words, 19)
	label.add_theme_color_override("font_color", Menu.ACCENT)
	add_child(label)
