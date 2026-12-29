class_name Rig
extends Node
## The real stick, pedals, levers and buttons plugged into the computer, as the player has assigned them.
##
## Each control remembers its device, its axis and both ends of its travel. So they may come from several
## devices, be wired either way round, use a small part of a sensor's range, and be plugged in any order.
##
## An axis says nothing until it first moves, and Godot then calls it 0, which would be half open for a lever.
## So a control that has not been heard yet counts as being at rest.

## The devices or what they do have changed.
signal changed

## What can be moved. `most` is 1 and `least` is -1, or 0 for those that are `lever`. `centred` ones rest in between.
const AXES := {
	roll = {name = "Stick, left and right", most = "Stick fully to the right", least = "Stick fully to the left", centred = true},
	pitch = {name = "Stick, forward and back", most = "Stick fully back", least = "Stick fully forward", centred = true},
	pedals = {name = "Pedals", most = "Right pedal fully forward", least = "Left pedal fully forward", centred = true},
	airbrakes = {name = "Airbrakes", most = "Airbrakes fully open, up to the wheel brake", least = "Airbrakes closed and locked", lever = true},
	trim = {name = "Trim lever", most = "Trim fully back, nose up", least = "Trim fully forward, nose down"},
	flaps = {name = "Flap lever", most = "Flaps fully down, as for landing", least = "Flaps fully up, as for flying fast", lever = true},
}
## Those that most cockpits have, for setting them all up at once.
const USUAL: Array[String] = ["roll", "pitch", "pedals", "airbrakes"]
## Buttons do what a key does.
## What the first two buttons of any device do in the menu, where its hat or cross goes from one thing to the next.
const IN_MENU := {JOY_BUTTON_A: KEY_ENTER, JOY_BUTTON_B: KEY_ESCAPE}
const BUTTONS := {
	launch = {name = "Ready for the launch, then let the cable go", key = KEY_L},
	trim_now = {name = "Trim for this speed", key = KEY_T},
	wheel = {name = "Wheel up or down", key = KEY_G},
	flaps_up = {name = "Flaps up", key = KEY_Q},
	flaps_down = {name = "Flaps down", key = KEY_E},
	closer = {name = "Closer to the instruments", key = KEY_X},
	vario = {name = "Variometer sound", key = KEY_M},
	outside = {name = "Outside view", key = KEY_C},
	wind = {name = "Show the wind", key = KEY_V},
	computer = {name = "Flight computer larger", key = KEY_N},
	computer_in = {name = "Flight computer: closer", key = KEY_I},
	computer_out = {name = "Flight computer: farther", key = KEY_O},
	computer_page = {name = "Flight computer: next page", key = KEY_K},
	computer_up = {name = "Flight computer: MacCready up", key = KEY_U},
	computer_down = {name = "Flight computer: MacCready down", key = KEY_J},
	pause = {name = "Pause", key = KEY_SPACE},
	centre = {name = "Look straight ahead (headset)", key = KEY_HOME},
	again = {name = "Same flight again", key = KEY_ENTER},
	menu = {name = "Menu", key = KEY_ESCAPE},
}
## Part of the travel left unused at each end, so that a trembling sensor still reaches both.
const SPARE := 0.02

var settings: Settings
## Asks for one movement after another. Null when nothing is being assigned.
var guide: RigGuide
## Whether the glider is being flown, rather than a page of the menu read.
var playing := false
## Controls that were plugged in and no longer are.
var unplugged := {}
## Lists the devices, each with its `id`, `name`, `guid`, and `serial` if it has one. Tests replace it.
var list: Callable = _connected
## What each control is given to: `device`, `name`, then `axis`, `least`, `middle`, `most`, or `button`.
var _given := {}
## Number that Godot gives to each device, by the name that stays from one day to the next.
var _numbers := {}
var _plugged := []
## Last value of each axis heard, by device and axis.
var _heard := {}
## Keys held by buttons, by device and button.
var _held := {}


func _ready() -> void:
	# Otherwise moving the stick or a lever would also move through the menu.
	for action in InputMap.get_actions():
		if action.begins_with("ui_"):
			for event in InputMap.action_get_events(action):
				if event is InputEventJoypadMotion:
					InputMap.action_erase_event(action, event)
	Input.joy_connection_changed.connect(_connection_changed)


func use(new_settings: Settings) -> void:
	settings = new_settings
	_given = _sound(settings.value("rig").duplicate(true))
	look_for_devices()


## The assignments that make sense: the settings may be damaged, or come from another version.
static func _sound(kept: Dictionary) -> Dictionary:
	for control: Variant in kept.keys():
		var given: Variant = kept[control]
		var numbers := ["axis", "least", "middle", "most"] if AXES.has(control) else ["button"]
		var known: bool = (AXES.has(control) or BUTTONS.has(control)) and given is Dictionary and given.get("device") is String and given.get("name") is String
		if not known or not numbers.all(func(key: String) -> bool: return Settings.is_number(given.get(key))) or AXES.has(control) and given.least == given.most:
			kept.erase(control)
	return kept


## Whether this control is assigned to something that is plugged in.
func has(control: String) -> bool:
	return _given.has(control) and _numbers.has(_given[control].device)


func has_stick() -> bool:
	return has("roll") and has("pitch")


## Whether any of the axes is in use.
func has_axes() -> bool:
	return AXES.keys().any(has)


func is_plugged(device: int) -> bool:
	return _plugged.has(device)


func is_assigned(control: String) -> bool:
	return _given.has(control)


## Whether it has moved since it was plugged in. Until then nobody knows where it is.
func is_heard(control: String) -> bool:
	return has(control) and _heard.has(_axis_of(control))


## Where a control is: from -1 to 1, or from 0 to 1 for a lever.
func read(control: String) -> float:
	if not is_heard(control):
		return 0.0
	return place(_heard[_axis_of(control)], _given[control], AXES[control], settings.value("slack"))


## Right, back.
func stick() -> Vector2:
	return Vector2(read("roll"), read("pitch"))


func is_pressed(control: String) -> bool:
	return has(control) and Input.is_joy_button_pressed(_numbers[_given[control].device], _given[control].button)


## Turns what a sensor says into the place of the control.
static func place(raw: float, given: Dictionary, kind: Dictionary, slack: float) -> float:
	if not kind.has("centred"):
		var part := clampf(((raw - given.least) / (given.most - given.least) - SPARE) / (1.0 - 2.0 * SPARE), 0.0, 1.0)
		return part if kind.has("lever") else 2.0 * part - 1.0
	var forward: bool = (raw - given.middle) * (given.most - given.middle) >= 0.0
	var end: float = given.most if forward else given.least
	var away: float = (raw - given.middle) / (end - given.middle) / (1.0 - SPARE)
	return (1.0 if forward else -1.0) * clampf((away - slack) / (1.0 - slack), 0.0, 1.0)


## Words for the player: which device and which part of it, or nothing.
func describe(control: String) -> String:
	if not _given.has(control):
		return ""
	var given: Dictionary = _given[control]
	if not has(control):
		return Words.say("Not plugged in: %s", given.name)
	return Words.say("%s, axis %d", [given.name, given.axis + 1]) if given.has("axis") else Words.say("%s, button %d", [given.name, given.button + 1])


func device_names() -> Array:
	return list.call().map(func(d: Dictionary) -> String: return d.name)


# --- Assigning ------------------------------------------------------------------------------------------

## Starts asking for these controls: axes, or a single button.
func ask(controls: Array[String]) -> void:
	guide = RigGuide.new(controls, _heard)
	changed.emit()


func stop_asking() -> void:
	if guide:
		guide = null
		changed.emit()


func clear(control: String) -> void:
	_given.erase(control)
	unplugged.erase(control)
	_store()


func reverse(control: String) -> void:
	var given: Dictionary = _given[control]
	var least: float = given.least
	given.least = given.most
	given.most = least
	_store()


func _give(control: String, device: int, what: Dictionary) -> void:
	var known: Array = list.call().filter(func(d: Dictionary) -> bool: return d.id == device)
	if known.is_empty():
		return
	var known_name: Variant = _numbers.find_key(device)
	what.device = known_name if known_name != null else _name(known[0])
	what.name = known[0].name
	# One sensor cannot do two things.
	for other: String in _given.keys():
		var given: Dictionary = _given[other]
		if given.device == what.device and given.get("axis", -1) == what.get("axis", -1) and given.get("button", -1) == what.get("button", -1):
			_given.erase(other)
	_given[control] = what


func _store() -> void:
	settings.store("rig", _given.duplicate(true))
	changed.emit()


func _process(delta: float) -> void:
	if guide == null:
		return
	guide.update(delta)
	if not guide.done():
		return
	for control: String in guide.found:
		var found: Dictionary = guide.found[control]
		_give(control, found.sensor.x, {axis = found.sensor.y, least = found.least, middle = found.middle, most = found.most})
	guide = null
	_store()


# --- Devices --------------------------------------------------------------------------------------------

func _connected() -> Array:
	return Input.get_connected_joypads().map(func(id: int) -> Dictionary:
		return {id = id, name = Input.get_joy_name(id), guid = Input.get_joy_guid(id), serial = Input.get_joy_info(id).get("serial_number", "")})


## Names each device after its model and serial number, and its rank among equal ones: cheap boards all have
## the same serial number, or none.
##
## Two equal boards cannot be told apart when only one is there. Rather than take the airbrakes for the
## stick, a board then stays unknown until the other is plugged in, or until the player assigns it again.
func look_for_devices() -> void:
	var before := _numbers
	_numbers = {}
	var devices: Array = list.call()
	_plugged = devices.map(func(d: Dictionary) -> int: return d.id)
	# Those that stayed plugged in keep their name.
	for device: Dictionary in devices:
		var known: Variant = before.find_key(device.id)
		if known != null and known.begins_with(_kind(device)):
			_numbers[known] = device.id
	for device: Dictionary in devices:
		if not _numbers.values().has(device.id) and _all_there(_kind(device), devices):
			_name(device)
	for sensor: Vector2i in _heard.keys():
		if not is_plugged(sensor.x):
			_heard.erase(sensor)
	for control: String in _given:
		if has(control):
			unplugged.erase(control)
		elif before.has(_given[control].device):
			unplugged[control] = true
	changed.emit()


static func _kind(device: Dictionary) -> String:
	return "%s %s #" % [device.guid, device.get("serial", "")]


func _name(device: Dictionary) -> String:
	var rank := 0
	while _numbers.has(_kind(device) + str(rank)):
		rank += 1
	_numbers[_kind(device) + str(rank)] = device.id
	return _kind(device) + str(rank)


## Whether as many boards of this kind are plugged in as the player had assigned.
func _all_there(kind: String, devices: Array) -> bool:
	var needed := 0
	for control: String in _given:
		var name_then: String = _given[control].device
		if name_then.begins_with(kind):
			needed = maxi(needed, int(name_then.trim_prefix(kind)) + 1)
	return devices.filter(func(d: Dictionary) -> bool: return _kind(d) == kind).size() >= needed


func _connection_changed(device: int, connected: bool) -> void:
	if not connected:
		for sensor: Vector2i in _heard.keys():
			if sensor.x == device:
				_heard.erase(sensor)
		for button: Vector2i in _held.keys():
			if button.x == device:
				_press_key(_held[button], false)
				_held.erase(button)
	look_for_devices()


func _axis_of(control: String) -> Vector2i:
	return Vector2i(_numbers[_given[control].device], _given[control].axis)


func _input(event: InputEvent) -> void:
	if event is InputEventJoypadMotion:
		var sensor := Vector2i(event.device, event.axis)
		_heard[sensor] = event.axis_value
		if guide:
			guide.hear(sensor, event.axis_value)
	elif event is InputEventJoypadButton:
		if guide:
			if event.pressed and BUTTONS.has(guide.control()):
				_give(guide.control(), event.device, {button = event.button_index})
				guide = null
				_store()
			get_viewport().set_input_as_handled()
		else:
			_use_button(event)


func _use_button(event: InputEventJoypadButton) -> void:
	var button := Vector2i(event.device, event.button_index)
	if not event.pressed:
		if _held.has(button):
			_press_key(_held[button], false)
			_held.erase(button)
			get_viewport().set_input_as_handled()
		return
	for control: String in BUTTONS:
		if not has(control) or _numbers[_given[control].device] != button.x or _given[control].button != button.y:
			continue
		# In the menu, buttons choose, except the one that closes it.
		if playing or control == "menu":
			_hold_key(button, BUTTONS[control].key)
			return
	if not playing and IN_MENU.has(event.button_index):
		_hold_key(button, IN_MENU[event.button_index])


## Until the button is let go.
func _hold_key(button: Vector2i, key: Key) -> void:
	_held[button] = key
	_press_key(key, true)
	get_viewport().set_input_as_handled()


static func _press_key(key: Key, pressed: bool) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = key
	event.keycode = key
	event.pressed = pressed
	Input.parse_input_event(event)
