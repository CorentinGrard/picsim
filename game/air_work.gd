class_name AirWork
extends RefCounted
## Prepares the air for a flight, once for each: behind the first page already, if the player likes. Remembers how long that
## takes on this computer.

## The air of the whole country comes first, then that around the glider in finer cells. The progress reaches this between
## them.
const COUNTRY := 0.35
## Seconds that each takes if nobody knows better, by the width of the cells, metres.
const USUAL := {60.0: [32.0, 36.0], 40.0: [36.0, 70.0], 32.0: [36.0, 120.0], 24.0: [36.0, 230.0]}
const LEAST := 2.0

var settings: Settings
var flight: GliderFlight
## The terrain (see `Shelf`), and the folder with the air that is kept.
var tiles := PackedStringArray()
var saved := ""
## What air the glider has, or will have. Empty for none.
var _for := ""
## A glider has flown in it: its clouds are no longer those of the start.
var used := false
var _began := 0
var _was_kept := false
## Seconds that the country took, once it is done.
var _country := 0.0
var _done := false


func _init(new_settings: Settings, new_flight: GliderFlight) -> void:
	settings = new_settings
	flight = new_flight


static func _name(home: Array, weather: Dictionary, detail: float) -> String:
	return "%.5f %.5f %s %s" % [home[0], home[1], detail, JSON.stringify(weather, "", true, true)]


## A day that says of no height that its temperatures belong to it is that of the start.
func _say_where(home: Array, weather: Dictionary) -> void:
	if not weather.has("station"):
		weather.station = flight.ground_height(home[0], home[1])


## The cells that the player has chosen, metres.
func detail() -> float:
	return settings.value("detail")


## Prepares this air unless it is there already, or on its way. Returns whether anything had to begin.
func start(home: Array, weather: Dictionary, with_detail: float) -> bool:
	_say_where(home, weather)
	var wanted := _name(home, weather, with_detail)
	if wanted == _for and not used:
		return false
	_for = wanted
	used = false
	_done = false
	_was_kept = flight.is_air_kept(home[0], home[1], weather, with_detail, saved)
	_began = Time.get_ticks_msec()
	_country = 0.0
	flight.start_air(tiles, home[0], home[1], weather, with_detail, saved)
	return true


## The glider has other air, or none.
func forget() -> void:
	_for = ""


## From 0 to 1. Call it while it works: at the end, it remembers how long that took.
func progress() -> float:
	var done := flight.air_progress()
	var passed := (Time.get_ticks_msec() - _began) / 1000.0
	if done >= COUNTRY and _country == 0.0:
		_country = passed
	if done >= 1.0 and not _done:
		_done = true
		if not _was_kept and _for != "":
			var took: Dictionary = settings.value("took").duplicate()
			took[_key(settings.value("detail"))] = [_country, passed - _country]
			settings.store("took", took)
	return done


## Seconds until it is ready.
func left() -> float:
	var done := progress()
	if done >= 1.0:
		return 0.0
	if _was_kept:
		return 1.0
	var passed := (Time.get_ticks_msec() - _began) / 1000.0
	var both := _parts()
	# What this one has shown so far counts more and more.
	if done < COUNTRY:
		var part := done / COUNTRY
		var country := lerpf(both[0], passed / maxf(part, 0.001), smoothstep(0.03, 0.3, part))
		return country * (1.0 - part) + both[1] * country / both[0]
	var part := (done - COUNTRY) / (1.0 - COUNTRY)
	var local := lerpf(both[1] * _country / both[0], (passed - _country) / maxf(part, 0.001), smoothstep(0.03, 0.3, part))
	return local * (1.0 - part)


## Seconds that both parts take on this computer.
func _parts() -> Array:
	var kept: Variant = settings.value("took").get(_key(detail()))
	if kept is Array and kept.size() == 2 and kept.all(Settings.is_number):
		return kept.map(func(seconds: float) -> float: return clampf(seconds, LEAST, 3600.0))
	return USUAL.get(detail(), USUAL[32.0])


## Seconds that new air takes on this computer.
func takes() -> float:
	var both := _parts()
	return both[0] + both[1]


static func _key(cells: float) -> String:
	return "%d" % roundi(cells)


## Whether this air needs no waiting.
func is_ready(home: Array, weather: Dictionary) -> bool:
	_say_where(home, weather)
	return _name(home, weather, detail()) == _for and not used and flight.air_progress() >= 1.0 or flight.is_air_kept(home[0], home[1], weather, detail(), saved)


## How long new air takes, in words.
func words() -> String:
	var seconds := takes()
	if seconds < 60.0:
		return Words.say("New air: ready in about %d s", maxi(ceili(seconds / 10.0) * 10, 10))
	return Words.say("New air: ready in about %d min", maxi(roundi(seconds / 60.0), 1))
