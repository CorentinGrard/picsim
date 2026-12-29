class_name Card
extends MarginContainer
## A large button that holds a picture and words. The mouse and the keyboard work it like any other button.

signal pressed
## The player chose it once more, with Enter or two clicks: they want it.
signal taken

var button := Button.new()
## White around it.
var chosen := false:
	set(value):
		chosen = value
		button.theme_type_variation = Look.CHOSEN_CARD if value else Look.CARD
var _by_key := false


func _init(inside: Control = null) -> void:
	button.theme_type_variation = Look.CARD
	button.gui_input.connect(_look_twice)
	button.pressed.connect(func() -> void:
		if chosen and _by_key:
			_by_key = false
			taken.emit()
		else:
			pressed.emit())
	add_child(button)
	if inside:
		hold(inside)


## Puts something in it. The mouse goes through to the button.
func hold(inside: Control) -> void:
	add_child(inside)
	let_through(inside)


static func let_through(inside: Control) -> void:
	inside.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for piece: Control in inside.find_children("*", "Control", true, false):
		piece.mouse_filter = Control.MOUSE_FILTER_IGNORE


func _look_twice(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.double_click and event.button_index == MOUSE_BUTTON_LEFT:
		taken.emit()
	elif event is InputEventKey or event is InputEventJoypadButton:
		_by_key = event.is_action("ui_accept")
	elif event is InputEventMouseButton:
		_by_key = false
