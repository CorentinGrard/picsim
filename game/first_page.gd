class_name FirstPage
extends Page
## The very first start: one question instead of a menu.

var _yes := Look.soft_text("")
var _joystick := PanelContainer.new()


func _init() -> void:
	super(Behind.LEFT)


func build() -> void:
	var name_of_it := Look.label("PicSim", Look.HEADING)
	name_of_it.add_theme_font_size_override("font_size", 33)
	top.add_child(name_of_it)
	top.add_child(Look.spring())
	var languages := []
	for code: String in Words.LANGUAGES:
		languages.append([Words.LANGUAGES[code], code])
	var spoken := Look.choices(top, languages, TranslationServer.get_locale().left(2), func(code: String) -> void: menu.settings.store("language", code))
	spoken.name = "Languages"
	# It lies on the landscape itself.
	spoken.add_theme_stylebox_override("panel", Look.box(Look.GLASS, Look.ROUND, 4.0, 4.0))

	var rows := Look.column(16)
	rows.alignment = BoxContainer.ALIGNMENT_CENTER
	rows.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	rows.custom_minimum_size.x = 818
	middle.add_child(rows)
	resized.connect(func() -> void: rows.add_theme_constant_override("separation", 16 if size.y > LOW else 11))
	rows.add_child(Look.label("Have you flown\na glider before?", Look.FRONT))
	var why := Look.soft_text("Real or simulated. It only decides what comes first; everything stays open to you.")
	why.add_theme_font_size_override("font_size", 21)
	why.custom_minimum_size.x = 640
	why.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	rows.add_child(why)
	rows.add_child(Look.gap(4))
	var both := Look.line(17)
	rows.add_child(both)
	var never := _answer("graduation-cap", "Never", Look.soft_text("Start with the first lesson: five minutes in calm air, with an instructor’s words."))
	never.pressed.connect(func() -> void:
		menu.settings.store("known", true)
		menu.take_lesson(0))
	Look.start_at(never.button)
	var yes := _answer("cloud-sun", "Yes", _yes)
	yes.pressed.connect(func() -> void:
		menu.settings.store("known", true)
		menu.fly_again())
	both.add_child(never)
	both.add_child(yes)
	var line := Look.line(14)
	var space := Look.around(20, 12)
	_joystick.add_child(space)
	space.add_child(line)
	line.add_child(Look.picture("gamepad-2", 24))
	line.add_child(Look.label("A joystick is plugged in."))
	line.add_child(Look.spring())
	Look.button(line, "Set it up first", func() -> void: menu.go("controls")).custom_minimum_size.y = 40
	rows.add_child(Look.gap(4))
	rows.add_child(_joystick)


static func _answer(sign_shown: String, words: String, more: Label) -> Card:
	var space := Look.around(25, 25)
	var rows := Look.column(8)
	space.add_child(rows)
	var sign_above := Look.picture(sign_shown, 37)
	sign_above.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	rows.add_child(sign_above)
	rows.add_child(Look.label(words, Look.HEADING))
	rows.add_child(more)
	var card := Card.new(space)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return card


func refresh() -> void:
	top.get_node("Languages").choose(TranslationServer.get_locale().left(2))
	_yes.text = Words.say("Start 900 m above %s, under cumulus.", menu.last.field.get("title", Words.say("the terrain")))
	_joystick.visible = not menu.rig.device_names().is_empty()
