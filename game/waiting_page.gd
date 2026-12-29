class_name WaitingPage
extends Page
## While the air is prepared: the day, the glider and the first keys, and how long it still takes. A flight that begins high
## above the ground can begin at once, in still air.

## What happens in the air meanwhile, and from which part of the work on.
const DOING := {0.0: "The wind finds its way through the hills", 0.35: "The sun warms the ground, and the first thermals rise", 0.70: "Thermals grow, and clouds form on them", 0.92: "The air takes its last details"}

signal cancelled
signal hurried

var _today := Look.soft_text("")
var _name := Look.label("", Look.PART)
var _glider := Look.soft_text("")
var _keys := Look.column(8)
var _doing := Look.label("", Look.PART)
var _left := Look.label("", Look.PART)
var _bar := ProgressBar.new()
var _hurry: Button


func _init() -> void:
	super(Behind.BOTTOM)


func build() -> void:
	var rows := Look.column(0)
	middle.add_child(rows)
	rows.add_child(Look.spring())
	var line := Look.line(20)
	rows.add_child(line)
	var today := Look.label("Today", Look.PART)
	var keys := Look.label("Your first keys", Look.PART)
	for part: Array in [[today, _today], [_name, _glider], [keys, _keys]]:
		var frame := Look.glass(PanelContainer.new())
		frame.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		frame.custom_minimum_size = Vector2(330, 150)
		var inside := Look.rows(frame, 22, 7)
		inside.add_child(part[0])
		inside.add_child(part[1])
		line.add_child(frame)
	other("Cancel", func() -> void: cancelled.emit(), "x", "Esc")
	_spring.visible = false
	note.visible = false
	var work := Look.column(9)
	work.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	work.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	foot.add_child(work)
	var above := Look.line(12)
	work.add_child(above)
	_doing.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_doing.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	above.add_child(_doing)
	above.add_child(_left)
	_bar.show_percentage = false
	_bar.max_value = 1.0
	_bar.step = 0.0
	_bar.custom_minimum_size.y = 10
	# Yellow is for what one can do.
	_bar.add_theme_stylebox_override("fill", Look.box(Look.INK, 4))
	work.add_child(_bar)
	foot.add_theme_constant_override("separation", 24)
	_hurry = next("Fly now, in still air", func() -> void: hurried.emit())


## Tells about a flight, with the first sentences of the forecast. `hurry`: what the button says if it may begin before the
## air is ready.
func tell(forecast: Array, load_of: Dictionary, hurry: String, keys: Array) -> void:
	_today.text = " ".join(forecast.slice(0, 2))
	_name.text = Words.say("Your %s", Plan.short(load_of.name))
	var can := GliderFlight.performance(load_of.glider, load_of.people, load_of.water)
	if not can.is_empty():
		# Slower circles are smaller, but too close to the stall. Schools teach some 1.3 to 1.5 times its speed.
		var slow := func(times: float) -> int: return roundi(can.slowest * times / 5.0) * 5
		_glider.text = Words.say("Circle at %d to %d km/h, glide at %d km/h, and approach at %d km/h or a little more. It stalls at about %d km/h.",
			[slow.call(1.2), slow.call(1.35), can.glide_speed, slow.call(1.45), can.slowest])
	for old in _keys.get_children():
		old.queue_free()
	for line: Array in keys:
		_keys.add_child(KeyHelp.line(line))
	_hurry.visible = hurry != ""
	if hurry != "":
		_hurry.text = hurry


## How far the work is, from 0 to 1, and how many seconds are left, or less than 0 if nobody knows yet.
func show_progress(done: float, left: float, words := "") -> void:
	_bar.value = done
	if words == "":
		for from: float in DOING:
			if done >= from:
				words = DOING[from]
	_doing.text = words
	_left.text = "" if left < 0.0 else Words.say("a few seconds left") if left < 10.0 else about(left)


static func about(seconds: float) -> String:
	if seconds < 90.0:
		return Words.say("about %d s left", ceili(seconds / 10.0) * 10)
	return Words.say("about %d min left", roundi(seconds / 60.0))


func escape() -> bool:
	cancelled.emit()
	return true
