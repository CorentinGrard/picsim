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
	volume = 0.8, vario_sound = true,
	# What the real stick, pedals and levers do (see rig.gd), and how far they move before anything happens.
	rig = {}, slack = 0.04,
	automatic_pedals = true, automatic_flaps = true, mouse = 1.0, numbers = true, help = true, keep_flights = true,
	# The last flight.
	glider = "twin3", people = 170.0, water = 0.0, weather = {}, detail = 32.0, begin = "high", tow = 600.0, runway = "",
	# Lessons that were passed: how many marks were good, and how many there were.
	lessons = {},
}

var _file := ConfigFile.new()
var _path := ""


func _init(path: String) -> void:
	_path = path
	# Missing on the first day.
	_file.load(path)


func value(key: String) -> Variant:
	return _file.get_value("settings", key, USUAL[key])


## How to draw without waiting for the screen. Wayland never shows parts of two pictures at once, so it has no such
## mode: there, the screen takes the newest picture, and the game doesn't wait either.
static func without_waiting() -> DisplayServer.VSyncMode:
	return DisplayServer.VSYNC_MAILBOX if DisplayServer.get_name() == "Wayland" else DisplayServer.VSYNC_DISABLED


func store(key: String, new_value: Variant) -> void:
	if value(key) == new_value:
		return
	_file.set_value("settings", key, new_value)
	_file.save(_path)
	changed.emit(key)
