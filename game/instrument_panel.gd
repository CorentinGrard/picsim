class_name InstrumentPanel
extends RefCounted
## Which instrument is in which place of a board. Kept as a small text file, which players can send to each other.
##
## A board is known by its name. Its places are called "front_1", "back_2" and so on, by seat and number.

const FORMAT := "picsim-panel-1"
## Closes a hole.
const BLANK := "blank"

var board := ""
var title := ""
## What is in each place: `kind`, and what else that instrument lets the player choose.
var places := {}


static func read(path: String) -> InstrumentPanel:
	var kept: Variant = null
	if path.begins_with("res://"):
		kept = (load(path) as JSON).data
	elif FileAccess.file_exists(path):
		var reader := JSON.new()
		if reader.parse(FileAccess.get_file_as_string(path)) == OK:
			kept = reader.data
	return of(kept)


## Whatever makes no sense is left out: a file may be damaged, or come from another version or another player. Nothing if it is
## no panel at all.
static func of(kept: Variant) -> InstrumentPanel:
	if not kept is Dictionary or kept.get("format") != FORMAT or not kept.get("board") is String or not kept.get("places") is Dictionary:
		return null
	var made := InstrumentPanel.new()
	made.board = kept.board
	made.title = str(kept.get("name", "")).left(40)
	for place: Variant in kept.places:
		if kept.places[place] is Dictionary:
			made.places[str(place)] = kept.places[place].duplicate(true)
	return made


func write(path: String) -> Error:
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	# Whole or not at all, even if the computer stops meanwhile.
	var file := FileAccess.open(path + ".part", FileAccess.WRITE)
	if file == null:
		return FileAccess.get_open_error()
	file.store_string(JSON.stringify({format = FORMAT, name = title, board = board, places = places}, "\t", false) + "\n")
	file.close()
	return DirAccess.rename_absolute(path + ".part", path)


func copy() -> InstrumentPanel:
	var made := InstrumentPanel.new()
	made.board = board
	made.title = title
	made.places = places.duplicate(true)
	return made


## What is in a place whose hole has this size: nothing that the game does not know, or that does not fit.
func kind_in(place: String, hole: String) -> String:
	var kind := str(places.get(place, {}).get("kind", BLANK))
	return kind if fits(kind, hole) else BLANK


## The face of what is in a place (see `Instruments`).
func face_in(place: String, hole: String) -> String:
	return Instruments.face_of(kind_in(place, hole), str(places.get(place, {}).get("unit", "")))


## Whether one of its instruments beeps. `holes` are those of the cockpit, with the `size` of each.
func has_sound(holes: Dictionary) -> bool:
	return holes.keys().any(func(place: String) -> bool: return Instruments.KINDS.get(kind_in(place, holes[place].size), {}).has("sound"))


## A smaller round instrument goes into a wider hole with a ring around it.
static func fits(kind: String, hole: String) -> bool:
	if kind == BLANK:
		return true
	return Instruments.KINDS.has(kind) and Instruments.KINDS[kind].made.any(
		func(size: String) -> bool: return size == hole or size.is_valid_int() and hole.is_valid_int() and int(size) < int(hole))


## How wide an instrument is compared with the hole that it is in.
static func part_of(kind: String, hole: String) -> float:
	var made: Array = Instruments.KINDS[kind].made
	return 1.0 if made.has(hole) else float(made[0]) / float(hole)
