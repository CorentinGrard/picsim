class_name ComputerApart
extends Window
## The flight computer in a window of its own, for a second screen, or for the board of a real cockpit.
##
## It stays open from one flight to the next, so that it stays where the player has put it.

## The key that fills the screen with it, or no longer.
const FILLS := KEY_F11
const USUAL := Vector2i(800, 480)

var _computer: FlightComputer
var _settings: Settings
var _glass: ComputerGlass
var _words := Look.soft_text("It shows something in flight, if the panel has a flight computer.")
var _middle := CenterContainer.new()
## Its size when it does not fill the screen.
var _small := USUAL


func _init(computer: FlightComputer, settings: Settings) -> void:
	_computer = computer
	_settings = settings
	visible = false
	force_native = true
	title = "XCSoar"
	min_size = Vector2i(240, 144)
	size = USUAL
	theme = Look.theme()
	var behind := ColorRect.new()
	behind.color = Color.BLACK
	behind.set_anchors_preset(Control.PRESET_FULL_RECT)
	behind.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(behind)
	_middle.set_anchors_preset(Control.PRESET_FULL_RECT)
	_middle.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_middle)
	_glass = ComputerGlass.new(computer)
	# The window is its case.
	_glass.add_theme_stylebox_override("panel", StyleBoxEmpty.new())
	_middle.add_child(_glass)
	_words.custom_minimum_size.x = 220
	_words.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_middle.add_child(_words)
	close_requested.connect(func() -> void: _settings.store("apart", false))
	window_input.connect(_hear)


func open() -> void:
	var kept: Array = _settings.value("apart_at")
	var there := Rect2i(kept[0], kept[1], kept[2], kept[3]) if kept.size() == 4 and kept.all(Settings.is_number) else Rect2i()
	if there.size.x >= min_size.x and there.size.y >= min_size.y:
		size = there.size
	var seen := range(DisplayServer.get_screen_count()).any(
		func(screen: int) -> bool: return DisplayServer.screen_get_usable_rect(screen).grow(-40).intersects(there))
	# On Wayland, no program knows where its windows are.
	if seen and DisplayServer.get_name() != "Wayland":
		initial_position = Window.WINDOW_INITIAL_POSITION_ABSOLUTE
		position = there.position
	else:
		initial_position = Window.WINDOW_INITIAL_POSITION_CENTER_OTHER_SCREEN
	show()
	if _settings.value("apart_fills"):
		_fill(true)
	# Otherwise the game would wait for this screen as well as for its own.
	DisplayServer.window_set_vsync_mode(Settings.without_waiting(), get_window_id())
	# The keys belong to the glider.
	get_tree().root.grab_focus()


func _fill(whole: bool) -> void:
	if whole:
		_small = size
	mode = Window.MODE_FULLSCREEN if whole else Window.MODE_WINDOWED
	if not whole:
		# Not every system remembers it.
		size = _small


func _notification(what: int) -> void:
	if what == NOTIFICATION_EXIT_TREE and visible and mode != Window.MODE_MINIMIZED:
		# Where it fills the screen, only which one it is.
		var there := size if mode == Window.MODE_WINDOWED else _small
		_settings.store("apart_at", [position.x, position.y, there.x, there.y])
		_settings.store("apart_fills", mode == Window.MODE_FULLSCREEN)


## So many pixels high is its picture.
func tall() -> float:
	var shape: Vector2 = FlightComputer.SCREENS[_computer.fitted.screen].size if _computer.fitted else Vector2(5, 3)
	return minf(size.y, size.x / shape.aspect())


func _process(_delta: float) -> void:
	var is_there := not _computer.fitted.is_empty()
	_glass.visible = is_there
	_words.visible = not is_there
	if is_there:
		_glass.update(tall())


## Keys do here what they do in the game, although this window may have them after a touch.
func _hear(event: InputEvent) -> void:
	var key := event as InputEventKey
	if key == null or is_embedded():
		return
	if key.keycode == FILLS:
		if key.pressed and not key.echo:
			_fill(mode != Window.MODE_FULLSCREEN)
	else:
		get_tree().root.push_input(key)
	set_input_as_handled()
