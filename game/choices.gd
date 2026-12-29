class_name Choices
extends PanelContainer
## One of a few choices, side by side. The chosen one is white.

var now: Variant
var _buttons: Array[Button] = []
var _values := []


## `options` hold words and a value each. `action` gets the value.
func offer(options: Array, value: Variant, action: Callable) -> void:
	add_theme_stylebox_override("panel", Look.box(Look.LIFT, Look.ROUND, 4.0, 4.0))
	size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var side := Look.line(2)
	add_child(side)
	for option: Array in options:
		var made := Look.button(side, option[0], func() -> void:
			choose(option[1])
			action.call(option[1]))
		made.custom_minimum_size.y = 34
		_buttons.append(made)
		_values.append(option[1])
	choose(value)


## Other words for the same choices.
func reword(words: Array) -> void:
	for i in _buttons.size():
		_buttons[i].text = words[i]


func choose(value: Variant) -> void:
	now = value
	for i in _buttons.size():
		var same: bool = is_equal_approx(_values[i], value) if value is float and _values[i] is float else typeof(_values[i]) == typeof(value) and _values[i] == value
		_buttons[i].theme_type_variation = &"ChosenChoice" if same else &"Choice"
