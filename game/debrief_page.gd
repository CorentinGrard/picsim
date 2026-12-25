class_name DebriefPage
extends VBoxContainer
## What the instructor says after a lesson.

signal again
signal next
signal watched
signal resumed
signal left

const GOOD := Color(0.45, 0.85, 0.45)
const BAD := Color(1.0, 0.62, 0.25)

var _title := Label.new()
var _said := Label.new()
var _marks := GridContainer.new()
var _next: Button
var _fly_on: Button
## The lesson's title, and what the simulation said about it, to say it again in another language.
var _shown := []


func build() -> Control:
	add_theme_constant_override("separation", 14)
	_title.add_theme_font_size_override("font_size", 28)
	add_child(_title)
	_said.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_said.custom_minimum_size.x = 1000
	add_child(_said)
	_marks.columns = 3
	_marks.add_theme_constant_override("h_separation", 22)
	_marks.add_theme_constant_override("v_separation", 12)
	add_child(Menu._scrolled(_marks))
	var buttons := HBoxContainer.new()
	buttons.add_theme_constant_override("separation", 12)
	add_child(buttons)
	_next = Menu._button(buttons, "Next lesson", func() -> void: next.emit(), true)
	Menu._button(buttons, "The same lesson again", func() -> void: again.emit(), true)
	Menu._button(buttons, "Watch this flight", func() -> void: watched.emit())
	_fly_on = Menu._button(buttons, "Fly on", func() -> void: resumed.emit())
	Menu._button(buttons, "Main menu", func() -> void: left.emit())
	return self


## `lesson` is what `GliderFlight.lesson` says at the end. `goes_on` tells whether the glider still flies.
func tell(title: String, lesson: Dictionary, is_last: bool, goes_on: bool) -> void:
	_shown = [title, lesson]
	_next.visible = lesson.state == "passed" and not is_last
	_fly_on.visible = goes_on
	_say()


## The number of good marks.
static func good(lesson: Dictionary) -> int:
	return lesson.marks.filter(func(m: Dictionary) -> bool: return m.good).size()


func _say() -> void:
	var lesson: Dictionary = _shown[1]
	_title.text = Words.say(_shown[0])
	if lesson.state == "failed":
		_said.text = Words.say(lesson.why) + " " + Words.say("Try it again.")
	elif good(lesson) == lesson.marks.size():
		_said.text = Words.say("Very well done!")
	else:
		_said.text = Words.say("Passed. %d of %d were good. Here is what to work on.", [good(lesson), lesson.marks.size()])
	_marks.get_parent().visible = not lesson.marks.is_empty()
	for old in _marks.get_children():
		old.queue_free()
	for mark: Dictionary in lesson.marks:
		_cell(Words.say(mark.what), 210.0, GOOD if mark.good else BAD)
		_cell(Words.say(mark.found[0], Array(mark.found[1])), 330.0)
		_cell(Words.say(mark.advice) if mark.advice != "" else Words.say("Good"), 0.0).modulate.a = 1.0 if mark.advice != "" else 0.6


func _cell(words: String, width: float, color := Color.WHITE) -> Label:
	var label := Label.new()
	label.text = words
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.custom_minimum_size.x = width
	label.modulate = color
	label.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	if width == 0.0:
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_marks.add_child(label)
	return label


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and not _shown.is_empty():
		_say()
