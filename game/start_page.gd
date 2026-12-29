class_name StartPage
extends VBoxContainer
## Chooses where the flight begins.

signal changed

## Ways to start. On the ground, behind a winch or an aeroplane (`by`). High ones: over the airfield. The others follow
## the runway in use: distance before the threshold, distance to the left of the runway and height above it, in metres.
const BEGINNINGS := {
	winch = {title = "On the ground, behind a winch", by = "winch"},
	tow = {title = "On the ground, behind an aeroplane", by = "tow"},
	high = {title = "900 m above the airfield", height = 900.0, heading = 135.0},
	higher = {title = "2,500 m above the airfield", height = 2500.0, heading = 135.0},
	circuit = {title = "Circuit: downwind, 250 m", before = -350.0, left = 600.0, height = 250.0, turned = 180.0},
	final = {title = "Final approach, 130 m", before = 1100.0, left = 0.0, height = 130.0, turned = 0.0},
}

var settings: Settings
var runways: Array
var _list := ItemList.new()
var _begin := OptionButton.new()
var _tow: HSlider


func build(new_settings: Settings, new_runways: Array) -> void:
	settings = new_settings
	runways = new_runways
	add_theme_constant_override("separation", 14)
	add_child(Look.label("Airfield", Look.PART))
	_list.size_flags_vertical = Control.SIZE_EXPAND_FILL
	add_child(_list)
	for r in runways:
		_list.add_item(_line(r))
	var last := 0
	for i in runways.size():
		if runways[i].name == settings.value("runway"):
			last = i
	if not runways.is_empty():
		_list.select(last)
	_list.item_selected.connect(func(_i: int) -> void: changed.emit())
	var row := Look.row(self, "Begin")
	for key: String in BEGINNINGS:
		if runways.is_empty() and not BEGINNINGS[key].has("height"):
			continue
		_begin.add_item(BEGINNINGS[key].title)
		_begin.set_item_metadata(-1, key)
		if key == settings.value("begin"):
			_begin.select(_begin.item_count - 1)
	_begin.item_selected.connect(func(_i: int) -> void: _choose())
	row.add_child(_begin)
	_tow = Look.slider(self, "Towed up to", [300, 1500, 50], settings.value("tow"), func(v: float) -> String: return "%d m" % v, func(_v: float) -> void: changed.emit(), 190.0)
	_choose()


func _choose() -> void:
	# It keeps its place, or the list above would change size.
	_tow.get_parent().modulate.a = 1.0 if begin() == "tow" else 0.0
	_tow.editable = begin() == "tow"
	changed.emit()


## The language has changed.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		for i in _list.item_count:
			_list.set_item_text(i, _line(runways[i]))
		changed.emit()


static func _line(r: Dictionary) -> String:
	return "%s    %s" % [r.name, Words.say("%d m of %s, %d m wide", [length_of(r), Words.say(r.surface), r.width])]


func summary() -> String:
	return "%s, %s" % [runway().get("name", ""), Words.say(BEGINNINGS[begin()].title).to_lower()]


func runway() -> Dictionary:
	return {} if runways.is_empty() else runways[_list.get_selected_items()[0]]


func begin() -> String:
	return _begin.get_selected_metadata()


func remember() -> void:
	settings.store("runway", runway().get("name", ""))
	settings.store("begin", begin())
	settings.store("tow", tow())


## How far an aeroplane tows the glider, metres above the airfield.
func tow() -> float:
	return _tow.value


static func length_of(r: Dictionary) -> float:
	var north: float = (r.ends[1][0] - r.ends[0][0]) * 111200.0
	var east: float = (r.ends[1][1] - r.ends[0][1]) * 111200.0 * cos(deg_to_rad(r.ends[0][0]))
	return Vector2(north, east).length()
