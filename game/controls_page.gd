class_name ControlsPage
extends VBoxContainer
## Assigns the real stick, pedals, levers and buttons, and shows what each one does now.

## The colours of real handles, for the bars that show where each control is. The others are white.
const COLOURS := {airbrakes = Look.BLUE, trim = Look.GREEN}

var rig: Rig
var _list := VBoxContainer.new()
var _devices := Label.new()
## Per control: `shown` (what it is given to), `travel` or `lamp`, and the buttons `reverse`, `clear` and `assign`.
var _rows := {}
var _guide := VBoxContainer.new()
var _count := Label.new()
var _ask := Label.new()
var _more := Label.new()
var _held := ProgressBar.new()
var _skip: Button
var _start: Button


func build(new_rig: Rig, settings: Settings) -> ControlsPage:
	rig = new_rig
	_list.add_theme_constant_override("separation", 8)
	add_child(_list)
	_devices.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_list.add_child(_devices)
	_start = Look.button(_list, "Set up stick, pedals and airbrakes", func() -> void: rig.ask(Rig.USUAL), "gamepad-2", true)
	for control: String in Rig.AXES:
		_add_row(control, Rig.AXES[control].name)
	Look.slider(_list, "Slack in the middle", [0.0, 0.15, 0.01], settings.value("slack"),
		func(v: float) -> String: return "%d%%" % roundi(v * 100), func(v: float) -> void: settings.store("slack", v), 230.0)
	_list.add_child(Look.label("Buttons", Look.PART))
	for control: String in Rig.BUTTONS:
		_add_row(control, Rig.BUTTONS[control].name)
	_build_guide()
	rig.changed.connect(refresh)
	visibility_changed.connect(func() -> void:
		if not is_visible_in_tree():
			rig.stop_asking())
	refresh()
	return self


func _add_row(control: String, words: String) -> void:
	var line := Look.row(_list, words, 230)
	var row := {}
	if Rig.AXES.has(control):
		row.travel = Travel.new()
		row.travel.lever = Rig.AXES[control].has("lever")
		row.travel.colour = COLOURS.get(control, Look.INK)
		line.add_child(row.travel)
	else:
		row.lamp = Travel.new()
		row.lamp.lever = true
		row.lamp.custom_minimum_size.x = 22
		line.add_child(row.lamp)
	row.shown = Label.new()
	row.shown.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.shown.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	line.add_child(row.shown)
	row.reverse = _small(line, "Reverse", func() -> void: rig.reverse(control))
	row.clear = _small(line, "Clear", func() -> void: rig.clear(control))
	var only: Array[String] = [control]
	row.assign = _small(line, "Assign", func() -> void: rig.ask(only))
	_rows[control] = row


static func _small(line: Control, words: String, action: Callable) -> Button:
	var button := Look.button(line, words, action)
	button.theme_type_variation = Look.SMALL_BUTTON
	button.custom_minimum_size = Vector2(90, 36)
	return button


## Large, to be read from the seat of a cockpit.
func _build_guide() -> void:
	_guide.add_theme_constant_override("separation", 22)
	_guide.custom_minimum_size.y = 420
	_guide.alignment = BoxContainer.ALIGNMENT_CENTER
	add_child(_guide)
	# Larger than any title: from the seat of a cockpit, the screen is far away.
	_ask.theme_type_variation = Look.TITLE
	_ask.add_theme_font_size_override("font_size", 56)
	_more.add_theme_font_size_override("font_size", 24)
	_count.theme_type_variation = Look.HEADING
	_count.modulate = Look.SOFT
	for label: Label in [_count, _ask, _more]:
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_guide.add_child(label)
	_held.show_percentage = false
	_held.max_value = 1.0
	_held.step = 0.0
	_held.custom_minimum_size = Vector2(420, 16)
	_held.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	_guide.add_child(_held)
	var line := HBoxContainer.new()
	line.alignment = BoxContainer.ALIGNMENT_CENTER
	line.add_theme_constant_override("separation", 16)
	_guide.add_child(line)
	_skip = Look.button(line, "I don't have this one", func() -> void: rig.guide.skip())
	Look.button(line, "Cancel", rig.stop_asking)


## Goes back to the list if something was being assigned.
func cancel() -> bool:
	if rig.guide == null:
		return false
	rig.stop_asking()
	return true


func refresh() -> void:
	var names := rig.device_names()
	_start.disabled = names.is_empty()
	_guide.visible = rig.guide != null
	if _list.visible == _guide.visible:
		_list.visible = not _guide.visible
		if _list.is_visible_in_tree() and not _start.disabled:
			_start.grab_focus()
	if names.is_empty():
		_devices.text = Words.say("Nothing is plugged in. A joystick, pedals or levers appear here as soon as they are.")
	else:
		_devices.text = Words.say("Plugged in: %s", ", ".join(names))
	for control: String in _rows:
		var row: Dictionary = _rows[control]
		var given := rig.is_assigned(control)
		row.shown.text = rig.describe(control) if given else Words.say("not assigned")
		row.shown.modulate = Look.FAINT if not given else Look.INK if rig.has(control) else Look.RED
		row.reverse.visible = given and row.has("travel")
		row.clear.visible = given
		row.assign.disabled = names.is_empty()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and rig:
		refresh()


func _process(_delta: float) -> void:
	if not is_visible_in_tree():
		return
	if rig.guide:
		var step := rig.guide.progress()
		var is_button := Rig.BUTTONS.has(rig.guide.control())
		_count.text = Words.say("%d of %d", step)
		_count.visible = step[1] > 1
		_ask.text = rig.guide.words()
		_more.text = "Press the button for it" if is_button else "Hold it there until the bar is full"
		_held.value = rig.guide.held
		_held.modulate.a = 0.0 if is_button else 1.0
		_skip.visible = rig.guide.control() != "" and not is_button
		return
	for control: String in _rows:
		var row: Dictionary = _rows[control]
		if row.has("travel"):
			row.travel.show_place(rig.read(control), rig.is_heard(control))
		else:
			row.lamp.show_place(float(rig.is_pressed(control)), rig.has(control))


## A bar that shows where a control is.
class Travel:
	extends Control

	## From one end, rather than from the middle.
	var lever := false
	var colour := Look.INK
	var _place := 0.0
	var _known := false

	func _init() -> void:
		custom_minimum_size = Vector2(170, 14)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER

	func show_place(place: float, known: bool) -> void:
		if place != _place or known != _known:
			_place = place
			_known = known
			queue_redraw()

	func _draw() -> void:
		draw_style_box(Look.box(Look.EMPTY if _known else Look.LIFT, 6), Rect2(Vector2.ZERO, size))
		var from := 0.0 if lever else size.x / 2.0
		var to := size.x * (_place if lever else (_place + 1.0) / 2.0)
		if absf(to - from) > 0.5:
			draw_style_box(Look.box(colour, 6), Rect2(minf(from, to), 0, absf(to - from), size.y))
		if not lever:
			draw_rect(Rect2(size.x / 2.0 - 1.0, -3, 2, size.y + 6), Look.FAINT)
