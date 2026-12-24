extends Control
## Shows where the stick, pedals, airbrakes and trim are. Automatic pedals are green.

var pilot: Pilot


func _process(_delta: float) -> void:
	queue_redraw()


func _draw() -> void:
	if pilot == null:
		return
	var back := Color(0, 0, 0, 0.35)
	var line := Color(1, 1, 1, 0.5)
	draw_rect(Rect2(0, 0, 100, 100), back)
	draw_line(Vector2(50, 0), Vector2(50, 100), line)
	draw_line(Vector2(0, 50), Vector2(100, 50), line)
	draw_line(Vector2(0, 50 + pilot.trim * 50), Vector2(12, 50 + pilot.trim * 50), Color(0.4, 0.9, 0.5), 4)
	draw_circle(Vector2(50, 50) + pilot.stick * 50, 6, Color.WHITE)
	draw_rect(Rect2(0, 108, 100, 12), back)
	draw_circle(Vector2(50 + pilot.rudder * 50, 114), 6, Color(0.4, 0.9, 0.5) if pilot.automatic_pedals else Color.WHITE)
	draw_rect(Rect2(108, 0, 12, 100), back)
	draw_rect(Rect2(108, 0, 12, 100 * pilot.airbrakes), Color(0.4, 0.7, 1.0))
