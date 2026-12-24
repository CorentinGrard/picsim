class_name InstrumentPanel
extends Control
## Airspeed indicator, compensated variometer and altimeter.

var readings := {}:
	set(value):
		readings = value
		queue_redraw()


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), Color(0.09, 0.09, 0.1))
	if readings.is_empty():
		return
	_airspeed(Vector2(190, 215), 160)
	_vario(Vector2(512, 215), 160)
	_altimeter(Vector2(834, 215), 160)
	var font := get_theme_default_font()
	var line := "%03d°     %+.1f g" % [roundi(readings.heading) % 360, readings.load]
	draw_string(font, Vector2(0, 500), line, HORIZONTAL_ALIGNMENT_CENTER, size.x, 54, Color(0.9, 0.9, 0.85))


func _airspeed(at: Vector2, radius: float) -> void:
	# 0 at the top, clockwise to 300 km/h.
	var angle := func(speed: float) -> float: return deg_to_rad(speed / 300.0 * 330.0)
	_face(at, radius, "km/h", "%d" % roundi(readings.airspeed))
	# Limits from the type certificate: manoeuvring speed 175, never exceed 260.
	_arc(at, radius, angle.call(80), angle.call(175), Color(0.2, 0.75, 0.3))
	_arc(at, radius, angle.call(175), angle.call(260), Color(0.95, 0.8, 0.1))
	_mark(at, radius, angle.call(260), Color(0.95, 0.15, 0.1), 8, 0.72)
	for speed in range(0, 301, 10):
		_mark(at, radius, angle.call(speed), Color.WHITE, 3, 0.86 if speed % 50 else 0.78)
	for speed in range(50, 301, 50):
		_label(at, radius, angle.call(speed), str(speed))
	_needle(at, radius, angle.call(clampf(readings.airspeed, 0, 300)))


func _vario(at: Vector2, radius: float) -> void:
	# 0 on the left, climb upwards, 5 m/s either way.
	var angle := func(climb: float) -> float: return deg_to_rad(-90.0 + climb / 5.0 * 150.0)
	_face(at, radius, "m/s", "%+.1f" % readings.vario)
	for tenth in range(-50, 51, 5):
		_mark(at, radius, angle.call(tenth / 10.0), Color.WHITE, 3, 0.86 if tenth % 10 else 0.78)
	for climb in range(-5, 6):
		_label(at, radius, angle.call(climb), str(absi(climb)))
	_needle(at, radius, angle.call(clampf(readings.vario, -5, 5)))


func _altimeter(at: Vector2, radius: float) -> void:
	_face(at, radius, "m", "%d" % roundi(readings.height))
	for mark in 50:
		_mark(at, radius, mark / 50.0 * TAU, Color.WHITE, 3, 0.86 if mark % 5 else 0.78)
	for digit in 10:
		_label(at, radius, digit / 10.0 * TAU, str(digit))
	_needle(at, radius * 0.62, fposmod(readings.height / 10000.0, 1.0) * TAU, 12)
	_needle(at, radius, fposmod(readings.height / 1000.0, 1.0) * TAU)


func _face(at: Vector2, radius: float, unit: String, value: String) -> void:
	draw_circle(at, radius + 8, Color(0.25, 0.25, 0.27))
	draw_circle(at, radius, Color(0.02, 0.02, 0.02))
	var font := get_theme_default_font()
	draw_string(font, at + Vector2(-radius, -radius * 0.22), unit, HORIZONTAL_ALIGNMENT_CENTER, radius * 2, 24, Color(0.7, 0.7, 0.7))
	draw_string(font, at + Vector2(-radius, radius + 62), value, HORIZONTAL_ALIGNMENT_CENTER, radius * 2, 48, Color.WHITE)


func _direction(angle: float) -> Vector2:
	return Vector2(sin(angle), -cos(angle))


func _mark(at: Vector2, radius: float, angle: float, color: Color, width: float, from: float) -> void:
	draw_line(at + _direction(angle) * radius * from, at + _direction(angle) * radius * 0.97, color, width, true)


func _arc(at: Vector2, radius: float, from: float, to: float, color: Color) -> void:
	draw_arc(at, radius * 0.95, from - PI / 2, to - PI / 2, 40, color, 8, true)


func _label(at: Vector2, radius: float, angle: float, text: String) -> void:
	var place := at + _direction(angle) * radius * 0.6
	draw_string(get_theme_default_font(), place + Vector2(-40, 10), text, HORIZONTAL_ALIGNMENT_CENTER, 80, 28, Color.WHITE)


func _needle(at: Vector2, radius: float, angle: float, width := 7.0) -> void:
	draw_line(at - _direction(angle) * radius * 0.15, at + _direction(angle) * radius * 0.88, Color(1, 0.98, 0.9), width, true)
	draw_circle(at, 12, Color(0.6, 0.6, 0.6))
