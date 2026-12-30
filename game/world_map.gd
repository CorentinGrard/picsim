class_name WorldMap
extends Control
## The whole earth down to single runways, with the land that can be downloaded and that which is on this computer already.
## The mouse pulls the map, and its wheel makes it larger. A click chooses an airfield, or any place.

## `field` is empty where there is no airfield.
signal chosen(place: Array, field: Dictionary)
## Another part of the earth is seen.
signal moved

## Coasts, lakes and borders. See tools/world.py.
const FILE := "res://world/world.bin"
const EARTH := 40075017.0
## The least that is seen from left to right, metres.
const NEAREST := 5000.0
## Up to so many metres from left to right, airfields are drawn, and their names. Names of countries are drawn above that.
const DOTS := 900000.0
const NAMES := 260000.0
## The same for runways in their true direction, and for summits and towns.
const RUNWAYS := 130000.0
const SQUARES := 1 << Shelf.ZOOM

static var _earth := {}

var catalogue: Catalogue
var shelf: Shelf
var fetcher: Fetcher
## Airfields: `title` and `at`. The chosen one is yellow.
var fields: Array[Dictionary] = []
var field := {}
var place := []
## Where the wind comes from at the chosen place, degrees, or less than 0.
var wind_from := -1.0
## Names of the squares that are framed, and how far they go around the place, metres, or 0.
var names: Array = []
var reach := 0.0
## The middle of the map on Mercator's square map, and the width of the whole earth, pixels.
var middle := Vector2(0.5, 0.4)
var side := 1000.0
var _ground := Control.new()
var _reliefs: Array[ColorRect] = []
## The land that is open, whose relief is known best, with the names of its squares and who made it.
var _land: Land
var _open := {}
var _open_credits := []
var _finest: ColorRect
var _summits := {}
var _marks := Control.new()
var _of: Catalogue
var _pressed := Vector2.INF
## The place to look at and how far around it, metres, until the player moves the map: its size may not be known yet.
var _wanted := []


func _init() -> void:
	clip_contents = true
	for part: Control in [_ground, _marks]:
		part.set_anchors_preset(Control.PRESET_FULL_RECT)
		part.mouse_filter = Control.MOUSE_FILTER_IGNORE
		add_child(part)
	_ground.draw.connect(_draw_ground)
	_marks.draw.connect(_draw_marks)
	resized.connect(func() -> void:
		if _wanted.is_empty():
			refresh()
		else:
			look_at_place(_wanted[0], _wanted[1]))


static func _read_earth() -> void:
	if not _earth.is_empty():
		return
	var bytes := FileAccess.get_file_as_bytes(FILE).decompress_dynamic(-1, FileAccess.COMPRESSION_GZIP)
	if bytes.slice(0, 4).get_string_from_ascii() != "SSW1":
		return
	var at := 4
	for kind: String in ["land", "lakes", "coasts", "borders"]:
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		var length := bytes.decode_u32(at) * 8
		arrays[Mesh.ARRAY_VERTEX] = bytes.slice(at + 4, at + 4 + length).to_vector2_array()
		at += 4 + length
		var filled := kind in ["land", "lakes"]
		if filled:
			length = bytes.decode_u32(at) * 4
			arrays[Mesh.ARRAY_INDEX] = bytes.slice(at + 4, at + 4 + length).to_int32_array()
			at += 4 + length
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES if filled else Mesh.PRIMITIVE_LINES, arrays)
		_earth[kind] = mesh


func use(new_catalogue: Catalogue, new_shelf: Shelf, new_fetcher: Fetcher) -> void:
	catalogue = new_catalogue
	shelf = new_shelf
	fetcher = new_fetcher
	_read_earth()
	if _of != catalogue:
		_of = catalogue
		for old in _reliefs:
			old.queue_free()
		_reliefs.clear()
		for country in catalogue.countries:
			_add_relief(country, Catalogue.chart(country))
	show_what_is_here()


## The land that is open now: its relief covers that of the catalogue. `squares` is empty for loose tiles, which have none.
func open_land(land: Land, squares: Dictionary, credits_of_it: Array) -> void:
	_open_credits = credits_of_it
	_open = squares
	if land != _land:
		_land = land
		_summits.clear()
		if _finest:
			_finest.queue_free()
			_finest = null
		if land and land.texture:
			_finest = _new_relief(land.texture, land.corners, land.metres_wide(land_middle()[0]) / land.width)
	if _finest:
		_finest.material.set_shader_parameter("paler", ImageTexture.create_from_image(_only_open()))
	refresh()


## The middle of the open land.
func land_middle() -> Array:
	return Shelf.place_of(_land.corners.get_center())


## Hides what the relief shows around the squares that are open: it is known better, or at least evenly, from the catalogue.
func _only_open() -> Image:
	if _open.is_empty():
		return Image.create_empty(1, 1, false, Image.FORMAT_RF)
	# The edges of the relief lie on this grid.
	var fine := 1 << 13
	var first := Vector2i((_land.corners.position * fine).round())
	var on := Image.create_empty(maxi(roundi(_land.corners.size.x * fine), 1), maxi(roundi(_land.corners.size.y * fine), 1), false, Image.FORMAT_RF)
	on.fill(Color(1, 0, 0))
	var each := fine / SQUARES
	for name_of_it: String in _open:
		if shelf.whole.has(name_of_it):
			on.fill_rect(Rect2i(Shelf.at_of(name_of_it) * each - first, Vector2i(each, each)), Color(0, 0, 0))
	return on


## Land that is not on this computer is paler, and paler still where nobody can fly.
func show_what_is_here() -> void:
	for relief in _reliefs:
		var on: Rect2i = relief.get_meta("squares")
		var country: Catalogue.Country = relief.get_meta("country")
		var pale := Image.create_empty(on.size.x, on.size.y, false, Image.FORMAT_RF)
		for name_of_it: String in country.squares:
			var offered: bool = not country.squares[name_of_it].whole.is_empty()
			pale.set_pixelv(Shelf.at_of(name_of_it) - on.position, Color(0.0 if shelf.whole.has(name_of_it) else 0.42 if offered or shelf.coarse.has(name_of_it) else 0.78, 0, 0))
		relief.material.set_shader_parameter("paler", ImageTexture.create_from_image(pale))
	refresh()


func _add_relief(country: Catalogue.Country, chart: Dictionary) -> void:
	if chart.is_empty():
		return
	var on := Rect2(Vector2(chart.first) / SQUARES, Vector2(chart.size) / SQUARES)
	var relief := _new_relief(ImageTexture.create_from_image(chart.image), on, EARTH * cos(deg_to_rad(Shelf.place_of(on.get_center())[0])) / SQUARES / Catalogue.POINTS)
	relief.set_meta("country", country)
	relief.set_meta("squares", Rect2i(chart.first, chart.size))
	_reliefs.append(relief)
	if _finest:
		move_child(_finest, _marks.get_index() - 1)


## Heights drawn on this part of Mercator's square map, with points so many metres wide.
func _new_relief(heights: Texture2D, on: Rect2, metres: float) -> ColorRect:
	var relief := ColorRect.new()
	relief.set_anchors_preset(Control.PRESET_FULL_RECT)
	relief.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var shader := MapView.relief_of(relief, Vector4.ZERO)
	shader.set_shader_parameter("heights", heights)
	shader.set_shader_parameter("has_holes", true)
	shader.set_shader_parameter("elsewhere", Look.MAP.elsewhere)
	shader.set_shader_parameter("metres", metres)
	relief.set_meta("on", on)
	add_child(relief)
	move_child(relief, _marks.get_index())
	return relief


## Metres from left to right.
func across() -> float:
	return size.x / side * EARTH * cos(deg_to_rad(Shelf.place_of(middle)[0]))


func look_at_place(there: Array, metres: float) -> void:
	_wanted = [there, metres]
	middle = Land.flat(there)
	side = size.x / metres * EARTH * cos(deg_to_rad(there[0]))
	refresh()


## Shows all of these squares, with some room around them.
func look_at_squares(wanted: Array) -> void:
	if wanted.is_empty() or size.x < 2.0:
		return
	var all := Rect2(Vector2(Shelf.at_of(wanted[0])), Vector2.ONE)
	for name_of_it: String in wanted:
		all = all.merge(Rect2(Vector2(Shelf.at_of(name_of_it)), Vector2.ONE))
	_wanted = []
	middle = all.get_center() / SQUARES
	side = minf(size.x / all.size.x, size.y / all.size.y) * SQUARES * 0.6
	refresh()


func refresh() -> void:
	if catalogue == null or size.x < 2.0:
		return
	side = clampf(side, size.x, maxf(size.x / NEAREST * EARTH * cos(deg_to_rad(Shelf.place_of(middle)[0])), size.x))
	middle.x = fposmod(middle.x, 1.0)
	var room := minf(size.y / 2.0 / side, 0.5)
	middle.y = clampf(middle.y, room, 1.0 - room)
	for relief in _reliefs + ([_finest] if _finest else []):
		var on: Rect2 = relief.get_meta("on")
		var shader: ShaderMaterial = relief.material
		var from := middle - size / 2.0 / side - on.position
		# The short way around the earth.
		from.x -= roundf(from.x + size.x / 2.0 / side - on.size.x / 2.0)
		shader.set_shader_parameter("from", from / on.size)
		shader.set_shader_parameter("wide", size / side / on.size)
	_ground.queue_redraw()
	_marks.queue_redraw()
	moved.emit()


## Who made what is seen now of the land, each once.
func credits() -> Array:
	var found := []
	for country in catalogue.countries:
		if country.chart != "" and not country.chart in found and Rect2(Vector2.ZERO, size).intersects(_around(country.squares.keys())):
			found.append(country.chart)
	if _finest and Rect2(Vector2.ZERO, size).intersects(Rect2(_spot(_land.corners.position), _land.corners.size * side)):
		found.append_array(_open_credits.filter(func(line: String) -> bool: return not line in found))
	return found


## Larger or smaller, around the middle.
func enlarge(factor: float) -> void:
	_enlarge(factor, size / 2.0)


func show_the_earth() -> void:
	_wanted = []
	side = 0.0
	refresh()


## Where a point of Mercator's square map is in this picture.
func _spot(flat: Vector2) -> Vector2:
	var off := flat - middle
	off.x -= roundf(off.x)
	return size / 2.0 + off * side


func spot(there: Array) -> Vector2:
	return _spot(Land.flat(there))


func _flat_of(at: Vector2) -> Vector2:
	return middle + (at - size / 2.0) / side


func _gui_input(event: InputEvent) -> void:
	if catalogue == null:
		return
	if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
		_wanted = []
		middle -= event.relative / side
		if _pressed.distance_to(event.position) > 6.0:
			_pressed = Vector2.INF
		refresh()
	elif event is InputEventMouseButton:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP when event.pressed: _enlarge(1.25, event.position)
			MOUSE_BUTTON_WHEEL_DOWN when event.pressed: _enlarge(0.8, event.position)
			MOUSE_BUTTON_LEFT:
				if event.pressed:
					_pressed = event.position
				elif _pressed.is_finite():
					_click(event.position)
			_: return
	else:
		return
	accept_event()


## What is under the mouse stays there.
func _enlarge(factor: float, around: Vector2) -> void:
	_wanted = []
	var there := _flat_of(around)
	side = clampf(side * factor, size.x, maxf(size.x / NEAREST * EARTH * cos(deg_to_rad(Shelf.place_of(there)[0])), size.x))
	middle = there - (around - size / 2.0) / side
	refresh()


func _click(at: Vector2) -> void:
	if across() > DOTS:
		# From so far away, one chooses a country.
		for country in catalogue.countries:
			var whole := _whole_of(country)
			if not whole.is_empty() and _around(whole).grow(24.0).has_point(at):
				look_at_squares(whole)
				return
		_enlarge(3.0, at)
		return
	var best := {}
	var away := 24.0
	for one in fields:
		var off := spot(one.at).distance_to(at)
		if off < away:
			away = off
			best = one
	if not best.is_empty():
		chosen.emit(best.at, best)
		return
	var there := Shelf.place_of(_flat_of(at))
	there[1] = wrapf(there[1], -180.0, 180.0)
	if Shelf.is_place(there):
		chosen.emit(there, {})


static func _whole_of(country: Catalogue.Country) -> Array:
	return country.squares.keys().filter(func(name_of_it: String) -> bool: return not country.squares[name_of_it].whole.is_empty())


## Where a square is in this picture, or several.
func _box(name_of_it: String) -> Rect2:
	var wide := side / SQUARES
	return Rect2(_spot((Vector2(Shelf.at_of(name_of_it)) + Vector2(0.5, 0.5)) / SQUARES) - Vector2.ONE * wide / 2.0, Vector2.ONE * wide)


func _around(squares: Array) -> Rect2:
	var all := _box(squares[0])
	for name_of_it: String in squares:
		all = all.merge(_box(name_of_it))
	return all


func _draw_ground() -> void:
	_ground.draw_rect(Rect2(Vector2.ZERO, size), Look.MAP.sea)
	_draw_earth(_ground, [["land", Look.MAP.elsewhere], ["lakes", Look.MAP.sea], ["borders", Look.MAP.border], ["coasts", Look.MAP.coast]])


func _draw_earth(on: Control, kinds: Array) -> void:
	for kind: Array in kinds:
		if not _earth.has(kind[0]):
			continue
		# It goes on around the earth.
		for turn in [-1, 0, 1]:
			var from := size / 2.0 + (Vector2(turn, 0) - middle) * side
			if from.x < size.x and from.x + side > 0.0:
				on.draw_mesh(_earth[kind[0]], null, Transform2D(0.0, Vector2(side, side), 0.0, from), kind[1])


func _draw_marks() -> void:
	if catalogue == null or size.x < 2.0:
		return
	var seen := Rect2(Vector2.ZERO, size)
	var wide := side / SQUARES
	for country in catalogue.countries:
		for name_of_it: String in country.squares:
			var box := _box(name_of_it)
			if not seen.intersects(box):
				continue
			var offered: bool = not country.squares[name_of_it].whole.is_empty()
			if offered and wide > 14.0:
				_marks.draw_rect(box, Color(Look.MAP.ink, 0.22), false, 1.0)
	_draw_earth(_marks, [["borders", Look.MAP.border]])
	if across() > DOTS:
		_draw_countries()
		if place.size() == 2:
			_marks.draw_circle(spot(place), 7.0, Look.MAP.ink, true, -1.0, true)
			_marks.draw_circle(spot(place), 5.0, Look.NEXT, true, -1.0, true)
		return
	_draw_chosen(seen)
	for name_of_it: String in names:
		_draw_sign(name_of_it, seen)
	if place.size() == 2 and reach > 0.0 and is_finite(reach):
		_marks.draw_arc(spot(place), reach / across() * size.x, 0.0, TAU, 96, Color(Look.MAP.ink, 0.55), 1.6, true)
	_draw_fields(seen)


## A frame around the land of each country, and its name where there is room for it.
func _draw_countries() -> void:
	var taken: Array[Rect2] = []
	var boxes := {}
	for country in catalogue.countries:
		var whole := _whole_of(country)
		if not whole.is_empty():
			boxes[country] = _around(whole).grow(3.0)
			taken.append(boxes[country])
	for country: Catalogue.Country in boxes:
		var box: Rect2 = boxes[country]
		_marks.draw_rect(box, Look.MAP.ink, false, 5.0)
		_marks.draw_rect(box, Look.NEXT, false, 2.5)
		var words := Words.say(country.name)
		var takes := Look.STRONG.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 20)
		var level := box.get_center().y + 7.0
		for at: Vector2 in [Vector2(box.end.x + 9.0, level), Vector2(box.position.x - 9.0 - takes.x, level), Vector2(box.position.x, box.position.y - 8.0), Vector2(box.position.x, box.end.y + 21.0)]:
			var room := Rect2(at - Vector2(0, 17), Vector2(takes.x, 22))
			if not taken.any(func(other: Rect2) -> bool: return other.intersects(room)):
				taken.append(_write(at, words, 20))
				break


## One frame around all chosen squares.
func _draw_chosen(seen: Rect2) -> void:
	for how: Array in [[Look.MAP.ink, 6.0], [Look.NEXT, 3.2]]:
		for name_of_it: String in names:
			var box := _box(name_of_it)
			if not seen.grow(8.0).intersects(box):
				continue
			var at := Shelf.at_of(name_of_it)
			var corners: Array[Vector2] = [box.position, Vector2(box.end.x, box.position.y), box.end, Vector2(box.position.x, box.end.y)]
			var beside: Array[Vector2i] = [Vector2i.UP, Vector2i.RIGHT, Vector2i.DOWN, Vector2i.LEFT]
			for i in 4:
				if not Shelf.name_of(at + beside[i]) in names:
					_marks.draw_line(corners[i], corners[(i + 1) % 4], how[0], how[1], true)
					_marks.draw_circle(corners[i], how[1] / 2.0, how[0], true, -1.0, true)


## Whether a chosen square is there already, or on its way.
func _draw_sign(name_of_it: String, seen: Rect2) -> void:
	var box := _box(name_of_it)
	if box.size.x < 44.0 or not seen.intersects(box):
		return
	var sign_shown := "check" if shelf.whole.has(name_of_it) else "download" if fetcher and fetcher.is_wanted(name_of_it, false) else ""
	if sign_shown != "":
		var at := Vector2(box.end.x - 20.0, box.position.y + 20.0)
		_marks.draw_circle(at, 13.0, Look.MAP.ink, true, -1.0, true)
		_marks.draw_texture_rect(Look.icon(sign_shown), Rect2(at - Vector2(9, 9), Vector2(18, 18)), false)


func _draw_fields(seen: Rect2) -> void:
	var named := across() < NAMES
	var with_runways := across() < RUNWAYS
	var taken: Array[Rect2] = []
	var others := fields.filter(func(one: Dictionary) -> bool: return seen.has_point(spot(one.at)) and one != field)
	for one: Dictionary in others:
		if with_runways and one.has("runways"):
			MapView.draw_runway(_marks, spot(one.at), one.runways[0], 9.0)
			continue
		_marks.draw_circle(spot(one.at), 4.6, Look.MAP.ink, true, -1.0, true)
		_marks.draw_circle(spot(one.at), 2.9, Color.WHITE, true, -1.0, true)
	if place.size() == 2:
		var at := spot(place)
		if wind_from >= 0.0 and with_runways:
			MapView.draw_wind(_marks, at, wind_from)
		if field.is_empty():
			MapView.draw_glider(_marks, at)
			taken.append(Rect2(at - Vector2(16, 16), Vector2(32, 32)))
		else:
			var large := with_runways and field.has("runways")
			_marks.draw_circle(at, 20.0 if large else 11.0, Look.MAP.ink, true, -1.0, true)
			_marks.draw_circle(at, 18.0 if large else 9.0, Look.NEXT, true, -1.0, true)
			if large:
				MapView.draw_runway(_marks, at, field.runways[0], 11.0)
			taken.append(_write(_beside(at, field.title, others, 28.0 if large else 18.0), field.title, 21))
	if not named:
		return
	# The long runways first. Names never lie on each other.
	others.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return _length(a) > _length(b))
	for one: Dictionary in others.slice(0, 200):
		var at := spot(one.at) + Vector2(17 if with_runways and one.has("runways") else 10, 5)
		var box := Rect2(at - Vector2(2, 14), Vector2(Look.STRONG.get_string_size(one.title, HORIZONTAL_ALIGNMENT_LEFT, -1, 15).x + 4.0, 19))
		if not taken.any(func(other: Rect2) -> bool: return other.intersects(box)):
			taken.append(_write(at, one.title, 15))
	if with_runways and _finest:
		for known: Dictionary in Places.KNOWN:
			_draw_place(known, taken)


static func _length(one: Dictionary) -> float:
	return one.length if one.has("length") else Plan.length_of(one.runways[0]) if one.has("runways") else 0.0


## A summit or a town of the open land, where no airfield is written.
func _draw_place(known: Dictionary, taken: Array[Rect2]) -> void:
	if _land.at(known.at) < 0.0:
		return
	var there: Array = known.at
	var words: String = known.name
	if known.has("summit"):
		if not _summits.has(known.name):
			_summits[known.name] = _land.summit(there, 1500.0)
		there = _summits[known.name]
		words = "▲ %s %s" % [known.name, Words.number(there[2])]
	var at := spot(there) + Vector2(6, 16)
	var box := Rect2(at - Vector2(2, 14), Vector2(Look.STRONG.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 15).x + 4.0, 19))
	if Rect2(Vector2.ZERO, size).intersects(box) and not taken.any(func(other: Rect2) -> bool: return other.intersects(box)):
		taken.append(_write(at, words, 15, Look.MAP.soft))


## Where the name of the chosen place hides the fewest other airfields.
func _beside(at: Vector2, words: String, others: Array, away: float) -> Vector2:
	var takes := Look.STRONG.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 21).x
	var best := Vector2.ZERO
	var fewest := INF
	for there: Vector2 in [Vector2(away, 7), Vector2(-away - takes, 7), Vector2(-takes / 2.0, -away), Vector2(-takes / 2.0, away + 15)]:
		var room := Rect2(at + there - Vector2(5, 20), Vector2(takes + 10, 29))
		var hidden: float = others.filter(func(one: Dictionary) -> bool: return room.has_point(spot(one.at))).size()
		if not Rect2(Vector2.ZERO, size).encloses(room):
			hidden += 1000.0
		if hidden < fewest:
			fewest = hidden
			best = at + there
	return best


## Returns the room that the words take.
func _write(at: Vector2, words: String, letters: int, color: Color = Look.MAP.ink) -> Rect2:
	_marks.draw_string_outline(Look.STRONG, at, words, HORIZONTAL_ALIGNMENT_LEFT, -1, letters, 6, Color(1, 1, 1, 0.75))
	_marks.draw_string(Look.STRONG, at, words, HORIZONTAL_ALIGNMENT_LEFT, -1, letters, color)
	return Rect2(at - Vector2(0, letters), Vector2(Look.STRONG.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, letters).x, letters * 1.3))
