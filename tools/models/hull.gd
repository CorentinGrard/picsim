extends SceneTree
## Writes the hull that the simulation flies, for the models: godot --headless --path game -s tools/models/hull.gd -- twin3 hull.json


func _initialize() -> void:
	var said := OS.get_cmdline_user_args()
	var flight := GliderFlight.new()
	flight.choose(said[0], 90.0, 0.0)
	var look := flight.look()
	GliderModel.only_outlines = true
	var model := GliderModel.new()
	model.build(flight, false)
	var hull := {rings = [], glass = [], fin = [], wheels = [], eye = _list(model.eyes()[0]), boxy = look.boxy, stern = model._stern()}
	for ring: Vector4 in look.rings:
		hull.rings.append([ring.x, ring.y, ring.z, ring.w])
	for name: String in ["glass", "fin"]:
		for point: Vector2 in look[name]:
			hull[name].append([point.x, point.y])
	for wheel: Dictionary in flight.wheels():
		hull.wheels.append({middle = _list(wheel.middle), radius = wheel.radius})
	# Of the wing: distance out, chord, leading edge and pitch, then how high it is at each distance out.
	hull.wing = []
	for w: Vector4 in flight.wing_shape():
		hull.wing.append([w.x, w.y, w.z, w.w])
	hull.rises = []
	for r: Vector2 in look.rises:
		hull.rises.append([r.x, r.y])
	FileAccess.open(said[1], FileAccess.WRITE).store_string(JSON.stringify(hull))
	model.free()
	quit()


static func _list(v: Vector3) -> Array:
	return [v.x, v.y, v.z]
