extends Camera3D
## Flies freely. Keys go by position, so ZQSD works on a French keyboard.

const SPEED_MIN := 2.0
const SPEED_MAX := 5000.0

var speed := 60.0
var controlled := true


func _unhandled_input(event: InputEvent) -> void:
	if not controlled:
		return
	if event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_LEFT: Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
			MOUSE_BUTTON_WHEEL_UP: speed = minf(speed * 1.25, SPEED_MAX)
			MOUSE_BUTTON_WHEEL_DOWN: speed = maxf(speed / 1.25, SPEED_MIN)
	elif event is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		rotation.y -= event.relative.x * 0.002
		rotation.x = clampf(rotation.x - event.relative.y * 0.002, -1.55, 1.55)
	elif event.is_action_pressed("ui_cancel"):
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE


func _process(delta: float) -> void:
	if not controlled:
		return
	var move := Vector3(
		_axis(KEY_A, KEY_D),
		_axis(KEY_Q, KEY_E),
		_axis(KEY_W, KEY_S))
	var boost := 5.0 if Input.is_physical_key_pressed(KEY_SHIFT) else 1.0
	global_position += global_basis * move.limit_length() * speed * boost * delta


func _axis(negative: Key, positive: Key) -> float:
	return float(Input.is_physical_key_pressed(positive)) - float(Input.is_physical_key_pressed(negative))
