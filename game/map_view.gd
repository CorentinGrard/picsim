class_name MapView
extends Control
## A relief map of the land that is open, with airfields, the wind and the way of a flight. The mouse pulls it, and its wheel
## makes it larger. `WorldMap` is the one where the start is chosen.

## So many units of the page for the widest and the narrowest view, metres across.
const NEAREST := 4000.0
const FARTHEST := 200000.0

var land: Land
## Each has a `title`, `at`, and `runways` with their `ends`. The chosen one is yellow.
var fields: Array = []
var field := {}
## Latitude and longitude of a start in the sky, or nothing.
var in_sky := []
## Whether names are written.
var named := true
## Whether the mouse moves it.
var moves := false
## Where the wind comes from, degrees, and whether it is drawn over the airfield.
var wind_from := -1.0
## The way of a flight: latitudes and longitudes.
var way := PackedVector2Array()
## The middle of the map: latitude and longitude, and how much is seen from left to right, metres.
var middle := [0.0, 0.0]
var across := 60000.0
var _relief := ColorRect.new()
var _marks := Control.new()
var _shader: ShaderMaterial
## Summits, with their heights, found once.
var _summits := {}


func _init(corners := Vector4.ZERO) -> void:
	clip_contents = true
	_shader = relief_of(_relief, corners)
	for part: Control in [_relief, _marks]:
		part.set_anchors_preset(Control.PRESET_FULL_RECT)
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(part)
	_marks.draw.connect(_draw_marks)
	resized.connect(refresh)


## Lets a piece draw heights in the colours of the map.
static func relief_of(piece: Control, corners: Vector4) -> ShaderMaterial:
	var made := Look.rounded(piece, corners, Look.RELIEF)
	var stops: Array = Look.LAND.values()
	made.set_shader_parameter("stops", stops.map(func(c: Color) -> Vector4: return Vector4(c.r, c.g, c.b, 1.0)))
	made.set_shader_parameter("levels", PackedFloat32Array(Look.LAND.keys()))
	made.set_shader_parameter("sea", Look.MAP.sea)
	return made


func use(new_land: Land) -> void:
	land = new_land
	_shader.set_shader_parameter("heights", land.texture)
	refresh()


## Shows this place in the middle, and so many metres from left to right.
func look_at_place(place: Array, metres: float) -> void:
	middle = place
	across = metres
	refresh()


## Shows all of the way, with some room around it.
func look_at_way() -> void:
	if way.is_empty():
		return
	var low := way[0]
	var high := way[0]
	for p in way:
		low = low.min(p)
		high = high.max(p)
	var span := Places.metres([low.x, low.y], [high.x, high.y])
	middle = [(low.x + high.x) / 2.0, (low.y + high.y) / 2.0]
	across = maxf(maxf(span.x, span.y * size.x / maxf(size.y, 1.0)) * 1.35, 14000.0)
	refresh()


func refresh() -> void:
	if land == null or land.texture == null or size.x < 2.0:
		return
	var whole := land.metres_wide(middle[0])
	var wide := Vector2(across / whole, 0.0)
	# The map keeps the shape of the land.
	wide.y = wide.x * land.corners.size.x / land.corners.size.y * size.y / size.x
	_shader.set_shader_parameter("from", land.on_map(middle) - wide / 2.0)
	_shader.set_shader_parameter("wide", wide)
	_shader.set_shader_parameter("metres", whole / land.width)
	_marks.queue_redraw()


## Where a place is in this picture.
func spot(place: Array) -> Vector2:
	var whole := land.metres_wide(middle[0])
	var off := (Land.flat(place) - Land.flat(middle)) / land.corners.size.x * whole
	return size / 2.0 + off * size.x / across


func _place_of(at: Vector2) -> Array:
	var off := (at - size / 2.0) * across / size.x
	return Land.moved(middle, Vector2(off.x, -off.y))


func _gui_input(event: InputEvent) -> void:
	if not moves or land == null:
		return
	if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
		look_at_place(_place_of(size / 2.0 - event.relative), across)
		accept_event()
	elif event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP: _enlarge(0.8, event.position)
			MOUSE_BUTTON_WHEEL_DOWN: _enlarge(1.25, event.position)
			_: return
		accept_event()


## What is under the mouse stays there.
func _enlarge(factor: float, around: Vector2) -> void:
	var there := _place_of(around)
	across = clampf(across * factor, NEAREST, FARTHEST)
	var off := (around - size / 2.0) * across / size.x
	middle = Land.moved(there, Vector2(-off.x, off.y))
	refresh()


func _draw_marks() -> void:
	if land == null or land.texture == null:
		return
	if named:
		for place: Dictionary in Places.KNOWN:
			_draw_place(place)
	if way.size() > 1:
		var line := PackedVector2Array()
		for p in way:
			line.append(spot([p.x, p.y]))
		_marks.draw_polyline(line, Color.WHITE, 7.0, true)
		_marks.draw_polyline(line, Look.MAP.way, 3.6, true)
		_marks.draw_circle(line[0], 8.0, Look.MAP.ink, true, -1.0, true)
		_marks.draw_circle(line[0], 5.8, Look.NEXT, true, -1.0, true)
	for one: Dictionary in fields:
		if one != field:
			_draw_field(one)
	if not field.is_empty():
		_draw_field(field)
	if not in_sky.is_empty():
		draw_glider(_marks, spot(in_sky), 1.6)
	if wind_from >= 0.0 and not (field.is_empty() and in_sky.is_empty()):
		draw_wind(_marks, spot(in_sky if field.is_empty() else field.at), wind_from)


## An arrow that blows towards a point.
static func draw_wind(on: Control, at: Vector2, wind_from: float) -> void:
	var from := Vector2.UP.rotated(deg_to_rad(wind_from))
	var tip := at + from * 44.0
	var tail := tip + from * 46.0
	var aside := from.orthogonal() * 10.0
	on.draw_line(tail, tip, Look.MAP.ink, 5.0, true)
	on.draw_polyline([tip + from * 13.0 + aside, tip, tip + from * 13.0 - aside], Look.MAP.ink, 5.0, true)


## A glider seen from above, on a yellow disc: a flight begins in the sky here.
static func draw_glider(on: Control, at: Vector2, larger := 1.0) -> void:
	on.draw_circle(at, 15.0 * larger, Look.MAP.ink, true, -1.0, true)
	on.draw_circle(at, 13.2 * larger, Look.NEXT, true, -1.0, true)
	for part: Array in [[Vector2(0, -7), Vector2(0, 7.5), 2.2], [Vector2(-10, -2), Vector2(10, -2), 2.4], [Vector2(-3, 7), Vector2(3, 7), 1.8]]:
		on.draw_line(at + part[0] * larger, at + part[1] * larger, Look.MAP.ink, part[2] * larger, true)


## A runway has its true direction, but not its true size.
static func draw_runway(on: Control, at: Vector2, runway: Dictionary, half: float) -> void:
	var along := (Places.metres(runway.ends[0], runway.ends[1]) * Vector2(1, -1)).normalized() * half
	for how: Array in [[Look.MAP.ink, 5.5], [Color.WHITE, 2.7]]:
		on.draw_line(at - along, at + along, how[0], 2.0 * how[1], true)
		for end: Vector2 in [at - along, at + along]:
			on.draw_circle(end, how[1], how[0], true, -1.0, true)


func _draw_place(place: Dictionary) -> void:
	var there: Array = place.at
	var words: String = place.name
	if place.has("summit"):
		if not _summits.has(place.name):
			_summits[place.name] = land.summit(there, 1500.0)
		there = _summits[place.name]
		words = "▲ %s %s" % [place.name, Words.number(there[2])]
	var inside := land.on_map(there)
	if inside.x < 0.0 or inside.y < 0.0 or inside.x > 1.0 or inside.y > 1.0:
		return
	_write(spot(there) + Vector2(6, 16), words, 15, Look.MAP.soft, 0.55)


func _draw_field(one: Dictionary) -> void:
	var at := spot(one.at)
	if not Rect2(Vector2.ZERO, size).grow(30.0).has_point(at):
		return
	var here: bool = one == field and named
	if here:
		_marks.draw_circle(at, 22.0, Look.MAP.ink, true, -1.0, true)
		_marks.draw_circle(at, 20.0, Look.NEXT, true, -1.0, true)
	draw_runway(_marks, at, one.runways[0], 11.0 if named else 20.0)
	if named:
		var letters := 21 if here else 16
		var wide := Look.STRONG.get_string_size(one.title, HORIZONTAL_ALIGNMENT_LEFT, -1, letters).x
		var beside := 30.0 if here else 20.0
		# On the other side where it would leave the map.
		var x := at.x + beside if at.x + beside + wide < size.x - 8.0 else at.x - beside - wide
		_write(Vector2(x, at.y + letters * 0.34), one.title, letters, Look.MAP.ink, 1.0)


func _write(at: Vector2, words: String, letters: int, color: Color, halo: float) -> void:
	_marks.draw_string_outline(Look.STRONG, at, words, HORIZONTAL_ALIGNMENT_LEFT, -1, letters, 6, Color(1, 1, 1, 0.75 * halo))
	_marks.draw_string(Look.STRONG, at, words, HORIZONTAL_ALIGNMENT_LEFT, -1, letters, color)
