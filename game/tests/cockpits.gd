extends SceneTree
## Checks the detailed models of gliders: godot --headless --path game -s tests/cockpits.gd
##
## The hull must be the one that the simulation flies, every hole must hold an instrument that exists, and hands and feet must stay
## on what they hold wherever it moves. In front of a real cockpit, nothing of the drawn one may show.

## A model may differ from the data by so much, metres: it has curves where the data has straight pieces.
const NEAR := 0.025

## Nothing flies here, so the dials show this.
const READINGS := {hour = 12.5, time = 600.0, flown = 600.0}
const INSTRUMENTS := {airspeed = 95.0, altitude = 1240.0, vane = 1.5, vario = 2.0, mean = 1.0, compass = 40.0, ball = 0.1, load = 1.1, least = 0.5, most = 2.0,
	temperature = 12.0, subscale = 1013.0}

## Counts what goes wrong in any script, which would otherwise only cut a check short.
class Faults extends Logger:
	var count := 0

	func _log_error(_function: String, _file: String, _line: int, _code: String, _why: String, _editor: bool, type: int, _traces: Array[ScriptBacktrace]) -> void:
		if type == ERROR_TYPE_SCRIPT:
			count += 1


var _faults := Faults.new()
var _checks := 0
var _wrong := 0


func _initialize() -> void:
	OS.add_logger(_faults)
	var found := 0
	for known in GliderFlight.gliders():
		if Detail.exists(known.id):
			found += 1
			await _check(known.id)
	_expect(found > 0, "there is no detailed model at all")
	_expect(_faults.count == 0, "%d errors in scripts" % _faults.count)
	OS.remove_logger(_faults)
	print("cockpits: %s" % ("ok, %d models, %d checks" % [found, _checks] if _wrong == 0 else "%d wrong" % _wrong))
	quit(1 if _wrong else 0)


func _expect(right: bool, otherwise: String) -> void:
	_checks += 1
	if not right:
		_wrong += 1
		printerr("WRONG: ", otherwise)


func _check(id: String) -> void:
	var flight := GliderFlight.new()
	flight.choose(id, 90.0, 0.0)
	var model := GliderModel.new()
	root.add_child(model)
	model.build(flight)
	_check_hull(id, model, flight.look().rings)
	var cockpit: ModelCockpit = model.cockpit
	_expect(cockpit != null, id + " has a model but not its cockpit")
	var fitted: Dictionary = ModelCockpit.FITTED[id].duplicate()
	for hole: Node3D in model.detailed.find_children("hole_*", "Node3D", true, false):
		var words := String(hole.name).split("_")
		var place := words[1] + "_" + words[2]
		_expect(fitted.has(place), "%s: nothing is in hole %s" % [id, place])
		var instrument: String = fitted.get(place, "")
		_expect(instrument in Instruments.NAMES, "%s: there is no instrument called %s" % [id, instrument])
		_expect(("x" in words[3]) == Instruments.SQUARE.has(instrument), "%s: %s does not fit into hole %s" % [id, instrument, place])
		_expect(instrument in cockpit.panel.used, "%s: %s is not drawn" % [id, instrument])
		_expect(hole.get_child_count() == 1, "%s: hole %s does not hold one instrument" % [id, place])
		fitted.erase(place)
	_expect(fitted.is_empty(), "%s: these have no hole: %s" % [id, fitted])
	await process_frame
	_check_hands(id, model, flight)
	_check_real_cockpit(id, model)
	model.free()


## Every point of the skin that is not part of a fairing or a fillet must be near the rings of the data, and reach as far.
func _check_hull(id: String, model: GliderModel, rings: PackedVector4Array) -> void:
	var skin: MeshInstance3D = model.detailed.find_child("hull")
	var box := skin.transform * skin.get_aabb()
	_expect(absf(box.position.z - rings[0].x) < NEAR, "%s: the nose is at %.3f instead of %.3f" % [id, box.position.z, rings[0].x])
	var widest := 0.0
	var highest := -INF
	for ring in rings:
		widest = maxf(widest, ring.w)
		highest = maxf(highest, ring.y)
	var points := PackedVector3Array()
	for part: String in ["hull", "frame", "glass"]:
		var node: MeshInstance3D = model.detailed.find_child(part)
		for i in node.mesh.get_surface_count():
			points.append_array(node.transform * (node.mesh.surface_get_arrays(i)[Mesh.ARRAY_VERTEX] as PackedVector3Array))
	var top := -INF
	var side := 0.0
	var far := 0
	for p in points:
		top = maxf(top, p.y)
		# Ahead of the wing only: behind its front, fillets make it wider.
		if p.z < 0.0:
			side = maxf(side, absf(p.x))
			var i := 0
			while i < rings.size() - 2 and rings[i + 1].x < p.z:
				i += 1
			var ring := rings[i].lerp(rings[i + 1], clampf(inverse_lerp(rings[i].x, rings[i + 1].x, p.z), 0.0, 1.0))
			if p.y > ring.y + NEAR or absf(p.x) > ring.w + NEAR:
				far += 1
	_expect(absf(top - highest) < NEAR, "%s: the top is at %.3f instead of %.3f" % [id, top, highest])
	_expect(absf(side - widest) < NEAR, "%s: it is %.3f wide on each side instead of %.3f" % [id, side, widest])
	_expect(far == 0, "%s: %d of %d points are off the hull that the simulation flies" % [id, far, points.size()])


func _check_real_cockpit(id: String, model: GliderModel) -> void:
	var dials := model.detailed.find_children("*", "Dial", true, false)
	for real: bool in [true, false]:
		model.set_inside(true, real)
		var seen := PackedStringArray()
		for part: GeometryInstance3D in model.detailed.find_children("*", "GeometryInstance3D", true, false):
			if part.is_visible_in_tree() and part.cast_shadow != GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY:
				seen.append(part.name)
		if real:
			_expect(seen.is_empty(), "%s: in front of a real cockpit these still show: %s" % [id, ", ".join(seen)])
		else:
			_expect(dials.size() > 0 and dials.all(func(dial: Node3D) -> bool: return dial.is_visible_in_tree()), id + ": instruments are missing after a real cockpit was tried")


func _check_hands(id: String, model: GliderModel, flight: GliderFlight) -> void:
	var cockpit: ModelCockpit = model.cockpit
	# How far each hand is from the stick it holds, seen from the stick.
	var held: Array[Vector3] = []
	for person in cockpit._limbs:
		held.append((person.stick as Node3D).transform.affine_inverse() * (person.body.hand as Node3D).position)
	for turn: Array in [[0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0], [-1.0, -1.0, -1.0, 1.0], [1.0, -1.0, 0.0, 0.5], [-1.0, 1.0, 0.0, 0.0]]:
		flight.elevator = turn[0]
		flight.aileron = turn[1]
		flight.rudder = turn[2]
		flight.airbrakes = turn[3]
		cockpit._on_brake = 1.0 if turn[3] > 0.0 else 0.0
		cockpit.update(READINGS, INSTRUMENTS, flight)
		for i in cockpit._limbs.size():
			var person: Dictionary = cockpit._limbs[i]
			var where := "%s, seat %d, controls %s: " % [id, i + 1, turn]
			var now: Vector3 = (person.stick as Node3D).transform.affine_inverse() * (person.body.hand as Node3D).position
			_expect(now.distance_to(held[i]) < 0.002, where + "the hand leaves the stick by %.3f m" % now.distance_to(held[i]))
			var left: Node3D = person.body.left_hand if person.body.left_hand.visible else person.body.left_fist
			for limb: Array in [[person.arm, person.body.hand], [person.left_arm, left], [person.legs[0], person.body.shoe_left], [person.legs[1], person.body.shoe_right]]:
				# Where the lower part ends, which must be where the hand or the foot starts.
				var arm: Limb = limb[0]
				var end: Vector3 = arm._lower.transform * (arm._lower_end)
				_expect(end.distance_to(limb[1].position) < 0.015, where + "%s is %.3f m from its arm or leg" % [limb[1].name, end.distance_to(limb[1].position)])
