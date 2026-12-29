class_name KeyboardView
extends VBoxContainer
## The keyboard, with the letters printed on that of the player, and what each key does below. Those that move a handle have
## the colour that the handle has in a real glider. Keys that are held down light up.

## The rows of letters by their place, as a keyboard of the United States names them, and how far each row is moved.
const ROWS := [
	[0.0, [KEY_Q, KEY_W, KEY_E, KEY_R, KEY_T, KEY_Y, KEY_U, KEY_I, KEY_O, KEY_P]],
	[0.5, [KEY_A, KEY_S, KEY_D, KEY_F, KEY_G, KEY_H, KEY_J, KEY_K, KEY_L]],
	[1.0, [KEY_Z, KEY_X, KEY_C, KEY_V, KEY_B, KEY_N, KEY_M]]]
## Others: place, width and name.
const OTHERS := {KEY_ENTER: [10.4, 0.0, 1.6, "Enter"], KEY_ESCAPE: [12.2, 0.0, 1.4, "Esc"], KEY_SPACE: [2.6, 3.0, 5.0, "Space"], KEY_UP: [11.6, 2.0, 1.0, "↑"], KEY_LEFT: [10.6, 3.0, 1.0, "←"], KEY_DOWN: [11.6, 3.0, 1.0, "↓"], KEY_RIGHT: [12.6, 3.0, 1.0, "→"]}
const WIDE := 13.6
const HANDLES := {KEY_S: Look.BLUE, KEY_W: Look.BLUE, KEY_L: Look.NEXT, KEY_T: Look.GREEN}
## What keys do: the keys, or a name if they are not drawn, and the words.
const LEGEND := [
	[[KEY_L], "launch, let go"], [[KEY_S, KEY_W], "airbrakes open, close"], [[KEY_T], "trim"],
	["Arrows", "bank and nose"], [[KEY_A, KEY_D], "pedals"], [[KEY_Q, KEY_E, KEY_R], "flaps up, down, by themselves"],
	[[KEY_G], "wheel"], [[KEY_P], "pedals by themselves"], [[KEY_X], "closer to the dials"],
	[[KEY_C, KEY_F], "outside, free view"], [[KEY_V], "show the wind"], [[KEY_M], "variometer sound"],
	[[KEY_N], "flight computer larger"], [[KEY_I, KEY_O], "its map closer, farther"], [[KEY_K], "its next page"], [[KEY_U, KEY_J], "its MacCready up, down"],
	[[KEY_H], "all keys"], ["Space", "pause"], ["Enter", "same flight again"],
	["Home", "look straight ahead (headset)"], ["Page up, down", "pressure of the altimeter"], ["Mouse wheel", "wider, narrower view"],
	["Left button", "the mouse is the stick"], ["Right button", "look around"], ["Escape", "menu"]]
## The same while a kept flight is shown.
const WATCHING := [["Space", "stop and go on"], ["Left, right", "10 seconds back or ahead"], ["Up, down", "faster or slower"], [[KEY_T], "fly on from here"], [[KEY_C, KEY_F], "outside, free view"], ["Right button", "look around"],
	[[KEY_H], "all keys"], ["Escape", "menu"]]

var _keys := Control.new()
var _held := {}
var _used := {}
## What keys do in a flight of the player, and in one that is shown again.
var _legends: Array[GridContainer] = []


func _init(columns := 3) -> void:
	add_theme_constant_override("separation", 15)
	_keys.draw.connect(_draw_keys)
	_keys.resized.connect(func() -> void: _keys.custom_minimum_size.y = _keys.size.x / WIDE * 4.0 - 6.0)
	_keys.custom_minimum_size = Vector2(520, 145)
	_keys.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_keys)
	for rows: Array in [LEGEND, WATCHING]:
		_add_legend(rows, columns)
	follow(false)


## Shows what keys do while a kept flight is shown, or else while the player flies.
func follow(watches: bool) -> void:
	_legends[0].visible = not watches
	_legends[1].visible = watches
	_used.clear()
	for row: Array in WATCHING if watches else LEGEND:
		if row[0] is Array:
			for key: Key in row[0]:
				_used[key] = Look.INK if watches else HANDLES.get(key, Look.INK)
	_keys.queue_redraw()


func _add_legend(rows: Array, columns: int) -> void:
	var grid := GridContainer.new()
	grid.columns = columns
	grid.add_theme_constant_override("h_separation", 18)
	grid.add_theme_constant_override("v_separation", 7)
	add_child(grid)
	_legends.append(grid)
	for row: Array in rows:
		var line := Look.line(9)
		line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		var dot := Panel.new()
		dot.custom_minimum_size = Vector2(14, 14)
		dot.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
		dot.add_theme_stylebox_override("panel", Look.box(HANDLES.get(row[0][0], Look.INK) if row[0] is Array and rows == LEGEND else Look.INK, 4))
		var beside := Look.column(0)
		beside.add_child(Look.gap(5))
		beside.add_child(dot)
		line.add_child(beside)
		var words := RichTextLabel.new()
		words.bbcode_enabled = true
		words.fit_content = true
		words.scroll_active = false
		words.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		words.custom_minimum_size.x = 120
		words.mouse_filter = Control.MOUSE_FILTER_IGNORE
		words.add_theme_font_override("normal_font", Look.PLAIN)
		words.add_theme_font_size_override("normal_font_size", Look.HEIGHTS[Look.SMALL])
		words.set_meta("row", row)
		line.add_child(words)
		grid.add_child(line)


## Finds the words and the letters again: the language or the keyboard may have changed.
func refresh() -> void:
	for words: RichTextLabel in find_children("*", "RichTextLabel", true, false):
		var row: Array = words.get_meta("row")
		var keys := " ".join(row[0].map(func(key: Key) -> String: return KeyHelp.letter(key))) if row[0] is Array else Words.say(row[0], [], "key")
		words.text = "%s [color=#ffffffc2]%s[/color]" % [keys, Words.say(row[1])]
	_keys.queue_redraw()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED or what == NOTIFICATION_VISIBILITY_CHANGED and is_visible_in_tree():
		refresh()


func _process(_delta: float) -> void:
	if not is_visible_in_tree():
		return
	var held := {}
	for key: Key in _used.keys() + OTHERS.keys():
		if Input.is_physical_key_pressed(key):
			held[key] = true
	if held != _held:
		_held = held
		_keys.queue_redraw()


func _draw_keys() -> void:
	var each := _keys.size.x / WIDE
	for j in ROWS.size():
		for i: int in ROWS[j][1].size():
			var key: Key = ROWS[j][1][i]
			_draw_key(Vector2(ROWS[j][0] + i, j) * each, 1.0, KeyHelp.letter(key), _used.get(key, Color.TRANSPARENT), _held.has(key), each)
	for key: Key in OTHERS:
		var other: Array = OTHERS[key]
		_draw_key(Vector2(other[0], other[1]) * each, other[2], Words.say(other[3], [], "key") if other[3].length() > 1 else other[3], Look.INK, _held.has(key), each)


func _draw_key(at: Vector2, wide: float, words: String, color: Color, held: bool, each: float) -> void:
	var known := color.a > 0.0
	var room := Rect2(at, Vector2(wide * each - each * 0.13, each * 0.87))
	_keys.draw_style_box(Look.box(Color(color, 0.55) if held and known else color if known else Look.LIFT, 6), room)
	var letters := int(each * (0.34 if words.length() < 8 else 0.28))
	_keys.draw_string(Look.STRONG, room.position + Vector2(0, room.size.y / 2.0 + letters * 0.36), words, HORIZONTAL_ALIGNMENT_CENTER, room.size.x, letters, Look.DARK if known else Color(1, 1, 1, 0.5))
	if held and known:
		var frame := Look.frame_of_keyboard(2.0)
		_keys.draw_style_box(frame, room)
