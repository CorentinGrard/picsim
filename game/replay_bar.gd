class_name ReplayBar
extends CanvasLayer
## Shows a kept flight again: plays it, stops it, goes to any time, and draws how high it was. It hides while the mouse rests.

## The pilot flies on from here.
signal taken_over
signal finished
## The air should be that of the time that is shown.
signal air_wanted
## The view should change between the cockpit and the outside.
signal looked

const SPEEDS: Array[float] = [0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0]
## Seconds that an arrow key jumps.
const JUMP := 10.0
## The air may be this far from the time that is shown, hours.
const STALE := 0.5
## Lift is compared over this time, seconds: the clock of a flight recorder and its place are not exact.
const COMPARED := 20.0
## Seconds without the mouse after which it hides, and those that it takes for it.
const RESTS := 3.0
const FADES := 0.3

var flight: GliderFlight
## Hour of the start, UTC.
var began := 0.0
## Whether the flight comes from a flight recorder.
var recorded := false
var paused := false
## How much of it is seen, from 0 to 1.
var seen := 1.0
var _still := 0.0
var _speed := 2
var _edge := MarginContainer.new()
var _frame := PanelContainer.new()
var _play: Button
var _clock := Look.label("", Look.BIG)
var _hour := Look.soft("", Look.SMALL)
var _rate: Button
var _curve := HeightCurve.new()
var _lift := Look.soft("", Look.FIGURES)
var _air: Button
## Averages of the lift that was recorded and of that which is simulated.
var _lifts := Vector2.ZERO
var _seen := 0.0


func build(new_flight: GliderFlight, theme: Theme) -> void:
	flight = new_flight
	layer = 2
	_edge.theme = theme
	_edge.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	_edge.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_edge.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for side: Array in [["left", 37], ["right", 37], ["bottom", 30]]:
		_edge.add_theme_constant_override("margin_" + side[0], side[1])
	add_child(_edge)
	_edge.add_child(_frame)
	var space := Look.around(20, 15)
	_frame.add_child(space)
	var rows := Look.column(8)
	space.add_child(rows)
	rows.add_child(_lift)
	var line := Look.line(17)
	rows.add_child(line)
	_play = _button(line, "", func() -> void: paused = not paused, "pause")
	_play.theme_type_variation = Look.NEXT_BUTTON
	_play.custom_minimum_size = Vector2(58, 58)
	for state: Array in [["normal", 0.0], ["hover", 0.25], ["pressed", -0.1], ["hover_pressed", -0.1]]:
		_play.add_theme_stylebox_override(state[0], Look.box(Look.NEXT.lightened(state[1]) if state[1] >= 0.0 else Look.NEXT.darkened(-state[1]), Look.ROUND, 14.0))
	_play.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_play.add_theme_constant_override("icon_max_width", 27)
	_rate = _button(line, "", faster)
	_rate.custom_minimum_size.x = 76
	_rate.alignment = HORIZONTAL_ALIGNMENT_CENTER
	var times := Look.column(-4)
	times.custom_minimum_size.x = 92
	times.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	_clock.add_theme_font_size_override("font_size", 27)
	times.add_child(_clock)
	times.add_child(_hour)
	line.add_child(times)
	_curve.custom_minimum_size = Vector2(160, 76)
	_curve.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_curve.mouse_filter = Control.MOUSE_FILTER_STOP
	_curve.gui_input.connect(_point)
	line.add_child(_curve)
	_air = _button(line, "Air of this time", func() -> void: air_wanted.emit(), "wind")
	(_button(line, "Fly on from here", func() -> void: taken_over.emit(), "plane-takeoff") as KeyButton).key = "T"
	var view := _button(line, "", func() -> void: looked.emit(), "eye")
	view.custom_minimum_size.x = 50
	view.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	visible = false


## Space and arrows must keep moving the flight, not the buttons.
func _button(parent: Control, words: String, action: Callable, sign_beside := "") -> Button:
	var button := Look.button(parent, words, action, sign_beside)
	button.focus_mode = Control.FOCUS_NONE
	button.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	return button


## The flight has been read, and starts.
func open(hour: float, is_recorded: bool, heights: PackedFloat32Array) -> void:
	began = hour
	recorded = is_recorded
	_curve.heights = heights
	paused = false
	_speed = SPEEDS.find(1.0)
	_lifts = Vector2.ZERO
	_seen = 0.0
	_still = 0.0
	_lift.visible = recorded
	visible = true


func close() -> void:
	visible = false


## Leaves this much room for something else at the bottom of the picture.
func above(room: float) -> void:
	_edge.offset_bottom = -room


## Room that it takes at the bottom of the picture.
func height() -> float:
	return _edge.size.y if visible else 0.0


## Lets time pass. Returns how much of it, in seconds of the flight.
func advance(delta: float) -> float:
	var step := 0.0 if paused else delta * SPEEDS[_speed]
	var before := flight.replay_time()
	flight.show(before + step, step)
	if not paused and flight.replay_time() >= flight.replay_length():
		paused = true
		finished.emit()
	_compare(step)
	_write()
	return step


func go_to(time: float) -> void:
	flight.show(time, 0.0)
	_lifts = Vector2.ZERO
	_seen = 0.0


## The next speed, then the slowest again.
func faster() -> void:
	_speed = (_speed + 1) % SPEEDS.size()


## Returns whether the key was one of ours.
func press(key: Key) -> bool:
	match key:
		KEY_SPACE: paused = not paused
		KEY_LEFT: go_to(flight.replay_time() - JUMP)
		KEY_RIGHT: go_to(flight.replay_time() + JUMP)
		KEY_UP: _speed = mini(_speed + 1, SPEEDS.size() - 1)
		KEY_DOWN: _speed = maxi(_speed - 1, 0)
		KEY_T: taken_over.emit()
		_: return false
	_still = 0.0
	return true


func _input(event: InputEvent) -> void:
	if event is InputEventMouse:
		_still = 0.0


func _process(delta: float) -> void:
	if not visible:
		return
	_still += delta
	seen = move_toward(seen, 0.0 if _still > RESTS and not paused else 1.0, delta / FADES)
	_edge.modulate.a = seen


func _write() -> void:
	_play.icon = Look.icon("play" if paused else "pause")
	var speed := SPEEDS[_speed]
	_rate.text = "× " + (Words.decimals("%.2f" % speed) if speed < 0.5 else Words.decimals("%.1f" % speed) if speed < 1.0 else "%d" % speed)
	var now := flight.replay_time()
	_clock.text = _long(now)
	_hour.text = Words.clock(began + now / 3600.0) + " UTC"
	var late := absf(began + now / 3600.0 - flight.air_hour())
	_air.visible = late > STALE and late < 24.0 - STALE
	_curve.at = now / maxf(flight.replay_length(), 1.0)


static func _long(seconds: float) -> String:
	var whole := int(seconds)
	return "%d:%02d:%02d" % [whole / 3600, whole / 60 % 60, whole % 60]


func _compare(step: float) -> void:
	if not recorded:
		return
	var both := flight.compare()
	if both.size() == 2 and step > 0.0:
		_seen += step
		_lifts = _lifts.lerp(Vector2(both[0], both[1]), minf(step / minf(COMPARED, _seen), 1.0))
	_lift.text = Words.say("The air here: %+.1f m/s in the real flight, %+.1f m/s in the simulated air", [_lifts.x, _lifts.y]) if _seen > 0.0 else " "


## A click on the curve goes there.
func _point(event: InputEvent) -> void:
	var held: bool = event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT
	if held or (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT):
		go_to(clampf(event.position.x / _curve.size.x, 0.0, 1.0) * flight.replay_length())
		_curve.accept_event()
