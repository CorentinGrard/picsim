class_name Panels
extends RefCounted
## The panels that can be chosen: those that come with the game, and the player's own files. It remembers which one each glider has.

const READY := "res://panels/"
## Those that come with the game, for each board, and what the player reads.
const NAMES := {"delivered" = "As delivered", "school" = "School", "cross-country" = "Cross-country", "vintage" = "Vintage"}
## The one that the player has made, for each glider.
const OWN := "own"
const OWN_NAME := "Mine"
const ENDING := ".panel"
## The board of gliders that have no model of their own.
const ORDINARY := "ordinary"

var folder: String
var _settings: Settings


func _init(settings: Settings, new_folder: String) -> void:
	_settings = settings
	folder = new_folder


static func board_of(glider: String) -> String:
	return glider if ResourceLoader.exists(READY + glider + "/delivered.json") else ORDINARY


static func ready_made(board: String, name: String) -> InstrumentPanel:
	return InstrumentPanel.read(READY + board + "/" + name + ".json")


static func as_delivered(glider: String) -> InstrumentPanel:
	return ready_made(board_of(glider), "delivered")


## The panel that the player has chosen for a glider.
func chosen(glider: String) -> InstrumentPanel:
	return panel(glider, key_of(glider))


## Which one that is: one of the `NAMES`, `OWN`, or the name of a file.
func key_of(glider: String) -> String:
	var key: Variant = _settings.value("panels").get(glider)
	return key if key is String and panel(glider, key) != null else "delivered"


func choose(glider: String, key: String) -> void:
	var all: Dictionary = _settings.value("panels").duplicate()
	all[glider] = key
	_settings.store("panels", all)


## One of them, or nothing if it is gone or made for another board.
func panel(glider: String, key: String) -> InstrumentPanel:
	if NAMES.has(key):
		return ready_made(board_of(glider), key)
	var found := InstrumentPanel.read(file_of(glider) if key == OWN else folder.path_join(key.validate_filename()))
	return found if found and found.board == board_of(glider) else null


func has_own(glider: String) -> bool:
	return panel(glider, OWN) != null


## The file of the player's own panel, to send to others.
func file_of(glider: String) -> String:
	return folder.path_join(glider + ENDING)


func save_own(glider: String, made: InstrumentPanel) -> Error:
	return made.write(file_of(glider))


## Those that a glider can have, with the `key` and the `name` of each.
func list(glider: String) -> Array[Dictionary]:
	var all: Array[Dictionary] = []
	for key: String in NAMES:
		all.append({key = key, name = NAMES[key]})
	if has_own(glider):
		all.append({key = OWN, name = OWN_NAME})
	if DirAccess.dir_exists_absolute(folder):
		for file in DirAccess.get_files_at(folder):
			if file.ends_with(ENDING) and not _is_own(file) and panel(glider, file):
				all.append({key = file, name = file.trim_suffix(ENDING)})
	return all


## Whether this file is the player's own panel for some glider.
static func _is_own(file: String) -> bool:
	return GliderFlight.gliders().any(func(one: Dictionary) -> bool: return one.id + ENDING == file)


## Copies the panel of another player to the others. Returns its key, or nothing if it is none.
func bring_in(path: String) -> String:
	var found := InstrumentPanel.read(path)
	if found == null:
		return ""
	var called := path.get_file().get_basename().validate_filename().left(30)
	if _is_own(called + ENDING) or called == "":
		called = found.title.validate_filename() if found.title != "" else "Panel"
	var file := called + ENDING
	var number := 1
	while FileAccess.file_exists(folder.path_join(file)) and InstrumentPanel.read(folder.path_join(file)).places != found.places or _is_own(file):
		number += 1
		file = "%s %d%s" % [called, number, ENDING]
	return file if found.write(folder.path_join(file)) == OK else ""
