class_name Land
extends RefCounted
## The relief of the whole terrain, or of a part of it: for the maps, and for the section through the sky.

## Points along the longer side of the map, and along the section.
const FINE := 2048
const POINTS := 240
## The same for the land around a place, where the whole is too coarse, with points farther apart than this, metres.
const NEAR := 1024
const COARSE := 200.0
## The section goes so far to each side of the airfield, metres, unless the terrain ends before. What stands within some
## distance of it counts too: from far away, one sees the highest behind the others.
const REACH := 42000.0
const BESIDE := 1500.0

## Rows of heights from north to south, metres above the sea. Empty without a terrain.
var heights := PackedFloat32Array()
var width := 0
var height := 0
## The corners on Mercator's square map: west, north, east, south.
var corners := Rect2()
var texture: ImageTexture
var _sections := {}
var _flight: GliderFlight
var _near: Land


static func of(flight: GliderFlight) -> Land:
	var made := _drawn(flight.relief(FINE))
	made._flight = flight
	return made


static func _drawn(relief: Dictionary) -> Land:
	var made := Land.new()
	if relief.is_empty():
		return made
	made.heights = relief.heights
	made.width = relief.width
	made.height = relief.height
	var first := flat([relief.north, relief.west])
	made.corners = Rect2(first, flat([relief.south, relief.east]) - first)
	var image := Image.create_from_data(made.width, made.height, false, Image.FORMAT_RF, made.heights.to_byte_array())
	# For whoever sees it from farther away.
	image.generate_mipmaps()
	made.texture = ImageTexture.create_from_image(image)
	return made


## Relief that goes at least so many metres in all directions from a place: this one, or a smaller part of the terrain that
## is sharp there.
func near(place: Array, reach: float) -> Land:
	if _flight == null or not texture or _goes(place, reach):
		return self
	if _near == null or not _near._goes(place, reach):
		_near = _drawn(_flight.relief_around(place[0], place[1], reach * 1.2, NEAR))
	return _near


func _goes(place: Array, reach: float) -> bool:
	if metres_wide(place[0]) / width > COARSE:
		return false
	return corners.encloses(Rect2(flat(place), Vector2.ZERO).grow(reach / 40075017.0 / cos(deg_to_rad(place[0]))))


## A latitude and a longitude, degrees, on Mercator's square map.
static func flat(place: Array) -> Vector2:
	var y := asinh(tan(deg_to_rad(place[0])))
	return Vector2((place[1] + 180.0) / 360.0, 0.5 - y / TAU)


## A place on this map, from 0 to 1 each way.
func on_map(place: Array) -> Vector2:
	return (flat(place) - corners.position) / corners.size if texture else Vector2(0.5, 0.5)


## Metres above the sea, or -1 outside.
func at(place: Array) -> float:
	var p := on_map(place) * Vector2(width, height)
	if p.x < 0.0 or p.y < 0.0 or p.x >= width or p.y >= height or heights.is_empty():
		return -1.0
	return heights[int(p.y) * width + int(p.x)]


## Width of the whole map on the ground, at a latitude, metres.
func metres_wide(latitude: float) -> float:
	return corners.size.x * 40075017.0 * cos(deg_to_rad(latitude))


## The highest point within so many metres: its latitude, its longitude and its height.
func summit(place: Array, around: float) -> Array:
	var best := [place[0], place[1], at(place)]
	var step := around / 12.0
	for i in range(-12, 13):
		for j in range(-12, 13):
			var there := moved(place, Vector2(i, j) * step)
			var h := at(there)
			if h > best[2]:
				best = [there[0], there[1], h]
	return best


static func moved(place: Array, east_north: Vector2) -> Array:
	return [place[0] + east_north.y / 111200.0, place[1] + east_north.x / 111200.0 / cos(deg_to_rad(place[0]))]


## A cut through the land from its lowest side to its highest one, with the airfield in the middle: `heights` from the left
## to the right, `bearing` to the right, degrees, where the `sea` ends, from 0 to 1, `airfield` its height, and the name of the
## `summit` at the right, if it is known.
func section(place: Array) -> Dictionary:
	var key := "%.3f %.3f" % [place[0], place[1]]
	if not _sections.has(key):
		_sections[key] = near(place, REACH)._cut(place)
	return _sections[key]


func _cut(place: Array) -> Dictionary:
	if heights.is_empty():
		var flat_land := PackedFloat32Array()
		flat_land.resize(POINTS)
		return {heights = flat_land, bearing = 330.0, sea = 0.0, airfield = 0.0, summit = ""}
	# The way that climbs most, from one end to the other.
	var best := -INF
	var bearing := 330.0
	for turn in range(0, 360, 5):
		var low := _mean(place, turn + 180.0)
		var high := _mean(place, turn)
		if low >= 0.0 and high >= 0.0 and high - low > best:
			best = high - low
			bearing = turn
	var along := Vector2(sin(deg_to_rad(bearing)), cos(deg_to_rad(bearing)))
	var aside := along.orthogonal()
	var found := PackedFloat32Array()
	for i in POINTS:
		var on_line := along * lerpf(-REACH, REACH, float(i) / (POINTS - 1))
		var most := 0.0
		for j in range(-3, 4):
			most = maxf(most, at(moved(place, on_line + aside * BESIDE * j / 3.0)))
		found.append(most)
	# Between the open sea and the land lie ponds and banks of sand: it ends where less than two thirds have been water.
	var sea := 0
	var wet := 0
	for i in POINTS:
		wet += int(found[i] < 1.0)
		if found[i] < 1.0 and wet >= 0.66 * (i + 1):
			sea = i + 1
	var end := moved(place, along * REACH)
	var top := Places.summit_near(end[0], end[1], 12000.0)
	return {heights = found, bearing = bearing, sea = float(sea) / POINTS, airfield = found[POINTS / 2], summit = top.get("name", "")}


## How high the land is on the far part of the way there, or -1 if the map ends before.
func _mean(place: Array, bearing: float) -> float:
	var along := Vector2(sin(deg_to_rad(bearing)), cos(deg_to_rad(bearing)))
	var sum := 0.0
	for part: float in [0.6, 0.7, 0.8, 0.9, 1.0]:
		var h := at(moved(place, along * REACH * part))
		if h < 0.0:
			return -1.0
		sum += h
	return sum / 5.0
