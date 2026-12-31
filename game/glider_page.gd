class_name GliderPage
extends Page
## Chooses the glider and what it carries. It hangs in the landscape, and the others pass below as pictures.

const FAMILIES := ["All", "Trainers", "Club", "Standard 15 m", "15 m with flaps", "18 m and more", "Wood", "Metal"]
const CARD := Vector2(180, 130)
## The side from which it is seen first.
const FROM := deg_to_rad(208.0)

var _glider := {}
var _people := 170.0
var _water := 0.0
var _family := "All"
var _name := Look.label("", Look.TITLE)
var _facts := Look.label("")
var _shape := Look.soft("", Look.SMALL)
var _glide := Look.figure("")
var _sink := [Measure.new(40), Look.soft("", Look.SMALL)]
var _speeds := SpeedBar.new()
var _chart := PolarChart.new()
var _people_bar: HSlider
var _water_bar: HSlider
var _mass := Look.soft("", Look.SMALL)
var _chips := {}
var _search := LineEdit.new()
var _strip := Look.line(12)
var _cards := {}
var _view := SubViewport.new()
var _model := GliderModel.new()
var _camera := Camera3D.new()
var _preview := GliderFlight.new()
var _picture := TextureRect.new()
## Seconds until the glider turns by itself again after the mouse has turned it.
var _still := 0.0
## Waits until the sliders rest: finding the performance takes a moment.
var _wait := Timer.new()


func _init() -> void:
	super(Behind.BOTTOM)


func build() -> void:
	_build_view()
	# A page sets the size of what is in it, but not of what is in this.
	var sky := Control.new()
	sky.mouse_filter = Control.MOUSE_FILTER_IGNORE
	sky.add_child(_picture)
	add_child(sky)
	move_child(sky, 1)
	var above := Look.shade_above()
	add_child(above)
	move_child(above, 1)
	top.get_parent().visible = false
	var words := Look.column(2)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.mouse_filter = Control.MOUSE_FILTER_IGNORE
	words.add_child(_name)
	_facts.add_theme_font_size_override("font_size", 21)
	words.add_child(_facts)
	words.add_child(_shape)

	middle.add_theme_constant_override("margin_top", 0)
	var rows := Look.column(12)
	rows.mouse_filter = Control.MOUSE_FILTER_IGNORE
	middle.add_child(rows)
	var line := Look.line(0)
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(line)
	line.add_child(words)
	# In a small window, only the figures can be scrolled.
	var aside := ScrollContainer.new()
	aside.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	aside.follow_focus = true
	aside.custom_minimum_size.y = 200
	var lower := MarginContainer.new()
	lower.add_theme_constant_override("margin_top", 12)
	lower.add_child(_figures())
	aside.add_child(lower)
	line.add_child(aside)

	var kinds := Look.line(8)
	rows.add_child(kinds)
	for family: String in FAMILIES:
		_chips[family] = Look.button(kinds, family, func() -> void:
			_family = family
			_fill())
		_chips[family].custom_minimum_size.y = 37
	kinds.add_child(Look.spring())
	_search.placeholder_text = "Search"
	_search.clear_button_enabled = true
	_search.right_icon = Look.icon("search")
	_search.custom_minimum_size = Vector2(190, 37)
	_search.text_changed.connect(func(_t: String) -> void: _fill())
	kinds.add_child(_search)
	var scroll := ScrollContainer.new()
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.follow_focus = true
	rows.add_child(Look.outwards(scroll, 7))
	var inside := Look.around(7, 7)
	inside.add_child(_strip)
	scroll.add_child(inside)
	back()
	other("Compare with another", func() -> void:
		menu.compare.start(_glider, _people, _water)
		menu.go("compare"), "scale")
	other("Instrument panel", func() -> void:
		menu.panel.start(_glider)
		menu.go("panel"), "gauge")
	next("Take this glider", _take)
	_wait.one_shot = true
	_wait.wait_time = 0.1
	_wait.timeout.connect(_describe)
	add_child(_wait)
	set_process(false)
	visibility_changed.connect(_watch)


func _figures() -> PanelContainer:
	var frame := Look.glass(PanelContainer.new())
	frame.custom_minimum_size.x = 416
	frame.size_flags_vertical = Control.SIZE_SHRINK_BEGIN
	var rows := Look.rows(frame, 20, 8)
	var both := Look.line(12)
	rows.add_child(both)
	for figure: Array in [_glide, _sink]:
		var half := Look.column(-4)
		half.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		if figure[0] is Label:
			figure[0].add_theme_font_size_override("font_size", 40)
		for piece: Control in figure:
			half.add_child(piece)
		both.add_child(half)
	rows.add_child(_speeds)
	_chart.custom_minimum_size.y = 150
	rows.add_child(_chart)
	var under := Look.label("Sink in m/s at each speed in km/h", Look.SMALL)
	under.modulate = Look.SOFT
	rows.add_child(under)
	rows.add_child(Look.rule())
	var kilos := func(v: float) -> String: return "%d kg" % v
	_people_bar = Look.wide_slider(rows, "Pilots and luggage", [55, 220, 5], 170.0, kilos, func(v: float) -> void:
		_people = v
		_wait.start())
	_water_bar = Look.wide_slider(rows, "Water", [0, 200, 10], 0.0, kilos, func(v: float) -> void:
		_water = v
		_wait.start())
	rows.add_child(_mass)
	return frame


func _build_view() -> void:
	_view.transparent_bg = true
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	GliderPictures.light(_view)
	_view.add_child(_model)
	_view.add_child(_camera)
	add_child(_view)
	_picture.texture = _view.get_texture()
	_picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_picture.gui_input.connect(_turn)
	resized.connect(_fit)


## The glider has the room at the left of the figures and above the others.
func _fit() -> void:
	var room := Vector2(maxf(size.x - 470.0, 100.0), maxf(size.y - 300.0, 100.0))
	_picture.position = Vector2(0, 90)
	_picture.size = room
	if is_inside_tree():
		_view.size = Vector2i(room * get_window().content_scale_factor).max(Vector2i(8, 8))
	if not _glider.is_empty():
		GliderPictures.aim(_camera, _preview, room.x / room.y)


func _watch() -> void:
	var seen := is_visible_in_tree()
	set_process(seen)
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS if seen else SubViewport.UPDATE_DISABLED
	if seen:
		_fit()


func _process(delta: float) -> void:
	_still = maxf(_still - delta, 0.0)
	if _still == 0.0 and menu.settings.value("movement"):
		_model.rotation.y += 0.10 * delta


## The mouse turns the glider.
func _turn(event: InputEvent) -> void:
	if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT:
		_model.rotation.y += event.relative.x * 0.008
		_model.rotation.x = clampf(_model.rotation.x + event.relative.y * 0.005, -0.9, 0.9)
		_still = 4.0


## Typing a name searches.
func _unhandled_key_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.pressed and event.unicode > 32 and not _search.has_focus():
		_search.grab_focus()
		_search.text += String.chr(event.unicode)
		_search.caret_column = _search.text.length()
		_fill()
		get_viewport().set_input_as_handled()


static func fits(one: Dictionary, family: String) -> bool:
	match family:
		"Trainers": return one.seats == 2 and one.span < 19.0 and not one.flaps
		"Club": return one.seats == 1 and one.build in ["glass", "late"] and not one.flaps and one.span <= 15.6 and one.glide < 39.0
		"Standard 15 m": return one.seats == 1 and not one.flaps and one.span > 14.5 and one.span <= 15.6 and one.glide >= 39.0
		"15 m with flaps": return one.seats == 1 and one.flaps and one.span <= 15.6
		"18 m and more": return one.span >= 17.5
		"Wood": return one.build == "wood"
		"Metal": return one.build == "metal"
	return true


func refresh() -> void:
	if _glider.is_empty():
		_people = menu.plan.people
		_water = menu.plan.water
		_choose(menu.plan.glider)
		_model.rotation = Vector3(0.0, FROM, 0.0)
	_fill()
	_describe()


func _fill() -> void:
	for family: String in _chips:
		_chips[family].theme_type_variation = Look.CHOSEN_CHIP if family == _family else Look.CHIP
	_chips.All.text = "%s %d" % [Words.say("All"), menu.plan.gliders.size()]
	if _cards.is_empty():
		for one in menu.plan.gliders:
			_cards[one.id] = _card(one)
			_strip.add_child(_cards[one.id])
	var wanted := _search.text.strip_edges().to_lower()
	for one in menu.plan.gliders:
		var seen: bool = one.name.to_lower().contains(wanted) if wanted != "" else fits(one, _family)
		_cards[one.id].visible = seen
		_cards[one.id].chosen = one.id == _glider.id
	_look_at_chosen.call_deferred()


func _look_at_chosen() -> void:
	# The page may be left by now.
	if _glider.is_empty():
		return
	var card: Card = _cards.get(_glider.id)
	if card and card.is_visible_in_tree():
		var scroll: ScrollContainer = _strip.get_parent().get_parent()
		await get_tree().process_frame
		scroll.ensure_control_visible(card)
	_ask_for_pictures()


## Only of those that are seen: each takes a moment.
func _ask_for_pictures() -> void:
	for id: String in _cards:
		if _cards[id].visible:
			menu.pictures.show_in(_cards[id].get_meta("picture"), id, Vector2i(Vector2(CARD.x - 12.0, 74.0) * menu.sharpness()))


func _card(one: Dictionary) -> Card:
	var rows := Look.column(0)
	var picture := TextureRect.new()
	picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	picture.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
	picture.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(picture)
	var space := Look.around(12, 7)
	rows.add_child(space)
	var words := Look.column(-3)
	space.add_child(words)
	var name_of_it := Look.label(Plan.short(one.name), Look.STRONG_WORDS)
	name_of_it.add_theme_font_size_override("font_size", 17)
	name_of_it.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	name_of_it.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	words.add_child(name_of_it)
	var more := Look.label(Words.say("%d m · glide %d", [roundi(one.span), roundi(one.glide)]), Look.SMALL)
	more.modulate = Look.FAINT
	words.add_child(more)
	var card := Card.new(rows)
	card.custom_minimum_size = CARD
	card.set_meta("picture", picture)
	card.set_meta("more", more)
	card.pressed.connect(func() -> void:
		_choose(one)
		_describe()
		for id: String in _cards:
			_cards[id].chosen = id == one.id)
	card.taken.connect(_take)
	return card


func _choose(one: Dictionary) -> void:
	if not _glider.is_empty() and one.seats != _glider.seats:
		_people = 85.0 * one.seats
	_glider = one
	# Whatever is carried must fit.
	_people = minf(_people, 110.0 * one.seats)
	_water = minf(_water, one.water)
	_people_bar.max_value = 110.0 * one.seats
	_people_bar.set_value_no_signal(_people)
	_people_bar.get_meta("label").text = "%d kg" % _people
	_water_bar.max_value = maxf(one.water, 1.0)
	_water_bar.set_value_no_signal(_water)
	_water_bar.get_meta("label").text = "%d kg" % _water
	_water_bar.get_parent().visible = one.water > 5.0
	_preview.choose(one.id, _people, 0.0)
	_model.build(_preview, false)
	_fit()


## Another page has found the one to show.
func choose_from_outside(one: Dictionary) -> void:
	_choose(one)


func _describe() -> void:
	var p := GliderFlight.performance(_glider.id, _people, _water)
	if p.is_empty():
		return
	_name.text = _glider.name
	_facts.text = Plan.kind_of(_glider) + " · " + Words.say("wheel folds away" if _glider.folds else "fixed wheel")
	var look: Dictionary = _preview.look()
	_shape.text = "Shape measured on a drawing" if look.measured else "Tail measured on a drawing, hull estimated" if look.tail_measured else "Shape estimated from photographs"
	_glide[0].text = "%d" % roundi(p.glide)
	_glide[1].text = Words.say("best glide, at %d km/h", p.glide_speed)
	_sink[0].words = Words.decimals("%.2f m/s" % p.sink)
	_sink[1].text = Words.say("lowest sink, at %d km/h", p.sink_speed)
	_speeds.show_speeds(p.slowest, p.never_exceed)
	_chart.show_polars([p])
	var heavy: bool = p.mass > _glider.most + 0.5
	_mass.text = Words.say("%d kg of at most %d kg", [p.mass, _glider.most]) + ("  " + Words.say("TOO HEAVY") if heavy else "") + " · " + Words.say("%.1f kg on each m²", p.loading)
	_mass.modulate = Look.RED if heavy else Look.SOFT
	for id: String in _cards:
		var one := menu.plan.with_id(id)
		_cards[id].get_meta("more").text = Words.say("%d m · glide %d", [roundi(one.span), roundi(one.glide)])


func _take() -> void:
	menu.plan.glider = _glider
	menu.plan.people = _people
	menu.plan.water = _water
	menu.plan.changed.emit()
	menu.back()


func leave() -> bool:
	_glider = {}
	_search.text = ""
	return true


## Between which speeds a glider flies, in the colours of an airspeed indicator.
class SpeedBar:
	extends Control
	var _slow := 60.0
	var _never := 250.0

	func _init() -> void:
		custom_minimum_size.y = 36

	func show_speeds(slow: float, never: float) -> void:
		_slow = slow
		_never = never
		queue_redraw()

	func _draw() -> void:
		draw_string(Look.NARROW, Vector2(0, 15), "%d km/h" % roundi(_slow), HORIZONTAL_ALIGNMENT_LEFT, -1, 17, Look.INK)
		draw_string(Look.PLAIN, Vector2(0, 15), Words.say("flies between"), HORIZONTAL_ALIGNMENT_CENTER, size.x, 17, Look.SOFT)
		draw_string(Look.NARROW, Vector2(0, 15), "%d km/h" % roundi(_never), HORIZONTAL_ALIGNMENT_RIGHT, size.x, 17, Look.INK)
		# Rough air asks for care from about two thirds of the most.
		var parts := [[0.0, 0.66, Look.GREEN], [0.66, 0.97, Look.NEXT], [0.97, 1.0, Look.RED]]
		for i in parts.size():
			var filled := Look.box(parts[i][2], 0)
			if i == 0:
				filled.corner_radius_top_left = 4
				filled.corner_radius_bottom_left = 4
			if i == 2:
				filled.corner_radius_top_right = 4
				filled.corner_radius_bottom_right = 4
			draw_style_box(filled, Rect2(parts[i][0] * size.x, 24, (parts[i][1] - parts[i][0]) * size.x, 8))
