class_name LessonsPage
extends VBoxContainer
## Chooses a lesson. The simulation knows what each one asks (crates/soaring-core/src/lessons.rs).

## The player wants to take this lesson (see `GliderFlight.lessons`).
signal chosen(lesson: Dictionary)

var settings: Settings
var lessons: Array[Dictionary] = GliderFlight.lessons()
## Says with which glider and where, in the player's language.
var where := Callable()
var _list := ItemList.new()
var _aim := Label.new()
var _where := Label.new()


func build(new_settings: Settings, new_where: Callable) -> Control:
	settings = new_settings
	where = new_where
	add_theme_constant_override("separation", 12)
	for i in lessons.size():
		_list.add_item("")
	_list.custom_minimum_size.y = 290
	_list.item_selected.connect(func(_i: int) -> void: _describe())
	_list.item_activated.connect(func(_i: int) -> void: _take())
	add_child(_list)
	for text: Label in [_aim, _where]:
		text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		# A page that has never been shown has no width yet, and would seem endlessly tall.
		text.custom_minimum_size = Vector2(800, 52 if text == _aim else 0)
		add_child(text)
	_where.modulate = Look.SOFT
	Look.button(self, "Take this lesson", _take, "graduation-cap", true)
	refresh()
	return self


## Shows what has been passed, and proposes the first lesson that has not.
func refresh() -> void:
	var passed := _passed()
	var next := -1
	for i in lessons.size():
		var line := "%d.   %s" % [i + 1, Words.say(lessons[i].title)]
		if passed.has(lessons[i].id):
			line += "      " + Words.say("passed, %d of %d good", passed[lessons[i].id])
		elif next < 0:
			next = i
		_list.set_item_text(i, line)
	_list.select(maxi(next, 0))
	_describe()


func _describe() -> void:
	_aim.text = Words.say(lessons[_list.get_selected_items()[0]].aim)
	_where.text = where.call()


func _take() -> void:
	chosen.emit(lessons[_list.get_selected_items()[0]])


## The lesson after this one. Empty after the last.
func after(id: String) -> Dictionary:
	for i in lessons.size() - 1:
		if lessons[i].id == id:
			return lessons[i + 1]
	return {}


## How well each lesson went that was passed: good marks, and all of them.
func _passed() -> Dictionary:
	var kept: Dictionary = settings.value("lessons").duplicate()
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
		settings.store("lessons", passed)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and settings != null:
		refresh()
