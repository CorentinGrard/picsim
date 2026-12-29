class_name PolarChart
extends Control
## Sink against airspeed, of one glider or of two. The dots are their best glides.

const SLOWEST := 50.0
const DEEPEST := 4.5

## What `GliderFlight.performance` says of each.
var _shown: Array[Dictionary] = []


func show_polars(performances: Array[Dictionary]) -> void:
	_shown = performances.filter(func(p: Dictionary) -> bool: return not p.is_empty())
	queue_redraw()


func _draw() -> void:
	if _shown.is_empty():
		return
	var room := Rect2(30, 8, size.x - 42, size.y - 32)
	var fastest := SLOWEST + 100.0
	for p in _shown:
		for point: Vector2 in p.polar:
			if point.y < DEEPEST:
				fastest = maxf(fastest, point.x)
	fastest += 8.0
	var at := func(p: Vector2) -> Vector2: return room.position + Vector2((p.x - SLOWEST) / (fastest - SLOWEST), p.y / DEEPEST) * room.size
	for sink in range(1, 5):
		var y: float = at.call(Vector2(SLOWEST, sink)).y
		draw_line(Vector2(room.position.x, y), Vector2(room.end.x, y), Look.LINE)
		draw_string(Look.PLAIN, Vector2(0, y + 5), str(sink), HORIZONTAL_ALIGNMENT_RIGHT, 20, 16, Look.SOFT)
	for speed in range(100, int(fastest) + 1, 50):
		var x: float = at.call(Vector2(speed, 0)).x
		draw_line(Vector2(x, room.position.y), Vector2(x, room.end.y), Look.LINE)
		draw_string(Look.PLAIN, Vector2(x - 25, size.y - 6), str(speed), HORIZONTAL_ALIGNMENT_CENTER, 50, 16, Look.SOFT)
	for i in _shown.size():
		var p := _shown[i]
		var color := Look.BLUE if i > 0 else Look.INK
		var line := PackedVector2Array()
		for point: Vector2 in p.polar:
			if point.y <= DEEPEST and point.x >= SLOWEST:
				line.append(at.call(point))
		if line.size() > 1:
			draw_polyline(line, color, 2.8, true)
		draw_circle(at.call(Vector2(p.glide_speed, p.glide_speed / 3.6 / p.glide)), 5.8, color, true, -1, true)
