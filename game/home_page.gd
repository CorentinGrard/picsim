class_name HomePage
extends Page
## The first page: the last flight, ready to start again, and what else one probably wants.

var _title := Look.label("", Look.FRONT)
var _about := Look.soft("")
var _lesson := Look.label("", Look.PART)
var _aim := Look.soft_text("", Look.SMALL)
var _passed: Array[ColorRect] = []
var _sky := SkySection.new()
var _when := Look.soft("", Look.SMALL)
var _flown := Look.label("", Look.PART)
var _curve := HeightCurve.new()


func _init() -> void:
	super(Behind.LEFT)


func build() -> void:
	var name_of_it := Look.label("PicSim", Look.HEADING)
	name_of_it.add_theme_font_size_override("font_size", 33)
	top.add_child(name_of_it)
	var version := Look.label(ProjectSettings.get_setting("application/config/version"), Look.SMALL)
	version.modulate = Look.FAINT
	version.size_flags_vertical = Control.SIZE_SHRINK_END
	top.add_child(version)

	var rows := Look.column(11)
	rows.alignment = BoxContainer.ALIGNMENT_CENTER
	middle.add_child(rows)
	var last := Look.soft("Your last flight")
	last.add_theme_font_size_override("font_size", 20)
	rows.add_child(last)
	rows.add_child(_title)
	_about.add_theme_font_size_override("font_size", 20)
	_about.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	rows.add_child(_about)
	rows.add_child(Look.gap(2))
	var go := Look.line(16)
	rows.add_child(go)
	var again := Look.button(go, "Fly again", func() -> void: menu.fly_again(), "play", true)
	again.custom_minimum_size.y = 70
	again.add_theme_font_size_override("font_size", 28)
	again.add_theme_font_override("font", Look.NARROW)
	again.icon = Look.icon("play", 28)
	again.add_theme_constant_override("icon_max_width", 28)
	var other_one := Look.button(go, "Another flight", func() -> void: menu.go("flight"), "arrow-right")
	other_one.icon_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	other_one.theme_type_variation = Look.GLASS_BUTTON
	other_one.custom_minimum_size.y = 70
	other_one.add_theme_font_size_override("font_size", 21)
	var gap := Look.gap(24)
	rows.add_child(gap)
	resized.connect(func() -> void: gap.custom_minimum_size.y = 24 if size.y > LOW else 2)

	var cards := Look.line(17)
	rows.add_child(cards)
	for card: Card in [_lesson_card(), _day_card(), _flight_card()]:
		card.custom_minimum_size = Vector2(302, 180)
		cards.add_child(card)

	for what: Array in [["Settings", "settings", "settings"], ["Controls", "gamepad-2", "controls"], ["Credits", "info", "credits"], ["Quit", "log-out", ""]]:
		var made := Look.button(foot, what[0], func() -> void:
			if what[2] == "":
				get_tree().quit()
			else:
				menu.go(what[2]), what[1])
		made.theme_type_variation = Look.BARE_BUTTON
		foot.move_child(made, _spring.get_index())
	foot.add_theme_constant_override("separation", 28)


static func _above(sign_shown: String, words: Label) -> HBoxContainer:
	var line := Look.line(8)
	line.add_child(Look.picture(sign_shown, 19))
	line.add_child(words)
	return line


func _lesson_card() -> Card:
	var space := Look.around(20, 17)
	var rows := Look.column(5)
	space.add_child(rows)
	rows.add_child(_above("graduation-cap", Look.soft("Next lesson", Look.SMALL)))
	_lesson.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	rows.add_child(_lesson)
	_aim.max_lines_visible = 2
	_aim.text_overrun_behavior = TextServer.OVERRUN_TRIM_WORD_ELLIPSIS
	rows.add_child(_aim)
	rows.add_child(Look.spring())
	var line := Look.line(6)
	rows.add_child(line)
	for lesson in GliderFlight.lessons():
		var dash := ColorRect.new()
		dash.custom_minimum_size.y = 6
		dash.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		line.add_child(dash)
		_passed.append(dash)
	var card := Card.new(space)
	card.pressed.connect(func() -> void: menu.show_lessons())
	return card


func _day_card() -> Card:
	var rows := Look.column(0)
	_sky.custom_minimum_size.y = 94
	rows.add_child(_sky)
	var space := Look.around(20, 11)
	rows.add_child(space)
	var words := Look.column(1)
	space.add_child(words)
	words.add_child(Look.label("Choose another day", Look.PART))
	words.add_child(Look.soft("14 kinds of weather, or a real date", Look.SMALL))
	var card := Card.new(rows)
	card.pressed.connect(func() -> void: menu.choose_day())
	return card


func _flight_card() -> Card:
	var rows := Look.column(0)
	var space := Look.around(20, 17)
	space.add_theme_constant_override("margin_bottom", 0)
	rows.add_child(space)
	var words := Look.column(5)
	space.add_child(words)
	words.add_child(_above("history", _when))
	_flown.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	words.add_child(_flown)
	rows.add_child(Look.spring())
	_curve.custom_minimum_size.y = 88
	Look.rounded(_curve, Vector4(0, 0, Look.CORNER, Look.CORNER))
	rows.add_child(_curve)
	var card := Card.new(rows)
	card.pressed.connect(func() -> void: menu.show_flights())
	return card


func refresh() -> void:
	var last := menu.last
	_title.text = last.title()
	_about.text = " · ".join([last.glider.name, last.beginning(), last.weather.clock() + " UTC"])
	var next_one := menu.lessons.upcoming()
	_lesson.text = "%d. %s" % [next_one + 1, Words.say(menu.lessons.lessons[next_one].title)]
	_aim.text = Words.say(menu.lessons.lessons[next_one].aim)
	for i in _passed.size():
		_passed[i].color = Look.GREEN if menu.lessons.is_passed(i) else Look.LINE
	_sky.show_day(Weather.called("The wind gets up").lift(menu.plan.ground()), menu.flight, menu.section())
	var kept := menu.logbook.newest()
	_curve.visible = not kept.is_empty()
	if kept.is_empty():
		_when.text = Words.say("Flights")
		_flown.text = Words.say("No flights yet")
	else:
		_when.text = Logbook.day_of(kept)
		_flown.text = Words.say("%s, up to %s", [Words.time(kept.length), Words.metres(kept.highest)])
		_curve.heights = menu.logbook.story(kept.path).get("heights", PackedFloat32Array())
