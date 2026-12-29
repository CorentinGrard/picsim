class_name Question
extends ColorRect
## Something that must be read or answered before anything else.

signal closed

var _back: Button


## `yes` is what to do, and `no` what the answer that changes nothing says. Without `yes`, there is nothing to decide.
func _init(title: String, words: String, no: String, yes := "", action := Callable(), sign_beside := "") -> void:
	color = Color(0.04, 0.055, 0.063, 0.62)
	set_anchors_preset(Control.PRESET_FULL_RECT)
	var middle := CenterContainer.new()
	middle.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(middle)
	var frame := PanelContainer.new()
	frame.add_theme_stylebox_override("panel", Look.box(Look.QUESTION, Look.CORNER))
	frame.custom_minimum_size.x = 580
	middle.add_child(frame)
	var rows := Look.rows(frame, 32, 14)
	var above := Look.label(title, Look.HEADING)
	above.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	rows.add_child(above)
	rows.add_child(Look.soft_text(words))
	rows.add_child(Look.gap(8))
	var line := Look.line(14)
	rows.add_child(line)
	line.add_child(Look.spring())
	_back = Look.button(line, no, close, "", false, "Esc")
	if yes == "":
		_back.theme_type_variation = Look.NEXT_BUTTON
	else:
		var answer := Look.button(line, yes, func() -> void:
			close()
			action.call(), sign_beside)
		answer.theme_type_variation = Look.DANGER_BUTTON


## The answer that changes nothing comes first.
func _ready() -> void:
	_back.grab_focus()


func close() -> void:
	if is_queued_for_deletion():
		return
	visible = false
	queue_free()
	closed.emit()
