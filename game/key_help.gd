class_name KeyHelp
## Lines that say what keys do: the keys drawn as they are, in the colours of the handles they move, then a few words.


## `said` holds pairs: the keys, by the letters printed on them, then what they do, then perhaps a colour.
static func line(said: Array) -> HBoxContainer:
	var made := Look.line(6)
	for i in said.size():
		var part: Array = said[i]
		var color: Color = part[2] if part.size() > 2 else Look.INK
		if i > 0:
			var space := Control.new()
			space.custom_minimum_size.x = 8
			made.add_child(space)
		for key: String in part[0]:
			made.add_child(KeyCap.make(key, Color(color, 0.8)))
		var words := Look.label(part[1])
		words.modulate = color if color != Look.INK else Look.SOFT
		made.add_child(words)
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


## The letter that is printed on a key of this keyboard.
static func letter(key: Key) -> String:
	const ARROWS := {KEY_LEFT: "←", KEY_RIGHT: "→", KEY_UP: "↑", KEY_DOWN: "↓"}
	if ARROWS.has(key):
		return ARROWS[key]
	var label := key if DisplayServer.get_name() == "headless" else DisplayServer.keyboard_get_label_from_physical(key)
	# The sign itself rather than its English name, such as "Comma".
	return String.chr(label) if label > KEY_SPACE and label < KEY_SPECIAL else OS.get_keycode_string(label)


## The first ones that a pilot needs.
static func first() -> Array:
	return [
		[[[letter(KEY_LEFT), letter(KEY_RIGHT)], Words.say("bank")], [[letter(KEY_UP), letter(KEY_DOWN)], Words.say("nose down, up")]],
		[[[letter(KEY_S), letter(KEY_W)], Words.say("airbrakes"), Look.BLUE], [[letter(KEY_C)], Words.say("outside view")]],
	]


## The first ones for whoever watches a flight again.
static func watching() -> Array:
	return [
		[[[Words.say("Space", [], "key")], Words.say("stop and go on")]],
		[[[letter(KEY_T)], Words.say("fly on from here")], [[letter(KEY_F)], Words.say("free view")]],
	]
