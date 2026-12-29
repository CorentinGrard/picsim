class_name DebriefPage
extends Page
## What the instructor says after a lesson.

var _title: Label
var _said := Look.label("")
var _marks := Look.column(0)
var _frame := PanelContainer.new()
var _side := PanelContainer.new()
var _circles := Circles.new()
var _centred := Look.soft_text("")
var _next: Button
var _again: Button
var _fly_on: Button
## The lesson's title, what the simulation said about it, and the title of the next lesson, to say it in another language.
var _shown := []


func _init() -> void:
	super(Behind.LEFT)


func build() -> void:
	var words := Look.column(5)
	top.add_child(words)
	_title = Look.label("", Look.TITLE)
	words.add_child(_title)
	_said.add_theme_font_size_override("font_size", 21)
	words.add_child(_said)
	var both := Look.line(25)
	middle.add_child(both)
	Look.glass(_frame)
	_frame.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	both.add_child(_frame)
	var space := Look.around(28, 10)
	_frame.add_child(space)
	space.add_child(_marks)
	Look.glass(_side)
	_side.custom_minimum_size.x = 440
	_side.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	both.add_child(_side)
	var rows := Look.rows(_side, 25, 10)
	rows.add_child(Look.label("Your circles, from above", Look.PART))
	_circles.custom_minimum_size.y = 280
	rows.add_child(_circles)
	rows.add_child(_centred)
	other("Main page", func() -> void: menu.left.emit(), "", "Esc")
	other("Watch it", func() -> void: menu.watched.emit(), "eye")
	_again = other("Again", func() -> void: menu.restarted.emit(), "rotate-ccw")
	_fly_on = other("Fly on", func() -> void: menu.resumed.emit(), "play")
	_next = next("Next lesson", func() -> void: menu.lesson_wanted.emit())


## `lesson` is what `GliderFlight.lesson` says at the end, and `following` the lesson that comes next, if there is one.
## `goes_on` tells whether the glider still flies. `circles` are the last ones, see `GliderFlight.circles`.
func tell(name_of_it: String, lesson: Dictionary, following: Dictionary, goes_on: bool, circles := {}) -> void:
	_shown = [name_of_it, lesson, following.get("title", "")]
	_next.visible = lesson.state == "passed" and not following.is_empty()
	_fly_on.visible = goes_on
	# Only one of them is the next step.
	_again.theme_type_variation = Look.GLASS_BUTTON if _next.visible else Look.NEXT_BUTTON
	var about_circles: bool = lesson.marks.any(func(m: Dictionary) -> bool: return m.what == "Bank in the circles")
	_side.visible = about_circles and _circles.show_circles(circles)
	refresh()


func first() -> Button:
	return _next if _next.visible else _again


func escape() -> bool:
	menu.left.emit()
	return true


## The number of good marks.
static func good(lesson: Dictionary) -> int:
	return lesson.marks.filter(func(m: Dictionary) -> bool: return m.good).size()


func refresh() -> void:
	if _shown.is_empty():
		return
	var lesson: Dictionary = _shown[1]
	_title.text = Words.say(_shown[0])
	_next.text = Words.say("Next: %s", Words.say(_shown[2]))
	_centred.text = "" if not _side.visible else Words.say("Your last circles were better centred than the first.") if _circles.better else Words.say("The strongest lift was outside of your circles. Move them there.") if _circles.beside else ""
	_centred.visible = _centred.text != ""
	if lesson.state == "failed":
		_said.text = Words.say(lesson.why) + " " + Words.say("Try it again.")
	elif good(lesson) == lesson.marks.size():
		_said.text = Words.say("Very well done!")
	else:
		_said.text = Words.say("Passed. %d of %d were good. Here is what to work on.", [good(lesson), lesson.marks.size()])
	_frame.visible = not lesson.marks.is_empty()
	for old in _marks.get_children():
		_marks.remove_child(old)
		old.queue_free()
	for i: int in lesson.marks.size():
		if i > 0:
			_marks.add_child(Look.rule())
		_marks.add_child(_row(lesson.marks[i]))


static func _row(mark: Dictionary) -> Control:
	var line := Look.line(20)
	line.custom_minimum_size.y = 72 if mark.advice == "" else 106
	var sign_before := LessonsPage.Mark.new()
	sign_before.colour = Look.GREEN if mark.good else Look.NEXT
	sign_before.sign_shown = "check" if mark.good else "arrow-right"
	line.add_child(sign_before)
	var words := Look.column(6)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(words)
	var above := Look.line(12)
	words.add_child(above)
	var what := Look.label(mark.what, Look.STRONG_WORDS)
	what.add_theme_font_size_override("font_size", 21)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	above.add_child(what)
	above.add_child(Look.soft(Words.say(mark.found[0], Array(mark.found[1]))))
	if mark.advice != "":
		words.add_child(Look.text(Words.say(mark.advice)))
	return line


## The way of the glider through the air, and where the air rose most.
class Circles:
	extends Control

	var better := false
	## The strongest lift was outside of the last circles.
	var beside := false
	var _points := PackedVector2Array()
	var _lift := Vector2.ZERO
	var _radius := 100.0

	## Returns false if there is too little to show.
	func show_circles(circles: Dictionary) -> bool:
		_points = circles.get("points", PackedVector2Array())
		var lifts: PackedFloat32Array = circles.get("lifts", PackedFloat32Array())
		better = false
		beside = false
		queue_redraw()
		if _points.size() < 20:
			return false
		# The middle of the places where it rose, each counting as much as it rose there more than on average.
		var mean := 0.0
		for lift in lifts:
			mean += lift / lifts.size()
		var weight := 0.0
		_lift = Vector2.ZERO
		for i in _points.size():
			var more := maxf(lifts[i] - mean, 0.0)
			_lift += _points[i] * more
			weight += more
		if weight <= 0.0:
			return false
		_lift /= weight
		# So a lift inside of the circles is not known better than this. What counts is how much it changes along them.
		var third := _points.size() / 3
		var middles := [Vector2.ZERO, Vector2.ZERO]
		for i in third:
			middles[0] += _points[i] / third
			middles[1] += _points[-1 - i] / third
		_radius = 0.0
		for i in third:
			_radius += _points[-1 - i].distance_to(middles[1]) / third
		better = middles[1].distance_to(_lift) < 0.8 * middles[0].distance_to(_lift)
		beside = middles[1].distance_to(_lift) > 0.5 * _radius
		return true

	func _draw() -> void:
		if _points.size() < 2:
			return
		var low := _points[0]
		var high := _points[0]
		for p in _points:
			low = low.min(p)
			high = high.max(p)
		var wide := (high - low).max(Vector2(50, 50))
		# The words stand below.
		var each := minf((size.x - 40.0) / wide.x, (size.y - 90.0) / wide.y)
		var middle := Vector2(size.x / 2.0, (size.y - 50.0) / 2.0)
		var at := func(p: Vector2) -> Vector2: return middle + (p - (low + high) / 2.0) * Vector2(each, -each)
		var lift: Vector2 = at.call(_lift)
		for i in 24:
			draw_circle(lift, 1.1 * _radius * each * (1.0 - i / 24.0), Color(Look.RED, 0.045), true, -1.0, true)
		var line := PackedVector2Array()
		var colours := PackedColorArray()
		for i in _points.size():
			line.append(at.call(_points[i]))
			colours.append(Color(Look.INK, lerpf(0.25, 1.0, float(i) / _points.size())))
		draw_polyline_colors(line, colours, 2.4, true)
		var words := Words.say("strongest lift")
		var room := Look.STRONG.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, 17).x
		var pale := Color(1.0, 0.68, 0.60)
		var under := size.y - 8.0
		draw_line(Vector2(lift.x, minf(lift.y + 1.05 * _radius * each, under - 44.0)), Vector2(lift.x, under - 20.0), pale, 1.8, true)
		draw_string(Look.STRONG, Vector2(clampf(lift.x - room / 2.0, 0.0, size.x - room), under), words, HORIZONTAL_ALIGNMENT_LEFT, -1, 17, pale)
