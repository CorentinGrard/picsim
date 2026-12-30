class_name Plan
extends RefCounted
## The flight that comes next: which glider, in what weather, and from where. Pages change it.

signal changed

const MADE := {wood = "wood and fabric", metal = "metal", glass = "glass fibre", late = "glass and carbon fibre"}

var settings: Settings
var flight: GliderFlight
## A real day is told for one place. That moves along when the airfield is so far from it, metres.
const TOLD_FOR := 60000.0
const ABOVE := 900.0
## A place farther from any airfield than this is said in degrees, metres.
const SAID_FROM := 150000.0
## Where a place in the sky lies from the nearest airfield, from the north on, clockwise.
const AWAY := ["%d km north of %s", "%d km north-east of %s", "%d km east of %s", "%d km south-east of %s", "%d km south of %s", "%d km south-west of %s", "%d km west of %s", "%d km north-west of %s"]
## Knows real days, and the place they are asked for: latitude and longitude, with the height of the ground there. Any other
## day is told for the airfield of the start: see `ground`.
var service: RealWeather
var place := [0.0, 0.0]
var station := 0.0
## Says whether a flight can start over a place. The menu knows which land is open.
var is_land := func(there: Array) -> bool: return Shelf.is_place(there)
var gliders: Array[Dictionary] = []
## Airfields: each with its `title`, its `code`, where it is (`at`), and its `runways`.
var fields: Array[Dictionary] = []

var glider := {}
var people := 170.0
var water := 0.0
var weather: Weather
var field := {}
var runway := {}
## Latitude and longitude of a start in the sky away from any airfield. Then there is no `field`, and no `runway`.
var spot := []
## One of `StartPage.BEGINNINGS`, how far an aeroplane tows the glider, metres above the airfield, and how high above the
## ground a flight begins in the sky, metres.
var begin := "high"
var tow := 600.0
var above := ABOVE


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
	for what: String in ["settings", "flight", "service", "is_land", "gliders", "fields"]:
		made.set(what, get(what))
	made.take(self)
	return made


## Becomes like another one.
func take(other: Plan) -> void:
	for what: String in ["glider", "people", "water", "field", "runway", "spot", "place", "station", "begin", "tow", "above"]:
		set(what, other.get(what))
	weather = other.weather.copy()
	changed.emit()


## Goes back to the last flight.
func recall() -> void:
	glider = with_id(settings.value("glider"))
	people = clampf(settings.value("people"), 55.0, 110.0 * glider.seats)
	water = clampf(settings.value("water"), 0.0, glider.water)
	tow = settings.value("tow")
	above = above_for(settings.value("begin"), settings.value("above"))
	begin = start_called(settings.value("begin"))
	_take_place(settings.value("spot"), settings.value("runway"))
	_bring_kept(settings.value("weather"))
	changed.emit()


## The start of this name. Up to version 0.3.0, a start in the sky was called `higher` when it was 2,500 m above the airfield:
## settings, kept flights and commands may still say so.
static func start_called(called: String) -> String:
	return "high" if called == "higher" else called


static func above_for(called: String, height: float) -> float:
	return 2500.0 if called == "higher" else height


## This place in the sky if there is land below, or the runway of this name, or else the first one.
func _take_place(there: Array, wanted: String) -> void:
	field = {}
	runway = {}
	spot = there if is_land.call(there) else []
	if not spot.is_empty():
		_look_around()
		return
	for near in fields:
		for one: Dictionary in near.runways:
			if runway.is_empty() or one.name == wanted:
				field = near
				runway = one
	_look_around()


## Real days are told for where the flight starts, and no flight starts on a runway that is not there.
func _look_around() -> void:
	if Places.metres(place, home()).length() > TOLD_FOR:
		station = ground()
		place = home()
	if not StartPage.BEGINNINGS.has(begin) or runway.is_empty():
		begin = "high"


func _bring_kept(kept: Dictionary) -> void:
	var said: RealWeather.Day = service.of_day(place[0], place[1], kept.date) if service and RealWeather.is_date(kept.get("date")) else null
	weather = bring(Weather.from_kept(kept, said, station, place))


## The same flight in other land, from the same place if that has it.
func move(new_place: Array, new_station: float, runways: Array) -> void:
	place = new_place
	station = new_station
	fields = fields_of(runways)
	var kept := weather.kept()
	_take_place(spot, runway.get("name", ""))
	_bring_kept(kept)
	changed.emit()


## The same flight from another airfield.
func start_from(new_field: Dictionary, new_runway := {}) -> void:
	_start_at([], new_field, new_runway if not new_runway.is_empty() else new_field.runways[0])


## The same flight from a place in the sky.
func start_over(there: Array) -> void:
	_start_at(there, {}, {})


func _start_at(there: Array, new_field: Dictionary, new_runway: Dictionary) -> void:
	var kept := weather.kept()
	var was := place
	spot = there
	field = new_field
	runway = new_runway
	_look_around()
	if place == was:
		bring(weather)
	else:
		_bring_kept(kept)
	changed.emit()


## The airfield that is nearest to a place, within so many metres. Empty without one.
func field_near(there: Array, within: float) -> Dictionary:
	return nearest(there, fields, within)


static func nearest(there: Array, among: Array[Dictionary], within: float) -> Dictionary:
	var best := {}
	for one in among:
		var away := Places.metres(there, one.at).length()
		if away < within:
			within = away
			best = one
	return best


## This flight, or the same from the nearest airfield if it begins elsewhere: lessons need one.
func from_airfield() -> Plan:
	if not field.is_empty():
		return self
	var near := copy()
	var found := field_near(home(), INF)
	if not found.is_empty():
		near.start_from(found)
	return near


## Keeps it as the last flight.
func remember() -> void:
	settings.store("glider", glider.id)
	settings.store("people", people)
	settings.store("water", water)
	settings.store("weather", weather.kept())
	remember_start()


func remember_start() -> void:
	settings.store("runway", runway.get("name", ""))
	settings.store("begin", begin)
	settings.store("tow", tow)
	settings.store("above", above)
	settings.store("spot", spot)


func load_of() -> Dictionary:
	return {glider = glider.id, name = glider.name, people = people, water = water}


## Where its air is prepared, and most flights start: the middle of the runway, the place in the sky, or that of the land.
func home() -> Array:
	return middle_of(runway) if not runway.is_empty() else spot if not spot.is_empty() else place


## Height of the ground there, metres.
func ground() -> float:
	var at := home()
	return station if runway.is_empty() and spot.is_empty() else flight.ground_height(at[0], at[1])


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


## The `title` of an airfield, and its `code` if it begins with one.
static func without_code(full: String) -> Dictionary:
	var code := full.left(4)
	var has_code := full.length() > 5 and full[4] == " " and Array(code.split("")).all(func(letter: String) -> bool: return letter >= "A" and letter <= "Z")
	return {code = code, title = full.substr(5)} if has_code else {code = "", title = full}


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
	if begin == "high":
		return Words.say("%s above %s", [Words.metres(above), field.title]) if not field.is_empty() else Words.say("%s high, %s", [Words.metres(above), where()])
	return Words.say(StartPage.BEGINNINGS[begin].from, field.get("title", ""))


## The airfield of the start, or where the place in the sky lies.
func where() -> String:
	return field.title if not field.is_empty() else said_of(home(), fields)


## Where a place lies: over a summit, so far from the nearest of these airfields, or in degrees.
static func said_of(there: Array, among: Array[Dictionary]) -> String:
	var near := Places.summit_near(there[0], there[1], 2000.0)
	if not near.is_empty():
		return Places.over(near)
	var from := nearest(there, among, SAID_FROM)
	if from.is_empty():
		var north: String = Weather.COMPASS[0 if there[0] >= 0.0 else 4]
		var east: String = Weather.COMPASS[2 if there[1] >= 0.0 else 6]
		return Words.decimals("%.2f° %s, %.2f° %s" % [absf(there[0]), Words.say(north, [], "compass"), absf(there[1]), Words.say(east, [], "compass")])
	var off := Places.metres(from.at, there)
	return Words.say(AWAY[posmod(roundi(rad_to_deg(atan2(off.x, off.y)) / 45.0), 8)], [maxi(roundi(off.length() / 1000.0), 1), from.title])


## The same words at the beginning of a line.
static func large_first(words: String) -> String:
	return words.left(1).to_upper() + words.substr(1)


## What to call the flight: the day, and the land below.
func title() -> String:
	var there_at := home()
	var near := Places.summit_near(there_at[0], there_at[1], 12000.0)
	var there := ""
	if not near.is_empty() and StartPage.BEGINNINGS[begin].has("heading"):
		there = Places.over(near)
	elif not field.is_empty():
		there = Words.say("at %s", field.title)
	else:
		var beside := field_near(there_at, SAID_FROM)
		there = Words.say("near %s", beside.title) if not beside.is_empty() else ""
	return "\n".join([weather.title(), there]).strip_edges()
