class_name ComputerWindow
extends CanvasLayer
## The flight computer, shown larger in a corner of the picture, where the mouse is a finger.

## Between its glass and the edge of its case, and from there to the edges of the picture.
const CASE := 12.0
const BESIDE := 36.0

signal closed

var _computer: FlightComputer
var _root := Control.new()
var _case := PanelContainer.new()
var _glass := TextureRect.new()
var _off := Look.soft("")
var _column := VBoxContainer.new()


func build(computer: FlightComputer, theme: Theme) -> void:
	_computer = computer
	layer = 1
	visible = false
	_root.theme = theme
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)
	_column.add_theme_constant_override("separation", 12)
	_column.alignment = BoxContainer.ALIGNMENT_END
	_column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_root.add_child(_column)
	_column.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT, Control.PRESET_MODE_MINSIZE, int(BESIDE))
	_column.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	_column.grow_vertical = Control.GROW_DIRECTION_BEGIN
	var back := Look.button(_column, "Back in the cockpit", func() -> void: closed.emit(), "", false, KeyHelp.letter(KEY_N))
	back.size_flags_horizontal = Control.SIZE_SHRINK_END
	back.focus_mode = Control.FOCUS_NONE
	back.theme_type_variation = Look.GLASS_BUTTON
	var look := Look.box(Color(Look.DARK, 1.0), Look.CORNER, CASE, CASE)
	_case.add_theme_stylebox_override("panel", look)
	_case.size_flags_horizontal = Control.SIZE_SHRINK_END
	_column.add_child(_case)
	_glass.texture = FlightComputer.picture
	_glass.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_glass.stretch_mode = TextureRect.STRETCH_SCALE
	_glass.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	_glass.gui_input.connect(_touch)
	_case.add_child(_glass)
	_off.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_off.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_off.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_off.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_case.add_child(_off)


func open() -> void:
	visible = true
	update()


func close() -> void:
	if _computer.is_touched():
		_computer.touch(Vector2.ZERO, false)
	visible = false


## Follows the size of the window, and says why there is no picture.
func update() -> void:
	if not visible or _computer.fitted.is_empty():
		return
	var kind: Dictionary = FlightComputer.SCREENS[_computer.fitted.screen]
	var room := _root.get_viewport_rect().size
	var tall: float = minf(room.y * kind.fills, room.y - 2.0 * BESIDE - 70.0)
	var wanted := Vector2(tall * kind.size.x / kind.size.y, tall)
	if not _glass.custom_minimum_size.is_equal_approx(wanted):
		_glass.custom_minimum_size = wanted
		_column.reset_size()
	_glass.modulate = Color.WHITE if _computer.runs() else Color.BLACK
	_off.visible = not _computer.runs()
	_off.text = Words.say("The flight computer starts") if FlightComputer.program() != "" else Words.say("This version of the game comes without XCSoar.")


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
