class_name RigGuide
extends RefCounted
## Finds out which sensor belongs to which control, by asking the player to move one control at a time.
##
## It goes on by itself when a control is held still, so nobody has to leave the cockpit to press a key.

## Smallest move that counts, on the scale from -1 to 1 of a whole sensor. A lever that turns a sensor by
## 40 degrees out of 300 moves 0.27.
const MOVED := 0.12
## A hand that holds a control at its end trembles less than this.
const STILL := 0.04
## Seconds to hold it there, and to leave everything at rest at the start.
const HOLD := 0.8
const REST := 2.0
## Smooths the noise of sensors, seconds.
const SMOOTH := 0.06

## What was found for each control: `sensor` (device and axis), `least`, `middle` and `most`.
var found := {}
## How long the asked position has been held, from 0 to 1.
var held := 0.0
## Each has the `control` and which `end` of it is asked: "rest", "most", "least", "middle" or "button".
var _steps: Array[Dictionary] = []
var _step := 0
## Smoothed value of each sensor, where it lay at rest, and where it was at the first end of the control.
var _now := {}
var _rest := {}
var _far := {}
var _last := {}
## Where the sensors were when they last moved, to tell whether they are held still.
var _anchor := {}
var _seconds := 0.0


func _init(controls: Array[String], heard: Dictionary) -> void:
	if Rig.BUTTONS.has(controls[0]):
		_steps = [{control = controls[0], end = "button"}]
		return
	_last = heard.duplicate()
	_now = heard.duplicate()
	_steps.append({control = "", end = "rest"})
	for control in controls:
		for end in ["most", "least"]:
			_steps.append({control = control, end = end})
	if controls.any(func(c: String) -> bool: return Rig.AXES[c].has("centred")):
		_steps.append({control = "", end = "middle"})


func done() -> bool:
	return _step >= _steps.size()


func control() -> String:
	return "" if done() else _steps[_step].control


## Number of this step, and of the last.
func progress() -> Array[int]:
	return [mini(_step + 1, _steps.size()), _steps.size()]


## What to ask the player.
func words() -> String:
	if done():
		return ""
	match _steps[_step].end:
		"rest": return "Leave everything at rest: stick and pedals in the middle, airbrakes closed"
		"middle": return "Stick and pedals in the middle"
		"button": return Rig.BUTTONS[control()].name
	return Rig.AXES[control()][_steps[_step].end]


## The first value of a sensor is where it lay before anybody touched it.
func hear(sensor: Vector2i, value: float) -> void:
	_last[sensor] = value
	if not _now.has(sensor):
		_now[sensor] = value
		_rest[sensor] = value


## Leaves out this control, for cockpits that lack it.
func skip() -> void:
	var missing := control()
	if missing == "":
		return
	found.erase(missing)
	while not done() and control() == missing:
		_step += 1
	_begin_step()


func update(delta: float) -> void:
	for sensor: Vector2i in _last:
		_now[sensor] = lerpf(_now[sensor], _last[sensor], 1.0 - exp(-delta / SMOOTH))
	if done():
		return
	match _steps[_step].end:
		"rest":
			if _hold(_now.keys(), delta, REST):
				_rest = _now.duplicate()
				_next()
		"most":
			var sensor: Variant = _best(func(s: Vector2i) -> float: return absf(_now[s] - _rest[s]))
			if sensor != null and _hold([sensor], delta, HOLD):
				_far = _now.duplicate()
				_next()
		"least":
			var sensor: Variant = _best(_came_back.bind(Rig.AXES[control()].has("centred")))
			if sensor != null and _hold([sensor], delta, HOLD):
				var least: float = _now[sensor]
				var most: float = _far[sensor]
				found[control()] = {sensor = sensor, least = least, middle = (least + most) / 2.0, most = most}
				_next()
		"middle":
			var centred := found.keys().filter(func(c: String) -> bool: return Rig.AXES[c].has("centred"))
			var sensors := centred.map(func(c: String) -> Vector2i: return found[c].sensor)
			if centred.all(_is_near_middle) and _hold(sensors, delta, HOLD):
				for c: String in centred:
					found[c].middle = _now[found[c].sensor]
				_next()
			elif not centred.all(_is_near_middle):
				_begin_step()


## How far a sensor has moved between the two ends, if it moved as the control did. Those that rest in the
## middle must pass it: the toe brakes of pedals move further than the pedals, but to one side only.
func _came_back(sensor: Vector2i, centred: bool) -> float:
	if not _far.has(sensor):
		return 0.0
	var there: float = _far[sensor] - _rest[sensor]
	var here: float = _now[sensor] - _rest[sensor]
	if absf(there) < MOVED:
		return 0.0
	if centred:
		return minf(absf(there), absf(here)) if there * here < 0.0 and absf(here) > 0.3 * absf(there) else 0.0
	return absf(here - there) if absf(here - there) > 0.8 * absf(there) else 0.0


func _is_near_middle(name: String) -> bool:
	var f: Dictionary = found[name]
	return absf((_now[f.sensor] - f.least) / (f.most - f.least) - 0.5) < 0.25


## The sensor with the highest score, among those that no other control has taken, if it moved enough.
func _best(score: Callable) -> Variant:
	var best: Variant = null
	var highest := MOVED
	var taken := found.values().map(func(f: Dictionary) -> Vector2i: return f.sensor)
	for sensor: Vector2i in _now:
		if taken.has(sensor):
			continue
		var here: float = score.call(sensor)
		if here > highest:
			highest = here
			best = sensor
	if best == null:
		_begin_step()
	return best


## Whether these sensors have been still for so many seconds.
func _hold(sensors: Array, delta: float, seconds: float) -> bool:
	_seconds += delta
	for sensor: Vector2i in sensors:
		if not _anchor.has(sensor) or absf(_now[sensor] - _anchor[sensor]) > STILL:
			_anchor[sensor] = _now[sensor]
			_seconds = 0.0
	held = clampf(_seconds / seconds, 0.0, 1.0)
	return _seconds >= seconds


func _next() -> void:
	_step += 1
	_begin_step()


func _begin_step() -> void:
	_anchor = {}
	_seconds = 0.0
	held = 0.0
