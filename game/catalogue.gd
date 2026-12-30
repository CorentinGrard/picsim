class_name Catalogue
extends RefCounted
## Which land can be downloaded, how large it is, and from where: made by tools/terrain/catalogue.py. It comes with the game,
## and a newer one may be fetched if the player wants that. No address is written in the game itself.
##
## Whatever comes from a file or from the internet may be damaged, or not meant well. What makes no sense is left out.

const FILE := "catalogue.json"
## What OpenStreetMap knows is in a file of its own, because of its licence.
const AIRFIELDS := "airfields.csv"
const FORM := 1
## The files that a square may have.
const ENDS: Array[String] = ["about.json", "images.pmtiles", "relief.pmtiles", "cover.pmtiles", "scenery.pmtiles", "landmarks.csv", "map.xcm"]
## The finest zoom of images from a service: 0.2 m for each pixel in France.
const FINEST := 19
## GitHub takes no larger files.
const LARGEST := 1 << 31
## Heights along each side of a square, for the map.
const POINTS := 64
## So many squares around those in full detail are there in their coarse form.
const RINGS := 2

class Country:
	var name: String
	## Its squares by their names. Each has the `address` that its files lie below, the files of its `whole` form and those of
	## its `far` one, each by the end of its name, with its length in bytes and its SHA-256, and `heights` for the map.
	var squares := {}
	## Who made what the map shows of it.
	var chart := ""
	## Named parts of it: names of squares by the name of the part.
	var parts := {}
	## The service that sends finer images during a flight, if there is one: `by` whom it is, the `address` of an image of 256
	## pixels, with {z}, {x} and {y}, the finest zoom that it goes `to`, and the `credit` that it asks for.
	var finer := {}


## A square, in one form, that should be downloaded.
class Job:
	var name: String
	var far: bool
	## Each has an `address`, the `name` that it gets, its `size` and its `sha`.
	var files: Array[Dictionary] = []
	var bytes := 0


var made := ""
## Where a newer one would be, or nothing.
var newer := ""
var countries: Array[Country] = []
## Airfields that can be flown from: `title`, `at` and `square`, and `length` of the longest runway, metres.
var airfields: Array[Dictionary] = []
var _country_of := {}


## The newest of those in some folders. An empty one if there is none.
static func newest(folders: Array[String]) -> Catalogue:
	var best := Catalogue.new()
	for folder in folders:
		var path := folder.path_join(FILE)
		if not FileAccess.file_exists(path):
			continue
		var there := folder.path_join(AIRFIELDS)
		var found := read(FileAccess.get_file_as_string(path), FileAccess.get_file_as_string(there) if FileAccess.file_exists(there) else "")
		if found and found.made >= best.made:
			best = found
	return best


## Reads both files. Nothing if the first makes no sense, or is of a form that this version doesn't know.
static func read(text: String, fields: String) -> Catalogue:
	var said: Variant = Shelf.parsed(text)
	if not said is Dictionary or not said.get("form") is float or said.form != FORM or not said.get("made") is String or not said.get("countries") is Array:
		return null
	var catalogue := Catalogue.new()
	catalogue.made = said.made
	if is_address(said.get("newer")):
		catalogue.newer = said.newer
	for one: Variant in said.countries:
		var country := _country(one)
		if country:
			catalogue.countries.append(country)
			for name_of_it: String in country.squares:
				catalogue._country_of[name_of_it] = country
	for line in fields.split("\n"):
		var words := line.strip_edges().split(",")
		if line.begins_with("#") or words.size() < 4 or not words[1].is_valid_float() or not words[2].is_valid_float() or not words[3].is_valid_float():
			continue
		var at := [words[1].to_float(), words[2].to_float()]
		if words[0] != "" and Shelf.is_place(at):
			catalogue.airfields.append({title = words[0], at = at, length = words[3].to_float(), square = Shelf.name_at(at)})
	return catalogue


static func _country(said: Variant) -> Country:
	if not said is Dictionary or not said.get("name") is String or not said.get("squares") is Dictionary:
		return null
	var country := Country.new()
	country.name = said.name
	country.chart = said.chart if said.get("chart") is String else ""
	country.finer = _service(said.get("finer"))
	for name_of_it: Variant in said.squares:
		var one: Variant = said.squares[name_of_it]
		if not name_of_it is String or not Shelf.is_name(name_of_it) or not one is Dictionary:
			continue
		var address: Variant = one.get("from", said.get("from"))
		var heights: Variant = one.get("heights")
		var square := {address = address if is_address(address) else "", whole = _files(one.get("whole")), far = _files(one.get("far")), heights = heights if heights is String else ""}
		if not square.whole.is_empty() or not square.far.is_empty():
			country.squares[name_of_it] = square
	var parts: Variant = said.get("parts")
	for part: Variant in parts if parts is Dictionary else {}:
		var names: Variant = parts[part]
		if part is String and names is Array:
			country.parts[part] = names.filter(func(n: Variant) -> bool: return n is String and country.squares.has(n) and not country.squares[n].whole.is_empty())
	return country


## A service that sends images. Nothing if it makes no sense.
static func _service(said: Variant) -> Dictionary:
	if not said is Dictionary or not is_address(said.get("address")) or not said.get("by") is String or not said.get("credit") is String or not Settings.is_number(said.get("to")):
		return {}
	var has_places := ["{z}", "{x}", "{y}"].all(func(place: String) -> bool: return said.address.count(place) == 1)
	return {by = said.by, address = said.address, to = clampi(int(said.to), 1, FINEST), credit = said.credit} if has_places else {}


## The files of one form of a square. Without a file of the usual kinds, or with something odd about one, there are none.
static func _files(said: Variant) -> Dictionary:
	if not said is Dictionary or not said.has(Shelf.ABOUT):
		return {}
	for end: Variant in said:
		var one: Variant = said[end]
		if not end in ENDS or not one is Array or one.size() != 2 or not Settings.is_number(one[0]) or one[0] < 0 or one[0] >= LARGEST or not is_sum(one[1]):
			return {}
	return said


## A SHA-256 as people write it.
static func is_sum(given: Variant) -> bool:
	return given is String and given.length() == 64 and given == given.to_lower() and given.is_valid_hex_number()


## Only what cannot be changed on its way. A server on this same computer is for tests.
static func is_address(given: Variant) -> bool:
	return given is String and (given.begins_with("https://") or given.begins_with("http://127.0.0.1:"))


## The name of the computer at an address, for the player.
static func host_of(address: String) -> String:
	return address.get_slice("://", 1).get_slice("/", 0).get_slice(":", 0)


func country_of(square: String) -> Country:
	return _country_of.get(square)


## One square as `Country` describes it. Empty if it is unknown.
func square(name_of_it: String) -> Dictionary:
	var country := country_of(name_of_it)
	return country.squares[name_of_it] if country else {}


## Whether a square can be flown over in full detail.
func offers(name_of_it: String) -> bool:
	return not square(name_of_it).get("whole", {}).is_empty()


## The squares that can be flown over in full detail within so many metres of a place, and the one where it lies.
func around(place: Array, metres: float) -> Array[String]:
	var home := Shelf.name_at(place)
	var found: Array[String] = []
	# Squares get narrower towards the poles.
	var wide := 40075017.0 * cos(deg_to_rad(absf(place[0]) + metres / 111200.0)) / (1 << Shelf.ZOOM)
	for name_of_it in Shelf.around_square(home, clampi(ceili(metres / maxf(wide, 1000.0)), 0, 60)):
		if offers(name_of_it) and (name_of_it == home or _distance(place, name_of_it) <= metres):
			found.append(name_of_it)
	return found


## Metres from a place to the nearest point of a square.
static func _distance(place: Array, name_of_it: String) -> float:
	var at := Vector2(Shelf.at_of(name_of_it)) / (1 << Shelf.ZOOM)
	var side := 1.0 / (1 << Shelf.ZOOM)
	var here := Land.flat(place)
	# The short way around the earth.
	at.x += roundf(here.x - at.x)
	var nearest := here.clamp(at, at + Vector2(side, side))
	return Places.metres(place, Shelf.place_of(nearest)).length()


## What has to be downloaded to have these squares in full detail, and to see those around from afar: nothing that is there
## already as this catalogue knows it. Also completes what is around the squares that are there.
func missing(names: Array, shelf: Shelf) -> Array[Job]:
	var jobs: Array[Job] = []
	var full := {}
	for name_of_it: String in names:
		if offers(name_of_it):
			full[name_of_it] = true
			var job := _job(name_of_it, false, shelf)
			if job:
				jobs.append(job)
	for name_of_it: String in shelf.whole:
		full[name_of_it] = true
	var beside := {}
	for name_of_it: String in full:
		for other in Shelf.around_square(name_of_it, RINGS):
			if not full.has(other) and not beside.has(other):
				beside[other] = true
				var job := _job(other, true, shelf)
				if job:
					jobs.append(job)
	return jobs


## What was asked for another time, and is still missing: names as `Fetcher.names` gives them.
func wanted(names: Array, shelf: Shelf) -> Array[Job]:
	var jobs: Array[Job] = []
	for given: Variant in names:
		var name_of_it: String = given.trim_suffix(Shelf.FAR) if given is String else ""
		var job := _job(name_of_it, given != name_of_it, shelf) if Shelf.is_name(name_of_it) else null
		if job:
			jobs.append(job)
	return jobs


## What is missing of one form of a square, or nothing.
func _job(name_of_it: String, far: bool, shelf: Shelf) -> Job:
	var here := square(name_of_it)
	var files: Dictionary = here.get("far" if far else "whole", {})
	if files.is_empty() or here.address == "":
		return null
	var there: Shelf.Square = (shelf.coarse if far else shelf.whole).get(name_of_it)
	var known: Dictionary = there.about.files if there else {}
	var is_same := func(end: String) -> bool: return known.has(end) and known[end].size() == 2 and int(known[end][0]) == int(files[end][0]) and known[end][1] == files[end][1]
	var contents := files.keys().filter(func(end: String) -> bool: return end != Shelf.ABOUT)
	if there and contents.size() == known.size() and contents.all(is_same):
		return null
	var job := Job.new()
	job.name = name_of_it
	job.far = far
	# The last one tells what belongs to the square.
	for end: String in contents + [Shelf.ABOUT]:
		# In another folder, the files that stay the same are of no use.
		if end != Shelf.ABOUT and shelf.is_own(there) and is_same.call(end):
			continue
		var file := "%s%s.%s" % [name_of_it, Shelf.FAR if far else "", end]
		job.files.append({address = here.address.path_join(file), name = file, size = int(files[end][0]), sha = files[end][1]})
		job.bytes += int(files[end][0])
	return job


static func bytes_of(jobs: Array[Job]) -> int:
	return jobs.reduce(func(sum: int, job: Job) -> int: return sum + job.bytes, 0)


## The heights of the squares of a country for a map, from the `first` square on: `size` in squares, and an `image` with `POINTS`
## heights along the side of each, metres. What nobody knows is `NOWHERE`.
const NOWHERE := -9999.0

static func chart(country: Country) -> Dictionary:
	var first := Vector2i(1 << Shelf.ZOOM, 1 << Shelf.ZOOM)
	var last := Vector2i.ZERO
	for name_of_it: String in country.squares:
		first = first.min(Shelf.at_of(name_of_it))
		last = last.max(Shelf.at_of(name_of_it))
	var size := last - first + Vector2i.ONE
	# A country on both sides of the longitude 180 would be a map of all of the earth.
	if country.squares.is_empty() or size.x * POINTS > 8192 or size.y * POINTS > 8192:
		return {}
	var image := Image.create_empty(size.x * POINTS, size.y * POINTS, false, Image.FORMAT_RF)
	image.fill(Color(NOWHERE, 0, 0))
	for name_of_it: String in country.squares:
		var packed := Marshalls.base64_to_raw(country.squares[name_of_it].heights) if country.squares[name_of_it].heights != "" else PackedByteArray()
		var bytes := packed.decompress(2 * POINTS * POINTS, FileAccess.COMPRESSION_DEFLATE) if not packed.is_empty() else packed
		if bytes.size() != 2 * POINTS * POINTS:
			continue
		var heights := PackedFloat32Array()
		heights.resize(POINTS * POINTS)
		for i in heights.size():
			heights[i] = bytes.decode_s16(2 * i)
		var piece := Image.create_from_data(POINTS, POINTS, false, Image.FORMAT_RF, heights.to_byte_array())
		image.blit_rect(piece, Rect2i(0, 0, POINTS, POINTS), (Shelf.at_of(name_of_it) - first) * POINTS)
	return {first = first, size = size, image = image}
