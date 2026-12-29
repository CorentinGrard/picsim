class_name PolarChart
extends Control
## Sink against airspeed: the best glide is where a line from the corner touches the curve.


var _polar: PackedVector2Array
var _best := Vector2.ZERO


func show_polar(performance: Dictionary) -> void:
	_polar = performance.polar
	_best = Vector2(performance.glide_speed, performance.glide_speed / 3.6 / performance.glide)
	queue_redraw()


func _draw() -> void:
	draw_style_box(Look.box(Color(0, 0, 0, 0.22), Look.ROUND), Rect2(Vector2.ZERO, size))
	if _polar.is_empty():
		return
	var font := get_theme_default_font()
	var room := Rect2(38, 22, size.x - 54, size.y - 34)
	var fastest := ceilf(_polar[-1].x / 50.0) * 50.0
	var deepest := 5.0
	var at := func(p: Vector2) -> Vector2: return room.position + Vector2(p.x / fastest, p.y / deepest) * room.size
	for sink in range(0, int(deepest) + 1):
		var y: float = at.call(Vector2(0, sink)).y
		draw_line(Vector2(room.position.x, y), Vector2(room.end.x, y), Look.LINE)
		draw_string(font, Vector2(8, y + 5), str(sink), HORIZONTAL_ALIGNMENT_RIGHT, 22, 15, Look.SOFT)
	for speed in range(50, int(fastest) + 1, 50):
		var x: float = at.call(Vector2(speed, 0)).x
		draw_line(Vector2(x, room.position.y), Vector2(x, room.end.y), Look.LINE)
		draw_string(font, Vector2(x - 20, 15), str(speed), HORIZONTAL_ALIGNMENT_CENTER, 40, 15, Look.SOFT)
	draw_string(font, Vector2(room.position.x + 4, room.end.y - 6), Words.say("sink in m/s, speed in km/h"), HORIZONTAL_ALIGNMENT_LEFT, -1, 15, Look.SOFT)
	var steepest := minf(fastest / _best.x, deepest / _best.y)
	draw_line(at.call(Vector2.ZERO), at.call(_best * steepest), Look.FAINT, 1.5, true)
	var line: PackedVector2Array = []
	for p in _polar:
		if p.y <= deepest:
			line.append(at.call(p))
	if line.size() > 1:
		draw_polyline(line, Look.INK, 2.5, true)
	draw_circle(at.call(_best), 5.5, Look.INK, true, -1, true)
