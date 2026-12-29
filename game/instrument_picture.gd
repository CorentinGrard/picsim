class_name InstrumentPicture
extends Control
## A picture of one instrument on its own, for the shelf and for the mouse that carries it.

## Four screws of a blank plate, compared with its radius.
const SCREWS := 0.62

var _kind := ""
var _screen := ""
var _faces: Texture2D
var _part := Rect2()


## `there` is what a panel says of it. `faces` shows them all, this one in a `part` of it, from 0 to 1.
func _init(there: Dictionary, faces: Texture2D, part: Rect2) -> void:
	_kind = there.get("kind", InstrumentPanel.BLANK)
	_screen = there.get("screen", "")
	_faces = faces
	_part = part
	mouse_filter = MOUSE_FILTER_IGNORE


func _draw() -> void:
	var middle := size / 2.0
	var r := minf(size.x, size.y) / 2.0 - 1.0
	if _kind == "computer":
		var seen := FlightComputer.example(_screen)
		var room := size - Vector2.ONE * 0.1 * minf(size.x, size.y)
		var wide := seen.get_size() * minf(room.x / seen.get_width(), room.y / seen.get_height())
		var where := Rect2(middle - wide / 2.0, wide)
		draw_style_box(Look.box(Color(0.03, 0.03, 0.033), 5), where.grow(0.05 * minf(size.x, size.y)))
		draw_texture_rect(seen, where, false)
	elif Instruments.SQUARE.has(_kind):
		var tall := 2.0 * r * Vector2(1.0, Instruments.SQUARE[_kind])
		var where := Rect2(middle - tall / 2.0, tall)
		draw_texture_rect_region(_faces, where, Rect2(_part.position * _faces.get_size(), _part.size * _faces.get_size()))
		draw_rect(where, Color(Look.INK, 0.25), false, 1.5, true)
	else:
		var points := PackedVector2Array()
		var places := PackedVector2Array()
		for i in 72:
			var way := Vector2.from_angle(TAU * i / 72.0)
			points.append(middle + way * r)
			places.append(_part.get_center() + way * _part.size / 2.0)
		if _kind == InstrumentPanel.BLANK:
			draw_colored_polygon(points, Color(0.075, 0.075, 0.08))
			for i in 4:
				draw_circle(middle + Vector2.from_angle(PI / 4 + i * PI / 2) * r * SCREWS, r * 0.055, Color(0.5, 0.5, 0.52), true, -1, true)
		else:
			draw_colored_polygon(points, Color.WHITE, places, _faces)
		draw_arc(middle, r, 0.0, TAU, 72, Color(0.20, 0.21, 0.215), 2.0, true)
