class_name Measure
extends Control
## A large figure with its unit, smaller, on the same line of writing.

## "94 km/h": what comes after the last space is the unit.
var words := "":
	set(value):
		if words != value:
			words = value
			update_minimum_size()
			queue_redraw()
var _tall := 25
var _at_end := false


## `tall` is the height of the letters. It stands at the right if it is `at_end`.
func _init(tall := 25, at_end := false) -> void:
	_tall = tall
	_at_end = at_end
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func _parts() -> PackedStringArray:
	var cut := words.rfind(" ")
	return [words, ""] if cut < 0 else [words.left(cut), words.substr(cut)]


func _unit() -> int:
	return maxi(roundi(_tall * 0.62), 15)


func _wide(part: String, tall: int) -> float:
	return Look.NARROW.get_string_size(part, HORIZONTAL_ALIGNMENT_LEFT, -1, tall).x


func _get_minimum_size() -> Vector2:
	var parts := _parts()
	return Vector2(ceilf(_wide(parts[0], _tall) + _wide(parts[1], _unit())), Look.NARROW.get_height(_tall))


func _draw() -> void:
	var parts := _parts()
	var line := (size.y - Look.NARROW.get_height(_tall)) / 2.0 + Look.NARROW.get_ascent(_tall)
	var from := size.x - get_combined_minimum_size().x if _at_end else 0.0
	draw_string(Look.NARROW, Vector2(from, line), parts[0], HORIZONTAL_ALIGNMENT_LEFT, -1, _tall)
	draw_string(Look.NARROW, Vector2(from + _wide(parts[0], _tall), line), parts[1], HORIZONTAL_ALIGNMENT_LEFT, -1, _unit())
