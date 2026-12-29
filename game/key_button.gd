class_name KeyButton
extends Button
## A button that can show, beside its words, the key that does the same.

const BESIDE := 8.0

## In English, as `Words.say` finds it.
var key := "":
	set(value):
		key = value
		_fit()
## Its icon and its words stand together in the middle of it, however wide it is.
var centred := false:
	set(value):
		centred = value
		resized.connect(_fit)
		_fit()
var _fitting := false


func _notification(what: int) -> void:
	if what in [NOTIFICATION_TRANSLATION_CHANGED, NOTIFICATION_THEME_CHANGED, NOTIFICATION_ENTER_TREE]:
		_fit()


## Leaves room for the key.
func _fit() -> void:
	if key == "" and not centred or _fitting or not is_inside_tree():
		return
	# Each change below tells this button that its look has changed.
	_fitting = true
	alignment = HORIZONTAL_ALIGNMENT_LEFT
	for state: String in ["normal", "hover", "pressed", "hover_pressed", "disabled"]:
		remove_theme_stylebox_override(state)
		var filled: StyleBox = get_theme_stylebox(state).duplicate()
		if centred:
			var inside := get_theme_font("font").get_string_size(atr(text), HORIZONTAL_ALIGNMENT_LEFT, -1, get_theme_font_size("font_size")).x
			filled.content_margin_left = maxf((size.x - inside - Look.ICON - get_theme_constant("h_separation")) / 2.0, filled.content_margin_left)
		if key != "":
			filled.content_margin_right += _cap().x + 12.0
		add_theme_stylebox_override(state, filled)
	_fitting = false
	queue_redraw()


func _cap() -> Vector2:
	return KeyCap.size_of(Words.say(key, [], "key"))


func _draw() -> void:
	if key == "":
		return
	var cap := _cap()
	var color := get_theme_color("font_color")
	KeyCap.draw_on(self, Vector2(size.x - cap.x - get_theme_stylebox("focus").content_margin_right - BESIDE - 6.0, (size.y - cap.y) / 2.0), Words.say(key, [], "key"), Color(color, 0.72 * color.a))
