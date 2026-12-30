class_name LessonsPage
extends Page
## Chooses a lesson. The simulation knows what each one asks (crates/soaring-core/src/lessons.rs).

var lessons: Array[Dictionary] = GliderFlight.lessons()
var _chosen := -1
var _under: Label
var _rows: Array[Dictionary] = []
var _number := Look.soft("")
var _name := Look.label("", Look.TITLE)
var _aim := Look.text("")
var _sky := SkySection.new(false, Vector4(ROUND, ROUND, ROUND, ROUND))
var _where := Look.soft_text("")

const ROUND := 8


func _init() -> void:
	super(Behind.LEFT)


func build() -> void:
	_under = title("Lessons", " ")[1]
	var both := Look.line(33)
	middle.add_child(both)
	var list := Look.column(8)
	list.custom_minimum_size.x = 540
	both.add_child(list)
	for i in lessons.size():
		_add_row(list, i)
	var frame := Look.glass(PanelContainer.new())
	frame.custom_minimum_size.x = 517
	frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	both.add_child(frame)
	var rows := Look.rows(frame, 29, 7)
	rows.add_child(_number)
	_name.add_theme_font_size_override("font_size", 40)
	_name.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	rows.add_child(_name)
	_aim.add_theme_font_size_override("font_size", 20)
	_aim.custom_minimum_size = Vector2(400, 78)
	rows.add_child(_aim)
	_sky.custom_minimum_size.y = 190
	rows.add_child(_sky)
	rows.add_child(Look.gap(4))
	_where.custom_minimum_size.x = 400
	rows.add_child(_where)
	var line := Look.line(10)
	rows.add_child(line)
	Look.button(line, "Another glider", func() -> void: menu.go("glider")).custom_minimum_size.y = 40
	Look.button(line, "Another airfield", func() -> void: menu.go("start")).custom_minimum_size.y = 40
	back()
	next("Take this lesson", _take)


func _add_row(list: Control, i: int) -> void:
	var space := Look.around(20, 0)
	var line := Look.line(17)
	space.add_child(line)
	var mark := Mark.new(str(i + 1))
	line.add_child(mark)
	var words := Look.label(lessons[i].title, Look.STRONG_WORDS)
	words.add_theme_font_size_override("font_size", 20)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(words)
	var how := Look.soft("", Look.SMALL)
	line.add_child(how)
	var card := Card.new(space)
	card.custom_minimum_size.y = 62
	card.pressed.connect(func() -> void:
		_chosen = i
		_show())
	card.taken.connect(_take)
	list.add_child(card)
	_rows.append({card = card, mark = mark, how = how})


## The first lesson that has not been passed, or the first of all.
func upcoming() -> int:
	for i in lessons.size():
		if not is_passed(i):
			return i
	return 0


func is_passed(i: int) -> bool:
	return _passed().has(lessons[i].id)


## Shows what has been passed, and proposes the first lesson that has not.
func refresh() -> void:
	if _chosen < 0:
		_chosen = upcoming()
	var passed := _passed()
	_under.text = Words.say("%d of %d passed", [passed.size(), lessons.size()])
	for i in lessons.size():
		var kept: Array = passed.get(lessons[i].id, [])
		_rows[i].mark.sign_shown = "" if kept.is_empty() else "check"
		_rows[i].how.text = "" if kept.is_empty() else Words.say("%d of %d good", kept)
	_show()


func _show() -> void:
	for i in _rows.size():
		_rows[i].card.chosen = i == _chosen
	var lesson := lessons[_chosen]
	_number.text = Words.say("Lesson %d", _chosen + 1)
	_name.text = lesson.title
	_aim.text = lesson.aim
	_sky.show_day(menu.plan.bring(weather_of(lesson)), menu.flight, menu.section())
	var place: String = menu.plan.from_airfield().field.get("title", Words.say("the terrain"))
	var from: String = {
		"high": "900 m above %s", "winch": "Behind a winch at %s", "tow": "Behind an aeroplane at %s",
		"circuit": "In the circuit of %s", "fields": "Low above open country near %s"}[lesson.begin]
	_where.text = Words.say("%s, in the %s.", [Words.say(from, place), menu.plan.glider.name])


## The air that suits a lesson.
static func weather_of(lesson: Dictionary) -> Weather:
	return Weather.called("Calm evening" if lesson.calm else "Cumulus")


func _take() -> void:
	menu.take_lesson(_chosen)


func first() -> Button:
	return _rows[maxi(_chosen, 0)].card.button


func leave() -> bool:
	_chosen = -1
	return true


## The lesson after this one. Empty after the last.
func after(id: String) -> Dictionary:
	for i in lessons.size() - 1:
		if lessons[i].id == id:
			return lessons[i + 1]
	return {}


## How well each lesson went that was passed: good marks, and all of them.
func _passed() -> Dictionary:
	var kept: Dictionary = menu.settings.value("lessons").duplicate()
	for id: Variant in kept.keys():
		var marks: Variant = kept[id]
		if not marks is Array or marks.size() != 2 or not marks.all(Settings.is_number) or marks[1] < 1:
			kept.erase(id)
	return kept


## Remembers how well a lesson went, if it went better than before.
func remember(id: String, good: int, all: int) -> void:
	var passed := _passed()
	var before: Array = passed.get(id, [0, 1])
	if not passed.has(id) or float(good) / all > float(before[0]) / before[1]:
		passed[id] = [good, all]
		menu.settings.store("lessons", passed)


## A number in a ring, or a sign on a colour.
class Mark:
	extends Control

	var words := ""
	var colour := Look.GREEN
	var sign_shown := "":
		set(value):
			sign_shown = value
			queue_redraw()

	func _init(new_words := "") -> void:
		words = new_words
		custom_minimum_size = Vector2(35, 35)
		size_flags_vertical = Control.SIZE_SHRINK_CENTER
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		var middle := size / 2.0
		if sign_shown == "":
			draw_circle(middle, 16.5, Look.LINE, false, 2.0, true)
			draw_string(Look.STRONG, Vector2(0, middle.y + 6.5), words, HORIZONTAL_ALIGNMENT_CENTER, size.x, 18, Look.INK)
		else:
			draw_circle(middle, 17.5, colour, true, -1.0, true)
			draw_texture_rect(Look.icon(sign_shown), Rect2(middle - Vector2(10, 10), Vector2(20, 20)), false, Look.DARK)
