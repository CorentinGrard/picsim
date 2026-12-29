class_name Messages
extends CanvasLayer
## All that is written over the view in flight: figures at the left, one message at the top, and a few keys at the right that
## go away once they have been used. H shows all keys.

## What a message is for: it asks for something, the instructor teaches, it tells something, or it warns.
enum Kind { NONE, ASKS, TEACHES, TELLS, WARNS }

const BESIDE := 30.0
const ABOVE := 27.0
const WIDEST := 640.0
## The first keys: what counts as having used them, by name, and what they do.
const FIRST := {bank = [[KEY_LEFT, KEY_RIGHT], "bank", Look.INK], nose = [[KEY_UP, KEY_DOWN], "nose", Look.INK], airbrakes = [[KEY_S, KEY_W], "airbrakes", Look.BLUE]}

var rig: Rig
var settings: Settings
## What the one message says, for whoever wants to know. Empty if there is none.
var said := ""
var _root := Control.new()
var _figures := PanelContainer.new()
var _numbers := {}
var _message := PanelContainer.new()
var _look := {}
var _sign := TextureRect.new()
var _handle := Control.new()
var _words := Look.label("", Look.PART)
var _more := Look.soft("")
var _line := HBoxContainer.new()
var _bar := ProgressBar.new()
var _reached := Look.label("", Look.PART)
var _key := KeyCap.make("")
var _keys := PanelContainer.new()
var _key_line := Look.line(15)
var _used := {}
## All keys, on the keyboard.
var _all := CenterContainer.new()
var _keyboard := KeyboardView.new()
var _title := PanelContainer.new()
var _titles := [Look.label("", Look.STRONG_WORDS), Look.soft("")]
var _handle_colour := Look.NEXT


func build(new_settings: Settings, new_rig: Rig, theme: Theme) -> void:
	settings = new_settings
	rig = new_rig
	layer = 1
	_root.theme = theme
	_root.set_anchors_preset(Control.PRESET_FULL_RECT)
	_root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_root)
	for part: Control in [_figures, _message, _keys, _title, _all]:
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
		part.visible = false
		_root.add_child(part)
	_build_figures()
	_build_message()
	_build_keys()
	var space := Look.around(20, 10)
	_title.add_child(space)
	var line := Look.line(13)
	space.add_child(line)
	for label: Label in _titles:
		line.add_child(label)
	_all.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var frame := PanelContainer.new()
	frame.add_theme_stylebox_override("panel", Look.box(Color(Look.GLASS, 0.93), Look.CORNER))
	frame.custom_minimum_size.x = 860
	_all.add_child(frame)
	var rows := Look.rows(frame, 28, 14)
	rows.add_child(Look.label("All keys", Look.HEADING))
	rows.add_child(_keyboard)
	var end := Look.line(8)
	end.add_child(KeyCap.make("H", Look.FAINT))
	end.add_child(Look.soft("hides them"))
	rows.add_child(end)
	Card.let_through(_all)


func _build_figures() -> void:
	var space := Look.around(20, 10)
	_figures.add_child(space)
	var line := Look.line(27)
	space.add_child(line)
	for what: String in ["speed", "climb", "height", "wind", "air here"]:
		var column := Look.column(-5)
		line.add_child(column)
		var above := Look.line(6)
		column.add_child(above)
		var figure := Look.label("", Look.BIG)
		above.add_child(figure)
		var unit := Look.soft("", Look.SMALL)
		unit.size_flags_vertical = Control.SIZE_SHRINK_END
		unit.custom_minimum_size.y = 27
		above.add_child(unit)
		var under := Look.soft(what, Look.SMALL)
		column.add_child(under)
		_numbers[what] = [figure, unit, under, column]


func _build_message() -> void:
	var space := Look.around(22, 13)
	_message.add_child(space)
	_line.add_theme_constant_override("separation", 14)
	space.add_child(_line)
	_sign.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_sign.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_sign.custom_minimum_size = Vector2(32, 32)
	_line.add_child(_sign)
	_handle.custom_minimum_size = Vector2(45, 45)
	_handle.draw.connect(func() -> void:
		_handle.draw_circle(_handle.size / 2.0, 22.0, _handle_colour.lightened(0.45), true, -1.0, true)
		_handle.draw_circle(_handle.size / 2.0, 16.5, _handle_colour, true, -1.0, true))
	_line.add_child(_handle)
	var column := Look.column(4)
	column.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	column.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_line.add_child(column)
	column.add_child(_words)
	column.add_child(_more)
	_bar.show_percentage = false
	_bar.max_value = 1.0
	_bar.step = 0.0
	_bar.custom_minimum_size.y = 7
	column.add_child(_bar)
	_reached.size_flags_vertical = Control.SIZE_SHRINK_END
	_reached.custom_minimum_size.x = 52
	_reached.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_line.add_child(_reached)
	_line.add_child(_key)
	for part: Control in [_sign, _handle, _key]:
		part.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	Card.let_through(space)


func _build_keys() -> void:
	var space := Look.around(18, 10)
	_keys.add_child(space)
	space.add_child(_key_line)


## Writes the keys again: some have been used, or the language or the keyboard has changed.
func refresh_keys() -> void:
	for old in _key_line.get_children():
		_key_line.remove_child(old)
		old.queue_free()
	var left := 0
	for named: String in FIRST:
		var does: Array = FIRST[named]
		if _used.has(named) or (rig.has("airbrakes") if named == "airbrakes" else rig.has_stick()):
			continue
		left += 1
		_key_line.add_child(KeyHelp.line([[does[0].map(func(key: Key) -> String: return KeyHelp.letter(key)), Words.say(does[1]), does[2]]]))
	_key_line.add_child(KeyHelp.line([[[KeyHelp.letter(KEY_H)], Words.say("all keys"), Look.SOFT]]))
	Card.let_through(_key_line)
	if left == 0:
		# They are known now. The setting brings them back.
		_used.clear()
		if not rig.has_stick():
			settings.store("help", false)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and rig:
		refresh_keys()


## Shows or hides all keys. Returns whether they are shown now.
func show_all(shown: bool) -> bool:
	_all.visible = shown
	return shown


func shows_all() -> bool:
	return _all.visible


## Which parts may be seen. `below` leaves room for something else at the top of the picture.
func arrange(flies: bool, figures: bool, keys: bool, below: float) -> void:
	visible = flies
	_figures.visible = figures
	if keys and not _keys.visible:
		refresh_keys()
	_keys.visible = keys and settings.value("help")
	_root.offset_top = below
	if not flies:
		_all.visible = false


## A kept flight is shown: which one, and when it was. Empty when none is.
func watch(words: String, more: String) -> void:
	_title.visible = words != ""
	_keyboard.follow(words != "")
	_titles[0].text = words
	_titles[1].text = more


func dim_title(part: float) -> void:
	_title.modulate.a = part


## Units are the same in all languages.
func show_figures(readings: Dictionary, with_wind: bool) -> void:
	if not _figures.visible:
		return
	_set_figure("speed", "%d" % roundi(readings.airspeed), "km/h")
	_numbers.speed[0].modulate = Look.RED if readings.airspeed > readings.never_exceed else Look.INK
	_set_figure("climb", Words.decimals("%+.1f" % (readings.vario if absf(readings.vario) >= 0.05 else 0.0)).replace("-", "−"), "m/s")
	_set_figure("height", Words.number(readings.height), "m", Words.say("%s above ground", Words.number(maxf(readings.clearance, 0.0))) if is_finite(readings.clearance) else Words.say("height"))
	_numbers.wind[3].visible = with_wind
	_numbers["air here"][3].visible = with_wind
	if with_wind:
		_set_figure("wind", "%d" % roundi(readings.wind_speed), "km/h", Words.say("from %03d°", roundi(readings.wind_from / 10.0) * 10 % 360) if readings.wind_speed > 1.0 else Words.say("wind"))
		_set_figure("air here", Words.decimals("%+.1f" % readings.lift).replace("-", "−"), "m/s")


## The free camera: where it is, and how fast it goes.
func show_camera(height: float, clearance: float, speed: float) -> void:
	if not _figures.visible:
		return
	_numbers.speed[0].modulate = Look.INK
	_set_figure("speed", Words.number(speed), "km/h", Words.say("camera (mouse wheel)"))
	_set_figure("height", Words.number(height), "m", Words.say("%s above ground", Words.number(clearance)))
	_numbers.climb[3].visible = false
	_numbers.wind[3].visible = false
	_numbers["air here"][3].visible = false


func _set_figure(what: String, figure: String, unit: String, under := "") -> void:
	var parts: Array = _numbers[what]
	parts[3].visible = true
	if parts[0].text != figure:
		parts[0].text = figure
	parts[1].text = unit
	if under == "":
		under = Words.say(what)
	if parts[2].text != under:
		parts[2].text = under


## Shows one message. `more` stands under it, `key` beside it, in the colour of its handle, and a bar shows how much is `done`,
## from 0 to 1, with that in figures.
func say(kind: Kind, words := "", more := "", key := "", colour := Look.INK, done := -1.0, reached := "") -> void:
	said = words if kind != Kind.NONE else ""
	var now := {kind = kind, words = words, more = more, key = key, colour = colour, has_bar = done >= 0.0}
	_bar.value = done
	_reached.text = reached
	if now == _look:
		return
	_look = now
	_message.visible = kind != Kind.NONE
	if kind == Kind.NONE:
		return
	var warns := kind == Kind.WARNS
	_message.add_theme_stylebox_override("panel", Look.box(Look.RED if warns else Look.GLASS, Look.CORNER))
	_words.text = words
	_words.modulate = Look.DARK if warns else Look.INK
	_words.theme_type_variation = Look.HEADING if warns or key != "" and more != "" else Look.PART
	# Beside the figures and the keys, there is just enough room for this.
	_words.add_theme_font_size_override("font_size", 28 if warns or key != "" and more != "" else Look.HEIGHTS[Look.PART])
	_more.text = more
	_more.visible = more != ""
	_sign.visible = kind == Kind.TEACHES or kind == Kind.TELLS and done >= 0.0
	_sign.texture = Look.icon("graduation-cap" if kind == Kind.TEACHES else "wind")
	_handle.visible = kind == Kind.ASKS and colour != Look.INK
	_handle_colour = colour
	_handle.queue_redraw()
	_bar.visible = done >= 0.0
	_bar.add_theme_stylebox_override("fill", Look.box(Look.GREEN if kind == Kind.TEACHES else Look.INK, 4))
	_reached.visible = kind == Kind.TEACHES and done >= 0.0
	_key.visible = key != ""
	_key.words = key
	_key.scale = Vector2.ONE
	_key.large = more != ""
	# As wide as its words, up to a limit.
	_words.autowrap_mode = TextServer.AUTOWRAP_OFF
	_words.custom_minimum_size.x = 0
	var free := _words.get_combined_minimum_size().x
	if free > WIDEST - 90.0:
		_words.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_words.custom_minimum_size.x = WIDEST - 90.0
	elif done >= 0.0:
		_words.custom_minimum_size.x = maxf(free, 400.0)


func _process(_delta: float) -> void:
	if not visible:
		return
	_look_at_keys()
	var room := _root.size
	for part: Control in [_figures, _message, _keys, _title]:
		if part.visible:
			part.size = part.get_combined_minimum_size()
	_title.position = Vector2(BESIDE, ABOVE)
	# Where a flight is watched, its name stands at the left.
	_figures.position = Vector2(room.x - BESIDE - _figures.size.x if _title.visible else BESIDE, ABOVE)
	_keys.position = Vector2(room.x - BESIDE - _keys.size.x, ABOVE)
	if not _message.visible:
		return
	# In the middle, or beside the figures if there is room, or else below them.
	var from := BESIDE
	var to := room.x - BESIDE
	if _figures.visible and not _title.visible:
		from = _figures.position.x + _figures.size.x + 14.0
	if _keys.visible:
		to = _keys.position.x - 14.0
	var wide := _message.size.x
	var x := (room.x - wide) / 2.0
	if to - from >= wide:
		_message.position = Vector2(clampf(x, from, to - wide), ABOVE)
	else:
		var tall := maxf(_figures.size.y if _figures.visible else 0.0, _keys.size.y if _keys.visible else 0.0)
		_message.position = Vector2(x, ABOVE + tall + 12.0)


## Takes away the keys that the pilot has used.
func _look_at_keys() -> void:
	if not _keys.visible:
		return
	for named: String in FIRST:
		if not _used.has(named) and FIRST[named][0].any(func(key: Key) -> bool: return Input.is_physical_key_pressed(key)):
			_used[named] = true
			refresh_keys()


## Whether something must be read now.
func is_saying() -> bool:
	return visible and (_message.visible or _all.visible)
