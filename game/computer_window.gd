class_name ComputerWindow
extends CanvasLayer
## The flight computer, shown larger in a corner of the picture.

## Between its case and the edges of the picture.
const BESIDE := 36.0

signal closed

var _computer: FlightComputer
var _root := Control.new()
var _glass: ComputerGlass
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
	_glass = ComputerGlass.new(computer)
	_glass.size_flags_horizontal = Control.SIZE_SHRINK_END
	_column.add_child(_glass)


func open() -> void:
	visible = true
	update()


func close() -> void:
	_glass.let_go()
	visible = false


## Follows the size of the window. Call it in every frame.
func update() -> void:
	if not visible or _computer.fitted.is_empty():
		return
	var high := _root.get_viewport_rect().size.y
	if _glass.update(minf(high * FlightComputer.SCREENS[_computer.fitted.screen].fills, high - 2.0 * BESIDE - 70.0)):
		_column.reset_size()
