extends RefCounted
## Makes terrain up, for tests on computers that don't have the real one: a flat airfield where the real one is, hills with
## fields and woods, a ridge 5 km north of it, mountains 25 km north, and the sea 22 km south. East of it are a lake, two
## roads and a vineyard. In the form that `tools/terrain/README.md` describes.

const START := [43.8008, 3.7825]
const ENDS := [[43.801481, 3.778757], [43.799156, 3.784407]]
## Height of the airfield, metres.
const FIELD := 180.0
const GRID := 129
const FIRST_ZOOM := 9
const LAST_ZOOM := 14
const LAND_ZOOM := 12
const LAND_PIXELS := 256
## Land cover is the same over so many of its pixels each way.
const PATCH := 16
const AROUND := 40075016.7

enum Class {TREES = 10, GRASS = 30, CROPS = 40, WATER = 80}


## Writes it all into a folder.
static func write(folder: String) -> void:
	var picture := Image.create_empty(512, 512, false, Image.FORMAT_RGB8)
	picture.fill(Color(0.33, 0.4, 0.22))
	var jpeg := picture.save_jpg_to_buffer(0.7)
	var middle := _tile_at(FIRST_ZOOM)
	var tiles: Array[Vector3i] = []
	for x in range(-2, 3):
		for y in range(-2, 3):
			tiles.append(Vector3i(floori(middle.x) + x, floori(middle.y) + y, FIRST_ZOOM))
	var index := StreamPeerBuffer.new()
	var n := 0
	# Finer and finer near the airfield. The list grows meanwhile.
	while n < tiles.size():
		var tile := tiles[n]
		n += 1
		var range_here := _write_tile(folder, tile, jpeg)
		for number: int in [tile.z, tile.x, tile.y]:
			index.put_u32(number)
		index.put_float(range_here.x)
		index.put_float(range_here.y)
		var away := (_tile_at(tile.z) - Vector2(tile.x + 0.5, tile.y + 0.5)).abs()
		if tile.z < LAST_ZOOM and maxf(away.x, away.y) < 0.8:
			for child in 4:
				tiles.append(Vector3i(2 * tile.x + child % 2, 2 * tile.y + (child >> 1), tile.z + 1))
	var head := StreamPeerBuffer.new()
	head.put_data("SSI1".to_ascii_buffer())
	head.put_u32(tiles.size())
	_store(folder.path_join("index.bin"), head.data_array + index.data_array)
	var around := _tile_at(LAND_ZOOM)
	for x in range(-4, 5):
		for y in range(-4, 5):
			_write_land(folder, Vector3i(floori(around.x) + x, floori(around.y) + y, LAND_ZOOM))
	_write_ways(folder)
	_store(folder.path_join("landmarks.csv"), ("windsock,%f,%f\nmast,40,43.83,3.80\n" % [ENDS[0][0] + 0.0008, ENDS[0][1]]).to_utf8_buffer())
	_store(folder.path_join("tileset.json"), JSON.stringify({
		"name": "made-up", "title": "Made up", "start": {"lat": START[0], "lon": START[1]}, "root_zoom": FIRST_ZOOM,
		"credits": "Made up for tests.",
		"runways": [{"name": "12/30", "surface": "grass", "width": 60, "ends": ENDS}],
	}).to_utf8_buffer())


## Height above the sea, metres, so many metres east and north of the airfield.
static func height(east: float, north: float) -> float:
	var away := Vector2(east, north).length()
	var hills := 60.0 * sin(east / 900.0) * cos(north / 1100.0) + 25.0 * sin((east + 0.6 * north) / 370.0)
	var land := FIELD + hills * smoothstep(1200.0, 3000.0, away)
	var ridge := exp(-pow((north - 5000.0) / 600.0, 2.0)) * (1.0 - smoothstep(4000.0, 7000.0, absf(east)))
	var mountains := exp(-pow((north - 25000.0) / 6000.0, 2.0)) * (1.0 + 0.25 * sin(east / 2500.0))
	land += 420.0 * ridge + 900.0 * mountains
	return land * smoothstep(-22000.0, -14000.0, north)


static func _class_at(east: float, north: float) -> Class:
	if north < -22000.0:
		return Class.WATER
	if Vector2(east, north).length() < 1200.0:
		return Class.GRASS
	var kind := sin(east / 700.0) + sin(north / 520.0 + east / 1900.0)
	return Class.TREES if kind > 0.8 or absf(north - 5000.0) < 500.0 else Class.CROPS if kind > -0.9 else Class.GRASS


## Where the airfield is among the tiles of a zoom.
static func _tile_at(zoom: int) -> Vector2:
	var latitude := deg_to_rad(START[0])
	return Vector2((START[1] + 180.0) / 360.0, 0.5 - log(tan(PI / 4.0 + latitude / 2.0)) / TAU) * (1 << zoom)


## Metres on the ground for a whole tile there.
static func _metres(zoom: int) -> float:
	return AROUND * cos(deg_to_rad(START[0])) / (1 << zoom)


## Returns its lowest and highest point.
static func _write_tile(folder: String, tile: Vector3i, jpeg: PackedByteArray) -> Vector2:
	var corner := Vector2(tile.x, tile.y) - _tile_at(tile.z)
	var wide := _metres(tile.z)
	var heights := PackedFloat32Array()
	heights.resize(GRID * GRID)
	var lowest := INF
	var highest := -INF
	for row in GRID:
		var north := -(corner.y + row / (GRID - 1.0)) * wide
		for column in GRID:
			var h := height((corner.x + column / (GRID - 1.0)) * wide, north)
			heights[row * GRID + column] = h
			lowest = minf(lowest, h)
			highest = maxf(highest, h)
	# In steps of 1/16 m above a height in 1/32 m.
	const SHIFT := 4
	var base := floori(lowest * 32.0)
	var out := StreamPeerBuffer.new()
	out.put_data("SST1".to_ascii_buffer())
	out.put_u8(tile.z)
	out.put_u8(SHIFT)
	out.put_u16(GRID)
	out.put_32(base)
	for number: int in [tile.x, tile.y, jpeg.size()]:
		out.put_u32(number)
	for h in heights:
		out.put_u16(clampi(roundi((h - base / 32.0) * (1 << SHIFT)), 0, 65535))
	out.put_data(jpeg)
	_store(folder.path_join("%d/%d/%d.tile" % [tile.z, tile.x, tile.y]), out.data_array)
	return Vector2(lowest, highest)


static func _write_land(folder: String, tile: Vector3i) -> void:
	var corner := Vector2(tile.x, tile.y) - _tile_at(tile.z)
	var wide := _metres(tile.z)
	var all := PackedByteArray()
	for row in range(0, LAND_PIXELS, PATCH):
		var line := PackedByteArray()
		for column in range(0, LAND_PIXELS, PATCH):
			var part := PackedByteArray()
			part.resize(PATCH)
			part.fill(_class_at((corner.x + (column + PATCH / 2.0) / LAND_PIXELS) * wide, -(corner.y + (row + PATCH / 2.0) / LAND_PIXELS) * wide))
			line.append_array(part)
		for again in PATCH:
			all.append_array(line)
	_store(folder.path_join("land/%d/%d/%d.land" % [LAND_ZOOM, tile.x, tile.y]), all)


## Only on the tile that holds the airfield, near its western edge.
static func _write_ways(folder: String) -> void:
	const MARGIN := 1.0 / 16.0
	const PAVED := 0
	const TRACK := 2
	## Metres from one row of vines to the next.
	const APART := 2.25
	var place := _tile_at(LAND_ZOOM)
	var wide := _metres(LAND_ZOOM)
	var out := StreamPeerBuffer.new()
	# Metres east and north of the airfield.
	var line := func(points: Array[Vector2]) -> void:
		out.put_u16(points.size())
		for p in points:
			var part := place - place.floor() + Vector2(p.x, -p.y) / wide
			for at: float in [part.x, part.y]:
				out.put_u16(clampi(roundi((at + MARGIN) / (1.0 + 2.0 * MARGIN) * 65535.0), 0, 65535))
	out.put_data("SSW1".to_ascii_buffer())
	for count: int in [1, 2, 1]:
		out.put_u32(count)
	line.call([Vector2(2000, 400), Vector2(2600, 300), Vector2(2500, -400), Vector2(1900, -300)] as Array[Vector2])
	for road: Array in [[PAVED, 2, 60, -1300.0], [TRACK, 0, 25, 1300.0]]:
		for number: int in road.slice(0, 3):
			out.put_u8(number)
		line.call([Vector2(0, road[3]), Vector2(2000, road[3] + 100.0), Vector2(5000, road[3])] as Array[Vector2])
	# Its rows go north.
	for number: float in [wide / APART, 0.0, 0.5]:
		out.put_float(number)
	out.put_u8(1)
	line.call([Vector2(1300, 200), Vector2(1600, 200), Vector2(1600, -200), Vector2(1300, -200)] as Array[Vector2])
	_store(folder.path_join("ways/%d/%d/%d.ways" % [LAND_ZOOM, floori(place.x), floori(place.y)]), out.data_array)


static func _store(path: String, bytes: PackedByteArray) -> void:
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_buffer(bytes)
	file.close()
