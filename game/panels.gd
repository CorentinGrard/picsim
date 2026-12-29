class_name Panels
extends RefCounted
## The panels that can be chosen: those that come with the game, and the player's own files. It remembers which one each glider has.

const READY := "res://panels/"
## Those that come with the game, for each board, and what the player reads.
const NAMES := {"delivered" = "As delivered", "cross-country" = "Cross-country"}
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
	var name: Variant = _settings.value("panels").get(glider)
	var found: InstrumentPanel = ready_made(board_of(glider), name) if name is String and NAMES.has(name) else null
	return found if found else as_delivered(glider)
