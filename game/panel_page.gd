class_name PanelPage
extends Page
## Chooses what is in each place of the instrument panel of a glider. The board hangs in the landscape. Touch a place, and the
## shelf shows what it holds and what else fits there. Instruments can be dragged too, from the shelf and from place to place.

const SHELF := 423.0
const ACROSS := 3
const CARD := Vector2(121, 134)
## What is seen around the instruments, metres, and what stays free on the left for the words, in pixels, at least.
const AROUND := 0.022
const WORDS := 205.0
## The same with a computer on the left, which reaches higher.
const WORDS_ABOVE := 330.0
const NEAREST := 0.05
## Pictures until the board shows what has changed: the dials are drawn first, and then the board with them.
const SETTLES := 4
## What the dials show here.
const SHOWN := {airspeed = 104.0, altitude = 1240.0, vane = -0.6, vario = -0.8, mean = -0.8, compass = 140.0, ball = 0.0, turn = 0.0,
	load = 1.0, least = 0.8, most = 1.6, temperature = 14.0, subscale = 1018.0}
const CLOCK := {hour = 12.5, flown = 6.0, settings = ""}
## What the `FlightComputer.SCREENS` are called.
const SCREENS := ["5″ wide", "5″ upright", "7″ wide"]
const NOTHING := {kind = InstrumentPanel.BLANK}

var _glider := {}
var _panel: InstrumentPanel
## Which panel it is, see `Panels.list`.
var _key := ""
## What it was before each change, and when the page was opened: panel and key.
var _before: Array[Array] = []
var _at_first := []
## Whether the player agreed to replace their own panel.
var _replaces := false
var _seat := "front"
var _place := ""
var _all := false

var _name := Look.label("")
var _seats: Choices
var _missing := Look.text("")
var _missing_on := Look.glass(PanelContainer.new())
var _head := Look.column(12)
var _scroll_of_head := ScrollContainer.new()
var _grid := GridContainer.new()
var _instead := Look.column(10)
var _which: Choices
var _cards := {}
var _scroll_of_cards := ScrollContainer.new()
var _chips := Look.line(8)
var _undo: Button
var _setup: ComputerSetup

var _view := SubViewport.new()
var _model := GliderModel.new()
var _camera := Camera3D.new()
var _preview := GliderFlight.new()
var _picture := TextureRect.new()
var _unsettled := 0
var _over := Control.new()
var _places := {}
## Every face there is, for the pictures on the shelf.
var _faces := Instruments.new()
var _gallery := SubViewport.new()


func _init() -> void:
	super(Behind.BOTTOM)


func build() -> void:
	_build_view()
	top.get_parent().visible = false
	middle.add_theme_constant_override("margin_top", 0)
	var line := Look.line(0)
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	middle.add_child(line)
	var words := Look.column(2)
	words.mouse_filter = Control.MOUSE_FILTER_IGNORE
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(words)
	words.add_child(Look.label("Instrument panel", Look.TITLE))
	_name.add_theme_font_size_override("font_size", 21)
	_name.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	words.add_child(_name)
	words.add_child(Look.gap(8))
	_seats = Look.choices(words, [["Front seat", "front"], ["Back seat", "back"]], "front", func(seat: String) -> void:
		_seat = seat
		_arrange()
		_choose(_first_place()))
	_seats.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	var down := Control.new()
	down.mouse_filter = Control.MOUSE_FILTER_IGNORE
	down.size_flags_vertical = Control.SIZE_EXPAND_FILL
	words.add_child(down)
	# In the lower corner, where no board is, and on glass, because anything may be behind it.
	_missing_on.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_missing_on.size_flags_horizontal = Control.SIZE_SHRINK_BEGIN
	words.add_child(_missing_on)
	_missing.custom_minimum_size.x = 250
	_missing.add_theme_color_override("font_color", Look.NEXT)
	Look.rows(_missing_on, 14, 0).add_child(_missing)

	var frame := Look.glass(PanelContainer.new())
	frame.custom_minimum_size.x = SHELF
	# What is let go over the shelf is taken out.
	frame.set_drag_forwarding(Callable(), _comes_from_the_board, func(_at: Vector2, data: Variant) -> void: _put(data.from, NOTHING))
	line.add_child(frame)
	var rows := Look.rows(frame, 20, 12)
	_scroll_of_head.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll_of_head.follow_focus = true
	_head.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var close_by := Look.around(4, 4)
	close_by.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	close_by.add_child(_head)
	_scroll_of_head.add_child(close_by)
	var head := Look.outwards(_scroll_of_head, 4, 4)
	head.size_flags_vertical = Control.SIZE_FILL
	rows.add_child(head)
	_instead.size_flags_vertical = Control.SIZE_EXPAND_FILL
	rows.add_child(_instead)
	_instead.add_child(Look.rule())
	var above := Look.line(8)
	_instead.add_child(above)
	var what := Look.label("Put here instead", Look.PART)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	what.clip_text = true
	what.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	above.add_child(what)
	_which = Look.choices(above, [["Fits", false], ["All", true]], false, func(all: bool) -> void:
		_all = all
		_fill())
	_grid.columns = ACROSS
	_grid.add_theme_constant_override("h_separation", 9)
	_grid.add_theme_constant_override("v_separation", 9)
	var inside := Look.around(4, 4)
	inside.add_child(_grid)
	_scroll_of_cards.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll_of_cards.follow_focus = true
	_scroll_of_cards.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_scroll_of_cards.custom_minimum_size.y = 150
	_scroll_of_cards.add_child(inside)
	var cards := Look.outwards(_scroll_of_cards, 4)
	cards.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_instead.add_child(cards)

	other("Back", func() -> void:
		if not escape():
			menu.back(), "arrow-left", "Esc")
	var scroll := ScrollContainer.new()
	scroll.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_SHOW_NEVER
	scroll.follow_focus = true
	scroll.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	var room := Look.around(6, 6)
	room.add_child(_chips)
	scroll.add_child(room)
	foot.add_child(scroll)
	foot.move_child(scroll, _spring.get_index())
	_spring.visible = false
	note.visible = false
	_undo = other("Undo", _step_back, "rotate-ccw")
	next("Done", _keep)
	visibility_changed.connect(_watch)
	resized.connect(_arrange)


func _build_view() -> void:
	_view.transparent_bg = true
	_view.render_target_update_mode = SubViewport.UPDATE_DISABLED
	GliderPictures.light(_view)
	_view.add_child(_model)
	_view.add_child(_camera)
	add_child(_view)
	_picture.texture = _view.get_texture()
	_picture.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	_picture.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_picture)
	# Behind what darkens the bottom.
	move_child(_picture, 0)
	# Without a size of its own, arrow keys would find nothing in it.
	_over.set_anchors_preset(Control.PRESET_FULL_RECT)
	_over.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_over)
	_gallery.transparent_bg = true
	_gallery.msaa_2d = Viewport.MSAA_4X
	_gallery.render_target_update_mode = SubViewport.UPDATE_DISABLED
	_gallery.add_child(_faces)
	add_child(_gallery)


## Shows the panel of a glider, before the page opens.
func start(glider: Dictionary) -> void:
	_glider = glider
	_before.clear()
	_replaces = false
	_key = menu.panels.key_of(glider.id)
	_panel = menu.panels.chosen(glider.id)
	_at_first = [_panel, _key]
	_seat = "front"
	_seats.choose("front")
	_place = ""
	for place: String in _places:
		_places[place].queue_free()
	_places.clear()
	_preview.choose(glider.id, 0.0, 0.0)
	_model.build(_preview, true, _panel)
	_model.set_inside(true)
	_model.cockpit.show_board_alone()
	_show_values()
	_draw_gallery()


func refresh() -> void:
	if _glider.is_empty():
		start(menu.plan.glider)
	_name.text = _glider.name
	_seats.visible = _model.cockpit.holes.keys().any(func(place: String) -> bool: return place.begins_with("back"))
	_arrange()
	if not _places.has(_place):
		_place = _first_place()
	_choose(_place)
	_show_chips()


## The keyboard starts on the board.
func first() -> Button:
	return _places.get(_place)


func reword() -> void:
	_draw_gallery()
	refresh()


func _watch() -> void:
	var seen := is_visible_in_tree()
	_unsettled = SETTLES if seen else 0
	_draw_board()
	if _model.cockpit:
		_model.cockpit.set_shown(seen)
	menu.computer.show_example({})
	if seen:
		_draw_gallery()
		_arrange()


func _process(_delta: float) -> void:
	if _unsettled > 0:
		_unsettled -= 1
		_draw_board()


## Nothing moves here by itself, so it is only drawn after a change.
func _draw_board() -> void:
	_view.render_target_update_mode = SubViewport.UPDATE_ALWAYS if _unsettled > 0 else SubViewport.UPDATE_DISABLED


func _show_values() -> void:
	_model.cockpit.faces.show_values(SHOWN.duplicate(), CLOCK.merged({settings = _model.cockpit.settings_of(_preview)}, true))


func _draw_gallery() -> void:
	var all: Array[String] = []
	for kind: String in Instruments.KINDS:
		if kind != "computer":
			for unit: String in Instruments.units_of(kind):
				all.append(Instruments.face_of(kind, unit))
	_faces.use(all)
	_faces.describe(_preview.speed_marks(), _glider.name, _glider.most)
	_faces.show_values(SHOWN.duplicate(), CLOCK.merged({settings = _model.cockpit.settings_of(_preview)}, true))
	_gallery.size = _faces.picture_size() / 2
	_gallery.size_2d_override = _faces.picture_size()
	_gallery.size_2d_override_stretch = true
	_gallery.render_target_update_mode = SubViewport.UPDATE_ONCE


## A picture of what a panel says is `there`, so many pixels wide.
func _picture_of(there: Dictionary, wide: float) -> InstrumentPicture:
	var part := Rect2(0, 0, 1, 1)
	if there.kind != InstrumentPanel.BLANK and there.kind != "computer":
		var region := _faces.region(Instruments.face_of(there.kind, there.get("unit", "")))
		part = Rect2(region.position / _faces.size, region.size / _faces.size)
	var made := InstrumentPicture.new(there, _gallery.get_texture(), part)
	made.custom_minimum_size = Vector2(wide, wide)
	made.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	made.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return made


## What the mouse carries.
func _carried(there: Dictionary) -> Control:
	var made := Control.new()
	var seen := _picture_of(there, 108.0)
	seen.size = Vector2(108, 108)
	seen.position = -seen.size / 2.0
	seen.modulate.a = 0.92
	made.add_child(seen)
	return made


# --- The board -------------------------------------------------------------------------------------------------------

func _first_place() -> String:
	for place: String in _model.cockpit.holes:
		if place.begins_with(_seat):
			return place
	return ""


func _hole_of(place: String) -> String:
	return _model.cockpit.holes[place].size


## What is in a place, without anything that makes no sense.
func _there_in(place: String) -> Dictionary:
	match _panel.kind_in(place, _hole_of(place)):
		InstrumentPanel.BLANK: return NOTHING
		"computer": return {kind = "computer"}.merged(FlightComputer.sound(_panel.places[place]))
	return _panel.places[place]


## Shows the board as large as it fits beside the shelf, and puts the buttons over its places. The camera stays at the eyes
## of the pilot, where nothing hides the board, and looks straight at it, which keeps the dials round. Like the lens of an
## architect, it moves the picture instead of turning.
func _arrange() -> void:
	if not is_inside_tree() or _glider.is_empty() or size.x < 100.0 or not is_visible_in_tree():
		return
	var sharp := get_window().content_scale_factor
	_view.size = Vector2i(size * sharp).max(Vector2i(8, 8))
	var words := WORDS_ABOVE if FlightComputer.on_panel(_panel).get("side", "right") == "left" and _seat == "front" \
		else maxf(WORDS, _seats.get_combined_minimum_size().x - AROUND * 600.0) if _seats.visible else WORDS
	var room := Rect2(BESIDE + words, 40.0, size.x - SHELF - 2.0 * BESIDE - words - 28.0, size.y - 40.0 - 112.0)
	var holes: Dictionary = _model.cockpit.holes
	var board: Transform3D = holes[_first_place()].at.global_transform.orthonormalized()
	var eyes := _model.global_transform * (_model.eye() + _model.cockpit.behind(_seat))
	var from := board.affine_inverse() * eyes
	var box := Rect2()
	var four := {}
	for place: String in holes:
		if place.begins_with(_seat):
			four[place] = _corners(place)
			for corner: Vector3 in four[place]:
				# Where it covers the board, seen from the eyes.
				var near := board.affine_inverse() * corner
				var behind := from + (near - from) * from.z / (from.z - near.z)
				var flat := Vector2(behind.x, behind.y)
				box = box.expand(flat) if box.has_area() or box.position != Vector2.ZERO else Rect2(flat, Vector2.ZERO)
	box = box.grow(AROUND)
	# Pixels for each metre of the board.
	var scale_of_it := maxf(minf(room.size.x / box.size.x, room.size.y / box.size.y), 100.0)
	var aside := (size / 2.0 - room.get_center()) / scale_of_it
	var middle_of_it := box.get_center() + Vector2(aside.x, -aside.y)
	_camera.global_transform = Transform3D(board.basis, eyes)
	_camera.set_frustum(size.y / scale_of_it * NEAREST / from.z, (middle_of_it - Vector2(from.x, from.y)) * NEAREST / from.z, NEAREST, 400.0)
	for place: String in _places.keys():
		if not four.has(place):
			_places[place].queue_free()
			_places.erase(place)
	for place: String in four:
		if not _places.has(place):
			_places[place] = _new_place(place)
		var button: PanelPlace = _places[place]
		var corners := PackedVector2Array()
		for corner: Vector3 in four[place]:
			corners.append(_camera.unproject_position(corner) / sharp)
		if button.hole.is_valid_int():
			var at := _camera.unproject_position(holes[place].at.global_position) / sharp
			button.go_around(at, corners[0].distance_to(corners[1]) / 2.0)
		else:
			button.go_over(corners)
	_tell_places()
	_join_places()
	menu.computer.show_example(FlightComputer.on_panel(_panel))
	_unsettled = SETTLES
	_draw_board()


func _new_place(place: String) -> PanelPlace:
	var made := PanelPlace.new(place, _hole_of(place))
	made.picture_of = _carried
	made.focus_entered.connect(func() -> void: _choose(place))
	made.pressed.connect(func() -> void: _choose(place))
	made.opened.connect(_open_shelf)
	made.dropped.connect(func(there: Dictionary, from: String) -> void: _put(place, there, from))
	_over.add_child(made)
	return made


## The corners of what is in a place, or could be.
func _corners(place: String) -> Array[Vector3]:
	var hole: Dictionary = _model.cockpit.holes[place]
	var where: Transform3D = hole.at.global_transform
	var wide := Vector2.ONE
	if hole.size == "arm":
		var fitted := FlightComputer.on_panel(_panel)
		if fitted.is_empty():
			fitted = FlightComputer.USUAL
		where = where * _model.cockpit.arm_place(hole, fitted.side)
		wide = ComputerArm.outline(fitted.screen, hole.has("in_board"))
	else:
		var sides: PackedStringArray = hole.size.split("x")
		wide = hole.wide * Vector2(1.0, float(sides[-1]) / float(sides[0]))
	var corners: Array[Vector3] = []
	for corner: Vector2 in [Vector2(-1, 1), Vector2(1, 1), Vector2(1, -1), Vector2(-1, -1)]:
		corners.append(where * Vector3(corner.x * wide.x / 2.0, corner.y * wide.y / 2.0, 0.0))
	return corners


func _tell_places() -> void:
	for place: String in _places:
		var button: PanelPlace = _places[place]
		button.there = _there_in(place)
		button.chosen = place == _place
		button.words = Words.say("Arm beside the board") if button.hole == "arm" and button.kind() == InstrumentPanel.BLANK else ""
		button.accessibility_name = Words.say(Instruments.name_of(button.kind(), button.hole))


func _choose(place: String) -> void:
	if place == "":
		return
	var other_hole: bool = not _places.has(_place) or _cards.is_empty() or _grid.get_meta("hole", "") != _hole_of(place)
	_place = place
	_tell_places()
	_describe()
	if other_hole:
		_fill()
	else:
		_mark()


# --- Changes ---------------------------------------------------------------------------------------------------------

## Puts something in a place. What was there goes to where the new one comes `from`, if it fits.
func _put(place: String, there: Dictionary, from := "") -> void:
	var made := _panel.copy()
	var was := _there_in(place)
	made.places[place] = there.duplicate(true)
	if from != "":
		made.places[from] = was.duplicate(true) if InstrumentPanel.fits(was.kind, _hole_of(from)) else NOTHING.duplicate()
	_change(made, place)


## Changes what is in the chosen place, but not which instrument it is.
func _set_what(what: String, value: Variant) -> void:
	var made := _panel.copy()
	made.places[_place][what] = value
	if what == "side" and value == "board":
		made.places[_place].screen = FlightComputer.IN_BOARD
	elif what == "screen" and value != FlightComputer.IN_BOARD and made.places[_place].get("side") == "board":
		# No board has a hole for this one.
		made.places[_place].side = FlightComputer.USUAL.side
	_change(made, _place)


## While the slider moves, each step is no change of its own.
func _shine(light: float) -> void:
	if not _before.is_empty() and _before[-1].size() > 2 and _key == Panels.OWN:
		_panel.places[_place].light = light
		menu.computer.show_example(FlightComputer.on_panel(_panel))
		_unsettled = SETTLES
		_draw_board()
	else:
		var steps := _before.size()
		_set_what("light", light)
		if _before.size() > steps:
			_before[-1].append("light")


func _change(made: InstrumentPanel, place: String) -> void:
	if made.places == _panel.places:
		_choose(place)
		return
	if _key != Panels.OWN and not _replaces and menu.panels.has_own(_glider.id):
		menu.ask("Replace your own panel?", "You already have one for this glider. This one, with your change, takes its place.", "Keep mine", "Replace it", func() -> void:
			_replaces = true
			_change(made, place))
		return
	made.title = _glider.name
	_before.append([_panel, _key])
	_show(made, Panels.OWN)
	_choose(place)


func _show(panel: InstrumentPanel, key: String) -> void:
	_panel = panel
	_key = key
	_model.cockpit.fit(panel)
	if _place != "" and not _model.cockpit.holes.has(_place):
		# It is not on this board, which has the flight computer instead.
		_place = "front_arm"
	_show_values()
	_arrange()
	_choose(_place)
	_show_chips()


func _step_back() -> void:
	if not _before.is_empty():
		var last: Array = _before.pop_back()
		_show(last[0], last[1])


func _take_ready(key: String) -> void:
	if key != _key:
		_before.append([_panel, _key])
		_show(menu.panels.panel(_glider.id, key) if key != Panels.OWN else _own(), key)


## The player's own panel, as it was last on this page.
func _own() -> InstrumentPanel:
	for i in range(_before.size() - 1, -1, -1):
		if _before[i][1] == Panels.OWN:
			return _before[i][0]
	return menu.panels.panel(_glider.id, Panels.OWN)


func _is_changed() -> bool:
	return not _at_first.is_empty() and (_key != _at_first[1] or _panel.places != _at_first[0].places)


func _keep() -> void:
	if _key == Panels.OWN:
		var failed: Error = menu.panels.save_own(_glider.id, _panel)
		if failed != OK:
			menu.tell("The panel could not be saved", Words.say("The computer says: %s", error_string(failed)))
			return
	menu.panels.choose(_glider.id, _key)
	_at_first = [_panel, _key]
	menu.back()


## Changes that were not kept are forgotten, as on other pages. But here they may have taken a while.
func escape() -> bool:
	if _setup:
		_setup.close()
		return true
	if _is_changed():
		menu.ask("Leave without your changes?", "The panel then stays as it was before you opened this page.", "Stay here", "Leave", func() -> void:
			_at_first = []
			menu.back())
		return true
	return false


func leave() -> bool:
	if _setup:
		_setup.close()
	_glider = {}
	_at_first = []
	return true


## Brings panels of other players in, and shows the last one that is for this glider.
func add_panels(paths: PackedStringArray) -> void:
	for path in paths:
		var key := menu.panels.bring_in(path)
		if key == "":
			menu.tell("This is no instrument panel", Words.say("“%s”", path.get_file()))
		elif _glider.is_empty() or not is_visible_in_tree():
			menu.tell("The panel is there", "Choose it for a glider with the same board, on the page “Instrument panel”.")
		elif menu.panels.panel(_glider.id, key):
			_take_ready(key)
		else:
			menu.tell("This panel is for another board", "Gliders with the same board can have it.")


# --- What is written -------------------------------------------------------------------------------------------------

func _show_chips() -> void:
	for chip in _chips.get_children():
		chip.free()
	var known: Array[Dictionary] = menu.panels.list(_glider.id)
	if _key == Panels.OWN and not known.any(func(one: Dictionary) -> bool: return one.key == Panels.OWN):
		known.append({key = Panels.OWN, name = Panels.OWN_NAME})
	for one in known:
		var chip := Look.button(_chips, one.name, func() -> void: _take_ready(one.key))
		chip.theme_type_variation = Look.CHOSEN_CHIP if one.key == _key else Look.CHIP
		chip.custom_minimum_size.y = 40
		if one.key == _key:
			_see(chip)
	# Once it is kept, it can be sent to others, who bring it in here.
	if _key == Panels.OWN and not _is_changed():
		_beside_chips("Show its file", func() -> void: OS.shell_show_in_file_manager(menu.panels.file_of(_glider.id)), "folder-open")
	_beside_chips("Add a panel", _choose_panel, "file-up")
	_undo.disabled = _before.is_empty()
	var absent: PackedStringArray = []
	# The pilot sits in front.
	for kind: String in ["airspeed", "altimeter"]:
		if not _model.cockpit.holes.keys().any(func(place: String) -> bool: return place.begins_with("front") and _there_in(place).kind == kind):
			absent.append(kind)
	_missing.text = "" if absent.is_empty() else "A real glider must carry an airspeed indicator and an altimeter. This one still flies." if absent.size() == 2 \
		else "A real glider must carry an airspeed indicator. This one still flies." if absent[0] == "airspeed" \
		else "A real glider must carry an altimeter. This one still flies."
	_missing_on.visible = not absent.is_empty()


func _beside_chips(words: String, action: Callable, sign_beside: String) -> void:
	var made := Look.button(_chips, words, action, sign_beside)
	made.theme_type_variation = Look.CHIP
	made.custom_minimum_size.y = 40


## Where there is little room, the last of them may be outside.
func _see(chip: Button) -> void:
	var told: WeakRef = weakref(chip)
	# When all of them have found their places.
	for i in 2:
		if is_inside_tree():
			await get_tree().process_frame
	if told.get_ref() and chip.is_visible_in_tree():
		(_chips.get_parent().get_parent() as ScrollContainer).ensure_control_visible(chip)


## What is in the chosen place.
func _describe() -> void:
	var had := get_viewport().gui_get_focus_owner() if is_inside_tree() else null
	var inside := had != null and _head.is_ancestor_of(had)
	var there := _there_in(_place)
	var said := JSON.stringify([_place, there, _key == Panels.OWN, TranslationServer.get_locale(), menu.computer.airspaces(), menu.settings.value("send")])
	if _head.get_meta("said", "") == said:
		return
	_head.set_meta("said", said)
	var kept := _head.get_children()
	for piece in kept:
		_head.remove_child(piece)
		piece.queue_free()
	var hole := _hole_of(_place)
	var line := Look.line(10)
	_head.add_child(line)
	var is_computer: bool = there.kind == "computer"
	var what := Look.label("Flight computer" if is_computer else "Arm beside the board" if hole == "arm" else Words.say("Place %d", int(_place.get_slice("_", 1))), Look.HEADING)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	line.add_child(what)
	var in_board: bool = _model.cockpit.holes[_place].has("in_board")
	var wide := Look.soft("in the board" if in_board else "on the arm" if is_computer else "" if hole == "arm" else Words.say("hole of %s mm", hole.replace("x", " × ")))
	wide.size_flags_vertical = Control.SIZE_SHRINK_END
	line.add_child(wide)
	var both := Look.line(16)
	_head.add_child(both)
	if is_computer or hole != "arm":
		both.add_child(_picture_of(there, 150.0 if is_computer else 96.0))
	if is_computer:
		both.get_child(0).custom_minimum_size.y = 92.0
	var words := Look.column(3)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	words.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	both.add_child(words)
	words.add_child(Look.label("XCSoar" if is_computer else Instruments.name_of(there.kind, hole), Look.STRONG_WORDS))
	words.add_child(Look.soft_text(Instruments.about(there.kind, hole), Look.SMALL))
	_instead.visible = not is_computer
	# Either the settings of the computer can be scrolled, or the shelf.
	_scroll_of_head.vertical_scroll_mode = ScrollContainer.SCROLL_MODE_AUTO if is_computer else ScrollContainer.SCROLL_MODE_DISABLED
	(_scroll_of_head.get_parent() as Control).size_flags_vertical = Control.SIZE_EXPAND_FILL if is_computer else Control.SIZE_FILL
	if is_computer:
		_describe_computer(there)
	elif there.kind != InstrumentPanel.BLANK:
		var under := Look.line(10)
		_head.add_child(under)
		var units := Instruments.units_of(there.kind)
		if units.size() > 1:
			var options := []
			for unit in units:
				options.append([unit, unit])
			Look.choices(under, options, there.get("unit", units[0]), func(unit: String) -> void: _set_what("unit", unit))
		_take_out(under)
	if inside:
		# What the keyboard was on is gone.
		_places[_place].grab_focus.call_deferred()


func _take_out(parent: Control) -> void:
	var out := Look.button(parent, "Take out", func() -> void: _put(_place, NOTHING), "trash-2")
	out.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	out.custom_minimum_size.y = 42
	for state: String in ["font_color", "font_hover_color", "font_focus_color", "font_pressed_color", "icon_normal_color", "icon_hover_color", "icon_focus_color", "icon_pressed_color"]:
		out.add_theme_color_override(state, Look.RED)
	(out as KeyButton).centred = true


func _describe_computer(there: Dictionary) -> void:
	var fitted := FlightComputer.sound(there)
	_head.add_child(Look.rule())
	var screens := []
	for screen: String in FlightComputer.SCREENS:
		screens.append([SCREENS[screens.size()], screen])
	var sides := [["Left", "left"], ["Right", "right"]]
	var makes_room := _model.cockpit.room_for_computer()
	if not makes_room.is_empty():
		sides.append(["In the board", "board"])
	for choice: Array in [["Screen", "screen", screens], ["Where", "side", sides]]:
		var line := _line_of(_head, choice[0])
		var made := Look.choices(line, choice[2], fitted[choice[1]], func(value: String) -> void: _set_what(choice[1], value))
		made.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		made.size_flags_stretch_ratio = 3.6
		for button: Button in made.get_child(0).get_children():
			button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	if _model.cockpit.holes[_place].has("in_board"):
		var numbers := makes_room.map(func(place: String) -> String: return place.get_slice("_", 1))
		_head.add_child(Look.soft_text(Words.say("Places %s and %s make room for it. What was there comes back with the arm.", [", ".join(numbers.slice(0, -1)), numbers[-1]]), Look.SMALL))
	var light := _line_of(_head, "Brightness")
	(light.get_child(0) as Label).clip_text = false
	var bar := Look.slider_in(light, [0.3, 1.0, 0.05], fitted.light, func(v: float) -> String: return "%d%%" % roundi(v * 100.0), func(v: float) -> void:
		_shine(v))
	bar.custom_minimum_size.x = 120
	bar.size_flags_stretch_ratio = 2.0
	var shown: Label = bar.get_meta("label")
	shown.custom_minimum_size.x = 52
	shown.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_head.add_child(Look.rule())
	_small(_line_of(_head, "Airspace"), "Add a file", _choose_airspace, "folder-open")
	for file in menu.computer.airspaces():
		var line := _line_of(_head, file)
		var drop := _small(line, "Remove", func() -> void:
			menu.computer.drop_airspace(file)
			_describe())
		drop.accessibility_name = Words.say("Remove") + " " + file
	_small(_line_of(_head, "Buttons of the stick"), "Choose", func() -> void: menu.go("controls"), "gamepad-2")
	_switch("In a window of its own", "apart")
	_switch("Send to a real device too", "send")
	if menu.settings.value("send"):
		_head.add_child(Look.soft_text(SettingsPage.how_to_connect(), Look.SMALL))
	_head.add_child(Look.rule())
	var under := Look.line(10)
	_head.add_child(under)
	var set_up := Look.button(under, "Set up XCSoar", _set_up, "settings")
	set_up.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	set_up.custom_minimum_size.y = 42
	(set_up as KeyButton).centred = true
	_take_out(under)


## One of the game, not of this panel.
func _switch(words: String, key: String) -> void:
	var box := CheckBox.new()
	box.button_pressed = menu.settings.value(key)
	box.accessibility_name = Words.say(words)
	box.toggled.connect(func(on: bool) -> void:
		menu.settings.store(key, on)
		_describe())
	_line_of(_head, words).add_child(box)


static func _line_of(parent: Control, words: String) -> HBoxContainer:
	var line := Look.line(10)
	parent.add_child(line)
	var what := Look.label(words)
	what.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	what.clip_text = true
	what.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	line.add_child(what)
	return line


static func _small(line: Control, words: String, action: Callable, sign_beside := "") -> Button:
	var made := Look.button(line, words, action, sign_beside)
	made.custom_minimum_size.y = 34
	return made


func _choose_airspace() -> void:
	_choose_files(",".join(FlightComputer.AIRSPACES.map(func(ending: String) -> String: return "*.%s,*.%s" % [ending, ending.to_upper()])) + ";" + Words.say("Airspace"), add_airspaces)


func _choose_panel() -> void:
	_choose_files("*%s;%s" % [Panels.ENDING, Words.say("Instrument panel")], add_panels)


func _choose_files(kind: String, then: Callable) -> void:
	var ask := FileDialog.new()
	ask.file_mode = FileDialog.FILE_MODE_OPEN_FILES
	ask.access = FileDialog.ACCESS_FILESYSTEM
	ask.use_native_dialog = true
	ask.filters = [kind]
	ask.files_selected.connect(then)
	ask.visibility_changed.connect(func() -> void:
		if not ask.visible:
			ask.queue_free())
	add_child(ask)
	ask.popup_centered_ratio(0.7)


func add_airspaces(paths: PackedStringArray) -> void:
	for path in paths:
		if not menu.computer.add_airspace(path):
			menu.tell("This is no airspace file", Words.say("“%s”", path.get_file()))
	_describe()


## Shows XCSoar itself, to change what only it knows.
func _set_up() -> void:
	_setup = ComputerSetup.new(menu.computer, _panel, menu.plan.load_of().merged({glider = _glider.id, name = _glider.name, water = 0.0}, true), menu.plan.home())
	_setup.closed.connect(func() -> void:
		_setup = null
		menu.computer.show_example(FlightComputer.on_panel(_panel))
		_places[_place].grab_focus.call_deferred())
	add_child(_setup)


# --- The shelf -------------------------------------------------------------------------------------------------------

## The keyboard goes from the board to what the chosen place has now, on the shelf.
func _open_shelf() -> void:
	var kind: String = _there_in(_place).kind
	if _instead.visible and _cards.has(kind):
		_cards[kind].button.grab_focus.call_deferred()
	else:
		var first := Look.first_button(_head if not _instead.visible else _grid)
		if first:
			first.grab_focus.call_deferred()


func _fill() -> void:
	var hole := _hole_of(_place)
	_grid.set_meta("hole", hole)
	for card in _grid.get_children():
		_grid.remove_child(card)
		card.queue_free()
	_cards.clear()
	var kinds: Array[String] = []
	kinds.assign(Instruments.KINDS.keys())
	kinds.append(InstrumentPanel.BLANK)
	var fitting := kinds.filter(func(kind: String) -> bool: return InstrumentPanel.fits(kind, hole))
	_which.reword([Words.say("Fits %d", fitting.size()), Words.say("All %d", kinds.size())])
	for kind: String in kinds if _all else fitting:
		_cards[kind] = _new_card(kind, fitting.has(kind), hole)
		_grid.add_child(_cards[kind])
	_mark()


func _new_card(kind: String, fits: bool, hole: String) -> Card:
	var there := {kind = kind}
	if kind == "computer":
		there.merge(FlightComputer.USUAL)
	var rows := Look.column(0)
	var space := Look.around(6, 9)
	space.add_child(rows)
	var made: Array = Instruments.KINDS.get(kind, {made = [hole]}).made
	var smaller: bool = not made.has(hole) and made[0].is_valid_int() and hole.is_valid_int()
	var picture := _picture_of(there, 70.0 if smaller or made[0] in ["57", "52"] and not hole in ["57", "52"] else 84.0)
	picture.size_flags_vertical = Control.SIZE_EXPAND | Control.SIZE_SHRINK_CENTER
	rows.add_child(picture)
	if kind == InstrumentPanel.BLANK and hole == "arm":
		picture.modulate.a = 0.0
	var words := Look.label(Instruments.name_of(kind, hole), Look.SMALL)
	words.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	words.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	words.add_theme_constant_override("line_spacing", -4)
	rows.add_child(words)
	if made[0] != hole and made[0] != "arm" and kind != InstrumentPanel.BLANK:
		var needs := Look.label(Words.say("%s mm", made[0].replace("x", " × ")), Look.SMALL)
		needs.modulate = Look.FAINT
		needs.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		rows.add_child(needs)
	var card := Card.new(space)
	card.custom_minimum_size = CARD
	card.button.disabled = not fits
	card.button.focus_mode = Control.FOCUS_ALL if fits else Control.FOCUS_NONE
	space.modulate.a = 1.0 if fits else 0.4
	card.button.accessibility_name = Words.say(Instruments.name_of(kind, hole))
	card.pressed.connect(func() -> void: _put(_place, there))
	card.button.set_drag_forwarding(func(_at: Vector2) -> Variant:
		if kind == InstrumentPanel.BLANK:
			return null
		card.button.set_drag_preview(_carried(there))
		return {instrument = there, from = ""}, _comes_from_the_board, func(_at: Vector2, data: Variant) -> void: _put(data.from, NOTHING))
	return card


func _comes_from_the_board(_at: Vector2, data: Variant) -> bool:
	return PanelPlace.dragged(data).get("from", "") != ""


func _mark() -> void:
	var back: NodePath = _places[_place].get_path() if _places.has(_place) and is_inside_tree() else NodePath()
	for kind: String in _cards:
		_cards[kind].chosen = kind == _there_in(_place).kind
		if _cards[kind].get_index() % ACROSS == 0:
			_cards[kind].button.focus_neighbor_left = back
	for seat: Button in _seats.find_children("*", "Button", true, false).slice(-1):
		seat.focus_neighbor_right = back


## Which place the arrow keys reach from each other one. Godot's own search would jump over some, as they stand in no rows.
func _join_places() -> void:
	for place: String in _places:
		var from: PanelPlace = _places[place]
		for side: Array in [[SIDE_LEFT, Vector2.LEFT], [SIDE_TOP, Vector2.UP], [SIDE_RIGHT, Vector2.RIGHT], [SIDE_BOTTOM, Vector2.DOWN]]:
			var best := INF
			from.set_focus_neighbor(side[0], NodePath())
			for other: String in _places:
				var way: Vector2 = _places[other].get_rect().get_center() - from.get_rect().get_center()
				var along := way.dot(side[1])
				var across := absf(way.cross(side[1]))
				if other != place and along > across * 0.6 and along + 2.0 * across < best:
					best = along + 2.0 * across
					from.set_focus_neighbor(side[0], _places[other].get_path())
