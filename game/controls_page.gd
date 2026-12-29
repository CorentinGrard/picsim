class_name ControlsPage
extends Page
## Shows what the real stick, pedals and levers do now, assigns them, and says what the keys do.

## The colours of real handles, for the bars that show where each control is. The others are white.
const COLOURS := {airbrakes = Look.BLUE, trim = Look.GREEN}
const SHORT := {roll = "Bank", pitch = "Nose", pedals = "Pedals", airbrakes = "Airbrakes", trim = "Trim", flaps = "Flaps"}

var rig: Rig
var _both := Look.line(25)
var _count_devices := Look.soft("", Look.SMALL)
var _devices := Look.soft_text("", Look.SMALL)
var _place := RigView.new()
var _keyboard := KeyboardView.new()
## Per control: `shown` (what it is given to), `travel` or `lamp`, and the buttons `reverse`, `clear` and `assign`.
var _rows := {}
var _more := Look.column(6)
var _fold: Button
var _slack: HSlider
var _guide := VBoxContainer.new()
var _count := Label.new()
var _ask := Label.new()
var _how := Label.new()
var _held := ProgressBar.new()
var _skip: Button
var _start: Button


func build() -> void:
	title("Controls", "Move something: it shows here")
	middle.add_child(_both)
	var frame := PanelContainer.new()
	frame.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	_both.add_child(frame)
	var rows := Look.rows(frame, 25, 9)
	_head(rows, "Stick, pedals and levers", _count_devices)
	_start = Look.button(rows, "Set up from the seat", func() -> void: rig.ask(Rig.USUAL), "", true)
	_start.size_flags_horizontal = Control.SIZE_FILL
	_start.custom_minimum_size.y = 55
	rows.add_child(_devices)
	_place.custom_minimum_size.y = 152
	rows.add_child(_place)
	for control: String in Rig.AXES:
		_add_axis(rows, control)
	_fold = Look.button(rows, "Buttons, reversing and slack", func() -> void:
		_more.visible = not _more.visible
		_fold.icon = Look.icon("chevron-down" if _more.visible else "chevron-right"), "chevron-right")
	_fold.theme_type_variation = Look.BARE_BUTTON
	_more.visible = false
	rows.add_child(_more)
	_slack = Look.wide_slider(_more, "Slack in the middle", [0.0, 0.15, 0.01], 0.0, func(v: float) -> String: return "%d %%" % roundi(v * 100), func(v: float) -> void: menu.settings.store("slack", v))
	for control: String in Rig.AXES:
		_add_changes(control, Rig.AXES[control].name)
	_more.add_child(Look.gap(4))
	_more.add_child(Look.label("Buttons", Look.PART))
	for control: String in Rig.BUTTONS:
		_add_changes(control, Rig.BUTTONS[control].name)

	var side := PanelContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	side.custom_minimum_size.x = 600
	_both.add_child(side)
	var keys := Look.rows(side, 25, 15)
	_head(keys, "Keyboard and mouse", Look.soft("Letters as printed on your keyboard", Look.SMALL))
	keys.add_child(_keyboard)
	keys.add_child(Look.soft_text("The colours are those of the handles in real gliders: yellow lets the cable go, blue opens the airbrakes, green trims.", Look.SMALL))
	_build_guide()
	back()
	visibility_changed.connect(func() -> void:
		if not is_visible_in_tree() and rig:
			rig.stop_asking())


static func _head(rows: Control, words: String, more: Label) -> void:
	var line := Look.line(12)
	var what := Look.label(words, Look.PART)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(what)
	more.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(more)
	rows.add_child(line)


func _add_axis(parent: Control, control: String) -> void:
	parent.add_child(Look.rule())
	var line := Look.line(18)
	line.custom_minimum_size.y = 32
	parent.add_child(line)
	var words := Look.label(SHORT[control], Look.STRONG_WORDS)
	words.custom_minimum_size.x = 118
	line.add_child(words)
	var travel := Travel.new()
	travel.lever = Rig.AXES[control].has("lever")
	travel.colour = COLOURS.get(control, Look.INK)
	travel.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(travel)
	var shown := Look.soft("", Look.SMALL)
	shown.custom_minimum_size.x = 210
	shown.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	line.add_child(shown)
	_rows[control] = {travel = travel, shown = shown}


## The buttons that change what a control is given to.
func _add_changes(control: String, words: String) -> void:
	var line := Look.line(10)
	_more.add_child(line)
	var both := Look.column(-3)
	both.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(both)
	var what := Look.label(words)
	what.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	both.add_child(what)
	var row: Dictionary = _rows.get_or_add(control, {})
	if not row.has("travel"):
		row.lamp = Travel.new()
		row.lamp.lever = true
		row.lamp.custom_minimum_size.x = 22
		line.add_child(row.lamp)
		line.move_child(row.lamp, 0)
		row.shown = Look.soft("", Look.SMALL)
		row.shown.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		both.add_child(row.shown)
	row.reverse = _small(line, "Reverse", func() -> void: rig.reverse(control))
	row.clear = _small(line, "Clear", func() -> void: rig.clear(control))
	var only: Array[String] = [control]
	row.assign = _small(line, "Assign", func() -> void: rig.ask(only))


static func _small(line: Control, words: String, action: Callable) -> Button:
	var button := Look.button(line, words, action)
	button.theme_type_variation = Look.SMALL_BUTTON
	button.custom_minimum_size = Vector2(84, 36)
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return button


## Large, to be read from the seat of a cockpit.
func _build_guide() -> void:
	_guide.add_theme_constant_override("separation", 26)
	_guide.alignment = BoxContainer.ALIGNMENT_CENTER
	middle.add_child(_guide)
	# Larger than any title: from the seat of a cockpit, the screen is far away.
	_ask.theme_type_variation = Look.TITLE
	_ask.add_theme_font_size_override("font_size", 72)
	_how.add_theme_font_size_override("font_size", 30)
	_count.theme_type_variation = Look.HEADING
	_count.modulate = Look.SOFT
	for label: Label in [_count, _ask, _how]:
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_guide.add_child(label)
	_held.show_percentage = false
	_held.max_value = 1.0
	_held.step = 0.0
	_held.custom_minimum_size = Vector2(560, 20)
	_held.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	_guide.add_child(_held)
	var line := Look.line(16)
	line.alignment = BoxContainer.ALIGNMENT_CENTER
	_guide.add_child(line)
	_skip = Look.button(line, "I don't have this one", func() -> void: rig.guide.skip())
	Look.button(line, "Cancel", func() -> void: rig.stop_asking(), "", false, "Esc")


## Goes back to the list if something was being assigned.
func cancel() -> bool:
	if rig == null or rig.guide == null:
		return false
	rig.stop_asking()
	return true


func refresh() -> void:
	if rig == null:
		rig = menu.rig
		rig.changed.connect(refresh)
	_slack.set_value_no_signal(menu.settings.value("slack"))
	_slack.get_meta("label").text = "%d %%" % roundi(_slack.value * 100)
	var names := rig.device_names()
	_start.disabled = names.is_empty()
	_guide.visible = rig.guide != null
	foot.visible = rig.guide == null
	top.visible = rig.guide == null
	if _both.visible == _guide.visible:
		_both.visible = not _guide.visible
		if _both.is_visible_in_tree() and not _start.disabled:
			_start.grab_focus()
	_count_devices.text = "" if names.is_empty() else Words.say("1 device plugged in") if names.size() == 1 else Words.say("%d devices plugged in", names.size())
	_devices.visible = names.is_empty()
	_devices.text = Words.say("Nothing is plugged in. A joystick, pedals or levers appear here as soon as they are.")
	_place.visible = not names.is_empty()
	for control: String in _rows:
		var row: Dictionary = _rows[control]
		var given := rig.is_assigned(control)
		row.shown.text = rig.describe(control) if given else Words.say("not set up")
		row.shown.modulate = Look.FAINT if not given else Look.SOFT if rig.has(control) else Look.RED
		row.reverse.visible = given and row.has("travel")
		row.clear.visible = given
		row.assign.disabled = names.is_empty()


func _process(_delta: float) -> void:
	if not is_visible_in_tree() or rig == null:
		return
	if rig.guide:
		var step := rig.guide.progress()
		var is_button := Rig.BUTTONS.has(rig.guide.control())
		_count.text = Words.say("%d of %d", step)
		_count.visible = step[1] > 1
		_ask.text = rig.guide.words()
		_how.text = "Press the button for it" if is_button else "Hold it there until the bar is full"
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
	if _place.visible:
		_place.show_rig(rig)


## The stick seen from above, the pedals and the lever of the airbrakes, where they are now.
class RigView:
	extends Control

	var _at := []

	func show_rig(rig: Rig) -> void:
		var now := [rig.stick(), rig.read("pedals"), rig.read("airbrakes"), rig.has_stick(), rig.has("pedals"), rig.has("airbrakes")]
		if now != _at:
			_at = now
			queue_redraw()

	func _draw() -> void:
		if _at.is_empty():
			return
		var tall := size.y - 6.0
		var room := Rect2(size.x / 2.0 - tall / 2.0, 3.0, tall, tall)
		draw_style_box(Look.box(Look.LIFT, 10), room)
		var middle := room.get_center()
		draw_line(Vector2(middle.x, room.position.y), Vector2(middle.x, room.end.y), Look.LINE, 2.0)
		draw_line(Vector2(room.position.x, middle.y), Vector2(room.end.x, middle.y), Look.LINE, 2.0)
		draw_circle(middle + _at[0] * (tall / 2.0 - 14.0), 13.0, Look.INK if _at[3] else Look.EMPTY, true, -1.0, true)
		var foot := Vector2(58, 28)
		var left := Vector2(room.position.x / 2.0, size.y - 60.0)
		draw_string(Look.PLAIN, Vector2(0, left.y - 34.0), Words.say("pedals"), HORIZONTAL_ALIGNMENT_CENTER, room.position.x, 17, Look.SOFT if _at[4] else Look.FAINT)
		for side: float in [-1.0, 1.0]:
			# The right one goes forward, away from the pilot, with a turn to the right.
			var where := left + Vector2(side * 38.0 - foot.x / 2.0, -side * _at[1] * 20.0)
			draw_style_box(Look.box(Color(1, 1, 1, 0.25 if not _at[4] else 1.0 if side * _at[1] > 0.02 else 0.6), 6), Rect2(where, foot))
		var x := room.end.x + (size.x - room.end.x) * 0.30
		draw_style_box(Look.box(Look.LIFT, 6), Rect2(x - 6.0, 14.0, 12.0, tall - 24.0))
		var y: float = lerpf(tall - 34.0, 22.0, 1.0 - _at[2])
		var color := Look.BLUE if _at[5] else Look.EMPTY
		draw_style_box(Look.box(color, 10), Rect2(x - 22.0, y, 44.0, 20.0))
		draw_string(Look.PLAIN, Vector2(x + 34.0, y + 16.0), Words.say("airbrakes"), HORIZONTAL_ALIGNMENT_LEFT, size.x - x - 34.0, 17, color)


## A bar that shows where a control is.
class Travel:
	extends Control

	## From one end, rather than from the middle.
	var lever := false
	var colour := Look.INK
	var _at := 0.0
	var _known := false

	func _init() -> void:
		custom_minimum_size = Vector2(100, 10)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER

	func show_place(place: float, known: bool) -> void:
		if place != _at or known != _known:
			_at = place
			_known = known
			queue_redraw()

	func _draw() -> void:
		draw_style_box(Look.box(Look.EMPTY if _known else Look.LIFT, 5), Rect2(Vector2.ZERO, size))
		var from := 0.0 if lever else size.x / 2.0
		var to := size.x * (_at if lever else (_at + 1.0) / 2.0)
		if absf(to - from) > 0.5:
			draw_style_box(Look.box(colour, 5), Rect2(minf(from, to), 0, absf(to - from), size.y))
		if not lever:
			draw_rect(Rect2(size.x / 2.0 - 1.0, -3, 2, size.y + 6), Look.FAINT)
