class_name InstrumentPanel
extends Control
## The dials, drawn as a picture that `cockpit.gd` puts on the board.
##
## They show what `instruments.rs` works out, late and with their errors, never the truth. Main dials are
## 100 mm wide instead of the usual 80, because a screen shows less than an eye sees.

## Pixels for a metre of board, and where the middle of the board is.
const FINE := 2600.0
const ORIGIN := Vector2(640, 559)
const SIZE := Vector2i(1280, 1280)
## Middle of each dial on the board, to the right and up, and its radius, in metres.
const AIRSPEED := Vector3(-0.118, 0.105, 0.050)
const VANE := Vector3(0.0, 0.105, 0.050)
const ALTIMETER := Vector3(0.118, 0.105, 0.050)
const LOAD := Vector3(-0.100, -0.010, 0.036)
const ELECTRONIC := Vector3(0.0, -0.012, 0.043)
const CLOCK := Vector3(0.100, -0.010, 0.036)
const DIALS: Array[Vector3] = [AIRSPEED, VANE, ALTIMETER, LOAD, ELECTRONIC, CLOCK]
const BALL := Rect2(-0.045, -0.090, 0.090, 0.018)
const SCREEN := Rect2(-0.075, -0.152, 0.150, 0.046)

const INK := Color(0.93, 0.93, 0.90)
const FACE := Color(0.018, 0.018, 0.020)
const GLOW := Color(0.62, 0.95, 0.70)

var marks := {}
var glider := ""
var heaviest := 0.0
var _values := {}
var _top_speed := 300.0
var _needles := Control.new()


func _ready() -> void:
	size = SIZE
	_needles.size = SIZE
	_needles.draw.connect(_draw_moving)
	add_child(_needles)


## The language has changed.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		queue_redraw()


## `speeds` are those of `GliderFlight.speed_marks`.
func describe(speeds: Dictionary, name_of_glider: String, most: float) -> void:
	marks = speeds
	glider = name_of_glider
	heaviest = most
	_top_speed = ceilf((speeds.never + 20.0) / 20.0) * 20.0
	queue_redraw()


## `extra` holds hour, minutes flown, flap setting and wheel, as text or numbers.
func show_values(instruments: Dictionary, extra: Dictionary) -> void:
	_values = instruments
	_values.merge(extra)
	_needles.queue_redraw()


static func pixels(x: float, y: float) -> Vector2:
	return ORIGIN + Vector2(x, -y) * FINE


# --- What never moves -----------------------------------------------------------------------------------

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, SIZE), Color(0.105, 0.108, 0.112))
	if marks.is_empty():
		return
	for dial in DIALS:
		_face(dial)
	_airspeed_scale()
	_vane_scale()
	_altimeter_scale()
	_load_scale()
	_electronic_scale()
	_clock_scale()
	_ball_tube()
	var screen := _on_board(SCREEN)
	draw_rect(screen.grow(7), Color(0.03, 0.03, 0.03))
	draw_rect(screen, Color(0.02, 0.05, 0.03))
	var plate := Rect2(pixels(-0.085, -0.168), Vector2(0.170, 0.036) * FINE)
	draw_rect(plate, Color(0.70, 0.70, 0.68))
	var dark := Color(0.05, 0.05, 0.05)
	_centred(plate.position + Vector2(plate.size.x / 2, 38), glider, 30, dark, plate.size.x)
	_centred(plate.position + Vector2(plate.size.x / 2, 74), Words.say("Never exceed %d   Rough air %d km/h   Max %d kg", [marks.never, marks.rough, heaviest]), 16, dark, plate.size.x)


func _face(dial: Vector3) -> void:
	var at := pixels(dial.x, dial.y)
	var radius := dial.z * FINE
	for i in 4:
		var corner := Vector2.from_angle(PI / 4 + i * PI / 2) * radius * 1.24
		draw_circle(at + corner, 8, Color(0.32, 0.32, 0.33), true, -1, true)
		draw_line(at + corner - Vector2(5, 3), at + corner + Vector2(5, 3), Color(0.08, 0.08, 0.08), 2.5, true)
	draw_circle(at, radius * 1.06, Color(0.03, 0.03, 0.03), true, -1, true)
	draw_circle(at, radius, FACE, true, -1, true)


## Angles are clockwise from the top.
func _airspeed_angle(kmh: float) -> float:
	const FIRST := 40.0
	if kmh < FIRST:
		return deg_to_rad(kmh / FIRST * 22.0)
	return deg_to_rad(22.0 + (minf(kmh, _top_speed) - FIRST) / (_top_speed - FIRST) * 315.0)


func _airspeed_scale() -> void:
	var d := AIRSPEED
	if marks.has("flaps_from"):
		_band(d, _airspeed_angle(marks.flaps_from), _airspeed_angle(marks.flaps_to), Color(0.9, 0.9, 0.9), 0.80, 6)
	_band(d, _airspeed_angle(marks.slow), _airspeed_angle(marks.rough), Color(0.10, 0.62, 0.22), 0.93, 13)
	_band(d, _airspeed_angle(marks.rough), _airspeed_angle(marks.never), Color(0.92, 0.74, 0.05), 0.93, 13)
	for kmh in range(40, int(_top_speed) + 1, 5):
		_mark(d, _airspeed_angle(kmh), INK, 3.0 if kmh % 10 else 4.5, 0.90 if kmh % 10 else 0.84)
	var step := 20 if _top_speed <= 220.0 else 50
	for kmh in range(60 if step == 20 else 50, int(_top_speed) + 1, step):
		_number(d, _airspeed_angle(kmh), str(kmh), 25, 0.66)
	_mark(d, _airspeed_angle(marks.never), Color(0.90, 0.08, 0.06), 9, 0.74)
	# Lowest speed for the approach, heavy and in calm air.
	var a := _airspeed_angle(marks.approach)
	var out := _way(a)
	var at := pixels(d.x, d.y) + out * d.z * FINE * 0.80
	draw_colored_polygon([at + out * 11, at - out * 8 + out.orthogonal() * 10, at - out * 8 - out.orthogonal() * 10], Color(0.95, 0.80, 0.05))
	_centred(pixels(d.x, d.y) + Vector2(0, 48), "km/h", 20, INK)


static func _vane_angle(climb: float) -> float:
	return deg_to_rad(-90.0 + climb / 5.0 * 150.0)


func _vane_scale() -> void:
	for tenth in range(-50, 51, 5):
		_mark(VANE, _vane_angle(tenth / 10.0), INK, 3.0 if tenth % 10 else 5.0, 0.86 if tenth % 10 else 0.78)
	for climb in range(-5, 6):
		_number(VANE, _vane_angle(climb), str(absi(climb)), 30, 0.61)
	var at := pixels(VANE.x, VANE.y)
	_centred(at + Vector2(0, -28), "m/s", 19, INK)
	_centred(at + Vector2(46, 8), "0.45 l", 14, Color(0.6, 0.6, 0.6))


func _altimeter_scale() -> void:
	for mark in 50:
		_mark(ALTIMETER, mark / 50.0 * TAU, INK, 3.0 if mark % 5 else 5.0, 0.90 if mark % 5 else 0.82)
	for digit in 10:
		_number(ALTIMETER, digit / 10.0 * TAU, str(digit), 34, 0.66)
	var at := pixels(ALTIMETER.x, ALTIMETER.y)
	_centred(at + Vector2(0, -30), "× 100 m", 16, INK)
	draw_rect(Rect2(at + Vector2(-34, 36), Vector2(68, 26)), Color(0.10, 0.10, 0.10))


static func _load_angle(g: float) -> float:
	return deg_to_rad(-90.0 + (clampf(g, -4.5, 8.0) - 1.0) * 26.0)


func _load_scale() -> void:
	for g in range(-4, 9):
		_mark(LOAD, _load_angle(g), INK, 4, 0.80)
		if g % 2 == 0 and g > -4:
			_number(LOAD, _load_angle(g), str(g), 24, 0.58)
	_centred(pixels(LOAD.x, LOAD.y) + Vector2(20, 32), "g", 20, INK)


func _electronic_scale() -> void:
	_band(ELECTRONIC, _vane_angle(0.0), _vane_angle(5.0), Color(0.10, 0.42, 0.18), 0.95, 6)
	for tenth in range(-50, 51, 5):
		_mark(ELECTRONIC, _vane_angle(tenth / 10.0), INK, 3, 0.88 if tenth % 10 else 0.82)
	for climb in range(-5, 6):
		_number(ELECTRONIC, _vane_angle(climb), str(absi(climb)), 22, 0.70)


func _clock_scale() -> void:
	for minute in 60:
		_mark(CLOCK, minute / 60.0 * TAU, INK, 2.5 if minute % 5 else 5.0, 0.92 if minute % 5 else 0.82)
	for hour in [3, 6, 9, 12]:
		_number(CLOCK, hour / 12.0 * TAU, str(hour), 24, 0.62)
	_centred(pixels(CLOCK.x, CLOCK.y) + Vector2(0, -22), "UTC", 14, Color(0.65, 0.65, 0.65))


func _ball_tube() -> void:
	draw_rect(_on_board(BALL).grow(6), Color(0.03, 0.03, 0.03))
	draw_rect(_on_board(BALL), Color(0.72, 0.76, 0.55))


# --- What moves -----------------------------------------------------------------------------------------

func _draw_moving() -> void:
	if _values.is_empty() or marks.is_empty():
		return
	var v := _values
	_needle(AIRSPEED, _airspeed_angle(v.airspeed), 0.86, 9)
	_needle(VANE, _vane_angle(v.vane), 0.82, 9)

	var at := pixels(ALTIMETER.x, ALTIMETER.y)
	_centred(at + Vector2(0, 57), "%d" % roundi(v.subscale), 22, INK, 200, _needles)
	_needle(ALTIMETER, fposmod(v.altitude / 10000.0, 1.0) * TAU, 0.50, 15)
	_needle(ALTIMETER, fposmod(v.altitude / 1000.0, 1.0) * TAU, 0.88, 8)

	_needle(LOAD, _load_angle(v.least), 0.78, 5, Color(0.85, 0.15, 0.10))
	_needle(LOAD, _load_angle(v.most), 0.78, 5, Color(0.85, 0.15, 0.10))
	_needle(LOAD, _load_angle(v.load), 0.80, 7)

	_needle(ELECTRONIC, _vane_angle(clampf(v.vario, -5.2, 5.2)), 0.92, 7, Color(1.0, 0.45, 0.08))
	at = pixels(ELECTRONIC.x, ELECTRONIC.y)
	_needles.draw_circle(at, 48, Color(0.02, 0.05, 0.03), true, -1, true)
	_centred(at + Vector2(0, 13), "%+.1f" % v.mean, 38, GLOW, 120, _needles)
	_centred(at + Vector2(0, 36), "20 s", 15, GLOW, 120, _needles)

	_needle(CLOCK, v.hour / 12.0 * TAU, 0.52, 9)
	_needle(CLOCK, fposmod(v.hour, 1.0) * TAU, 0.82, 6)

	# A tube that curves upwards: the ball lies lower in its middle.
	var tube := _on_board(BALL)
	var middle := tube.get_center()
	for side in [-1.0, 1.0]:
		var x: float = middle.x + side * 30.0
		_needles.draw_line(Vector2(x, tube.position.y), Vector2(x, tube.end.y), Color(0.1, 0.1, 0.1), 3)
	_needles.draw_circle(Vector2(middle.x + v.ball * (tube.size.x / 2 - 22), middle.y), 20, Color(0.03, 0.03, 0.03), true, -1, true)

	var screen := _on_board(SCREEN)
	var flown := int(v.flown)
	var left := screen.position + Vector2(12, 0)
	var line := Words.say("OUTSIDE %+d °C     FLIGHT %d:%02d:%02d", [roundi(v.temperature), flown / 3600, flown / 60 % 60, flown % 60])
	_text(left + Vector2(0, 44), line, 25, GLOW)
	_text(left + Vector2(0, 92), v.settings, 25, GLOW)


# --- Drawing --------------------------------------------------------------------------------------------

static func _way(angle: float) -> Vector2:
	return Vector2(sin(angle), -cos(angle))


## A part of the board given in metres, `y` being its lower side.
static func _on_board(part: Rect2) -> Rect2:
	return Rect2(pixels(part.position.x, part.position.y + part.size.y), part.size * FINE)


func _mark(dial: Vector3, angle: float, color: Color, width: float, from: float) -> void:
	var at := pixels(dial.x, dial.y)
	draw_line(at + _way(angle) * dial.z * FINE * from, at + _way(angle) * dial.z * FINE * 0.985, color, width, true)


func _band(dial: Vector3, from: float, to: float, color: Color, where: float, width: float) -> void:
	draw_arc(pixels(dial.x, dial.y), dial.z * FINE * where, from - PI / 2, to - PI / 2, 48, color, width, true)


func _number(dial: Vector3, angle: float, text: String, height: int, where: float) -> void:
	_centred(pixels(dial.x, dial.y) + _way(angle) * dial.z * FINE * where + Vector2(0, height * 0.36), text, height, INK)


func _centred(at: Vector2, text: String, height: int, color: Color, width := 400.0, on: Control = self) -> void:
	on.draw_string(get_theme_default_font(), at - Vector2(width / 2, 0), text, HORIZONTAL_ALIGNMENT_CENTER, width, height, color)


func _text(at: Vector2, text: String, height: int, color: Color) -> void:
	_needles.draw_string(get_theme_default_font(), at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, height, color)


func _needle(dial: Vector3, angle: float, length: float, width: float, color := Color(0.96, 0.95, 0.90)) -> void:
	var at := pixels(dial.x, dial.y)
	var out := _way(angle)
	var side := out.orthogonal() * width / 2
	var reach := dial.z * FINE * length
	# Narrows to a point, with a tail that balances it.
	var points: PackedVector2Array = [at - out * reach * 0.22 - side, at + out * reach * 0.8 - side, at + out * reach, at + out * reach * 0.8 + side, at - out * reach * 0.22 + side]
	_needles.draw_colored_polygon(points, color)
	_needles.draw_circle(at, width * 1.2, color, true, -1, true)
	_needles.draw_circle(at, width * 0.45, Color(0.12, 0.12, 0.12), true, -1, true)
