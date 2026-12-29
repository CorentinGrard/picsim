class_name HeightCurve
extends Control
## How high a flight was, from its start to its end.

var colour := Look.INK
## Metres, evenly in time.
var heights := PackedFloat32Array():
	set(value):
		heights = value
		queue_redraw()
## The moment that is shown, from 0 to 1, or less than 0 for none.
var at := -1.0:
	set(value):
		at = value
		queue_redraw()


func _init() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	custom_minimum_size.y = 40


func _draw() -> void:
	if heights.size() < 2 or size.x < 4.0:
		return
	var low := INF
	var high := -INF
	for h in heights:
		low = minf(low, h)
		high = maxf(high, h)
	# A flight that stays level is a line, not a mountain.
	high = maxf(high, low + 200.0)
	var line := PackedVector2Array()
	var count := mini(heights.size(), maxi(int(size.x), 2))
	for i in count:
		var part := float(i) / (count - 1)
		var h := heights[int(part * (heights.size() - 1))]
		line.append(Vector2(part * size.x, size.y - 4.0 - (h - low) / (high - low) * (size.y - 8.0)))
	var corners := PackedVector2Array()
	var indices := PackedInt32Array()
	for i in count:
		corners.append_array([line[i], Vector2(line[i].x, size.y)])
		if i > 0:
			indices.append_array([2 * i - 2, 2 * i - 1, 2 * i, 2 * i - 1, 2 * i + 1, 2 * i])
	var fill := PackedColorArray()
	fill.resize(corners.size())
	fill.fill(Color(colour, 0.16))
	RenderingServer.canvas_item_add_triangle_array(get_canvas_item(), indices, corners, fill)
	draw_polyline(line, colour, 2.2, true)
	if at >= 0.0:
		draw_line(Vector2(at * size.x, 0), Vector2(at * size.x, size.y), Look.NEXT, 3.0)
