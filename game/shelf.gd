class_name Shelf
extends RefCounted
## The land that is on this computer. It is kept in squares, tiles of zoom 9 of the grid that online maps use, each with a
## few files (see tools/terrain/README.md). Those that touch each other are one land, and the game opens as much of it as
## one could fly over from a place.
##
## Land as Rust gets it is a list: the path that the names of a square's files begin with, for each square, or a single folder
## with loose tiles, as terrain.py writes them.

const ZOOM := 9
## The file that is written last. It says who made the square and which files belong to it.
const ABOUT := "about.json"
## The coarse form of a square, for whoever only sees it from afar.
const FAR := ".far"
## A file that is whole, but waits for the old one of the same name to be given free.
const NEW := ".new"
## The list of loose tiles.
const INDEX := "index.bin"
## Who made the chart of loose tiles that don't say so: all of them are of France.
const CHART := "Relief: IGN. Airfields: © OpenStreetMap contributors"
## How far the land goes that is opened around a place, metres.
const REACH := 500000.0

class Square:
	var name: String
	## Where it is, and what the names of its files there begin with.
	var folder: String
	var stem: String
	var far: bool
	var about: Dictionary


## Where land is looked for. Of a square that is in several of them, the last counts. `own` is where downloads go, if they
## may, and `mine` are all folders where they ever went: nothing is deleted anywhere else.
var folders: Array[String] = []
var own := ""
var mine: Array[String] = []
## Squares by their names, such as "9-261-186": those in full detail, and those only good from afar.
var whole := {}
var coarse := {}


func _init(new_folders: Array[String] = [], new_mine: Array[String] = []) -> void:
	folders = new_folders.duplicate()
	use(new_mine)
	settle()
	sweep()
	read()


## Downloads go to the last of these folders, and those in the others stay.
func use(new_mine: Array[String]) -> void:
	var others := folders.filter(func(folder: String) -> bool: return not folder in mine and not folder in new_mine)
	folders.assign(others + new_mine)
	mine = new_mine.duplicate()
	own = mine[-1] if not mine.is_empty() else ""


## The folders with the land that comes with the game: next to the program once it is packaged, else next to the project.
static func usual() -> Array[String]:
	var near := OS.get_executable_path().get_base_dir().path_join("data/terrain")
	return below(near if DirAccess.dir_exists_absolute(near) else ProjectSettings.globalize_path("res://").path_join("../data/terrain").simplify_path())


## A folder, and those in it, unless it holds loose tiles.
static func below(folder: String) -> Array[String]:
	var found: Array[String] = [folder]
	if DirAccess.dir_exists_absolute(folder) and not FileAccess.file_exists(folder.path_join(INDEX)):
		for inside in DirAccess.get_directories_at(folder):
			found.append(folder.path_join(inside))
	return found


## Looks again at what is there.
func read() -> void:
	whole.clear()
	coarse.clear()
	for folder in folders:
		if not DirAccess.dir_exists_absolute(folder):
			continue
		for file in DirAccess.get_files_at(folder):
			if not file.ends_with("." + ABOUT):
				continue
			var stem := file.trim_suffix("." + ABOUT)
			var name_of_it := stem.trim_suffix(FAR)
			if not is_name(name_of_it):
				continue
			var about: Variant = parsed(FileAccess.get_file_as_string(folder.path_join(file)))
			if not about is Dictionary or not _is_complete(folder.path_join(stem), about):
				continue
			var found := Square.new()
			found.name = name_of_it
			found.folder = folder
			found.stem = folder.path_join(stem)
			found.far = stem != name_of_it
			found.about = about
			(coarse if found.far else whole)[name_of_it] = found


## What a text in JSON says, or nothing if it is damaged, without a word in the log.
static func parsed(text: String) -> Variant:
	var reader := JSON.new()
	return reader.data if reader.parse(text) == OK else null


## Whether all files that belong to a square are there, as long as they should be.
static func _is_complete(stem: String, about: Dictionary) -> bool:
	var files: Variant = about.get("files")
	if not files is Dictionary or files.is_empty():
		return false
	for end: Variant in files:
		var said: Variant = files[end]
		if not end is String or not said is Array or said.is_empty() or not Settings.is_number(said[0]) or length_of(stem + "." + end) != int(said[0]):
			return false
	return true


## Bytes of a file, or -1 without one.
static func length_of(path: String) -> int:
	var file := FileAccess.open(path, FileAccess.READ) if FileAccess.file_exists(path) else null
	return file.get_length() if file else -1


## Whether this is the name of a square. Anything else could lead out of the folder.
static func is_name(text: String) -> bool:
	var parts := text.split("-")
	var most := 1 << ZOOM
	if parts.size() != 3 or parts[0] != str(ZOOM):
		return false
	return [parts[1], parts[2]].all(func(part: String) -> bool: return part.is_valid_int() and str(part.to_int()) == part and part.to_int() >= 0 and part.to_int() < most)


## The name of the square where a place lies.
static func name_at(place: Array) -> String:
	var at := Land.flat(place) * (1 << ZOOM)
	return name_of(Vector2i(at.floor()))


## East and south in the grid, and back. The grid goes on around the earth.
static func name_of(at: Vector2i) -> String:
	return "%d-%d-%d" % [ZOOM, posmod(at.x, 1 << ZOOM), at.y]


static func at_of(name_of_it: String) -> Vector2i:
	var parts := name_of_it.split("-")
	return Vector2i(parts[1].to_int(), parts[2].to_int())


## The squares so many further on in all directions, and this one.
static func around_square(name_of_it: String, rings: int) -> Array[String]:
	var found: Array[String] = []
	var at := at_of(name_of_it)
	for y in range(maxi(at.y - rings, 0), mini(at.y + rings + 1, 1 << ZOOM)):
		for x in range(at.x - rings, at.x + rings + 1):
			found.append(name_of(Vector2i(x, y)))
	return found


## The middle of a square: latitude and longitude.
static func middle_of(name_of_it: String) -> Array:
	return place_of((Vector2(at_of(name_of_it)) + Vector2(0.5, 0.5)) / (1 << ZOOM))


## The latitude and the longitude of a point on Mercator's square map.
static func place_of(flat: Vector2) -> Array:
	return [rad_to_deg(atan(sinh((0.5 - flat.y) * TAU))), flat.x * 360.0 - 180.0]


## Whether land is there in full detail, so that flights can start on the ground.
func holds(place: Array) -> bool:
	return whole.has(name_at(place))


## Whether any land is there, so that flights can start in the sky.
func knows(place: Array) -> bool:
	return has(name_at(place))


func has(name_of_it: String) -> bool:
	return whole.has(name_of_it) or coarse.has(name_of_it)


## The best form of a square that is there.
func best(name_of_it: String) -> Square:
	return whole.get(name_of_it, coarse.get(name_of_it))


## The land that the game opens for a place. If there is none, that of the first airfield there is. Empty without any land.
func at(place: Variant) -> Dictionary:
	var tiles := folders.map(loose).filter(func(land: Dictionary) -> bool: return not land.is_empty())
	if is_place(place):
		if knows(place):
			return around(place)
		for land: Dictionary in tiles:
			if name_at(land.place) == name_at(place):
				return land
	var fields := airfields()
	if not fields.is_empty():
		return around(fields[0].at)
	if not whole.is_empty():
		return around(middle_of(whole.keys().min()))
	return tiles[0] if not tiles.is_empty() else {}


## The land around a place: its `paths` for Rust, the `names` of its squares, the `place` itself, `runways` that somebody
## measured, its `credits` and those of its `chart`, and the file with the `map` for the flight computer. Empty if there is
## none.
func around(place: Array) -> Dictionary:
	var home := name_at(place)
	if not has(home):
		return {}
	var names := {home: true}
	var next: Array[String] = [home]
	while not next.is_empty():
		for beside in around_square(next.pop_back(), 1):
			if not names.has(beside) and has(beside) and Places.metres(place, middle_of(beside)).length() < REACH:
				names[beside] = true
				next.append(beside)
	# The nearest first: what is true of the place itself counts most.
	var here := Vector2(at_of(home))
	var sorted := names.keys()
	sorted.sort_custom(func(a: String, b: String) -> bool:
		var away := [here.distance_squared_to(at_of(a)), here.distance_squared_to(at_of(b))]
		return away[0] < away[1] if away[0] != away[1] else a < b)
	var land := {paths = PackedStringArray(), names = names, place = place, runways = [], credits = [], chart = [], map = ""}
	for name_of_it: String in sorted:
		var square := best(name_of_it)
		land.paths.append(square.stem)
		for credit: String in _texts(square.about.get("credits")):
			if not credit in land.credits:
				land.credits.append(credit)
		for credit: String in _texts([square.about.get("chart")]):
			if not credit in land.chart:
				land.chart.append(credit)
		if land.map == "" and square.about.files.has("map.xcm"):
			land.map = square.stem + ".map.xcm"
		for field in fields_of(square):
			land.runways.append_array(field.runways)
	return land


static func _texts(given: Variant) -> Array:
	return given.filter(func(text: Variant) -> bool: return text is String) if given is Array else []


## The airfields of a square that somebody measured: each with its `title`, `at`, where flights start, and its `runways` with
## their full names. Whatever makes no sense is left out.
static func fields_of(square: Square) -> Array[Dictionary]:
	return _measured(square.about.get("airfields"))


static func _measured(said: Variant) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for one: Variant in said if said is Array else []:
		if not one is Dictionary or not one.get("title") is String or not one.get("start") is Dictionary:
			continue
		var at: Array = [one.start.get("lat"), one.start.get("lon")]
		if not is_place(at):
			continue
		var runways: Array = one.runways if one.get("runways") is Array else []
		runways = runways.filter(func(r: Variant) -> bool: return r is Dictionary and r.get("name") is String and r.get("ends") is Array and r.ends.size() == 2 and r.ends.all(is_place) and Settings.is_number(r.get("width")) and r.get("surface") is String)
		found.append({title = one.title, at = at, runways = runways.map(func(r: Dictionary) -> Dictionary: return r.merged({name = "%s %s" % [one.title, r.name]}, true))})
	return found


## Whether this is a latitude and a longitude that the map has.
static func is_place(given: Variant) -> bool:
	return given is Array and given.size() == 2 and given.all(Settings.is_number) and absf(given[0]) < 85.0 and absf(given[1]) <= 180.0


## All measured airfields, in the order of their squares, with the name of each as `square`.
func airfields() -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	var names := whole.keys()
	names.sort()
	for name_of_it: String in names:
		for field in fields_of(whole[name_of_it]):
			field.square = name_of_it
			found.append(field)
	return found


## Land of loose tiles, which is all in one folder. Empty if it is not there.
static func loose(folder: String) -> Dictionary:
	var about: Variant = parsed(FileAccess.get_file_as_string(folder.path_join("tileset.json"))) if FileAccess.file_exists(folder.path_join(INDEX)) else null
	if not about is Dictionary:
		return {}
	var fields := _measured([about])
	if fields.is_empty():
		return {}
	var credits := []
	for key: String in ["credits", "world_credits", "scenery_credits", "woods_credits", "ways_credits", "landmark_credits", "land_credits"]:
		if about.get(key) is String:
			credits.append(about[key])
	return {paths = PackedStringArray([folder]), names = {}, place = fields[0].at, runways = fields[0].runways, credits = credits, chart = _texts([about.get("chart_credits", CHART)]), map = folder.path_join("map.xcm")}


## Bytes that a square takes.
static func size_of(files: Dictionary) -> int:
	return files.values().reduce(func(sum: int, said: Array) -> int: return sum + int(said[0]), 0)


## Bytes that are free where downloads go.
func room() -> int:
	if own == "":
		return 0
	DirAccess.make_dir_recursive_absolute(own)
	var there := DirAccess.open(own)
	return there.get_space_left() if there else 0


## Whether a square, in one of its forms, can be deleted: only what was downloaded.
func is_own(square: Square) -> bool:
	return square != null and square.folder in mine


## Deletes downloaded squares, and those seen from afar that nobody needs any more, or that came with the game too.
func remove(names: Array) -> void:
	for name_of_it: String in names:
		_delete(whole.get(name_of_it))
	read()
	for name_of_it: String in coarse:
		var is_needed := around_square(name_of_it, Catalogue.RINGS).any(func(other: String) -> bool: return whole.has(other))
		var is_double := folders.any(func(folder: String) -> bool: return not folder in mine and FileAccess.file_exists(folder.path_join(name_of_it + FAR + "." + ABOUT)))
		if is_double or not is_needed:
			_delete(coarse[name_of_it])
	read()


## The file that says a square is whole goes first, so that half of one is never taken for all of it. Windows keeps files
## that the game still reads: `sweep` deletes them later.
func _delete(square: Square) -> void:
	if not is_own(square):
		return
	DirAccess.remove_absolute(square.stem + "." + ABOUT)
	for end: String in square.about.files:
		if end in Catalogue.ENDS:
			DirAccess.remove_absolute(square.stem + "." + end)


## Bytes of all that was downloaded, or only of these squares in full detail.
func taken(names := []) -> int:
	var sum := 0
	for square: Square in whole.values() + (coarse.values() if names.is_empty() else []):
		if is_own(square) and (names.is_empty() or square.name in names):
			sum += size_of(square.about.files)
	return sum


## Puts squares into place that have arrived whole but could not take the place of old ones while the game was reading those.
func settle() -> void:
	for folder in mine:
		if not DirAccess.dir_exists_absolute(folder):
			continue
		for file in DirAccess.get_files_at(folder):
			if file.ends_with("." + ABOUT + NEW):
				put_into_place(folder.path_join(file.trim_suffix("." + ABOUT + NEW)))


## Deletes what is left of squares that were deleted. Not while anything is on its way.
func sweep() -> void:
	for folder in mine:
		if not DirAccess.dir_exists_absolute(folder):
			continue
		for file in DirAccess.get_files_at(folder):
			var stem := file.get_slice(".", 0)
			var form := stem + (FAR if file.begins_with(stem + FAR + ".") else "")
			if is_name(stem) and file.trim_prefix(form + ".") in Catalogue.ENDS and not FileAccess.file_exists(folder.path_join(form + "." + ABOUT)):
				DirAccess.remove_absolute(folder.path_join(file))


## Gives the new files of a square their names, the one that says what belongs to it last. Returns whether all went well.
static func put_into_place(stem: String) -> bool:
	var about: Variant = parsed(FileAccess.get_file_as_string(stem + "." + ABOUT + NEW))
	if not about is Dictionary or not about.get("files") is Dictionary:
		return false
	for end: Variant in about.files.keys() + [ABOUT]:
		var path := "%s.%s" % [stem, end]
		if FileAccess.file_exists(path + NEW) and DirAccess.rename_absolute(path + NEW, path) != OK:
			return false
	return true
