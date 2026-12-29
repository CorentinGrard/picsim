class_name KeyCap
extends Control
## A key of the keyboard, as large as its letters.

const HEIGHT := 25.0
const LETTERS := 16

var words := "":
	set(value):
		words = value
		custom_minimum_size = size_of(value) * (1.6 if large else 1.0)
		queue_redraw()
## For what must be seen at once.
var large := false:
	set(value):
		large = value
		words = words
var colour := Look.INK:
	set(value):
		colour = value
		queue_redraw()


static func make(key: String, color := Look.INK) -> KeyCap:
	var made := KeyCap.new()
	made.words = key
	made.colour = color
	made.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	made.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return made


static func size_of(key: String) -> Vector2:
	return Vector2(maxf(Look.STRONG.get_string_size(key, HORIZONTAL_ALIGNMENT_LEFT, -1, LETTERS).x + 14.0, HEIGHT), HEIGHT)


static func draw_on(canvas: CanvasItem, at: Vector2, key: String, color: Color) -> void:
	var frame := Look.box(Color.TRANSPARENT, 4)
	frame.draw_center = false
	frame.border_color = color
	frame.set_border_width_all(1)
	var room := size_of(key)
	canvas.draw_style_box(frame, Rect2(at, room))
	canvas.draw_string(Look.STRONG, at + Vector2(0, 18.0), key, HORIZONTAL_ALIGNMENT_CENTER, room.x, LETTERS, color)


func _draw() -> void:
	var larger := 1.6 if large else 1.0
	draw_set_transform(Vector2(0, (size.y - HEIGHT * larger) / 2.0), 0.0, Vector2.ONE * larger)
	draw_on(self, Vector2.ZERO, words, colour)
