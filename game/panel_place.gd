class_name PanelPlace
extends Button
## One place of an instrument panel, as a button over its picture: a hole of the board, or the arm of the flight computer. What is
## in it can be dragged to another one.

## What is dragged was let go here: `there` as a panel describes it, and the place that it comes `from`, or "" from the shelf.
signal dropped(there: Dictionary, from: String)
## Enter was pressed on it.
signal opened

const THICK := 4.0
## Between the instrument and the line around it.
const APART := 3.0

## Its name on the panel, and the size of its hole, as in `Instruments.KINDS`.
var place := ""
var hole := ""
## What is in it now, and a picture of that for the mouse.
var there := {}
var picture_of: Callable
## Corners of what the line goes around. None for a round hole, which fills the button.
var corners := PackedVector2Array()
## White around it.
var chosen := false:
	set(value):
		chosen = value
		queue_redraw()
## Nothing is there yet, which would not be seen: some words tell what could be.
var words := "":
	set(value):
		words = value
		queue_redraw()
## Whether what is being dragged fits here.
var _takes := false
var _by_key := false


func _init(name_of_it: String, size_of_hole: String) -> void:
	place = name_of_it
	hole = size_of_hole
	flat = true
	focus_mode = Control.FOCUS_ALL
	for state: String in ["normal", "hover", "pressed", "hover_pressed", "disabled", "focus"]:
		add_theme_stylebox_override(state, StyleBoxEmpty.new())
	for changed: Signal in [mouse_entered, mouse_exited, focus_entered, focus_exited]:
		changed.connect(queue_redraw)
	gui_input.connect(func(event: InputEvent) -> void:
		if not event is InputEventMouseMotion:
			_by_key = event.is_action("ui_accept"))
	pressed.connect(func() -> void:
		if _by_key:
			opened.emit())


func kind() -> String:
	return there.get("kind", InstrumentPanel.BLANK)


## Puts it over a round hole.
func go_around(middle: Vector2, radius: float) -> void:
	corners = []
	size = Vector2.ONE * 2.0 * (radius + APART)
	position = middle - size / 2.0
	queue_redraw()


## Puts it over something with four corners.
func go_over(four: PackedVector2Array) -> void:
	var box := Rect2(four[0], Vector2.ZERO)
	for corner in four:
		box = box.expand(corner)
	position = box.position
	size = box.size
	corners = []
	for corner in four:
		corners.append(corner - position)
	queue_redraw()


func _has_point(at: Vector2) -> bool:
	return Geometry2D.is_point_in_polygon(at, corners) if not corners.is_empty() else at.distance_to(size / 2.0) <= size.x / 2.0


func _draw() -> void:
	if words != "":
		_draw_empty()
	var colour := Look.GREEN if _takes else Look.INK if chosen else Color(Look.INK, 0.45) if is_hovered() else Color.TRANSPARENT
	if _takes:
		_fill(Color(Look.GREEN, 0.40 if is_hovered() else 0.16))
	if colour.a > 0.0:
		_line(colour, THICK, 0.0)
	if has_focus(true):
		_line(Look.NEXT, 2.5, THICK + 1.5)


func _draw_empty() -> void:
	draw_colored_polygon(corners, Color(Look.INK, 0.10))
	for i in corners.size():
		draw_dashed_line(corners[i], corners[(i + 1) % corners.size()], Color(Look.INK, 0.8), 2.0, 7.0, true, true)
	var font := get_theme_font("font")
	var height := get_theme_font_size("font_size")
	draw_multiline_string(font, Vector2(8, size.y / 2.0 - height * 0.25), words, HORIZONTAL_ALIGNMENT_CENTER, size.x - 16, height, 3, Look.INK)


## Around it, so many pixels farther `out`.
func _line(colour: Color, thick: float, out: float) -> void:
	if corners.is_empty():
		draw_arc(size / 2.0, size.x / 2.0 + out, 0.0, TAU, 96, colour, thick, true)
		return
	var middle := size / 2.0
	var line := PackedVector2Array()
	for i in corners.size() + 1:
		var corner := corners[i % corners.size()]
		line.append(corner + (corner - middle).sign() * (out + thick / 2.0))
	draw_polyline(line, colour, thick, true)


func _fill(colour: Color) -> void:
	if corners.is_empty():
		draw_circle(size / 2.0, size.x / 2.0, colour, true, -1, true)
	else:
		draw_colored_polygon(corners, colour)


# --- Dragging --------------------------------------------------------------------------------------------------------

func _get_drag_data(_at: Vector2) -> Variant:
	if kind() == InstrumentPanel.BLANK:
		return null
	set_drag_preview(picture_of.call(there))
	return {instrument = there, from = place}


## What is dragged, if it is an instrument, else nothing.
static func dragged(data: Variant) -> Dictionary:
	return data if data is Dictionary and data.get("instrument") is Dictionary else {}


func takes(data: Variant) -> bool:
	var what := dragged(data)
	return not what.is_empty() and what.from != place and InstrumentPanel.fits(what.instrument.kind, hole)


func _can_drop_data(_at: Vector2, data: Variant) -> bool:
	queue_redraw()
	return takes(data)


func _drop_data(_at: Vector2, data: Variant) -> void:
	dropped.emit(data.instrument, data.from)


func _notification(what: int) -> void:
	if what == NOTIFICATION_DRAG_BEGIN or what == NOTIFICATION_DRAG_END:
		_takes = what == NOTIFICATION_DRAG_BEGIN and takes(get_viewport().gui_get_drag_data())
		queue_redraw()
