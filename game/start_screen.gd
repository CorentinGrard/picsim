class_name StartScreen
extends CanvasLayer
## Covers the first page until the landscape behind it is there. It is the picture that Godot already shows while the game
## starts, in the same place, and a line under the name that fills. Any key or click ends it sooner.

const PICTURE: Texture2D = preload("res://start.png")
## Where the line is in the picture, pixels. See tools/pictures/pictures.py.
const LINE := Rect2(402, 668, 680, 7)
## Seconds: nobody waits longer than that for a slow disk, and how long it takes to go.
const LONGEST := 6.0
const FADES := 0.6

var _terrain: Terrain
var _moves: bool
var _page := Control.new()
var _passed := 0.0
var _most := 1
var _part := 0.0
var _shown := 0.0
var _leaves := false


func _init(terrain: Terrain, moves: bool) -> void:
	_terrain = terrain
	_moves = moves
	layer = 100
	_page.set_anchors_preset(Control.PRESET_FULL_RECT)
	_page.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_page.draw.connect(_draw_page)
	add_child(_page)


func _process(delta: float) -> void:
	# The first pictures take long. They don't count.
	_passed += minf(delta, 0.1)
	var missing: int = _terrain.stats().missing
	_most = maxi(_most, missing)
	# More tiles get known on the way. The line goes on meanwhile, but only fills once nothing is missing.
	var usual := 0.8 * (1.0 - exp(-_passed / 1.2))
	_part = maxf(_part, maxf(usual, 1.0 - float(missing) / _most) if _passed > 0.2 else usual)
	_shown = move_toward(_shown, _part, delta * 2.5)
	_page.queue_redraw()
	if _passed > LONGEST or _passed > 0.4 and missing == 0 and _shown >= 1.0:
		leave()


func _input(event: InputEvent) -> void:
	if not _leaves and event.is_pressed() and not event.is_echo() and (event is InputEventKey or event is InputEventMouseButton or event is InputEventJoypadButton):
		get_viewport().set_input_as_handled()
		leave()


func leave() -> void:
	if _leaves:
		return
	_leaves = true
	set_process(false)
	if not _moves:
		queue_free()
		return
	var fades := create_tween()
	fades.tween_property(_page, "modulate:a", 0.0, FADES).set_ease(Tween.EASE_IN_OUT).set_trans(Tween.TRANS_SINE)
	fades.tween_callback(queue_free)


func _draw_page() -> void:
	# Like Godot's "Cover": the picture fills the window, and what is too much is cut off on both sides.
	var size := PICTURE.get_size()
	var scale := maxf(_page.size.x / size.x, _page.size.y / size.y)
	var corner := (_page.size - size * scale) / 2.0
	_page.draw_texture_rect(PICTURE, Rect2(corner, size * scale), false)
	var line := Rect2(corner + LINE.position * scale, LINE.size * scale)
	_page.draw_rect(line, Color(1, 1, 1, 0.28))
	_page.draw_rect(Rect2(line.position, Vector2(line.size.x * _shown, line.size.y)), Color.WHITE)
