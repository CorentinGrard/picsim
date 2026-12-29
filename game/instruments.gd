class_name Instruments
extends Control
## The faces of the instruments that a panel holds, drawn into one picture, each in a cell of its own. `Dial` puts one of them
## into a hole of a board, so any instrument fits wherever a hole has its size.
##
## They show what `instruments.rs` works out, late and with their errors, never the truth.
##
## A face is called like its instrument, followed by its unit if that is not the usual one: "altimeter" or "altimeter@ft".

const CELL := 384
const ACROSS := 4
## Radius of a round face, pixels.
const ROUND := 184.0
## Every instrument there is: what the player reads, and the holes that it is made for (millimetres). The flight computer is on an
## arm beside the board, and draws its picture by itself (see `FlightComputer`).
## `about` says what it is good for. Those that `sound` hold the beeping of an electric variometer.
const KINDS := {
	airspeed = {name = "Airspeed", made = ["80"], about = "The speed that the wing feels. High up, the true speed is higher."},
	altimeter = {name = "Altimeter", made = ["80"], about = "Height by the pressure of the air. Page up and Page down set that of today."},
	vane = {name = "Vane variometer", made = ["80"], about = "Rising and sinking air, some 3 s late. Works without electricity."},
	indicator = {name = "Electric vario", made = ["80"], sound = true, about = "Rising and sinking air, almost at once, with sound."},
	electronic = {name = "Electric vario with mean", made = ["80"], sound = true, about = "Rising and sinking air, almost at once, with sound. In the middle, its mean over 20 s."},
	averager = {name = "Digital vario", made = ["80"], sound = true, about = "The mean over 20 s, which tells what a thermal is worth. With sound."},
	ball = {name = "Slip ball", made = ["57"], about = "Shows whether you slip. Step on the pedal at the side of the ball."},
	load = {name = "Load factor", made = ["57", "52"], about = "How many times your weight you feel now, and the most and the least so far."},
	clock = {name = "Clock", made = ["57", "52"], about = "The time of the day, UTC."},
	thermometer = {name = "Thermometer", made = ["57", "52"], about = "The air outside. Below 0 °C, drops freeze on the wing."},
	logger = {name = "Flight recorder", made = ["80x59"], about = "Records the flight. It shows how long you have flown, the flaps and the wheel."},
	computer = {name = "Flight computer", made = ["arm"], about = "The real program that glider pilots use. It knows only what instruments measure."},
}
## Those that are square, with their height compared with their width. The plate with the speeds is not an instrument: every
## glider must carry it, so no panel can leave it out.
const SQUARE := {logger = 0.7375, plate = 0.44}

const INK := Color(0.93, 0.93, 0.90)
const FACE := Color(0.022, 0.022, 0.024)
const GLOW := Color(0.62, 0.95, 0.70)
const DIM := Color(0.62, 0.62, 0.60)
const NEEDLE := Color(0.97, 0.96, 0.92)
const LETTERS: Font = preload("res://fonts/Barlow-Medium.ttf")
const FIGURES: Font = preload("res://fonts/Barlow-SemiBold.ttf")

var marks := {}
var glider := ""
var heaviest := 0.0
## The faces that are drawn, in the order of their cells.
var used: Array[String] = []
var _values := {}
var _top_speed := 300.0
var _moving := Control.new()
## Where things are drawn now: the middle, and the radius.
var _on: Control = self
var _at := Vector2.ZERO
var _r := ROUND


func _init() -> void:
	_moving.draw.connect(_draw_moving)
	add_child(_moving)


## Draws these faces from now on, each once.
func use(faces: Array[String]) -> void:
	used.clear()
	for face in faces:
		if not used.has(face):
			used.append(face)
	size = picture_size()
	_moving.size = size
	queue_redraw()
	_moving.queue_redraw()


## No larger than the faces need, pixels.
func picture_size() -> Vector2i:
	return Vector2i(ACROSS, maxi(ceili(used.size() / float(ACROSS)), 1)) * CELL


static func kind_of(face: String) -> String:
	return face.get_slice("@", 0)


## The units that an instrument can have, the usual one first. Only an empty one if there is no choice.
static func units_of(kind: String) -> Array:
	return KINDS.get(kind, {}).get("units", [""])


static func face_of(kind: String, unit: String) -> String:
	var units := units_of(kind)
	return kind if not unit in units or unit == units[0] else kind + "@" + unit


## `hole` is where it is: where there is nothing, a hole needs a plate, and an arm goes.
static func name_of(kind: String, hole := "") -> String:
	return KINDS[kind].name if KINDS.has(kind) else "Nothing" if hole == "arm" else "Blank plate"


static func about(kind: String, hole := "") -> String:
	return KINDS[kind].about if KINDS.has(kind) else "Room for a flight computer. Without one, you see more of the land." if hole == "arm" else "Closes the hole."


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


## `extra` holds the hour, the seconds flown, and what the flaps and the wheel are set to, as words.
func show_values(instruments: Dictionary, extra: Dictionary) -> void:
	_values = extra
	_values.merge(instruments)
	_moving.queue_redraw()


## Where a face is in the picture, pixels.
func region(face: String) -> Rect2:
	var i := used.find(face)
	var middle := (Vector2(i % ACROSS, i / ACROSS) + Vector2(0.5, 0.5)) * CELL
	var half := Vector2(ROUND, ROUND * SQUARE.get(kind_of(face), 1.0))
	return Rect2(middle - half, 2.0 * half)


func _go_to(face: String, on: Control) -> void:
	_on = on
	_at = region(face).get_center()


# --- What never moves -----------------------------------------------------------------------------------

func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), FACE)
	if marks.is_empty():
		return
	for face in used:
		_go_to(face, self)
		call("_face_" + kind_of(face))


## Angles are clockwise from the top.
func _airspeed_angle(kmh: float) -> float:
	const FIRST := 40.0
	if kmh < FIRST:
		return deg_to_rad(kmh / FIRST * 22.0)
	return deg_to_rad(22.0 + (minf(kmh, _top_speed) - FIRST) / (_top_speed - FIRST) * 315.0)


func _face_airspeed() -> void:
	if marks.has("flaps_from"):
		_band(_airspeed_angle(marks.flaps_from), _airspeed_angle(marks.flaps_to), Color(0.9, 0.9, 0.9), 0.82, 0.045)
	_band(_airspeed_angle(marks.slow), _airspeed_angle(marks.rough), Color(0.10, 0.62, 0.22), 0.94, 0.10)
	_band(_airspeed_angle(marks.rough), _airspeed_angle(marks.never), Color(0.92, 0.74, 0.05), 0.94, 0.10)
	for kmh in range(40, int(_top_speed) + 1, 5):
		_mark(_airspeed_angle(kmh), 0.022 if kmh % 10 else 0.034, 0.91 if kmh % 10 else 0.85)
	var step := 20 if _top_speed <= 220.0 else 50
	for kmh in range(60 if step == 20 else 50, int(_top_speed) + 1, step):
		_number(_airspeed_angle(kmh), str(kmh), 0.225, 0.665)
	_mark(_airspeed_angle(marks.never), 0.07, 0.75, Color(0.90, 0.08, 0.06))
	# Lowest speed for the approach, heavy and in calm air.
	var out := _way(_airspeed_angle(marks.approach))
	var at := _at + out * _r * 0.81
	draw_colored_polygon([at + out * 0.085 * _r, at + (out.orthogonal() * 0.075 - out * 0.06) * _r, at - (out.orthogonal() * 0.075 + out * 0.06) * _r], Color(0.95, 0.80, 0.05))
	_words(Vector2(0, 0.38), "km/h", 0.15)


static func _climb_angle(climb: float) -> float:
	return deg_to_rad(-90.0 + climb / 5.0 * 150.0)


func _climbs(numbers: float, where: float) -> void:
	for tenth in range(-50, 51, 5):
		_mark(_climb_angle(tenth / 10.0), 0.022 if tenth % 10 else 0.036, 0.87 if tenth % 10 else 0.80)
	for climb in range(-5, 6):
		_number(_climb_angle(climb), str(absi(climb)), numbers, where)


func _face_vane() -> void:
	_climbs(0.25, 0.61)
	_words(Vector2(0, -0.22), "m/s", 0.145)
	_words(Vector2(0, 0.33), "0.45 l", 0.105, DIM)


func _face_electronic() -> void:
	_band(_climb_angle(0.0), _climb_angle(5.0), Color(0.10, 0.42, 0.18), 0.955, 0.05)
	_climbs(0.20, 0.68)


## The same, for a unit whose mean stands elsewhere.
func _face_indicator() -> void:
	_band(_climb_angle(0.0), _climb_angle(5.0), Color(0.10, 0.42, 0.18), 0.955, 0.05)
	_climbs(0.25, 0.61)
	_words(Vector2(0, -0.22), "m/s", 0.145)
	_words(Vector2(0, 0.33), "VARIO", 0.105, DIM)


func _face_averager() -> void:
	_plate_with_rim(Rect2(-0.74, -0.40, 1.48, 0.62), Color(0.045, 0.075, 0.055))
	_words(Vector2(0, -0.56), "VARIO  m/s", 0.125, DIM)
	_words(Vector2(-0.30, 0.42), "20 s", 0.125, DIM)
	# Two knobs, which don't turn yet.
	for x: float in [-0.30, 0.30]:
		_disc(Vector2(x, 0.66), 0.165, Color(0.01, 0.01, 0.01))
		_disc(Vector2(x, 0.655), 0.145, Color(0.11, 0.11, 0.115))
		_line(Vector2(x, 0.655), Vector2(x + 0.055, 0.54), 0.03, INK)
	_words(Vector2(0.30, 0.42), "VOL", 0.125, DIM)


func _face_altimeter() -> void:
	for mark in 50:
		_mark(mark / 50.0 * TAU, 0.022 if mark % 5 else 0.036, 0.91 if mark % 5 else 0.84)
	for digit in 10:
		_number(digit / 10.0 * TAU, str(digit), 0.28, 0.66)
	_words(Vector2(0, -0.25), "× 100 m", 0.125)
	_plate_with_rim(Rect2(-0.27, 0.25, 0.54, 0.21), Color(0.10, 0.10, 0.10))


static func _load_angle(g: float) -> float:
	return deg_to_rad(-90.0 + (clampf(g, -4.5, 8.0) - 1.0) * 26.0)


func _face_load() -> void:
	for g in range(-4, 9):
		_mark(_load_angle(g), 0.036, 0.82)
		if g % 2 == 0 and g > -4:
			_number(_load_angle(g), str(g), 0.27, 0.59)
	_words(Vector2(0.24, 0.42), "g", 0.23)


func _face_clock() -> void:
	for minute in 60:
		_mark(minute / 60.0 * TAU, 0.022 if minute % 5 else 0.045, 0.92 if minute % 5 else 0.83)
	for hour in [3, 6, 9, 12]:
		_number(hour / 12.0 * TAU, str(hour), 0.27, 0.62)
	_words(Vector2(0, -0.24), "UTC", 0.15, DIM)


## Degrees on both sides of the lowest point of the tube.
const TUBE := 20.0
## Its radius, and how far its middle is above that of the face.
const BENT := 1.75


func _face_ball() -> void:
	for wide: Array in [[0.46, Color(0.005, 0.005, 0.005)], [0.37, Color(0.70, 0.75, 0.52)], [0.12, Color(0.80, 0.85, 0.63)]]:
		draw_arc(_at - Vector2(0, BENT * _r), BENT * _r, PI / 2 - deg_to_rad(TUBE), PI / 2 + deg_to_rad(TUBE), 40, wide[1], wide[0] * _r, true)
	for side: float in [-1.0, 1.0]:
		var out := _way(PI + side * 0.115)
		var middle := _at - Vector2(0, BENT * _r)
		draw_line(middle + out * (BENT - 0.20) * _r, middle + out * (BENT + 0.20) * _r, Color(0.06, 0.06, 0.06), 0.035 * _r, true)


static func _degree_angle(celsius: float) -> float:
	return deg_to_rad(clampf(celsius, -42.0, 52.0) / 50.0 * 145.0)


func _face_thermometer() -> void:
	for degrees in range(-40, 51, 5):
		_mark(_degree_angle(degrees), 0.022 if degrees % 10 else 0.036, 0.90 if degrees % 10 else 0.83)
	for degrees in range(-40, 51, 20):
		_number(_degree_angle(degrees), str(degrees), 0.25, 0.60)
	_words(Vector2(0, 0.50), "°C", 0.21)


func _face_logger() -> void:
	draw_rect(region("logger"), Color(0.06, 0.062, 0.066))
	_plate_with_rim(Rect2(-0.90, -0.60, 1.80, 0.90), Color(0.02, 0.05, 0.03))
	for i in 4:
		var x := -0.66 + 0.44 * i
		draw_rect(Rect2(_at + Vector2(x - 0.15, 0.44) * _r, Vector2(0.30, 0.17) * _r), Color(0.01, 0.01, 0.01))
		draw_rect(Rect2(_at + Vector2(x - 0.135, 0.44) * _r, Vector2(0.27, 0.145) * _r), Color(0.13, 0.133, 0.14))


## What must be in sight of the pilot, on a plate.
func _face_plate() -> void:
	draw_rect(region("plate"), Color(0.72, 0.72, 0.70))
	draw_rect(region("plate").grow(-0.03 * _r), Color(0.08, 0.08, 0.08), false, 0.012 * _r)
	var dark := Color(0.05, 0.05, 0.05)
	_words(Vector2(0, -0.15), glider, 0.185, dark, 1.86)
	_words(Vector2(0, 0.08), Words.say("Never exceed %d km/h", marks.never), 0.15, dark, 1.86)
	_words(Vector2(0, 0.28), Words.say("Rough air %d km/h   Max %d kg", [marks.rough, heaviest]), 0.135, dark, 1.86)


# --- What moves -----------------------------------------------------------------------------------------

func _draw_moving() -> void:
	if _values.is_empty() or marks.is_empty():
		return
	for face in used:
		_go_to(face, _moving)
		if has_method("_show_" + kind_of(face)):
			call("_show_" + kind_of(face), _values)


func _show_airspeed(v: Dictionary) -> void:
	_needle(_airspeed_angle(v.airspeed), 0.88, 0.075)


func _show_vane(v: Dictionary) -> void:
	_needle(_climb_angle(v.vane), 0.84, 0.075)


func _show_indicator(v: Dictionary) -> void:
	_needle(_climb_angle(clampf(v.vario, -5.2, 5.2)), 0.84, 0.075, Color(1.0, 0.45, 0.08))


func _show_electronic(v: Dictionary) -> void:
	_needle(_climb_angle(clampf(v.vario, -5.2, 5.2)), 0.93, 0.065, Color(1.0, 0.45, 0.08))
	_disc(Vector2.ZERO, 0.43, Color(0.02, 0.05, 0.03))
	_words(Vector2(0, 0.115), "%+.1f" % v.mean, 0.34, GLOW)
	_words(Vector2(0, 0.32), "20 s", 0.135, GLOW)


func _show_averager(v: Dictionary) -> void:
	_words(Vector2(0, 0.09), "%+.1f" % v.mean, 0.56, GLOW)


func _show_altimeter(v: Dictionary) -> void:
	_words(Vector2(0, 0.415), "%d" % roundi(v.subscale), 0.175)
	_needle(fposmod(v.altitude / 10000.0, 1.0) * TAU, 0.52, 0.12)
	_needle(fposmod(v.altitude / 1000.0, 1.0) * TAU, 0.89, 0.065)


func _show_load(v: Dictionary) -> void:
	_needle(_load_angle(v.least), 0.80, 0.055, Color(0.85, 0.15, 0.10))
	_needle(_load_angle(v.most), 0.80, 0.055, Color(0.85, 0.15, 0.10))
	_needle(_load_angle(v.load), 0.82, 0.075)


func _show_clock(v: Dictionary) -> void:
	_needle(v.hour / 12.0 * TAU, 0.54, 0.10)
	_needle(fposmod(v.hour, 1.0) * TAU, 0.84, 0.065)


func _show_ball(v: Dictionary) -> void:
	var middle := _at - Vector2(0, BENT * _r)
	var place: Vector2 = middle + _way(PI - v.ball * deg_to_rad(TUBE - 7.0)) * BENT * _r
	_moving.draw_circle(place, 0.165 * _r, Color(0.02, 0.02, 0.02), true, -1, true)
	_moving.draw_circle(place + Vector2(-0.05, -0.06) * _r, 0.035 * _r, Color(0.5, 0.5, 0.5), true, -1, true)


func _show_thermometer(v: Dictionary) -> void:
	_needle(_degree_angle(v.temperature), 0.82, 0.08)


func _show_logger(v: Dictionary) -> void:
	var flown := int(v.flown)
	var hour := int(v.hour * 3600.0)
	var lines := ["UTC %02d:%02d" % [hour / 3600 % 24, hour / 60 % 60], Words.say("FLIGHT %d:%02d:%02d", [flown / 3600, flown / 60 % 60, flown % 60]), v.settings]
	for i in lines.size():
		_moving.draw_string(LETTERS, _at + Vector2(-0.82, -0.36 + 0.27 * i) * _r, lines[i], HORIZONTAL_ALIGNMENT_LEFT, 1.64 * _r, roundi(0.205 * _r), GLOW)


# --- Drawing --------------------------------------------------------------------------------------------
# Lengths are compared with the radius of the face.

static func _way(angle: float) -> Vector2:
	return Vector2(sin(angle), -cos(angle))


func _mark(angle: float, wide: float, from: float, color := INK) -> void:
	_on.draw_line(_at + _way(angle) * _r * from, _at + _way(angle) * _r * 0.985, color, wide * _r, true)


func _band(from: float, to: float, color: Color, where: float, wide: float) -> void:
	_on.draw_arc(_at, _r * where, from - PI / 2, to - PI / 2, 64, color, wide * _r, true)


func _disc(at: Vector2, radius: float, color: Color) -> void:
	_on.draw_circle(_at + at * _r, radius * _r, color, true, -1, true)


func _line(from: Vector2, to: Vector2, wide: float, color: Color) -> void:
	_on.draw_line(_at + from * _r, _at + to * _r, color, wide * _r, true)


func _plate_with_rim(where: Rect2, color: Color) -> void:
	var part := Rect2(_at + where.position * _r, where.size * _r)
	_on.draw_rect(part.grow(0.025 * _r), Color(0.004, 0.004, 0.004))
	_on.draw_rect(part, color)


func _number(angle: float, text: String, tall: float, where: float) -> void:
	_words(_way(angle) * where + Vector2(0, tall * 0.36), text, tall, INK, 2.0, FIGURES)


func _words(at: Vector2, text: String, tall: float, color := INK, wide := 2.0, font := LETTERS) -> void:
	var size := roundi(tall * _r)
	# Smaller if it is too long, instead of cut.
	var long := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	if long > wide * _r:
		size = floori(size * wide * _r / long)
	_on.draw_string(font, _at + (at - Vector2(wide / 2.0, 0)) * _r, text, HORIZONTAL_ALIGNMENT_CENTER, wide * _r, size, color)


## Narrows to a point, with a tail that balances it, and throws a faint shadow on the face.
func _needle(angle: float, length: float, wide: float, color := NEEDLE) -> void:
	var out := _way(angle)
	var side := out.orthogonal() * wide / 2.0 * _r
	var reach := length * _r
	var points: PackedVector2Array = [-out * reach * 0.24 - side, out * reach * 0.80 - side * 0.72, out * reach, out * reach * 0.80 + side * 0.72, -out * reach * 0.24 + side]
	for layer: Array in [[Vector2(0.012, 0.035), Color(0, 0, 0, 0.45)], [Vector2.ZERO, color]]:
		var moved := PackedVector2Array()
		for point in points:
			moved.append(_at + point + layer[0] * _r)
		_on.draw_colored_polygon(moved, layer[1])
		_on.draw_circle(_at + layer[0] * _r, wide * 1.15 * _r, layer[1], true, -1, true)
	_on.draw_circle(_at, wide * 0.72 * _r, Color(0.10, 0.10, 0.105), true, -1, true)
