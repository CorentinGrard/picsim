class_name ReplayBar
extends CanvasLayer
## Shows a kept flight again: plays it, stops it, goes to any time, and draws how high it was.

## The pilot flies on from here.
signal taken_over
signal finished
## The air should be that of the time that is shown.
signal air_wanted

const SPEEDS: Array[float] = [0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0]
## Seconds that an arrow key jumps.
const JUMP := 10.0
## The air may be this far from the time that is shown, hours.
const STALE := 0.5
## Lift is compared over this time, seconds: the clock of a flight recorder and its place are not exact.
const COMPARED := 20.0

var flight: GliderFlight
## Hour of the start, UTC.
var began := 0.0
## Whether the flight comes from a flight recorder.
var recorded := false
var paused := false
var _speed := 2
var _heights: PackedFloat32Array
var _frame := PanelContainer.new()
var _play: Button
var _clock := Label.new()
var _rate: Button
var _curve := Control.new()
var _lift := Label.new()
var _air: Button
## Averages of the lift that was recorded and of that which is simulated.
var _lifts := Vector2.ZERO
var _seen := 0.0


func build(new_flight: GliderFlight, theme: Theme) -> void:
	flight = new_flight
	layer = 2
	_frame.theme = theme
	_frame.set_anchors_preset(Control.PRESET_BOTTOM_WIDE)
	_frame.grow_vertical = Control.GROW_DIRECTION_BEGIN
	add_child(_frame)
	var rows := Menu._rows(_frame, 10, 6)
	_lift.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	rows.add_child(_lift)
	var line := HBoxContainer.new()
	line.add_theme_constant_override("separation", 10)
	rows.add_child(line)
	_play = _button(line, "Pause", func() -> void: paused = not paused, 96)
	_rate = _button(line, "", faster, 64)
	_clock.custom_minimum_size.x = 170
	_clock.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	line.add_child(_clock)
	_curve.custom_minimum_size.y = 46
	_curve.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_curve.draw.connect(_draw_curve)
	_curve.gui_input.connect(_point)
	line.add_child(_curve)
	_air = _button(line, "Air of this time", func() -> void: air_wanted.emit(), 0)
	_button(line, "Fly on from here", func() -> void: taken_over.emit(), 0)
	visible = false


## Space and arrows must keep moving the flight, not the buttons.
func _button(parent: Control, words: String, action: Callable, width: float) -> Button:
	var button := Menu._button(parent, words, action)
	button.focus_mode = Control.FOCUS_NONE
	button.custom_minimum_size.x = width
	return button


## The flight has been read, and starts.
func open(hour: float, is_recorded: bool, heights: PackedFloat32Array) -> void:
	began = hour
	recorded = is_recorded
	_heights = heights
	paused = false
	_speed = SPEEDS.find(1.0)
	_lifts = Vector2.ZERO
	_seen = 0.0
	_lift.visible = recorded
	visible = true
	_curve.queue_redraw()


func close() -> void:
	visible = false


## Leaves this much room for something else at the bottom of the picture.
func above(room: float) -> void:
	_frame.offset_bottom = -room


## Room that it takes at the bottom of the picture.
func height() -> float:
	return _frame.size.y if visible else 0.0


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
	return true


func _write() -> void:
	_play.text = "Play" if paused else "Pause"
	var speed := SPEEDS[_speed]
	_rate.text = "× " + (Words.decimals("%.2f" % speed) if speed < 0.5 else Words.decimals("%.1f" % speed) if speed < 1.0 else "%d" % speed)
	var now := flight.replay_time()
	_clock.text = "%s   %s" % [_long(now), FlightsPage.clock(began + now / 3600.0)]
	var late := absf(began + now / 3600.0 - flight.air_hour())
	_air.visible = late > STALE and late < 24.0 - STALE
	_curve.queue_redraw()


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


func _draw_curve() -> void:
	var room := _curve.size
	_curve.draw_style_box(Menu._box(Color(1, 1, 1, 0.06), 4, 0), Rect2(Vector2.ZERO, room))
	if _heights.size() < 2:
		return
	var low := INF
	var high := -INF
	for h in _heights:
		low = minf(low, h)
		high = maxf(high, h)
	# A flight that stays level is a line, not a mountain.
	high = maxf(high, low + 200.0)
	var line := PackedVector2Array()
	var most := mini(_heights.size(), maxi(int(room.x), 2))
	for i in most:
		var part := float(i) / (most - 1)
		var h := _heights[int(part * (_heights.size() - 1))]
		line.append(Vector2(part * room.x, room.y - 3.0 - (h - low) / (high - low) * (room.y - 6.0)))
	var now := flight.replay_time() / maxf(flight.replay_length(), 1.0)
	var below := line.duplicate()
	below.append_array([Vector2(room.x, room.y), Vector2(0, room.y)])
	_curve.draw_colored_polygon(below, Color(1, 1, 1, 0.10))
	_curve.draw_polyline(line, Color(1, 1, 1, 0.75), 1.5, true)
	_curve.draw_line(Vector2(now * room.x, 0), Vector2(now * room.x, room.y), Menu.ACCENT, 2.5)


## Goes where the mouse clicks or pulls.
func _point(event: InputEvent) -> void:
	var held: bool = event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_LEFT
	if held or (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT):
		go_to(clampf(event.position.x / _curve.size.x, 0.0, 1.0) * flight.replay_length())
		_curve.accept_event()
