class_name StoryBar
extends PanelContainer
## How high a flight was, with its length, its highest point and how far it went.

var _name := Look.label("", Look.PART)
var _under := Look.soft("")
var _words := Look.column(1)
var _curve := HeightCurve.new()
var _figures := {}


func _init(tall: float, kind := Look.BIG) -> void:
	Look.glass(self)
	var space := Look.around(27, 18)
	add_child(space)
	var line := Look.line(25)
	space.add_child(line)
	_words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_words.add_child(_name)
	_words.add_child(_under)
	line.add_child(_words)
	_curve.custom_minimum_size = Vector2(200, tall)
	_curve.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(_curve)
	for what: String in ["in the air", "highest", "flown"]:
		var column := Look.column(-2)
		column.custom_minimum_size.x = 150
		column.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		_figures[what] = Look.figure(what, kind)
		for label: Label in _figures[what]:
			column.add_child(label)
		line.add_child(column)


## `story` as `GliderFlight.story_so_far` tells it.
func tell(story: Dictionary, highest: float, words := "", under := "") -> void:
	_words.visible = words != ""
	_name.text = words
	_under.text = under
	_curve.heights = story.get("heights", PackedFloat32Array())
	_figures["in the air"][0].text = Words.time(story.get("length", 0.0))
	_figures["highest"][0].text = Words.metres(highest)
	_figures["flown"][0].text = Words.say("%s km", Words.number(story.get("flown", 0.0) / 1000.0))
