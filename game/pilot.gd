class_name Pilot
extends Node
## Turns mouse, keyboard, joystick or a real cockpit into control positions.
##
## The mouse moves the stick, which stays where it is left. Arrow keys say where the wings and the nose
## should go, and hands.rs moves the stick to bring them there and keep them there. Controls assigned in the
## menu (rig.gd) are where they are; until some are, a joystick takes over as soon as it moves.
## Pedals coordinate turns by themselves unless the pilot has or uses some.
## Keys go by position, so A and D are Q and D on a French keyboard.

const MOUSE := 1.0 / 500.0
## Seconds between two settings of the flaps while a key is held.
const NOTCH := 0.35
const LOOK := 0.003
## Smallest move, in part of an axis, that shows somebody holds a joystick. Some keyboards and mice pose
## as joysticks, with an axis stuck to one side.
const JOYSTICK_MOVES := 0.25
## A mouse knocked by accident moves less than this in one frame, in pixels.
const KNOCK := 6.0
## Move of the real stick, in part of its travel, that takes it back from the arrow keys.
const TAKES := 0.12
## The stick moves the elevator 24.6 degrees, the trim 14 (see glider.rs).
const STICK_TO_TRIM := 24.6 / 14.0

## Who holds the stick.
enum Hold { ARROWS, MOUSE, JOYSTICK, RIG }

var rig: Rig
## Right, back.
var stick := Vector2.ZERO
var rudder := 0.0
var airbrakes := 0.0
var trim := 0.0
var automatic_pedals := true
## Speed of the mouse compared with the usual.
var mouse := 1.0
## Where the pilot looks: right, up.
var look := Vector2.ZERO
## A kept flight is shown: only looking around is left.
var watching := false
## The device of a joystick that nobody has assigned.
var _joystick := -1
## Arrow keys, until something else moves it: without a pilot, the air would soon tip the glider over.
var _hold := Hold.ARROWS
## Where the real stick was when the arrow keys took over.
var _left := Vector2.ZERO
## Pull that the trim has taken over from a real stick, until the hand has let go of it.
var _eased := 0.0
## Where each axis of each joystick was when it was first heard of.
var _rest := {}


## The glider, for what a key does once.
var _flight: GliderFlight
## Whether the pilot has taken the flaps from the automatic hand in this flight, and time to the next notch.
var _own_flaps := false
var _notch := 0.0


func reset(flight: GliderFlight) -> void:
	_flight = flight
	if _own_flaps:
		flight.automatic_flaps = true
		_own_flaps = false
	stick = Vector2.ZERO
	rudder = 0.0
	airbrakes = 0.0
	trim = flight.trim
	_eased = 0.0
	if rig.has_stick():
		_hold = Hold.RIG


## Whether the pedals move by themselves.
func coordinates() -> bool:
	return automatic_pedals and not rig.has("pedals")


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseMotion and Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT):
		look += Vector2(event.relative.x, -event.relative.y) * LOOK
		look = look.clamp(Vector2(-2.6, -1.2), Vector2(2.6, 1.4))
	elif watching:
		# Somebody else holds the controls.
		return
	elif event is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		if not rig.has_stick() and (_hold != Hold.ARROWS or event.relative.length() > KNOCK):
			stick = (stick + event.relative * MOUSE * mouse).clampf(-1, 1)
			_hold = Hold.MOUSE
	elif event is InputEventJoypadMotion and not rig.has_axes():
		var axis := Vector2i(event.device, event.axis)
		if absf(event.axis_value - _rest.get_or_add(axis, event.axis_value)) < JOYSTICK_MOVES:
			return
		# Another device, such as pedals with toe brakes, must not take the stick from the first.
		if event.axis <= JOY_AXIS_LEFT_Y and (_hold != Hold.JOYSTICK or event.device == _joystick):
			_joystick = event.device
			_hold = Hold.JOYSTICK
		elif event.axis == JOY_AXIS_RIGHT_X and event.device == _joystick:
			automatic_pedals = false
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_G and _flight:
		if _flight.wheel_folds():
			_flight.wheel_up = not _flight.wheel_up
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_R and _flight:
		_flight.automatic_flaps = true
		_own_flaps = false
	elif event is InputEventKey and event.pressed and not event.echo and event.physical_keycode == KEY_T and _hold != Hold.ARROWS and not rig.is_heard("trim"):
		# Like the trim release on the stick: keeps the current speed, then the stick can be let go.
		var before := trim
		trim = clampf(trim + stick.y * STICK_TO_TRIM, -1, 1)
		if _hold == Hold.MOUSE:
			stick.y = 0.0
		else:
			_eased += (trim - before) / STICK_TO_TRIM


func move(flight: GliderFlight, delta: float) -> void:
	var arrows := Vector2(_axis(KEY_LEFT, KEY_RIGHT), _axis(KEY_UP, KEY_DOWN))
	_choose_hold(arrows)
	match _hold:
		Hold.RIG: stick = _ease(rig.stick())
		Hold.JOYSTICK: stick = _ease(Vector2(_dead(Input.get_joy_axis(_joystick, JOY_AXIS_LEFT_X)), _dead(Input.get_joy_axis(_joystick, JOY_AXIS_LEFT_Y))))
	if _hold == Hold.ARROWS:
		stick = flight.hands(arrows, delta)
	else:
		flight.let_go()
	var pedals := _axis(KEY_A, KEY_D)
	if pedals == 0.0 and rig.has("pedals"):
		# Real feet are as fast as they are.
		rudder = rig.read("pedals")
	else:
		if pedals == 0.0 and _hold == Hold.JOYSTICK:
			pedals = _dead(Input.get_joy_axis(_joystick, JOY_AXIS_RIGHT_X))
		if pedals == 0.0 and coordinates():
			pedals = flight.feet(stick.x)
		rudder = move_toward(rudder, pedals, 3.0 * delta)
	airbrakes = rig.read("airbrakes") if rig.is_heard("airbrakes") else clampf(airbrakes + _axis(KEY_W, KEY_S) * delta, 0, 1)
	if rig.is_heard("trim"):
		trim = rig.read("trim")
	if rig.is_heard("flaps"):
		_follow_flap_lever(flight)
	else:
		_move_flaps(flight, delta)
	_look_back(delta)

	flight.aileron = stick.x
	flight.elevator = stick.y
	flight.rudder = rudder
	flight.airbrakes = airbrakes
	flight.trim = trim


func _look_back(delta: float) -> void:
	if not Input.is_mouse_button_pressed(MOUSE_BUTTON_RIGHT):
		look = look.lerp(Vector2.ZERO, 1.0 - exp(-6.0 * delta))


## Shows what the controls do in a kept flight.
func watch(flight: GliderFlight, delta: float) -> void:
	stick = Vector2(flight.aileron, flight.elevator)
	rudder = flight.rudder
	airbrakes = flight.airbrakes
	trim = flight.trim
	_look_back(delta)


func _choose_hold(arrows: Vector2) -> void:
	if arrows != Vector2.ZERO:
		_hold = Hold.ARROWS
		_left = rig.stick()
		_eased = 0.0
	elif rig.has_stick():
		if _hold != Hold.RIG and rig.stick().distance_to(_left) > TAKES:
			_hold = Hold.RIG
	elif _hold == Hold.RIG or (_hold == Hold.JOYSTICK and not rig.is_plugged(_joystick)):
		# Unplugged in flight.
		_hold = Hold.ARROWS


## Leaves out what the trim now does, which gets less as the hand lets go.
func _ease(held: Vector2) -> Vector2:
	_eased = clampf(_eased, minf(held.y, 0.0), maxf(held.y, 0.0))
	return held - Vector2(0, _eased)


## The lever stays in a notch until it is clearly in the next.
func _follow_flap_lever(flight: GliderFlight) -> void:
	var choices := flight.flap_settings()
	if choices.is_empty():
		return
	_own_flaps = _own_flaps or flight.automatic_flaps
	flight.automatic_flaps = false
	var lever := rig.read("flaps") * (choices.size() - 1)
	if absf(lever - _nearest(choices, flight.flaps)) > 0.6:
		flight.flaps = choices[roundi(lever)]


static func _nearest(choices: PackedFloat64Array, flaps: float) -> int:
	var now := 0
	for i in choices.size():
		if absf(choices[i] - flaps) < absf(choices[now] - flaps):
			now = i
	return now


## One setting at a time.
func _move_flaps(flight: GliderFlight, delta: float) -> void:
	var way := _axis(KEY_Q, KEY_E)
	_notch = maxf(_notch - delta, 0.0) if way != 0.0 else 0.0
	var choices := flight.flap_settings()
	if way == 0.0 or _notch > 0.0 or choices.is_empty():
		return
	_notch = NOTCH
	_own_flaps = _own_flaps or flight.automatic_flaps
	flight.automatic_flaps = false
	flight.flaps = choices[clampi(_nearest(choices, flight.flaps) + int(way), 0, choices.size() - 1)]


static func _axis(negative: Key, positive: Key) -> float:
	return float(Input.is_physical_key_pressed(positive)) - float(Input.is_physical_key_pressed(negative))


static func _dead(value: float) -> float:
	return signf(value) * maxf(absf(value) - 0.04, 0.0) / 0.96
