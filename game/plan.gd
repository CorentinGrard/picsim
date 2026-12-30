class_name Plan
extends RefCounted
## The flight that comes next: which glider, in what weather, and from where. Pages change it.

signal changed

const MADE := {wood = "wood and fabric", metal = "metal", glass = "glass fibre", late = "glass and carbon fibre"}

var settings: Settings
var flight: GliderFlight
## A real day is told for one place. That moves along when the airfield is so far from it, metres.
const TOLD_FOR := 60000.0
## Knows real days, and the place they are asked for: latitude and longitude, with the height of the ground there. Any other
## day is told for the airfield of the start: see `ground`.
var service: RealWeather
var place := [0.0, 0.0]
var station := 0.0
var gliders: Array[Dictionary] = []
## Airfields: each with its `title`, its `code`, where it is (`at`), and its `runways`.
var fields: Array[Dictionary] = []

var glider := {}
var people := 170.0
var water := 0.0
var weather: Weather
var field := {}
var runway := {}
## One of `StartPage.BEGINNINGS`, and how far an aeroplane tows the glider, metres above the airfield.
var begin := "high"
var tow := 600.0


func use(new_settings: Settings, new_flight: GliderFlight, new_service: RealWeather, new_place: Array, new_station: float, runways: Array) -> void:
	settings = new_settings
	flight = new_flight
	service = new_service
	place = new_place
	station = new_station
	gliders = GliderFlight.gliders()
	fields = fields_of(runways)
	recall()


## Another plan like this one.
func copy() -> Plan:
	var made := Plan.new()
	for what: String in ["settings", "flight", "service", "gliders", "fields"]:
		made.set(what, get(what))
	made.take(self)
	return made


## Becomes like another one.
func take(other: Plan) -> void:
	for what: String in ["glider", "people", "water", "field", "runway", "place", "station", "begin", "tow"]:
		set(what, other.get(what))
	weather = other.weather.copy()
	changed.emit()


## Goes back to the last flight.
func recall() -> void:
	glider = with_id(settings.value("glider"))
	people = clampf(settings.value("people"), 55.0, 110.0 * glider.seats)
	water = clampf(settings.value("water"), 0.0, glider.water)
	begin = settings.value("begin")
	tow = settings.value("tow")
	_take_runway(settings.value("runway"))
	_bring_kept(settings.value("weather"))
	changed.emit()


## The runway of this name, or else the first one.
func _take_runway(wanted: String) -> void:
	field = {}
	runway = {}
	for near in fields:
		for one: Dictionary in near.runways:
			if runway.is_empty() or one.name == wanted:
				field = near
				runway = one
	_look_around()


## Real days are told for where the flight starts, and no flight starts on a runway that is not there.
func _look_around() -> void:
	if not runway.is_empty() and Places.metres(place, home()).length() > TOLD_FOR:
		station = ground()
		place = home()
	if not StartPage.BEGINNINGS.has(begin) or (runway.is_empty() and not StartPage.BEGINNINGS[begin].has("height")):
		begin = "high"


func _bring_kept(kept: Dictionary) -> void:
	var said: RealWeather.Day = service.of_day(place[0], place[1], kept.date) if service and RealWeather.is_date(kept.get("date")) else null
	weather = bring(Weather.from_kept(kept, said, station, place))


## The same flight in other land, from the same runway if that has it.
func move(new_place: Array, new_station: float, runways: Array) -> void:
	place = new_place
	station = new_station
	fields = fields_of(runways)
	var kept := weather.kept()
	_take_runway(runway.get("name", ""))
	_bring_kept(kept)
	changed.emit()


## The same flight from another airfield.
func start_from(new_field: Dictionary, new_runway := {}) -> void:
	var kept := weather.kept()
	var was := place
	field = new_field
	runway = new_runway if not new_runway.is_empty() else new_field.runways[0]
	_look_around()
	if place == was:
		bring(weather)
	else:
		_bring_kept(kept)
	changed.emit()


## The airfield that is nearest to a place, within so many metres. Empty without one.
func field_near(there: Array, within: float) -> Dictionary:
	var best := {}
	for one in fields:
		var away := Places.metres(there, one.at).length()
		if away < within:
			within = away
			best = one
	return best


## Keeps it as the last flight.
func remember() -> void:
	settings.store("glider", glider.id)
	settings.store("people", people)
	settings.store("water", water)
	settings.store("weather", weather.kept())
	settings.store("runway", runway.get("name", ""))
	settings.store("begin", begin)
	settings.store("tow", tow)


func load_of() -> Dictionary:
	return {glider = glider.id, name = glider.name, people = people, water = water}


## Where its air is prepared, and most flights start: the middle of the runway, or of the terrain.
func home() -> Array:
	return middle_of(runway) if not runway.is_empty() else place


## Height of the ground there, metres.
func ground() -> float:
	var at := home()
	return station if runway.is_empty() else flight.ground_height(at[0], at[1])


## A kind of day as it would be there.
func bring(day: Weather) -> Weather:
	return day.bring_to(ground(), home())


static func middle_of(one: Dictionary) -> Array:
	return [(one.ends[0][0] + one.ends[1][0]) / 2.0, (one.ends[0][1] + one.ends[1][1]) / 2.0]


## A glider of this program, or the first one.
func with_id(id: String) -> Dictionary:
	for one in gliders:
		if one.id == id:
			return one
	return gliders[0]


func name_of(id: String) -> String:
	for one in gliders:
		if one.id == id:
			return one.name
	return id


## "Twin III" rather than all that its maker calls it.
static func short(name_of_glider: String) -> String:
	for maker: String in ["Grob G 103 C ", "Schleicher ", "Schempp-Hirth ", "Rolladen-Schneider ", "Glaser-Dirks ", "DG Flugzeugbau ", "Schneider ", "Grob ", "Scheibe ", "Slingsby "]:
		if name_of_glider.begins_with(maker) and name_of_glider.length() > maker.length() + 1:
			return name_of_glider.trim_prefix(maker)
	return name_of_glider


## Seats, what it is made of, and its span.
static func kind_of(one: Dictionary) -> String:
	return " · ".join([Words.say("Two seats" if one.seats == 2 else "One seat"), Words.say(MADE[one.build]), Words.say("%.1f m", one.span)])


## Airfields from runways, whose names begin with the airfield's own, perhaps after its code.
static func fields_of(runways: Array) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for one: Dictionary in runways:
		var read := _read(one.name)
		var title := field_named(one.name)
		var at := [(one.ends[0][0] + one.ends[1][0]) / 2.0, (one.ends[0][1] + one.ends[1][1]) / 2.0]
		var known := found.filter(func(f: Dictionary) -> bool: return f.title == title and Places.metres(f.at, at).length() < 5000.0)
		if known.is_empty():
			found.append({title = title, code = read.get_string(1), at = at, runways = [one.merged({number = read.get_string(3)})]})
		else:
			known[0].runways.append(one.merged({number = read.get_string(3)}))
	return found


## The code of the airfield, its name and the numbers of the runway, from the name of a runway.
static func _read(runway_name: String) -> RegExMatch:
	return RegEx.create_from_string("^(?:([A-Z]{4}) )?(.*?)\\s*(\\d\\d[A-Z]?/\\d\\d[A-Z]?|\\d\\d[LRC])?$").search(runway_name)


## What people call the airfield of this runway.
static func field_named(runway_name: String) -> String:
	var title := _read(runway_name).get_string(2)
	return title if title != "" else runway_name


static func length_of(one: Dictionary) -> float:
	return Places.metres(one.ends[0], one.ends[1]).length()


## The number of the runway for whoever lands against this wind, or nothing.
static func number_against(one: Dictionary, wind_from: float) -> String:
	var numbers: PackedStringArray = one.get("number", "").split("/")
	if numbers.size() != 2:
		return ""
	var off := func(number: String) -> float: return absf(wrapf(number.left(2).to_float() * 10.0 - wind_from, -180.0, 180.0))
	return numbers[0] if off.call(numbers[0]) <= off.call(numbers[1]) else numbers[1]


## Where the flight begins, on a line of its own.
func beginning() -> String:
	var said: String = StartPage.BEGINNINGS[begin].from
	return Words.say(said, field.title) if not field.is_empty() else Words.say("High above the middle of the terrain")


## What to call the flight: the day, and the land below.
func title() -> String:
	var home: Array = field.at if not field.is_empty() else place
	var near := Places.summit_near(home[0], home[1], 12000.0)
	var there := ""
	if not near.is_empty() and StartPage.BEGINNINGS[begin].has("heading"):
		there = Places.over(near)
	elif not field.is_empty():
		there = Words.say("at %s", field.title)
	return "\n".join([weather.title(), there]).strip_edges()
