extends SceneTree
## Assigns and flies the controls of a cockpit made of awkward devices. Needs no display:
##
##   godot --headless --path game -s tests/controls.gd

const DT := 1.0 / 60.0
## Two boards with the same serial number, one for the stick and one for the airbrakes, and pedals with toe brakes.
const DEVICES := [
	{id = 0, name = "Board", guid = "b", serial = "0001"},
	{id = 1, name = "Pedals", guid = "p", serial = ""},
	{id = 2, name = "Board", guid = "b", serial = "0001"},
]
## Per control: device and axis, then what the sensor says at one end, in the middle and at the other.
const SENSORS := {
	roll = [0, 0, 0.55, 0.10, -0.40],
	pitch = [0, 1, -0.9, 0.0, 0.8],
	left_toe = [1, 0, -1.0, -1.0, 1.0],
	right_toe = [1, 1, -1.0, -1.0, 1.0],
	pedals = [1, 2, -0.6, -0.05, 0.5],
	airbrakes = [2, 0, 0.9, 0.1, -0.7],
}

var rig := Rig.new()
var path := OS.get_temp_dir().path_join("picsim-test-%d.cfg" % OS.get_process_id())
var plugged := DEVICES.duplicate()
## Where each control is, from -1 to 1, and where the hand takes it.
var at := {roll = 0.0, pitch = 0.0, left_toe = -1.0, right_toe = -1.0, pedals = 0.0, airbrakes = -1.0}
var said := {}
var chance := RandomNumberGenerator.new()
var failures := 0


func _initialize() -> void:
	run()


func run() -> void:
	await process_frame
	chance.seed = 1
	rig.list = func() -> Array: return plugged
	root.add_child(rig)
	rig.set_process(false)
	rig.use(Settings.new(path))
	_test_guide()
	_test_places()
	_test_kept()
	_test_buttons()
	_test_pilot()
	_test_unassigned()
	DirAccess.remove_absolute(path)
	print("controls: %s" % ("ok" if failures == 0 else "%d FAILED" % failures))
	quit(mini(failures, 1))


func check(right: bool, what: String) -> void:
	if not right:
		failures += 1
		printerr("FAILED: ", what)


func near(a: float, b: float, what: String, within := 0.05) -> void:
	check(absf(a - b) <= within, "%s: %.3f instead of %.3f" % [what, a, b])


## Says what a sensor measures, trembling a little. Like SDL, it keeps quiet until the first real move, and
## then says first where it was.
func speak(control: String) -> void:
	var s: Array = SENSORS[control]
	if not plugged.any(func(d: Dictionary) -> bool: return d.id == s[0]):
		return
	var exact := func(place: float) -> float: return lerpf(s[3], s[4] if place > 0.0 else s[2], absf(place))
	var value: float = exact.call(at[control])
	if not said.has(control):
		said[control] = [value, false]
	if not said[control][1]:
		if absf(value - said[control][0]) < 1.0 / 80.0:
			return
		said[control][1] = true
		hear(s[0], s[1], said[control][0])
	hear(s[0], s[1], value + chance.randf_range(-0.012, 0.012))


func hear(device: int, axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.device = device
	event.axis = axis as JoyAxis
	event.axis_value = clampf(value, -1.0, 1.0)
	rig._input(event)


## Moves controls to these places in `seconds`, then waits.
func move(to: Dictionary, seconds := 0.7, wait := 0.0) -> void:
	var from := at.duplicate()
	var frames := int(seconds / DT)
	for i in frames + int(wait / DT):
		for control: String in to:
			at[control] = lerpf(from[control], to[control], minf((i + 1.0) / frames, 1.0))
		for control: String in SENSORS:
			speak(control)
		rig._process(DT)


## Moves as asked and holds it there until something else is asked.
func obey(to: Dictionary) -> void:
	var asked := rig.guide.words()
	move(to)
	for i in 60 * 5:
		if rig.guide == null or rig.guide.words() != asked:
			return
		move({}, DT)
	check(false, "still asks: " + asked)


func _test_guide() -> void:
	rig.ask(Rig.USUAL)
	check(rig.guide.progress() == [1, 10], "ten steps")
	move({}, 3.0)
	# Nobody moves one axis alone, and hands pause on the way back.
	check(rig.guide.words() == Rig.AXES.roll.most, "asks for the stick first")
	obey({roll = 1.0, pitch = 0.15})
	move({roll = 0.0, pitch = 0.0}, 0.5, 2.0)
	check(rig.guide.words() == Rig.AXES.roll.least, "a pause in the middle is not the other end")
	obey({roll = -1.0, pitch = -0.1})
	obey({pitch = 1.0, roll = 0.1})
	obey({pitch = -1.0, roll = 0.0})
	# The foot also presses the toe brake, which moves twice as far.
	obey({pitch = 0.0, pedals = 1.0, right_toe = 0.9})
	obey({pedals = -1.0, right_toe = -1.0, left_toe = 0.8})
	obey({pedals = 0.0, left_toe = -1.0, airbrakes = 1.0})
	obey({airbrakes = -1.0})
	move({}, 2.0)
	check(rig.guide == null, "finishes by itself")
	check(rig._given.keys().size() == 4, "four controls assigned")
	for control in Rig.USUAL:
		check(rig._given[control].axis == SENSORS[control][1], control + " is on the right axis")
		check(rig._numbers[rig._given[control].device] == SENSORS[control][0], control + " is on the right device")


func _test_places() -> void:
	for place: float in [-1.0, -0.5, 0.0, 0.5, 1.0]:
		move({roll = place, pitch = -place, pedals = place, airbrakes = place}, 0.2, 0.1)
		near(rig.read("roll"), place, "roll", 0.08)
		near(rig.read("pitch"), -place, "pitch", 0.08)
		near(rig.read("pedals"), place, "pedals", 0.08)
		near(rig.read("airbrakes"), (place + 1.0) / 2.0, "airbrakes", 0.05)
	# Trembling must not keep a control from its ends or its middle.
	move({roll = 1.0, airbrakes = -1.0, pedals = 0.0}, 0.3)
	for i in 100:
		move({}, DT)
		check(rig.read("roll") > 0.98 and rig.read("airbrakes") < 0.01 and absf(rig.read("pedals")) < 0.02, "steady at its ends")
	rig.reverse("roll")
	near(rig.read("roll"), -1.0, "reversed")
	rig.reverse("roll")
	move({roll = 0.0, pitch = 0.0}, 0.3)


## The next day: other numbers, other order, and an airbrake lever nobody has touched yet.
func _test_kept() -> void:
	var other := Rig.new()
	other.list = func() -> Array: return [DEVICES[1].merged({id = 0}, true), DEVICES[0].merged({id = 3}, true), DEVICES[2].merged({id = 4}, true)]
	root.add_child(other)
	other.use(Settings.new(path))
	check(other.has_stick() and other.has("pedals") and other.has("airbrakes"), "found again after a restart")
	check(other._numbers[other._given.airbrakes.device] == 4 and other._numbers[other._given.roll.device] == 3, "equal boards keep their order")
	check(not other.is_heard("airbrakes") and other.read("airbrakes") == 0.0, "a silent lever is closed")
	# Switched on with only one of two equal boards: nobody can tell which.
	other.free()
	other = Rig.new()
	other.list = func() -> Array: return [DEVICES[2].merged({id = 0}, true), DEVICES[1]]
	root.add_child(other)
	other.use(Settings.new(path))
	check(not other.has_stick() and not other.has("airbrakes") and other.has("pedals"), "a lone board is not guessed at")
	other.free()


func _test_buttons() -> void:
	var press := func(device: int, button: int, pressed: bool) -> void:
		var event := InputEventJoypadButton.new()
		event.device = device
		event.button_index = button as JoyButton
		event.pressed = pressed
		rig._input(event)
		Input.flush_buffered_events()
	rig.ask(["trim_now"] as Array[String])
	press.call(0, 3, true)
	press.call(0, 3, false)
	check(rig.guide == null and rig.has("trim_now"), "a button is assigned by pressing it")
	press.call(0, 3, true)
	check(not Input.is_physical_key_pressed(KEY_T), "does nothing in the menu")
	press.call(0, 3, false)
	for one: Array in [[0, KEY_ENTER, "chooses"], [1, KEY_ESCAPE, "goes back"]]:
		press.call(0, one[0], true)
		check(Input.is_physical_key_pressed(one[1]), "a button %s in the menu" % one[2])
		press.call(0, one[0], false)
		check(not Input.is_physical_key_pressed(one[1]), "and is let go")
	rig.playing = true
	press.call(0, 3, true)
	check(Input.is_physical_key_pressed(KEY_T), "does what the key does")
	rig.playing = false
	press.call(0, 3, false)
	check(not Input.is_physical_key_pressed(KEY_T), "lets go even if the menu has opened meanwhile")
	rig.ask(["pause"] as Array[String])
	press.call(0, 3, true)
	press.call(0, 3, false)
	check(rig.has("pause") and not rig.is_assigned("trim_now"), "a button does one thing")


func _test_pilot() -> void:
	var flight := GliderFlight.new()
	flight.choose("twin3", 170.0, 0.0)
	flight.start(43.8, 3.78, 1500.0, 0.0, flight.usual_speed())
	var pilot := Pilot.new()
	pilot.rig = rig
	root.add_child(pilot)
	pilot.reset(flight)
	var fly := func(to: Dictionary, seconds: float) -> void:
		var from := at.duplicate()
		for i in int(seconds / DT):
			for control: String in to:
				at[control] = lerpf(from[control], to[control], minf((i + 1.0) / (0.3 / DT), 1.0))
			move({}, DT)
			pilot.move(flight, DT)
			flight.advance(DT)
	var key := func(code: Key, pressed: bool) -> void:
		Rig._press_key(code, pressed)
		Input.flush_buffered_events()
	fly.call({}, 0.5)
	near(pilot.stick.length(), 0.0, "the stick rests in the middle", 0.03)
	check(not pilot.coordinates(), "real pedals are not moved by themselves")
	fly.call({pitch = 0.4, roll = 0.3, pedals = 0.5, airbrakes = 0.0}, 0.5)
	near(pilot.stick.y, 0.4, "stick back", 0.08)
	near(pilot.stick.x, 0.3, "stick to the right", 0.08)
	near(pilot.rudder, 0.5, "pedals", 0.08)
	near(pilot.airbrakes, 0.5, "airbrakes half open")
	# Trimmed while pulling: nothing changes at once, nor when the hand lets go.
	fly.call({pitch = 0.3, roll = 0.0, pedals = 0.0, airbrakes = -1.0}, 0.5)
	var t := InputEventKey.new()
	t.physical_keycode = KEY_T
	t.pressed = true
	var pull := func() -> float: return pilot.stick.y * Pilot.STICK_TO_TRIM + pilot.trim
	var before: float = pull.call()
	pilot._unhandled_input(t)
	fly.call({}, 0.1)
	near(pull.call(), before, "trimming does not kick", 0.06)
	fly.call({pitch = 0.0}, 0.6)
	near(pull.call(), before, "the trim holds what the hand held", 0.06)
	# Arrow keys take over, and give back.
	key.call(KEY_RIGHT, true)
	fly.call({}, 0.5)
	check(pilot._hold == Pilot.Hold.ARROWS, "arrow keys take over")
	key.call(KEY_RIGHT, false)
	fly.call({}, 0.5)
	check(pilot._hold == Pilot.Hold.ARROWS, "and keep the stick while nobody touches it")
	fly.call({roll = 0.4}, 0.5)
	check(pilot._hold == Pilot.Hold.RIG, "until it moves")
	# Its cable comes out.
	plugged = [DEVICES[1], DEVICES[2]]
	rig._connection_changed(0, false)
	fly.call({}, 0.5)
	check(not rig.has_stick() and rig._numbers[rig._given.airbrakes.device] == 2, "the airbrakes do not become the stick")
	fly.call({airbrakes = 1.0}, 0.5)
	near(pilot.airbrakes, 1.0, "airbrakes without the other board")
	check(pilot._hold == Pilot.Hold.ARROWS and not rig.unplugged.is_empty(), "the glider flies on without its stick")
	plugged = DEVICES.duplicate()
	rig.look_for_devices()
	check(rig.has_stick() and rig.unplugged.is_empty(), "plugged in again")
	pilot.free()


## A joystick that nobody set up works by its usual axes, and pedals do not take its place.
func _test_unassigned() -> void:
	var fresh := Rig.new()
	fresh.list = func() -> Array: return DEVICES
	root.add_child(fresh)
	fresh.use(Settings.new(path + ".none"))
	var pilot := Pilot.new()
	pilot.rig = fresh
	root.add_child(pilot)
	var flight := GliderFlight.new()
	flight.choose("twin3", 170.0, 0.0)
	flight.start(43.8, 3.78, 1500.0, 0.0, flight.usual_speed())
	pilot.reset(flight)
	check(pilot._hold == Pilot.Hold.ARROWS and pilot.coordinates(), "without anything, the keyboard flies")
	var push := func(device: int, axis: JoyAxis, value: float) -> void:
		for v: float in [0.0, value]:
			var event := InputEventJoypadMotion.new()
			event.device = device
			event.axis = axis
			event.axis_value = v
			Input.parse_input_event(event)
			Input.flush_buffered_events()
			pilot._unhandled_input(event)
		pilot.move(flight, DT)
	push.call(1, JOY_AXIS_LEFT_X, 0.1)
	check(pilot._hold == Pilot.Hold.ARROWS, "a trembling axis is not a hand")
	push.call(0, JOY_AXIS_LEFT_X, 0.6)
	check(pilot._hold == Pilot.Hold.JOYSTICK and pilot.stick.x > 0.5, "a joystick takes over by moving")
	push.call(1, JOY_AXIS_LEFT_X, -1.0)
	check(pilot.stick.x > 0.5, "toe brakes do not take the stick")
	pilot.free()
	fresh.free()
