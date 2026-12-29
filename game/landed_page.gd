class_name LandedPage
extends Page
## The end of a flight: how it touched the ground, and how the flight was.

var story := StoryBar.new(100, Look.FRONT_FIGURES)
var _name := Look.label("", Look.FRONT)
var _how := Look.label("")
## What to say, as a sentence with its numbers, to say it again in another language.
var _said := []


func _init() -> void:
	super(Behind.BOTTOM)


func build() -> void:
	var rows := Look.column(8)
	rows.alignment = BoxContainer.ALIGNMENT_END
	middle.add_child(rows)
	_name.add_theme_font_size_override("font_size", 58)
	_name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	rows.add_child(_name)
	_how.add_theme_font_size_override("font_size", 21)
	_how.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	rows.add_child(_how)
	rows.add_child(Look.gap(6))
	rows.add_child(story)
	other("Main page", func() -> void: menu.left.emit(), "", "Esc")
	other("Watch it", func() -> void: menu.watched.emit(), "eye")
	other("Look around", func() -> void: menu.resumed.emit(), "image")
	next("Fly again", func() -> void: menu.restarted.emit(), "play")


## `landing` is what `GliderFlight.landing` says.
func tell(landing: Dictionary) -> void:
	_said = [landing]
	refresh()


func refresh() -> void:
	if _said.is_empty():
		return
	var landing: Dictionary = _said[0]
	if landing.broken != "":
		_name.text = Words.say("Crash: the %s broke against %s", [Words.say(landing.broken), Words.say(landing.against, [], "against")])
	elif landing.sink > landing.firm:
		_name.text = Words.say("Hard landing: the glider needs an inspection")
	else:
		_name.text = Words.say("Smooth landing" if landing.sink < 0.8 else "Landed")
	# It may hit a tree long before the ground.
	var touched := landing.has("airspeed")
	var words := Words.say("Touched at %d km/h, sinking at %.1f m/s, %.1f g at most", [landing.airspeed, maxf(landing.sink, 0.0), landing.hardest]) + "." if touched else ""
	if touched and landing.stopped:
		words += " " + Words.say("Rolled %d m, stopped on %s", [landing.distance, Words.say(landing.on, [], "against")]) + "."
	_how.text = words
	_how.visible = touched
	story.tell(menu.flight.story_so_far(240), menu.highest)


func escape() -> bool:
	menu.left.emit()
	return true
