class_name ComparePage
extends Page
## Two gliders from above at the same scale, with their polars and their figures. The first is white, the second blue.

const ROWS := ["Best glide", "at a speed of", "Lowest sink", "Slowest", "Never above", "Span", "Mass now", "On each m² of wing", "Seats"]
## Speed at which the loss of height is compared, km/h.
const FAST := 150.0

var _one := {}
var _other := {}
var _people := 170.0
var _water := 0.0
var _above := Control.new()
var _pictures: Array[TextureRect] = []
var _names: Array[Label] = []
var _chart := PolarChart.new()
var _lost := Look.soft_text("")
var _choice := OptionButton.new()
var _first := Look.label("", Look.PART)
var _figures := []
var _keep: Button
var _take: Button


func build() -> void:
	title("Side by side", "From above, at the same scale")
	var both := Look.line(25)
	middle.add_child(both)
	var left := Look.column(17)
	left.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	left.size_flags_stretch_ratio = 1.75
	both.add_child(left)
	var plan := PanelContainer.new()
	plan.size_flags_vertical = Control.SIZE_EXPAND_FILL
	left.add_child(plan)
	_above.custom_minimum_size = Vector2(500, 220)
	_above.draw.connect(_draw_metres)
	_above.resized.connect(_place)
	plan.add_child(_above)
	for i in 2:
		var picture := TextureRect.new()
		picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		picture.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		picture.texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS
		_above.add_child(picture)
		_pictures.append(picture)
		var words := Look.label("", Look.STRONG_WORDS)
		words.modulate = Look.BLUE if i else Look.INK
		_above.add_child(words)
		_names.append(words)
	var below := PanelContainer.new()
	left.add_child(below)
	var line := Look.line(24)
	Look.rows(below, 20, 0).add_child(line)
	_chart.custom_minimum_size = Vector2(300, 220)
	_chart.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_chart.size_flags_stretch_ratio = 1.8
	line.add_child(_chart)
	_lost.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_lost.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	line.add_child(_lost)

	var side := PanelContainer.new()
	side.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	side.custom_minimum_size.x = 420
	both.add_child(side)
	var rows := Look.rows(side, 25, 0)
	var heads := Look.line(12)
	rows.add_child(heads)
	_first.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_first.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	heads.add_child(_first)
	_choice.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_choice.fit_to_longest_item = false
	_choice.clip_text = true
	_choice.add_theme_color_override("font_color", Look.BLUE)
	_choice.item_selected.connect(func(i: int) -> void:
		_other = menu.plan.with_id(_choice.get_item_metadata(i))
		_show())
	heads.add_child(_choice)
	rows.add_child(Look.gap(12))
	for words: String in ROWS:
		rows.add_child(Look.rule())
		var row := Look.line(8)
		row.custom_minimum_size.y = 50
		row.size_flags_vertical = Control.SIZE_EXPAND_FILL
		rows.add_child(row)
		var ends: Array[Control] = [Measure.new(25), Look.soft(words), Measure.new(25, true)]
		for i in 3:
			ends[i].size_flags_horizontal = Control.SIZE_EXPAND_FILL
			ends[i].size_flags_stretch_ratio = 1.4 if i == 1 else 1.0
			ends[i].size_flags_vertical = Control.SIZE_SHRINK_CENTER
			row.add_child(ends[i])
		(ends[1] as Label).horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		_figures.append([ends[0], ends[2]])
	back()
	_keep = Look.button(foot, "", func() -> void: _choose(_one))
	_keep.theme_type_variation = Look.GLASS_BUTTON
	_keep.custom_minimum_size.y = 54
	_take = next("", func() -> void: _choose(_other))


## Compares this glider with the last one that it was compared with.
func start(one: Dictionary, people: float, water: float) -> void:
	_one = one
	_people = people
	_water = water


func refresh() -> void:
	if _choice.item_count == 0:
		var sorted := menu.plan.gliders.duplicate()
		sorted.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.name.naturalnocasecmp_to(b.name) < 0)
		for one: Dictionary in sorted:
			_choice.add_item(one.name)
			_choice.set_item_metadata(-1, one.id)
	if _one.is_empty():
		start(menu.plan.glider, menu.plan.people, menu.plan.water)
	if _other.is_empty() or _other.id == _one.id:
		_other = menu.plan.with_id("ls4" if _one.id != "ls4" else "ask21")
	_show()


func _show() -> void:
	for i in _choice.item_count:
		if _choice.get_item_metadata(i) == _other.id:
			_choice.select(i)
			_choice.text = Plan.short(_other.name)
	var can: Array[Dictionary] = [GliderFlight.performance(_one.id, _people, _water), GliderFlight.performance(_other.id, 85.0 * _other.seats, 0.0)]
	var both := [_one, _other]
	_first.text = _one.name
	for i in 2:
		_names[i].text = both[i].name
	# What each row says: its value, how to write it, and whether less is better.
	var said := [
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.glide, "%d" % roundi(p.glide), 1],
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.glide_speed, "%d km/h" % roundi(p.glide_speed), 1],
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.sink, "%.2f m/s" % p.sink, -1],
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.slowest, "%d km/h" % roundi(p.slowest), -1],
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.never_exceed, "%d km/h" % roundi(p.never_exceed), 1],
		func(_p: Dictionary, g: Dictionary) -> Array: return [g.span, "%.1f m" % g.span, 0],
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.mass, "%d kg" % roundi(p.mass), 0],
		func(p: Dictionary, _g: Dictionary) -> Array: return [p.loading, "%.1f kg" % p.loading, 0],
		func(_p: Dictionary, g: Dictionary) -> Array: return [g.seats, "%d" % g.seats, 0]]
	for i in said.size():
		var found: Array = [said[i].call(can[0], _one), said[i].call(can[1], _other)]
		for j in 2:
			var label: Measure = _figures[i][j]
			label.words = Words.decimals(found[j][1])
			var better: bool = found[j][2] == 0 or (found[j][0] - found[1 - j][0]) * found[j][2] >= 0.0
			label.modulate = Color(Look.BLUE if j else Look.INK, 1.0 if better else 0.70)
	_chart.show_polars(can)
	var losses := can.map(func(p: Dictionary) -> int: return roundi(_sink_at(p.polar, FAST) / (FAST / 3.6) * 1000.0))
	_lost.text = Words.say("Sink at each speed. The dots are the best glide.") + "\n\n" + Words.say("At %d km/h, each kilometre costs the %s %d m of height, and the %s %d m.",
		[FAST, Plan.short(_one.name), losses[0], Plan.short(_other.name), losses[1]])
	_keep.text = Words.say("Keep the %s", Plan.short(_one.name))
	_take.text = Words.say("Take the %s", Plan.short(_other.name))
	_place()


static func _sink_at(polar: PackedVector2Array, speed: float) -> float:
	for i in range(1, polar.size()):
		if polar[i].x >= speed:
			return remap(speed, polar[i - 1].x, polar[i].x, polar[i - 1].y, polar[i].y)
	return polar[-1].y


## So many units for each metre: both wings fill the width.
func _scale() -> float:
	return (_above.size.x - 60.0) / maxf(_one.get("span", 15.0) + _other.get("span", 15.0), 10.0)


func _place() -> void:
	if _one.is_empty() or _above.size.x < 50.0:
		return
	var each := _scale()
	var from := 20.0
	var both := [_one, _other]
	for i in 2:
		var wide: float = both[i].span * each * 1.02
		var tall := minf(wide * 0.62, _above.size.y - 60.0)
		_pictures[i].position = Vector2(from, 30.0 + (_above.size.y - 90.0 - tall) / 2.0)
		_pictures[i].size = Vector2(wide, tall)
		menu.pictures.show_in(_pictures[i], both[i].id, Vector2i(Vector2(wide, wide * 0.62) * menu.sharpness()), true)
		from += wide + 20.0
	_names[0].position = Vector2(20, 14)
	_names[1].reset_size()
	_names[1].position = Vector2(_above.size.x - _names[1].get_combined_minimum_size().x - 20.0, 14)
	_above.queue_redraw()


func _draw_metres() -> void:
	if _one.is_empty():
		return
	var each := _scale()
	for i in int((_above.size.x - 36.0) / each) + 1:
		var tall := 24.0 if i % 5 == 0 else 13.0
		_above.draw_line(Vector2(18.0 + i * each, _above.size.y - tall), Vector2(18.0 + i * each, _above.size.y), Color(1, 1, 1, 0.5), 1.0, true)
	_above.draw_string(Look.PLAIN, Vector2(0, _above.size.y - 32.0), Words.say("one mark for each metre"), HORIZONTAL_ALIGNMENT_CENTER, _above.size.x, 16, Look.SOFT)


func _choose(one: Dictionary) -> void:
	if one != _one:
		menu.gliders.choose_from_outside(one)
	menu.back()


func leave() -> bool:
	_one = {}
	return true
