extends SceneTree
## Checks the cockpits of all gliders:
##
##   godot --headless --path game -s tests/cockpits.gd
##   godot --headless --path game -s tests/cockpits.gd -- --part=1/4       only a quarter of them: the others can run at the same time
##   godot --headless --path game -s tests/cockpits.gd -- --only=ls4,ka8   only these
##
## Every panel that comes with the game must suit its board, and any other panel must do no harm. Nothing inside may go through the
## hull, and hands and feet must stay on what they hold wherever it moves. In front of a real cockpit, nothing of the drawn one may
## show. Where a glider has a detailed model, its hull must be the one that the simulation flies.

## A model may differ from the data by so much, metres: it has curves where the data has straight pieces.
const NEAR := 0.025
## So much may go through the hull, metres: less than its skin is thick.
const THROUGH := 0.004
## How high the middle of a compass is above its foot, as `_compass` in interior.gd builds it.
const COMPASS_FOOT := 0.044
## Hands and feet may be so far from what they hold, metres.
const OFF := 0.02

## Nothing flies here, so the dials show this.
const READINGS := {hour = 12.5, time = 600.0, flown = 600.0}
const INSTRUMENTS := {airspeed = 95.0, altitude = 1240.0, vane = 1.5, vario = 2.0, mean = 1.0, compass = 40.0, ball = 0.1, turn = 3.0, load = 1.1, least = 0.5, most = 2.0,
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
	_check_files()
	var found := 0
	var part := [1, 1]
	var only: PackedStringArray = []
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with("--part="):
			part = [int(argument.get_slice("=", 1).get_slice("/", 0)), int(argument.get_slice("/", 1))]
		elif argument.begins_with("--only="):
			only = argument.trim_prefix("--only=").split(",")
	var all := GliderFlight.gliders()
	for i in all.size():
		var id: String = all[i].id
		_expect(Boards.known().has(id), id + " is missing in boards.json")
		if i % part[1] == part[0] - 1 and (only.is_empty() or id in only):
			found += 1
			await _check(id)
	_expect(found > 0, "there is nothing to check")
	_expect(_faults.count == 0, "%d errors in scripts" % _faults.count)
	OS.remove_logger(_faults)
	print("cockpits: %s" % ("ok, %d gliders, %d checks" % [found, _checks] if _wrong == 0 else "%d wrong" % _wrong))
	quit(1 if _wrong else 0)


func _expect(right: bool, otherwise: String) -> void:
	_checks += 1
	if not right:
		_wrong += 1
		printerr("WRONG: ", otherwise)


## A file from another version, from another player, or damaged.
func _check_files() -> void:
	for wrong: Variant in [null, 3, [], {}, {format = "picsim-panel-1"}, {format = "picsim-panel-1", board = 4, places = {}}, {format = "picsim-panel-9", board = "twin3", places = {}}]:
		_expect(InstrumentPanel.of(wrong) == null, "this counts as a panel: %s" % [wrong])
	var odd := InstrumentPanel.of({format = "picsim-panel-1", board = "twin3", places = {front_2 = {kind = "teapot"}, front_3 = {kind = ["vane"]}, front_4 = "vane", front_9 = {kind = "vane"}, front_6 = {kind = "clock"}, front_10 = {kind = "vane"}, front_5 = {}}})
	for row: Array in [["front_2", "80", "blank"], ["front_3", "80", "blank"], ["front_4", "80", "blank"], ["front_9", "52", "blank"], ["front_6", "80", "clock"], ["front_10", "80x59", "blank"], ["front_5", "80", "blank"], ["front_77", "80", "blank"]]:
		_expect(odd.kind_in(row[0], row[1]) == row[2], "%s holds %s instead of %s" % [row[0], odd.kind_in(row[0], row[1]), row[2]])
	var path := OS.get_cache_dir().path_join("picsim-test-%d.panel" % OS.get_process_id())
	_expect(odd.write(path) == OK and InstrumentPanel.read(path).places == odd.places, "a panel is not the same after it was kept")
	FileAccess.open(path, FileAccess.WRITE).store_string("{\"format\": \"picsim-pan")
	_expect(InstrumentPanel.read(path) == null, "half a file counts as a panel")
	DirAccess.remove_absolute(path)
	_expect(InstrumentPanel.read(path) == null, "a file that is missing counts as a panel")


## Every panel that comes with the game on this glider, and one after the other in the same cockpit.
func _check_board(id: String, model: GliderModel, flight: GliderFlight) -> void:
	var cockpit := model.cockpit
	_expect(not cockpit.holes.is_empty(), id + " has a board without holes")
	for name: String in Panels.NAMES:
		var panel := Panels.ready_made(id, name)
		_expect(panel != null and panel.board == id and panel.title == Panels.NAMES[name], "%s: the panel %s is missing" % [id, name])
		cockpit.fit(panel)
		for place: String in panel.places:
			_expect(cockpit.holes.has(place), "%s, %s: there is no place called %s" % [id, name, place])
		for place: String in cockpit.holes:
			var hole: Dictionary = cockpit.holes[place]
			var asked: String = panel.places.get(place, {}).get("kind", "")
			var kind := panel.kind_in(place, hole.size)
			_expect(asked != "", "%s, %s: nothing is said about place %s" % [id, name, place])
			_expect(kind == asked, "%s, %s: %s does not exist or does not fit into place %s" % [id, name, asked, place])
			_expect(hole.at.get_child_count() == 1 and hole.holds == hole.at.get_child(0), "%s, %s: place %s does not hold one thing" % [id, name, place])
			var drawn := hole.holds is ComputerArm if kind == "computer" else panel.face_in(place, hole.size) in cockpit.faces.used
			_expect(kind == InstrumentPanel.BLANK or drawn, "%s, %s: %s is not drawn" % [id, name, kind])
		var cells := {}
		for face in cockpit.faces.used:
			var cell := cockpit.faces.region(face)
			_expect(Rect2(Vector2.ZERO, cockpit.faces.picture_size()).encloses(cell) and not cells.has(cell), "%s, %s: %s has no cell of its own" % [id, name, face])
			cells[cell] = face
		cockpit.update(READINGS, INSTRUMENTS, flight)
		var row := cockpit.dials_in_front(5)
		_expect(row.size() <= 5 and row.all(func(face: String) -> bool: return face in cockpit.faces.used), "%s, %s: the large dials are %s" % [id, name, row])
		_expect(row.any(func(face: String) -> bool: return Instruments.kind_of(face) == "airspeed") and row.any(func(face: String) -> bool: return Instruments.kind_of(face) == "altimeter"), "%s, %s: the large dials have no airspeed or no altitude: %s" % [id, name, row])
	_check_computer_in_board(id, cockpit)
	_check_everything(id, cockpit, flight)
	cockpit.fit(Panels.as_delivered(id))


## With the flight computer in the board, others make room for it, and come back when it goes. A board that is not cut for one keeps
## it on the arm.
func _check_computer_in_board(id: String, cockpit: Cockpit) -> void:
	var panel := Panels.ready_made(id, "cross-country")
	cockpit.fit(panel)
	_check_arm(id, cockpit)
	var usual := cockpit.holes.keys()
	var room := cockpit.room_for_computer()
	_check_rims(id, cockpit, 0.0012)
	panel.places.front_arm.side = "board"
	cockpit.fit(panel)
	if room.is_empty():
		_expect(cockpit.holes.keys() == usual and cockpit.arm().position.x > 0.0, id + ": the computer went into a board without a hole for it")
		return
	_expect(room.all(func(place: String) -> bool: return place in usual and place.begins_with("front")), "%s: %s cannot make room" % [id, room])
	var left := usual.filter(func(place: String) -> bool: return not place in room)
	_expect(left.all(func(place: String) -> bool: return cockpit.holes.has(place)) and cockpit.holes.size() == left.size(), "%s: beside the computer there are %s" % [id, cockpit.holes.keys()])
	for place: String in cockpit.holes:
		var hole: Dictionary = cockpit.holes[place]
		_expect(hole.at.get_child_count() == 1 and hole.holds == hole.at.get_child(0), "%s: beside the computer, place %s does not hold one thing" % [id, place])
		_expect(place == "front_arm" or panel.kind_in(place, hole.size) == panel.places[place].kind, "%s: beside the computer, %s no longer fits" % [id, place])
	var arm := cockpit.arm()
	_expect(arm != null and arm.transform == Transform3D(Basis.IDENTITY, Vector3(0, 0, ComputerArm.FRAME.z)), id + ": the computer does not lie on the board")
	_expect(cockpit._parts.front_board_beside.visible and not cockpit._parts.front_board.visible, id + " shows both boards")
	_check_rims(id, cockpit, 0.006)
	panel.places.front_arm.side = "left"
	cockpit.fit(panel)
	_expect(cockpit.holes.keys() == usual and cockpit._parts.front_board.visible and not cockpit._parts.front_board_beside.visible, id + ": the usual board does not come back")
	_expect(room.all(func(place: String) -> bool: return cockpit.holes[place].at.get_child_count() == 1), id + ": what made room does not come back")


## On its arm, the computer may not hide a dial from the pilot.
func _check_arm(id: String, cockpit: Cockpit) -> void:
	var eye: Vector3 = cockpit._model.interior.seats[0].eye
	for place: String in cockpit.holes:
		var hole: Dictionary = cockpit.holes[place]
		if not place.begins_with("front") or hole.size == "arm":
			continue
		var face: Transform3D = (cockpit.holes.front_arm.at as Node3D).transform * cockpit.arm().transform
		var free := Cockpit.beside_screen(face, eye, hole.at.position)
		_expect(free > hole.wide / 2.0 * 0.75, "%s: the computer hides %s: %.0f mm" % [id, place, free * 1000.0])


## No instrument may cover another one. Rims reach so far over their holes: least of all those of dials, further the rings around
## smaller ones, and blank plates.
func _check_rims(id: String, cockpit: Cockpit, over: float) -> void:
	var board: Transform3D = cockpit.holes.values()[0].at.transform
	var found := []
	for place: String in cockpit.holes:
		var hole: Dictionary = cockpit.holes[place]
		if not place.begins_with("front") or hole.size == "arm" and not hole.has("in_board"):
			continue
		var at: Vector3 = board.affine_inverse() * hole.at.transform.origin
		var half := Vector2.ZERO
		if hole.size == "arm":
			half = ComputerArm.outline(FlightComputer.IN_BOARD, true) / 2.0
		elif hole.size.contains("x"):
			half = Vector2(float(hole.size.get_slice("x", 0)), float(hole.size.get_slice("x", 1))) / 2000.0 + Vector2(0.004, 0.004)
		found.append({place = place, at = Vector2(at.x, at.y), half = half, r = hole.wide / 2.0 + over if half == Vector2.ZERO else 0.0})
	for i in found.size():
		for j in i:
			var apart: Vector2 = (found[i].at - found[j].at).abs() - found[i].half - found[j].half
			var room: float = apart.max(Vector2.ZERO).length() - found[i].r - found[j].r
			_expect(room > -0.0005, "%s: %s covers %s by %.1f mm" % [id, found[i].place, found[j].place, -room * 1000.0])


## Every instrument in every hole, whether it fits or not.
func _check_everything(id: String, cockpit: Cockpit, flight: GliderFlight) -> void:
	for kind: String in Instruments.KINDS.keys() + [InstrumentPanel.BLANK]:
		var panel := InstrumentPanel.new()
		for place: String in cockpit.holes:
			panel.places[place] = {kind = kind}
		cockpit.fit(panel)
		cockpit.set_shown(true)
		cockpit.update(READINGS, INSTRUMENTS, flight)
		for place: String in cockpit.holes:
			_expect(cockpit.holes[place].at.get_child_count() == 1, "%s: %s in place %s leaves %d things there" % [id, kind, place, cockpit.holes[place].at.get_child_count()])


func _check(id: String) -> void:
	var flight := GliderFlight.new()
	flight.choose(id, 90.0, 0.0)
	var model := GliderModel.new()
	root.add_child(model)
	model.build(flight)
	if Detail.exists(id):
		_check_hull(id, model, flight.look().rings)
	var seats: String = Boards.of(id).seats
	var there := "one" if flight.shape().seats < 2 else "beside" if model.eyes()[1].x != model.eyes()[0].x else "tandem"
	_expect(seats == there, "%s: boards.json has seats %s instead of %s" % [id, seats, there])
	_expect(Boards.of(id).get("source", "") != "", "%s: boards.json does not say where its board comes from" % id)
	_expect(model.interior.crowded.is_empty(), "%s: these holes have no room on the board, metres: %s" % [id, model.interior.crowded])
	_check_board(id, model, flight)
	await process_frame
	_check_inside(id, model)
	_check_hands(id, model, flight)
	_check_real_cockpit(id, model)
	model.free()


## Nothing from inside may show outside, not even with the pedals at the end of their way.
func _check_inside(id: String, model: GliderModel) -> void:
	var interior := model.interior
	for name: String in interior.parts:
		var thing: MeshInstance3D = interior.parts[name]
		var tilts: float = interior.seats[1 if name.begins_with("rear_") else 0].tilts
		var worst := 0.0
		var at := Vector3.ZERO
		for i in thing.mesh.get_surface_count():
			var points: PackedVector3Array = thing.mesh.surface_get_arrays(i)[Mesh.ARRAY_VERTEX]
			for k in range(0, points.size(), 7):
				for tilt: float in [-tilts, tilts] if name.contains("pedal") else [0.0]:
					var p := thing.transform * (Basis(Vector3.RIGHT, tilt) * points[k])
					# The compass of an open cockpit stands on the deck in front of it.
					var on_deck: bool = p.distance_to(interior.seats[0].compass) < COMPASS_FOOT + 0.03
					if p.y < model.sill_at(p.z) and not on_deck or not model.is_open():
						var out := interior._outside(p) if p.z > model.first_ring() else 1.0
						if out > worst:
							worst = out
							at = p
		_expect(worst < THROUGH, "%s: %s goes %.0f mm through the hull at %s" % [id, name, worst * 1000.0, at.snappedf(0.01)])
	# Below a flat canopy, the compass would sink into the cowl: then the board has to be lower.
	var first: Dictionary = interior.seats[0]
	if first.has("cowl") and not model.is_open():
		var sunk: float = first.cowl.y - (first.compass.y - COMPASS_FOOT)
		_expect(sunk < 0.02, "%s: the compass is %.0f mm deep in the cowl, lower its board" % [id, sunk * 1000.0])
	# Neither may an elbow or a knee, which are so thick.
	for i in model.crew.people.size():
		var person := model.crew.people[i]
		for joint: Array in [["lowerarm_r", 0.045], ["lowerarm_l", 0.045], ["calf_r", 0.055], ["calf_l", 0.055]]:
			var room := interior.room_at(person.placed(person.bone(joint[0]))) - (joint[1] as float)
			_expect(room > 0.0, "%s: %s of seat %d goes %.0f mm through the hull" % [id, joint[0], i + 1, -room * 1000.0])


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


static func _around_the_seat(model: GliderModel) -> Array:
	var found := model.interior.parts.values()
	for whole: Node in [model.cockpit, model.detailed] + model.crew.people:
		if whole:
			found.append_array(whole.find_children("*", "GeometryInstance3D", true, false))
	return found


func _check_real_cockpit(id: String, model: GliderModel) -> void:
	var dials := model.cockpit.find_children("*", "Dial", true, false)
	for real: bool in [true, false]:
		model.set_inside(true, real)
		var seen := PackedStringArray()
		for part: GeometryInstance3D in _around_the_seat(model):
			if part.is_visible_in_tree() and part.cast_shadow != GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY:
				seen.append(part.name)
		if real:
			_expect(seen.is_empty(), "%s: in front of a real cockpit these still show: %s" % [id, ", ".join(seen)])
		else:
			_expect(dials.size() > 0 and dials.all(func(dial: Node3D) -> bool: return dial.is_visible_in_tree()), id + ": instruments are missing after a real cockpit was tried")


func _check_hands(id: String, model: GliderModel, flight: GliderFlight) -> void:
	var crew := model.crew
	_expect(crew.people.size() == model.eyes().size(), "%s: there are %d people on %d seats" % [id, crew.people.size(), model.eyes().size()])
	for turn: Array in [[0.0, 0.0, 0.0, 0.0], [1.0, 1.0, 1.0, 1.0], [-1.0, -1.0, -1.0, 1.0], [1.0, -1.0, 0.0, 0.5], [-1.0, 1.0, 0.0, 0.0]]:
		flight.elevator = turn[0]
		flight.aileron = turn[1]
		flight.rudder = turn[2]
		flight.airbrakes = turn[3]
		crew.settle(flight)
		model.cockpit.update(READINGS, INSTRUMENTS, flight)
		for i in crew.people.size():
			for limb: String in crew.people[i].misses:
				var off: float = crew.people[i].misses[limb]
				_expect(off < OFF, "%s, seat %d, controls %s: %s is %.0f mm from where it should be" % [id, i + 1, turn, limb, off * 1000.0])
			if turn[3] == 0.0:
				var above := _above_leg(crew.people[i])
				_expect(above > 0.004 and above < 0.020, "%s, seat %d, controls %s: the left hand is %.0f mm above the leg" % [id, i + 1, turn, above * 1000.0])
	for seat in model.interior.seats.filter(func(one: Dictionary) -> bool: return one.has("pulls")):
		_expect(Interior.ROD - seat.pulls.length() > Interior.MOUTH + 0.01, id + ": the rod of the airbrakes leaves its tube")
	_check_way(id, model, flight)


## How far the nearest finger of the left hand is above the cloth of the leg on which it lies.
func _above_leg(who: Person) -> float:
	var nearest := INF
	for finger: String in ["index", "middle", "ring", "pinky"]:
		for joint: String in ["_01_l", "_02_l", "_03_l"]:
			nearest = minf(nearest, who.above_thigh(who.placed(who.bone(finger + joint))))
	return nearest


## The lever waits for the hand, and the hand leaves it again once the airbrakes are closed.
func _check_way(id: String, model: GliderModel, flight: GliderFlight) -> void:
	var crew := model.crew
	flight.airbrakes = 0.0
	crew.settle(flight)
	flight.airbrakes = 1.0
	crew.update(flight, 0.5 * Crew.REACHES)
	_expect(crew.lever == 0.0, id + ": the lever of the airbrakes moves before the hand is there")
	for i in 30:
		crew.update(flight, 0.05)
	_expect(crew.lever == 1.0, id + ": the lever of the airbrakes doesn't follow")
	flight.airbrakes = 0.0
	for i in 100:
		crew.update(flight, 0.05)
	_expect(crew.lever == 0.0 and crew._on_brake == 0.0, id + ": the hand stays at the closed airbrakes")
