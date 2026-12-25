class_name GliderPage
extends HBoxContainer
## Chooses the glider and what it carries, with a picture that turns, its figures and its polar.

signal changed

const KINDS := ["All", "One seat", "Two seats", "Wood", "Metal", "15 m class with flaps", "Open class (over 20 m)"]

var settings: Settings
var _all: Array[Dictionary] = GliderFlight.gliders()
var _shown: Array[Dictionary] = []
var _glider: Dictionary
var _list := ItemList.new()
var _search := LineEdit.new()
var _kind := OptionButton.new()
var _facts := Label.new()
var _people: HSlider
var _water: HSlider
var _chart := PolarChart.new()
var _view := SubViewport.new()
var _model := GliderModel.new()
var _camera := Camera3D.new()
var _preview := GliderFlight.new()
## Waits until the sliders rest: finding the performance takes a moment.
var _wait := Timer.new()


func build(new_settings: Settings) -> void:
	settings = new_settings
	add_theme_constant_override("separation", 24)
	var left := VBoxContainer.new()
	left.custom_minimum_size.x = 300
	add_child(left)
	_search.placeholder_text = Words.say("Search %d gliders", _all.size())
	_search.clear_button_enabled = true
	_search.text_changed.connect(func(_t: String) -> void: _fill())
	left.add_child(_search)
	for kind: String in KINDS:
		_kind.add_item(kind)
	_kind.item_selected.connect(func(_i: int) -> void: _fill())
	left.add_child(_kind)
	_list.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_list.item_selected.connect(func(i: int) -> void: _choose(_shown[i]))
	left.add_child(_list)

	var right := VBoxContainer.new()
	right.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	right.add_theme_constant_override("separation", 10)
	add_child(right)
	var holder := TextureRect.new()
	holder.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	holder.size_flags_vertical = Control.SIZE_EXPAND_FILL
	holder.custom_minimum_size.y = 180
	right.add_child(holder)
	_build_view()
	add_child(_view)
	holder.texture = _view.get_texture()
	# As fine as the screen, however much words are enlarged.
	holder.resized.connect(func() -> void: _view.size = Vector2i(holder.size * get_window().content_scale_factor).max(Vector2i(2, 2)))
	var below := HBoxContainer.new()
	below.add_theme_constant_override("separation", 20)
	right.add_child(below)
	_facts.custom_minimum_size.x = 330
	_facts.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	below.add_child(_facts)
	_chart.custom_minimum_size = Vector2(380, 200)
	below.add_child(_chart)
	var kilos := func(v: float) -> String: return "%d kg" % v
	_people = Menu.slider(right, "Pilots and luggage", [55, 220, 5], settings.value("people"), kilos, func(_v: float) -> void: _load_changed())
	_water = Menu.slider(right, "Water", [0, 200, 10], settings.value("water"), kilos, func(_v: float) -> void: _load_changed())
	_wait.one_shot = true
	_wait.wait_time = 0.12
	_wait.timeout.connect(_describe)
	add_child(_wait)

	var last: String = settings.value("glider")
	for glider in _all:
		if glider.id == last:
			_glider = glider
	if _glider.is_empty():
		_glider = _all[0]
	_fill()
	_choose(_glider)


## The language has changed.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and _people:
		_search.placeholder_text = Words.say("Search %d gliders", _all.size())
		_describe()


func summary() -> String:
	return _glider.name


func chosen() -> String:
	return _glider.id


## The chosen glider and its load.
func load_of() -> Dictionary:
	return {glider = _glider.id, name = _glider.name, people = _people.value, water = _water.value}


func remember() -> void:
	for key: String in ["glider", "people", "water"]:
		settings.store(key, load_of()[key])


## Name of a glider that this program knows.
func name_of(id: String) -> String:
	for g in _all:
		if g.id == id:
			return g.name
	return id


## The picture costs something: only while it is seen.
func show_preview(shown: bool) -> void:
	_view.render_target_update_mode = SubViewport.UPDATE_WHEN_VISIBLE if shown else SubViewport.UPDATE_DISABLED
	set_process(shown)


func _process(delta: float) -> void:
	_model.rotation.y += 0.35 * delta


func _build_view() -> void:
	_view.own_world_3d = true
	_view.msaa_3d = Viewport.MSAA_4X
	var world := WorldEnvironment.new()
	var environment := Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = Color(0.17, 0.23, 0.32)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color(0.62, 0.70, 0.82)
	environment.ambient_light_energy = 0.7
	world.environment = environment
	_view.add_child(world)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-42, 35, 0)
	sun.light_energy = 1.2
	_view.add_child(sun)
	_view.add_child(_model)
	_camera.fov = 26.0
	_view.add_child(_camera)


func _fill() -> void:
	_shown.clear()
	_list.clear()
	var wanted := _search.text.strip_edges().to_lower()
	for g in _all:
		if wanted != "" and not g.name.to_lower().contains(wanted):
			continue
		var fits: bool = [true, g.seats == 1, g.seats == 2, g.build == "wood", g.build == "metal",
			g.flaps and g.span < 15.8 and g.seats == 1, g.span > 20.0][_kind.selected]
		if fits:
			_shown.append(g)
	_shown.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.name.naturalnocasecmp_to(b.name) < 0)
	for g in _shown:
		_list.add_item(g.name)
		if g.id == _glider.id:
			_list.select(_list.item_count - 1)
	_list.ensure_current_is_visible()


func _choose(glider: Dictionary) -> void:
	_glider = glider
	# Whatever is carried must fit.
	_people.max_value = 110.0 * glider.seats
	_water.max_value = maxf(glider.water, 1.0)
	_water.editable = glider.water > 5.0
	_preview.choose(glider.id, _people.value, 0.0)
	_model.build(_preview, false)
	var size := maxf(glider.span * 0.5, glider.length)
	_camera.position = Vector3(0, 0.36, 1.0).normalized() * size * 2.1
	_camera.look_at_from_position(_camera.position, Vector3(0, 0, 0))
	_describe()
	changed.emit()


func _load_changed() -> void:
	_wait.start()


func _describe() -> void:
	var g := _glider
	var p := GliderFlight.performance(g.id, _people.value, _water.value)
	if p.is_empty():
		return
	var made: String = {wood = "Wood and fabric", metal = "Metal", glass = "Glass fibre", late = "Glass and carbon fibre"}[g.build]
	var lines := [
		"%s, %s" % [Words.say(made), Words.say("one seat" if g.seats == 1 else "two seats")],
		Words.say("Span %.1f m, wing area %.1f m²", [g.span, g.area]),
		Words.say("Best glide %.0f at %d km/h", [p.glide, p.glide_speed]),
		Words.say("Lowest sink %.2f m/s at %d km/h", [p.sink, p.sink_speed]),
		Words.say("Slowest %d km/h, never above %d km/h", [p.slowest, p.never_exceed]),
		Words.say("Mass %d kg, at most %d kg", [p.mass, g.most]) + ("  " + Words.say("TOO HEAVY") if p.mass > g.most + 0.5 else ""),
		Words.say("%.1f kg on each m² of wing", p.loading),
		", ".join([Words.say("Flaps" if g.flaps else "No flaps"), Words.say("wheel folds away" if g.folds else "fixed wheel")]),
	]
	lines.append(Words.say("Shape measured on a drawing" if _preview.look().measured else "Shape estimated from photographs"))
	_facts.text = "\n".join(lines)
	_chart.show_polar(p)
