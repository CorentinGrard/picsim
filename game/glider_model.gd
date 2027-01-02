class_name GliderModel
extends Node3D
## Draws any glider from `data/shapes.csv`, the same shapes that the simulation flies, seen from outside and from
## the front seat.
##
## Built around the datum (wing leading edge at the root): x to the right, y up, z to the rear.

## As dark as leaves room for the sun: a screen shows nothing brighter than white, and real white paint is never flat.
const COLOURS := {
	white = Color(0.805, 0.805, 0.795), cream = Color(0.83, 0.76, 0.58), red = Color(0.60, 0.045, 0.035), blue = Color(0.035, 0.10, 0.36),
	yellow = Color(0.90, 0.62, 0.02), orange = Color(0.86, 0.27, 0.015), silver = Color(0.70, 0.71, 0.73), grey = Color(0.50, 0.51, 0.51),
	wood = Color(0.50, 0.29, 0.12),
	# Those of Grob.
	scarlet = Color(0.70, 0.105, 0.03), azure = Color(0.03, 0.27, 0.54),
	# The stripes of Rolladen-Schneider.
	royal = Color(0.02, 0.17, 0.60),
	# Those of the Perkoz.
	navy = Color(0.03, 0.055, 0.17), sky = Color(0.05, 0.42, 0.68),
	soot = Color(0.055, 0.060, 0.072),
	# Bare resin and glass, inside a wing.
	resin = Color(0.45, 0.39, 0.28),
}
## How far behind its front a brake at the trailing edge turns, as a part of its depth. By eye, from a photograph of the Club Libelle.
const BRAKE_TURNS := 0.40
## How dull the paint is.
const ROUGH := {wood = 0.36, metal = 0.30, glass = 0.15, late = 0.09}
## How far its surface waves, as a slope.
const WAVES := {wood = 0.012, metal = 0.010, glass = 0.0045, late = 0.0022}
## How much dust and grass sticks to the hull, by age, from 0 to 1. By eye.
const GRIME := {wood = 0.42, metal = 0.42, glass = 0.34, late = 0.18}
## How much of the ends of wings and tailplane is painted, if only those are, metres. From photographs of the Puchacz.
const CAP := 0.045
## Points along the upper edge of the windshield of an open cockpit.
const RIM := 33
## What is written on light paint, and on dark paint.
const DARK_INK := Color(0.10, 0.11, 0.14)
const LIGHT_INK := Color(0.86, 0.84, 0.76)
## Thickness of the wing compared with its chord.
const THICK := {wood = 0.155, metal = 0.16, glass = 0.165, late = 0.14}
const SHADER := preload("res://glider.gdshader")
## Ice on the wing, mm, with which the canopy would be white. Estimated: pilots lose sight within minutes.
const FROSTED := 2.0
## Water that arrives (`wets` of the readings) when drops on the canopy join and run off as often as they can: as in a
## thick cloud. By eye.
const STREAMS := 0.05
## Metres, as in drops.gdshader.
const PIECE := 0.15
## From the first eyes to those behind them in the glider with a hull of its own.
const BEHIND := Vector3(0, 0.03, 1.075)
## How far the frame of a canopy that stands on the hull reaches down below the glass, as measured on the Ka 6, metres.
const FRAME := 0.13
## How finely the edge of the canopy is kept, metres, and how many such steps its corners are round to each side.
const SILL_STEP := 0.01
const SILL_ROUND := 11

## Whether it stands on a page, which has a light of its own, instead of flying below the sky.
@export var studio := true
var cockpit: Cockpit
## Hull and cockpit of its own, if this glider has them: see `Detail`.
var detailed: Node3D
## Whether it is only for a small picture, in which nobody sees what is small in the cockpit.
var small := false
## Draws every glider from its outlines alone. For the tool that makes the detailed models from them.
static var only_outlines := false
static var _names := {}
var _eye := Vector3.ZERO
var _yarn: Array[ShaderMaterial] = []
## Everything except the wings and the yaw string: what a real cockpit replaces.
var _hull: Array[GeometryInstance3D] = []
## Closed canopy, if there is one.
var _canopy: GeometryInstance3D
## The same glass from inside, or the windshield, with the drops on it.
var _wet_glass: GeometryInstance3D
## The same from inside, with what it reflects.
var _clear_glass: GeometryInstance3D
var _seat_mirror: SeatMirror
var _glazing: Mesh
var _drops := ShaderMaterial.new()
## Whether the camera is behind that glass, and how much rain and frost there is on it, from 0 to 1.
var _behind_glass := false
var _wet := 0.0
var _frost := 0.0
var _body: Node3D
## Everything inside that stands still or moves, and the people there.
var interior: Interior
var crew: Crew
var _outside: Outside
var _marks: Marks
var _hull_paint: ShaderMaterial
## Upper edge of the windscreen of an open cockpit.
var _rim: Array[Vector3] = []
var _shape: Dictionary
var _look: Dictionary
var _rings: PackedVector4Array
var _slopes: PackedVector4Array
## The canopy that stands on the hull of an older glider, and what goes on behind it: aft, top and lower edge.
var _hood: PackedVector4Array
var _hood_slopes: PackedVector4Array
## The last cut through the hull that was asked for, and where: many ask for the same one in a row.
var _cut: HullSection
## The right side of each of them, if the hull is covered with fabric.
var _sides: Array[PackedVector2Array] = []
var _cut_at := NAN
## The lower edge of the canopy, every `SILL_STEP` metres.
var _sill: PackedFloat32Array
var _half := 7.5
var _bending: Array[ShaderMaterial] = []
## Each material with how far it rises, metres.
var _airbrakes: Array[Airbrakes] = []
## Parts that turn on a hinge: material, and how many radians for the full travel.
var _ailerons: Array[Array] = []
var _flaps: Array[Array] = []
var _elevators: Array[Array] = []
var _rudder: Array = []
var _driven := 0.0
## How many set off in each `PIECE` of that way, from 0 to 1, the newest first.
var _setting_off := PackedFloat32Array()
var _drop_time := 0.0


## Draws the glider that `flight` has chosen, instead of the one before. `panel` holds its instruments, else it has those that it
## was delivered with.
func build(flight: GliderFlight, with_cockpit := true, panel: InstrumentPanel = null) -> void:
	if _body:
		_body.free()
	for list: Array in [_yarn, _bending, _airbrakes, _ailerons, _flaps, _elevators, _rudder]:
		list.clear()
	cockpit = null
	interior = null
	crew = null
	detailed = null
	_wet_glass = null
	_clear_glass = null
	_seat_mirror = null
	_shape = flight.shape()
	_look = flight.look()
	_rings = _look.rings
	_slopes = _measure_slopes(_rings)
	_hood = _look.hood
	_hood_slopes = _measure_slopes(_hood)
	_cut = null
	_cut_at = NAN
	_sides.clear()
	var sides: PackedVector2Array = _look.sides
	var around := sides.size() / _rings.size()
	for i in _rings.size() if around > 0 else 0:
		_sides.append(sides.slice(i * around, (i + 1) * around))
	_sill.clear()
	_body = Node3D.new()
	_body.position = flight.datum()
	add_child(_body)
	_place_eye(flight.wing_shape()[0].z)
	_canopy = null
	_marks = Marks.new(_shape.id, _name_of(flight), _look.name_style, _look.name_words)
	if Detail.exists(_shape.id) and not only_outlines:
		_add_detailed_hull()
	else:
		_add_hull()
	var before := _body.get_child_count()
	_add_wings(flight)
	var wings := _body.get_children().slice(before)
	_outside = Outside.new(self, _body, _hull_paint, flight, _shape.folds)
	if _look.open:
		for first in range(0, _rim.size(), RIM):
			_outside.add_rim(_rim.slice(first, first + RIM))
	_add_tail()
	_write_on_hull(flight.wing_shape())
	if _shape.skid:
		_add_skid(flight.wheels()[0], [[0.034, -0.010, 0.035, Color(0.05, 0.05, 0.05)], [0.045, 0.035, 0.055, Color(0.36, 0.22, 0.10)]])
	elif _look.tail_skid != Vector2.ZERO and _shape.build == "wood":
		# Those without a runner have a strip against stones.
		_add_skid(flight.wheels()[0], [[0.016, -0.006, 0.012, Color(0.20, 0.035, 0.03)]])
	if _look.tail_skid != Vector2.ZERO:
		_outside.add_tail_skid(_look.tail_skid)
	_hull.clear()
	for part in _body.get_children():
		if not wings.has(part):
			_hull.append_array(part.find_children("*", "GeometryInstance3D", true, false))
			if part is GeometryInstance3D:
				_hull.append(part)
	var inside: Array[Node] = []
	if detailed:
		inside.append(detailed)
	before = _body.get_child_count()
	if not only_outlines:
		interior = Interior.new(self, _shape.id, flight.flap_settings(), flight.wheel_folds())
		crew = Crew.new(interior, _body, studio)
		interior.build(_body, crew.people, Interior.Care.FLIGHT if with_cockpit else Interior.Care.SKETCH if small else Interior.Care.PAGE)
	if with_cockpit:
		cockpit = Cockpit.new()
		_body.add_child(cockpit)
		cockpit.build(flight, self, panel if panel else Panels.as_delivered(_shape.id))
		inside.append_array(_body.get_children().slice(before))
		# Not a part of the hull, which throws a shadow.
		_drops.shader = preload("res://drops.gdshader")
		# Over the glass of the dials, and never before the clouds.
		_drops.render_priority = 10
		_wet_glass = _add(_glazing, _drops)
		_wet_glass.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_wet_glass.visible = false
		_setting_off.resize(32)
		_setting_off.fill(0.0)
		var glass := _wet_glass.get_aabb()
		_drops.set_shader_parameter("glass", Vector2(glass.position.z, glass.size.z))
		if not _look.open:
			var inner := ShaderMaterial.new()
			inner.shader = preload("res://perspex_inside.gdshader")
			inner.render_priority = 9
			var edges: PackedVector2Array = _look.glass
			var low := INF
			var high := -INF
			for ring in _rings:
				high = maxf(high, _ring(ring.x).y)
			for corner in edges:
				low = minf(low, corner.y)
			_seat_mirror = SeatMirror.new(_body, edges[0].x, edges[-1].x, maxf(high, _eye.y + 0.2))
			_body.add_child(_seat_mirror)
			inner.set_shader_parameter("seat", _seat_mirror.get_texture())
			# Most of what is there is about as high as the lower edge at the pilot.
			inner.set_shader_parameter("seat_at", Vector4(SeatMirror.WIDE, minf(sill_at(_eye.z - 0.35), low + 0.1) - 0.03, edges[0].x, edges[-1].x))
			if interior:
				inner.set_shader_parameter("front", maxf(edges[0].x + 0.16, interior.front_wall() + 0.06))
			inner.set_shader_parameter("eyes", _eye)
			if crew:
				inner.set_shader_parameter("bob", Person.BOBS[crew.people[0].who])
				inner.set_shader_parameter("face", Person.FACES[crew.people[0].who])
			inner.set_shader_parameter("worn", {wood = 0.8, metal = 0.8, glass = 0.6, late = 0.35}[_shape.build])
			_clear_glass = _add(_glazing, inner)
			_clear_glass.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			_clear_glass.visible = false
		_add_yarn(flight)
	# Lit by its own sun, which clouds dim where the glider is.
	for part: VisualInstance3D in _body.find_children("*", "VisualInstance3D", true, false):
		part.layers = 2
	if _seat_mirror:
		for thing in inside:
			var parts := thing.find_children("*", "VisualInstance3D", true, false)
			if thing is VisualInstance3D:
				parts.append(thing)
			for part: VisualInstance3D in parts:
				if part != _canopy:
					part.layers |= SeatMirror.LAYER
	_show_controls(flight)


## The name of the glider that `flight` has chosen.
static func _name_of(flight: GliderFlight) -> String:
	if _names.is_empty():
		for glider: Dictionary in flight.gliders():
			_names[glider.id] = glider.name
	return _names[flight.shape().id]


## Transform of the pilot's eye, before looking around, relative to the centre of gravity.
func eye() -> Vector3:
	return _body.position + _eye


## Where the eyes of everybody are, from the datum. The first ones are those of the camera.
func eyes() -> Array[Vector3]:
	var found: Array[Vector3] = [_eye]
	if _shape.seats > 1:
		if _side_by_side() > 0.0:
			found.append(_eye * Vector3(-1, 1, 1))
		elif detailed:
			found.append(_eye + BEHIND)
		else:
			var aft: float = maxf(_look.glass[-1].x - 0.34, _eye.z + 0.95) if _look.eyes.size() < 2 else _look.eyes[1]
			# Higher than the one in front where the canopy leaves room for it, as in the Blaník.
			found.append(Vector3(_eye.x, clampf(_ring(aft).y - 0.15, _eye.y, _eye.y + 0.12), aft))
	return found


func is_open() -> bool:
	return _look.open


## Where the frame of the canopy crosses it.
func posts() -> PackedVector2Array:
	return _look.posts


## "wood", "metal", "glass" or "late".
func build_kind() -> String:
	return _shape.build


## Where the hull begins.
func first_ring() -> float:
	return _rings[0].x


## Whether the camera is in the pilot's head, and whether that head sits in a real cockpit, which needs no other
## around it. The hull then only throws its shadow.
func set_inside(is_inside: bool, real_cockpit := false) -> void:
	if crew:
		crew.people[0].set_inside(is_inside)
		crew.set_shown(not (is_inside and real_cockpit))
		interior.set_shown(not (is_inside and real_cockpit))
	# Seen from inside, it is another one. A head in a headset may go through it.
	if _canopy:
		_canopy.visible = not is_inside
	_behind_glass = is_inside and not real_cockpit
	if _clear_glass:
		if _behind_glass and not _clear_glass.visible:
			_seat_mirror.take()
		_clear_glass.visible = _behind_glass
	for part in _hull:
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if is_inside and real_cockpit else GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	if cockpit:
		cockpit.set_shown(is_inside, real_cockpit)


## Middle, half width and half height of the hull at a distance aft of the datum.
func hull_at(aft: float) -> Vector3:
	var r := _ring(aft)
	return Vector3((r.y + r.z) / 2.0, r.w, (r.y - r.z) / 2.0)


## The hull, cut across at that distance aft of the datum.
func section_at(aft: float) -> HullSection:
	if aft == _cut_at:
		return _cut
	var r := _along(_rings, _slopes, aft)
	var tall := maxf(r.y - r.z, 0.001)
	if not _sides.is_empty():
		# As the simulation places them: closer to each other near the nose.
		var along := pow(clampf(inverse_lerp(_rings[0].x, _rings[-1].x, aft), 0.0, 1.0), 1.0 / 1.5) * (_rings.size() - 1)
		var after := clampi(ceili(along), 1, _rings.size() - 1)
		var between := clampf(inverse_lerp(_rings[after - 1].x, _rings[after].x, aft), 0.0, 1.0)
		_cut = FabricSection.new(_sides[after - 1], _sides[after], between, _look.sides_middle, r.z, tall, maxf(r.w, 0.0005))
		_cut_at = aft
		return _cut
	# Round at the tip of the nose, and again along the tail boom.
	var own := smoothstep(0.0, 0.7, aft - _rings[0].x) * (1.0 - smoothstep(0.3, 2.6, aft - _look.glass[-1].x))
	var shape: Vector3 = _look.section
	var s := HullSection.new()
	s.wide = maxf(r.w, 0.0005)
	s.under = tall * lerpf(0.5, shape.x, own)
	s.over = tall - s.under
	s.waist = r.z + s.under
	var flat: float = 4.5 * _look.boxy * smoothstep(0.0, 0.9, aft - _rings[0].x)
	s.above = lerpf(2.15, shape.y, own) + flat
	s.below = lerpf(2.15, shape.z, own) + flat
	if _hooded(aft):
		var over := _along(_hood, _hood_slopes, aft)
		s.put_hood(over.z, maxf(over.y, r.y), _look.hood_power)
	_cut = s
	_cut_at = aft
	return s


func _hooded(aft: float) -> bool:
	return not _hood.is_empty() and aft >= _hood[0].x and aft <= _hood[-1].x


## Height of the lower edge of the canopy, or of the opening.
func sill_at(aft: float) -> float:
	var glass: PackedVector2Array = _look.glass
	if _look.open:
		return _ring(aft).y - 0.11 * smoothstep(glass[0].x, glass[0].x + 0.08, aft) * (1.0 - smoothstep(glass[1].x - 0.08, glass[1].x, aft))
	if _hooded(aft):
		return section_at(aft).crease
	if _sill.is_empty():
		# Its corners are round: each point is a mean of what is near, and more of what is nearest.
		for i in ceili((glass[-1].x - glass[0].x) / SILL_STEP) + 2:
			var sum := 0.0
			for k in range(-SILL_ROUND, SILL_ROUND + 1):
				sum += _straight_sill(glass, glass[0].x + (i + k) * SILL_STEP) * (1.0 + cos(PI * k / SILL_ROUND))
			_sill.append(sum / (2.0 * SILL_ROUND))
	var at := clampf((aft - glass[0].x) / SILL_STEP, 0.0, _sill.size() - 1.001)
	return lerpf(_sill[int(at)], _sill[int(at) + 1], at - int(at))


## The same, straight on beyond both ends of the canopy.
func _sill_beyond(aft: float) -> float:
	var glass: PackedVector2Array = _look.glass
	var end := clampf(aft, glass[0].x, glass[-1].x)
	if aft == end:
		return sill_at(aft)
	var inner := end + signf(end - aft) * 0.02
	return sill_at(end) + (sill_at(end) - sill_at(inner)) / (end - inner) * (aft - end)


## From corner to corner, and straight on beyond the ends.
static func _straight_sill(glass: PackedVector2Array, aft: float) -> float:
	var i := 0
	while i < glass.size() - 2 and aft > glass[i + 1].x:
		i += 1
	return lerpf(glass[i].y, glass[i + 1].y, inverse_lerp(glass[i].x, glass[i + 1].x, aft))


## Lower edge of the canopy.
func edge() -> PackedVector2Array:
	return _look.glass


## Whether wheels have fairings: not on older gliders.
func has_covers() -> bool:
	return _shape.build in ["glass", "late", "metal"]


## How far that of a main wheel that does not fold reaches below the hull, and that of the nose wheel, metres.
func covers() -> Vector2:
	return _look.fairings


## The doors of a main wheel that folds: from and to, aft of its middle, and how deep they hang. Zero if nobody has measured them.
func doors() -> Vector3:
	return _look.doors


## Where the rudder starts.
func hull_end() -> float:
	return _stern()


## Behind this, a wheel is that of the tail.
func tail_from() -> float:
	return _look.glass[-1].x + 2.0


## Where the canopy ends, or the opening of the cockpit.
func glass_ends() -> float:
	return _look.glass[-1].x


func update(readings: Dictionary, instruments: Dictionary, flight: GliderFlight, delta: float) -> void:
	if crew:
		crew.update(flight, delta)
	if cockpit:
		cockpit.update(readings, instruments, flight)
		var yarn := flight.yarn()
		for material in _yarn:
			material.set_shader_parameter("points", yarn)
	_outside.update(flight, delta)
	_show_controls(flight)
	_show_drops(readings, delta)


## Lets rain and frost gather on the canopy, and dry again.
func _show_drops(readings: Dictionary, delta: float) -> void:
	if not _wet_glass:
		return
	_wet = readings.get("wet", 0.0)
	_frost = clampf(readings.get("ice", 0.0) / FROSTED, 0.0, 0.9)
	# Drops that ran off while nobody looked must not come back.
	var wets: float = readings.get("wets", 0.0)
	var arrives := minf(wets / STREAMS, 1.0)
	var fast: float = readings.airspeed / 100.0
	var driven := _driven + delta * (0.03 + 0.25 * fast * fast)
	for i in mini(floori(driven / PIECE) - floori(_driven / PIECE), _setting_off.size()):
		_setting_off.insert(0, 0.0)
		_setting_off.resize(_setting_off.size() - 1)
	_setting_off[0] = _wet * arrives
	_driven = fmod(driven, 6000.0 * PIECE)
	_drop_time = fmod(_drop_time + delta * arrives, 1000.0)
	_wet_glass.visible = _behind_glass and (_wet > 0.005 or _frost > 0.01)
	if not _wet_glass.visible:
		return
	_drops.set_shader_parameter("wet", _wet)
	_drops.set_shader_parameter("frost", _frost)
	_drops.set_shader_parameter("driven", _driven)
	_drops.set_shader_parameter("setting_off", _setting_off)
	_drops.set_shader_parameter("time", _drop_time)
	var light := get_world_3d().environment.ambient_light_color if get_world_3d().environment else Color.WHITE
	_drops.set_shader_parameter("above", Vector3(light.r, light.g, light.b))
	_drops.set_shader_parameter("below", 0.35 * Vector3(light.r, light.g, light.b))


func _show_controls(flight: GliderFlight) -> void:
	var bent := flight.bent()
	for material in _bending:
		material.set_shader_parameter("bent_left", bent[0])
		material.set_shader_parameter("bent_right", bent[1])
	for part in _flaps:
		part[0].set_shader_parameter("turned", -deg_to_rad(flight.flaps * part[1] + part[2] * flight.airbrakes))
	var droop := flight.droop() if not _ailerons.is_empty() else 0.0
	var travel: Vector2 = _shape.aileron_travel
	for part in _ailerons:
		# The one that rises moves further than the one that goes down.
		var up: float = flight.aileron * part[1]
		part[0].set_shader_parameter("turned", deg_to_rad((travel.x if up > 0.0 else travel.y) * up - droop))
	for part in _elevators:
		part[0].set_shader_parameter("turned", part[1] * flight.elevator)
	if not _rudder.is_empty():
		_rudder[0].set_shader_parameter("turned", -deg_to_rad(28.0) * flight.rudder)
	for brakes in _airbrakes:
		brakes.move(flight.airbrakes)


## `wing`: where the leading edge is at the root.
func _place_eye(wing: float) -> void:
	var glass: PackedVector2Array = _look.glass
	var last := glass[-1].x
	if _look.open:
		# The head is as high as the wing, so in front of it.
		_eye = Vector3(-_side_by_side(), _ring(last).y + 0.17, minf(last - 0.10, wing - 0.20))
	else:
		var back := last - (0.34 if _shape.seats > 1 else 0.29)
		var beside := _side_by_side()
		if _shape.seats > 1 and beside == 0.0:
			back -= 1.08
		# Room for the board and the legs.
		back = maxf(back, glass[0].x + 0.72) if _look.eyes.is_empty() else _look.eyes[0]
		_eye = Vector3(-beside, _ring(back).y - (0.15 if _shape.seats > 1 else 0.125), back)


## Distance of each seat from the middle where two people sit side by side: in the widest hulls.
func _side_by_side() -> float:
	var wide := 0.0
	for r in _rings:
		wide = maxf(wide, r.w)
	return 0.25 if _shape.seats > 1 and wide > 0.45 else 0.0


# --- Hull -----------------------------------------------------------------------------------------------

func _add_detailed_hull() -> void:
	var paint := _painted(_look.paint[0])
	_hull_paint = paint
	paint.set_shader_parameter("seam_at", -1.0)
	if "s" in _look.trim:
		# From the tip of the nose to the wing, as on many of them.
		paint.set_shader_parameter("band_from", Vector3(-2.45, -0.166, -0.156))
		paint.set_shader_parameter("band_to", Vector3(0.02, -0.100, -0.038))
	var trim := _painted(_look.paint[2])
	trim.set_shader_parameter("seam_at", -1.0)
	var clear := _perspex()
	detailed = Detail.open(_shape.id, {paint = paint, trim = trim, glass = clear, rubber = _plain(Color(0.05, 0.05, 0.052), 0.8)})
	_body.add_child(detailed)
	_canopy = detailed.find_child("glass")
	_canopy.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_glazing = (_canopy as MeshInstance3D).mesh


## Distance aft, top, bottom and half width.
func _ring(aft: float) -> Vector4:
	var found := _along(_rings, _slopes, aft)
	if _hooded(aft):
		found.y = maxf(found.y, _along(_hood, _hood_slopes, aft).y)
	return found


## The smooth curve through these rings.
static func _along(rings: PackedVector4Array, slopes: PackedVector4Array, aft: float) -> Vector4:
	if aft <= rings[0].x:
		return rings[0]
	if aft >= rings[-1].x:
		return rings[-1]
	# Against the root of the distance from the nose, where a round one is a straight line.
	var low := _ring_before(rings, aft)
	var from := sqrt(rings[low].x - rings[0].x)
	var step := sqrt(rings[low + 1].x - rings[0].x) - from
	var t := (sqrt(aft - rings[0].x) - from) / step
	var found := rings[low] * ((1.0 + 2.0 * t) * (1.0 - t) * (1.0 - t)) + slopes[low] * (step * t * (1.0 - t) * (1.0 - t)) \
		+ rings[low + 1] * (t * t * (3.0 - 2.0 * t)) + slopes[low + 1] * (step * t * t * (t - 1.0))
	found.x = aft
	return found


## How fast the hull changes at each ring, for smooth curves between them.
static func _measure_slopes(rings: PackedVector4Array) -> PackedVector4Array:
	var slopes := PackedVector4Array()
	if rings.is_empty():
		return slopes
	slopes.resize(rings.size())
	var along := func(i: int) -> float: return sqrt(rings[i].x - rings[0].x)
	var between := func(i: int) -> Vector4: return (rings[i + 1] - rings[i]) / (along.call(i + 1) - along.call(i))
	var last := rings.size() - 1
	slopes[0] = between.call(0)
	slopes[last] = between.call(last - 1)
	for i in range(1, last):
		var before: float = along.call(i) - along.call(i - 1)
		var after: float = along.call(i + 1) - along.call(i)
		slopes[i] = (between.call(i - 1) * after + between.call(i) * before) / (before + after)
	return slopes


## The last ring in front of this place that has another behind it.
static func _ring_before(rings: PackedVector4Array, aft: float) -> int:
	var low := 0
	var high := rings.size() - 1
	while high - low > 1:
		var middle := (low + high) >> 1
		if rings[middle].x <= aft:
			low = middle
		else:
			high = middle
	return low


## Where the hull ends and the rudder starts.
func _stern() -> float:
	var fin: PackedVector2Array = _look.fin
	if fin.size() < 4 or _look.rudder_above:
		return _rings[-1].x
	# Half way up the hull, where the hinge may already lean back.
	var foot := _hinge_foot()
	var top := fin[2].lerp(fin[1], _look.rudder)
	var r := _ring(foot.x)
	return minf(lerpf(foot.x, top.x, inverse_lerp(foot.y, top.y, (r.y + r.z) / 2.0)) + 0.01, _rings[-1].x)


func _hinge_foot() -> Vector2:
	var fin: PackedVector2Array = _look.fin
	var aft: float = lerpf(fin[3].x, fin[0].x, _look.rudder)
	if _look.rudder_above:
		return Vector2(aft, fin[3].y - 0.02)
	# Goes on from the lower side of the hull, and may rise from there.
	return Vector2(aft, minf(fin[3].y, _ring(aft).z + (0.012 if _fin_corners().y > 0.0 else 0.02)))


## Radius of the corners at the top of the fin and at the foot of the rudder. Plastic ones that nobody has measured have the
## usual small ones.
func _fin_corners() -> Vector2:
	var known: Vector2 = _look.corners
	return known if known != Vector2.ZERO or _shape.build in ["wood", "metal"] else Vector2(0.03, 0.03)


func _add_hull() -> void:
	var glass: PackedVector2Array = _look.glass
	var from := glass[0].x
	var to := glass[-1].x
	# Rings, closer where the edge of the canopy moves fast.
	var at: Array[float] = []
	var stern := _stern()
	for r in _rings:
		if r.x < stern - 0.01:
			at.append(r.x)
	at.append(stern)
	for r in _hood:
		at.append(r.x)
	for i in glass.size() - 1:
		var steps := clampi(ceili(maxf(glass[i + 1].x - glass[i].x, absf(glass[i + 1].y - glass[i].y)) / 0.025), 4, 60)
		for k in steps + 1:
			at.append(lerpf(glass[i].x, glass[i + 1].x, k / float(steps)))
	var posts: PackedVector2Array = _look.posts
	for post in posts:
		at.append(post.x - post.y)
		at.append(post.x + post.y)
	if _look.open:
		for k in 9:
			at.append(from + 0.01 * k)
			at.append(to - 0.01 * k)
	else:
		# For the seam around the canopy, which goes over the top beyond both ends.
		for k in range(1, 8):
			at.append(from - 0.01 * k)
			at.append(to + 0.01 * k)
		# There the edge comes down the sides fastest.
		for k in range(2, 11):
			at.append(from + 0.0006 * k * k)
			at.append(to - 0.0006 * k * k)
	at.sort()
	var rings: Array[float] = [at[0]]
	for aft in at:
		if aft - rings[-1] > 0.0015:
			rings.append(aft)

	var shell := Shell.new()
	var panes := Shell.new()
	var long := rings[-1] - rings[0]
	for i in rings.size():
		var aft := rings[i]
		var glazed := aft >= from - 0.0005 and aft <= to + 0.0005
		_add_ring(shell, aft, sill_at(aft) if glazed or _hooded(aft) else INF, false, (aft - rings[0]) / long)
		if i > 0:
			shell.join_last_two()
	shell.close(Vector3.BACK)
	# What stands on the hull behind the glass.
	var hood := Shell.new()
	var behind := rings.filter(func(aft: float) -> bool: return _hooded(aft) and aft >= to - 0.0005)
	for i in behind.size():
		_add_ring(hood, behind[i], sill_at(behind[i]), true, (behind[i] - rings[0]) / long)
		if i > 0:
			hood.join_last_two()
	if not _look.open:
		var before := -INF
		for aft in rings:
			if aft < from - 0.0005 or aft > to + 0.0005:
				continue
			var framed := false
			for post in posts:
				framed = framed or absf((aft + before) / 2.0 - post.x) < post.y
			if before > -INF:
				var skin := shell if framed else panes
				for ring: float in [before, aft]:
					_add_ring(skin, ring, sill_at(ring), true, (ring - rings[0]) / long)
				skin.join_last_two()
			before = aft
	var paint := _painted(_look.paint[0])
	_hull_paint = paint
	# The frame of a canopy that stands on the hull is a part of the hull, with the glass in it.
	paint.set_shader_parameter("seam_at", FRAME if _look.hooded else 0.03)
	if _shape.build in ["glass", "late"] or _look.inlet > 0.0:
		# The tip itself is a point, so the hole is a little behind it.
		paint.set_shader_parameter("inlet", Vector3(rings[0], (_rings[0].y + _rings[0].z) / 2.0, _look.inlet if _look.inlet > 0.0 else 0.014))
	var engine: Vector2 = _look.engine
	if engine.y > engine.x:
		# Doors over an engine are as wide as the back of the hull is fairly flat.
		var half := func(aft: float) -> float: return minf(0.15, 0.66 * _ring(aft).w)
		paint.set_shader_parameter("engine", Vector4(engine.x, engine.y, half.call(engine.x), half.call(engine.y)))
		paint.set_shader_parameter("engine_slots", _look.engine_slots.size())
		paint.set_shader_parameter("engine_slot", _look.engine_slots)
	if _look.window.size() == 4:
		paint.set_shader_parameter("windowed", true)
		paint.set_shader_parameter("window", _look.window)
	if "n" in _look.trim:
		paint.set_shader_parameter("nose_to", _nose_to())
		paint.set_shader_parameter("nose_top", _ring(from).y)
		var point: Vector4 = _look.nose_point
		if point != Vector4.ZERO:
			paint.set_shader_parameter("nose_to", point.x)
			paint.set_shader_parameter("nose_point", Vector3(point.z, -point.w if point.w > 0.0 else 0.22, point.y - point.x))
	elif "p" in _look.trim:
		paint.set_shader_parameter("nose_to", _rings[0].x + 0.11)
		paint.set_shader_parameter("nose_lean", 0.0)
	paint.set_shader_parameter("stripe", "s" in _look.trim)
	var stripe := _stripe(_look.stripe)
	if not stripe.is_empty():
		paint.set_shader_parameter("stripe_bends", stripe.size())
		if _look.second_colour:
			paint.set_shader_parameter("second_stripe", true)
			paint.set_shader_parameter("second_colour", COLOURS[_look.second_colour])
		paint.set_shader_parameter("stripe_at", stripe + _stripe(_look.second_stripe))
		paint.set_shader_parameter("stripe_twice", "d" in _look.trim)
		_turn_stripe(paint, stripe[-1].z)
		if _look.stripe_colour:
			paint.set_shader_parameter("stripe_other", true)
			paint.set_shader_parameter("stripe_colour", COLOURS[_look.stripe_colour])
		if "n" in _look.trim and glass.size() > 1:
			# As the front edge of the canopy.
			paint.set_shader_parameter("nose_lean", (glass[1].x - glass[0].x) / maxf(_ring(from).y - glass[1].y, 0.05))
	var mesh := shell.commit()
	_add(mesh, paint)
	if not behind.is_empty():
		_add(hood.commit(), paint)
	var clear := _perspex()
	if _look.open:
		_add_windshield(clear)
	else:
		var glazing := panes.commit()
		_canopy = _add(glazing, clear)
		_glazing = glazing


## A stripe along the hull, smooth between the places that are `known`: aft, up, half its width.
func _stripe(known: PackedVector3Array) -> PackedVector3Array:
	const BENDS := 12
	var found := PackedVector3Array()
	if known.size() < 2:
		return found
	for i in BENDS:
		var at := i * (known.size() - 1) / float(BENDS - 1)
		var k := mini(int(at), known.size() - 2)
		found.append(known[k].cubic_interpolate(known[k + 1], known[maxi(k - 1, 0)], known[mini(k + 2, known.size() - 1)], at - k))
		found[i].z = maxf(found[i].z, 0.0)
	return found


## Height and half the width of a stripe, this far aft.
func _along_stripe(stripe: PackedVector3Array, aft: float) -> Vector2:
	var i := 1
	while i < stripe.size() - 1 and aft >= stripe[i].x:
		i += 1
	var there := stripe[i - 1].lerp(stripe[i], inverse_lerp(stripe[i - 1].x, stripe[i].x, aft))
	return Vector2(there.y, there.z)


## Turns the stripe of the hull up the fin, where it ends at the hinge of the rudder.
func _turn_stripe(paint: ShaderMaterial, wide: float) -> void:
	if not "f" in _look.trim:
		return
	var fin: PackedVector2Array = _look.fin
	var foot := _hinge_foot()
	var top := fin[2].lerp(fin[1], _look.rudder)
	var leans := (top.x - foot.x) / (top.y - foot.y)
	paint.set_shader_parameter("stripe_up", Vector3(foot.x - foot.y * leans - 0.8 * wide, leans, wide))


## Where the paint of the nose ends, at the height of the front of the canopy.
func _nose_to() -> float:
	return _rings[0].x + 0.35 if _look.open else _look.glass[0].x - 0.03


## Points around the hull. `above`: from one edge of the canopy over the top to the other; else, below it.
func _add_ring(skin: Shell, aft: float, sill: float, above: bool, along: float) -> void:
	var parts := 48 if above else 72
	var r := _ring(aft)
	var reach := clampf(0.2 * (aft - _rings[0].x), 0.002, 0.02)
	# Not beyond either end, where there is nothing to compare with.
	var ends := [maxf(aft - reach, _rings[0].x), minf(aft + reach, _rings[-1].x)]
	if _hooded(aft):
		ends = [maxf(aft - reach, _hood[0].x), minf(aft + reach, _hood[-1].x)]
	var step := maxf(ends[1] - ends[0], 0.001)
	var ahead := section_at(ends[0])
	var behind := section_at(ends[1])
	var here := section_at(aft)
	var changes := PackedVector3Array()
	for arc in 3:
		changes.append((behind.size(arc) - ahead.size(arc)) / step)
	var edge := here.angle_at(sill) if sill < r.y else PI / 2.0
	var glass: PackedVector2Array = _look.glass
	var seam: bool = not above and not _look.open and aft > glass[0].x - 0.075 and aft < glass[-1].x + 0.075
	var line := _sill_beyond(aft) if seam else sill
	var climbs := (_sill_beyond(aft + 0.004) - _sill_beyond(aft - 0.004)) / 0.008 if seam else 0.0
	var fabric := here as FabricSection
	var turns := fabric.turns() if fabric and not above else PackedFloat32Array()
	if not turns.is_empty():
		parts = turns.size() - 1
	skin.start()
	for k in parts + 1:
		var part := k / float(parts)
		var angle := lerpf(edge, PI - edge, part) if above else lerpf(PI - edge, TAU + edge, part)
		var point: Vector2
		var normal: Vector3
		if fabric:
			if not above:
				# Always along the battens behind the canopy, and closer together below it.
				angle = turns[k]
				if angle > TAU:
					angle = TAU + (angle - TAU) * edge / (PI / 2.0)
				elif angle < PI:
					angle = PI - (PI - angle) * edge / (PI / 2.0)
			point = fabric.point(angle)
			var out := fabric.outwards(angle)
			normal = Vector3(out.x, out.y, -out.dot(behind.point(angle) - ahead.point(angle)) / step)
		else:
			var arc := here.arc_at(angle)
			if here.hooded and (k == 0 or k == parts):
				# The crease belongs to both, and shows as one.
				arc = HullSection.Arc.HOOD if above else HullSection.Arc.ABOVE
			var at := here.part(angle, arc)
			var of := here.size(arc)
			var across := here.normal(at, arc)
			var change := changes[arc]
			normal = Vector3(across.x, across.y, -(across.x * at.x * change.x + across.y * (change.z + at.y * change.y)))
			point = Vector2(at.x * of.x, of.z + at.y * of.y)
		var height := point.y
		# Without a canopy, nowhere near its edge.
		var below := sill - height if sill < r.y + 0.001 and not above and not _look.hooded else 1.0
		normal = normal.normalized()
		if seam:
			# Along the skin: where the edge goes over the top, the height alone says nothing.
			var way := Vector3(0, -1.0, climbs)
			below = (line - height) / maxf((way - normal * normal.dot(way)).length(), 0.1)
			if _look.hooded:
				# Its frame ends at the rear of the glass, and slants up to the top of the hull in front.
				var front := 0.7 * (glass[0].x + 0.05 - 0.9 * (height - line + FRAME) - aft)
				below = FRAME + maxf(below - FRAME, maxf(front, aft - glass[-1].x + 0.03))
		skin.add(Vector3(point.x, height, aft), normal, Vector2(along, (height - r.z) / maxf(r.y - r.z, 0.01)), Vector2(below, 0))


## Clear acrylic glass, seen from outside.
func _perspex() -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = preload("res://perspex.gdshader")
	material.set_shader_parameter("studio", studio)
	return material


func _add_windshield(material: Material) -> void:
	var glass: PackedVector2Array = _look.glass
	var skin := Shell.new()
	_rim.clear()
	var beside := _side_by_side()
	# One for each, where two people sit side by side.
	var middles: Array[float] = [0.0]
	if beside > 0.0:
		middles = [-beside, beside]
	for middle in middles:
		for row in 7:
			var up := row / 6.0
			skin.start()
			for k in RIM:
				var turn := lerpf(-1.25, 1.25, k / (RIM - 1.0))
				# Highest in the middle, with round corners.
				var tall := 0.19 * up * (0.42 + 0.58 * cos(turn)) * pow(maxf(1.0 - pow(absf(turn) / 1.25, 5.0), 0.0), 0.4)
				var foot := glass[0].x + 0.20 - 0.20 * cos(turn)
				var r := _ring(foot)
				var across := middle + sin(turn) * (r.w * 0.80 if beside == 0.0 else 0.20)
				var base := (r.y + r.z) / 2.0 + (r.y - r.z) / 2.0 * sqrt(maxf(1.0 - 0.6 * pow(sin(turn), 4.0), 0.0)) if beside == 0.0 else section_at(foot).upper_at(across)
				var at := Vector3(middle + (across - middle) * (1.0 - 0.75 * tall), base - 0.01 + tall, foot + 0.45 * tall)
				skin.add(at, Vector3(sin(turn), 0.5, -cos(turn)).normalized(), Vector2.ZERO, Vector2.ONE)
				if row == 6:
					_rim.append(at)
			if row > 0:
				skin.join_last_two()
		skin.shut()
	var glazing := skin.commit()
	_add(glazing, material)
	_glazing = glazing


# --- Wings ----------------------------------------------------------------------------------------------

func _add_wings(flight: GliderFlight) -> void:
	var wing := flight.wing_shape()
	_half = wing[-1].x
	var known: PackedVector2Array = _look.thick
	var thick: float = THICK[_shape.build] if known.is_empty() else known[0].y
	var rises: PackedVector2Array = _look.rises
	var braced: bool = not _look.strut.is_empty()
	var height := func(out: float) -> float:
		for i in rises.size() - 1:
			if out <= rises[i + 1].x:
				return lerpf(rises[i].y, rises[i + 1].y, inverse_lerp(rises[i].x, rises[i + 1].x, out))
		return rises[-1].y
	# On top of the hull, or through its sides.
	var over := 0.5 * thick * wing[0].y > _ring(0.35 * wing[0].y).y - 0.03
	var root := 0.0 if over else 0.86 * _ring(wing[0].y).w
	var side := 0.0 if over else _ring(0.25 * wing[0].y).w
	# The outer end is round, or goes on in a winglet.
	var tip := _half * (0.955 if _look.round_tips else 0.999 if _look.winglet > 0.0 else 0.992)
	# How far the ends are turned down, and from where on.
	const DROOP := 0.10
	var droops := _half - 0.42
	# The same for a lip along the edge: how wide it is, and how far down it goes at the rear.
	const LIP := 0.05
	const LIP_DEEP := 0.085

	# Sections at every place where something starts or ends, and enough others to bend smoothly.
	var brakes: Vector2 = _shape.airbrakes
	var rear := _trailing_edge(side + 0.12)
	var places: Array[float] = [root, brakes.x, brakes.y, tip]
	for part: Array in rear:
		places.append_array([part[0], part[1]])
	for w in wing:
		places.append(w.x)
	for r in rises:
		places.append(r.x)
	for i in 25:
		places.append(lerpf(root, tip, i / 24.0))
	for i in 7:
		places.append(lerpf(tip, _half, sin(i / 6.0 * PI / 2.0)))
	if _look.tips_down:
		for i in 9:
			places.append(lerpf(droops, tip, i / 9.0))
	if _look.tips_lip:
		for i in 7:
			places.append(_half - LIP * (1.0 - i / 7.0))
	places.sort()

	var modern: bool = _shape.build in ["glass", "late"]
	for hand: float in [-1.0, 1.0]:
		var section := func(out: float) -> Section:
			var w := wing[-1]
			for i in wing.size() - 1:
				if out <= wing[i + 1].x:
					w = wing[i].lerp(wing[i + 1], inverse_lerp(wing[i].x, wing[i + 1].x, out))
					break
			var s := Section.new()
			s.chord = w.y
			s.thick = thick * lerpf(1.0, 0.85, out / _half)
			for i in known.size():
				if i == known.size() - 1 or out < known[i + 1].x * _half:
					s.thick = known[i].y if i == known.size() - 1 else lerpf(known[i].y, known[i + 1].y, clampf(inverse_lerp(known[i].x, known[i + 1].x, out / _half), 0.0, 1.0))
					break
			s.camber = 0.03
			s.laminar = modern
			var edge := w.z
			if out > tip and _look.winglet == 0.0:
				# Rounded ends, more or less.
				var left := sqrt(maxf(1.0 - pow((out - tip) / (_half - tip), 2.0), 0.0))
				var kept := lerpf(0.10 if _look.round_tips else 0.93 if _look.tips_lip else 0.80, 1.0, left)
				edge += 0.45 * s.chord * (1.0 - kept)
				s.chord *= kept
				s.thick *= lerpf(0.55 if _look.tips_down else 0.25, 1.0, left)
			s.at = Vector3(hand * out, height.call(out), edge)
			s.up = Vector3.UP
			s.pitch = deg_to_rad(w.w)
			if _look.tips_lip and out > _half - LIP:
				var down := (out - _half + LIP) / LIP
				s.pitch += asin(LIP_DEEP / s.chord) * pow(down, 1.5)
				s.up = Vector3(hand * sin(0.5 * down), cos(0.5 * down), 0)
			if _look.tips_down and out > droops:
				var down := (out - droops) / (_half - droops)
				s.at.y -= DROOP * pow(down, 2.4)
				s.up = Vector3(-hand * -1.0 * sin(0.62 * pow(down, 1.4)), cos(0.62 * pow(down, 1.4)), 0)
			return s
		var paint := func(cut: bool) -> ShaderMaterial:
			var material := _painted(_look.paint[1])
			if "t" in _look.trim:
				material.set_shader_parameter("tips_from", _look.tips * _half)
				material.set_shader_parameter("tips_lined", "i" in _look.trim)
			elif "k" in _look.trim:
				material.set_shader_parameter("tips_from", _half - CAP)
			if "w" in _look.trim:
				var before: Vector3 = section.call(0.90 * _half).point(0.0, 0.5)
				var after: Vector3 = section.call(0.96 * _half).point(0.0, 0.5)
				material.set_shader_parameter("patch", Vector4(0.90 * _half, 0.96 * _half, before.z, after.z))
			if "g" in _look.trim:
				# Without the round tips.
				var inner: Vector3 = section.call(0.0).point(0.0, 0.5)
				var outer: Vector3 = section.call(0.9 * _half).point(0.0, 0.5)
				material.set_shader_parameter("patch", Vector4(0.0, _half, inner.z, lerpf(inner.z, outer.z, 1.0 / 0.9)))
				material.set_shader_parameter("tips_from", _half - CAP)
			material.set_shader_parameter("half_span", _half)
			material.set_shader_parameter("seam_at", 0.0 if cut else -1.0)
			_bending.append(material)
			return material
		var between := func(from: float, to: float) -> Array[Section]:
			var found: Array[Section] = [section.call(from)]
			for out in places:
				if out > from + 0.002 and out < to - 0.002:
					found.append(section.call(out))
			found.append(section.call(to))
			return found
		var fixed: ShaderMaterial = paint.call(true)
		var skin := Shell.new()
		skin.goes_on = true
		# As a part of the hull, in its colour.
		var corner := Shell.new()
		var other: bool = _look.paint[0] != _look.paint[1]
		var joint := Fairings.new(self).add_wing_root(corner, section, hand, rear[0][0], 1.0 if modern else 0.55, 0.0015 if other else 0.0)
		_add(corner.commit(), _hull_paint if other else fixed)
		if modern:
			fixed.set_shader_parameter("tape_at", joint + 0.01)
		if hand < 0.0:
			# Below the left wing, half way out, with the head at the leading edge.
			var here: Section = section.call(0.55 * _half)
			var further: Section = section.call(0.60 * _half)
			var free := 1.0
			for part: Array in rear:
				if part[0] < 0.65 * _half and part[1] > 0.50 * _half:
					free = minf(free, minf(part[2], part[3]))
			var high := 0.62 * free * here.chord / Marks.CAPITALS
			var behind := (further.point(0.5 * free, 0.5).z - here.point(0.5 * free, 0.5).z) / (0.05 * _half)
			_marks.lay(fixed, [["letters", 0.55 * _half, here.point(0.5 * free, 0.5).z, behind, high, _ink(_look.paint[1])]], true)
		var whole_from := root
		for part: Array in rear + [[_half, _half]]:
			if part[0] - whole_from > 0.005:
				_add_foil(skin, between.call(whole_from, part[0]), 0.0, 1.0)
			if part.size() > 2:
				var sections: Array[Section] = between.call(part[0], part[1])
				_add_foil(skin, sections, 0.0, 1.0, [], _cuts(sections, part), _lip(part))
			whole_from = part[1]
		if _look.winglet > 0.0:
			_add_foil(skin, _winglet(section.call(_half), hand, rises[-2].angle_to_point(rises[-1])), 0.0, 1.0)
		_add(skin.commit(), fixed)
		for part: float in _look.bumps:
			_add_bump(section, hand, part * _half, rear, fixed)
		if _look.tips_down:
			_add_tip_wheel(section.call(_half - 0.075), hand)
		for part: Array in rear:
			var material: ShaderMaterial = paint.call(true)
			var sections: Array[Section] = between.call(part[0] + 0.004, part[1] - 0.004)
			var starts := _hinges(sections, part)
			var piece := Shell.new()
			# A brake turns around a line behind its front, which rises above the wing.
			var into := _lip(part) if part[4] == "brake" else 0.0
			_add_foil(piece, sections, 0.0, 1.0, starts, [], into)
			_add(piece.commit(), material)
			if part[4] in ["brake", "both"]:
				_add(_brake_bay(sections, _cuts(sections, part), _lip(part)).commit(), _inside("resin", 0.6))
			if part[4] == "both":
				_add(_brake_shaft(sections, _cuts(sections, part), _lip(part)).commit(), _inside("silver", 0.4))
				# A plate in front of the flap turns around its rear edge, until both stand in one line.
				var plate: ShaderMaterial = paint.call(false)
				_add(_brake_plate(sections, _shape.brake_place, starts).commit(), plate)
				_hang(plate, sections[0].point(starts[0], 1.0), sections[-1].point(starts[-1], 1.0), hand)
				_flaps.append([plate, 0.0, 80.0])
			elif part[4] == "aileron" and "a" in _look.trim:
				material.set_shader_parameter("tips_from", lerpf(part[0], part[1], 0.67))
			_hang(material, sections[0].point(lerpf(starts[0], 1.0, into), 0.5), sections[-1].point(lerpf(starts[-1], 1.0, into), 0.5), hand)
			match part[4]:
				"aileron":
					_ailerons.append([material, hand])
				"flap":
					_flaps.append([material, 1.0, 0.0])
				"both":
					_flaps.append([material, 1.0, 50.0])
				"brake":
					_flaps.append([material, 0.0, 78.0])
		if _shape.brake_side != "edge":
			var stands: Array[Section] = between.call(brakes.x, brakes.y)
			_add_airbrake(stands, paint, fixed, hand, 1.0)
			if _shape.brake_side == "both":
				_add_airbrake(stands, paint, fixed, hand, -1.0)
		if braced:
			_add_strut(section, hand)
		if _look.neck != Vector3.ZERO and hand > 0.0:
			_add_neck(section)


## What turns at the rear of a wing, from the hull outwards: where each part starts and ends, metres out, where it starts
## along the chord at both ends, and whether it is a flap, a brake, both or an aileron. `clear`: as close to the hull as
## they get.
func _trailing_edge(clear: float) -> Array[Array]:
	var found: Array[Array] = []
	var ailerons: Vector2 = _shape.ailerons
	var flap: Vector2 = _shape.flap_depth
	var brakes: Vector2 = _shape.airbrakes
	var on_edge: bool = _shape.brake_side == "edge"
	var place: float = _shape.brake_place
	ailerons.x = maxf(ailerons.x, clear)
	if flap.x > 0.0:
		var ends: Array[float] = [clear, ailerons.x]
		if on_edge:
			ends = [clear, maxf(brakes.x, clear), brakes.y, ailerons.x]
		for i in ends.size() - 1:
			if ends[i + 1] - ends[i] > 0.1:
				var deep := [i, i + 1].map(func(k: int) -> float: return 1.0 - lerpf(flap.x, flap.y, ends[k] / ailerons.x))
				found.append([ends[i], ends[i + 1], deep[0], deep[1], "both" if on_edge and i == 1 else "flap"])
	elif on_edge:
		found.append([maxf(brakes.x, clear), brakes.y, place, place, "brake"])
	found.append([ailerons.x, ailerons.y, 1.0 - _shape.aileron_depth.x, 1.0 - _shape.aileron_depth.y, "aileron"])
	return found


## How far behind its upper side the lower side of such a part begins, compared with its depth. Brakes turn there: with the front as
## thin as a blade, the slot in front of them is open, as on a photograph of the Club Libelle. Where a flap follows, its hinge.
func _lip(part: Array) -> float:
	if part.size() < 5 or part[4] not in ["brake", "both"]:
		return 0.0
	return BRAKE_TURNS if part[4] == "brake" else inverse_lerp(_shape.brake_place, 1.0, part[2])


## Where the upper side of the wing ends in front of such a part.
func _cuts(sections: Array[Section], part: Array) -> Array[float]:
	var found := _hinges(sections, part)
	if part[4] == "both":
		found.fill(_shape.brake_place)
	return found


## Paint for what is seen inside the wing.
func _inside(colour: String, rough: float) -> ShaderMaterial:
	var material := _painted(colour)
	material.set_shader_parameter("seam_at", -1.0)
	material.set_shader_parameter("skin", 0)
	material.set_shader_parameter("rough", rough)
	material.set_shader_parameter("half_span", _half)
	_bending.append(material)
	return material


## The plate that stands up in front of a flap, as on a photograph of the Calif.
static func _brake_plate(sections: Array[Section], from: float, to: Array[float]) -> Shell:
	const STEPS := 5
	const THICK := 0.005
	var plate := Shell.new()
	for i in sections.size():
		var s := sections[i]
		plate.start()
		for side: float in [0.0, 1.0]:
			for k in STEPS:
				var x := lerpf(from, to[i], 0.01 + 0.98 * absf(side - k / (STEPS - 1.0)))
				plate.add(s.point(x, 1.0) - s.up * (THICK * side), s.up * (1.0 - 2.0 * side), Vector2(x, 0), Vector2(1.0 - side, 0))
		plate.add(s.point(lerpf(from, to[i], 0.01), 1.0), Vector3(0, 0, -1), Vector2(from, 0), Vector2.ONE)
		if i > 0:
			plate.join_last_two()
	plate.close((sections[-1].at - sections[0].at).normalized())
	plate.close_first((sections[0].at - sections[-1].at).normalized())
	plate.shut()
	return plate


## The shaft along such a bay, which turns the levers of the brake.
static func _brake_shaft(sections: Array[Section], starts: Array[float], lip: float) -> Shell:
	const ROUND := 10
	const RADIUS := 0.007
	var shaft := Shell.new()
	for i in sections.size():
		var middle := sections[i].point(lerpf(starts[i], 1.0, 0.45 * lip), 0.60)
		shaft.start()
		for k in ROUND + 1:
			var away := Vector3(0, sin(TAU * k / ROUND), cos(TAU * k / ROUND))
			shaft.add(middle + away * RADIUS, away, Vector2.ZERO, Vector2.ONE)
		if i > 0:
			shaft.join_last_two()
	shaft.shut()
	return shaft


## What is seen inside the wing while a brake at its trailing edge is out: the slanted wall in front of it, and the arms that hold it.
static func _brake_bay(sections: Array[Section], starts: Array[float], lip: float) -> Shell:
	const ARMS := 5
	const THICK := 0.004
	var bay := Shell.new()
	for i in sections.size():
		var s := sections[i]
		var front := s.point(starts[i], 1.0) - s.up * 0.0015
		var rear := s.point(lerpf(starts[i], 1.0, lip), 0.0) + s.up * 0.0015
		var faces := (rear - front).cross(sections[-1].at - sections[0].at).normalized()
		if faces.y < 0.0:
			faces = -faces
		bay.start()
		bay.add(front, faces, Vector2.ZERO, Vector2.ONE)
		bay.add(rear, faces, Vector2.ZERO, Vector2.ONE)
		if i > 0:
			bay.join_last_two()
	bay.shut()
	# Each arm is a thin plate from the wall to the line around which the brake turns.
	for i in ARMS:
		var t := (i + 0.5) / ARMS
		var along := t * (sections.size() - 1)
		var k := mini(int(along), sections.size() - 2)
		var at := func(x: float, height: float) -> Vector3:
			var a := sections[k].point(lerpf(starts[k], 1.0, x), height)
			return a.lerp(sections[k + 1].point(lerpf(starts[k + 1], 1.0, x), height), along - k)
		var corners: Array[Vector3] = [at.call(0.03, 0.80), at.call(0.5 * lip, 0.78), at.call(0.97 * lip, 0.66), at.call(0.97 * lip, 0.35), at.call(0.75 * lip, 0.20)]
		for side: float in [-1.0, 1.0]:
			bay.start()
			for corner in corners:
				bay.add(corner + Vector3(side * THICK, 0, 0), Vector3(side, 0.3, 0).normalized(), Vector2.ZERO, Vector2.ONE)
			if side > 0.0:
				bay.join_last_two()
		bay.close(Vector3.RIGHT)
		bay.close_first(Vector3.LEFT)
		bay.shut()
	return bay


## Where a part of the trailing edge starts along the chord of each section.
static func _hinges(sections: Array[Section], part: Array) -> Array[float]:
	var found: Array[float] = []
	for s in sections:
		found.append(lerpf(part[2], part[3], clampf(inverse_lerp(part[0], part[1], absf(s.at.x)), 0.0, 1.0)))
	return found


## A small wheel on which a wing rests on the ground.
func _add_tip_wheel(tip: Section, hand: float) -> void:
	var tyre := CylinderMesh.new()
	tyre.top_radius = 0.036
	tyre.bottom_radius = 0.036
	tyre.height = 0.022
	tyre.radial_segments = 24
	tyre.rings = 1
	# In the mesh itself, because the wing bends in the shader.
	var turned := ArrayMesh.new()
	var parts := tyre.get_mesh_arrays()
	var place := Transform3D(Basis(Vector3.BACK, PI / 2.0), tip.point(0.50, 0.0) + Vector3(0, -0.008, 0))
	parts[Mesh.ARRAY_VERTEX] = place * (parts[Mesh.ARRAY_VERTEX] as PackedVector3Array)
	parts[Mesh.ARRAY_NORMAL] = Transform3D(place.basis, Vector3.ZERO) * (parts[Mesh.ARRAY_NORMAL] as PackedVector3Array)
	parts[Mesh.ARRAY_TANGENT] = null
	turned.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, parts)
	var material := _painted("white")
	material.set_shader_parameter("half_span", _half)
	material.set_shader_parameter("seam_at", -1.0)
	material.set_shader_parameter("paint", Color(0.55, 0.55, 0.53))
	_bending.append(material)
	_add(turned, material)


## Turns up in a tight corner, from a wing that already rises by `slope`, then stands straight and leans out and back: as those of
## the ASW 27 and the Duo Discus on the drawings of their makers.
func _winglet(tip: Section, hand: float, slope: float) -> Array[Section]:
	const CORNER := 0.055
	const AROUND := 7
	const STANDS := deg_to_rad(74.0)
	const SWEEP := 0.36
	const STEPS := 5
	var found: Array[Section] = [tip]
	var tall: float = _look.winglet
	var bends := (STANDS - slope) * CORNER
	var straight := (tall - CORNER * (cos(slope) - cos(STANDS))) / sin(STANDS)
	var gone := 0.0
	for i in range(1, AROUND + STEPS + 2):
		var s := Section.new()
		var lean := lerpf(slope, STANDS, minf(i / float(AROUND), 1.0))
		var before := found[-1]
		var step := bends / AROUND if i <= AROUND else straight / STEPS if i <= AROUND + STEPS else 0.004
		gone += step
		var t := minf(gone / (bends + straight), 1.0)
		var way := lerpf(slope, STANDS, clampf((i - 0.5) / AROUND, 0.0, 1.0))
		s.at = before.at + Vector3(hand * cos(way), sin(way), SWEEP) * step
		s.up = Vector3(-hand * sin(lean), cos(lean), 0)
		s.chord = tip.chord * lerpf(1.0, 0.68, minf(i / float(AROUND), 1.0)) * lerpf(1.0, 0.50, t) * (1.0 if i <= AROUND + STEPS else 0.72)
		s.thick = lerpf(tip.thick, 0.11, minf(2.0 * t, 1.0)) * (1.0 if i <= AROUND + STEPS else 0.3)
		s.laminar = tip.laminar
		s.pitch = tip.pitch * (1.0 - t)
		found.append(s)
	return found


## A small cover on the wing, over the rod that moves a flap or an aileron at its front edge.
func _add_bump(section: Callable, hand: float, out: float, rear: Array[Array], paint: ShaderMaterial) -> void:
	var here: Section = section.call(out)
	var hinge := 0.84
	for part: Array in rear:
		if out >= part[0] and out <= part[1]:
			hinge = lerpf(part[2], part[3], inverse_lerp(part[0], part[1], out))
	var skin := Shell.new()
	var upper := func(across: float, aft: float) -> Vector3:
		var s: Section = section.call(out + across)
		return s.point(clampf((aft - s.at.z) / s.chord, 0.0, 1.0), 1.0)
	Fairings.new(self).add_cover(skin, Fairings.Cover.new(here.point(hinge, 1.0).z - 0.03, 0.15, 0.09, 0.020, 0.022), upper, 1.0)
	_add(skin.commit(true), paint)


## Those on one side of a wing: its top (1) or its lower side (-1).
func _add_airbrake(sections: Array[Section], paint: Callable, wing: ShaderMaterial, hand: float, side: float) -> void:
	var height: float = _shape.brake_height * (0.5 if _shape.brake_side == "both" else 1.0)
	var words: PackedStringArray = _shape.brake_look
	var cap: ShaderMaterial = paint.call(false)
	cap.set_shader_parameter("seam_at", 0.0)
	var blade := func() -> ShaderMaterial:
		# Bare metal, or painted as the photographs show it. Old ones are white.
		var colours := Array(words).filter(func(word: String) -> bool: return COLOURS.has(word))
		var material := _painted(colours[0 if side > 0.0 else -1] if not colours.is_empty() else "white" if _shape.build == "wood" else "silver")
		material.set_shader_parameter("seam_at", -1.0)
		material.set_shader_parameter("rough", 0.42)
		material.set_shader_parameter("skin", 0)
		material.set_shader_parameter("half_span", _half)
		_bending.append(material)
		return material
	var single: bool = _shape.build in ["wood", "metal"] or _shape.brake_side == "both"
	_airbrakes.append(Airbrakes.new(self, sections, _shape.brake_place, side, hand, height, wing, cap, blade, single, words))


func _add_strut(section: Callable, hand: float) -> void:
	var strut: PackedFloat64Array = _look.strut
	var end: Section = section.call(strut[2] * _half)
	var ends: Array[Section] = []
	for at: Vector3 in [Vector3(hand * _ring(strut[0]).w * 0.92, strut[1], strut[0] - 0.45 * strut[3]), end.point(0.25, 0.0) + Vector3(0, 0.01, -0.45 * strut[3])]:
		var s := Section.new()
		s.at = at
		s.up = Vector3.UP
		s.chord = strut[3]
		s.thick = 0.36
		ends.append(s)
	var skin := Shell.new()
	_add_foil(skin, ends, 0.0, 1.0)
	_add(skin.commit(), _painted(_look.paint[2] if "y" in _look.trim else _look.paint[1]))


## A narrow neck on the hull, with a round front and a sharp rear, that carries the wing.
func _add_neck(section: Callable) -> void:
	const ROWS := 9
	const ROUND := 0.26
	var neck: Vector3 = _look.neck
	var skin := Shell.new()
	var roof: Section = section.call(0.0)
	for row in ROWS + 1:
		var up := row / float(ROWS)
		skin.start()
		for hand: float in [-1.0, 1.0]:
			for k in 21:
				# From its rear to its front on the left, and back on the right.
				var t := 0.5 - 0.5 * cos(PI * (k if hand > 0.0 else 20 - k) / 20.0)
				# It spreads where it meets the hull, and its rear leans forward.
				var foot := pow(1.0 - up, 4.0)
				var half := neck.z * (sqrt(maxf(1.0 - pow(1.0 - t / ROUND, 2.0), 0.0)) if t < ROUND else pow(cos(0.5 * PI * (t - ROUND) / (1.0 - ROUND)), 0.8)) + 0.03 * foot
				var aft := lerpf(neck.x - 0.03 * foot, neck.y - 0.20 * up + 0.12 * foot, t)
				var along := clampf((aft - roof.at.z) / roof.chord, 0.0, 1.0)
				var at := Vector3(hand * half, lerpf(_ring(aft).y - 0.02, roof.point(along, 0.0).y + 0.02, up), aft)
				var outward := Vector3(hand * 1.0, 0.0, -1.0 + 2.0 * t).normalized() if t < ROUND else Vector3(hand, 0.0, 0.15)
				skin.add(at, outward.normalized(), Vector2(along, up), Vector2.ONE)
		if row > 0:
			skin.join_last_two()
	_add(skin.commit(), _hull_paint)


# --- Tail -----------------------------------------------------------------------------------------------

func _add_tail() -> void:
	var fin: PackedVector2Array = _look.fin
	var hinge: float = 1.0 - _look.elevator
	var size: PackedFloat64Array = _look.stabiliser
	var root := size[0]
	var tip := size[1]
	var half := size[2]
	var sweep := size[3]
	var slope := deg_to_rad(size[4])
	var front: Vector2 = _look.stabiliser_at
	var old: bool = _shape.build in ["wood", "metal"]
	var corners := _fin_corners()
	var tips: float = _look.tail_corner if _look.tail_corner > 0.0 else corners.x
	for hand: float in [-1.0, 1.0]:
		var sections: Array[Section] = []
		var outward := Vector3(hand * cos(slope), sin(slope), 0)
		# On the hull, from its side.
		var from := 0.0
		for i in 15:
			var t := i / 14.0 if i < 8 else lerpf(0.5, 1.0, sin((i - 7) / 7.0 * PI / 2.0))
			var s := Section.new()
			var kept := 1.0
			var round_from := 0.78 if old else 0.93
			if tips > 0.0:
				var off := maxf(tips - half * (1.0 - t), 0.0)
				kept = 1.0 - 2.0 * (tips - sqrt(maxf(tips * tips - off * off, 0.0))) / tip
			elif t > round_from:
				kept = lerpf(0.30 if old else 0.72, 1.0, sqrt(maxf(1.0 - pow((t - round_from) / (1.0 - round_from), 2.0), 0.0)))
			var chord := lerpf(root, tip, t)
			s.chord = chord * kept
			s.at = Vector3(0, front.y, front.x + sweep * t + 0.5 * chord * (1.0 - kept)) + outward * lerpf(from, half, t)
			s.up = Vector3(-hand * sin(slope), cos(slope), 0)
			s.thick = 0.11 * (1.0 if t < 1.0 else 0.5)
			s.laminar = not old
			sections.append(s)
		var travel := deg_to_rad(22.0)
		var paint := func() -> ShaderMaterial:
			var material := _painted(_look.paint[2] if "m" in _look.trim else _look.paint[1])
			if "k" in _look.trim or "h" in _look.trim:
				material.set_shader_parameter("tips_from", half * cos(slope) - (CAP if fin.size() >= 4 else 0.20))
			return material
		if _look.elevator >= 1.0:
			var whole: ShaderMaterial = paint.call()
			var skin := Shell.new()
			_add_foil(skin, sections, 0.0, 1.0)
			_add(skin.commit(), whole)
			var axis := sections[0].point(0.28, 0.5)
			_hang(whole, axis, axis + outward, hand)
			if fin.size() < 4:
				_add_weight(sections[12].at, _look.horn.z, whole)
			_elevators.append([whole, 0.45 * travel])
		else:
			var fixed := Shell.new()
			_add_foil(fixed, sections, 0.0, hinge)
			_add(fixed.commit(), paint.call())
			var material: ShaderMaterial = paint.call()
			var moving := Shell.new()
			_add_foil(moving, sections, hinge, 1.0)
			_add(moving.commit(), material)
			_hang(material, sections[0].point(hinge, 0.5), sections[7].point(hinge, 0.5), hand)
			_elevators.append([material, travel])
	if fin.size() < 4:
		return

	var foot := _hinge_foot()
	var hinge_top := fin[2].lerp(fin[1], _look.rudder)
	var top := fin[1].y
	# A hull of its own already has a round foot there, longer than the usual one.
	var curve := 0.24 if detailed else 0.04 if _shape.build == "metal" else 0.16
	# Front, hinge and rear of the fin at this height.
	var across := func(up: float) -> Vector3:
		var t := inverse_lerp(fin[0].y, maxf(top, fin[2].y), up)
		var lead := lerpf(fin[0].x, fin[1].x, inverse_lerp(fin[0].y, top, up))
		# Runs smoothly into the hull.
		lead -= curve * pow(clampf(1.0 - (up - fin[0].y) / curve, 0.0, 1.0), 2.0) if up >= fin[0].y else curve
		var line := lerpf(foot.x, hinge_top.x, inverse_lerp(foot.y, hinge_top.y, up))
		var rear := lerpf(fin[3].x, fin[2].x, inverse_lerp(fin[3].y, fin[2].y, up))
		var bend := 0.80 if old else 0.93
		if corners.x > 0.0:
			# As a quarter of a circle at both ends of the top, and at the rear of the rudder's foot.
			var off := maxf(up - maxf(top, fin[2].y) + corners.x, 0.0)
			var less := corners.x - sqrt(maxf(corners.x * corners.x - off * off, 0.0))
			if up < fin[3].y:
				# The foot of the rudder rises to the rear.
				rear = lerpf(line, rear, inverse_lerp(foot.y, fin[3].y, up))
			var low_by := clampf(fin[3].y + corners.y - up, 0.0, corners.y)
			return Vector3(lead + less, line, maxf(rear - less - corners.y + sqrt(corners.y * corners.y - low_by * low_by), line + 0.01))
		if t > bend and _shape.tail_shape != "T":
			var kept := lerpf(0.45 if old else 0.8, 1.0, sqrt(maxf(1.0 - pow((t - bend) / (1.0 - bend), 2.0), 0.0)))
			lead = lerpf(line, lead, kept)
			rear = lerpf(line, rear, kept)
		var low := inverse_lerp(foot.y, foot.y + 0.30, up)
		if old and low < 1.0:
			rear = lerpf(line, rear, lerpf(0.45, 1.0, sqrt(maxf(1.0 - pow(1.0 - low, 2.0), 0.0))))
		return Vector3(lead, line, rear)
	# The top of some rudders reaches ahead of the hinge, so that the air helps the pilot.
	var horn: Vector3 = _look.horn
	var ahead_from: float = lerpf(fin[0].y, maxf(top, fin[2].y), horn.x) if horn.y > 0.0 else INF
	var thickest: Vector3 = across.call(fin[0].y)
	var tail := hull_at(lerpf(thickest.x, thickest.z, 0.3))
	var upright := func(from: float, to: float, moving: bool) -> Mesh:
		var skin := Shell.new()
		var sections: Array[Section] = []
		var cuts: Array[float] = []
		var places: Array[float] = []
		# Closer to each other where it bends: at its foot and at its top.
		for i in 11:
			places.append_array([lerpf(from, to, i / 10.0), lerpf(from, to, lerpf(0.75, 1.0, sin(i / 10.0 * PI / 2.0))), fin[0].y + curve * i / 10.0, foot.y + 0.30 * (1.0 - cos(i / 10.0 * PI / 2.0))])
		if horn.y > 0.0:
			places.append_array([ahead_from - 0.004, ahead_from + 0.004])
		places.sort()
		for up in places:
			if up < from or up > to or not sections.is_empty() and up - sections[-1].at.y < 0.006 and up < to:
				continue
			var lines: Vector3 = across.call(up)
			var s := Section.new()
			s.at = Vector3(0, up, lines.x)
			s.up = Vector3.RIGHT
			s.chord = maxf(lines.z - lines.x, 0.02)
			# As wide as the hull where they meet, half way down its side, but no more than it needs to run into a large one.
			s.thick = lerpf(minf(1.94 * tail.y / s.chord, 0.15), 0.115, smoothstep(tail.x, fin[0].y + 0.10, up))
			sections.append(s)
			if up > ahead_from:
				lines.y = lerpf(lines.y, lines.x, horn.y)
			cuts.append(clampf((lines.y - lines.x) / s.chord, 0.0 if up > ahead_from else 0.05, 0.95))
		if moving:
			_add_foil(skin, sections, 0.0, 1.0, cuts, [])
		else:
			_add_foil(skin, sections, 0.0, 1.0, [], cuts)
		return skin.commit()
	var highest := maxf(top, fin[2].y)
	var fixed := _painted(_look.paint[0])
	# With flat sides, they go on as those of the fin from where the hull is widest.
	var side := section_at(lerpf(thickest.x, thickest.z, 0.3)) as FabricSection
	var from_side: float = side.waist - 0.01 if side else fin[0].y - clampf(tail.z, 0.04, 0.10)
	if not _look.rudder_above and thickest.y - foot.x > 0.15:
		# Behind a hull that ends upright, down to the foot of a hinge that leans back.
		from_side = foot.y
	_add(upright.call(from_side, ahead_from if horn.y >= 1.0 else highest, false), fixed)
	var rudder := _painted(_look.paint[2] if "r" in _look.trim else _look.paint[0])
	var stripe := _stripe(_look.stripe)
	if "f" in _look.trim and not stripe.is_empty():
		for part: ShaderMaterial in [fixed, rudder]:
			part.set_shader_parameter("stripe_bends", stripe.size())
			part.set_shader_parameter("stripe_at", stripe + _stripe(_look.second_stripe))
			part.set_shader_parameter("stripe_twice", "d" in _look.trim)
			_turn_stripe(part, stripe[-1].z)
	if "u" in _look.trim:
		rudder.set_shader_parameter("trim_above", lerpf(fin[0].y, highest, 0.48))
	if "k" in _look.trim or "v" in _look.trim:
		for part: ShaderMaterial in [fixed, rudder]:
			part.set_shader_parameter("trim_above", lerpf(fin[0].y, highest, 0.64 if "v" in _look.trim else 0.88))
			part.set_shader_parameter("trim_lined", "v" in _look.trim)
	if "e" in _look.trim:
		var leans := (fin[2].x - fin[3].x) / (fin[2].y - fin[3].y)
		rudder.set_shader_parameter("trim_edge", Vector3(fin[3].x - fin[3].y * leans, leans, 0.09))
	if "g" in _look.trim:
		# The front of the fin, and over its top.
		var leans := (fin[1].x - fin[0].x) / (fin[1].y - fin[0].y)
		for part: ShaderMaterial in [fixed, rudder]:
			part.set_shader_parameter("trim_edge", Vector3(fin[0].x - fin[0].y * leans, leans, -0.06))
			part.set_shader_parameter("trim_top", Vector2(highest, corners.x))
	var rows: int = _look.trim.to_int()
	if rows > 0:
		# One more of the trim's colour than of the other, as the first and the last one are.
		var high: float = (highest - foot.y) / (2.0 * rows - 1.0 if "b" in _look.trim else float(rows))
		var leans := (fin[2].x - fin[3].x) / (fin[2].y - fin[3].y)
		rudder.set_shader_parameter("rows", Vector4(high, highest, fin[3].x - fin[3].y * leans, leans))
		rudder.set_shader_parameter("chequered", "c" in _look.trim)
	_add(upright.call(foot.y, highest, true), rudder)
	_hang(rudder, Vector3(0, foot.y, foot.x), Vector3(0, hinge_top.y, hinge_top.x), 1.0)
	if horn.y > 0.0:
		_add_weight(Vector3(0, ahead_from + 0.02, (across.call(ahead_from + 0.02) as Vector3).x), horn.z, rudder)
	_rudder = [rudder]
	_write_on_fin(across, fin[0].y, top, fixed, rudder)
	if old and _look.inlet > 0.0:
		pass
	elif old:
		_outside.add_pitot(Vector3(0, (_rings[0].y + _rings[0].z) / 2.0, _rings[0].x))
	else:
		var up := lerpf(fin[0].y, top, 0.70)
		_outside.add_probe(Vector3(0, up, (across.call(up) as Vector3).x))


## A weight on a thin arm ahead of a part that moves, and that moves with it: so it can't flutter.
func _add_weight(from: Vector3, long: float, paint: ShaderMaterial) -> void:
	const AROUND := 10
	if long <= 0.0:
		return
	var skin := Shell.new()
	# Ahead of its foot, and how thick.
	for ring: Vector2 in [Vector2(-0.04, 0.006), Vector2(long - 0.075, 0.005), Vector2(long - 0.065, 0.013), Vector2(long - 0.03, 0.017), Vector2(long - 0.008, 0.012), Vector2(long, 0.002)]:
		skin.start()
		for k in AROUND + 1:
			var out := Vector3(cos(TAU * k / AROUND), sin(TAU * k / AROUND), 0)
			skin.add(from + out * ring.y - Vector3(0, 0, ring.x), out, Vector2.ZERO, Vector2.ONE)
		if ring.x > 0.0:
			skin.join_last_two()
	_add(skin.commit(), paint)


# --- What is written on it --------------------------------------------------------------------------------

## A colour that shows on this paint.
func _ink(paint: String) -> Color:
	return LIGHT_INK if paint in ["red", "blue", "wood"] else DARK_INK


## The colour of the trim, if it shows on the hull.
func _trim_ink() -> Color:
	return _ink(_look.paint[0]) if _look.paint[0] in [_look.paint[2], "wood", "yellow"] else COLOURS[_look.paint[2]]


## The colour of the registration and of the letters on the fin. Letters of the trim's colour are "l" in the table.
func _letter_ink() -> Color:
	return _trim_ink() if "l" in _look.trim else _ink(_look.paint[0])


## The letters, as in competitions, and a flag above them.
func _write_on_fin(across: Callable, foot: float, top: float, paint: ShaderMaterial, rudder: ShaderMaterial) -> void:
	const NARROW := 0.36
	# Below a painted top.
	var painted: bool = "v" in _look.trim
	var up := lerpf(foot, top, 0.32 if painted else 0.50)
	var lines: Vector3 = across.call(up)
	# On old gliders the rudder is most of it: then across both.
	var both: bool = lines.y - lines.x < NARROW or _look.horn.y > 0.5 and _look.horn.x < 0.6
	if both:
		lines.y = lines.z - 0.04
	# Behind a stripe that turns up the fin.
	var behind: bool = "f" in _look.trim
	if behind:
		lines = Vector3(lines.y + 0.01, lines.z - 0.03, lines.z)
	var free := lines.y - lines.x
	# As high as leaves some room on both sides, and between the tailplane and the hull.
	var high := minf(0.36 * (top - foot), 0.78 * free / _marks.wide("letters", 1.0))
	var higher := lerpf(foot, top, 0.80)
	var there: Vector3 = across.call(higher)
	if both:
		there.y = there.z - 0.04
	if behind:
		there.y = lerpf(there.x, there.y, 0.62)
	var flag := minf(0.085, 0.42 * (there.y - there.x))
	# Across both, they must show on both.
	var ink := DARK_INK if both and "r" in _look.trim else _letter_ink() if _look.name_style else _trim_ink()
	var written := [["letters", (lines.x + lines.y - _marks.wide("letters", high)) / 2.0 + 0.02 * free, up, 0.0, high, ink],
		["flag", (there.x + there.y - _marks.wide("flag", flag)) / 2.0, higher, 0.0, flag, Color.WHITE]]
	if behind:
		_marks.lay(paint, [written[1]])
		_marks.lay(rudder, [written[0]])
		return
	_marks.lay(paint, written)
	if both:
		_marks.lay(rudder, written)


## The registration on the rear of the hull, and the type below the canopy.
func _write_on_hull(wing: PackedVector4Array) -> void:
	var fin: PackedVector2Array = _look.fin
	var from := wing[0].z + wing[0].y + 0.10
	var to := (fin[0].x if fin.size() >= 4 else _look.stabiliser_at.x as float) - 0.22
	var stripe := _stripe(_look.stripe)
	var middle := func(aft: float) -> float: return hull_at(aft).x
	var half := func(aft: float) -> float: return hull_at(aft).z
	# Above a belly of another colour, if there is room, and above a stripe of their own colour, on which nobody could read them.
	var above := not stripe.is_empty() and stripe[-1].z > 0.5
	if not above and not stripe.is_empty() and "l" in _look.trim and not _look.stripe_colour:
		var at := _along_stripe(stripe, (from + to) / 2.0)
		var hull := hull_at((from + to) / 2.0)
		above = at.y > 0.02 and absf(at.x - hull.x) < at.y + 0.2 * hull.z
	if above:
		var edge := func(aft: float) -> float:
			var at := _along_stripe(stripe, aft)
			return at.x + at.y
		middle = func(aft: float) -> float: return (edge.call(aft) + hull_at(aft).x + 0.8 * hull_at(aft).z) / 2.0
		half = func(aft: float) -> float: return (hull_at(aft).x + 0.8 * hull_at(aft).z - edge.call(aft)) / 2.0
	# The hull gets thinner, so its end says how high letters can be there.
	var high := 0.30
	var start := from
	for turn in 6:
		var long := _marks.wide("registration", high)
		if long > 0.86 * (to - from):
			high *= 0.86 * (to - from) / long
			long = _marks.wide("registration", high)
		start = lerpf(from, to - long, 0.45)
		high = minf(high, 0.66 * 2.0 * half.call(start + long) / Marks.CAPITALS)
	var long := _marks.wide("registration", high)
	var slope: float = (middle.call(start + long) - middle.call(start)) / long
	var written := [["registration", start, middle.call(start), slope, high, _letter_ink()]]
	_hull_paint.set_shader_parameter("stripe_to", (start - 0.14 - _rings[0].x) / (_rings[-1].x - _rings[0].x))
	if _look.name_style:
		var gaps: PackedVector2Array = _look.stripe_gaps
		if _look.name_style != "-":
			written.append(_write_name(gaps))
		_hull_paint.set_shader_parameter("gap_leans", 0.45 if _look.name_style == "brush" else 0.0)
		_hull_paint.set_shader_parameter("stripe_gaps", gaps.size())
		_hull_paint.set_shader_parameter("stripe_gap", gaps)
	elif not detailed:
		var glass: PackedVector2Array = _look.glass
		var name_high := 0.085 / Marks.CAPITALS
		var name_long := _marks.wide("type", name_high)
		var up := func(aft: float) -> float:
			var hull := hull_at(aft)
			# Level under the corner of the canopy, where its edge turns up to the front.
			var high_there := minf(sill_at(clampf(aft, glass[1 if glass.size() > 3 else 0].x, glass[-1].x)) - 0.105, hull.x + 0.45 * hull.z)
			# Below the stripe, which is at half the height of the hull: see the shader.
			return minf(high_there, hull.x - 0.06 * hull.z - 0.062) if "s" in _look.trim else high_there
		var at: float = glass[0].x + 0.10
		if "n" in _look.trim:
			# Behind the paint of the nose, which reaches further back lower down, as in the shader.
			for turn in 4:
				at = _nose_to() + 0.8 * maxf(_ring(glass[0].x).y - (up.call(at) - 0.045), 0.0) + 0.07
		var ends := at + name_long
		var name_slope: float = (up.call(ends) - up.call(at)) / name_long
		# The edge of the canopy may dip between both ends.
		var lower := 0.0
		for i in 9:
			var aft := lerpf(at, ends, i / 8.0)
			lower = maxf(lower, up.call(at) + name_slope * (aft - at) - up.call(aft))
		written.append(["type", at, up.call(at) - lower, name_slope, name_high, _trim_ink()])
	_marks.lay(_hull_paint, written)


## The type where the maker writes it: in the stripe, in a gap of it, which is added to `gaps`, or along the edge of the canopy.
func _write_name(gaps: PackedVector2Array) -> Array:
	var at: Vector3 = _look.name_at
	var high := at.z / Marks.CAPITALS
	var ends := at.x + _marks.wide("type", high)
	var ink: Color = COLOURS.get(_look.name_colour, DARK_INK)
	var along := func(aft: float) -> float: return sill_at(aft)
	var styles: PackedStringArray = _look.name_style.split("+")
	if "gap" in styles or "white" in styles or "brush" in styles:
		var stripe := _stripe(_look.stripe)
		along = func(aft: float) -> float: return at.y if stripe.is_empty() else _along_stripe(stripe, aft).x
		if not _look.name_colour:
			ink = _trim_ink() if "gap" in styles else Color(0.86, 0.86, 0.86)
		if "gap" in styles:
			gaps.append(Vector2(at.x - 0.02, ends + 0.02))
	var from := at.x
	var glass: PackedVector2Array = _look.glass
	if glass.size() > 3 and not ("gap" in styles or "white" in styles or "brush" in styles):
		# The edge rises steeply at both ends, where names don't follow it.
		from = minf(maxf(from, glass[1].x), maxf(glass[-2].x - (ends - at.x), glass[1].x))
	var slope: float = (along.call(from + ends - at.x) - along.call(from)) / (ends - at.x)
	return ["type", at.x, at.y, slope, high, ink]


# --- Wheels and people ------------------------------------------------------------------------------------

## A runner of ash below the nose, in front of the main wheel, on a cushion of dark rubber. `layers`: for each one, half its width,
## how far below the hull it begins and ends, and its colour.
func _add_skid(main: Dictionary, layers: Array) -> void:
	var from := _rings[0].x + 0.30
	var to: float = main.middle.z - main.radius - 0.03
	var runner: PackedVector2Array = _look.runner
	if not runner.is_empty():
		_outside.add_runner(runner)
		return
	for layer: Array in layers:
		var skin := Shell.new()
		for face in 4:
			for i in 25:
				var t := i / 24.0
				var aft := lerpf(from, to, t)
				var deep := sin(minf(t * 3.0, 1.0) * PI / 2.0)
				var hull := _ring(aft).z
				var high: float = hull - layer[1] * deep
				var low: float = hull - layer[2] * deep - (0.004 if layer[1] > 0.0 else 0.0)
				var half: float = layer[0]
				skin.start()
				var corners: Array = [[Vector2(-half, high), Vector2(half, high)], [Vector2(half, high), Vector2(half, low)], [Vector2(half, low), Vector2(-half, low)], [Vector2(-half, low), Vector2(-half, high)]][face]
				for corner: Vector2 in corners:
					skin.add(Vector3(corner.x, corner.y, aft), [Vector3.UP, Vector3.RIGHT, Vector3.DOWN, Vector3.LEFT][face], Vector2.ZERO, Vector2.ONE)
				if i > 0:
					skin.join_last_two()
		_add(skin.commit(true), _plain(layer[3], 0.7))



# --- Pieces ---------------------------------------------------------------------------------------------

func _add(mesh: Mesh, material: Material, parent: Node3D = _body) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.material_override = material
	# Shaders move the wings further than their meshes say.
	node.extra_cull_margin = 3.0
	parent.add_child(node)
	return node


## The paint of the hull, without anything on it.
func plain_paint() -> ShaderMaterial:
	return _painted(_look.paint[0])


static func _plain(colour: Color, roughness: float) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	material.roughness = roughness
	return material


func _painted(colour: String) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("paint", COLOURS[colour])
	material.set_shader_parameter("trim", COLOURS[_look.paint[2]])
	material.set_shader_parameter("studio", studio)
	material.set_shader_parameter("rough", ROUGH[_shape.build])
	material.set_shader_parameter("waves", WAVES[_shape.build])
	material.set_shader_parameter("grime", GRIME[_shape.build])
	material.set_shader_parameter("metal", 0.65 if colour == "silver" else 0.0)
	material.set_shader_parameter("skin", {wood = 1, metal = 2}.get(_shape.build, 0))
	return material


## Lets a part turn around the line from `a` to `b`. A positive angle raises the rear edge, or moves it to the right.
static func _hang(material: ShaderMaterial, a: Vector3, b: Vector3, hand: float) -> void:
	material.set_shader_parameter("hinge_at", a)
	material.set_shader_parameter("hinge_along", (b - a).normalized() * -hand)


## A wing, or the part of it between two places along its chord. `starts` and `ends` give them for each section instead.
## `lip`: how much further back the lower side is cut there, as a part of what is behind the cut.
static func _add_foil(skin: Shell, sections: Array[Section], from: float, to: float, starts: Array[float] = [], ends: Array[float] = [], lip := 0.0) -> void:
	const POINTS := 15
	const BLUNT := 0.006
	for i in sections.size():
		var s := sections[i]
		var a := from if starts.is_empty() else starts[i]
		var b := to if ends.is_empty() else ends[i]
		var next := sections[mini(i + 1, sections.size() - 1)]
		var last := sections[maxi(i - 1, 0)]
		skin.start()
		# Along the lower side to the front, then back along the upper side.
		for k in range(-POINTS, POINTS + 1):
			# Closer to each other at the front, where it curves most.
			var t := pow(absf(k) / POINTS, 1.7)
			var x := lerpf(a, b, t)
			if lip > 0.0 and k < 0:
				if a > 0.0:
					x = lerpf(lerpf(a, 1.0, lip), b, pow(maxf(absf(k) - 3.0, 0.0) / (POINTS - 3.0), 1.7))
				else:
					x = lerpf(a, lerpf(b, 1.0, lip), t)
			var above := signf(k)
			var at := s.at + s.along(x) + s.up * (s.surface(x, above) * s.chord)
			if a > 0.0 and lip > 0.0:
				# Slanted below, from a thin front edge.
				if k > -3 and k <= 0:
					at = (s.at + s.along(a) + s.up * (s.surface(a, 1.0) * s.chord - BLUNT)).lerp(at, k / -3.0)
			elif a > 0.0:
				# Rounded, so that it does not open a gap when it turns.
				var deep := s.surface(a, 1.0) - s.surface(a, 0.0)
				at.z -= deep * s.chord * sqrt(maxf(1.0 - pow(minf(absf(k) / 3.0, 1.0), 2.0), 0.0))
				if absi(k) < 3:
					at = s.at + s.along(a) - Vector3(0, 0, deep * s.chord * cos(k / 3.0 * PI / 2.0)) \
						+ s.up * ((s.surface(a, 0.0) + deep * sin(k / 3.0 * PI / 2.0)) * s.chord)
			var tangent := (s.along(x + 0.005) + s.up * (s.surface(minf(x + 0.005, 1.0), above) * s.chord)) - (s.along(maxf(x - 0.005, 0.0)) + s.up * (s.surface(maxf(x - 0.005, 0.0), above) * s.chord))
			var outwards := (next.at + next.along(x) + next.up * next.surface(x, above) * next.chord) - (last.at + last.along(x) + last.up * last.surface(x, above) * last.chord)
			var normal := outwards.cross(tangent).normalized()
			if normal.dot(s.up) * above < 0.0 or (k == 0 and normal.z > 0.0):
				normal = -normal
			if lip > 0.0 and a > 0.0:
				if k > -3 and k <= 0:
					normal = (Vector3(0, 0, -0.35) - s.up).normalized()
			elif k == 0 or (a > 0.0 and absi(k) < 3):
				normal = (Vector3(0, 0, -1) + s.up * (k / 3.0)).normalized()
			var cut := 1.0
			if b < 0.999:
				cut = ((lerpf(b, 1.0, lip) if k < 0 else b) - x) * s.chord
			elif a > 0.0:
				cut = (x - a) * s.chord
			skin.add(at, normal, Vector2(x, 0), Vector2(cut, 0))
		if i > 0:
			skin.join_last_two()
	skin.close((sections[-1].at - sections[0].at).normalized())
	skin.close_first((sections[0].at - sections[-1].at).normalized())
	skin.shut()


## Where a wing is cut along its chord, and what it looks like there.
class Section:
	## Leading edge.
	var at := Vector3.ZERO
	var up := Vector3.UP
	var chord := 1.0
	var thick := 0.12
	var camber := 0.0
	## Nose up, radians.
	var pitch := 0.0
	## Thickest further back, and with a finer nose, so that the air stays smooth as far as there.
	var laminar := false

	func along(x: float) -> Vector3:
		return (Vector3(0, 0, cos(pitch)) - up * sin(pitch)) * (x * chord)

	## Height of the upper side (1), lower side (-1) or middle (0) above the chord, compared with it.
	func surface(x: float, side: float) -> float:
		# The sections of NACA with four digits, and the same changed to be thickest at 42% of the chord.
		var half := 0.2969 * sqrt(x) - 0.126 * x - 0.3516 * x * x + 0.2843 * x * x * x - 0.1026 * x * x * x * x
		if laminar:
			var left := 1.0 - x
			half = 0.27 * sqrt(x) - 0.2167 * x + 0.2527 * x * x - 0.3853 * x * x * x if x < 0.42 \
				else 0.002 + 0.3 * left - 0.1605 * left * left - 0.1128 * left * left * left
		return 4.0 * camber * x * (1.0 - x) + side * 5.0 * thick * half

	## A point between the lower side (0) and the upper one (1).
	func point(x: float, height: float) -> Vector3:
		return at + along(x) + up * (surface(x, height * 2.0 - 1.0) * chord)


## Collects rows of points and joins them.
class Shell:
	var points: PackedVector3Array = []
	var normals: PackedVector3Array = []
	var places: PackedVector2Array = []
	var edges: PackedVector2Array = []
	var indices: PackedInt32Array = []
	## Whether another piece follows at each end: then the ends look like the surface, so that nothing glitters between the two.
	var goes_on := false
	var _rows: PackedInt32Array = []
	var _first := 0

	func start() -> void:
		_rows.append(points.size())

	func add(point: Vector3, normal: Vector3, place: Vector2, edge: Vector2) -> void:
		points.append(point)
		normals.append(normal)
		places.append(place)
		edges.append(edge)

	func join_last_two() -> void:
		var a := _rows[-2]
		var b := _rows[-1]
		for k in b - a - 1:
			_triangle(a + k, b + k, a + k + 1)
			_triangle(a + k + 1, b + k, b + k + 1)

	## Faces the side that the normals say.
	func _triangle(a: int, b: int, c: int) -> void:
		var face := (points[c] - points[a]).cross(points[b] - points[a])
		if face.dot(normals[a] + normals[b] + normals[c]) >= 0.0:
			indices.append_array([a, b, c])
		else:
			indices.append_array([a, c, b])

	## Closes the last row with a flat end.
	func close(normal: Vector3) -> void:
		_cap(_rows[-1], points.size() - _rows[-1], normal)

	func close_first(normal: Vector3) -> void:
		_cap(_first_row(), _rows[_first + 1] - _rows[_first], normal)

	## What follows is a separate piece.
	func shut() -> void:
		_first = _rows.size()

	func _first_row() -> int:
		return _rows[_first]

	func _cap(from: int, count: int, normal: Vector3) -> void:
		var start_at := points.size()
		for k in count:
			add(points[from + k], normal, places[from + k], Vector2.ONE)
		# Between the two ends of the row, so that thin sections stay clean.
		var a := start_at
		var b := start_at + count - 1
		while b - a > 1:
			_triangle(a, a + 1, b)
			if b - a > 2:
				_triangle(a + 1, b - 1, b)
			a += 1
			b -= 1
		if goes_on:
			for k in count:
				normals[start_at + k] = normals[from + k]

	func commit(both_sides := false) -> ArrayMesh:
		if both_sides:
			for i in range(0, indices.size(), 3):
				indices.append_array([indices[i], indices[i + 2], indices[i + 1]])
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = points
		arrays[Mesh.ARRAY_NORMAL] = normals
		arrays[Mesh.ARRAY_TEX_UV] = places
		arrays[Mesh.ARRAY_TEX_UV2] = edges
		arrays[Mesh.ARRAY_INDEX] = indices
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		return mesh


func _add_yarn(flight: GliderFlight) -> void:
	# On the glass, in front of the eyes.
	var ahead := _eye.z - 0.68
	# Where two sit side by side, each has one.
	var top := func(aft: float, aside := 0.0) -> float: return section_at(aft).upper_at(_eye.x + aside)
	var place := Transform3D.IDENTITY
	var bulge := Vector2.ZERO
	if _look.open:
		# On the edge of the windscreen.
		var nearest := _rim[0]
		for point in _rim:
			if absf(point.x - _eye.x) < absf(nearest.x - _eye.x):
				nearest = point
		place.origin = nearest + Vector3(0, 0.005, 0)
	else:
		# Where it shows above the compass.
		while top.call(ahead) < _eye.y - 0.06 * (_eye.z - ahead) and ahead < _eye.z - 0.35:
			ahead += 0.02
		var here: float = top.call(ahead)
		# What is drawn is the middle of flat pieces, a little lower than the true curve.
		place = Transform3D(Basis(Vector3.RIGHT, -atan2(top.call(ahead + 0.1) - here, 0.1)), Vector3(_eye.x, here + 0.001, ahead))
		const APART := 0.1
		var curve := func(before: float, after: float) -> float: return maxf((2.0 * here - before - after) / APART / APART, 0.0)
		bulge = Vector2(curve.call(top.call(ahead, -APART), top.call(ahead, APART)), curve.call(top.call(ahead - APART), top.call(ahead + APART)))
	flight.tie_yarn(place, bulge)
	for shader: Shader in [preload("res://yarn.gdshader"), preload("res://yarn_fuzz.gdshader")]:
		var material := ShaderMaterial.new()
		material.shader = shader
		material.set_shader_parameter("points", flight.yarn())
		material.set_shader_parameter("radius", GliderFlight.yarn_radius())
		_yarn.append(material)
		var wool := MeshInstance3D.new()
		wool.mesh = _twisted_mesh(2 if _yarn.size() == 1 else 1)
		wool.material_override = material
		wool.custom_aabb = AABB(Vector3.ONE * -0.2, Vector3.ONE * 0.4)
		wool.transform = place
		# Its shadow would be a ragged line across the arms of the pilot.
		wool.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_body.add_child(wool)
	var tape := MeshInstance3D.new()
	var piece := BoxMesh.new()
	piece.size = Vector3(0.016, 0.0003, 0.022)
	tape.mesh = piece
	tape.transform = place * Transform3D(Basis.IDENTITY, Vector3(0, 0.0025, -0.004))
	var white := _plain(Color(0.95, 0.94, 0.90, 0.55), 0.6)
	white.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	# Seen from inside, with the light behind it.
	white.backlight_enabled = true
	white.backlight = Color(0.9, 0.9, 0.85)
	tape.material_override = white
	tape.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_body.add_child(tape)


## One or two threads, that the shaders of the yaw string put in place: UV.y goes along the wool, UV.x around each
## thread, and UV2.x tells which one it is.
static func _twisted_mesh(threads: int) -> ArrayMesh:
	const RINGS := 180
	const SIDES := 7
	var corners := PackedVector3Array()
	var around := PackedVector2Array()
	var which := PackedVector2Array()
	var indices := PackedInt32Array()
	for ply in threads:
		for i in RINGS + 1:
			for j in SIDES + 1:
				if i > 0 and j > 0:
					var at := corners.size()
					var before := at - SIDES - 1
					indices.append_array([before - 1, at, before, before - 1, at - 1, at])
				corners.append(Vector3.ZERO)
				around.append(Vector2(float(j) / SIDES, float(i) / RINGS))
				which.append(Vector2(ply, 0))
	var parts := []
	parts.resize(Mesh.ARRAY_MAX)
	parts[Mesh.ARRAY_VERTEX] = corners
	parts[Mesh.ARRAY_TEX_UV] = around
	parts[Mesh.ARRAY_TEX_UV2] = which
	parts[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, parts)
	return mesh
