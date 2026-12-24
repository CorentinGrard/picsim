class_name Pilot
extends Node
## Turns mouse, keyboard or joystick into control positions.
##
## The mouse moves the stick, which stays where it is left. Arrow keys move it too, and it
## returns to the middle when they are released. A joystick takes over as soon as it moves.
## Without pedals, turns would slip a lot, so the pilot's feet move by themselves in the air. They
## follow the yaw string, as a trained pilot does; the flight itself is the same.
## Keys go by position, so A and D are Q and D on a French keyboard.

const MOUSE := 1.0 / 500.0
const LOOK := 0.003
## The stick moves the elevator 24.6 degrees, the trim 14 (see glider.rs).
const STICK_TO_TRIM := 24.6 / 14.0
## How far and how fast arrow keys move the stick, right and back. A short press back must stay gentle.
const ARROWS := Vector2(0.8, 1.0)
const ARROW_SPEED := Vector2(1.5, 0.7)
## Automatic pedals: part of the aileron at 100 km/h, and for each degree of slip. Ailerons pull the
## nose the wrong way in proportion to lift coefficient, so less is needed when flying faster.
const FEET_AILERON := 0.55
const FEET_SLIP := 0.05

## Right, back.
var stick := Vector2.ZERO
var rudder := 0.0
var airbrakes := 0.0
var trim := 0.0
var automatic_pedals := true
## Where the pilot looks: right, up.
var look := Vector2.ZERO
var _joystick := -1
var _arrows := false


func reset(flight: GliderFlight) -> void:
	stick = Vector2.ZERO
	rudder = 0.0
	airbrakes = 0.0
	trim = flight.trim


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		if Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT):
			look += Vector2(event.relative.x, -event.relative.y) * LOOK
			look = look.clamp(Vector2(-2.6, -1.2), Vector2(2.6, 1.4))
		else:
			stick = (stick + event.relative * MOUSE).clampf(-1, 1)
			_joystick = -1
	elif event is InputEventJoypadMotion and event.axis <= JOY_AXIS_LEFT_Y and absf(event.axis_value) > 0.1:
		_joystick = event.device
	elif event is InputEventJoypadMotion and event.axis == JOY_AXIS_RIGHT_X and absf(event.axis_value) > 0.3:
		automatic_pedals = false
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_P:
		automatic_pedals = not automatic_pedals
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_T:
		# Like the trim release on the stick: keeps the current speed, then the stick can be let go.
		trim = clampf(trim + stick.y * STICK_TO_TRIM, -1, 1)
		stick.y = 0.0


func move(flight: GliderFlight, delta: float) -> void:
	var arrows := Vector2(_axis(KEY_LEFT, KEY_RIGHT), _axis(KEY_UP, KEY_DOWN))
	if _joystick >= 0:
		stick = Vector2(_dead(Input.get_joy_axis(_joystick, JOY_AXIS_LEFT_X)), _dead(Input.get_joy_axis(_joystick, JOY_AXIS_LEFT_Y)))
	elif arrows != Vector2.ZERO:
		_arrows = true
		stick.x = move_toward(stick.x, arrows.x * ARROWS.x, (ARROW_SPEED.x if arrows.x != 0.0 else 2.5) * delta)
		stick.y = move_toward(stick.y, arrows.y * ARROWS.y, (ARROW_SPEED.y if arrows.y != 0.0 else 2.5) * delta)
	elif _arrows:
		stick = stick.move_toward(Vector2.ZERO, 2.5 * delta)
		_arrows = stick != Vector2.ZERO
	var pedals := _axis(KEY_A, KEY_D)
	if pedals == 0.0 and _joystick >= 0:
		pedals = _dead(Input.get_joy_axis(_joystick, JOY_AXIS_RIGHT_X))
	if pedals == 0.0 and automatic_pedals:
		pedals = _feet(flight.readings())
	rudder = move_toward(rudder, pedals, 3.0 * delta)
	airbrakes = clampf(airbrakes + _axis(KEY_W, KEY_S) * delta, 0, 1)
	if not Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT):
		look = look.lerp(Vector2.ZERO, 1.0 - exp(-6.0 * delta))

	flight.aileron = stick.x
	flight.elevator = stick.y
	flight.rudder = rudder
	flight.airbrakes = airbrakes
	flight.trim = trim


## On the ground, keeping straight is the pilot's work.
func _feet(readings: Dictionary) -> float:
	if readings.wheels > 0.0:
		return 0.0
	var slower := 100.0 / maxf(readings.airspeed, 60.0)
	return clampf(FEET_AILERON * slower * slower * stick.x + FEET_SLIP * readings.sideslip, -1, 1)


static func _axis(negative: Key, positive: Key) -> float:
	return float(Input.is_physical_key_pressed(positive)) - float(Input.is_physical_key_pressed(negative))


static func _dead(value: float) -> float:
	return signf(value) * maxf(absf(value) - 0.04, 0.0) / 0.96
