class_name FlightPage
extends Page
## The flight that comes next: its glider, its weather and its start, side by side.

var _glider := {}
var _weather := {}
var _start := {}
var _view := TextureRect.new()
var _sky := SkySection.new()
var _map := MapView.new(Vector4(Look.CORNER, Look.CORNER, 0, 0))
var _ready_sign := Look.picture("check", 20)


func build() -> void:
	title("Your flight", "Change what you like, or fly as it is")
	var line := Look.line(22)
	middle.add_child(line)
	var air := GradientTexture2D.new()
	air.gradient = Gradient.new()
	air.gradient.colors = Look.AIR
	air.gradient.offsets = [0.0, 1.0]
	air.fill_to = Vector2(0, 1)
	var behind := TextureRect.new()
	behind.texture = air
	behind.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	Look.rounded(behind, Vector4(Look.CORNER, Look.CORNER, 0, 0))
	_view.set_anchors_preset(Control.PRESET_FULL_RECT)
	_view.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_view.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	_view.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	behind.add_child(_view)
	_map.named = false
	_card(line, _glider, "Glider", behind, "glider")
	_card(line, _weather, "Weather", _sky, "weather")
	_card(line, _start, "Start", _map, "start")
	back()
	foot.add_child(_ready_sign)
	foot.move_child(_ready_sign, note.get_index())
	next("Fly", func() -> void: menu.fly_plan(), "play")


func _card(line: Control, parts: Dictionary, kind: String, picture: Control, page: String) -> void:
	var rows := Look.column(0)
	picture.size_flags_vertical = Control.SIZE_EXPAND_FILL
	picture.custom_minimum_size.y = 150
	rows.add_child(picture)
	var space := Look.around(25, 20)
	rows.add_child(space)
	var words := Look.column(7)
	space.add_child(words)
	words.add_child(Look.soft(kind))
	parts.name = Look.label("", Look.HEADING)
	parts.name.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	words.add_child(parts.name)
	parts.lines = Look.soft_text("")
	parts.lines.custom_minimum_size.y = 80
	words.add_child(parts.lines)
	var change := Look.line(4)
	change.add_child(Look.label("Change", Look.STRONG_WORDS))
	change.add_child(Look.picture("chevron-right", 20))
	words.add_child(change)
	var card := Card.new(rows)
	card.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	card.custom_minimum_size.x = 330
	card.pressed.connect(func() -> void: menu.go(page))
	line.add_child(card)


func refresh() -> void:
	var plan := menu.plan
	_glider.name.text = plan.glider.name
	var can := GliderFlight.performance(plan.glider.id, plan.people, plan.water)
	var carried := Words.say("%s kg on board", Words.number(plan.people))
	if plan.water > 0.0:
		carried += ", " + Words.say("%s kg of water", Words.number(plan.water))
	_glider.lines.text = "\n".join([Plan.kind_of(plan.glider), Words.say("Best glide %.0f at %d km/h", [can.get("glide", 0.0), can.get("glide_speed", 0.0)]), carried])
	menu.pictures.show_in(_view, plan.glider.id, Vector2i(Vector2(520, 420) * menu.sharpness()))
	_weather.name.text = plan.weather.title()
	_weather.lines.text = plan.weather.lines(menu.flight)
	_sky.show_day(plan.weather, menu.flight, menu.section())
	_start.name.text = plan.field.get("title", Words.say("In the sky"))
	var how: String = StartPage.BEGINNINGS[plan.begin].says
	var said: Array[String] = [Words.say(how, Words.metres(plan.tow if plan.begin == "tow" else plan.above)) if "%s" in how else Words.say(how)]
	if not plan.runway.is_empty():
		said.append(StartPage.about(plan.runway))
	else:
		said.append(Plan.large_first(plan.where()))
	_start.lines.text = "\n".join(said)
	_map.use(menu.land.near(plan.home(), 12000.0))
	_map.fields = [] if plan.field.is_empty() else [plan.field]
	_map.field = plan.field
	_map.in_sky = plan.home() if plan.field.is_empty() else []
	_map.wind_from = plan.weather.at().wind_from
	_map.look_at_place(plan.home(), 11000.0)
	var is_ready := menu.is_air_ready(plan)
	_ready_sign.texture = Look.icon("check" if is_ready else "clock")
	_ready_sign.modulate = Look.SOFT
	note.text = Words.say("The air of this day is ready") if is_ready else menu.air_takes()
