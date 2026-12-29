class_name ComputerGlass
extends PanelContainer
## The flight computer on its own, over the picture or in the menu, where the mouse is a finger.

## Between its glass and the edge of its case, pixels.
const CASE := 12.0

var _computer: FlightComputer
var _glass := TextureRect.new()
var _off := Look.soft("")


func _init(computer: FlightComputer) -> void:
	_computer = computer
	add_theme_stylebox_override("panel", Look.box(Color(Look.DARK, 1.0), Look.CORNER, CASE, CASE))
	_glass.texture = FlightComputer.picture
	_glass.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_glass.stretch_mode = TextureRect.STRETCH_SCALE
	_glass.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	_glass.gui_input.connect(_touch)
	add_child(_glass)
	_off.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_off.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_off.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_off.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_off)


## Makes its glass so many pixels `tall`, and says why there is no picture. Returns whether its size has changed.
func update(tall: float) -> bool:
	if _computer.fitted.is_empty():
		return false
	var runs := _computer.runs()
	_glass.modulate = Color.WHITE if runs else Color.BLACK
	_off.visible = not runs
	_off.text = Words.say("The flight computer starts") if FlightComputer.program() != "" else Words.say("This version of the game comes without XCSoar.")
	var shape: Vector2 = FlightComputer.SCREENS[_computer.fitted.screen].size
	var wanted := Vector2(tall * shape.aspect(), tall)
	if _glass.custom_minimum_size.is_equal_approx(wanted):
		return false
	_glass.custom_minimum_size = wanted
	return true


## Lifts the finger, before nobody sees it any more.
func let_go() -> void:
	if _computer.is_touched():
		_computer.touch(Vector2.ZERO, false)


func _touch(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		match event.button_index:
			MOUSE_BUTTON_LEFT: _computer.touch(event.position / _glass.size, event.pressed)
			MOUSE_BUTTON_WHEEL_UP when event.pressed: _computer.press(KEY_I)
			MOUSE_BUTTON_WHEEL_DOWN when event.pressed: _computer.press(KEY_O)
			_: return
	elif event is InputEventMouseMotion and _computer.is_touched():
		_computer.touch(event.position / _glass.size, true)
	else:
		return
	_glass.accept_event()
