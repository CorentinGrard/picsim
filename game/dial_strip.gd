class_name DialStrip
extends Control
## A row of large dials across the picture, for a television in front of a real cockpit: those of the panel, with the compass and
## the slip ball in the middle.
##
## A dial 80 mm wide at arm's length looks as large as this one does across a room.

## Part of the height of the picture that a dial takes. On a television that fills 18 degrees from top to
## bottom, this looks like a small real dial (57 mm wide) seen from 0.75 m.
const HEIGHT := 0.24
const GAP := 0.10
## Degrees of the compass that show at once.
const SEEN := 80.0
const LETTERS := {0: "N", 90: "E", 180: "S", 270: "W"}

## Across the top rather than the bottom, for a cockpit that hides the lower part of the picture.
var on_top := false
var _faces: Instruments
var _dials_there: Array[String] = []
var _dials: Texture2D
var _heading := 0.0


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_preset(Control.PRESET_FULL_RECT)
	texture_filter = CanvasItem.TEXTURE_FILTER_LINEAR_WITH_MIPMAPS


func update(cockpit: Cockpit, heading: float) -> void:
	_faces = cockpit.faces
	_dials = cockpit.dials()
	# As many as have room beside the middle.
	_dials_there = cockpit.dials_in_front(maxi(floori((size.x / (HEIGHT * size.y) - GAP) / (1.0 + GAP)) - 1, 1))
	_heading = heading
	queue_redraw()


## Height of the whole row.
func height() -> float:
	return size.y * HEIGHT * (1.0 + 2.0 * GAP)


func _draw() -> void:
	if _dials == null:
		return
	var tall := HEIGHT * size.y
	var gap := GAP * tall
	var many := _dials_there.size()
	var wide := tall * (many + 1) + gap * (many + 2)
	var at := Vector2((size.x - wide) / 2.0, 0.0 if on_top else size.y - height())
	draw_rect(Rect2(at, Vector2(wide, height())), Color(0.05, 0.052, 0.056))
	at += Vector2(gap, gap)
	var before := many / 2
	for i in many:
		# The middle place is for the compass and the ball.
		var place := i if i < before else i + 1
		_draw_part(_faces.region(_dials_there[i]).grow(4), Rect2(at + Vector2(place * (tall + gap), 0), Vector2(tall, tall)))
	_draw_middle(Rect2(at + Vector2(before * (tall + gap), 0), Vector2(tall, tall)))


func _draw_part(part: Rect2, where: Rect2) -> void:
	var fine := _dials.get_size() / Vector2(_faces.picture_size())
	draw_texture_rect_region(_dials, where, Rect2(part.position * fine, part.size * fine))


func _draw_middle(where: Rect2) -> void:
	var ink := Instruments.INK
	var window := Rect2(where.position + Vector2(0, where.size.y * 0.16), Vector2(where.size.x, where.size.y * 0.30))
	draw_rect(window, Instruments.FACE)
	var font := get_theme_default_font()
	var height := int(window.size.y * 0.52)
	for degrees in range(0, 360, 10):
		var off := wrapf(degrees - _heading, -180.0, 180.0) / SEEN
		if absf(off) > 0.5:
			continue
		var x := window.get_center().x + off * window.size.x
		var main := degrees % 30 == 0
		draw_line(Vector2(x, window.end.y), Vector2(x, window.end.y - window.size.y * (0.24 if main else 0.13)), ink, maxf(size.y / 450.0, 1.0), true)
		if main:
			var said: String = Words.say(LETTERS[degrees], [], "compass") if LETTERS.has(degrees) else str(degrees / 10)
			var width := font.get_string_size(said, HORIZONTAL_ALIGNMENT_LEFT, -1, height).x
			if absf(off) * window.size.x + width / 2.0 < window.size.x / 2.0:
				draw_string(font, Vector2(x - width / 2.0, window.position.y + window.size.y * 0.60), said, HORIZONTAL_ALIGNMENT_LEFT, -1, height, ink)
	var line := window.get_center().x
	draw_line(Vector2(line, window.position.y), Vector2(line, window.end.y), Color(0.95, 0.45, 0.10), maxf(size.y / 360.0, 1.0), true)
	# The tube of the ball only, which is in the middle of its face.
	var ball := _faces.region("ball")
	ball = Rect2(ball.position + Vector2(0.10, 0.28) * ball.size, Vector2(0.80, 0.42) * ball.size)
	var wide := where.size.x * 0.92
	_draw_part(ball, Rect2(where.position + Vector2(where.size.x * 0.04, where.size.y * 0.50), Vector2(wide, wide * ball.size.y / ball.size.x)))
