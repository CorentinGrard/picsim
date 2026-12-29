class_name ComputerSetup
extends ColorRect
## The flight computer over the menu, without a flight, so that its own settings can be changed in peace. If a flight waits
## behind the menu, it is the one of that flight.

const BESIDE := 24.0

signal closed

var _computer: FlightComputer
var _glass: ComputerGlass
var _above := Look.line(14)
var _back: Button
## Whether it was started for this.
var _own := false


func _init(computer: FlightComputer, panel: InstrumentPanel, load: Dictionary, home: Array) -> void:
	_computer = computer
	color = Color(Look.QUESTION, 0.96)
	set_anchors_preset(Control.PRESET_FULL_RECT)
	if not computer.runs():
		_own = true
		computer.set_up(panel, load, Vector2(home[0], home[1]))
	var around := Look.around(int(BESIDE), int(BESIDE))
	around.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(around)
	var rows := Look.column(16)
	around.add_child(rows)
	rows.add_child(_above)
	var words := Look.column(0)
	words.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_above.add_child(words)
	words.add_child(Look.label("XCSoar", Look.HEADING))
	words.add_child(Look.soft_text("Touch its map twice for its menu. What you change there stays."))
	_back = Look.button(_above, "Done", close, "", true, "Esc")
	_back.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	# The keyboard has nowhere else to go.
	for side in 4:
		_back.set_focus_neighbor(side, NodePath("."))
	_back.focus_next = NodePath(".")
	_back.focus_previous = NodePath(".")
	_glass = ComputerGlass.new(computer)
	_glass.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	_glass.size_flags_vertical = Control.SIZE_EXPAND | Control.SIZE_SHRINK_CENTER
	rows.add_child(_glass)


func _ready() -> void:
	_back.grab_focus()
	_process(0.0)


func _process(_delta: float) -> void:
	if _own:
		_computer.look()
	# It can be left with its own menu too.
	if _computer.fitted.is_empty() or _own and _computer.has_ended():
		close()
		return
	var shape: Vector2 = FlightComputer.SCREENS[_computer.fitted.screen].size
	var room := size - Vector2.ONE * 2.0 * (BESIDE + ComputerGlass.CASE) - Vector2(0, _above.get_combined_minimum_size().y + 16.0)
	_glass.update(maxf(minf(room.y, room.x / shape.aspect()), 60.0))


func close() -> void:
	if is_queued_for_deletion():
		return
	_glass.let_go()
	if _own:
		_computer.stop()
	queue_free()
	closed.emit()
