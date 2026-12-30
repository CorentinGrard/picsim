class_name Settings
extends RefCounted
## What the player prefers, kept from one flight to the next in `user://settings.cfg`.

signal changed(key: String)

const USUAL := {
	# Empty: that of the computer.
	language = "",
	fullscreen = false, vsync = true, interface = 1.0, render_scale = 1.0, msaa = 1, clouds = 0.5, ground = 1, shadows = 1000.0, trees = 2000.0,
	wind = false,
	# VR.
	headset = false,
	# Height of the view from the cockpit, degrees, the screen in inches and how far it is, metres.
	view = 65.0, screen = 24.0, distance = 0.6,
	# Where the dials are: in the drawn cockpit, or across the "bottom" or the "top" of the picture.
	dials = "cockpit",
	# Whether the flight computer has a window of its own, and where that was: position and size, pixels.
	apart = false, apart_at = [], apart_fills = false,
	# Whether real flight computers may hear the flight over the network.
	send = false,
	volume = 0.8, vario_sound = true,
	# What the real stick, pedals and levers do (see rig.gd), and how far they move before anything happens.
	rig = {}, slack = 0.04,
	automatic_pedals = true, automatic_flaps = true, mouse = 1.0, numbers = true, help = true, keep_flights = true,
	# How far stick and pedals are moved, in the corner.
	display = false,
	# Pages of the menu: whether the landscape is blurred behind them, and whether they slide and fade.
	blur = true, movement = true,
	# Whether the air of the last flight is prepared behind the first page, and how long that took, seconds, by its detail.
	prepare = true, took = {},
	# Whether the player has said if they have flown before.
	known = false,
	# The last flight.
	glider = "twin3", people = 170.0, water = 0.0, weather = {}, detail = 32.0, begin = "high", tow = 600.0, above = 900.0, runway = "", spot = [],
	# Where the land lies that is opened, latitude and longitude, the folder for more of it, if not the usual one, and the squares
	# that were asked for but have not arrived yet (see `Fetcher`).
	home = [], land = "", wanted = [],
	# Whether services may send finer images of the ground during the flight, and how much room those may take, GB.
	finer = false, finer_room = 10.0,
	# The panel of each glider, by its name (see `Panels`), unless it is the one that it was delivered with.
	panels = {},
	# Lessons that were passed: how many marks were good, and how many there were.
	lessons = {},
}
## The least and the most of what would make the game useless, or stop it, if a damaged file said something else.
const LIMITS := {
	interface = [0.5, 3.0], render_scale = [0.25, 2.0], msaa = [0, 3], clouds = [0.1, 1.0], ground = [0, 2], shadows = [0.0, 5000.0], trees = [0.0, 10000.0],
	view = [15.0, 85.0], screen = [5.0, 200.0], distance = [0.1, 20.0], volume = [0.0, 1.0], slack = [0.0, 0.5], mouse = [0.05, 20.0],
	people = [0.0, 500.0], water = [0.0, 1000.0], detail = [16.0, 200.0], tow = [100.0, 5000.0], above = [200.0, 4000.0],
	finer_room = [1.0, 100.0],
}

var _file := ConfigFile.new()
var _path := ""


func _init(path: String) -> void:
	_path = path
	# Missing on the first day.
	_file.load(path)


func value(key: String) -> Variant:
	return right(key, _file.get_value("settings", key, USUAL[key]))


## What was kept of a setting, or what is usual if that makes no sense: the file may be damaged, or come from another
## version.
static func right(key: String, kept: Variant) -> Variant:
	var given: Variant = sound(kept, USUAL[key])
	return clamp(given, LIMITS[key][0], LIMITS[key][1]) if LIMITS.has(key) else given


## The same if it is of the same kind as `usual`, otherwise `usual`.
static func sound(kept: Variant, usual: Variant) -> Variant:
	if is_number(usual):
		return kept if is_number(kept) else usual
	return kept if typeof(kept) == typeof(usual) else usual


static func is_number(kept: Variant) -> bool:
	return kept is int or kept is float and is_finite(kept)


## How to draw without waiting for the screen. Wayland never shows parts of two pictures at once, so it has no such
## mode: there, the screen takes the newest picture, and the game doesn't wait either.
static func without_waiting() -> DisplayServer.VSyncMode:
	return DisplayServer.VSYNC_MAILBOX if DisplayServer.get_name() == "Wayland" else DisplayServer.VSYNC_DISABLED


func store(key: String, new_value: Variant) -> void:
	if value(key) == new_value:
		return
	_file.set_value("settings", key, new_value)
	# Whole or not at all, even if the computer stops meanwhile.
	if _file.save(_path + ".part") == OK:
		DirAccess.rename_absolute(_path + ".part", _path)
	changed.emit(key)
